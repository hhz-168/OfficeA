use std::collections::{BTreeMap, HashSet};

use crate::{Font, FontId, PdfError, Tag4};

use super::cff::Cff;

/// A checked SFNT directory and the tables needed for glyph access.
pub(super) struct Face<'a> {
    pub(super) tag: Tag4,
    pub(super) tables: BTreeMap<Tag4, &'a [u8]>,
    pub(super) standalone: Option<&'a [u8]>,
    pub(super) cff: Option<Cff<'a>>,
    pub(super) id: FontId,
    glyph_count: u16,
    metrics_count: u16,
    upem: u16,
    long_loca: bool,
    loca: Vec<usize>,
}

impl<'a> Face<'a> {
    /// Reads the selected face and validates the tables used for embedding.
    pub(super) fn parse(font: &'a Font, id: FontId) -> Result<Self, PdfError> {
        Self::read(&font.data, font.index, id).ok_or(PdfError::MalformedFont { font: id })
    }

    fn read(data: &'a [u8], index: u32, id: FontId) -> Option<Self> {
        let (start, collection_header) = if data.starts_with(b"ttcf") {
            collection_face(data, index)?
        } else if index == 0 {
            (0, 0)
        } else {
            return None;
        };
        let header = data.get(start..start.checked_add(12)?)?;
        let tag = read(header, 0)?;
        if !matches!(&tag, b"\0\x01\0\0" | b"true" | b"OTTO") {
            return None;
        }
        let count = usize::from(u16_at(header, 4)?);
        let directory_end = start.checked_add(12 + count * 16)?;
        let directory = data.get(start + 12..directory_end)?;
        let mut tables = BTreeMap::new();
        let mut ranges = Vec::new();
        for row in directory.as_chunks::<16>().0 {
            let offset = usize::try_from(u32_at(row, 8)?).ok()?;
            let end = offset.checked_add(usize::try_from(u32_at(row, 12)?).ok()?)?;
            let table = data.get(offset..end)?;
            if !table.is_empty() {
                if offset < collection_header || (offset < directory_end && start < end) {
                    return None;
                }
                ranges.push((offset, end));
            }
            if tables.insert(read(row, 0)?, table).is_some() {
                return None;
            }
        }
        ranges.sort_unstable();
        if ranges.windows(2).any(|pair| pair[0].1 > pair[1].0) {
            return None;
        }

        let head = *tables.get(b"head")?;
        let hhea = *tables.get(b"hhea")?;
        let hmtx = *tables.get(b"hmtx")?;
        let maxp = *tables.get(b"maxp")?;
        let upem = u16_at(head, 18)?;
        let glyph_count = u16_at(maxp, 4)?;
        let metrics_count = u16_at(hhea, 34)?;
        let long_loca = match u16_at(head, 50)? {
            0 => false,
            1 => true,
            _ => return None,
        };
        if head.len() < 54
            || u32_at(head, 0)? != 0x0001_0000
            || u32_at(head, 12)? != 0x5f0f_3cf5
            || !(16..=16384).contains(&upem)
            || u32_at(hhea, 0)? != 0x0001_0000
            || u16_at(hhea, 32)? != 0
            || glyph_count == 0
            || !(1..=glyph_count).contains(&metrics_count)
            || hmtx.len() < 2 * (usize::from(glyph_count) + usize::from(metrics_count))
        {
            return None;
        }
        match u32_at(maxp, 0)? {
            0x0000_5000 => {}
            0x0001_0000 if maxp.len() >= 32 => {}
            _ => return None,
        }

        let loca = match tables.get(b"glyf") {
            Some(glyf) => {
                if &tag == b"OTTO" || u32_at(maxp, 0)? != 0x0001_0000 {
                    return None;
                }
                read_loca(tables.get(b"loca")?, glyf, glyph_count, long_loca)?
            }
            None => Vec::new(),
        };
        let cff = match tables.get(b"CFF ") {
            Some(bytes) if &tag == b"OTTO" => Some(Cff::parse(bytes, glyph_count)?),
            Some(_) => return None,
            None => None,
        };

        let face = Self {
            tag,
            tables,
            standalone: (collection_header == 0).then_some(data),
            cff,
            id,
            glyph_count,
            metrics_count,
            upem,
            long_loca,
            loca,
        };
        super::subset::validate_glyphs(&face)?;
        Some(face)
    }

    /// Returns an SFNT table by tag.
    pub(super) fn table(&self, tag: &Tag4) -> Option<&'a [u8]> {
        self.tables.get(tag).copied()
    }

    /// Returns the original glyph count, including .notdef.
    pub(super) fn glyph_count(&self) -> u16 {
        self.glyph_count
    }

    /// Reports whether loca stores 32-bit offsets.
    pub(super) fn long_loca(&self) -> bool {
        self.long_loca
    }

    /// Returns the original glyph bytes, including any padding in loca.
    pub(super) fn glyph(&self, gid: u16) -> Option<&'a [u8]> {
        let index = usize::from(gid);
        self.table(b"glyf")?
            .get(*self.loca.get(index)?..*self.loca.get(index + 1)?)
    }

    /// Scales a font-unit metric to PDF glyph space.
    pub(super) fn scale(&self, units: f32) -> f32 {
        units * (1000.0 / f32::from(self.upem))
    }

    /// Returns the horizontal advance in PDF glyph space.
    pub(super) fn width(&self, gid: u16) -> Option<i32> {
        if gid >= self.glyph_count {
            return None;
        }
        let metric = usize::from(gid.min(self.metrics_count - 1));
        let advance = u16_at(self.table(b"hmtx")?, metric * 4)?;
        Some((f64::from(advance) * 1000.0 / f64::from(self.upem)).round() as i32)
    }

    /// Weight class in hundreds, from `OS/2` or the bold style bits.
    pub(super) fn weight_class(&self) -> u16 {
        let os2 = self.table(b"OS/2").unwrap_or_default();
        match u16_at(os2, 4) {
            Some(weight) if weight > 0 => ((weight + 50) / 100 * 100).clamp(100, 900),
            _ if self.bold_style() => 700,
            _ => 400,
        }
    }

    /// Whether the face declares italic or oblique styling.
    pub(super) fn italic_style(&self) -> bool {
        let os2 = self.table(b"OS/2").unwrap_or_default();
        let head = self.table(b"head").unwrap_or_default();
        u16_at(os2, 62).is_some_and(|selection| selection & 0x0001 != 0)
            || u16_at(head, 44).is_some_and(|style| style & 2 != 0)
    }

    fn bold_style(&self) -> bool {
        let os2 = self.table(b"OS/2").unwrap_or_default();
        let head = self.table(b"head").unwrap_or_default();
        u16_at(os2, 62).is_some_and(|selection| selection & 0x0020 != 0)
            || u16_at(head, 44).is_some_and(|style| style & 1 != 0)
    }

    /// Returns the PDF-compatible PostScript name, when supplied by the face.
    ///
    /// Faces instanced from a variable font without a name-table update keep
    /// the default instance's name (a wght=400 Montserrat still calls itself
    /// Montserrat-Thin), so the style part is aligned with `OS/2`.
    pub(super) fn name(&self) -> Option<String> {
        let raw = self.raw_name()?;
        Some(correct_ps_name(
            &raw,
            self.weight_class(),
            self.italic_style(),
        ))
    }

    /// Returns the PostScript name exactly as the face supplies it.
    pub(super) fn raw_name(&self) -> Option<String> {
        let name = self.table(b"name")?;
        let count = usize::from(u16_at(name, 2)?);
        let strings = name.get(usize::from(u16_at(name, 4)?)..)?;
        let records = name.get(6..6 + 12 * count)?;
        let mut seen = HashSet::new();
        records.as_chunks::<12>().0.iter().find_map(|row| {
            if u16_at(row, 6)? != 6 {
                return None;
            }
            let start = usize::from(u16_at(row, 10)?);
            let length = usize::from(u16_at(row, 8)?);
            if !(1..=63).contains(&length) {
                return None;
            }
            let bytes = strings.get(start..start + length)?;
            let utf16 = bytes[0] == 0;
            match u16_at(row, 0)? {
                0 | 3 if utf16 && length.is_multiple_of(2) => {}
                1 if !utf16 => {}
                _ => return None,
            }
            if !seen.insert((start, length)) {
                return None;
            }
            let ascii = if utf16 {
                bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|pair| (pair[0] == 0).then_some(pair[1]))
                    .collect::<Option<Vec<_>>>()?
            } else {
                bytes.to_vec()
            };
            if !ascii
                .iter()
                .all(|byte| byte.is_ascii_graphic() && !b"[](){}<>/%".contains(byte))
            {
                return None;
            }
            String::from_utf8(ascii).ok()
        })
    }
}

const WEIGHT_WORDS: &[(&str, u16)] = &[
    ("thin", 100),
    ("hairline", 100),
    ("extralight", 200),
    ("ultralight", 200),
    ("light", 300),
    ("regular", 400),
    ("roman", 400),
    ("normal", 400),
    ("book", 400),
    ("medium", 500),
    ("semibold", 600),
    ("demibold", 600),
    ("bold", 700),
    ("extrabold", 800),
    ("ultrabold", 800),
    ("black", 900),
    ("heavy", 900),
];

/// The canonical style word for a weight class in hundreds.
pub(super) fn weight_word(weight: u16) -> &'static str {
    match weight {
        100 => "Thin",
        200 => "ExtraLight",
        300 => "Light",
        500 => "Medium",
        600 => "SemiBold",
        700 => "Bold",
        800 => "ExtraBold",
        900 => "Black",
        _ => "Regular",
    }
}

/// Aligns a PostScript name's style part with the face's weight and slant.
pub(super) fn correct_ps_name(raw: &str, weight: u16, italic: bool) -> String {
    let (family, style) = match raw.rsplit_once('-') {
        Some((family, style)) if !family.is_empty() && !style.is_empty() => (family, style),
        _ => (raw, ""),
    };
    let lower = style.to_lowercase();
    let (stem, slant) = ["italic", "oblique"]
        .iter()
        .find_map(|word| lower.strip_suffix(word).map(|stem| (stem, *word)))
        .unwrap_or((lower.as_str(), ""));
    let stem = &style[..stem.len()];
    let found = WEIGHT_WORDS
        .iter()
        .filter(|(word, _)| stem.to_lowercase().ends_with(word))
        .max_by_key(|(word, _)| word.len());
    if found.is_none() && !stem.is_empty() && !stem.chars().any(|ch| ch.is_ascii_digit()) {
        return raw.to_owned();
    }
    let slant = if slant.is_empty() && italic {
        "Italic"
    } else if slant == "oblique" {
        "Oblique"
    } else if slant == "italic" {
        "Italic"
    } else {
        ""
    };
    let style = match found {
        Some((word, class)) if *class == weight => {
            let prefix = &stem[..stem.len() - word.len()];
            format!("{prefix}{}{slant}", &stem[stem.len() - word.len()..])
        }
        Some((word, _)) => {
            let prefix = &stem[..stem.len() - word.len()];
            format!("{prefix}{}{slant}", weight_word(weight))
        }
        None if weight == 400 => format!("{stem}{slant}"),
        None => format!("{stem}{}{slant}", weight_word(weight)),
    };
    if style.is_empty() {
        family.to_owned()
    } else {
        format!("{family}-{style}")
    }
}

/// Aligns a spaced style string (name IDs 2, 4, 17) with weight and slant.
pub(super) fn correct_style_text(raw: &str, weight: u16, italic: bool) -> String {
    let mut words: Vec<String> = raw.split_whitespace().map(str::to_owned).collect();
    let slant_at = words.iter().position(|word| {
        word.eq_ignore_ascii_case("italic") || word.eq_ignore_ascii_case("oblique")
    });
    let found = words.iter().enumerate().find_map(|(index, word)| {
        WEIGHT_WORDS
            .iter()
            .find(|(known, _)| word.eq_ignore_ascii_case(known))
            .map(|(_, class)| (index, *class))
    });
    match found {
        Some((index, class)) if class != weight => {
            words[index] = weight_word(weight).to_owned();
        }
        Some(_) => {}
        None if weight != 400 => {
            let at = slant_at.unwrap_or(words.len());
            words.insert(at, weight_word(weight).to_owned());
        }
        None => {}
    }
    if italic && slant_at.is_none() {
        words.push("Italic".to_owned());
    }
    words.join(" ")
}

/// Reads a fixed-width field without trusting its offset.
pub(super) fn read<const N: usize>(data: &[u8], offset: usize) -> Option<[u8; N]> {
    data.get(offset..offset.checked_add(N)?)?.try_into().ok()
}

/// Reads an SFNT unsigned 16-bit field.
pub(super) fn u16_at(data: &[u8], offset: usize) -> Option<u16> {
    read(data, offset).map(u16::from_be_bytes)
}

/// Reads an SFNT signed 16-bit field.
pub(super) fn i16_at(data: &[u8], offset: usize) -> Option<i16> {
    read(data, offset).map(i16::from_be_bytes)
}

/// Reads an SFNT unsigned 32-bit field.
pub(super) fn u32_at(data: &[u8], offset: usize) -> Option<u32> {
    read(data, offset).map(u32::from_be_bytes)
}

fn collection_face(data: &[u8], index: u32) -> Option<(usize, usize)> {
    let tail = match u32_at(data, 4)? {
        0x0001_0000 => 0,
        0x0002_0000 => 12,
        _ => return None,
    };
    let count = u32_at(data, 8)?;
    if index >= count {
        return None;
    }
    let end = 12usize.checked_add(usize::try_from(count).ok()?.checked_mul(4)?)?;
    let header_end = end.checked_add(tail)?;
    data.get(..header_end)?;
    let offset = 12 + usize::try_from(index).ok()? * 4;
    let start = usize::try_from(u32_at(data, offset)?).ok()?;
    (start >= header_end).then_some((start, header_end))
}

fn read_loca(loca: &[u8], glyf: &[u8], count: u16, long: bool) -> Option<Vec<usize>> {
    let mut offsets = Vec::with_capacity(usize::from(count) + 1);
    for index in 0..=usize::from(count) {
        let offset = if long {
            usize::try_from(u32_at(loca, index * 4)?).ok()?
        } else {
            usize::from(u16_at(loca, index * 2)?) * 2
        };
        if offset > glyf.len() || offsets.last().is_some_and(|&last| last > offset) {
            return None;
        }
        offsets.push(offset);
    }
    Some(offsets)
}

use std::{borrow::Cow, collections::BTreeMap};

use crate::{PdfError, Tag4};

use super::sfnt::{Face, correct_style_text, i16_at, u16_at};

/// Validates glyph records and rejects cyclic component references.
pub(super) fn validate_glyphs(face: &Face<'_>) -> Option<()> {
    if face.table(b"glyf").is_none() {
        return Some(());
    }
    let mut components = Vec::with_capacity(usize::from(face.glyph_count()));
    for gid in 0..face.glyph_count() {
        let mut children = Vec::new();
        let glyph = face.glyph(gid)?;
        if !glyph.is_empty() {
            glyph.get(..10)?;
            let contours = i16_at(glyph, 0)?;
            if contours < 0 {
                composite(glyph, |child| children.push(child))?;
            } else {
                simple(glyph, contours as usize)?;
            }
        }
        components.push(children);
    }

    let mut visited = vec![false; components.len()];
    let mut active = vec![false; components.len()];
    let mut path = Vec::new();
    for root in 0..components.len() {
        if visited[root] {
            continue;
        }
        path.push((root, components[root].iter()));
        active[root] = true;
        while let Some((gid, children)) = path.last_mut() {
            if let Some(&child) = children.next() {
                let child = usize::from(child);
                if *active.get(child)? {
                    return None;
                }
                if !visited[child] {
                    active[child] = true;
                    path.push((child, components[child].iter()));
                }
            } else {
                visited[*gid] = true;
                active[*gid] = false;
                path.pop();
            }
        }
    }
    Some(())
}

fn simple(glyph: &[u8], contours: usize) -> Option<()> {
    if contours == 0 && glyph.len() == 10 {
        return Some(());
    }
    let mut points = 0;
    for index in 0..contours {
        let end = usize::from(u16_at(glyph, 10 + index * 2)?);
        if end < points {
            return None;
        }
        points = end + 1;
    }
    let instructions = 10 + contours * 2;
    let mut offset = instructions + 2 + usize::from(u16_at(glyph, instructions)?);
    let mut coordinate_bytes = 0;
    while points > 0 {
        let flag = *glyph.get(offset)?;
        offset += 1;
        let mut repeat = 1;
        if flag & 8 != 0 {
            repeat += usize::from(*glyph.get(offset)?);
            offset += 1;
        }
        points = points.checked_sub(repeat)?;
        let x_bytes = if flag & 2 != 0 {
            1
        } else {
            2 * usize::from(flag & 16 == 0)
        };
        let y_bytes = if flag & 4 != 0 {
            1
        } else {
            2 * usize::from(flag & 32 == 0)
        };
        coordinate_bytes += repeat * (x_bytes + y_bytes);
    }
    glyph.get(..offset + coordinate_bytes)?;
    Some(())
}

fn composite(glyph: &[u8], mut component: impl FnMut(u16)) -> Option<()> {
    const WORD_ARGS: u16 = 0x0001;
    const SCALE: u16 = 0x0008;
    const MORE: u16 = 0x0020;
    const XY_SCALE: u16 = 0x0040;
    const MATRIX: u16 = 0x0080;
    const INSTRUCTIONS: u16 = 0x0100;

    let mut offset = 10;
    let mut instructions = false;
    loop {
        let flags = u16_at(glyph, offset)?;
        component(u16_at(glyph, offset + 2)?);
        let args = if flags & WORD_ARGS != 0 { 4 } else { 2 };
        let transform = match flags & (SCALE | XY_SCALE | MATRIX) {
            0 => 0,
            SCALE => 2,
            XY_SCALE => 4,
            MATRIX => 8,
            _ => return None,
        };
        offset += 4 + args + transform;
        glyph.get(..offset)?;
        instructions |= flags & INSTRUCTIONS != 0;
        if flags & MORE == 0 {
            break;
        }
    }
    if instructions {
        let length = usize::from(u16_at(glyph, offset)?);
        glyph.get(..offset + 2 + length)?;
    }
    Some(())
}

/// Zeroes unused TrueType glyphs while preserving glyph IDs and component bytes.
pub(super) fn truetype(face: &Face<'_>, used: impl IntoIterator<Item = u16>) -> Option<Vec<u8>> {
    let mut pending = vec![0];
    pending.extend(used);
    let mut keep = vec![false; usize::from(face.glyph_count())];
    while let Some(gid) = pending.pop() {
        if std::mem::replace(keep.get_mut(usize::from(gid))?, true) {
            continue;
        }
        let glyph = face.glyph(gid)?;
        if i16_at(glyph, 0).is_some_and(|contours| contours < 0) {
            composite(glyph, |child| pending.push(child))?;
        }
    }

    let mut tables = BTreeMap::new();
    for tag in [
        b"head", b"hhea", b"hmtx", b"maxp", b"cvt ", b"fpgm", b"prep", b"OS/2",
    ] {
        if let Some(bytes) = face.table(tag) {
            tables.insert(*tag, Cow::Borrowed(bytes));
        }
    }
    if let Some(name) = face.table(b"name").filter(|bytes| bytes.len() < 4096) {
        match rewrite_name(face, name).filter(|bytes| bytes.len() < 4096) {
            Some(rewritten) => tables.insert(*b"name", Cow::Owned(rewritten)),
            None => tables.insert(*b"name", Cow::Borrowed(name)),
        };
    }
    align_style_bits(face, &mut tables);
    let mut post = vec![0; 32];
    if let Some(source) = face
        .table(b"post")
        .and_then(|bytes| bytes.get(..post.len()))
    {
        post.copy_from_slice(source);
    }
    post[..4].copy_from_slice(&0x0003_0000u32.to_be_bytes());
    tables.insert(*b"post", Cow::Owned(post));

    let mut glyf = Vec::new();
    let mut loca = Vec::new();
    let mut record_offset = |offset: usize| {
        if face.long_loca() {
            loca.extend_from_slice(&u32::try_from(offset).ok()?.to_be_bytes());
        } else {
            loca.extend_from_slice(&u16::try_from(offset / 2).ok()?.to_be_bytes());
        }
        Some(())
    };
    record_offset(0)?;
    for gid in 0..face.glyph_count() {
        if keep[usize::from(gid)] {
            glyf.extend_from_slice(face.glyph(gid)?);
        }
        record_offset(glyf.len())?;
    }
    if glyf.is_empty() {
        glyf.resize(4, 0);
    }
    tables.insert(*b"loca", Cow::Owned(loca));
    tables.insert(*b"glyf", Cow::Owned(glyf));
    assemble(*b"\0\x01\0\0", tables)
}

/// Rewrites style name records when the PostScript name needed correction.
fn rewrite_name(face: &Face<'_>, name: &[u8]) -> Option<Vec<u8>> {
    let corrected = face.name()?;
    if face.raw_name().as_deref() == Some(corrected.as_str()) {
        return None;
    }
    if u16_at(name, 0)? != 0 {
        return None;
    }
    let count = usize::from(u16_at(name, 2)?);
    let storage = name.get(usize::from(u16_at(name, 4)?)..)?;
    let records = name.get(6..6 + 12 * count)?;
    let weight = face.weight_class();
    let italic = face.italic_style();
    let ribbi = match (weight >= 700, italic) {
        (true, true) => "Bold Italic",
        (true, false) => "Bold",
        (false, true) => "Italic",
        (false, false) => "Regular",
    };
    let mut rows = Vec::with_capacity(count);
    let mut strings: Vec<u8> = Vec::new();
    for row in records.as_chunks::<12>().0 {
        let platform = u16_at(row, 0)?;
        let id = u16_at(row, 6)?;
        let length = usize::from(u16_at(row, 8)?);
        let start = usize::from(u16_at(row, 10)?);
        let bytes = storage.get(start..start + length)?;
        let text = decode_name(platform, bytes);
        let replacement = match (id, text) {
            (6, _) => Some(corrected.clone()),
            (2, _) => Some(ribbi.to_owned()),
            (4 | 17, Some(text)) => Some(correct_style_text(&text, weight, italic)),
            _ => None,
        };
        let encoded = match replacement {
            Some(text) => encode_name(platform, &text)?,
            None => bytes.to_vec(),
        };
        let offset = u16::try_from(strings.len()).ok()?;
        let length = u16::try_from(encoded.len()).ok()?;
        strings.extend_from_slice(&encoded);
        let mut row = *row;
        row[8..10].copy_from_slice(&length.to_be_bytes());
        row[10..12].copy_from_slice(&offset.to_be_bytes());
        rows.extend_from_slice(&row);
    }
    let mut out = Vec::with_capacity(6 + rows.len() + strings.len());
    out.extend_from_slice(&0u16.to_be_bytes());
    out.extend_from_slice(&u16::try_from(count).ok()?.to_be_bytes());
    out.extend_from_slice(&u16::try_from(6 + rows.len()).ok()?.to_be_bytes());
    out.extend_from_slice(&rows);
    out.extend_from_slice(&strings);
    Some(out)
}

fn decode_name(platform: u16, bytes: &[u8]) -> Option<String> {
    match platform {
        0 | 3 if bytes.len().is_multiple_of(2) => {
            let units: Vec<u16> = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_be_bytes(*pair))
                .collect();
            String::from_utf16(&units).ok()
        }
        1 => Some(bytes.iter().map(|byte| char::from(*byte)).collect()),
        _ => None,
    }
}

fn encode_name(platform: u16, text: &str) -> Option<Vec<u8>> {
    match platform {
        0 | 3 => Some(text.encode_utf16().flat_map(u16::to_be_bytes).collect()),
        1 if text.is_ascii() => Some(text.bytes().collect()),
        _ => None,
    }
}

/// Aligns `OS/2` fsSelection and `head` macStyle bold/regular bits with weight.
fn align_style_bits(face: &Face<'_>, tables: &mut BTreeMap<Tag4, Cow<'_, [u8]>>) {
    if face
        .table(b"OS/2")
        .and_then(|os2| u16_at(os2, 4))
        .is_none_or(|weight| weight == 0)
    {
        return;
    }
    let weight = face.weight_class();
    let italic = face.italic_style();
    if let Some(os2) = tables.get(b"OS/2").filter(|bytes| bytes.len() >= 64) {
        let mut os2 = os2.to_vec();
        let mut selection = u16_at(&os2, 62).unwrap_or_default();
        selection &= !(0x0020 | 0x0040);
        if weight >= 700 {
            selection |= 0x0020;
        } else if weight == 400 && !italic {
            selection |= 0x0040;
        }
        if italic {
            selection |= 0x0001;
        }
        os2[62..64].copy_from_slice(&selection.to_be_bytes());
        tables.insert(*b"OS/2", Cow::Owned(os2));
    }
    if let Some(head) = tables.get(b"head").filter(|bytes| bytes.len() >= 46) {
        let mut head = head.to_vec();
        let mut style = u16_at(&head, 44).unwrap_or_default();
        if weight >= 700 {
            style |= 1;
        } else {
            style &= !1;
        }
        if italic {
            style |= 2;
        }
        head[44..46].copy_from_slice(&style.to_be_bytes());
        tables.insert(*b"head", Cow::Owned(head));
    }
}

/// Preserves a whole standalone font or extracts one face from a collection.
pub(super) fn whole<'a>(
    face: &Face<'a>,
    check_program: impl Fn(u64) -> Result<(), PdfError>,
) -> Result<Cow<'a, [u8]>, PdfError> {
    let tag = if &face.tag == b"true" {
        *b"\0\x01\0\0"
    } else {
        face.tag
    };
    if let Some(bytes) = face.standalone.filter(|_| tag == face.tag) {
        return Ok(Cow::Borrowed(bytes));
    }
    let malformed = || PdfError::MalformedFont { font: face.id };
    let directory = 12 + face.tables.len() * 16;
    let length = face
        .tables
        .values()
        .try_fold(directory, |length, table| {
            length.checked_add(table.len().checked_next_multiple_of(4)?)
        })
        .ok_or_else(malformed)?;
    check_program(length as u64)?;
    assemble(tag, face.tables.clone())
        .map(Cow::Owned)
        .ok_or_else(malformed)
}

/// Writes a sorted SFNT directory, table checksums, and checksum adjustment.
pub(super) fn assemble(tag: Tag4, tables: BTreeMap<Tag4, impl AsRef<[u8]>>) -> Option<Vec<u8>> {
    let count = u16::try_from(tables.len()).ok()?;
    if count == 0 {
        return None;
    }
    let selector = count.ilog2() as u16;
    let search_range = (1u16 << selector).checked_mul(16)?;
    let range_shift = (count - (1u16 << selector)).checked_mul(16)?;
    let mut out = vec![0; 12 + usize::from(count) * 16];
    out[..4].copy_from_slice(&tag);
    out[4..6].copy_from_slice(&count.to_be_bytes());
    out[6..8].copy_from_slice(&search_range.to_be_bytes());
    out[8..10].copy_from_slice(&selector.to_be_bytes());
    out[10..12].copy_from_slice(&range_shift.to_be_bytes());
    let mut adjustment = None;
    for (index, (table_tag, table)) in tables.iter().enumerate() {
        let table = table.as_ref();
        let offset = out.len();
        let length = u32::try_from(table.len()).ok()?;
        out.extend_from_slice(table);
        let end = out.len();
        if table_tag == b"head" {
            out.get_mut(offset..end)?.get_mut(8..12)?.fill(0);
            adjustment = Some(offset + 8);
        }
        out.resize(end.checked_next_multiple_of(4)?, 0);
        let checksum = checksum(&out[offset..]);
        let row = 12 + index * 16;
        out[row..row + 4].copy_from_slice(table_tag);
        out[row + 4..row + 8].copy_from_slice(&checksum.to_be_bytes());
        out[row + 8..row + 12].copy_from_slice(&u32::try_from(offset).ok()?.to_be_bytes());
        out[row + 12..row + 16].copy_from_slice(&length.to_be_bytes());
    }
    let offset = adjustment?;
    let adjustment = 0xb1b0_afbau32.wrapping_sub(checksum(&out));
    out[offset..offset + 4].copy_from_slice(&adjustment.to_be_bytes());
    Some(out)
}

fn checksum(data: &[u8]) -> u32 {
    data.as_chunks::<4>().0.iter().fold(0u32, |sum, word| {
        sum.wrapping_add(u32::from_be_bytes(*word))
    })
}

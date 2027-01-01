//! Tolerant PNG decoding for pictures whose bytes are damaged.
//!
//! PowerPoint renders what it can of a PNG with a bad chunk CRC, a bad
//! Adler-32, or a deflate stream that corrupts partway (the intact rows
//! plus noise below), where a strict decoder refuses the whole picture.
//! [`decode_png_salvage`] mirrors that: chunk CRCs and the zlib checksum
//! are not verified, the deflate stream is inflated as far as it goes,
//! rows past the damage stay transparent, and a row whose filter byte is
//! itself corrupt is read unfiltered. It is a fallback for pictures the
//! strict decoder already refused, never a replacement for it.
//!
//! Safety bounds are the caller's pixel cap, checked from the declared
//! size before anything allocates, and an inflate output capped at the
//! raw size that declared size implies.

use std::io::Read;

const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

struct Header {
    width: u32,
    height: u32,
    depth: u8,
    color: u8,
    interlace: u8,
}

impl Header {
    fn channels(&self) -> Option<usize> {
        match self.color {
            0 | 3 => Some(1),
            2 => Some(3),
            4 => Some(2),
            6 => Some(4),
            _ => None,
        }
    }

    fn depth_valid(&self) -> bool {
        match self.color {
            0 => matches!(self.depth, 1 | 2 | 4 | 8 | 16),
            3 => matches!(self.depth, 1 | 2 | 4 | 8),
            2 | 4 | 6 => matches!(self.depth, 8 | 16),
            _ => false,
        }
    }

    /// Bytes one row of `pixels` pixels occupies once unfiltered, without
    /// its filter byte.
    fn row_bytes(&self, pixels: u32) -> u64 {
        let bits = u64::from(pixels) * self.channels().unwrap_or(0) as u64 * u64::from(self.depth);
        bits.div_ceil(8)
    }

    /// Bytes the filter of one row looks back.
    fn filter_bpp(&self) -> usize {
        ((self.channels().unwrap_or(1) * usize::from(self.depth)).div_ceil(8)).max(1)
    }

    /// (x start, y start, x step, y step) of each Adam7 pass, or the whole
    /// image as one pass when not interlaced.
    fn passes(&self) -> &'static [(u32, u32, u32, u32)] {
        if self.interlace == 1 {
            &[
                (0, 0, 8, 8),
                (4, 0, 8, 8),
                (0, 4, 4, 8),
                (2, 0, 4, 4),
                (0, 2, 2, 4),
                (1, 0, 2, 2),
                (0, 1, 1, 2),
            ]
        } else {
            &[(0, 0, 1, 1)]
        }
    }

    fn pass_size(&self, pass: (u32, u32, u32, u32)) -> (u32, u32) {
        let (x0, y0, dx, dy) = pass;
        let width = self.width.saturating_sub(x0).div_ceil(dx);
        let height = self.height.saturating_sub(y0).div_ceil(dy);
        (width, height)
    }

    /// The raw inflated size the declared picture implies, filter bytes
    /// included.
    fn raw_bytes(&self) -> u64 {
        self.passes()
            .iter()
            .map(|&pass| {
                let (width, height) = self.pass_size(pass);
                u64::from(height) * (1 + self.row_bytes(width))
            })
            .sum()
    }
}

/// The declared size of a PNG, read from its `IHDR` without decoding, or
/// `None` when the bytes are not a PNG with a readable header.
pub fn png_declared_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let header = parse(bytes)?.header;
    Some((header.width, header.height))
}

/// Straight-alpha RGBA of a damaged PNG, salvaging what decodes, or `None`
/// when the header is unreadable, the declared size passes `max_pixels`,
/// or not even one row inflates.
pub fn decode_png_salvage(bytes: &[u8], max_pixels: u64) -> Option<(Vec<u8>, u32, u32)> {
    let Parsed {
        header,
        palette,
        transparency,
        idat,
    } = parse(bytes)?;
    let pixels = u64::from(header.width) * u64::from(header.height);
    if header.width == 0 || header.height == 0 || pixels > max_pixels {
        return None;
    }
    if header.color == 3 && palette.is_empty() {
        return None;
    }
    let raw = inflate(&idat, header.raw_bytes())?;
    let mut rgba = vec![0u8; usize::try_from(pixels).ok()?.checked_mul(4)?];
    let mut offset = 0usize;
    let mut rows = 0u64;
    for &pass in header.passes() {
        let (pass_width, pass_height) = header.pass_size(pass);
        if pass_width == 0 || pass_height == 0 {
            continue;
        }
        let row_bytes = usize::try_from(header.row_bytes(pass_width)).ok()?;
        let mut previous = vec![0u8; row_bytes];
        for pass_y in 0..pass_height {
            let Some(chunk) = raw.get(offset..) else {
                break;
            };
            if chunk.is_empty() {
                break;
            }
            let filter = chunk[0];
            let mut row = vec![0u8; row_bytes];
            let available = (chunk.len() - 1).min(row_bytes);
            row[..available].copy_from_slice(&chunk[1..1 + available]);
            unfilter(filter, &mut row, &previous, header.filter_bpp());
            if available == row_bytes {
                rows += 1;
            }
            let y = pass.1 + pass_y * pass.3;
            for pass_x in 0..pass_width {
                let x = pass.0 + pass_x * pass.2;
                let pixel = pixel_rgba(&header, &palette, &transparency, &row, pass_x);
                let at = (usize::try_from(y).ok()? * usize::try_from(header.width).ok()?
                    + usize::try_from(x).ok()?)
                    * 4;
                rgba[at..at + 4].copy_from_slice(&pixel);
            }
            previous = row;
            offset += 1 + row_bytes;
            if available < row_bytes {
                break;
            }
        }
    }
    if rows == 0 {
        return None;
    }
    Some((rgba, header.width, header.height))
}

/// Header, palette, transparency chunk and concatenated `IDAT` payloads.
/// Chunk CRCs are not verified and a final chunk cut short contributes
/// what bytes it has, as a tolerant reader would take them.
struct Parsed {
    header: Header,
    palette: Vec<u8>,
    transparency: Vec<u8>,
    idat: Vec<u8>,
}

fn parse(bytes: &[u8]) -> Option<Parsed> {
    let mut rest = bytes.strip_prefix(SIGNATURE)?;
    let mut header = None;
    let mut palette = Vec::new();
    let mut transparency = Vec::new();
    let mut idat = Vec::new();
    while rest.len() >= 8 {
        let length = u32::from_be_bytes([rest[0], rest[1], rest[2], rest[3]]) as usize;
        let kind = &rest[4..8];
        let body = &rest[8..];
        let taken = length.min(body.len());
        let data = &body[..taken];
        match kind {
            b"IHDR" => {
                if data.len() < 13 || data[10] != 0 || data[11] != 0 || data[12] > 1 {
                    return None;
                }
                let parsed = Header {
                    width: u32::from_be_bytes([data[0], data[1], data[2], data[3]]),
                    height: u32::from_be_bytes([data[4], data[5], data[6], data[7]]),
                    depth: data[8],
                    color: data[9],
                    interlace: data[12],
                };
                if parsed.channels().is_none() || !parsed.depth_valid() {
                    return None;
                }
                header = Some(parsed);
            }
            b"PLTE" => palette = data.to_vec(),
            b"tRNS" => transparency = data.to_vec(),
            b"IDAT" => idat.extend_from_slice(data),
            b"IEND" => break,
            _ => {}
        }
        // Advance past data and CRC; a chunk cut short ends the walk.
        let Some(next) = taken.checked_add(4).and_then(|skip| body.get(skip..)) else {
            break;
        };
        rest = next;
    }
    Some(Parsed {
        header: header?,
        palette,
        transparency,
        idat,
    })
}

/// Inflates a zlib stream ignoring its Adler-32, keeping whatever comes
/// out before the stream corrupts, capped at `expected` bytes. A stream
/// whose two header bytes are not a plausible zlib header is tried as raw
/// deflate.
fn inflate(idat: &[u8], expected: u64) -> Option<Vec<u8>> {
    if idat.is_empty() {
        return None;
    }
    let deflate = if idat.len() >= 2 {
        let (cmf, flg) = (u16::from(idat[0]), u16::from(idat[1]));
        if (cmf * 256 + flg) % 31 == 0 && cmf & 0x0f == 8 {
            if flg & 0x20 != 0 {
                return None; // preset dictionary: nothing to salvage against
            }
            &idat[2..]
        } else {
            idat
        }
    } else {
        idat
    };
    let cap = usize::try_from(expected).ok()?;
    let mut decoder = flate2::read::DeflateDecoder::new(deflate);
    let mut out = Vec::with_capacity(cap.min(1 << 20));
    let mut buffer = [0u8; 65_536];
    loop {
        if out.len() >= cap {
            break;
        }
        let want = buffer.len().min(cap - out.len());
        match decoder.read(&mut buffer[..want]) {
            Ok(0) => break,
            Ok(read) => out.extend_from_slice(&buffer[..read]),
            // Corruption partway: what already inflated is the salvage.
            Err(_) => break,
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Reverses one row's filter in place. A filter byte past the five PNG
/// defines is itself damage; the row is read unfiltered, which is how the
/// noise below a corrupt stream presents in tolerant renderers.
fn unfilter(filter: u8, row: &mut [u8], previous: &[u8], bpp: usize) {
    for index in 0..row.len() {
        let left = if index >= bpp { row[index - bpp] } else { 0 };
        let up = previous.get(index).copied().unwrap_or(0);
        let up_left = if index >= bpp {
            previous.get(index - bpp).copied().unwrap_or(0)
        } else {
            0
        };
        let predictor = match filter {
            1 => left,
            2 => up,
            3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
            4 => paeth(left, up, up_left),
            _ => 0,
        };
        row[index] = row[index].wrapping_add(predictor);
    }
}

fn paeth(left: u8, up: u8, up_left: u8) -> u8 {
    let (left, up, up_left) = (i32::from(left), i32::from(up), i32::from(up_left));
    let estimate = left + up - up_left;
    let (dl, du, dul) = (
        (estimate - left).abs(),
        (estimate - up).abs(),
        (estimate - up_left).abs(),
    );
    if dl <= du && dl <= dul {
        left as u8
    } else if du <= dul {
        up as u8
    } else {
        up_left as u8
    }
}

/// One pixel of an unfiltered row as straight RGBA8, expanding sub-byte
/// and 16-bit samples and applying palette and `tRNS` transparency.
fn pixel_rgba(header: &Header, palette: &[u8], transparency: &[u8], row: &[u8], x: u32) -> [u8; 4] {
    let channels = header.channels().unwrap_or(1);
    let sample = |channel: usize| -> u32 {
        let bit = (x as usize * channels + channel) * usize::from(header.depth);
        match header.depth {
            16 => {
                let at = bit / 8;
                u32::from(row.get(at).copied().unwrap_or(0)) << 8
                    | u32::from(row.get(at + 1).copied().unwrap_or(0))
            }
            8 => u32::from(row.get(bit / 8).copied().unwrap_or(0)),
            depth => {
                let byte = row.get(bit / 8).copied().unwrap_or(0);
                let shift = 8 - usize::from(depth) - (bit % 8);
                u32::from((byte >> shift) & ((1u8 << depth) - 1))
            }
        }
    };
    let to8 = |value: u32| -> u8 {
        match header.depth {
            16 => (value >> 8) as u8,
            8 => value as u8,
            depth => (value * 255 / ((1u32 << depth) - 1)) as u8,
        }
    };
    let transparent_sample = |channel: usize| -> Option<u32> {
        let at = channel * 2;
        transparency
            .get(at..at + 2)
            .map(|pair| u32::from(u16::from_be_bytes([pair[0], pair[1]])))
    };
    match header.color {
        0 => {
            let gray = sample(0);
            let alpha = if transparent_sample(0) == Some(gray) {
                0
            } else {
                255
            };
            let value = to8(gray);
            [value, value, value, alpha]
        }
        2 => {
            let (red, green, blue) = (sample(0), sample(1), sample(2));
            let alpha = if transparent_sample(0) == Some(red)
                && transparent_sample(1) == Some(green)
                && transparent_sample(2) == Some(blue)
            {
                0
            } else {
                255
            };
            [to8(red), to8(green), to8(blue), alpha]
        }
        3 => {
            let index = sample(0) as usize;
            let entry = palette.get(index * 3..index * 3 + 3);
            let alpha = transparency.get(index).copied().unwrap_or(255);
            match entry {
                Some(rgb) => [rgb[0], rgb[1], rgb[2], alpha],
                None => [0, 0, 0, 0],
            }
        }
        4 => {
            let value = to8(sample(0));
            [value, value, value, to8(sample(1))]
        }
        _ => [
            to8(sample(0)),
            to8(sample(1)),
            to8(sample(2)),
            to8(sample(3)),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = (data.len() as u32).to_be_bytes().to_vec();
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let mut crc = 0xffff_ffffu32;
        for byte in kind.iter().chain(data) {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ 0xedb8_8320
                } else {
                    crc >> 1
                };
            }
        }
        out.extend_from_slice(&(!crc).to_be_bytes());
        out
    }

    fn zlib(raw: &[u8]) -> Vec<u8> {
        let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        encoder.write_all(raw).unwrap();
        encoder.finish().unwrap()
    }

    fn png(width: u32, height: u32, depth: u8, color: u8, extra: &[u8], raw: &[u8]) -> Vec<u8> {
        let mut ihdr = width.to_be_bytes().to_vec();
        ihdr.extend_from_slice(&height.to_be_bytes());
        ihdr.extend_from_slice(&[depth, color, 0, 0, 0]);
        let mut out = SIGNATURE.to_vec();
        out.extend(chunk(b"IHDR", &ihdr));
        out.extend_from_slice(extra);
        out.extend(chunk(b"IDAT", &zlib(raw)));
        out.extend(chunk(b"IEND", &[]));
        out
    }

    #[test]
    fn bad_crc_and_adler_still_decode() {
        // 2x2 RGBA, filter None rows.
        let raw = [
            0, 255, 0, 0, 255, 0, 255, 0, 255, //
            0, 0, 0, 255, 255, 255, 255, 0, 128,
        ];
        let mut bytes = png(2, 2, 8, 6, &[], &raw);
        // Corrupt the IDAT CRC and the zlib Adler-32 inside it.
        let idat = bytes.windows(4).position(|w| w == b"IDAT").unwrap();
        let length = u32::from_be_bytes(bytes[idat - 4..idat].try_into().unwrap()) as usize;
        bytes[idat + 4 + length - 1] ^= 0xff; // Adler byte
        bytes[idat + 4 + length + 3] ^= 0xff; // CRC byte
        let (rgba, width, height) = decode_png_salvage(&bytes, 100).unwrap();
        assert_eq!((width, height), (2, 2));
        assert_eq!(&rgba[..8], &[255, 0, 0, 255, 0, 255, 0, 255]);
        assert_eq!(&rgba[8..], &[0, 0, 255, 255, 255, 255, 0, 128]);
    }

    #[test]
    fn truncated_stream_keeps_rows_and_transparent_rest() {
        // 1x4 RGBA with incompressible-ish rows, IDAT cut in half.
        let mut raw = Vec::new();
        for row in 0..4u8 {
            raw.push(0);
            raw.extend_from_slice(&[row * 60, 10, 20, 255]);
        }
        let mut bytes = png(1, 4, 8, 6, &[], &raw);
        let keep = bytes.len() - 30;
        bytes.truncate(keep);
        let (rgba, _, _) = decode_png_salvage(&bytes, 100).unwrap();
        assert_eq!(&rgba[..4], &[0, 10, 20, 255]);
    }

    #[test]
    fn invalid_filter_byte_reads_row_unfiltered() {
        let raw = [0, 10, 20, 30, 255, 0xff, 40, 50, 60, 255];
        let bytes = png(1, 2, 8, 6, &[], &raw);
        let (rgba, _, _) = decode_png_salvage(&bytes, 100).unwrap();
        assert_eq!(&rgba[4..], &[40, 50, 60, 255]);
    }

    #[test]
    fn filters_unfilter() {
        // Row 1 Sub, row 2 Up against row 1's reconstruction.
        let raw = [
            1, 100, 0, 0, 255, 10, 20, 30, 0, //
            2, 1, 2, 3, 0, 4, 5, 6, 0,
        ];
        let bytes = png(2, 2, 8, 6, &[], &raw);
        let (rgba, _, _) = decode_png_salvage(&bytes, 100).unwrap();
        assert_eq!(&rgba[..8], &[100, 0, 0, 255, 110, 20, 30, 255]);
        assert_eq!(&rgba[8..], &[101, 2, 3, 255, 114, 25, 36, 255]);
    }

    #[test]
    fn palette_and_trns_expand() {
        let mut extra = chunk(b"PLTE", &[255, 0, 0, 0, 0, 255]);
        extra.extend(chunk(b"tRNS", &[128]));
        let bytes = png(2, 1, 8, 3, &extra, &[0, 0, 1]);
        let (rgba, _, _) = decode_png_salvage(&bytes, 100).unwrap();
        assert_eq!(rgba, [255, 0, 0, 128, 0, 0, 255, 255]);
    }

    #[test]
    fn sub_byte_gray_and_16_bit_rgb_expand() {
        // 4 pixels of 2-bit gray: 0,1,2,3.
        let bytes = png(4, 1, 2, 0, &[], &[0, 0b00_01_10_11]);
        let (rgba, _, _) = decode_png_salvage(&bytes, 100).unwrap();
        assert_eq!(
            rgba,
            [
                0, 0, 0, 255, 85, 85, 85, 255, 170, 170, 170, 255, 255, 255, 255, 255
            ]
        );
        let raw = [0, 0x12, 0x34, 0xab, 0xcd, 0xff, 0x00];
        let bytes = png(1, 1, 16, 2, &[], &raw);
        let (rgba, _, _) = decode_png_salvage(&bytes, 100).unwrap();
        assert_eq!(rgba, [0x12, 0xab, 0xff, 255]);
    }

    #[test]
    fn interlaced_rows_scatter_to_pixels() {
        // 8x8 gray, value = x + 8y, Adam7 passes written by hand.
        let passes = [
            (0, 0, 8, 8),
            (4, 0, 8, 8),
            (0, 4, 4, 8),
            (2, 0, 4, 4),
            (0, 2, 2, 4),
            (1, 0, 2, 2),
            (0, 1, 1, 2),
        ];
        let mut raw = Vec::new();
        for (x0, y0, dx, dy) in passes {
            let mut y = y0;
            while y < 8 {
                raw.push(0);
                let mut x = x0;
                while x < 8 {
                    raw.push((x + 8 * y) as u8);
                    x += dx;
                }
                y += dy;
            }
        }
        let mut ihdr = 8u32.to_be_bytes().to_vec();
        ihdr.extend_from_slice(&8u32.to_be_bytes());
        ihdr.extend_from_slice(&[8, 0, 0, 0, 1]);
        let mut bytes = SIGNATURE.to_vec();
        bytes.extend(chunk(b"IHDR", &ihdr));
        bytes.extend(chunk(b"IDAT", &zlib(&raw)));
        bytes.extend(chunk(b"IEND", &[]));
        let (rgba, _, _) = decode_png_salvage(&bytes, 100).unwrap();
        for y in 0..8usize {
            for x in 0..8usize {
                let at = (y * 8 + x) * 4;
                assert_eq!(rgba[at], (x + 8 * y) as u8, "pixel {x},{y}");
                assert_eq!(rgba[at + 3], 255);
            }
        }
    }

    #[test]
    fn declared_size_past_cap_refuses() {
        let bytes = png(100, 100, 8, 6, &[], &[0; 8]);
        assert!(decode_png_salvage(&bytes, 9_999).is_none());
        assert_eq!(png_declared_size(&bytes), Some((100, 100)));
        assert!(decode_png_salvage(b"not a png", 100).is_none());
    }
}

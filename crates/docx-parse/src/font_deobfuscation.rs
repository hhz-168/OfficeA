//! Port of `packages/docx/src/utils/fontDeobfuscation.ts`
//! (ECMA-376 Part 4 §2.8.1 embedded-font XOR obfuscation).

const HEADER_LENGTH: usize = 32;
const KEY_LENGTH: usize = 16;

fn font_key_to_reversed_bytes(font_key: &str) -> Option<[u8; KEY_LENGTH]> {
    let hex: Vec<u8> = font_key.bytes().filter(|b| b.is_ascii_hexdigit()).collect();
    if hex.len() != KEY_LENGTH * 2 {
        return None;
    }
    let mut reversed = [0u8; KEY_LENGTH];
    for i in 0..KEY_LENGTH {
        let pair = std::str::from_utf8(&hex[i * 2..i * 2 + 2]).ok()?;
        reversed[KEY_LENGTH - 1 - i] = u8::from_str_radix(pair, 16).ok()?;
    }
    Some(reversed)
}

pub fn is_valid_font_key(font_key: Option<&str>) -> bool {
    match font_key {
        Some(key) if !key.is_empty() => font_key_to_reversed_bytes(key).is_some(),
        _ => false,
    }
}

/// XORs the first 32 bytes with the reversed GUID key; the same operation
/// obfuscates and de-obfuscates. The input is not mutated.
pub fn deobfuscate_font(data: &[u8], font_key: &str) -> Result<Vec<u8>, String> {
    let key = font_key_to_reversed_bytes(font_key)
        .ok_or_else(|| format!("Invalid embedded-font key: \"{font_key}\""))?;
    let mut out = data.to_vec();
    for (i, byte) in out.iter_mut().take(HEADER_LENGTH).enumerate() {
        *byte ^= key[i % KEY_LENGTH];
    }
    Ok(out)
}

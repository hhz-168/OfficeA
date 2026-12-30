//! Rust ports of `packages/docx/src/utils/{units,xmlText,sanitizeHref}.ts`,
//! reproducing JS semantics where they differ from Rust defaults
//! (`Math.round` half toward +inf, `NaN`-propagating min/max, JS number
//! formatting, UTF-16 lone-surrogate stripping in `xmlText`).
//! TS call sites are served synchronously by the resident WASM facade
//! (`packages/docx/src/wasm/pureUtils.ts`); parity is pinned by
//! `tests/pure_utils_parity.rs` against the frozen golden JSON.

/// Pixels per inch at the standard 96 DPI assumption (`PIXELS_PER_INCH`).
pub const PIXELS_PER_INCH: f64 = 96.0;
/// Twips per inch (`TWIPS_PER_INCH`).
pub const TWIPS_PER_INCH: f64 = 1440.0;
/// Automatic paragraph spacing in px (`AUTO_PARAGRAPH_SPACING_PX`).
pub const AUTO_PARAGRAPH_SPACING_PX: f64 = 14.0;

const EMUS_PER_INCH: f64 = 914_400.0;
const POINTS_PER_INCH: f64 = 72.0;
const HALF_POINTS_PER_INCH: f64 = 144.0;
const EIGHTHS_PER_INCH: f64 = 576.0;

/// JS `Math.round`: round half toward positive infinity.
/// `NaN` and infinities pass through, as in JS.
pub(crate) fn js_round(value: f64) -> f64 {
    // floor(x + 0.5) is exact for |x| < 2^52; beyond that x is already
    // integral in f64, and JS returns it unchanged.
    if value.abs() >= 4_503_599_627_370_496.0 {
        return value;
    }
    let rounded = (value + 0.5).floor();
    if rounded == 0.0 && value.is_sign_negative() {
        -0.0
    } else {
        rounded
    }
}

/// JS `Math.max`: propagates `NaN`.
pub(crate) fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == 0.0 && b == 0.0 {
        // Math.max(-0, +0) === +0
        if a.is_sign_positive() || b.is_sign_positive() {
            0.0
        } else {
            -0.0
        }
    } else {
        a.max(b)
    }
}

/// JS `Math.min`: propagates `NaN`.
pub(crate) fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == 0.0 && b == 0.0 {
        // Math.min(-0, +0) === -0
        if a.is_sign_negative() || b.is_sign_negative() {
            -0.0
        } else {
            0.0
        }
    } else {
        a.min(b)
    }
}

pub fn emu_to_pixels(emu: Option<f64>) -> f64 {
    match emu {
        None => 0.0,
        Some(value) if value.is_nan() => 0.0,
        Some(value) => js_round((value * PIXELS_PER_INCH) / EMUS_PER_INCH),
    }
}

pub fn pixels_to_emu(px: f64) -> f64 {
    js_round((px / PIXELS_PER_INCH) * EMUS_PER_INCH)
}

pub fn points_to_pixels(points: f64) -> f64 {
    (points / POINTS_PER_INCH) * PIXELS_PER_INCH
}

pub fn twips_to_pixels(twips: f64) -> f64 {
    (twips / TWIPS_PER_INCH) * PIXELS_PER_INCH
}

pub fn pixels_to_twips(px: f64) -> f64 {
    (px / PIXELS_PER_INCH) * TWIPS_PER_INCH
}

pub fn emu_to_twips(emu: f64) -> f64 {
    js_round((emu / EMUS_PER_INCH) * TWIPS_PER_INCH)
}

pub fn twips_to_emu(twips: f64) -> f64 {
    js_round((twips / TWIPS_PER_INCH) * EMUS_PER_INCH)
}

pub fn half_points_to_pixels(half_points: f64) -> f64 {
    (half_points / HALF_POINTS_PER_INCH) * PIXELS_PER_INCH
}

pub fn half_points_to_points(half_points: f64) -> f64 {
    half_points / 2.0
}

pub fn points_to_half_points(points: f64) -> f64 {
    points * 2.0
}

pub fn eighths_to_pixels(eighths: f64) -> f64 {
    (eighths / EIGHTHS_PER_INCH) * PIXELS_PER_INCH
}

/// `roundPixels` (default `decimalPlaces` is 2 in TS).
pub fn round_pixels(px: f64, decimal_places: f64) -> f64 {
    let factor = 10f64.powf(decimal_places);
    js_round(px * factor) / factor
}

/// `clamp`: `Math.min(Math.max(value, min), max)`, `NaN`-propagating.
pub fn clamp(value: f64, min: f64, max: f64) -> f64 {
    js_min(js_max(value, min), max)
}

/// `formatPx`: `` `${roundPixels(px)}px` `` with JS number formatting.
pub fn format_px(px: f64) -> String {
    let rounded = round_pixels(px, 2.0);
    if rounded.is_nan() {
        return "NaNpx".to_owned();
    }
    if rounded.is_infinite() {
        return if rounded > 0.0 {
            "Infinitypx".to_owned()
        } else {
            "-Infinitypx".to_owned()
        };
    }
    let mut buffer = ryu_js::Buffer::new();
    format!("{}px", buffer.format_finite(rounded))
}

fn is_forbidden_xml_char(c: char) -> bool {
    matches!(c,
        '\u{0000}'..='\u{0008}'
        | '\u{000B}'
        | '\u{000C}'
        | '\u{000E}'..='\u{001F}'
        | '\u{FFFE}'
        | '\u{FFFF}')
}

/// `xmlText`: strip characters that are invalid in XML 1.0.
/// Lone surrogates cannot occur in a `&str`; see [`xml_text_utf16`].
pub fn xml_text(value: &str) -> String {
    if value.chars().any(is_forbidden_xml_char) {
        value
            .chars()
            .filter(|c| !is_forbidden_xml_char(*c))
            .collect()
    } else {
        value.to_owned()
    }
}

/// `xmlText` at a UTF-16 boundary, matching the JS original code unit
/// for code unit: forbidden controls, `U+FFFE`/`U+FFFF`, and lone
/// surrogates are removed; valid surrogate pairs are kept.
pub fn xml_text_utf16(value: &[u16]) -> Vec<u16> {
    let mut out = Vec::with_capacity(value.len());
    let mut i = 0;
    while i < value.len() {
        let unit = value[i];
        if (0xD800..0xDC00).contains(&unit) {
            // High surrogate: keep only as part of a valid pair.
            if i + 1 < value.len() && (0xDC00..0xE000).contains(&value[i + 1]) {
                out.push(unit);
                out.push(value[i + 1]);
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        let forbidden = unit <= 0x0008
            || unit == 0x000B
            || unit == 0x000C
            || (0x000E..=0x001F).contains(&unit)
            || (0xDC00..0xE000).contains(&unit) // lone low surrogate
            || unit == 0xFFFE
            || unit == 0xFFFF;
        if !forbidden {
            out.push(unit);
        }
        i += 1;
    }
    out
}

/// `sanitizeHref` as used by docx (`packages/docx/src/utils/sanitizeHref.ts`,
/// delegating to `shared/safeHref.ts` with default options): relative
/// and fragment hrefs are kept, only `http`, `https`, `mailto`, `tel`
/// and `ftp` schemes are allowed, and the original href (not the
/// preprocessed probe) is returned unchanged.
///
/// The `relative: false` / custom-protocols variants used by PPTX and
/// XLSX are intentionally not ported yet; they need URL parsing parity.
pub fn sanitize_href(href: Option<&str>) -> Option<&str> {
    let href = href?;
    if href.is_empty() {
        return None;
    }
    // URL preprocessing probe: drop tab/LF/CR anywhere, then strip
    // leading C0 controls and space, so `java\tscript:` and
    // `\x01javascript:` cannot smuggle a scheme past the check.
    let probe: String = href
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .collect();
    let probe = probe.trim_start_matches(|c: char| c <= '\u{0020}');
    if probe.is_empty() {
        return None;
    }
    match scheme_of(probe) {
        None => Some(href),
        Some(scheme) => {
            let allowed = ["http", "https", "mailto", "tel", "ftp"]
                .iter()
                .any(|allowed| scheme.eq_ignore_ascii_case(allowed));
            if allowed { Some(href) } else { None }
        }
    }
}

/// JS `/^[a-z][a-z0-9+.-]*:/i` — returns the scheme without the colon.
fn scheme_of(probe: &str) -> Option<&str> {
    let bytes = probe.as_bytes();
    if bytes.is_empty() || !bytes[0].is_ascii_alphabetic() {
        return None;
    }
    let mut end = 1;
    while end < bytes.len()
        && (bytes[end].is_ascii_alphanumeric() || matches!(bytes[end], b'+' | b'-' | b'.'))
    {
        end += 1;
    }
    if end < bytes.len() && bytes[end] == b':' {
        Some(&probe[..end])
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// WASM exports (stage 2-3 resident facade, D7: `pure_` prefix, tail of this
// module, `feature = "wasm"` gate). Because `docx-edit`'s `wasm` feature
// includes `docx-parse/wasm`, these appear in both the parse and edit glue;
// the TS facade (`packages/docx/src/wasm/pureUtils.ts`) routes resident-first.
// Marshalling: numeric f64 passthrough; `xmlText` crosses as UTF-16 code
// units so lone surrogates are removed (not U+FFFD); `sanitizeHref` returns
// only the allow/deny verdict so the facade can return the original string.
// ---------------------------------------------------------------------------

#[cfg(feature = "wasm")]
use wasm_bindgen::prelude::*;

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_emu_to_pixels(emu: Option<f64>) -> f64 {
    emu_to_pixels(emu)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_pixels_to_emu(px: f64) -> f64 {
    pixels_to_emu(px)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_points_to_pixels(points: f64) -> f64 {
    points_to_pixels(points)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_twips_to_pixels(twips: f64) -> f64 {
    twips_to_pixels(twips)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_pixels_to_twips(px: f64) -> f64 {
    pixels_to_twips(px)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_emu_to_twips(emu: f64) -> f64 {
    emu_to_twips(emu)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_twips_to_emu(twips: f64) -> f64 {
    twips_to_emu(twips)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_half_points_to_pixels(half_points: f64) -> f64 {
    half_points_to_pixels(half_points)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_half_points_to_points(half_points: f64) -> f64 {
    half_points_to_points(half_points)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_points_to_half_points(points: f64) -> f64 {
    points_to_half_points(points)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_eighths_to_pixels(eighths: f64) -> f64 {
    eighths_to_pixels(eighths)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_round_pixels(px: f64, decimal_places: f64) -> f64 {
    round_pixels(px, decimal_places)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_clamp(value: f64, min: f64, max: f64) -> f64 {
    clamp(value, min, max)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_format_px(px: f64) -> String {
    format_px(px)
}

#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_xml_text_utf16(value: &[u16]) -> Vec<u16> {
    xml_text_utf16(value)
}

/// Allow/deny verdict for `sanitizeHref`; the facade returns the original
/// href string unchanged when allowed.
#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn pure_sanitize_href_allowed(href: &str) -> bool {
    sanitize_href(Some(href)).is_some()
}

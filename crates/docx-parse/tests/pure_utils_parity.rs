//! Parity against the frozen golden JSON
//! (`tests/fixtures/pure-utils-golden.json`, 3,659 cases).
//!
//! Provenance: generated from the TS originals
//! (`packages/docx/src/utils/{units,xmlText,sanitizeHref}.ts`) with a
//! fixed-seed generator before those implementations were deleted in the
//! resident-facade switch (stage 2-3). The golden is now the source of
//! truth; do not regenerate it from the Rust port or the facade.

use docx_parse::pure_utils::*;
use serde_json::Value;

fn golden() -> Value {
    serde_json::from_str(include_str!("fixtures/pure-utils-golden.json")).expect("golden json")
}

fn from_bits(hex: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(hex, 16).expect("f64 bits"))
}

fn pairs<'a>(value: &'a Value, key: &str) -> &'a Vec<Value> {
    value[key].as_array().expect("array")
}

#[test]
fn numeric_utils_match_ts_bit_for_bit() {
    let golden = golden();
    type Unary = fn(f64) -> f64;
    let unary: [(&str, Unary); 11] = [
        ("pixelsToEmu", pixels_to_emu),
        ("pointsToPixels", points_to_pixels),
        ("twipsToPixels", twips_to_pixels),
        ("pixelsToTwips", pixels_to_twips),
        ("emuToTwips", emu_to_twips),
        ("twipsToEmu", twips_to_emu),
        ("halfPointsToPixels", half_points_to_pixels),
        ("halfPointsToPoints", half_points_to_points),
        ("pointsToHalfPoints", points_to_half_points),
        ("eighthsToPixels", eighths_to_pixels),
        ("emuToPixels", |n| emu_to_pixels(Some(n))),
    ];
    let mut checked = 0;
    for (name, f) in unary {
        for pair in pairs(&golden["numeric"], name) {
            let input = from_bits(pair[0].as_str().unwrap());
            let expected = from_bits(pair[1].as_str().unwrap());
            let actual = f(input);
            assert_eq!(
                actual.to_bits(),
                expected.to_bits(),
                "{name}({input}) = {actual}, TS gave {expected}"
            );
            checked += 1;
        }
    }
    assert_eq!(emu_to_pixels(None), 0.0);
    for pair in pairs(&golden["numeric"], "roundPixels") {
        let mut args = pair[0].as_str().unwrap().split(',').map(from_bits);
        let (px, dp) = (args.next().unwrap(), args.next().unwrap());
        let expected = from_bits(pair[1].as_str().unwrap());
        assert_eq!(
            round_pixels(px, dp).to_bits(),
            expected.to_bits(),
            "roundPixels({px}, {dp})"
        );
        checked += 1;
    }
    for key in ["clamp", "clampNaN"] {
        for pair in pairs(&golden["numeric"], key) {
            let args: Vec<f64> = pair[0]
                .as_str()
                .unwrap()
                .split(',')
                .map(from_bits)
                .collect();
            let expected = from_bits(pair[1].as_str().unwrap());
            assert_eq!(
                clamp(args[0], args[1], args[2]).to_bits(),
                expected.to_bits(),
                "clamp({args:?})"
            );
            checked += 1;
        }
    }
    assert!(checked > 3_000, "checked {checked}");
}

#[test]
fn format_px_matches_ts() {
    let golden = golden();
    for pair in pairs(&golden, "formatPx") {
        let input = from_bits(pair[0].as_str().unwrap());
        assert_eq!(
            format_px(input),
            pair[1].as_str().unwrap(),
            "formatPx({input})"
        );
    }
}

#[test]
fn xml_text_matches_ts_utf16() {
    let golden = golden();
    let units = |value: &Value| -> Vec<u16> {
        value
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_u64().unwrap() as u16)
            .collect()
    };
    for pair in pairs(&golden, "xml") {
        let input = units(&pair[0]);
        let expected = units(&pair[1]);
        assert_eq!(xml_text_utf16(&input), expected, "xmlText({input:04x?})");
        if let Ok(text) = String::from_utf16(&input) {
            assert_eq!(xml_text(&text), String::from_utf16(&expected).unwrap());
        }
    }
}

#[test]
fn sanitize_href_matches_ts() {
    let golden = golden();
    for pair in pairs(&golden, "href") {
        let input = pair[0].as_str();
        let expected = pair[1].as_str();
        assert_eq!(sanitize_href(input), expected, "sanitizeHref({input:?})");
    }
}

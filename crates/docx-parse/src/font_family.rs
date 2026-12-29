//! Rust port of `packages/docx/src/utils/fontFamilyMerge.ts`.
//! `None` fields model absent/`undefined` TS properties; non-paired keys
//! other than `hint` travel in `extra`. TS call sites stay until a
//! resident WASM facade can serve them synchronously; parity is pinned
//! by `tests/color_font_parity.rs`.

use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FontFamily {
    pub ascii: Option<String>,
    pub h_ansi: Option<String>,
    pub east_asia: Option<String>,
    pub cs: Option<String>,
    pub ascii_theme: Option<String>,
    pub h_ansi_theme: Option<String>,
    pub east_asia_theme: Option<String>,
    pub cs_theme: Option<String>,
    pub hint: Option<String>,
    pub extra: Vec<(String, Value)>,
}

/// Merge two `<w:rFonts>` references per ECMA-376 §17.3.2.27: when the
/// source touches either side of an explicit/theme pair, both sides are
/// replaced from the source so a stale theme reference cannot leak
/// through and override an explicit name.
pub fn merge_font_family(target: Option<&FontFamily>, source: &FontFamily) -> FontFamily {
    let mut result = target.cloned().unwrap_or_default();
    let pairs: [(
        fn(&FontFamily) -> &Option<String>,
        fn(&mut FontFamily) -> &mut Option<String>,
        fn(&FontFamily) -> &Option<String>,
        fn(&mut FontFamily) -> &mut Option<String>,
    ); 4] = [
        (
            |f| &f.ascii,
            |f| &mut f.ascii,
            |f| &f.ascii_theme,
            |f| &mut f.ascii_theme,
        ),
        (
            |f| &f.h_ansi,
            |f| &mut f.h_ansi,
            |f| &f.h_ansi_theme,
            |f| &mut f.h_ansi_theme,
        ),
        (
            |f| &f.east_asia,
            |f| &mut f.east_asia,
            |f| &f.east_asia_theme,
            |f| &mut f.east_asia_theme,
        ),
        (
            |f| &f.cs,
            |f| &mut f.cs,
            |f| &f.cs_theme,
            |f| &mut f.cs_theme,
        ),
    ];
    for (explicit, explicit_mut, theme, theme_mut) in pairs {
        if explicit(source).is_some() || theme(source).is_some() {
            *explicit_mut(&mut result) = explicit(source).clone();
            *theme_mut(&mut result) = theme(source).clone();
        }
    }
    if source.hint.is_some() {
        result.hint = source.hint.clone();
    }
    for (key, value) in &source.extra {
        if let Some(existing) = result.extra.iter_mut().find(|(k, _)| k == key) {
            existing.1 = value.clone();
        } else {
            result.extra.push((key.clone(), value.clone()));
        }
    }
    result
}

//! Port of `packages/docx/src/utils/fontResolver.ts`, including the
//! `resolveWordFamilySubstitute` table from `packages/fonts/src/substitutes.ts`
//! that it depends on. Prototype-chain lookups in `resolveFontFamily`
//! (e.g. `"toString"`, where JS reads a function off `Object.prototype` and
//! then throws on the missing fallback stack) are not replicated; such names
//! take the unmapped path. `has_google_font_equivalent` does replicate the
//! `in` operator, prototype names included.

use serde_json::Value;

use crate::color::{is_js_whitespace_char, js_trim};

pub const DEFAULT_SINGLE_LINE_RATIO: f64 = 1.15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontCategory {
    SansSerif,
    Serif,
    Monospace,
    Cursive,
    Fantasy,
    SystemUi,
}

impl FontCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            FontCategory::SansSerif => "sans-serif",
            FontCategory::Serif => "serif",
            FontCategory::Monospace => "monospace",
            FontCategory::Cursive => "cursive",
            FontCategory::Fantasy => "fantasy",
            FontCategory::SystemUi => "system-ui",
        }
    }

    fn default_fallback(self) -> &'static str {
        match self {
            FontCategory::SansSerif => "Arial, Helvetica, sans-serif",
            FontCategory::Serif => "Times New Roman, Times, serif",
            FontCategory::Monospace => "Courier New, Courier, monospace",
            FontCategory::Cursive => "cursive",
            FontCategory::Fantasy => "fantasy",
            FontCategory::SystemUi => "system-ui, sans-serif",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedFont {
    pub google_font: Option<String>,
    pub css_fallback: String,
    pub original_font: String,
    pub has_google_equivalent: bool,
    pub single_line_ratio: f64,
}

#[allow(dead_code)]
struct FontMapping {
    category: FontCategory,
    fallback_stack: &'static [&'static str],
    single_line_ratio: f64,
}

const FONT_MAPPINGS: &[(&str, FontMapping)] = &[
    (
        "calibri",
        FontMapping {
            category: FontCategory::SansSerif,
            fallback_stack: &["Calibri", "Carlito", "Arial", "Helvetica", "sans-serif"],
            single_line_ratio: 1.2207,
        },
    ),
    (
        "cambria",
        FontMapping {
            category: FontCategory::Serif,
            fallback_stack: &["Cambria", "Caladea", "Georgia", "serif"],
            single_line_ratio: 1.2676,
        },
    ),
    (
        "arial",
        FontMapping {
            category: FontCategory::SansSerif,
            fallback_stack: &["Arial", "Arimo", "Helvetica", "sans-serif"],
            single_line_ratio: 1.1172,
        },
    ),
    (
        "times new roman",
        FontMapping {
            category: FontCategory::Serif,
            fallback_stack: &["Times New Roman", "Tinos", "Times", "serif"],
            single_line_ratio: 1.1074,
        },
    ),
    (
        "courier new",
        FontMapping {
            category: FontCategory::Monospace,
            fallback_stack: &["Courier New", "Cousine", "Courier", "monospace"],
            single_line_ratio: 1.1328,
        },
    ),
    (
        "georgia",
        FontMapping {
            category: FontCategory::Serif,
            fallback_stack: &["Georgia", "Gelasio", "Times New Roman", "serif"],
            single_line_ratio: 1.1362,
        },
    ),
    (
        "verdana",
        FontMapping {
            category: FontCategory::SansSerif,
            fallback_stack: &["Verdana", "Open Sans", "Arial", "sans-serif"],
            single_line_ratio: 1.2153,
        },
    ),
    (
        "tahoma",
        FontMapping {
            category: FontCategory::SansSerif,
            fallback_stack: &["Tahoma", "Open Sans", "Arial", "sans-serif"],
            single_line_ratio: 1.2075,
        },
    ),
    (
        "trebuchet ms",
        FontMapping {
            category: FontCategory::SansSerif,
            fallback_stack: &["Trebuchet MS", "Fira Sans", "Arial", "sans-serif"],
            single_line_ratio: 1.1431,
        },
    ),
    (
        "comic sans ms",
        FontMapping {
            category: FontCategory::Cursive,
            fallback_stack: &["Comic Sans MS", "Comic Neue", "cursive"],
            single_line_ratio: 1.3936,
        },
    ),
    (
        "impact",
        FontMapping {
            category: FontCategory::SansSerif,
            fallback_stack: &["Impact", "Anton", "Arial Black", "sans-serif"],
            single_line_ratio: 1.2197,
        },
    ),
    (
        "palatino linotype",
        FontMapping {
            category: FontCategory::Serif,
            fallback_stack: &[
                "Palatino Linotype",
                "EB Garamond",
                "Palatino",
                "Georgia",
                "serif",
            ],
            single_line_ratio: 1.0259,
        },
    ),
    (
        "book antiqua",
        FontMapping {
            category: FontCategory::Serif,
            fallback_stack: &[
                "Book Antiqua",
                "EB Garamond",
                "Palatino",
                "Georgia",
                "serif",
            ],
            single_line_ratio: 1.0259,
        },
    ),
    (
        "garamond",
        FontMapping {
            category: FontCategory::Serif,
            fallback_stack: &["Garamond", "EB Garamond", "Georgia", "serif"],
            single_line_ratio: 1.068,
        },
    ),
    (
        "century gothic",
        FontMapping {
            category: FontCategory::SansSerif,
            fallback_stack: &["Century Gothic", "Questrial", "Arial", "sans-serif"],
            single_line_ratio: 1.1611,
        },
    ),
    (
        "lucida sans",
        FontMapping {
            category: FontCategory::SansSerif,
            fallback_stack: &["Lucida Sans", "Open Sans", "Arial", "sans-serif"],
            single_line_ratio: 1.1655,
        },
    ),
    (
        "lucida console",
        FontMapping {
            category: FontCategory::Monospace,
            fallback_stack: &["Lucida Console", "Inconsolata", "Courier New", "monospace"],
            single_line_ratio: 1.1387,
        },
    ),
    (
        "consolas",
        FontMapping {
            category: FontCategory::Monospace,
            fallback_stack: &[
                "Consolas",
                "Inconsolata",
                "Cousine",
                "Courier New",
                "monospace",
            ],
            single_line_ratio: 1.1626,
        },
    ),
    (
        "ms mincho",
        FontMapping {
            category: FontCategory::Serif,
            fallback_stack: &["MS Mincho", "Noto Serif JP", "serif"],
            single_line_ratio: 1.15,
        },
    ),
    (
        "ｍｓ 明朝",
        FontMapping {
            category: FontCategory::Serif,
            fallback_stack: &["MS Mincho", "ＭＳ 明朝", "Noto Serif JP", "serif"],
            single_line_ratio: 1.15,
        },
    ),
    (
        "ｍｓ ｐ明朝",
        FontMapping {
            category: FontCategory::Serif,
            fallback_stack: &["MS PMincho", "ＭＳ Ｐ明朝", "Noto Serif JP", "serif"],
            single_line_ratio: 1.15,
        },
    ),
    (
        "ms gothic",
        FontMapping {
            category: FontCategory::SansSerif,
            fallback_stack: &["MS Gothic", "Noto Sans JP", "sans-serif"],
            single_line_ratio: 1.15,
        },
    ),
    (
        "ｍｓ ゴシック",
        FontMapping {
            category: FontCategory::SansSerif,
            fallback_stack: &["MS Gothic", "ＭＳ ゴシック", "Noto Sans JP", "sans-serif"],
            single_line_ratio: 1.15,
        },
    ),
    (
        "ｍｓ ｐゴシック",
        FontMapping {
            category: FontCategory::SansSerif,
            fallback_stack: &[
                "MS PGothic",
                "ＭＳ Ｐゴシック",
                "Noto Sans JP",
                "sans-serif",
            ],
            single_line_ratio: 1.15,
        },
    ),
    (
        "simhei",
        FontMapping {
            category: FontCategory::SansSerif,
            fallback_stack: &["SimHei", "Noto Sans SC", "sans-serif"],
            single_line_ratio: 1.15,
        },
    ),
    (
        "simsun",
        FontMapping {
            category: FontCategory::Serif,
            fallback_stack: &["SimSun", "Noto Serif SC", "serif"],
            single_line_ratio: 1.15,
        },
    ),
    (
        "malgun gothic",
        FontMapping {
            category: FontCategory::SansSerif,
            fallback_stack: &["Malgun Gothic", "Noto Sans KR", "sans-serif"],
            single_line_ratio: 1.15,
        },
    ),
    (
        "宋体",
        FontMapping {
            category: FontCategory::Serif,
            fallback_stack: &["SimSun", "宋体", "Noto Serif SC", "serif"],
            single_line_ratio: 1.15,
        },
    ),
    (
        "黑体",
        FontMapping {
            category: FontCategory::SansSerif,
            fallback_stack: &["SimHei", "黑体", "Noto Sans SC", "sans-serif"],
            single_line_ratio: 1.15,
        },
    ),
    (
        "微软雅黑",
        FontMapping {
            category: FontCategory::SansSerif,
            fallback_stack: &["Microsoft YaHei", "微软雅黑", "Noto Sans SC", "sans-serif"],
            single_line_ratio: 1.15,
        },
    ),
    (
        "等线",
        FontMapping {
            category: FontCategory::SansSerif,
            fallback_stack: &["DengXian", "等线", "Noto Sans SC", "sans-serif"],
            single_line_ratio: 1.15,
        },
    ),
    (
        "仿宋",
        FontMapping {
            category: FontCategory::Serif,
            fallback_stack: &["FangSong", "仿宋", "Noto Serif SC", "serif"],
            single_line_ratio: 1.15,
        },
    ),
    (
        "楷体",
        FontMapping {
            category: FontCategory::Serif,
            fallback_stack: &["KaiTi", "楷体", "Noto Serif SC", "serif"],
            single_line_ratio: 1.15,
        },
    ),
    (
        "新細明體",
        FontMapping {
            category: FontCategory::Serif,
            fallback_stack: &["PMingLiU", "新細明體", "Noto Serif TC", "serif"],
            single_line_ratio: 1.15,
        },
    ),
    (
        "細明體",
        FontMapping {
            category: FontCategory::Serif,
            fallback_stack: &["MingLiU", "細明體", "Noto Serif TC", "serif"],
            single_line_ratio: 1.15,
        },
    ),
    (
        "微軟正黑體",
        FontMapping {
            category: FontCategory::SansSerif,
            fallback_stack: &[
                "Microsoft JhengHei",
                "微軟正黑體",
                "Noto Sans TC",
                "sans-serif",
            ],
            single_line_ratio: 1.15,
        },
    ),
    (
        "標楷體",
        FontMapping {
            category: FontCategory::Serif,
            fallback_stack: &["DFKai-SB", "標楷體", "Noto Serif TC", "serif"],
            single_line_ratio: 1.15,
        },
    ),
    (
        "맑은 고딕",
        FontMapping {
            category: FontCategory::SansSerif,
            fallback_stack: &["Malgun Gothic", "맑은 고딕", "Noto Sans KR", "sans-serif"],
            single_line_ratio: 1.15,
        },
    ),
    (
        "굴림",
        FontMapping {
            category: FontCategory::SansSerif,
            fallback_stack: &["Gulim", "굴림", "Noto Sans KR", "sans-serif"],
            single_line_ratio: 1.15,
        },
    ),
    (
        "돋움",
        FontMapping {
            category: FontCategory::SansSerif,
            fallback_stack: &["Dotum", "돋움", "Noto Sans KR", "sans-serif"],
            single_line_ratio: 1.15,
        },
    ),
    (
        "바탕",
        FontMapping {
            category: FontCategory::Serif,
            fallback_stack: &["Batang", "바탕", "Noto Serif KR", "serif"],
            single_line_ratio: 1.15,
        },
    ),
    (
        "궁서",
        FontMapping {
            category: FontCategory::Serif,
            fallback_stack: &["Gungsuh", "궁서", "Noto Serif KR", "serif"],
            single_line_ratio: 1.15,
        },
    ),
];

const CJK_FONT_ALIASES: &[(&str, &str)] = &[
    ("microsoft yahei", "微软雅黑"),
    ("dengxian", "等线"),
    ("fangsong", "仿宋"),
    ("kaiti", "楷体"),
    ("pmingliu", "新細明體"),
    ("mingliu", "細明體"),
    ("microsoft jhenghei", "微軟正黑體"),
    ("dfkai-sb", "標楷體"),
    ("gulim", "굴림"),
    ("dotum", "돋움"),
    ("batang", "바탕"),
    ("gungsuh", "궁서"),
    ("meiryo", "ms gothic"),
    ("メイリオ", "ms gothic"),
    ("yu gothic", "ms gothic"),
    ("游ゴシック", "ms gothic"),
    ("yu mincho", "ms mincho"),
    ("游明朝", "ms mincho"),
];

pub struct WordFamilySubstitute {
    pub remote: Option<&'static str>,
    pub generic: FontCategory,
}

const WORD_FAMILY_SUBSTITUTES: &[(&str, Option<&str>, FontCategory)] = &[
    ("arial", Some("Arimo"), FontCategory::SansSerif),
    ("helvetica", Some("Arimo"), FontCategory::SansSerif),
    ("helvetica neue", Some("Arimo"), FontCategory::SansSerif),
    (
        "arial narrow",
        Some("Archivo Narrow"),
        FontCategory::SansSerif,
    ),
    (
        "arial black",
        Some("Archivo Black"),
        FontCategory::SansSerif,
    ),
    ("calibri", Some("Carlito"), FontCategory::SansSerif),
    ("calibri light", Some("Carlito"), FontCategory::SansSerif),
    ("cambria", Some("Caladea"), FontCategory::Serif),
    ("times new roman", Some("Tinos"), FontCategory::Serif),
    ("times", Some("Tinos"), FontCategory::Serif),
    ("courier new", Some("Cousine"), FontCategory::Monospace),
    ("courier", Some("Cousine"), FontCategory::Monospace),
    ("georgia", Some("Gelasio"), FontCategory::Serif),
    ("comic sans ms", Some("Comic Neue"), FontCategory::Cursive),
    ("verdana", Some("Open Sans"), FontCategory::SansSerif),
    ("tahoma", Some("Open Sans"), FontCategory::SansSerif),
    ("segoe ui", Some("Open Sans"), FontCategory::SansSerif),
    ("lucida sans", Some("Open Sans"), FontCategory::SansSerif),
    (
        "lucida sans unicode",
        Some("Open Sans"),
        FontCategory::SansSerif,
    ),
    ("lucida grande", Some("Open Sans"), FontCategory::SansSerif),
    ("trebuchet ms", Some("Fira Sans"), FontCategory::SansSerif),
    (
        "franklin gothic",
        Some("Libre Franklin"),
        FontCategory::SansSerif,
    ),
    (
        "franklin gothic book",
        Some("Libre Franklin"),
        FontCategory::SansSerif,
    ),
    (
        "franklin gothic medium",
        Some("Libre Franklin"),
        FontCategory::SansSerif,
    ),
    ("century gothic", Some("Questrial"), FontCategory::SansSerif),
    ("impact", Some("Anton"), FontCategory::SansSerif),
    ("garamond", Some("EB Garamond"), FontCategory::Serif),
    (
        "palatino linotype",
        Some("EB Garamond"),
        FontCategory::Serif,
    ),
    ("palatino", Some("EB Garamond"), FontCategory::Serif),
    ("book antiqua", Some("EB Garamond"), FontCategory::Serif),
    ("consolas", Some("Inconsolata"), FontCategory::Monospace),
    (
        "lucida console",
        Some("Inconsolata"),
        FontCategory::Monospace,
    ),
    ("monaco", Some("Fira Mono"), FontCategory::Monospace),
    ("ms mincho", Some("Noto Serif JP"), FontCategory::Serif),
    ("ms pmincho", Some("Noto Serif JP"), FontCategory::Serif),
    ("ｍｓ 明朝", Some("Noto Serif JP"), FontCategory::Serif),
    ("ｍｓ ｐ明朝", Some("Noto Serif JP"), FontCategory::Serif),
    ("yu mincho", Some("Noto Serif JP"), FontCategory::Serif),
    ("游明朝", Some("Noto Serif JP"), FontCategory::Serif),
    ("ms gothic", Some("Noto Sans JP"), FontCategory::SansSerif),
    ("ms pgothic", Some("Noto Sans JP"), FontCategory::SansSerif),
    (
        "ms ui gothic",
        Some("Noto Sans JP"),
        FontCategory::SansSerif,
    ),
    (
        "ｍｓ ゴシック",
        Some("Noto Sans JP"),
        FontCategory::SansSerif,
    ),
    (
        "ｍｓ ｐゴシック",
        Some("Noto Sans JP"),
        FontCategory::SansSerif,
    ),
    ("meiryo", Some("Noto Sans JP"), FontCategory::SansSerif),
    ("メイリオ", Some("Noto Sans JP"), FontCategory::SansSerif),
    ("yu gothic", Some("Noto Sans JP"), FontCategory::SansSerif),
    ("游ゴシック", Some("Noto Sans JP"), FontCategory::SansSerif),
    ("simsun", Some("Noto Serif SC"), FontCategory::Serif),
    ("nsimsun", Some("Noto Serif SC"), FontCategory::Serif),
    ("宋体", Some("Noto Serif SC"), FontCategory::Serif),
    ("fangsong", Some("Noto Serif SC"), FontCategory::Serif),
    ("仿宋", Some("Noto Serif SC"), FontCategory::Serif),
    ("kaiti", Some("Noto Serif SC"), FontCategory::Serif),
    ("楷体", Some("Noto Serif SC"), FontCategory::Serif),
    ("simhei", Some("Noto Sans SC"), FontCategory::SansSerif),
    ("黑体", Some("Noto Sans SC"), FontCategory::SansSerif),
    (
        "microsoft yahei",
        Some("Noto Sans SC"),
        FontCategory::SansSerif,
    ),
    ("微软雅黑", Some("Noto Sans SC"), FontCategory::SansSerif),
    ("dengxian", Some("Noto Sans SC"), FontCategory::SansSerif),
    ("等线", Some("Noto Sans SC"), FontCategory::SansSerif),
    ("pmingliu", Some("Noto Serif TC"), FontCategory::Serif),
    ("mingliu", Some("Noto Serif TC"), FontCategory::Serif),
    ("新細明體", Some("Noto Serif TC"), FontCategory::Serif),
    ("細明體", Some("Noto Serif TC"), FontCategory::Serif),
    ("dfkai-sb", Some("Noto Serif TC"), FontCategory::Serif),
    ("標楷體", Some("Noto Serif TC"), FontCategory::Serif),
    (
        "microsoft jhenghei",
        Some("Noto Sans TC"),
        FontCategory::SansSerif,
    ),
    ("微軟正黑體", Some("Noto Sans TC"), FontCategory::SansSerif),
    (
        "malgun gothic",
        Some("Noto Sans KR"),
        FontCategory::SansSerif,
    ),
    ("맑은 고딕", Some("Noto Sans KR"), FontCategory::SansSerif),
    ("gulim", Some("Noto Sans KR"), FontCategory::SansSerif),
    ("굴림", Some("Noto Sans KR"), FontCategory::SansSerif),
    ("dotum", Some("Noto Sans KR"), FontCategory::SansSerif),
    ("돋움", Some("Noto Sans KR"), FontCategory::SansSerif),
    ("batang", Some("Noto Serif KR"), FontCategory::Serif),
    ("바탕", Some("Noto Serif KR"), FontCategory::Serif),
    ("gungsuh", Some("Noto Serif KR"), FontCategory::Serif),
    ("궁서", Some("Noto Serif KR"), FontCategory::Serif),
];

pub fn resolve_word_family_substitute(family: &str) -> Option<WordFamilySubstitute> {
    let key = js_trim(family).to_lowercase();
    WORD_FAMILY_SUBSTITUTES
        .iter()
        .find(|(name, _, _)| *name == key)
        .map(|(_, remote, generic)| WordFamilySubstitute {
            remote: *remote,
            generic: *generic,
        })
}

fn detect_font_category(font_name: &str) -> FontCategory {
    let lower = font_name.to_lowercase();
    if ["mono", "courier", "consolas", "console", "code", "terminal"]
        .iter()
        .any(|needle| lower.contains(needle))
    {
        return FontCategory::Monospace;
    }
    if lower.contains("sans-serif") || lower.contains("sans serif") || lower.contains("sansserif") {
        return FontCategory::SansSerif;
    }
    if [
        "times",
        "georgia",
        "garamond",
        "palatino",
        "baskerville",
        "bodoni",
        "cambria",
        "mincho",
        "明朝",
        "明體",
        "宋",
        "ming",
        "song",
        "serif",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
    {
        return FontCategory::Serif;
    }
    if ["script", "cursive", "comic", "brush", "hand"]
        .iter()
        .any(|needle| lower.contains(needle))
    {
        return FontCategory::Cursive;
    }
    FontCategory::SansSerif
}

fn escape_quoted_font_name(font_name: &str) -> String {
    let mut out = String::with_capacity(font_name.len());
    for ch in font_name.chars() {
        match ch {
            '"' | '\\' => {
                out.push('\\');
                out.push(ch);
            }
            '\n' => out.push_str("\\a "),
            '\r' => out.push_str("\\d "),
            '\u{c}' => out.push_str("\\c "),
            _ => out.push(ch),
        }
    }
    out
}

fn quote_font_name(font_name: &str) -> String {
    if [
        "serif",
        "sans-serif",
        "monospace",
        "cursive",
        "fantasy",
        "system-ui",
    ]
    .contains(&font_name.to_lowercase().as_str())
    {
        return font_name.to_owned();
    }
    if font_name
        .chars()
        .any(|ch| is_js_whitespace_char(ch) || matches!(ch, ',' | '\'' | '"' | '(' | ')'))
    {
        return format!("\"{}\"", escape_quoted_font_name(font_name));
    }
    font_name.to_owned()
}

pub fn resolve_font_family(docx_font_name: &str) -> ResolvedFont {
    let normalized = js_trim(docx_font_name).to_lowercase();
    let key = CJK_FONT_ALIASES
        .iter()
        .find(|(name, _)| *name == normalized)
        .map_or(normalized.as_str(), |(_, target)| *target);
    if let Some((_, mapping)) = FONT_MAPPINGS.iter().find(|(name, _)| *name == key) {
        return ResolvedFont {
            google_font: resolve_word_family_substitute(&normalized)
                .and_then(|substitute| substitute.remote)
                .map(str::to_owned),
            css_fallback: mapping
                .fallback_stack
                .iter()
                .map(|name| quote_font_name(name))
                .collect::<Vec<_>>()
                .join(", "),
            original_font: docx_font_name.to_owned(),
            has_google_equivalent: true,
            single_line_ratio: mapping.single_line_ratio,
        };
    }
    let category = detect_font_category(docx_font_name);
    ResolvedFont {
        google_font: None,
        css_fallback: format!(
            "{}, {}",
            quote_font_name(docx_font_name),
            category.default_fallback()
        ),
        original_font: docx_font_name.to_owned(),
        has_google_equivalent: false,
        single_line_ratio: DEFAULT_SINGLE_LINE_RATIO,
    }
}

pub fn resolve_theme_font(theme_ref: &str, font_scheme: Option<&Value>) -> Option<String> {
    let font_scheme = font_scheme?;
    let is_major = theme_ref.to_lowercase().starts_with("major");
    let theme_font = font_scheme.get(if is_major { "majorFont" } else { "minorFont" })?;
    if theme_font.is_null() {
        return None;
    }
    let slot = |key: &str| {
        theme_font
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    let reference = theme_ref.to_lowercase();
    if reference.contains("eastasia") || reference.contains("ea") {
        return slot("ea").or_else(|| slot("latin"));
    }
    if reference.contains("cs") || reference.contains("bidi") {
        return slot("cs").or_else(|| slot("latin"));
    }
    slot("latin")
}

pub fn get_google_fonts_to_load(docx_fonts: &[String]) -> Vec<String> {
    let mut fonts: Vec<String> = Vec::new();
    for font in docx_fonts {
        if let Some(google) = resolve_font_family(font).google_font {
            if !fonts.contains(&google) {
                fonts.push(google);
            }
        }
    }
    fonts
}

pub fn build_font_family_string(fonts: &[String], category: FontCategory) -> String {
    let mut parts: Vec<String> = fonts.iter().map(|font| quote_font_name(font)).collect();
    if !parts
        .iter()
        .any(|part| part.to_lowercase() == category.as_str())
    {
        parts.push(category.as_str().to_owned());
    }
    parts.join(", ")
}

pub fn get_google_font_equivalent(docx_font_name: &str) -> Option<String> {
    resolve_font_family(docx_font_name).google_font
}

const OBJECT_PROTOTYPE_NAMES: &[&str] = &[
    "constructor",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "toString",
    "valueOf",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
    "__proto__",
];

pub fn has_google_font_equivalent(docx_font_name: &str) -> bool {
    let normalized = js_trim(docx_font_name).to_lowercase();
    FONT_MAPPINGS.iter().any(|(name, _)| *name == normalized)
        || OBJECT_PROTOTYPE_NAMES.contains(&normalized.as_str())
}

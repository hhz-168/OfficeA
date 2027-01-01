//! UAX-14 line breaks with kinsoku filtering and Unicode scalar boundaries.

use unicode_linebreak::BreakOpportunity as Uax14Opportunity;

/// One line-break opportunity.
///
/// `byte_index` is the UTF-8 byte position where the next line would start
/// (i.e. the break is *before* this index's character), matching
/// `unicode-linebreak` semantics. Always a `char` boundary. Per UAX-14 the
/// end of text is reported as a final mandatory break at `text.len()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BreakOpportunity {
    pub byte_index: usize,
    /// `true` for mandatory breaks (LF, paragraph separator, end of text),
    /// `false` for allowed (optional) break opportunities.
    pub mandatory: bool,
}

/// All UAX-14 break opportunities for `text`, in ascending byte order.
pub fn break_opportunities(text: &str) -> Vec<BreakOpportunity> {
    break_opportunities_with_kinsoku(text, true)
}

/// As [`break_opportunities`], with Word's `w:kinsoku` opt-out: when
/// `kinsoku` is false the prohibited-start/end refinement is skipped and
/// the raw UAX-14 opportunities stand.
pub fn break_opportunities_with_kinsoku(text: &str, kinsoku: bool) -> Vec<BreakOpportunity> {
    let mut opportunities: Vec<BreakOpportunity> = unicode_linebreak::linebreaks(text)
        .filter(|(byte_index, _)| !kinsoku || word_kinsoku_allows(text, *byte_index))
        .map(|(byte_index, kind)| BreakOpportunity {
            byte_index,
            mandatory: matches!(kind, Uax14Opportunity::Mandatory),
        })
        .collect();
    if !kinsoku {
        // UAX-14 itself glues closing punctuation to the preceding text, so
        // opting out of kinsoku must add the breaks Word then allows: before
        // a prohibited-start character and after a prohibited-end one.
        for (byte_index, character) in text.char_indices() {
            if byte_index == 0 {
                continue;
            }
            let previous = text[..byte_index].chars().next_back().unwrap();
            if (is_prohibited_start(character) || is_prohibited_end(previous))
                && opportunities
                    .binary_search_by_key(&byte_index, |o| o.byte_index)
                    .is_err()
            {
                opportunities.push(BreakOpportunity {
                    byte_index,
                    mandatory: false,
                });
            }
        }
        opportunities.sort_by_key(|o| o.byte_index);
    }
    opportunities
}

/// Word also allows breaks after `-` between a non-space character and an ASCII digit.
#[cfg(test)]
pub(crate) fn word_break_opportunities(text: &str) -> Vec<BreakOpportunity> {
    word_break_opportunities_for_runs(text, [text])
}

pub(crate) fn word_break_opportunities_kinsoku(text: &str, kinsoku: bool) -> Vec<BreakOpportunity> {
    word_break_opportunities_for_runs_kinsoku(text, [text], kinsoku)
}

pub(crate) fn word_break_opportunities_for_runs<'a>(
    text: &str,
    runs: impl IntoIterator<Item = &'a str>,
) -> Vec<BreakOpportunity> {
    word_break_opportunities_for_runs_kinsoku(text, runs, true)
}

pub(crate) fn word_break_opportunities_for_runs_kinsoku<'a>(
    text: &str,
    runs: impl IntoIterator<Item = &'a str>,
    kinsoku: bool,
) -> Vec<BreakOpportunity> {
    let mut opportunities = break_opportunities_with_kinsoku(text, kinsoku);
    // Word never breaks after a slash before a letter or digit (URLs and
    // `a/b` compounds move whole); UAX-14 offers the break, Word declines.
    opportunities.retain(|opportunity| {
        let index = opportunity.byte_index;
        !(index > 0
            && index < text.len()
            && text[..index].ends_with('/')
            && text[index..]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphanumeric()))
    });
    let mut extra: Vec<usize> = Vec::new();
    let mut start = 0;
    for run in runs {
        for (index, _) in run.match_indices('-') {
            let after = start + index + 1;
            if run
                .as_bytes()
                .get(index + 1)
                .is_some_and(u8::is_ascii_digit)
                && run[..index]
                    .chars()
                    .next_back()
                    .is_some_and(|c| !c.is_whitespace())
                && opportunities
                    .binary_search_by_key(&after, |o| o.byte_index)
                    .is_err()
            {
                extra.push(after);
            }
        }
        start += run.len();
    }
    if !extra.is_empty() {
        opportunities.extend(extra.into_iter().map(|byte_index| BreakOpportunity {
            byte_index,
            mandatory: false,
        }));
        opportunities.sort_by_key(|o| o.byte_index);
    }
    opportunities
}

/// Whether a line may break between `before` and `after` when they meet,
/// e.g. at the seam of two runs.
pub fn break_allowed_between(before: char, after: char) -> bool {
    if before == '/' && after.is_ascii_alphanumeric() {
        return false;
    }
    let pair: String = [before, after].iter().collect();
    break_opportunities(&pair)
        .iter()
        .any(|opportunity| opportunity.byte_index == before.len_utf8())
}

/// UAX-14 keeps a hyphen glued to the number after it, so `COVID-19` never
/// wraps. PowerPoint breaks there, as its own render of the corpus shows, so a
/// slide takes this set instead: the UAX-14 opportunities plus one after every
/// hyphen that a digit follows.
pub fn presentation_break_opportunities(text: &str) -> Vec<BreakOpportunity> {
    // PowerPoint does not break a URL at its slashes or query punctuation:
    // one that fits on its own line moves there whole, and one longer than
    // the line breaks by character instead.
    let mut url_spans: Vec<(usize, usize)> = Vec::new();
    for (index, _) in text.match_indices("://") {
        let start = text[..index]
            .rfind(char::is_whitespace)
            .map_or(0, |space| space + 1);
        let end = text[index..]
            .find(char::is_whitespace)
            .map_or(text.len(), |space| index + space);
        url_spans.push((start, end));
    }
    let mut opportunities: Vec<BreakOpportunity> = break_opportunities(text)
        .into_iter()
        .filter(|opportunity| {
            opportunity.mandatory
                || opportunity.byte_index == 0
                || opportunity.byte_index >= text.len()
                || !url_spans.iter().any(|(start, end)| {
                    opportunity.byte_index > *start && opportunity.byte_index < *end
                })
                || !matches!(
                    text[..opportunity.byte_index].chars().next_back(),
                    Some('/' | '?' | '=' | '&' | '_')
                )
        })
        .collect();
    let mut extra: Vec<usize> = Vec::new();
    for (byte_index, character) in text.char_indices() {
        if !matches!(character, '-' | '\u{2010}') {
            continue;
        }
        let after = byte_index + character.len_utf8();
        let follows_word = text[..byte_index]
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric);
        let leads_digit = text[after..]
            .chars()
            .next()
            .is_some_and(|next| next.is_ascii_digit());
        if follows_word && leads_digit {
            extra.push(after);
        }
    }
    if extra.is_empty() {
        return opportunities;
    }
    extra.retain(|index| !opportunities.iter().any(|value| value.byte_index == *index));
    opportunities.extend(extra.into_iter().map(|byte_index| BreakOpportunity {
        byte_index,
        mandatory: false,
    }));
    opportunities.sort_by_key(|value| value.byte_index);
    opportunities
}

/// Word's default East Asian prohibited-start/prohibited-end refinement.
/// UAX-14 supplies the broad opportunity set; kinsoku removes breaks that
/// would strand opening punctuation at line end or closing punctuation at
/// line start. The terminal break is always retained.
fn word_kinsoku_allows(text: &str, byte_index: usize) -> bool {
    if byte_index == 0 || byte_index >= text.len() {
        return true;
    }
    let previous = text[..byte_index].chars().next_back();
    let next = text[byte_index..].chars().next();
    !previous.is_some_and(is_prohibited_end) && !next.is_some_and(is_prohibited_start)
}

fn is_prohibited_start(ch: char) -> bool {
    matches!(
        ch,
        '!' | '%'
            | ')'
            | ','
            | '.'
            | ':'
            | ';'
            | '?'
            | ']'
            | '}'
            | '¢'
            | '°'
            | '’'
            | '”'
            | '†'
            | '‡'
            | '…'
            | '‰'
            | '′'
            | '″'
            | '℃'
            | '、'
            | '。'
            | '〉'
            | '》'
            | '」'
            | '』'
            | '】'
            | '〕'
            | '〗'
            | '〙'
            | '〛'
            | '゛'
            | '゜'
            | 'ゝ'
            | 'ゞ'
            | 'ー'
            | 'ァ'
            | 'ィ'
            | 'ゥ'
            | 'ェ'
            | 'ォ'
            | 'ッ'
            | 'ャ'
            | 'ュ'
            | 'ョ'
            | 'ヮ'
            | 'ヵ'
            | 'ヶ'
            | '・'
            | 'ヽ'
            | 'ヾ'
            | '！'
            | '％'
            | '）'
            | '，'
            | '．'
            | '：'
            | '；'
            | '？'
            | '］'
            | '｝'
    )
}

fn is_prohibited_end(ch: char) -> bool {
    matches!(
        ch,
        '(' | '['
            | '{'
            | '£'
            | '¥'
            | '‘'
            | '“'
            | '〈'
            | '《'
            | '「'
            | '『'
            | '【'
            | '〔'
            | '〖'
            | '〘'
            | '〚'
            | '（'
            | '［'
            | '｛'
            | '￥'
    )
}

#[cfg(test)]
mod word_latin_tests {
    use super::{break_allowed_between, word_break_opportunities};

    fn breaks_after(text: &str, prefix: &str) -> bool {
        word_break_opportunities(text)
            .iter()
            .any(|o| o.byte_index == prefix.len())
    }

    #[test]
    fn word_allows_a_break_after_a_slash_before_a_letter() {
        assert!(!breaks_after("abc/def", "abc/"));
        assert!(!breaks_after("http://example.com", "http:/"));
        assert!(!breaks_after("http://example.com", "http://"));
    }

    #[test]
    fn word_keeps_punctuation_breaks() {
        for prefix in ["abc?", "abc!", "abc}", "abc|"] {
            for suffix in ["d", "5"] {
                let text = format!("{prefix}{suffix}");
                assert!(breaks_after(&text, prefix), "{text:?}");
            }
        }
        assert!(breaks_after("abc/漢", "abc/"));
    }

    #[test]
    fn word_breaks_only_after_the_second_hyphen_before_a_digit() {
        assert!(!breaks_after("--5", "-"));
        assert!(breaks_after("--5", "--"));
    }

    #[test]
    fn word_breaks_after_hyphens_before_digits() {
        for prefix in ["aaa-", "111-", "aa(-"] {
            let text = format!("{prefix}111");
            assert!(breaks_after(&text, prefix), "{text:?}");
        }
    }

    #[test]
    fn word_still_breaks_after_spaces_and_hyphens() {
        for probe in [' ', '-', '\u{2010}', '\u{2013}', '\u{2014}'] {
            let prefix = format!("abcdef{probe}");
            assert!(breaks_after(&format!("{prefix}ghij"), &prefix), "{probe:?}");
        }
    }

    #[test]
    fn space_before_negative_number_and_run_seams_kept_as_main() {
        assert!(breaks_after("aaa -111", "aaa "));
        assert!(!breaks_after("aaa -111", "aaa -"));
        assert!(!break_allowed_between('/', 'b'));
        assert!(!break_allowed_between('-', '1'));
    }
}

#[cfg(test)]
mod word_tests {
    use super::*;

    #[test]
    fn a_slide_breaks_after_a_hyphen_that_a_digit_follows() {
        let indexes = |text: &str| {
            presentation_break_opportunities(text)
                .into_iter()
                .map(|value| value.byte_index)
                .collect::<Vec<_>>()
        };
        assert_eq!(indexes("COVID-19 on"), [6, 9, 11]);
        assert_eq!(indexes("2020-2021 x"), [5, 10, 11]);
        assert_eq!(indexes("well-known thing"), [5, 11, 16]);
        assert_eq!(indexes("-19 x"), [4, 5]);
    }

    #[test]
    fn kinsoku_filters_breaks_before_closing_and_after_opening_punctuation() {
        let text = "漢（字）漢";
        let breaks = break_opportunities(text);
        let indices: Vec<usize> = breaks.iter().map(|item| item.byte_index).collect();
        let after_open = "漢（".len();
        let before_close = "漢（字".len();
        assert!(!indices.contains(&after_open));
        assert!(!indices.contains(&before_close));
        assert_eq!(indices.last().copied(), Some(text.len()));
    }

    #[test]
    fn kinsoku_opt_out_restores_uax14_breaks() {
        let text = "漢字。漢";
        let on: Vec<usize> = break_opportunities_with_kinsoku(text, true)
            .iter()
            .map(|o| o.byte_index)
            .collect();
        let off: Vec<usize> = break_opportunities_with_kinsoku(text, false)
            .iter()
            .map(|o| o.byte_index)
            .collect();
        assert!(!on.contains(&"漢字".len()));
        assert!(off.contains(&"漢字".len()));
    }

    #[test]
    fn word_breaks_after_a_hyphen_before_a_digit() {
        let text = "1998[1998-09-26]";
        let at = |text: &str, needle: &str| text.find(needle).unwrap() + needle.len();
        let uax: Vec<usize> = break_opportunities(text)
            .iter()
            .map(|o| o.byte_index)
            .collect();
        let word: Vec<usize> = word_break_opportunities(text)
            .iter()
            .map(|o| o.byte_index)
            .collect();
        assert!(!uax.contains(&at(text, "1998-")));
        assert!(word.contains(&at(text, "1998-")));
        assert!(word.contains(&at(text, "09-")));
        let letters: Vec<usize> = word_break_opportunities("abc-def")
            .iter()
            .map(|o| o.byte_index)
            .collect();
        assert!(letters.contains(&4));
    }
}

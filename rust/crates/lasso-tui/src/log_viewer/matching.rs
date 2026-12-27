//! Complete nonoverlapping subsequence matches use the Go reference's Unicode facts.
#[path = "lower.rs"]
mod lower;
use std::ops::Range;

fn lowercase(ch: char) -> char {
    if ch.is_ascii() {
        return ch.to_ascii_lowercase();
    }
    lower::LOWER
        .binary_search_by_key(&u32::from(ch), |pair| pair.0)
        .map_or(ch, |index| {
            char::from_u32(lower::LOWER[index].1).expect("checked Unicode fact")
        })
}
/// Application-owned escaping; private input never becomes terminal controls.
pub(crate) fn display_text(raw: &str) -> String {
    use std::fmt::Write;
    let mut text = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_control() || matches!(ch,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}') {
            match ch {
                '\x07' => text.push_str("\\a"),
                '\x08' => text.push_str("\\b"),
                '\x0c' => text.push_str("\\f"),
                '\n' => text.push_str("\\n"),
                '\r' => text.push_str("\\r"),
                '\t' => text.push_str("\\t"),
                '\x0b' => text.push_str("\\v"),
                c if u32::from(c) < 128 => {
                    let _ = write!(text, "\\x{:02x}", u32::from(c));
                }
                c => {
                    let _ = write!(text, "\\u{:04x}", u32::from(c));
                }
            }
        } else {
            text.push(ch);
        }
    }
    text
}
pub(crate) struct Query {
    wanted: Vec<char>,
}
#[derive(Default, Debug, PartialEq, Eq)]
pub(crate) struct Matches {
    pub bounds: Vec<Range<usize>>,
    pub spans: Vec<Range<usize>>,
}
impl Query {
    pub fn new(query: &str) -> Self {
        Self {
            wanted: query.chars().map(lowercase).collect(),
        }
    }
    pub fn count(&self, text: &str) -> u32 {
        if self.wanted.is_empty() {
            return 0;
        }
        let (mut next, mut count) = (0, 0);
        for ch in text.chars() {
            if lowercase(ch) == self.wanted[next] {
                next += 1;
                if next == self.wanted.len() {
                    count += 1;
                    next = 0;
                }
            }
        }
        count
    }
    pub fn matches(&self, text: &str) -> Matches {
        let mut out = Matches::default();
        if self.wanted.is_empty() {
            return out;
        }
        let mut candidate = Vec::<Range<usize>>::with_capacity(self.wanted.len());
        for (index, ch) in text.char_indices() {
            if lowercase(ch) != self.wanted[candidate.len()] {
                continue;
            }
            candidate.push(index..index + ch.len_utf8());
            if candidate.len() == self.wanted.len() {
                out.bounds
                    .push(candidate[0].start..candidate.last().expect("complete match").end);
                let first = out.spans.len();
                for span in candidate.drain(..) {
                    if out.spans.len() > first
                        && out.spans.last().is_some_and(|old| old.end == span.start)
                    {
                        out.spans.last_mut().expect("current span").end = span.end;
                    } else {
                        out.spans.push(span);
                    }
                }
            }
        }
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nonoverlapping_matches_share_exact_utf8_bounds_and_count() {
        for (text, query, bounds) in [
            ("web server / web server", "ws", vec![0..5, 13..18]),
            ("WARNWARN", "WARN", vec![0..4, 4..8]),
            ("éÉx", "É", vec![0..2, 2..4]),
            ("Iİıi", "i", vec![0..1, 1..3, 5..6]),
            ("Σςσ", "σ", vec![0..2, 4..6]),
            ("KKk", "k", vec![0..1, 1..4, 4..5]),
            ("Sſs", "s", vec![0..1, 3..4]),
            ("one incomplete", "xyz", vec![]),
            ("anything", "", vec![]),
        ] {
            let query = Query::new(query);
            let actual = query.matches(text);
            assert_eq!(actual.bounds, bounds);
            assert_eq!(query.count(text) as usize, bounds.len());
            assert!(
                actual
                    .spans
                    .iter()
                    .all(|s| text.is_char_boundary(s.start) && text.is_char_boundary(s.end))
            );
        }
    }
    #[test]
    fn escapes_are_visible_data_and_never_raw_host_effects() {
        let visible = display_text("A\x1b]52;c;private\x07\n\u{85}\u{2028}\u{202e}Z");
        assert_eq!(visible, "A\\x1b]52;c;private\\a\\n\\u0085\\u2028\\u202eZ");
        assert!(!visible.chars().any(char::is_control));
        assert_eq!(Query::new("x1b").count(&visible), 1);
    }
    #[test]
    fn unicode_facts_are_finite_sorted_scalar_mappings() {
        assert_eq!(lower::LOWER.len(), 1433);
        assert!(lower::LOWER.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(
            lower::LOWER.iter().all(|&(a, b)| a != b
                && char::from_u32(a).is_some()
                && char::from_u32(b).is_some())
        );
    }
}

#[cfg(test)]
mod reference_corpus {
    #[test]
    fn unchanged_go_unicode_and_fuzzy_corpus_matches() {
        let corpus: serde_json::Value =
            serde_json::from_str(include_str!("matches-reference.json")).unwrap();
        assert_eq!(corpus["unicode"], "15.0.0");
        let cases = corpus["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 1445);
        for (index, case) in cases.iter().enumerate() {
            let query = super::Query::new(case["query"].as_str().unwrap());
            let text = case["text"].as_str().unwrap();
            let actual = query.matches(text);
            for (name, ranges) in [("bounds", actual.bounds), ("spans", actual.spans)] {
                let expected = case[name]
                    .as_array()
                    .map(|values| {
                        values
                            .iter()
                            .map(|pair| {
                                pair[0].as_u64().unwrap() as usize
                                    ..pair[1].as_u64().unwrap() as usize
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                assert_eq!(ranges, expected, "case {index} {name}");
            }
            assert_eq!(
                u64::from(query.count(text)),
                case["count"].as_u64().unwrap(),
                "case {index}"
            );
        }
    }
}

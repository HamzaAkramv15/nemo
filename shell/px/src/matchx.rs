// Matching a query against text, the same way everywhere: the settings search, the launcher, the clipboard history. Words, not a phrase
// (every word of the query must be found, in any order), case-insensitive, and the places that matched are returned so the screen can mark
// them. Pure functions, tested here.

/// the words of a query: lower case, no empty ones
pub fn words(q: &str) -> Vec<String> {
    q.to_lowercase().split_whitespace().map(str::to_string).collect()
}

/// every word of the query is in `hay` (which the caller has lower-cased): a query without words matches nothing
pub fn all_words_in(hay_lower: &str, words: &[String]) -> bool {
    !words.is_empty() && words.iter().all(|w| hay_lower.contains(w.as_str()))
}

/// byte ranges of `shown` where the words of the query were found (case-insensitive); overlapping ranges are merged. A text whose lower-cased
/// form has another length (some scripts) is not marked at all rather than marked in the wrong place.
pub fn spans(shown: &str, q: &str) -> Vec<(usize, usize)> {
    let lower = shown.to_lowercase();
    if lower.len() != shown.len() {
        return vec![];
    }
    let mut v: Vec<(usize, usize)> = vec![];
    for w in words(q) {
        if let Some(i) = lower.find(w.as_str()) {
            v.push((i, i + w.len()));
        }
    }
    v.sort();
    let mut out: Vec<(usize, usize)> = vec![];
    for (a, b) in v {
        match out.last_mut() {
            Some(l) if a <= l.1 => l.1 = l.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out.retain(|(a, b)| shown.is_char_boundary(*a) && shown.is_char_boundary(*b));
    out
}

/// the rank of a match: 0 when every word is in the main text (the label), 1 when it needed the extra words (synonyms, the page name)
pub fn rank(label_lower: &str, words: &[String]) -> u8 {
    if all_words_in(label_lower, words) {
        0
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_lower_case_and_not_empty() {
        assert_eq!(words("  Dark  MODE "), vec!["dark", "mode"]);
        assert!(words("   ").is_empty());
    }

    #[test]
    fn every_word_must_be_found_in_any_order() {
        let w = words("mode dark");
        assert!(all_words_in("dark mode", &w));
        assert!(!all_words_in("dark theme", &w));
        assert!(!all_words_in("anything", &[]), "no words, no match");
    }

    #[test]
    fn spans_mark_what_matched_and_merge_what_overlaps() {
        assert_eq!(spans("Night light", "light"), vec![(6, 11)]);
        assert_eq!(spans("Night light", "night LIGHT"), vec![(0, 5), (6, 11)]);
        assert_eq!(spans("aaaa", "aa aaa"), vec![(0, 3)], "overlapping ranges become one");
        assert!(spans("Night", "zzz").is_empty());
    }

    #[test]
    fn a_text_that_changes_length_when_lowered_is_not_marked() {
        // «İ» lower-cases to two code points: marking would land in the wrong place
        assert!(spans("İstanbul", "stanbul").is_empty());
    }

    #[test]
    fn rank_prefers_the_label() {
        let w = words("coffee");
        assert_eq!(rank("coffee while fullscreen", &w), 0);
        assert_eq!(rank("keep awake", &w), 1);
    }
}

#[cfg(test)]
mod property_tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        /// whatever the text and the query, marked ranges are inside the text, on character boundaries, in order and apart
        #[test]
        fn spans_are_always_valid_ranges(shown in "\\PC{0,40}", q in "\\PC{0,20}") {
            let v = spans(&shown, &q);
            let mut last_end = 0usize;
            for (a, b) in v {
                prop_assert!(a < b && b <= shown.len());
                prop_assert!(shown.is_char_boundary(a) && shown.is_char_boundary(b));
                prop_assert!(a >= last_end, "ranges overlap or are out of order");
                last_end = b;
            }
        }

        /// a word taken from the text is always found in it
        #[test]
        fn a_word_of_the_text_is_marked(ws in proptest::collection::vec("[a-z]{2,8}", 1..5)) {
            let text = ws.join(" ");
            let v = spans(&text, &ws[0]);
            prop_assert!(!v.is_empty());
        }
    }
}

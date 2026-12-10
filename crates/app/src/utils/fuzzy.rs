//! Fuzzy matching for the command palette.

use super::config::{
    FUZZY_CONSECUTIVE, FUZZY_GAP, FUZZY_LENGTH, FUZZY_MATCH, FUZZY_PREFIX, FUZZY_SEPARATORS,
    FUZZY_SUBSTRING, FUZZY_WORD_START,
};

fn starts_word(text: &[char], at: usize) -> bool {
    let Some(previous) = at.checked_sub(1).and_then(|before| text.get(before)) else {
        return true;
    };
    let current = text[at];
    FUZZY_SEPARATORS.contains(previous) || (previous.is_lowercase() && current.is_uppercase())
}

/// How well `query` matches `text`, ignoring case and spaces in the query.
/// `None` when the query's characters do not all appear in order. Higher is better.
pub(crate) fn score(query: &str, text: &str) -> Option<i32> {
    let needle: Vec<char> = query
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect();
    let original: Vec<char> = text.chars().collect();
    let length = i32::try_from(original.len()).unwrap_or(i32::MAX);
    if needle.is_empty() {
        return Some(-length.saturating_mul(FUZZY_LENGTH));
    }
    let lower: Vec<char> = original
        .iter()
        .map(|c| c.to_lowercase().next().unwrap_or(*c))
        .collect();
    let mut total = 0_i32;
    let mut previous: Option<usize> = None;
    let mut from = 0;
    for wanted in &needle {
        let found = (from..lower.len()).find(|at| lower[*at] == *wanted)?;
        total += FUZZY_MATCH;
        if starts_word(&original, found) {
            total += FUZZY_WORD_START;
        }
        match previous {
            Some(last) if last + 1 == found => total += FUZZY_CONSECUTIVE,
            Some(last) => {
                let gap = i32::try_from(found - last - 1).unwrap_or(i32::MAX);
                total = total.saturating_sub(gap.saturating_mul(FUZZY_GAP));
            }
            None => {}
        }
        previous = Some(found);
        from = found + 1;
    }
    let compact: String = needle.iter().collect();
    let haystack: String = lower.iter().collect();
    if haystack.starts_with(&compact) {
        total += FUZZY_PREFIX;
    } else if haystack.contains(&compact) {
        total += FUZZY_SUBSTRING;
    }
    Some(total.saturating_sub(length.saturating_mul(FUZZY_LENGTH)))
}

/// Indices of the items that match `query`, best first. Each item is scored
/// by its best matching wording, so one command can be found by label first
/// or area first. Equal scores keep their original order. An empty query keeps
/// every item in order.
pub(crate) fn rank<'a, W>(query: &str, items: impl IntoIterator<Item = W>) -> Vec<usize>
where
    W: IntoIterator<Item = &'a str>,
{
    let keep_order = query.trim().is_empty();
    let mut scored: Vec<(usize, i32)> = items
        .into_iter()
        .enumerate()
        .filter_map(|(index, wordings)| {
            wordings
                .into_iter()
                .filter_map(|text| score(query, text))
                .max()
                .map(|score| (index, score))
        })
        .collect();
    if !keep_order {
        scored.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    }
    scored.into_iter().map(|(index, _)| index).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ranked<'a>(query: &str, texts: &[&'a str]) -> Vec<&'a str> {
        rank(query, texts.iter().map(|text| [*text]))
            .into_iter()
            .map(|index| texts[index])
            .collect()
    }

    #[test]
    fn prefix_beats_a_match_inside_a_word() {
        assert_eq!(ranked("save", &["Autosave", "Save"]), ["Save", "Autosave"]);
    }

    #[test]
    fn word_starts_beat_scattered_letters() {
        assert_eq!(
            ranked("np", &["Snap", "Next pattern"]),
            ["Next pattern", "Snap"]
        );
        assert_eq!(
            ranked("mx", &["Maximize playlist", "Mixer", "View > Mixer"]),
            ["Mixer", "View > Mixer", "Maximize playlist"]
        );
    }

    #[test]
    fn shorter_labels_win_otherwise_equal_matches() {
        assert_eq!(
            ranked("save", &["File > Save as", "File > Save"]),
            ["File > Save", "File > Save as"]
        );
    }

    #[test]
    fn matching_ignores_case_and_query_spaces() {
        assert!(score("MIX", "Mixer").is_some());
        assert!(score("pi ro", "Piano roll").is_some());
        assert_eq!(score("mix", "Mixer"), score("MIX", "mixer"));
    }

    #[test]
    fn letters_out_of_order_or_missing_do_not_match() {
        assert_eq!(score("xyz", "Mixer"), None);
        assert_eq!(score("rm", "Mixer"), None);
        assert!(ranked("zz", &["Mixer", "Playlist"]).is_empty());
    }

    #[test]
    fn ties_keep_the_original_order_and_an_empty_query_keeps_all() {
        assert_eq!(rank("mute", [["Mute"], ["Mute"], ["Mute"]]), [0, 1, 2]);
        assert_eq!(rank("  ", [["b"], ["a"], ["c"]]), [0, 1, 2]);
    }

    #[test]
    fn an_item_matches_by_any_of_its_wordings() {
        let items = [
            ["Solo track Mixer", "Mixer Solo track"],
            ["Mute channel Channel rack", "Channel rack Mute channel"],
        ];
        assert_eq!(rank("mixer solo", items), [0]);
        assert_eq!(rank("solo mixer", items), [0]);
        assert_eq!(rank("solo mixer", [["Solo track Mixer"]]), [0]);
        assert!(rank("mixer solo", [["Solo track Mixer"]]).is_empty());
    }
}

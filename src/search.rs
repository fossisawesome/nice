pub fn find_matches(haystack: &str, query: &str) -> Vec<(usize, usize)> {
    if query.is_empty() {
        return Vec::new();
    }
    let mut matches = Vec::new();
    let mut start = 0;
    while let Some(pos) = haystack[start..].find(query) {
        let match_start = start + pos;
        let match_end = match_start + query.len();
        matches.push((match_start, match_end));
        start = match_end.max(match_start + 1);
    }
    matches
}

pub fn line_for_offset(haystack: &str, offset: usize) -> usize {
    haystack[..offset.min(haystack.len())].matches('\n').count() + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_all_occurrences() {
        let matches = find_matches("abcabcabc", "bc");
        assert_eq!(matches, vec![(1, 3), (4, 6), (7, 9)]);
    }

    #[test]
    fn empty_query_has_no_matches() {
        assert_eq!(find_matches("abc", ""), Vec::new());
    }

    #[test]
    fn line_for_offset_counts_newlines() {
        let text = "one\ntwo\nthree";
        assert_eq!(line_for_offset(text, 0), 1);
        assert_eq!(line_for_offset(text, 5), 2);
        assert_eq!(line_for_offset(text, 10), 3);
    }
}

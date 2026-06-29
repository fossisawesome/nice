#[derive(Default)]
pub struct SearchState {
    pub open: bool,
    pub replace_open: bool,
    pub query: String,
    pub replace_with: String,
    pub matches: Vec<(usize, usize)>,
    pub current_match: Option<usize>,
}

impl SearchState {
    pub fn refresh(&mut self, haystack: &str) {
        self.matches = find_matches(haystack, &self.query);
        self.current_match = if self.matches.is_empty() { None } else { Some(0) };
    }
}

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

pub fn replace_one(haystack: &str, replacement: &str, at: (usize, usize)) -> String {
    let mut result = String::with_capacity(haystack.len());
    result.push_str(&haystack[..at.0]);
    result.push_str(replacement);
    result.push_str(&haystack[at.1..]);
    result
}

pub fn replace_all(haystack: &str, query: &str, replacement: &str) -> (String, usize) {
    if query.is_empty() {
        return (haystack.to_string(), 0);
    }
    let count = haystack.matches(query).count();
    (haystack.replace(query, replacement), count)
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

    #[test]
    fn replace_one_swaps_only_the_target_range() {
        let result = replace_one("foo bar foo", "BAZ", (4, 7));
        assert_eq!(result, "foo BAZ foo");
    }

    #[test]
    fn replace_all_swaps_every_occurrence() {
        let (result, count) = replace_all("foo bar foo", "foo", "baz");
        assert_eq!(result, "baz bar baz");
        assert_eq!(count, 2);
    }
}

pub fn matches_save(key: &str, shift: bool) -> bool {
    key == "s" && !shift
}
pub fn matches_save_as(key: &str, shift: bool) -> bool {
    key == "s" && shift
}
pub fn matches_open(key: &str) -> bool {
    key == "o"
}
pub fn matches_new_tab(key: &str) -> bool {
    key == "n"
}
pub fn matches_find(key: &str) -> bool {
    key == "f"
}
pub fn matches_replace(key: &str) -> bool {
    key == "h"
}
pub fn matches_close_tab(key: &str) -> bool {
    key == "w"
}
pub fn matches_next_tab(key: &str) -> bool {
    key == "\t"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_requires_ctrl_s_without_shift() {
        assert!(matches_save("s", false));
        assert!(!matches_save("s", true));
        assert!(!matches_save("o", false));
    }

    #[test]
    fn save_as_requires_ctrl_shift_s() {
        assert!(matches_save_as("s", true));
        assert!(!matches_save_as("s", false));
    }

    #[test]
    fn next_tab_matches_tab_character() {
        assert!(matches_next_tab("\t"));
        assert!(!matches_next_tab("n"));
    }
}

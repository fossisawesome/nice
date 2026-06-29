pub struct LineBuffer {
    pub lines: Vec<String>,
}

impl LineBuffer {
    pub fn new() -> Self {
        Self { lines: vec![String::new()] }
    }

    pub fn from_str(s: &str) -> Self {
        let lines: Vec<String> = s.split('\n').map(String::from).collect();
        Self { lines: if lines.is_empty() { vec![String::new()] } else { lines } }
    }

    pub fn to_text(&self) -> String {
        self.lines.join("\n")
    }

    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    pub fn insert_char(&mut self, line: usize, col: usize, ch: char) {
        if ch == '\n' {
            let rest = self.lines[line].split_off(col);
            self.lines.insert(line + 1, rest);
            return;
        }
        self.lines[line].insert(col, ch);
    }

    /// Backspace semantics: removes char before `col`. Joins with previous
    /// line if `col == 0` and a previous line exists.
    pub fn backspace(&mut self, line: usize, col: usize) -> (usize, usize) {
        if col > 0 {
            let byte_idx = self.lines[line]
                .char_indices()
                .nth(col - 1)
                .map(|(i, _)| i)
                .unwrap_or(0);
            self.lines[line].remove(byte_idx);
            (line, col - 1)
        } else if line > 0 {
            let removed = self.lines.remove(line);
            let prev_len = self.lines[line - 1].chars().count();
            self.lines[line - 1].push_str(&removed);
            (line - 1, prev_len)
        } else {
            (0, 0)
        }
    }

    pub fn offset_to_col(&self, line: usize, x_px: f32, char_width_px: f32) -> usize {
        let raw = x_px / char_width_px;
        let col = raw.round().max(0.0) as usize;
        col.min(self.lines[line].chars().count())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_str_splits_lines() {
        let buf = LineBuffer::from_str("a\nbb\nccc");
        assert_eq!(buf.line_count(), 3);
        assert_eq!(buf.to_text(), "a\nbb\nccc");
    }

    #[test]
    fn insert_char_into_line() {
        let mut buf = LineBuffer::from_str("ac");
        buf.insert_char(0, 1, 'b');
        assert_eq!(buf.to_text(), "abc");
    }

    #[test]
    fn insert_newline_splits_line() {
        let mut buf = LineBuffer::from_str("abcd");
        buf.insert_char(0, 2, '\n');
        assert_eq!(buf.to_text(), "ab\ncd");
        assert_eq!(buf.line_count(), 2);
    }

    #[test]
    fn backspace_removes_preceding_char() {
        let mut buf = LineBuffer::from_str("abc");
        let (line, col) = buf.backspace(0, 2);
        assert_eq!(buf.to_text(), "ac");
        assert_eq!((line, col), (0, 1));
    }

    #[test]
    fn backspace_at_line_start_joins_with_previous_line() {
        let mut buf = LineBuffer::from_str("ab\ncd");
        let (line, col) = buf.backspace(1, 0);
        assert_eq!(buf.to_text(), "abcd");
        assert_eq!((line, col), (0, 2));
    }

    #[test]
    fn offset_to_col_picks_nearest_char_boundary() {
        let buf = LineBuffer::from_str("abcdef");
        let col = buf.offset_to_col(0, 25.0, 10.0);
        assert_eq!(col, 3);
    }
}

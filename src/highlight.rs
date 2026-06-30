//! Custom syntax highlighter for `text_editor`, porting the design mockup's
//! own `tokenizeLine()` regex tokenizer + keyword set so the live, editable
//! buffer gets the exact same token colors as the source design.

use std::ops::Range;

use iced::advanced::text::Highlighter;
use iced::Color;

const KEYWORDS: &[&str] = &[
    "use", "struct", "impl", "fn", "pub", "let", "mut", "match", "enum", "derive", "self",
    "type", "return", "dyn", "const", "static", "trait", "where", "async", "await", "mod",
    "crate", "as", "move", "ref",
];

fn color(hex: u32) -> Color {
    Color::from_rgb8(
        ((hex >> 16) & 0xff) as u8,
        ((hex >> 8) & 0xff) as u8,
        (hex & 0xff) as u8,
    )
}

fn kw_color() -> Color { color(0x5ffbb0) }
fn ty_color() -> Color { color(0x7fe7ff) }
fn str_color() -> Color { color(0xffb454) }
fn com_color() -> Color { color(0x4f6b5c) }
fn num_color() -> Color { color(0xffb454) }
fn macro_color() -> Color { color(0x5ffbb0) }
fn fn_color() -> Color { color(0x8fffce) }
fn plain_color() -> Color { color(0xcfe9da) }
fn punct_color() -> Color { color(0x6f8b7d) }

fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

fn is_ident_continue(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Tokenizes a single line, returning byte ranges and colors. Whitespace is
/// left unstyled (no entry emitted), matching the design's `space` token
/// being rendered as `transparent`.
pub fn tokenize(line: &str) -> Vec<(Range<usize>, Color)> {
    let chars: Vec<(usize, char)> = line.char_indices().collect();
    let len = chars.len();
    let mut tokens = Vec::new();
    let mut i = 0;

    let byte_at = |idx: usize| -> usize {
        if idx < len { chars[idx].0 } else { line.len() }
    };

    while i < len {
        let (start_byte, c) = chars[i];

        if c == '"' {
            let mut j = i + 1;
            while j < len {
                let (_, cj) = chars[j];
                if cj == '\\' && j + 1 < len {
                    j += 2;
                    continue;
                }
                if cj == '"' {
                    j += 1;
                    break;
                }
                j += 1;
            }
            tokens.push((start_byte..byte_at(j), str_color()));
            i = j;
        } else if c == '/' && i + 1 < len && chars[i + 1].1 == '/' {
            tokens.push((start_byte..line.len(), com_color()));
            i = len;
        } else if c.is_ascii_digit() {
            let mut j = i + 1;
            while j < len && chars[j].1.is_ascii_digit() {
                j += 1;
            }
            tokens.push((start_byte..byte_at(j), num_color()));
            i = j;
        } else if is_ident_start(c) {
            let mut j = i + 1;
            while j < len && is_ident_continue(chars[j].1) {
                j += 1;
            }
            let word = &line[start_byte..byte_at(j)];

            if j < len && chars[j].1 == '!' {
                tokens.push((start_byte..byte_at(j + 1), macro_color()));
                i = j + 1;
            } else if KEYWORDS.contains(&word) {
                tokens.push((start_byte..byte_at(j), kw_color()));
                i = j;
            } else if word.chars().next().is_some_and(|ch| ch.is_uppercase()) {
                tokens.push((start_byte..byte_at(j), ty_color()));
                i = j;
            } else {
                let mut k = j;
                while k < len && chars[k].1 == ' ' {
                    k += 1;
                }
                let is_call = k < len && chars[k].1 == '(';
                tokens.push((
                    start_byte..byte_at(j),
                    if is_call { fn_color() } else { plain_color() },
                ));
                i = j;
            }
        } else if c.is_whitespace() {
            let mut j = i + 1;
            while j < len && chars[j].1.is_whitespace() {
                j += 1;
            }
            i = j;
        } else {
            let mut j = i + 1;
            while j < len {
                let cj = chars[j].1;
                if cj.is_whitespace() || is_ident_continue(cj) {
                    break;
                }
                j += 1;
            }
            tokens.push((start_byte..byte_at(j), punct_color()));
            i = j;
        }
    }

    tokens
}

pub struct RustHighlighter {
    current_line: usize,
}

impl Highlighter for RustHighlighter {
    type Settings = ();
    type Highlight = Color;
    type Iterator<'a> = std::vec::IntoIter<(Range<usize>, Color)>;

    fn new(_settings: &Self::Settings) -> Self {
        Self { current_line: 0 }
    }

    fn update(&mut self, _new_settings: &Self::Settings) {}

    fn change_line(&mut self, line: usize) {
        self.current_line = line;
    }

    fn highlight_line(&mut self, line: &str) -> Self::Iterator<'_> {
        let tokens = tokenize(line);
        self.current_line += 1;
        tokens.into_iter()
    }

    fn current_line(&self) -> usize {
        self.current_line
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colors_for(line: &str) -> Vec<Color> {
        tokenize(line).into_iter().map(|(_, c)| c).collect()
    }

    #[test]
    fn keyword_vs_type_vs_identifier() {
        let tokens = tokenize("pub struct Editor");
        assert_eq!(tokens.len(), 3);
        assert_eq!(tokens[0].1, kw_color());
        assert_eq!(tokens[1].1, kw_color());
        assert_eq!(tokens[2].1, ty_color());
    }

    #[test]
    fn function_call_vs_plain_identifier() {
        let line = "self.save_to_disk()";
        let tokens = tokenize(line);
        assert_eq!(tokens[0].1, kw_color()); // self
        let fn_token = tokens.iter().find(|(r, _)| &line[r.clone()] == "save_to_disk").unwrap();
        assert_eq!(fn_token.1, fn_color());

        let line2 = "let buffer: String";
        let tokens2 = tokenize(line2);
        let plain_token = tokens2.iter().find(|(r, _)| &line2[r.clone()] == "buffer").unwrap();
        assert_eq!(plain_token.1, plain_color());
    }

    #[test]
    fn string_and_comment() {
        let tokens = tokenize(r#"let s = "hi"; // done"#);
        assert!(tokens.iter().any(|(_, c)| *c == str_color()));
        assert!(tokens.iter().any(|(_, c)| *c == com_color()));
    }

    #[test]
    fn number_and_macro() {
        let tokens = colors_for("vec![1, 2, 3]");
        assert!(tokens.contains(&macro_color()));
        assert!(tokens.contains(&num_color()));
    }

    #[test]
    fn whitespace_is_unstyled() {
        let tokens = tokenize("   ");
        assert!(tokens.is_empty());
    }
}

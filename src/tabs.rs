//! Tab metadata + buffer, and sync file read/write helpers.

use std::fs;
use std::path::{Path, PathBuf};

use iced::widget::text_editor;

/// A single open editor tab. `content` is the live buffer; `dirty` tracks
/// whether it differs from what's on disk.
pub struct Tab {
    pub id: u64,
    pub path: Option<PathBuf>,
    pub title: String,
    pub dirty: bool,
    pub content: text_editor::Content,
    pub language: String,
}

impl Tab {
    pub fn untitled(id: u64) -> Self {
        Self {
            id,
            path: None,
            title: "untitled".to_string(),
            dirty: false,
            content: text_editor::Content::new(),
            language: "Plain Text".to_string(),
        }
    }

    pub fn from_path(id: u64, path: PathBuf, text: &str) -> Self {
        let title = file_title(&path);
        let language = language_for(&path);
        Self {
            id,
            path: Some(path),
            title,
            dirty: false,
            content: text_editor::Content::with_text(text),
            language,
        }
    }

    pub fn display_title(&self) -> String {
        if self.dirty {
            format!("{}*", self.title)
        } else {
            self.title.clone()
        }
    }
}

pub fn file_title(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

pub fn language_for(path: &Path) -> String {
    match path.extension().and_then(|e| e.to_str()) {
        Some("rs") => "Rust",
        Some("toml") => "TOML",
        Some("md") => "Markdown",
        Some("json") => "JSON",
        Some("js") => "JavaScript",
        Some("ts") => "TypeScript",
        Some("html") => "HTML",
        Some("css") => "CSS",
        Some("py") => "Python",
        Some("sh") => "Shell",
        Some("toml.lock") | Some("lock") => "TOML",
        _ => "Plain Text",
    }
    .to_string()
}

pub fn read_file_sync(path: &Path) -> std::io::Result<String> {
    fs::read_to_string(path)
}

pub fn write_file_sync(path: &Path, contents: &str) -> std::io::Result<()> {
    fs::write(path, contents)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_title_strips_directories() {
        assert_eq!(file_title(Path::new("/a/b/main.rs")), "main.rs");
    }

    #[test]
    fn language_for_known_extensions() {
        assert_eq!(language_for(Path::new("main.rs")), "Rust");
        assert_eq!(language_for(Path::new("Cargo.toml")), "TOML");
        assert_eq!(language_for(Path::new("notes.txt")), "Plain Text");
    }

    #[test]
    fn display_title_marks_dirty() {
        let mut tab = Tab::untitled(0);
        assert_eq!(tab.display_title(), "untitled");
        tab.dirty = true;
        assert_eq!(tab.display_title(), "untitled*");
    }
}

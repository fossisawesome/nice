use std::path::PathBuf;
use std::sync::Arc;

use crate::textsurface::LineBuffer;

pub struct Tab {
    pub content: LineBuffer,
    pub path: Option<PathBuf>,
    pub is_dirty: bool,
    pub language: Option<String>,
    pub changed_externally: bool,
    pub cursor_line: usize,
    pub cursor_col: usize,
}

impl Tab {
    pub fn new_empty() -> Self {
        Self {
            content: LineBuffer::new(),
            path: None,
            is_dirty: false,
            language: None,
            changed_externally: false,
            cursor_line: 0,
            cursor_col: 0,
        }
    }

    pub fn from_file(path: PathBuf, text: &str) -> Self {
        let language = language_for_path(&path);
        Self {
            content: LineBuffer::from_str(text),
            path: Some(path),
            is_dirty: false,
            language,
            changed_externally: false,
            cursor_line: 0,
            cursor_col: 0,
        }
    }

    pub fn set_path(&mut self, path: PathBuf) {
        self.language = language_for_path(&path);
        self.path = Some(path);
    }

    pub fn title(&self) -> String {
        let name = self
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Untitled".to_string());

        if self.is_dirty {
            format!("{name} *")
        } else {
            name
        }
    }
}

pub fn language_for_path(path: &std::path::Path) -> Option<String> {
    path.extension().map(|ext| ext.to_string_lossy().to_string())
}

pub async fn pick_and_read_file() -> Result<(PathBuf, Arc<String>), String> {
    let handle = rfd::AsyncFileDialog::new()
        .pick_file()
        .await
        .ok_or_else(|| "No file selected".to_string())?;

    let path = handle.path().to_path_buf();
    let contents = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;

    Ok((path, Arc::new(contents)))
}

pub async fn read_file_at(path: PathBuf) -> Result<(PathBuf, Arc<String>), String> {
    let contents = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    Ok((path, Arc::new(contents)))
}

pub async fn save_file(path: Option<PathBuf>, text: String) -> Result<PathBuf, String> {
    let path = match path {
        Some(path) => path,
        None => rfd::AsyncFileDialog::new()
            .save_file()
            .await
            .ok_or_else(|| "No file selected".to_string())?
            .path()
            .to_path_buf(),
    };

    std::fs::write(&path, text).map_err(|e| e.to_string())?;

    Ok(path)
}

pub async fn save_file_as(text: String) -> Result<PathBuf, String> {
    let path = rfd::AsyncFileDialog::new()
        .save_file()
        .await
        .ok_or_else(|| "No file selected".to_string())?
        .path()
        .to_path_buf();

    std::fs::write(&path, text).map_err(|e| e.to_string())?;

    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_shows_untitled_for_new_tab() {
        let tab = Tab::new_empty();
        assert_eq!(tab.title(), "Untitled");
    }

    #[test]
    fn title_shows_dirty_marker() {
        let mut tab = Tab::new_empty();
        tab.is_dirty = true;
        assert_eq!(tab.title(), "Untitled *");
    }

    #[test]
    fn title_shows_filename_for_saved_path() {
        let mut tab = Tab::new_empty();
        tab.path = Some(PathBuf::from("/foo/bar.rs"));
        assert_eq!(tab.title(), "bar.rs");
    }
}

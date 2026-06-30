use std::path::PathBuf;

/// Per-tab metadata. The actual text content lives in the floem `Editor`/`Document`
/// owned by the view tree (see `main.rs`); this struct tracks everything the rest
/// of the app needs without going through the view layer.
pub struct Tab {
    pub id: u64,
    pub path: Option<PathBuf>,
    pub is_dirty: bool,
    pub language: Option<String>,
    pub changed_externally: bool,
    /// Only read once, at the moment the tab's view is constructed.
    pub initial_text: String,
}

impl Tab {
    pub fn new_empty(id: u64) -> Self {
        Self {
            id,
            path: None,
            is_dirty: false,
            language: None,
            changed_externally: false,
            initial_text: String::new(),
        }
    }

    pub fn from_file(id: u64, path: PathBuf, text: String) -> Self {
        let language = language_for_path(&path);
        Self { id, path: Some(path), is_dirty: false, language, changed_externally: false, initial_text: text }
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

pub fn read_file_at(path: PathBuf) -> Result<(PathBuf, String), String> {
    let contents = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    Ok((path, contents))
}

pub fn write_file(path: &std::path::Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_shows_untitled_for_new_tab() {
        let tab = Tab::new_empty(0);
        assert_eq!(tab.title(), "Untitled");
    }

    #[test]
    fn title_shows_dirty_marker() {
        let mut tab = Tab::new_empty(0);
        tab.is_dirty = true;
        assert_eq!(tab.title(), "Untitled *");
    }

    #[test]
    fn title_shows_filename_for_saved_path() {
        let mut tab = Tab::new_empty(0);
        tab.path = Some(PathBuf::from("/foo/bar.rs"));
        assert_eq!(tab.title(), "bar.rs");
    }
}

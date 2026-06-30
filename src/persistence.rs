//! Editor settings persisted as JSON in the OS config dir, saved
//! synchronously right after each mutation (no close-time save step).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    Dark,
    Light,
}

impl Default for Theme {
    fn default() -> Self {
        Theme::Dark
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub font_size: u16,
    pub tab_size: u8,
    pub word_wrap: bool,
    pub auto_save: bool,
    pub theme: Theme,
    pub last_folder: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            font_size: 16,
            tab_size: 4,
            word_wrap: true,
            auto_save: true,
            theme: Theme::Dark,
            last_folder: None,
        }
    }
}

fn settings_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("nice").join("settings.json"))
}

pub fn load_sync() -> Settings {
    settings_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|contents| serde_json::from_str(&contents).ok())
        .unwrap_or_default()
}

pub fn save_sync(settings: &Settings) {
    let Some(path) = settings_path() else { return };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        let _ = std::fs::write(path, json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_sane() {
        let s = Settings::default();
        assert_eq!(s.font_size, 16);
        assert_eq!(s.tab_size, 4);
        assert!(s.word_wrap);
        assert!(s.auto_save);
        assert_eq!(s.theme, Theme::Dark);
        assert_eq!(s.last_folder, None);
    }

    #[test]
    fn round_trips_through_json() {
        let mut s = Settings::default();
        s.font_size = 20;
        s.theme = Theme::Light;
        s.last_folder = Some(PathBuf::from("/tmp/project"));
        let json = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.font_size, 20);
        assert_eq!(back.theme, Theme::Light);
        assert_eq!(back.last_folder, Some(PathBuf::from("/tmp/project")));
    }
}

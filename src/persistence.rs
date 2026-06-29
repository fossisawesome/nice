use std::path::PathBuf;

const MAX_RECENT: usize = 10;

#[derive(Debug, serde::Serialize, serde::Deserialize, Default, Clone)]
pub struct Settings {
    pub recent_files: Vec<PathBuf>,
    pub last_folder: Option<PathBuf>,
}

pub fn config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("nice").join("settings.json"))
}

pub fn load_sync() -> Settings {
    let Some(path) = config_path() else {
        return Settings::default();
    };
    let Ok(contents) = std::fs::read_to_string(&path) else {
        return Settings::default();
    };
    serde_json::from_str(&contents).unwrap_or_default()
}

pub fn save_sync(settings: &Settings) {
    let Some(path) = config_path() else { return };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(contents) = serde_json::to_string_pretty(settings) {
        let _ = std::fs::write(&path, contents);
    }
}

pub fn push_recent(settings: &mut Settings, path: PathBuf) {
    settings.recent_files.retain(|p| p != &path);
    settings.recent_files.insert(0, path);
    settings.recent_files.truncate(MAX_RECENT);
}

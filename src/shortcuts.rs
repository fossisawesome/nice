//! Pure key predicates for app-level (Ctrl/Cmd-modified) shortcuts.
//! `text_editor`'s default key bindings already handle in-buffer editing
//! (arrows, backspace, enter, etc.) — these only cover the chrome-level
//! shortcuts the design's title bar / palette / keybindings list calls out.

use iced::keyboard::{key, Key, Modifiers};

fn is_char(key: &Key, c: char) -> bool {
    matches!(key, Key::Character(s) if s.as_str().eq_ignore_ascii_case(&c.to_string()))
}

/// Ctrl/Cmd+S — save the active tab.
pub fn matches_save(key: &Key, modifiers: Modifiers) -> bool {
    modifiers.command() && !modifiers.shift() && is_char(key, 's')
}

/// Ctrl/Cmd+K — toggle the command palette.
pub fn matches_palette(key: &Key, modifiers: Modifiers) -> bool {
    modifiers.command() && is_char(key, 'k')
}

/// Ctrl/Cmd+, — open settings.
pub fn matches_settings(key: &Key, modifiers: Modifiers) -> bool {
    modifiers.command() && is_char(key, ',')
}

/// Ctrl/Cmd+P — quick open (native file dialog).
pub fn matches_quick_open(key: &Key, modifiers: Modifiers) -> bool {
    modifiers.command() && is_char(key, 'p')
}

/// Ctrl/Cmd+B — toggle sidebar.
pub fn matches_toggle_sidebar(key: &Key, modifiers: Modifiers) -> bool {
    modifiers.command() && is_char(key, 'b')
}

/// Ctrl/Cmd+W — close the active tab.
pub fn matches_close_tab(key: &Key, modifiers: Modifiers) -> bool {
    modifiers.command() && is_char(key, 'w')
}

/// Escape — close whichever overlay (palette/settings/close-guard) is open.
pub fn matches_escape(key: &Key) -> bool {
    matches!(key, Key::Named(key::Named::Escape))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_requires_command_modifier() {
        let key = Key::Character("s".into());
        assert!(matches_save(&key, Modifiers::COMMAND));
        assert!(!matches_save(&key, Modifiers::empty()));
        assert!(!matches_save(&key, Modifiers::COMMAND | Modifiers::SHIFT));
    }

    #[test]
    fn palette_and_settings_distinct() {
        let k = Key::Character("k".into());
        let comma = Key::Character(",".into());
        assert!(matches_palette(&k, Modifiers::COMMAND));
        assert!(!matches_settings(&k, Modifiers::COMMAND));
        assert!(matches_settings(&comma, Modifiers::COMMAND));
    }

    #[test]
    fn escape_ignores_modifiers() {
        assert!(matches_escape(&Key::Named(key::Named::Escape)));
        assert!(!matches_escape(&Key::Character("e".into())));
    }
}

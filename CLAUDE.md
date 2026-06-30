# CLAUDE.md

Start every conversation: invoke `/caveman` and `/using-superpowers` skill.

Always read the file in /stuff

Guidance for Claude Code when working in this repo.

## Project Overview

**nice** is a single-window code editor, written in Rust, using [Iced](https://github.com/iced-rs/iced) 0.14 (Elm-architecture, GPU-accelerated GUI framework). Single binary. Undecorated window with a custom title bar (the design's faux `–`/`▢`/`×` controls are wired to real `iced::window` minimize/maximize/close operations, and the bar itself is drag-to-move). Visual design ported pixel-for-pixel from a Claude Design handoff (`Iced Code Editor - Final.dc.html`, dark mint-on-black IDE chrome) — see git history for the original mockup if questions about intended look/spacing/colors come up.

Repo history: this project started as Slint, pivoted to Floem, had all source deleted, then was rebuilt in Iced (the framework `AGENTS.md` named from the very first commit). If you find stale references to Slint/Floem anywhere outside git history, they're leftover docs, not live code.

## Architecture

Following the project's established convention from its earlier iterations: **all view-building stays in `main.rs`**; separate files hold self-contained pure-logic/data subsystems only — adding a new module is a real decision, not a default.

```
src/
  main.rs        - AppState, Message, iced::application wiring, every view-building fn (title bar/rail/sidebar/tabs/editor/status bar/palette/settings), update(), color constants, command palette's static command list
  tabs.rs        - Tab struct (id, path, title, dirty, content: text_editor::Content, language) + sync file read/write helpers
  sidebar.rs     - FileNode tree (lazily read via std::fs::read_dir on first expand), flatten() → Row list with ASCII tree-guide prefixes
  highlight.rs   - RustHighlighter: a custom iced::advanced::text::Highlighter impl (ported line-by-line from the design mockup's own JS tokenizer) giving the live, editable buffer the exact same per-token colors as the source design
  shortcuts.rs   - pure key predicates (matches_save/palette/settings/quick_open/toggle_sidebar/close_tab/escape), fed from iced::keyboard::Event in handle_keyboard()
  persistence.rs - Settings (font_size, tab_size, word_wrap, auto_save, theme, last_folder) as JSON in OS config dir via `dirs`, load_sync/save_sync
assets/
  CascadiaCode-Regular.ttf          - embedded code/UI font (IBM Plex Mono from the design isn't available offline; this was already in the repo's git history from an earlier iteration)
  SymbolsNerdFontMono-Regular.ttf   - embedded fallback for the unicode glyphs the design uses as literal characters (▥ ◎ ▦ ⎇ ⌕ ⚙ ▸ ▾ etc.) — registered alongside Cascadia so iced's font fallback covers both
```

- `AppState` (`src/main.rs`) is the Elm-architecture model: `tabs: Vec<tabs::Tab>` (each owns its own `text_editor::Content` directly — no separate registry needed since only the active tab is ever rendered), `active: Option<u64>`, `root: Option<sidebar::FileNode>`, plus sidebar/palette/settings UI state and `persistence::Settings`.
- `Message` enum + free `update(state: &mut AppState, message: Message) -> Task<Message>` + free `view(state: &AppState) -> Element<Message>` are passed to `iced::application(AppState::new, update, view)` in `main()`.
- Sidebar/file tree is a **real filesystem tree**, not mock data: `sidebar::FileNode::root(path)` eagerly reads one level; `FileNode::toggle(path)` lazily reads a folder's children the first time it's expanded.
- Editor's syntax highlighting is real and live: `text_editor(&tab.content).highlight_with::<highlight::RustHighlighter>((), |color, _theme| Format { color: Some(*color), font: None })`. The line-number gutter is a plain `column` of labels placed in a `row` next to the editor — `text_editor` defaults to `Length::Shrink` height (sized to its full content, not internally clipped/scrolled), so wrapping `row![gutter, editor]` in one shared outer `scrollable` keeps both in lockstep without any manual scroll-offset syncing.
- Window controls dispatch real `iced::window` operations via `window::latest().and_then(|id| window::minimize(id, true))` (same pattern for maximize/close/drag) since this is a single-window app with no app-tracked `window::Id`.
- Settings are saved synchronously right after each mutation (`persistence::save_sync`) rather than on window close.
- Git branch in the status bar is read via a synchronous `git rev-parse --abbrev-ref HEAD` shell-out against the opened folder — no `git2` dependency, just a `std::process::Command` call.

### Known Iced 0.14 constraints / deliberate scope boundaries (don't re-litigate)
- `iced::widget::container::Style`/`button::Style` etc. have no built-in `backdrop-filter: blur` equivalent — modals/panels use the design's real `rgba(...)` colors directly (iced's normal alpha compositing) rather than true blur; visually very close against the mostly-flat backdrop, but not pixel-identical.
- `Padding::from([...])` only supports 2-element/scalar arrays in this iced version, not 4-element CSS-shorthand arrays — use the local `pad(top, right, bottom, left)` / `pad2(vertical, horizontal)` helpers in `main.rs` instead of trying `Padding::from` directly.
- `iced::widget::horizontal_space()` doesn't exist in 0.14 — use the local `hspace()` helper (wraps `iced::widget::space::horizontal()`).
- Settings with no real target behavior in the *source design itself* (cursor style Block/Line/Underline, minimap toggle, font-family select, density Comfortable/Compact, the light theme swatch) stay selectable/persisted-in-session but don't change rendering — the mockup never specified a minimap, alternate font files, or a light palette either, so there's nothing concrete to implement against.
- Most command-palette entries (`Format Document`, `Toggle Terminal`, `Git: Commit`, `Split Editor Right`, `Find in Files`) have no handler in the source mockup's JS and stay listed-but-inert here too. `Open Folder…`, `Go to File…`, `Open Settings`, and `Change Color Theme` are real (folder/file pickers via `rfd::FileDialog`, settings modal, dark/light toggle).
- `rfd` dialogs are called synchronously inside `update()` (not via `Task::perform` + `AsyncFileDialog`) — briefly blocks the UI thread while the native picker is open, which is standard/acceptable for a modal file dialog and avoids `Send`-across-await complications with GTK/portal backends.
- Tab key inside the editor uses `text_editor`'s default `Edit::Indent` behavior — the `tab_size` setting is stored/persisted but not used to override the Tab key's behavior (would require fully replacing `text_editor`'s default key bindings via `.key_binding()`, which is a bigger lift than this setting's value justifies).

## Build & Run

```bash
cargo run              # debug build, launch
cargo build --release  # optimized binary → target/release/nice
```

## Development Notes

### Adding a UI action
- Build the view in a `*_view(state: &AppState) -> Element<Message>` function in `main.rs`.
- Add a `Message` variant, handle it in `update()`. Mutate `AppState` fields directly — there's no separate `refresh()` step; `view()` is re-run from the new state after every `update()`.
- Anything that should survive restarts goes through `persistence::Settings` + `persistence::save_sync()`.

### State
- All state on `AppState` (`src/main.rs`). Tab text content lives directly on `Tab::content: text_editor::Content` (not in a side registry) — go through `AppState::active_tab()` / `AppState::active_tab_mut()`.

## Testing

Pure-logic tests live in `#[cfg(test)] mod tests` in `tabs.rs`, `sidebar.rs`, `highlight.rs`, `shortcuts.rs`, `persistence.rs`. Run `cargo test`.

Manual check after changes:
1. `cargo run` — undecorated 1280×800 window, custom title bar, dark mint-on-black chrome.
2. Command palette: "Open Folder…" → pick a folder → Explorer tree populates from disk; expand/collapse folders.
3. Click a file → opens a real tab with file contents, line numbers, and live syntax coloring.
4. Type in the editor → tab shows `*` (dirty); Ctrl+S saves → `*` clears; confirm the file on disk actually changed.
5. Close a dirty tab → Save/Don't Save/Cancel modal; close a clean tab → closes immediately.
6. Ctrl+K → command palette opens, typing filters the list; click the backdrop or Escape closes it.
7. Settings gear (or Ctrl+,): font size slider resizes editor text live; word wrap and auto save toggle real behavior; switch categories (Appearance/Keybindings/Extensions).
8. Activity rail: Extensions icon swaps the sidebar panel; Files/Search/Git icons all show the Explorer tree (matches the source design's actual logic — only Extensions has a distinct panel).
9. Window controls (–/▢/×) minimize/maximize/close the real window; dragging the title bar moves it.

## Comments

- Comment above code only when WHY non-obvious. Well-named code doesn't need WHAT explained.

# CLAUDE.md

Start every conversation: invoke `/caveman` and `/using-superpowers` skill.

No git commits, git pushes, git adds unless explicitly asked. Limit em dashes in written output.

Guidance for Claude Code when working in this repo.

## Project Overview

**nice** is a multi-tab text editor, written in Rust, using [Slint](https://slint.dev) 1.x GUI framework. Single binary, modular (`src/*.rs` + `ui/*.slint`). File open/save via `rfd` native dialogs.

## Architecture

```
ui/
  main.slint        - AppWindow: toolbar, sidebar, tab bar, editor, search bar, close-confirm overlay
  tab_bar.slint     - TabBar component, TabData struct
  text_surface.slint - TextSurface: custom-painted editor surface (caret, click-to-position, key handling)
  sidebar.slint     - Sidebar component, SidebarRow struct
  search_bar.slint  - SearchBar component
src/
  main.rs        - Editor struct, AppWindow wiring, all callback handlers, refresh()
  tabs.rs        - Tab struct (per-buffer state), open/save/save-as async fns (rfd + std::fs)
  textsurface.rs - LineBuffer (pure line-based text buffer: insert/backspace/offset_to_col)
  sidebar.rs     - FileNode tree, flatten() for the sidebar list model, fs ops (new/rename/delete — not yet wired to UI)
  search.rs      - SearchState + find/replace logic (pure functions, no live highlight)
  shortcuts.rs   - pure key predicates (matches_save/open/find/etc.), dispatched from TextSurface's Ctrl-modified key events
  persistence.rs - Settings (recent_files, last_folder), JSON in OS config dir, load_sync/save_sync
  watcher.rs     - notify-based file watcher, polled by a slint::Timer (no cross-thread Send needed)
```

- `Editor` struct (`src/main.rs`) — app state: `tabs: Vec<tabs::Tab>`, `active_tab`, `sidebar_tree`, `search`, `settings`, `watcher`, `pending_close` (unsaved-changes modal)
- No central `Message`/`update`/`view` — Slint's `.slint` files declare the UI tree + properties + callbacks; `main.rs` holds `Rc<RefCell<Editor>>` + `AppWindow`, sets properties via `app.set_*` inside `refresh(&app, &editor)`, and reacts to UI via `app.on_*(closure)`
- Async file I/O (open/save/save-as, folder listing) runs via `slint::spawn_local` (single-threaded executor tied to the Slint event loop) — NOT `tokio::spawn`, because `Rc<RefCell<Editor>>` isn't `Send` and Slint's own executor doesn't require it
- The file watcher avoids the same `Send` problem by never crossing threads with `Editor`: `notify`'s background thread only delivers plain `PathBuf` events through a `std::sync::mpsc::channel`; a `slint::Timer` on the UI thread polls that channel and does the actual `Editor` mutation

### Known Slint 1.17 constraints (don't re-litigate these — verified against source during the iced→Slint migration)
- No built-in syntax-highlighting or rich-text widget — `TextSurface` is hand-rolled: plain `LineBuffer` (`Vec<String>`), custom-painted caret `Rectangle`, click-to-position via `TouchArea` mouse coords ÷ char-width, key handling via `FocusScope`. No syntax highlighting in this version (dropped during migration, not yet re-added).
- No recursive model type for tree views — the sidebar flattens `FileNode` into a `Vec<FlatRow>` (depth-tagged) on every expand/collapse, fed to a `Repeater`/`for` loop over a `VecModel`.
- `slint::invoke_from_event_loop` requires `Send` closures — incompatible with `Rc<RefCell<Editor>>`. Use `slint::spawn_local` for async UI-thread work instead; never `tokio::spawn` directly against shared editor state.
- No `as` cast expression in `.slint` — convert float↔int on the Rust side (callbacks take `float`, round in Rust) rather than in markup.
- Strings in `.slint` have no `.split()` method — pass `[string]` (already-split lines) as a property instead of a single string with embedded `\n`.
- Search/replace still can't live-highlight matches (same limitation as the iced version — not a regression), and replace rebuilds the whole buffer, resetting cursor to (0,0).
- Sidebar inline new/rename/delete row (right-click → expanding row) from the iced version is **not yet ported** — `sidebar.rs` still has the fs-op functions (`create_file`, `create_folder`, `rename_path`, `delete_path`) but nothing in `ui/sidebar.slint` calls them yet.
- File-type icons (codicon glyphs, per-extension colors) from the iced `theme.rs` were dropped during migration, not ported — sidebar rows show a plain `▸`/`▾` chevron only.

## Build & Run

```bash
cargo run              # debug build, launch
cargo build --release  # optimized binary → target/release/nice
```

## Development Notes

### Adding a UI action
- Add an `in property`/`callback` to the relevant `.slint` component, wire it up to `root.foo(...)` if it needs to bubble to `AppWindow`.
- In `src/main.rs`, register a handler with `app.on_foo(move |...| { ... refresh(&app, &e); })`. For async work (file I/O), use `slint::spawn_local(async move { ... })`, not `tokio::spawn`.
- Push new state to the UI inside `refresh()` via `app.set_*` — there's no separate `view` fn, `refresh` IS the render step.

### State
- All state on `Editor` struct (`src/main.rs`) — single source of truth, wrapped in `Rc<RefCell<Editor>>` so callback closures can share it.
- Every handler that mutates `Editor` should end by calling `refresh(&app, &editor.borrow())`.

## Testing

Pure-logic tests live in `#[cfg(test)] mod tests` in `tabs.rs`, `textsurface.rs`, `sidebar.rs`, `search.rs`, `shortcuts.rs`. Run `cargo test`.

Manual check after changes:
1. `cargo run`
2. Open a file, edit it, confirm title shows `*` (dirty) then save, confirms title clears `*`.
3. New tab, switch tabs, close a dirty tab → confirm modal (Save/Don't Save/Cancel).
4. Save As for a new name.
5. Open a `.rs` file → plain text only, no syntax highlighting (see "Known Slint constraints" above).
6. Ctrl+F / Ctrl+H → search/replace strip appears above editor.
7. Click a sidebar folder → expands/collapses (no inline New/Rename/Delete row yet — not ported).
8. Edit an open file externally → "File changed on disk" banner + Reload button.

## Comments

- Comment above code only when WHY non-obvious. Well-named code doesn't need WHAT explained.

# CLAUDE.md

Start every conversation: invoke `/caveman` and `/using-superpowers` skill.

No git commits, git pushes, git adds unless explicitly asked. Limit em dashes in written output.

Guidance for Claude Code when working in this repo.

## Project Overview

**nice** is a multi-tab text editor, written in Rust, using [Floem](https://github.com/lapce/floem) 0.2 (reactive, single-tree, GPU-accelerated GUI framework — also used by the Lapce editor). Single binary, all UI built as Rust views in `src/main.rs` (no markup files). File dialogs via Floem's own `file_action::{open_file, save_as}` (backed by `rfd` internally, gated behind the `rfd-async-std` feature).

## Architecture

```
src/
  main.rs        - AppState (RwSignal-based reactive state), all view-building fns, all command/shortcut handlers
  tabs.rs        - Tab struct (per-tab metadata only: id/path/dirty/language/changed_externally) + sync file read/write helpers
  sidebar.rs     - FileNode tree, flatten() for the sidebar list, sync fs ops (new/rename/delete — not yet wired to UI)
  search.rs      - find_matches/line_for_offset (pure functions, no live highlight)
  shortcuts.rs   - pure key predicates (matches_save/open/find/etc.), fed from Floem KeyboardEvent in handle_shortcut()
  persistence.rs - Settings (recent_files, last_folder), JSON in OS config dir, load_sync/save_sync
  watcher.rs     - notify-based file watcher, polled by a self-rescheduling floem::action::exec_after timer
```

- `AppState` (`src/main.rs`) — single `Clone`-able struct of `RwSignal`/`Rc<RefCell<_>>` fields: `tabs: RwSignal<Vec<tabs::Tab>>`, `active_tab`, `editors` (id → live Floem `Editor` handle registry), `sidebar_tree`, `search_*` signals, `settings`, `watcher`, `pending_close`. Cloning `AppState` is cheap (clones `Rc`s/`RwSignal` handles, not the underlying data) — every closure that needs state gets its own `state.clone()`.
- The actual text buffer for each tab is **not** stored on `Tab` — it lives inside Floem's own `text_editor()` view (a `floem_editor_core`-backed `Document`/rope). `Tab` only tracks metadata. To read/mutate a tab's text, look it up by id in `AppState::editors` and use `editor.doc().text()` / `editor.doc().edit_single(Selection::region(start, end), text, EditType::Other)`.
- Multi-tab content area uses Floem's built-in `tab()` view (`views/tab.rs`): all tab `Editor`s stay mounted (just hidden via `display: none` when inactive), so switching tabs never loses cursor/undo state. `tab()`'s `active_fn` returns a plain `usize` index aligned with `AppState::tabs`.
- Lists (tab bar, sidebar rows) use `dyn_stack()`, keyed by id/path. **Important**: `dyn_stack`/`tab()` only re-invoke `view_fn` when the *key set* changes (add/remove), not on field mutations of an existing item — so anything that can change after creation (tab title's dirty marker, sidebar row's expanded chevron, active-tab bold) must be wrapped in `label(move || ...)` (reactive) rather than baked into a static string at `view_fn` time, and must look itself up live by id/path against the signal rather than trust the frozen item passed into `view_fn`.
- No async I/O anywhere: `floem::file_action::{open_file, save_as}` are callback-based (not futures) and folder/file reads are plain sync `std::fs` calls — there is no `slint::spawn_local` equivalent in this codebase, and none is needed.
- Settings (`recent_files`, `last_folder`) are saved synchronously right after each mutation (open-folder, push-recent) rather than on window close — Floem 0.2's `EventListener` enum has no close-intercept event.

### Known Floem 0.2 constraints (don't re-litigate — verified against the locally vendored crate source, which differs from the GitHub `main` branch / docs.floem.dev in several places)
- `floem::file_action` is feature-gated behind `rfd-async-std` (or `rfd-tokio`) — must be enabled in `Cargo.toml` or `open_file`/`save_as` don't exist.
- No `Overlay` view in 0.2 (added later upstream). The close-confirm modal is a plain `container(...)` styled with `.absolute().inset(0.0)...z_index(10)`, hidden via `.apply_if(condition, |s| s.hide())`.
- No `prelude::el`/`listener` alias, no `Key`/`Modifiers`/`KeyboardEvent` in the prelude — import from `floem::keyboard::{Key, KeyEvent, Modifiers, NamedKey}` and `floem::event::{Event, EventListener, EventPropagation}` directly. Keyboard handlers receive `&Event`; match `Event::KeyDown(ke)` to get a `&KeyEvent`, whose `ke.key.logical_key` is the actual `Key` enum (`ke.key` itself is a raw `floem_winit::event::KeyEvent`).
- `Stack::horizontal`/`Stack::vertical`/`Label::new`/`Label::derived`/`Empty::new` (seen in newer examples) don't exist in 0.2 — use the free functions `h_stack(tuple)`, `v_stack(tuple)`, `label(closure)` (reactive) / a bare `&str`/`String` (static, both impl `IntoView` directly), `empty()`.
- `Selection::region(start, end)` takes 2 args in 0.2, not 3 (no `CursorAffinity` parameter — that's a newer upstream addition).
- `text_editor()`'s default keymap already handles all line/character editing (arrows, backspace, enter, home/end, etc.) — `shortcuts.rs` only needs to cover app-level Ctrl/Cmd-modified shortcuts (save/open/new tab/find/replace/close tab/next tab), not character input.
- No syntax highlighting wired up (`SimpleStyling::new()` is used as-is) — same limitation as before the migration, just via a different mechanism now.
- Sidebar inline new/rename/delete row is **not yet ported** — `sidebar.rs` still has the fs-op functions (`create_file`, `create_folder`, `rename_path`, `delete_path`) but nothing in `main.rs`'s sidebar view calls them yet.
- File-type icons (codicon glyphs, per-extension colors) are not implemented — sidebar rows show a plain `▸`/`▾` chevron only.
- Search/replace still can't live-highlight matches and only recomputes match positions on query change or tab switch (not on every keystroke in the editor) — same limitation as before the migration. Replace itself, however, now uses `doc.edit_single` on precise match ranges (reverse-order for replace-all to avoid offset drift) instead of rebuilding the whole buffer, so cursor position is no longer reset to (0,0) on replace.

## Build & Run

```bash
cargo run              # debug build, launch
cargo build --release  # optimized binary → target/release/nice
```

## Development Notes

### Adding a UI action
- Build the view in a `*_view(state: AppState) -> impl IntoView` function in `main.rs`, cloning `state` once per closure that needs it.
- Write the actual logic in a free `cmd_*`/`fn` taking `&AppState` or `AppState` (by value if it needs to be moved into a callback), not inline in the view closure.
- Mutate state via `RwSignal::set`/`.update(|v| ...)` — there's no separate `refresh()` step; views that read a signal via `.get()`/`.with()` re-render automatically.

### State
- All state on `AppState` (`src/main.rs`) — `Clone` is cheap (Rc/RwSignal handles), so every closure gets `state.clone()` rather than borrowing.
- Tab text content lives in Floem's `Editor`/`Document`, not on `AppState` — go through `AppState::editor_for(id)` / `AppState::text_for(id)`.

## Testing

Pure-logic tests live in `#[cfg(test)] mod tests` in `tabs.rs`, `sidebar.rs`, `search.rs`, `shortcuts.rs`. Run `cargo test`.

Manual check after changes:
1. `cargo run`
2. Open a file, edit it, confirm title shows `*` (dirty) then save, confirms title clears `*`.
3. New tab, switch tabs, close a dirty tab → confirm modal (Save/Don't Save/Cancel).
4. Save As for a new name.
5. Open a `.rs` file → plain text only, no syntax highlighting (see "Known Floem constraints" above).
6. Ctrl+F / Ctrl+H → search/replace strip appears above editor.
7. Click a sidebar folder → expands/collapses (no inline New/Rename/Delete row yet — not ported).
8. Edit an open file externally → "File changed on disk" banner + Reload button.

## Comments

- Comment above code only when WHY non-obvious. Well-named code doesn't need WHAT explained.

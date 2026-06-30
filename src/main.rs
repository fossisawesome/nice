mod persistence;
mod search;
mod shortcuts;
mod sidebar;
mod tabs;
mod watcher;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use floem::action::exec_after;
use floem::event::{Event, EventListener, EventPropagation};
use floem::file::FileDialogOptions;
use floem::file_action::{open_file, save_as};
use floem::keyboard::{Key, KeyEvent, Modifiers, NamedKey};
use floem::kurbo::Size;
use floem::peniko::Color;
use floem::prelude::*;
use floem::reactive::create_effect;
use floem::views::editor::{
    core::{editor::EditType, selection::Selection},
    text::{default_dark_color, SimpleStyling},
    Editor as FloemEditor,
};
use floem::text::Weight;
use floem::window::{WindowConfig, WindowId};

const OS_MOD: Modifiers = if cfg!(target_os = "macos") { Modifiers::META } else { Modifiers::CONTROL };

#[derive(Clone)]
struct AppState {
    tabs: RwSignal<Vec<tabs::Tab>>,
    active_tab: RwSignal<usize>,
    editors: Rc<RefCell<HashMap<u64, FloemEditor>>>,
    next_id: Rc<Cell<u64>>,
    sidebar_tree: RwSignal<Vec<sidebar::FileNode>>,
    search_open: RwSignal<bool>,
    search_replace_open: RwSignal<bool>,
    search_query: RwSignal<String>,
    search_replace_with: RwSignal<String>,
    search_matches: RwSignal<Vec<(usize, usize)>>,
    search_current: RwSignal<Option<usize>>,
    settings: Rc<RefCell<persistence::Settings>>,
    watcher: Rc<RefCell<watcher::Watcher>>,
    pending_close: RwSignal<Option<u64>>,
}

impl AppState {
    fn new() -> Self {
        Self {
            tabs: RwSignal::new(vec![tabs::Tab::new_empty(0)]),
            active_tab: RwSignal::new(0),
            editors: Rc::new(RefCell::new(HashMap::new())),
            next_id: Rc::new(Cell::new(1)),
            sidebar_tree: RwSignal::new(Vec::new()),
            search_open: RwSignal::new(false),
            search_replace_open: RwSignal::new(false),
            search_query: RwSignal::new(String::new()),
            search_replace_with: RwSignal::new(String::new()),
            search_matches: RwSignal::new(Vec::new()),
            search_current: RwSignal::new(None),
            settings: Rc::new(RefCell::new(persistence::Settings::default())),
            watcher: Rc::new(RefCell::new(watcher::Watcher::new().expect("create file watcher"))),
            pending_close: RwSignal::new(None),
        }
    }

    fn alloc_id(&self) -> u64 {
        let id = self.next_id.get();
        self.next_id.set(id + 1);
        id
    }

    fn active_id(&self) -> u64 {
        let i = self.active_tab.get();
        self.tabs.with(|v| v[i].id)
    }

    fn editor_for(&self, id: u64) -> Option<FloemEditor> {
        self.editors.borrow().get(&id).cloned()
    }

    fn text_for(&self, id: u64) -> String {
        self.editor_for(id).map(|e| e.doc().text().to_string()).unwrap_or_default()
    }

    fn push_tab(&self, tab: tabs::Tab) {
        self.tabs.update(|v| v.push(tab));
        let new_idx = self.tabs.with(|v| v.len() - 1);
        self.active_tab.set(new_idx);
    }

    fn close_tab_now(&self, id: u64) {
        self.editors.borrow_mut().remove(&id);
        let fallback_id = self.alloc_id();
        self.tabs.update(|v| {
            v.retain(|t| t.id != id);
            if v.is_empty() {
                v.push(tabs::Tab::new_empty(fallback_id));
            }
        });
        let len = self.tabs.with(|v| v.len());
        if self.active_tab.get() >= len {
            self.active_tab.set(len - 1);
        }
    }
}

fn find_in_forest<'a>(nodes: &'a [sidebar::FileNode], target: &Path) -> Option<&'a sidebar::FileNode> {
    nodes.iter().find_map(|n| sidebar::find_node(n, target))
}

fn find_in_forest_mut<'a>(nodes: &'a mut [sidebar::FileNode], target: &Path) -> Option<&'a mut sidebar::FileNode> {
    nodes.iter_mut().find_map(|n| sidebar::find_node_mut(n, target))
}

fn open_path_in_new_tab(state: &AppState, path: PathBuf) {
    if let Ok((path, text)) = tabs::read_file_at(path) {
        state.watcher.borrow_mut().watch(&path);
        {
            let mut settings = state.settings.borrow_mut();
            persistence::push_recent(&mut settings, path.clone());
            persistence::save_sync(&settings);
        }
        let id = state.alloc_id();
        state.push_tab(tabs::Tab::from_file(id, path, text));
    }
}

fn finish_save(state: &AppState, id: u64, path: PathBuf, text: &str) {
    if tabs::write_file(&path, text).is_err() {
        return;
    }
    state.watcher.borrow_mut().watch(&path);
    state.tabs.update(|v| {
        if let Some(t) = v.iter_mut().find(|t| t.id == id) {
            t.set_path(path);
            t.is_dirty = false;
        }
    });
}

fn cmd_new_tab(state: &AppState) {
    let id = state.alloc_id();
    state.push_tab(tabs::Tab::new_empty(id));
}

fn cmd_open_file(state: AppState) {
    open_file(FileDialogOptions::new().title("Open File"), move |info| {
        let Some(info) = info else { return };
        let Some(path) = info.path().first().cloned() else { return };
        open_path_in_new_tab(&state, path);
    });
}

fn cmd_open_folder(state: AppState) {
    open_file(FileDialogOptions::new().select_directories().title("Open Folder"), move |info| {
        let Some(info) = info else { return };
        let Some(root) = info.path().first().cloned() else { return };
        if let Ok(entries) = sidebar::list_dir(&root) {
            state.sidebar_tree.set(sidebar::build_nodes(entries));
            let mut settings = state.settings.borrow_mut();
            settings.last_folder = Some(root);
            persistence::save_sync(&settings);
        }
    });
}

fn prompt_save_as(state: AppState, id: u64) {
    let text = state.text_for(id);
    save_as(FileDialogOptions::new().title("Save File As"), move |info| {
        let Some(info) = info else { return };
        let Some(path) = info.path().first().cloned() else { return };
        finish_save(&state, id, path, &text);
    });
}

fn cmd_save(state: AppState) {
    let id = state.active_id();
    let path = state.tabs.with(|v| v.iter().find(|t| t.id == id).and_then(|t| t.path.clone()));
    let text = state.text_for(id);
    match path {
        Some(path) => finish_save(&state, id, path, &text),
        None => prompt_save_as(state, id),
    }
}

fn cmd_save_as(state: AppState) {
    let id = state.active_id();
    prompt_save_as(state, id);
}

fn cmd_reload(state: &AppState) {
    let id = state.active_id();
    let path = state.tabs.with(|v| v.iter().find(|t| t.id == id).and_then(|t| t.path.clone()));
    let Some(path) = path else { return };
    let Ok((_, text)) = tabs::read_file_at(path) else { return };
    if let Some(editor) = state.editor_for(id) {
        let len = editor.doc().text().len();
        editor.doc().edit_single(Selection::region(0, len), &text, EditType::Other);
    }
    state.tabs.update(|v| {
        if let Some(t) = v.iter_mut().find(|t| t.id == id) {
            t.is_dirty = false;
            t.changed_externally = false;
        }
    });
}

fn request_close_tab(state: &AppState, id: u64) {
    let dirty = state.tabs.with(|v| v.iter().find(|t| t.id == id).map(|t| t.is_dirty).unwrap_or(false));
    if dirty {
        state.pending_close.set(Some(id));
    } else {
        state.close_tab_now(id);
    }
}

fn refresh_search_matches(state: &AppState) {
    let id = state.active_id();
    let haystack = state.text_for(id);
    let query = state.search_query.get();
    let matches = search::find_matches(&haystack, &query);
    state.search_current.set(if matches.is_empty() { None } else { Some(0) });
    state.search_matches.set(matches);
}

fn cmd_find_next(state: &AppState) {
    state.search_current.update(|cur| {
        let len = state.search_matches.with(|m| m.len());
        if let Some(c) = cur {
            if len > 0 {
                *cur = Some((*c + 1) % len);
            }
        }
    });
}

fn cmd_replace_one(state: &AppState) {
    let id = state.active_id();
    let Some(editor) = state.editor_for(id) else { return };
    let Some(cur) = state.search_current.get() else { return };
    let Some((start, end)) = state.search_matches.with(|m| m.get(cur).copied()) else { return };
    let replacement = state.search_replace_with.get();
    editor.doc().edit_single(Selection::region(start, end), &replacement, EditType::Other);
    refresh_search_matches(state);
}

fn cmd_replace_all(state: &AppState) {
    let id = state.active_id();
    let Some(editor) = state.editor_for(id) else { return };
    let query = state.search_query.get();
    let replacement = state.search_replace_with.get();
    let haystack = state.text_for(id);
    let matches = search::find_matches(&haystack, &query);
    for (start, end) in matches.into_iter().rev() {
        editor.doc().edit_single(Selection::region(start, end), &replacement, EditType::Other);
    }
    refresh_search_matches(state);
}

fn schedule_watch_poll(state: AppState) {
    exec_after(Duration::from_millis(400), move |_token| {
        let msgs = state.watcher.borrow().poll();
        if !msgs.is_empty() {
            for msg in msgs {
                let changed_path = match msg {
                    watcher::WatchMsg::Changed(p) | watcher::WatchMsg::Removed(p) => p,
                };
                state.tabs.update(|v| {
                    if let Some(t) = v.iter_mut().find(|t| t.path.as_deref() == Some(changed_path.as_path())) {
                        t.changed_externally = true;
                    }
                });
            }
        }
        schedule_watch_poll(state);
    });
}

fn handle_shortcut(state: &AppState, ev: &KeyEvent) -> EventPropagation {
    let modifiers = ev.modifiers;
    if !modifiers.contains(OS_MOD) {
        return EventPropagation::Continue;
    }
    let shift = modifiers.contains(Modifiers::SHIFT);
    let key_string = match &ev.key.logical_key {
        Key::Character(s) => s.as_str().to_lowercase(),
        Key::Named(NamedKey::Tab) => "\t".to_string(),
        _ => return EventPropagation::Continue,
    };
    let key_str = key_string.as_str();

    if shortcuts::matches_save_as(key_str, shift) {
        cmd_save_as(state.clone());
    } else if shortcuts::matches_save(key_str, shift) {
        cmd_save(state.clone());
    } else if shortcuts::matches_open(key_str) {
        cmd_open_file(state.clone());
    } else if shortcuts::matches_new_tab(key_str) {
        cmd_new_tab(state);
    } else if shortcuts::matches_find(key_str) {
        state.search_open.set(true);
        state.search_replace_open.set(false);
        refresh_search_matches(state);
    } else if shortcuts::matches_replace(key_str) {
        state.search_open.set(true);
        state.search_replace_open.set(true);
        refresh_search_matches(state);
    } else if shortcuts::matches_close_tab(key_str) {
        let id = state.active_id();
        request_close_tab(state, id);
    } else if shortcuts::matches_next_tab(key_str) {
        let len = state.tabs.with(|v| v.len());
        state.active_tab.update(|i| *i = (*i + 1) % len);
    } else {
        return EventPropagation::Continue;
    }
    EventPropagation::Stop
}

#[derive(Clone)]
struct SidebarRowItem {
    path: PathBuf,
    name: String,
    is_dir: bool,
    depth: usize,
}

fn sidebar_rows(state: &AppState) -> Vec<SidebarRowItem> {
    state.sidebar_tree.with(|tree| {
        let mut out = Vec::new();
        sidebar::flatten(tree, 0, &mut out);
        out.into_iter()
            .map(|r| SidebarRowItem { path: r.path, name: r.name, is_dir: r.is_dir, depth: r.depth })
            .collect()
    })
}

fn sidebar_row_clicked(state: &AppState, row: &SidebarRowItem) {
    if row.is_dir {
        let needs_children = state
            .sidebar_tree
            .with(|tree| find_in_forest(tree, &row.path).map(|n| n.children.is_none()).unwrap_or(false));
        if needs_children {
            if let Ok(entries) = sidebar::list_dir(&row.path) {
                state.sidebar_tree.update(|tree| {
                    if let Some(node) = find_in_forest_mut(tree, &row.path) {
                        node.children = Some(sidebar::build_nodes(entries));
                    }
                });
            }
        }
        state.sidebar_tree.update(|tree| {
            if let Some(node) = find_in_forest_mut(tree, &row.path) {
                node.expanded = !node.expanded;
            }
        });
    } else {
        open_path_in_new_tab(state, row.path.clone());
    }
}

fn sidebar_view(state: AppState) -> impl IntoView {
    let each_state = state.clone();
    dyn_stack(
        move || sidebar_rows(&each_state),
        |row: &SidebarRowItem| row.path.clone(),
        move |row: SidebarRowItem| {
            let click_state = state.clone();
            let label_state = state.clone();
            let path_for_label = row.path.clone();
            let depth = row.depth;
            let is_dir = row.is_dir;
            let name = row.name.clone();
            let row_label = label(move || {
                let expanded = label_state
                    .sidebar_tree
                    .with(|t| find_in_forest(t, &path_for_label).map(|n| n.expanded).unwrap_or(false));
                let marker = if is_dir {
                    if expanded { "\u{25be}" } else { "\u{25b8}" }
                } else {
                    " "
                };
                format!("{}{} {}", "  ".repeat(depth), marker, name)
            });
            row_label.style(|s| s.padding_horiz(4.0)).on_click_stop(move |_| {
                sidebar_row_clicked(&click_state, &row);
            })
        },
    )
    .style(|s| s.flex_col())
    .scroll()
    .style(|s| s.width(220.0).height_full())
}

#[derive(Clone)]
struct TabBarItem {
    id: u64,
}

fn tab_bar_view(state: AppState) -> impl IntoView {
    let each_state = state.clone();
    dyn_stack(
        move || each_state.tabs.with(|v| v.iter().map(|t| TabBarItem { id: t.id }).collect::<Vec<_>>()),
        |item: &TabBarItem| item.id,
        move |item: TabBarItem| {
            let id = item.id;
            let label_state = state.clone();
            let style_state = state.clone();
            let select_state = state.clone();
            let close_state = state.clone();
            let tab_label = label(move || {
                label_state.tabs.with(|v| v.iter().find(|t| t.id == id).map(|t| t.title()).unwrap_or_default())
            })
            .on_click_stop(move |_| {
                if let Some(idx) = select_state.tabs.with(|v| v.iter().position(|t| t.id == id)) {
                    select_state.active_tab.set(idx);
                }
            });
            h_stack((tab_label, Button::new("x").action(move || request_close_tab(&close_state, id))))
                .style(move |s| {
                    let is_active = style_state
                        .tabs
                        .with(|v| style_state.active_tab.with(|&i| v.get(i).map(|t| t.id) == Some(id)));
                    s.padding(4.0).gap(4.0).apply_if(is_active, |s| s.font_weight(Weight::BOLD))
                })
        },
    )
    .style(|s| s.flex_row())
    .scroll()
    .style(|s| s.width_full())
}

#[derive(Clone)]
struct TabContentItem {
    id: u64,
    initial_text: String,
}

fn editor_area_view(state: AppState) -> impl IntoView {
    let active_state = state.clone();
    let each_state = state.clone();
    let view_state = state.clone();

    tab(
        move || active_state.active_tab.get(),
        move || {
            each_state
                .tabs
                .with(|v| v.iter().map(|t| TabContentItem { id: t.id, initial_text: t.initial_text.clone() }).collect::<Vec<_>>())
        },
        |item: &TabContentItem| item.id,
        move |item: TabContentItem| {
            let id = item.id;
            let dirty_state = view_state.clone();
            let editor_view = text_editor(item.initial_text)
                .styling(SimpleStyling::new())
                .editor_style(default_dark_color)
                .placeholder("");
            view_state.editors.borrow_mut().insert(id, editor_view.editor().clone());
            editor_view
                .update(move |_| {
                    dirty_state.tabs.update(|v| {
                        if let Some(t) = v.iter_mut().find(|t| t.id == id) {
                            t.is_dirty = true;
                        }
                    });
                })
                .style(|s| s.size_full())
        },
    )
    .style(|s| s.size_full())
}

fn changed_banner_view(state: AppState) -> impl IntoView {
    let visible_state = state.clone();
    let reload_state = state.clone();
    h_stack(("File changed on disk", Button::new("Reload").action(move || cmd_reload(&reload_state))))
    .style(move |s| {
        let visible = visible_state.tabs.with(|v| {
            visible_state.active_tab.with(|&i| v.get(i).map(|t| t.changed_externally).unwrap_or(false))
        });
        s.gap(8.0).padding(4.0).apply_if(!visible, |s| s.hide())
    })
}

fn search_bar_view(state: AppState) -> impl IntoView {
    let visible_state = state.clone();
    let find_next_state = state.clone();
    let close_state = state.clone();
    let status_state = state.clone();
    let replace_visible_state = state.clone();
    let replace_one_state = state.clone();
    let replace_all_state = state.clone();

    let find_row = h_stack((
        text_input(state.search_query).style(|s| s.width(200.0)),
        Button::new("Find Next").action(move || cmd_find_next(&find_next_state)),
        label(move || format!("{} matches", status_state.search_matches.with(|m| m.len()))),
        Button::new("x").action(move || {
            close_state.search_open.set(false);
            close_state.search_replace_open.set(false);
        }),
    ))
    .style(|s| s.gap(6.0));

    let replace_row = dyn_container(
        move || replace_visible_state.search_replace_open.get(),
        move |show| {
            if show {
                h_stack((
                    text_input(state.search_replace_with).style(|s| s.width(200.0)),
                    Button::new("Replace").action({
                        let s = replace_one_state.clone();
                        move || cmd_replace_one(&s)
                    }),
                    Button::new("Replace All").action({
                        let s = replace_all_state.clone();
                        move || cmd_replace_all(&s)
                    }),
                ))
                .style(|s| s.gap(6.0))
                .into_any()
            } else {
                empty().into_any()
            }
        },
    );

    v_stack((find_row, replace_row)).style(move |s| {
        s.gap(4.0).padding(4.0).apply_if(!visible_state.search_open.get(), |s| s.hide())
    })
}

fn close_confirm_view(state: AppState) -> impl IntoView {
    let visible_state = state.clone();
    let save_state = state.clone();
    let discard_state = state.clone();
    let cancel_state = state.clone();

    let dialog = v_stack((
        "Save changes before closing?",
        h_stack((
            Button::new("Save").action(move || {
                let Some(id) = save_state.pending_close.get() else { return };
                let text = save_state.text_for(id);
                let path = save_state.tabs.with(|v| v.iter().find(|t| t.id == id).and_then(|t| t.path.clone()));
                match path {
                    Some(path) => {
                        finish_save(&save_state, id, path, &text);
                        save_state.pending_close.set(None);
                        save_state.close_tab_now(id);
                    }
                    None => {
                        let after = save_state.clone();
                        save_as(FileDialogOptions::new().title("Save File As"), move |info| {
                            let Some(info) = info else { return };
                            let Some(path) = info.path().first().cloned() else { return };
                            finish_save(&after, id, path, &text);
                            after.pending_close.set(None);
                            after.close_tab_now(id);
                        });
                    }
                }
            }),
            Button::new("Don't Save").action(move || {
                if let Some(id) = discard_state.pending_close.get() {
                    discard_state.pending_close.set(None);
                    discard_state.close_tab_now(id);
                }
            }),
            Button::new("Cancel").action(move || cancel_state.pending_close.set(None)),
        ))
        .style(|s| s.gap(8.0)),
    ))
    .style(|s| {
        s.padding(16.0)
            .row_gap(12.0)
            .background(Color::WHITE)
            .border(1.0)
            .border_radius(8.0)
    });

    container(dialog).style(move |s| {
        s.absolute()
            .inset(0.0)
            .width_full()
            .height_full()
            .items_center()
            .justify_center()
            .z_index(10)
            .apply_if(visible_state.pending_close.get().is_none(), |s| s.hide())
    })
}

fn root_view(_window_id: WindowId) -> impl IntoView {
    let state = AppState::new();

    {
        let loaded = persistence::load_sync();
        if let Some(folder) = loaded.last_folder.clone() {
            if let Ok(entries) = sidebar::list_dir(&folder) {
                state.sidebar_tree.set(sidebar::build_nodes(entries));
            }
        }
        *state.settings.borrow_mut() = loaded;
    }

    {
        let eff_state = state.clone();
        create_effect(move |_| {
            eff_state.search_query.track();
            eff_state.active_tab.track();
            refresh_search_matches(&eff_state);
        });
    }

    schedule_watch_poll(state.clone());

    let toolbar = {
        let s_new = state.clone();
        let s_open = state.clone();
        let s_save = state.clone();
        let s_save_as = state.clone();
        let s_folder = state.clone();
        h_stack((
            Button::new("New").action(move || cmd_new_tab(&s_new)),
            Button::new("Open").action(move || cmd_open_file(s_open.clone())),
            Button::new("Save").action(move || cmd_save(s_save.clone())),
            Button::new("Save As").action(move || cmd_save_as(s_save_as.clone())),
            Button::new("Open Folder").action(move || cmd_open_folder(s_folder.clone())),
        ))
        .style(|s| s.gap(6.0).padding(6.0))
    };

    let body = h_stack((
        sidebar_view(state.clone()),
        v_stack((
            tab_bar_view(state.clone()),
            search_bar_view(state.clone()),
            changed_banner_view(state.clone()),
            editor_area_view(state.clone()),
        ))
        .style(|s| s.flex_col().flex_grow(1.0).size_full()),
    ))
    .style(|s| s.flex_grow(1.0).size_full());

    let shortcut_state = state.clone();

    stack((v_stack((toolbar, body)).style(|s| s.size_full()), close_confirm_view(state)))
        .style(|s| s.size_full())
        .keyboard_navigable()
        .on_event(EventListener::KeyDown, move |e| {
            if let Event::KeyDown(ke) = e { handle_shortcut(&shortcut_state, ke) } else { EventPropagation::Continue }
        })
}

fn main() {
    floem::Application::new()
        .window(root_view, Some(WindowConfig::default().size(Size::new(1100.0, 750.0)).title("nice")))
        .run();
}

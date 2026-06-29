slint::include_modules!();

mod persistence;
mod search;
mod shortcuts;
mod sidebar;
mod tabs;
mod textsurface;
mod watcher;

use slint::{ModelRc, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

struct Editor {
    tabs: Vec<tabs::Tab>,
    active_tab: usize,
    sidebar_tree: Vec<sidebar::FileNode>,
    search: search::SearchState,
    settings: persistence::Settings,
    watcher: watcher::Watcher,
    pending_close: Option<usize>,
}

impl Editor {
    fn new() -> Self {
        Self {
            tabs: vec![tabs::Tab::new_empty()],
            active_tab: 0,
            sidebar_tree: Vec::new(),
            search: search::SearchState::default(),
            settings: persistence::Settings::default(),
            watcher: watcher::Watcher::new().expect("create file watcher"),
            pending_close: None,
        }
    }

    fn close_tab_now(&mut self, i: usize) {
        self.tabs.remove(i);
        if self.tabs.is_empty() {
            self.tabs.push(tabs::Tab::new_empty());
        }
        if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        }
    }

    fn sidebar_rows(&self) -> Vec<sidebar::FlatRow> {
        let mut out = Vec::new();
        sidebar::flatten(&self.sidebar_tree, 0, &mut out);
        out
    }

    fn active(&self) -> &tabs::Tab {
        &self.tabs[self.active_tab]
    }

    fn active_mut(&mut self) -> &mut tabs::Tab {
        &mut self.tabs[self.active_tab]
    }

    fn tab_data(&self) -> Vec<TabData> {
        self.tabs
            .iter()
            .enumerate()
            .map(|(i, t)| TabData { title: t.title().into(), active: i == self.active_tab })
            .collect()
    }
}

fn refresh(app: &AppWindow, editor: &Editor) {
    app.set_tabs(ModelRc::new(VecModel::from(editor.tab_data())));
    let active = editor.active();
    let lines: Vec<slint::SharedString> =
        active.content.lines.iter().map(|l| l.as_str().into()).collect();
    app.set_editor_lines(ModelRc::new(VecModel::from(lines)));
    app.set_cursor_line(active.cursor_line as i32);
    app.set_cursor_col(active.cursor_col as i32);

    let rows: Vec<SidebarRow> = editor
        .sidebar_rows()
        .into_iter()
        .map(|r| SidebarRow { name: r.name.into(), depth: r.depth as i32, is_dir: r.is_dir, expanded: r.expanded })
        .collect();
    app.set_sidebar_rows(ModelRc::new(VecModel::from(rows)));

    app.set_search_visible(editor.search.open);
    app.set_search_show_replace(editor.search.replace_open);
    app.set_search_query(editor.search.query.as_str().into());
    app.set_search_replacement(editor.search.replace_with.as_str().into());
    app.set_search_match_status(format!("{} matches", editor.search.matches.len()).into());

    app.set_active_tab_changed_externally(active.changed_externally);
    app.set_show_close_confirm(editor.pending_close.is_some());
}

fn main() -> Result<(), slint::PlatformError> {
    let app = AppWindow::new()?;
    let editor = Rc::new(RefCell::new(Editor::new()));

    refresh(&app, &editor.borrow());

    {
        let app_weak = app.as_weak();
        let editor = editor.clone();
        app.on_new_tab_clicked(move || {
            let app = app_weak.unwrap();
            let mut e = editor.borrow_mut();
            e.tabs.push(tabs::Tab::new_empty());
            e.active_tab = e.tabs.len() - 1;
            refresh(&app, &e);
        });
    }
    {
        let app_weak = app.as_weak();
        let editor = editor.clone();
        app.on_tab_clicked(move |i| {
            let app = app_weak.unwrap();
            let mut e = editor.borrow_mut();
            e.active_tab = i as usize;
            refresh(&app, &e);
        });
    }
    {
        let app_weak = app.as_weak();
        let editor = editor.clone();
        app.on_tab_closed(move |i| {
            let app = app_weak.unwrap();
            let mut e = editor.borrow_mut();
            let i = i as usize;
            if e.tabs[i].is_dirty {
                e.pending_close = Some(i);
            } else {
                e.close_tab_now(i);
            }
            refresh(&app, &e);
        });
    }

    {
        let app_weak = app.as_weak();
        let editor = editor.clone();
        app.on_editor_cursor_clicked(move |line_f, col_f| {
            let app = app_weak.unwrap();
            let mut e = editor.borrow_mut();
            let line = (line_f.round().max(0.0) as usize).min(e.active().content.line_count() - 1);
            let active = e.active_mut();
            let col = (col_f.round().max(0.0) as usize).min(active.content.lines[line].chars().count());
            active.cursor_line = line;
            active.cursor_col = col;
            refresh(&app, &e);
        });
    }
    {
        let app_weak = app.as_weak();
        let editor = editor.clone();
        app.on_editor_edit(move |e_event| {
            let app = app_weak.unwrap();
            let mut e = editor.borrow_mut();
            let active = e.active_mut();
            match e_event.kind.as_str() {
                "char" => {
                    if let Some(ch) = e_event.text.chars().next() {
                        active.content.insert_char(active.cursor_line, active.cursor_col, ch);
                        active.cursor_col += 1;
                        active.is_dirty = true;
                    }
                }
                "enter" => {
                    active.content.insert_char(active.cursor_line, active.cursor_col, '\n');
                    active.cursor_line += 1;
                    active.cursor_col = 0;
                    active.is_dirty = true;
                }
                "backspace" => {
                    let (line, col) = active.content.backspace(active.cursor_line, active.cursor_col);
                    active.cursor_line = line;
                    active.cursor_col = col;
                    active.is_dirty = true;
                }
                "up" => {
                    if active.cursor_line > 0 {
                        active.cursor_line -= 1;
                        active.cursor_col =
                            active.cursor_col.min(active.content.lines[active.cursor_line].chars().count());
                    }
                }
                "down" => {
                    if active.cursor_line + 1 < active.content.line_count() {
                        active.cursor_line += 1;
                        active.cursor_col =
                            active.cursor_col.min(active.content.lines[active.cursor_line].chars().count());
                    }
                }
                "left" => {
                    if active.cursor_col > 0 {
                        active.cursor_col -= 1;
                    } else if active.cursor_line > 0 {
                        active.cursor_line -= 1;
                        active.cursor_col = active.content.lines[active.cursor_line].chars().count();
                    }
                }
                "right" => {
                    let line_len = active.content.lines[active.cursor_line].chars().count();
                    if active.cursor_col < line_len {
                        active.cursor_col += 1;
                    } else if active.cursor_line + 1 < active.content.line_count() {
                        active.cursor_line += 1;
                        active.cursor_col = 0;
                    }
                }
                _ => {}
            }
            refresh(&app, &e);
        });
    }

    {
        let app_weak = app.as_weak();
        let editor = editor.clone();
        app.on_open_clicked(move || {
            let app_weak = app_weak.clone();
            let editor = editor.clone();
            let _ = slint::spawn_local(async move {
                if let Ok((path, contents)) = tabs::pick_and_read_file().await {
                    let app = app_weak.unwrap();
                    let mut e = editor.borrow_mut();
                    e.watcher.watch(&path);
                    persistence::push_recent(&mut e.settings, path.clone());
                    e.tabs.push(tabs::Tab::from_file(path, &contents));
                    e.active_tab = e.tabs.len() - 1;
                    refresh(&app, &e);
                }
            });
        });
    }
    {
        let app_weak = app.as_weak();
        let editor = editor.clone();
        app.on_save_clicked(move || {
            let app_weak = app_weak.clone();
            let editor = editor.clone();
            let (path, text) = {
                let e = editor.borrow();
                (e.active().path.clone(), e.active().content.to_text())
            };
            let _ = slint::spawn_local(async move {
                if let Ok(saved_path) = tabs::save_file(path, text).await {
                    let app = app_weak.unwrap();
                    let mut e = editor.borrow_mut();
                    e.watcher.watch(&saved_path);
                    let i = e.active_tab;
                    e.tabs[i].set_path(saved_path);
                    e.tabs[i].is_dirty = false;
                    refresh(&app, &e);
                }
            });
        });
    }
    {
        let app_weak = app.as_weak();
        let editor = editor.clone();
        app.on_save_as_clicked(move || {
            let app_weak = app_weak.clone();
            let editor = editor.clone();
            let text = editor.borrow().active().content.to_text();
            let _ = slint::spawn_local(async move {
                if let Ok(saved_path) = tabs::save_file_as(text).await {
                    let app = app_weak.unwrap();
                    let mut e = editor.borrow_mut();
                    e.watcher.watch(&saved_path);
                    let i = e.active_tab;
                    e.tabs[i].set_path(saved_path);
                    e.tabs[i].is_dirty = false;
                    refresh(&app, &e);
                }
            });
        });
    }

    {
        let app_weak = app.as_weak();
        let editor = editor.clone();
        app.on_open_folder_clicked(move || {
            let app_weak = app_weak.clone();
            let editor = editor.clone();
            let _ = slint::spawn_local(async move {
                if let Ok((root, entries)) = sidebar::open_folder().await {
                    let app = app_weak.unwrap();
                    let mut e = editor.borrow_mut();
                    e.sidebar_tree = sidebar::build_nodes(entries);
                    e.settings.last_folder = Some(root);
                    refresh(&app, &e);
                }
            });
        });
    }
    {
        let app_weak = app.as_weak();
        let editor = editor.clone();
        app.on_sidebar_row_clicked(move |i| {
            let app_weak = app_weak.clone();
            let editor = editor.clone();
            let row = editor.borrow().sidebar_rows()[i as usize].path.clone();
            let is_dir = editor.borrow().sidebar_rows()[i as usize].is_dir;
            if is_dir {
                let already_expanded = {
                    let mut e = editor.borrow_mut();
                    let node = find_in_forest_mut(&mut e.sidebar_tree, &row).expect("clicked row must exist in tree");
                    let was_expanded = node.expanded;
                    node.expanded = !was_expanded;
                    was_expanded
                };
                if !already_expanded {
                    let has_children = {
                        let e = editor.borrow();
                        find_in_forest(&e.sidebar_tree, &row).map(|n| n.children.is_some()).unwrap_or(false)
                    };
                    if !has_children {
                        let _ = slint::spawn_local(async move {
                            if let Ok(entries) = sidebar::list_dir(row.clone()).await {
                                let app = app_weak.unwrap();
                                let mut e = editor.borrow_mut();
                                if let Some(node) = find_in_forest_mut(&mut e.sidebar_tree, &row) {
                                    node.children = Some(sidebar::build_nodes(entries));
                                }
                                refresh(&app, &e);
                            }
                        });
                        return;
                    }
                }
                let app = app_weak.unwrap();
                refresh(&app, &editor.borrow());
            } else {
                let _ = slint::spawn_local(async move {
                    if let Ok((path, contents)) = tabs::read_file_at(row).await {
                        let app = app_weak.unwrap();
                        let mut e = editor.borrow_mut();
                        e.watcher.watch(&path);
                        persistence::push_recent(&mut e.settings, path.clone());
                        e.tabs.push(tabs::Tab::from_file(path, &contents));
                        e.active_tab = e.tabs.len() - 1;
                        refresh(&app, &e);
                    }
                });
            }
        });
    }

    {
        let app_weak = app.as_weak();
        let editor = editor.clone();
        app.on_search_query_changed(move |q| {
            let app = app_weak.unwrap();
            let mut e = editor.borrow_mut();
            e.search.query = q.to_string();
            let haystack = e.active().content.to_text();
            e.search.refresh(&haystack);
            refresh(&app, &e);
        });
    }
    {
        let app_weak = app.as_weak();
        let editor = editor.clone();
        app.on_search_replacement_changed(move |r| {
            let app = app_weak.unwrap();
            let mut e = editor.borrow_mut();
            e.search.replace_with = r.to_string();
            refresh(&app, &e);
        });
    }
    {
        let app_weak = app.as_weak();
        let editor = editor.clone();
        app.on_search_find_next(move || {
            let app = app_weak.unwrap();
            let mut e = editor.borrow_mut();
            if let Some(cur) = e.search.current_match {
                e.search.current_match = Some((cur + 1) % e.search.matches.len().max(1));
            }
            refresh(&app, &e);
        });
    }
    {
        let app_weak = app.as_weak();
        let editor = editor.clone();
        app.on_search_replace_one(move || {
            let app = app_weak.unwrap();
            let mut e = editor.borrow_mut();
            if let Some(cur) = e.search.current_match {
                let at = e.search.matches[cur];
                let replace_with = e.search.replace_with.clone();
                let haystack = e.active().content.to_text();
                let result = search::replace_one(&haystack, &replace_with, at);
                e.active_mut().content = textsurface::LineBuffer::from_str(&result);
                e.active_mut().is_dirty = true;
                e.active_mut().cursor_line = 0;
                e.active_mut().cursor_col = 0;
                let haystack = e.active().content.to_text();
                e.search.refresh(&haystack);
            }
            refresh(&app, &e);
        });
    }
    {
        let app_weak = app.as_weak();
        let editor = editor.clone();
        app.on_search_replace_all(move || {
            let app = app_weak.unwrap();
            let mut e = editor.borrow_mut();
            let query = e.search.query.clone();
            let replace_with = e.search.replace_with.clone();
            let haystack = e.active().content.to_text();
            let (result, _count) = search::replace_all(&haystack, &query, &replace_with);
            e.active_mut().content = textsurface::LineBuffer::from_str(&result);
            e.active_mut().is_dirty = true;
            e.active_mut().cursor_line = 0;
            e.active_mut().cursor_col = 0;
            let haystack = e.active().content.to_text();
            e.search.refresh(&haystack);
            refresh(&app, &e);
        });
    }
    {
        let app_weak = app.as_weak();
        let editor = editor.clone();
        app.on_search_closed(move || {
            let app = app_weak.unwrap();
            let mut e = editor.borrow_mut();
            e.search.open = false;
            e.search.replace_open = false;
            refresh(&app, &e);
        });
    }

    {
        let app_weak = app.as_weak();
        let editor = editor.clone();
        app.on_editor_shortcut(move |key, shift| {
            let app = app_weak.unwrap();
            let key = key.as_str();
            if shortcuts::matches_save_as(key, shift) {
                app.invoke_save_as_clicked();
            } else if shortcuts::matches_save(key, shift) {
                app.invoke_save_clicked();
            } else if shortcuts::matches_open(key) {
                app.invoke_open_clicked();
            } else if shortcuts::matches_new_tab(key) {
                app.invoke_new_tab_clicked();
            } else if shortcuts::matches_find(key) {
                let mut e = editor.borrow_mut();
                e.search.open = true;
                e.search.replace_open = false;
                refresh(&app, &e);
            } else if shortcuts::matches_replace(key) {
                let mut e = editor.borrow_mut();
                e.search.open = true;
                e.search.replace_open = true;
                refresh(&app, &e);
            } else if shortcuts::matches_close_tab(key) {
                let active = editor.borrow().active_tab as i32;
                app.invoke_tab_closed(active);
            } else if shortcuts::matches_next_tab(key) {
                let next = {
                    let e = editor.borrow();
                    (e.active_tab + 1) % e.tabs.len()
                };
                app.invoke_tab_clicked(next as i32);
            }
        });
    }

    {
        let app_weak = app.as_weak();
        let editor = editor.clone();
        app.on_reload_clicked(move || {
            let app_weak = app_weak.clone();
            let editor = editor.clone();
            let path = editor.borrow().active().path.clone();
            let Some(path) = path else { return };
            let _ = slint::spawn_local(async move {
                if let Ok((_path, contents)) = tabs::read_file_at(path).await {
                    let app = app_weak.unwrap();
                    let mut e = editor.borrow_mut();
                    let i = e.active_tab;
                    e.tabs[i].content = textsurface::LineBuffer::from_str(&contents);
                    e.tabs[i].is_dirty = false;
                    e.tabs[i].changed_externally = false;
                    e.tabs[i].cursor_line = 0;
                    e.tabs[i].cursor_col = 0;
                    refresh(&app, &e);
                }
            });
        });
    }

    let watch_timer = slint::Timer::default();
    {
        let app_weak = app.as_weak();
        let editor = editor.clone();
        watch_timer.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(400), move || {
            let Some(app) = app_weak.upgrade() else { return };
            let mut e = editor.borrow_mut();
            let msgs = e.watcher.poll();
            if msgs.is_empty() {
                return;
            }
            for msg in msgs {
                let changed_path = match msg {
                    watcher::WatchMsg::Changed(p) | watcher::WatchMsg::Removed(p) => p,
                };
                if let Some(tab) = e.tabs.iter_mut().find(|t| t.path.as_deref() == Some(changed_path.as_path())) {
                    tab.changed_externally = true;
                }
            }
            refresh(&app, &e);
        });
    }

    {
        let mut e = editor.borrow_mut();
        e.settings = persistence::load_sync();
        if let Some(folder) = e.settings.last_folder.clone() {
            if let Ok(entries) = sidebar::list_dir_sync(&folder) {
                e.sidebar_tree = sidebar::build_nodes(entries);
            }
        }
        refresh(&app, &e);
    }

    {
        let editor = editor.clone();
        app.window().on_close_requested(move || {
            persistence::save_sync(&editor.borrow().settings);
            slint::CloseRequestResponse::HideWindow
        });
    }

    {
        let app_weak = app.as_weak();
        let editor = editor.clone();
        app.on_close_confirm_save(move || {
            let app_weak = app_weak.clone();
            let editor = editor.clone();
            let Some(i) = editor.borrow().pending_close else { return };
            let (path, text) = {
                let e = editor.borrow();
                (e.tabs[i].path.clone(), e.tabs[i].content.to_text())
            };
            let _ = slint::spawn_local(async move {
                if let Ok(saved_path) = tabs::save_file(path, text).await {
                    let app = app_weak.unwrap();
                    let mut e = editor.borrow_mut();
                    e.watcher.watch(&saved_path);
                    e.tabs[i].set_path(saved_path);
                    e.pending_close = None;
                    e.close_tab_now(i);
                    refresh(&app, &e);
                }
            });
        });
    }
    {
        let app_weak = app.as_weak();
        let editor = editor.clone();
        app.on_close_confirm_discard(move || {
            let app = app_weak.unwrap();
            let mut e = editor.borrow_mut();
            if let Some(i) = e.pending_close.take() {
                e.close_tab_now(i);
            }
            refresh(&app, &e);
        });
    }
    {
        let app_weak = app.as_weak();
        let editor = editor.clone();
        app.on_close_confirm_cancel(move || {
            let app = app_weak.unwrap();
            let mut e = editor.borrow_mut();
            e.pending_close = None;
            refresh(&app, &e);
        });
    }

    app.run()
}

fn find_in_forest<'a>(nodes: &'a [sidebar::FileNode], target: &std::path::Path) -> Option<&'a sidebar::FileNode> {
    nodes.iter().find_map(|n| sidebar::find_node(n, target))
}

fn find_in_forest_mut<'a>(
    nodes: &'a mut [sidebar::FileNode],
    target: &std::path::Path,
) -> Option<&'a mut sidebar::FileNode> {
    nodes.iter_mut().find_map(|n| sidebar::find_node_mut(n, target))
}

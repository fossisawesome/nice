mod highlight;
mod persistence;
mod shortcuts;
mod sidebar;
mod tabs;

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;

use iced::advanced::text::highlighter::Format;
use iced::widget::text::Wrapping;
use iced::widget::{
    button, column, container, mouse_area, pick_list, row, scrollable, slider, space, stack,
    text, text_editor, text_input,
};
use iced::{window, Border, Color, Element, Font, Length, Padding, Subscription, Task, Theme};

use persistence::{Settings, Theme as AppTheme};
use sidebar::FileNode;
use tabs::Tab;

const CODE_FONT: Font = Font::with_name("Cascadia Code");

fn pad(top: f32, right: f32, bottom: f32, left: f32) -> Padding {
    Padding { top, right, bottom, left }
}

fn pad2(vertical: f32, horizontal: f32) -> Padding {
    Padding { top: vertical, right: horizontal, bottom: vertical, left: horizontal }
}

fn hspace<'a>() -> Element<'a, Message> {
    space::horizontal().into()
}

mod colors {
    use iced::Color;

    pub fn root_bg() -> Color { Color::from_rgb8(0x07, 0x09, 0x0a) }
    pub fn panel_bg() -> Color { Color::from_rgba8(0x0e, 0x16, 0x12, 0.55) }
    pub fn sidebar_bg() -> Color { Color::from_rgba8(0x0c, 0x14, 0x10, 0.55) }
    pub fn pill_bg() -> Color { Color::from_rgba8(0x14, 0x23, 0x1c, 0.55) }
    pub fn pill_bg_strong() -> Color { Color::from_rgba8(0x14, 0x23, 0x1c, 0.65) }
    pub fn border_soft() -> Color { Color::from_rgba8(0x5f, 0xfb, 0xb0, 0.10) }
    pub fn border() -> Color { Color::from_rgba8(0x5f, 0xfb, 0xb0, 0.15) }
    pub fn border_strong() -> Color { Color::from_rgba8(0x5f, 0xfb, 0xb0, 0.18) }
    pub fn border_faint() -> Color { Color::from_rgba8(0x5f, 0xfb, 0xb0, 0.08) }
    pub fn accent() -> Color { Color::from_rgb8(0x5f, 0xfb, 0xb0) }
    pub fn accent_ink() -> Color { Color::from_rgb8(0x07, 0x09, 0x0a) }
    pub fn active_text() -> Color { Color::from_rgb8(0xea, 0xff, 0xf3) }
    pub fn folder_text() -> Color { Color::from_rgb8(0x9f, 0xc2, 0xaf) }
    pub fn file_text() -> Color { Color::from_rgb8(0x72, 0x91, 0x7f) }
    pub fn row_active_bg() -> Color { Color::from_rgba8(0x5f, 0xfb, 0xb0, 0.10) }
    pub fn tab_active_bg() -> Color { Color::from_rgb8(0x10, 0x16, 0x0f) }
    pub fn tab_inactive_text() -> Color { Color::from_rgb8(0x5d, 0x78, 0x68) }
    pub fn dim_text() -> Color { Color::from_rgb8(0x4f, 0x6b, 0x5c) }
    pub fn window_ctrl() -> Color { Color::from_rgb8(0x4f, 0x6b, 0x5c) }
    pub fn ext_desc() -> Color { Color::from_rgb8(0x5d, 0x78, 0x68) }
    pub fn ext_name() -> Color { Color::from_rgb8(0xcf, 0xe9, 0xda) }
    pub fn gutter_text() -> Color { Color::from_rgb8(0x3c, 0x51, 0x47) }
    pub fn status_text() -> Color { Color::from_rgb8(0x6a, 0x85, 0x77) }
    pub fn backdrop() -> Color { Color::from_rgba8(0x02, 0x06, 0x04, 0.6) }
    pub fn modal_bg() -> Color { Color::from_rgb8(0x0c, 0x10, 0x0d) }
    pub fn modal_border() -> Color { Color::from_rgb8(0x23, 0x30, 0x28) }
    pub fn settings_bg() -> Color { Color::from_rgb8(0x0a, 0x0d, 0x0b) }
    pub fn settings_border() -> Color { Color::from_rgb8(0x1b, 0x24, 0x20) }
    pub fn settings_rail_bg() -> Color { Color::from_rgba8(0x08, 0x0e, 0x0b, 0.4) }
    pub fn label_text() -> Color { Color::from_rgb8(0x9f, 0xc2, 0xaf) }
    pub fn track_off() -> Color { Color::from_rgba8(0xff, 0xff, 0xff, 0.14) }
    pub fn light_swatch() -> Color { Color::from_rgb8(0xf4, 0xf4, 0xf0) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SidebarView {
    Files,
    Search,
    Extensions,
    Git,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsCategory {
    Editor,
    Appearance,
    Keybindings,
    Extensions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CursorStyle {
    Block,
    Line,
    Underline,
}

impl CursorStyle {
    const ALL: [CursorStyle; 3] = [CursorStyle::Block, CursorStyle::Line, CursorStyle::Underline];
    fn label(self) -> &'static str {
        match self {
            CursorStyle::Block => "Block",
            CursorStyle::Line => "Line",
            CursorStyle::Underline => "Underline",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Density {
    Comfortable,
    Compact,
}

impl Density {
    const ALL: [Density; 2] = [Density::Comfortable, Density::Compact];
    fn label(self) -> &'static str {
        match self {
            Density::Comfortable => "Comfortable",
            Density::Compact => "Compact",
        }
    }
}

struct ExtensionEntry {
    id: &'static str,
    name: &'static str,
    desc: &'static str,
    default_on: bool,
}

const EXTENSIONS: &[ExtensionEntry] = &[
    ExtensionEntry { id: "rust-analyzer", name: "rust-analyzer", desc: "Rust language support & inline diagnostics", default_on: true },
    ExtensionEntry { id: "iced-theme", name: "Iced Theme Pack", desc: "Curated color themes for Iced apps", default_on: true },
    ExtensionEntry { id: "crates-io", name: "crates.io", desc: "Inline dependency version hints", default_on: true },
    ExtensionEntry { id: "error-lens", name: "Error Lens", desc: "Inline error & warning highlighting", default_on: false },
    ExtensionEntry { id: "toml-lang", name: "Even Better TOML", desc: "Syntax + schema for Cargo.toml", default_on: true },
];

struct PaletteCommand {
    id: &'static str,
    name: &'static str,
    kbd: &'static str,
}

const COMMANDS: &[PaletteCommand] = &[
    PaletteCommand { id: "open-folder", name: "Open Folder…", kbd: "" },
    PaletteCommand { id: "goto-file", name: "Go to File…", kbd: "Ctrl P" },
    PaletteCommand { id: "format", name: "Format Document", kbd: "Shift Alt F" },
    PaletteCommand { id: "terminal", name: "Toggle Terminal", kbd: "Ctrl `" },
    PaletteCommand { id: "settings", name: "Open Settings", kbd: "Ctrl ," },
    PaletteCommand { id: "commit", name: "Git: Commit", kbd: "" },
    PaletteCommand { id: "split", name: "Split Editor Right", kbd: "Ctrl \\" },
    PaletteCommand { id: "theme", name: "Change Color Theme", kbd: "" },
    PaletteCommand { id: "find-files", name: "Find in Files", kbd: "Ctrl Shift F" },
];

struct AppState {
    tabs: Vec<Tab>,
    active: Option<u64>,
    next_tab_id: u64,

    root: Option<FileNode>,
    sidebar_view: SidebarView,
    sidebar_open: bool,

    palette_open: bool,
    palette_query: String,

    settings_open: bool,
    settings_category: SettingsCategory,
    settings: Settings,
    cursor_style: CursorStyle,
    density: Density,
    minimap: bool,
    font_family: String,
    ext_toggles: HashMap<&'static str, bool>,

    pending_close: Option<u64>,

    git_branch: Option<String>,
}

impl AppState {
    fn new() -> Self {
        let settings = persistence::load_sync();
        let root = settings.last_folder.clone().map(FileNode::root);
        let git_branch = root.as_ref().and_then(|r| git_branch_for(&r.path));

        Self {
            tabs: Vec::new(),
            active: None,
            next_tab_id: 0,
            root,
            sidebar_view: SidebarView::Files,
            sidebar_open: true,
            palette_open: false,
            palette_query: String::new(),
            settings_open: false,
            settings_category: SettingsCategory::Editor,
            settings,
            cursor_style: CursorStyle::Block,
            density: Density::Comfortable,
            minimap: false,
            font_family: "IBM Plex Mono".to_string(),
            ext_toggles: HashMap::new(),
            pending_close: None,
            git_branch,
        }
    }

    fn active_tab(&self) -> Option<&Tab> {
        self.active.and_then(|id| self.tabs.iter().find(|t| t.id == id))
    }

    fn active_tab_mut(&mut self) -> Option<&mut Tab> {
        let id = self.active?;
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    fn ext_enabled(&self, id: &str) -> bool {
        if let Some(v) = self.ext_toggles.get(id) {
            return *v;
        }
        EXTENSIONS.iter().find(|e| e.id == id).map(|e| e.default_on).unwrap_or(false)
    }

    fn open_path(&mut self, path: PathBuf) {
        if let Some(tab) = self.tabs.iter().find(|t| t.path.as_deref() == Some(path.as_path())) {
            self.active = Some(tab.id);
            return;
        }

        match tabs::read_file_sync(&path) {
            Ok(text) => {
                let id = self.next_tab_id;
                self.next_tab_id += 1;
                self.tabs.push(Tab::from_path(id, path, &text));
                self.active = Some(id);
            }
            Err(_) => {}
        }
    }

    fn save_tab(&mut self, id: u64) {
        let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) else { return };

        let path = match tab.path.clone() {
            Some(p) => Some(p),
            None => rfd::FileDialog::new().save_file(),
        };

        let Some(path) = path else { return };

        if tabs::write_file_sync(&path, &tab.content.text()).is_ok() {
            tab.path = Some(path.clone());
            tab.title = tabs::file_title(&path);
            tab.language = tabs::language_for(&path);
            tab.dirty = false;
        }
    }

    fn close_tab_now(&mut self, id: u64) {
        self.tabs.retain(|t| t.id != id);
        if self.active == Some(id) {
            self.active = self.tabs.last().map(|t| t.id);
        }
        self.pending_close = None;
    }
}

fn git_branch_for(folder: &PathBuf) -> Option<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let branch = String::from_utf8(output.stdout).ok()?.trim().to_string();
    if branch.is_empty() {
        None
    } else {
        Some(branch)
    }
}

#[derive(Debug, Clone)]
enum Message {
    Keyboard(iced::keyboard::Event),

    SetSidebarView(SidebarView),
    ToggleSidebar,
    ToggleFolder(PathBuf),
    OpenFile(PathBuf),

    SelectTab(u64),
    CloseTabRequest(u64),
    ConfirmCloseSave,
    ConfirmCloseDiscard,
    ConfirmCloseCancel,

    Edit(text_editor::Action),
    Save,

    OpenPalette,
    ClosePalette,
    PaletteQueryChanged(String),
    RunCommand(&'static str),

    OpenSettings,
    CloseSettings,
    SetSettingsCategory(SettingsCategory),
    FontSizeChanged(u16),
    TabSizeChanged(u8),
    FontFamilyChanged(String),
    SetCursorStyle(CursorStyle),
    ToggleWordWrap,
    ToggleMinimap,
    ToggleAutoSave,
    SetTheme(AppTheme),
    SetDensity(Density),
    ToggleExtension(&'static str),

    WindowDragStart,
    WindowMinimize,
    WindowToggleMaximize,
    WindowClose,

    Noop,
}

fn main() -> iced::Result {
    iced::application(AppState::new, update, view)
        .title("ICED EDITOR")
        .subscription(subscription)
        .theme(|_state: &AppState| Theme::Dark)
        .window(window::Settings {
            size: iced::Size::new(1280.0, 800.0),
            decorations: false,
            ..window::Settings::default()
        })
        .centered()
        .font(include_bytes!("../assets/CascadiaCode-Regular.ttf").as_slice())
        .font(include_bytes!("../assets/SymbolsNerdFontMono-Regular.ttf").as_slice())
        .default_font(CODE_FONT)
        .run()
}

fn subscription(_state: &AppState) -> Subscription<Message> {
    iced::keyboard::listen().map(Message::Keyboard)
}

fn update(state: &mut AppState, message: Message) -> Task<Message> {
    match message {
        Message::Keyboard(event) => return handle_keyboard(state, event),

        Message::SetSidebarView(view) => {
            state.sidebar_view = view;
            state.sidebar_open = true;
        }
        Message::ToggleSidebar => state.sidebar_open = !state.sidebar_open,
        Message::ToggleFolder(path) => {
            if let Some(root) = &mut state.root {
                root.toggle(&path);
            }
        }
        Message::OpenFile(path) => state.open_path(path),

        Message::SelectTab(id) => state.active = Some(id),
        Message::CloseTabRequest(id) => {
            let dirty = state.tabs.iter().find(|t| t.id == id).map(|t| t.dirty).unwrap_or(false);
            if dirty {
                state.pending_close = Some(id);
            } else {
                state.close_tab_now(id);
            }
        }
        Message::ConfirmCloseSave => {
            if let Some(id) = state.pending_close {
                state.save_tab(id);
                state.close_tab_now(id);
            }
        }
        Message::ConfirmCloseDiscard => {
            if let Some(id) = state.pending_close {
                state.close_tab_now(id);
            }
        }
        Message::ConfirmCloseCancel => state.pending_close = None,

        Message::Edit(action) => {
            let auto_save = state.settings.auto_save;
            if let Some(tab) = state.active_tab_mut() {
                let is_edit = matches!(action, text_editor::Action::Edit(_));
                tab.content.perform(action);
                if is_edit {
                    tab.dirty = true;
                }
            }
            if auto_save {
                if let Some(id) = state.active {
                    state.save_tab(id);
                }
            }
        }
        Message::Save => {
            if let Some(id) = state.active {
                state.save_tab(id);
            }
        }

        Message::OpenPalette => {
            state.palette_open = true;
            state.palette_query.clear();
        }
        Message::ClosePalette => state.palette_open = false,
        Message::PaletteQueryChanged(q) => state.palette_query = q,
        Message::RunCommand(id) => return run_command(state, id),

        Message::OpenSettings => state.settings_open = true,
        Message::CloseSettings => state.settings_open = false,
        Message::SetSettingsCategory(cat) => state.settings_category = cat,
        Message::FontSizeChanged(size) => {
            state.settings.font_size = size;
            persistence::save_sync(&state.settings);
        }
        Message::TabSizeChanged(size) => {
            state.settings.tab_size = size;
            persistence::save_sync(&state.settings);
        }
        Message::FontFamilyChanged(family) => state.font_family = family,
        Message::SetCursorStyle(style) => state.cursor_style = style,
        Message::ToggleWordWrap => {
            state.settings.word_wrap = !state.settings.word_wrap;
            persistence::save_sync(&state.settings);
        }
        Message::ToggleMinimap => state.minimap = !state.minimap,
        Message::ToggleAutoSave => {
            state.settings.auto_save = !state.settings.auto_save;
            persistence::save_sync(&state.settings);
        }
        Message::SetTheme(theme) => {
            state.settings.theme = theme;
            persistence::save_sync(&state.settings);
        }
        Message::SetDensity(density) => state.density = density,
        Message::ToggleExtension(id) => {
            let current = state.ext_enabled(id);
            state.ext_toggles.insert(id, !current);
        }

        Message::WindowDragStart => {
            return window::latest().and_then(window::drag);
        }
        Message::WindowMinimize => {
            return window::latest().and_then(|id| window::minimize(id, true));
        }
        Message::WindowToggleMaximize => {
            return window::latest().and_then(window::toggle_maximize);
        }
        Message::WindowClose => {
            return window::latest().and_then(window::close);
        }

        Message::Noop => {}
    }

    Task::none()
}

fn handle_keyboard(state: &mut AppState, event: iced::keyboard::Event) -> Task<Message> {
    if let iced::keyboard::Event::KeyPressed { key, modifiers, .. } = event {
        if shortcuts::matches_save(&key, modifiers) {
            return update(state, Message::Save);
        }
        if shortcuts::matches_palette(&key, modifiers) {
            return update(state, if state.palette_open { Message::ClosePalette } else { Message::OpenPalette });
        }
        if shortcuts::matches_settings(&key, modifiers) {
            return update(state, Message::OpenSettings);
        }
        if shortcuts::matches_quick_open(&key, modifiers) {
            return run_command(state, "goto-file");
        }
        if shortcuts::matches_toggle_sidebar(&key, modifiers) {
            return update(state, Message::ToggleSidebar);
        }
        if shortcuts::matches_close_tab(&key, modifiers) {
            if let Some(id) = state.active {
                return update(state, Message::CloseTabRequest(id));
            }
        }
        if shortcuts::matches_escape(&key) {
            if state.palette_open {
                state.palette_open = false;
            } else if state.settings_open {
                state.settings_open = false;
            } else if state.pending_close.is_some() {
                state.pending_close = None;
            }
        }
    }
    Task::none()
}

fn run_command(state: &mut AppState, id: &'static str) -> Task<Message> {
    state.palette_open = false;
    match id {
        "open-folder" => {
            if let Some(path) = rfd::FileDialog::new().pick_folder() {
                state.settings.last_folder = Some(path.clone());
                persistence::save_sync(&state.settings);
                state.git_branch = git_branch_for(&path);
                state.root = Some(FileNode::root(path));
            }
        }
        "goto-file" => {
            if let Some(path) = rfd::FileDialog::new().pick_file() {
                state.open_path(path);
            }
        }
        "settings" => state.settings_open = true,
        "theme" => {
            state.settings.theme = match state.settings.theme {
                AppTheme::Dark => AppTheme::Light,
                AppTheme::Light => AppTheme::Dark,
            };
            persistence::save_sync(&state.settings);
        }
        // format / terminal / commit / split / find-files: no handler in the
        // source design either — listed for fidelity, intentionally inert.
        _ => {}
    }
    Task::none()
}

fn view(state: &AppState) -> Element<'_, Message> {
    let body = column![title_bar(state), main_row(state),]
        .width(Length::Fill)
        .height(Length::Fill);

    let frame = container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_theme| container::Style {
            background: Some(colors::root_bg().into()),
            ..container::Style::default()
        });

    let mut layers: Vec<Element<'_, Message>> = vec![frame.into(), status_bar(state).into()];

    if state.palette_open {
        layers.push(command_palette(state));
    }
    if state.settings_open {
        layers.push(settings_modal(state));
    }
    if state.pending_close.is_some() {
        layers.push(close_guard_modal(state));
    }

    stack(layers).width(Length::Fill).height(Length::Fill).into()
}

fn title_bar(_state: &AppState) -> Element<'_, Message> {
    let logo = container(text(""))
        .width(14.0)
        .height(14.0)
        .style(|_| container::Style { background: Some(colors::accent().into()), ..container::Style::default() });

    let label = text("ICED EDITOR").size(12).color(colors::active_text());

    let search_pill = mouse_area(
        container(row![text("\u{2315}").color(colors::accent()), text("Search or jump to…").size(11).color(colors::label_text()), text("^K").size(11).color(colors::status_text())]
            .spacing(7)
            .align_y(iced::Alignment::Center))
            .padding(pad2(6.0, 18.0))
            .style(|_| pill_style()),
    )
    .on_press(Message::OpenPalette);

    let gear = mouse_area(
        container(text("\u{2699}").color(colors::file_text()))
            .width(28.0)
            .height(28.0)
            .align_x(iced::Alignment::Center)
            .align_y(iced::Alignment::Center)
            .style(|_| pill_style()),
    )
    .on_press(Message::OpenSettings);

    let window_controls = row![
        mouse_area(text("\u{2013}").color(colors::window_ctrl())).on_press(Message::WindowMinimize),
        mouse_area(text("\u{25a2}").color(colors::window_ctrl())).on_press(Message::WindowToggleMaximize),
        mouse_area(text("\u{d7}").color(colors::window_ctrl())).on_press(Message::WindowClose),
    ]
    .spacing(14);

    let bar_row = row![
        logo,
        label,
        hspace(),
        search_pill,
        hspace(),
        gear,
        window_controls,
    ]
    .spacing(12)
    .padding(pad2(0.0, 14.0))
    .align_y(iced::Alignment::Center)
    .height(Length::Fixed(40.0))
    .width(Length::Fill);

    mouse_area(bar_row).on_press(Message::WindowDragStart).into()
}

fn pill_style() -> container::Style {
    container::Style {
        background: Some(colors::pill_bg().into()),
        border: Border { color: colors::border_strong(), width: 1.0, radius: 0.0.into() },
        ..container::Style::default()
    }
}

fn main_row(state: &AppState) -> Element<'_, Message> {
    row![
        activity_rail(state),
        sidebar_panel(state),
        editor_column(state),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn activity_rail(state: &AppState) -> Element<'_, Message> {
    let icon = |glyph: &'static str, view: SidebarView, active: bool| -> Element<'static, Message> {
        mouse_area(
            container(text(glyph).size(14).color(if active { colors::accent() } else { colors::file_text() }))
                .width(30.0)
                .height(30.0)
                .align_x(iced::Alignment::Center)
                .align_y(iced::Alignment::Center)
                .style(move |_| container::Style {
                    background: if active { Some(colors::row_active_bg().into()) } else { None },
                    ..container::Style::default()
                }),
        )
        .on_press(Message::SetSidebarView(view))
        .into()
    };

    let rail = column![
        icon("\u{25a5}", SidebarView::Files, state.sidebar_view == SidebarView::Files),
        icon("\u{25ce}", SidebarView::Search, state.sidebar_view == SidebarView::Search),
        icon("\u{25a6}", SidebarView::Extensions, state.sidebar_view == SidebarView::Extensions),
        icon("\u{2387}", SidebarView::Git, state.sidebar_view == SidebarView::Git),
    ]
    .spacing(6)
    .padding(pad2(10.0, 0.0))
    .align_x(iced::Alignment::Center);

    container(rail)
        .width(Length::Fixed(44.0))
        .height(Length::Fill)
        .padding(pad(14.0, 0.0, 14.0, 14.0))
        .style(|_| container::Style {
            background: Some(colors::panel_bg().into()),
            border: Border { color: colors::border(), width: 1.0, radius: 0.0.into() },
            ..container::Style::default()
        })
        .into()
}

fn sidebar_panel(state: &AppState) -> Element<'_, Message> {
    let content: Element<'_, Message> = if state.sidebar_view == SidebarView::Extensions {
        extensions_panel(state)
    } else {
        explorer_panel(state)
    };

    container(scrollable(content))
        .width(Length::Fixed(230.0))
        .height(Length::Fill)
        .padding(pad(14.0, 14.0, 14.0, 10.0))
        .style(|_| container::Style {
            background: Some(colors::sidebar_bg().into()),
            border: Border { color: colors::border(), width: 1.0, radius: 0.0.into() },
            ..container::Style::default()
        })
        .into()
}

fn explorer_panel(state: &AppState) -> Element<'_, Message> {
    let header = container(text("EXPLORER").size(10).color(colors::dim_text()))
        .padding(pad(16.0, 16.0, 6.0, 16.0));

    let Some(root) = &state.root else {
        return column![
            header,
            container(
                mouse_area(text("Open Folder…").size(12).color(colors::folder_text()))
                    .on_press(Message::RunCommand("open-folder")),
            )
            .padding(pad2(3.0, 16.0)),
        ]
        .into();
    };

    let active_path = state.active_tab().and_then(|t| t.path.clone());
    let rows = sidebar::flatten(root);

    let mut col = column![header].spacing(0);
    for r in rows {
        let is_active = active_path.as_deref() == Some(r.path.as_path());
        let color = if is_active {
            colors::active_text()
        } else if r.is_dir {
            colors::folder_text()
        } else {
            colors::file_text()
        };
        let bg = if is_active { Some(colors::row_active_bg()) } else { None };

        let label = format!("{}{}", r.prefix, r.name);
        let path = r.path.clone();
        let message = if r.is_dir { Message::ToggleFolder(path) } else { Message::OpenFile(path) };

        let row_el = container(mouse_area(text(label).size(12).color(color).wrapping(Wrapping::None)).on_press(message))
            .padding(pad2(3.0, 16.0))
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: bg.map(Into::into),
                ..container::Style::default()
            });

        col = col.push(row_el);
    }

    col.into()
}

fn extensions_panel(state: &AppState) -> Element<'_, Message> {
    let header = container(text("EXTENSIONS").size(10).color(colors::dim_text()))
        .padding(pad(16.0, 16.0, 6.0, 16.0));

    let mut col = column![header].spacing(0);
    for ext in EXTENSIONS {
        let enabled = state.ext_enabled(ext.id);
        let row_el = container(
            column![
                row![
                    text(ext.name).size(12.5).color(colors::ext_name()),
                    hspace(),
                    mouse_area(toggle_pill(enabled)).on_press(Message::ToggleExtension(ext.id)),
                ]
                .align_y(iced::Alignment::Center),
                text(ext.desc).size(10.5).color(colors::ext_desc()),
            ]
            .spacing(2),
        )
        .padding(pad2(8.0, 16.0))
        .style(|_| container::Style {
            border: Border { color: colors::border_faint(), width: 1.0, radius: 0.0.into() },
            ..container::Style::default()
        });

        col = col.push(row_el);
    }

    col.into()
}

fn toggle_pill<'a>(enabled: bool) -> Element<'a, Message> {
    let knob = container(text(""))
        .width(11.0)
        .height(11.0)
        .style(|_| container::Style { background: Some(colors::accent_ink().into()), border: Border { radius: 6.0.into(), ..Border::default() }, ..container::Style::default() });

    container(knob)
        .width(26.0)
        .height(15.0)
        .padding(2.0)
        .align_x(if enabled { iced::Alignment::End } else { iced::Alignment::Start })
        .style(move |_| container::Style {
            background: Some((if enabled { colors::accent() } else { colors::track_off() }).into()),
            border: Border { radius: 8.0.into(), ..Border::default() },
            ..container::Style::default()
        })
        .into()
}

fn editor_column(state: &AppState) -> Element<'_, Message> {
    column![tab_bar(state), editor_area(state)]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn tab_bar(state: &AppState) -> Element<'_, Message> {
    let mut row_el = row![].spacing(8).padding(pad(14.0, 18.0, 8.0, 18.0));

    for (i, tab) in state.tabs.iter().enumerate() {
        let active = state.active == Some(tab.id);
        let bg = if active { colors::tab_active_bg() } else { Color::TRANSPARENT };
        let fg = if active { colors::active_text() } else { colors::tab_inactive_text() };

        let label = format!("[{}] {}", i + 1, tab.display_title());
        let id = tab.id;

        let chip = container(
            row![
                mouse_area(text(label).size(12).color(fg)).on_press(Message::SelectTab(id)),
                mouse_area(text("\u{d7}").size(13).color(fg)).on_press(Message::CloseTabRequest(id)),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
        )
        .padding(pad2(7.0, 16.0))
        .style(move |_| container::Style { background: Some(bg.into()), ..container::Style::default() });

        row_el = row_el.push(chip);
    }

    scrollable(row_el).direction(scrollable::Direction::Horizontal(scrollable::Scrollbar::default())).into()
}

const LINE_HEIGHT: f32 = 20.0;

fn editor_area(state: &AppState) -> Element<'_, Message> {
    let Some(tab) = state.active_tab() else {
        return container(text("")).width(Length::Fill).height(Length::Fill).into();
    };

    let wrapping = if state.settings.word_wrap { Wrapping::Word } else { Wrapping::None };

    // `text_editor` defaults to `Length::Shrink` (sized to its full content,
    // no internal clipping/scrolling), so pairing it with a gutter column
    // inside one shared `scrollable` keeps both in lockstep.
    let mut gutter = column![].spacing(0.0);
    for n in 1..=tab.content.line_count() {
        gutter = gutter.push(
            text(n.to_string())
                .size(12.0)
                .line_height(text::LineHeight::Absolute(LINE_HEIGHT.into()))
                .width(38.0)
                .align_x(iced::alignment::Horizontal::Right)
                .color(colors::gutter_text()),
        );
    }
    let gutter = container(gutter).padding(pad(6.0, 14.0, 14.0, 0.0));

    let editor = text_editor(&tab.content)
        .font(CODE_FONT)
        .size(state.settings.font_size as f32)
        .line_height(text::LineHeight::Absolute(LINE_HEIGHT.into()))
        .padding(pad(6.0, 18.0, 14.0, 0.0))
        .wrapping(wrapping)
        .highlight_with::<highlight::RustHighlighter>((), |color, _theme| {
            Format { color: Some(*color), font: None }
        })
        .on_action(Message::Edit);

    let code = row![gutter, container(editor).width(Length::Fill)];

    container(scrollable(code)).width(Length::Fill).height(Length::Fill).into()
}

fn status_bar(state: &AppState) -> Element<'_, Message> {
    let branch = state.git_branch.clone().unwrap_or_default();
    let cursor = state.active_tab().map(|t| t.content.cursor().position).unwrap_or(iced::widget::text_editor::Position { line: 0, column: 0 });
    let lang = state.active_tab().map(|t| t.language.clone()).unwrap_or_default();

    let mut items = row![].spacing(12).align_y(iced::Alignment::Center);
    if !branch.is_empty() {
        items = items.push(text(format!("\u{2387} {branch}")).size(11).color(colors::status_text()));
    }
    if state.active_tab().is_some() {
        items = items.push(text(format!("Ln {}, Col {}", cursor.line + 1, cursor.column + 1)).size(11).color(colors::status_text()));
        items = items.push(text(lang).size(11).color(colors::accent()));
    }

    let pill = container(items)
        .padding(pad2(6.0, 16.0))
        .style(|_| container::Style {
            background: Some(colors::pill_bg_strong().into()),
            border: Border { color: colors::border(), width: 1.0, radius: 0.0.into() },
            ..container::Style::default()
        });

    container(pill)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::Alignment::End)
        .align_y(iced::Alignment::End)
        .padding(14.0)
        .into()
}

fn backdrop<'a>(content: Element<'a, Message>, on_dismiss: Message, padding_top: f32) -> Element<'a, Message> {
    let layer = container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::Alignment::Center)
        .padding(pad(padding_top, 0.0, 0.0, 0.0))
        .style(|_| container::Style { background: Some(colors::backdrop().into()), ..container::Style::default() });

    mouse_area(layer).on_press(on_dismiss).into()
}

fn command_palette(state: &AppState) -> Element<'_, Message> {
    let q = state.palette_query.trim().to_lowercase();
    let matches: Vec<&PaletteCommand> = COMMANDS.iter().filter(|c| q.is_empty() || c.name.to_lowercase().contains(&q)).collect();

    let header = row![
        text("\u{2315}").color(colors::accent()),
        text_input("Type a command…", &state.palette_query).on_input(Message::PaletteQueryChanged).style(|_theme, _status| text_input::Style {
            background: Color::TRANSPARENT.into(),
            border: Border::default(),
            icon: colors::active_text(),
            placeholder: colors::dim_text(),
            value: colors::active_text(),
            selection: colors::accent(),
        }),
    ]
    .spacing(10)
    .align_y(iced::Alignment::Center)
    .padding(pad2(14.0, 16.0));

    let mut list = column![].spacing(0);
    if matches.is_empty() {
        list = list.push(container(text("No matching commands").size(12).color(colors::dim_text())).padding(16.0));
    } else {
        for cmd in matches {
            let row_el = mouse_area(
                container(row![text(cmd.name).size(13).color(colors::ext_name()), hspace(), text(cmd.kbd).size(11).color(colors::dim_text())])
                    .padding(pad2(10.0, 16.0))
                    .width(Length::Fill),
            )
            .on_press(Message::RunCommand(cmd.id));
            list = list.push(row_el);
        }
    }

    let panel = container(column![header, list])
        .width(560.0)
        .style(|_| container::Style {
            background: Some(colors::modal_bg().into()),
            border: Border { color: colors::modal_border(), width: 1.0, radius: 6.0.into() },
            ..container::Style::default()
        });

    let stop_propagation = mouse_area(panel).on_press(Message::Noop);
    backdrop(stop_propagation.into(), Message::ClosePalette, 90.0)
}

fn settings_modal(state: &AppState) -> Element<'_, Message> {
    let categories = [SettingsCategory::Editor, SettingsCategory::Appearance, SettingsCategory::Keybindings, SettingsCategory::Extensions];
    let cat_label = |c: SettingsCategory| match c {
        SettingsCategory::Editor => "Editor",
        SettingsCategory::Appearance => "Appearance",
        SettingsCategory::Keybindings => "Keybindings",
        SettingsCategory::Extensions => "Extensions",
    };

    let mut rail = column![].spacing(0).padding(pad2(12.0, 0.0));
    for cat in categories {
        let active = state.settings_category == cat;
        let row_el = mouse_area(
            container(text(cat_label(cat)).size(13).color(if active { colors::active_text() } else { colors::file_text() }))
                .padding(pad2(10.0, 18.0))
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: if active { Some(colors::row_active_bg().into()) } else { None },
                    ..container::Style::default()
                }),
        )
        .on_press(Message::SetSettingsCategory(cat));
        rail = rail.push(row_el);
    }

    let rail_panel = container(rail).width(190.0).height(Length::Fill).style(|_| container::Style {
        background: Some(colors::settings_rail_bg().into()),
        border: Border { color: colors::border_soft(), width: 1.0, radius: 0.0.into() },
        ..container::Style::default()
    });

    let pane: Element<'_, Message> = match state.settings_category {
        SettingsCategory::Editor => editor_settings_pane(state),
        SettingsCategory::Appearance => appearance_settings_pane(state),
        SettingsCategory::Keybindings => keybindings_pane(),
        SettingsCategory::Extensions => extensions_settings_pane(state),
    };

    let header = row![
        text("Settings").size(13).color(colors::active_text()),
        hspace(),
        mouse_area(text("\u{d7}").size(16).color(colors::ext_desc())).on_press(Message::CloseSettings),
    ]
    .align_y(iced::Alignment::Center)
    .padding(pad2(0.0, 18.0))
    .height(Length::Fixed(44.0));

    let body = row![rail_panel, container(scrollable(pane)).padding(pad2(24.0, 28.0)).width(Length::Fill).height(Length::Fill)]
        .width(Length::Fill)
        .height(Length::Fill);

    let panel = container(column![header, body])
        .width(880.0)
        .height(560.0)
        .style(|_| container::Style {
            background: Some(colors::settings_bg().into()),
            border: Border { color: colors::settings_border(), width: 1.0, radius: 6.0.into() },
            ..container::Style::default()
        });

    let stop_propagation = mouse_area(panel).on_press(Message::Noop);
    backdrop(stop_propagation.into(), Message::CloseSettings, 0.0)
}

fn settings_label<'a>(label: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    text(label).size(12).color(colors::label_text()).into()
}

fn editor_settings_pane(state: &AppState) -> Element<'_, Message> {
    let font_size_row = column![
        settings_label(format!("Font Size — {}px", state.settings.font_size)),
        slider(12.0..=22.0, state.settings.font_size as f32, |v| Message::FontSizeChanged(v as u16))
            .width(240.0)
            .style(|_theme, _status| accent_slider_style()),
    ]
    .spacing(8);

    let tab_sizes = [2u8, 4, 8];
    let tab_size_row = column![
        settings_label("Tab Size"),
        pick_list(tab_sizes.to_vec(), Some(state.settings.tab_size), Message::TabSizeChanged).text_size(12),
    ]
    .spacing(8);

    let families = ["JetBrains Mono", "Fira Code", "IBM Plex Mono", "Cascadia Code"];
    let family_row = column![
        settings_label("Font Family"),
        pick_list(families.to_vec(), Some(state.font_family.as_str()), |s: &str| Message::FontFamilyChanged(s.to_string())).text_size(12),
    ]
    .spacing(8);

    let mut cursor_row = row![].spacing(4);
    for style in CursorStyle::ALL {
        let active = state.cursor_style == style;
        cursor_row = cursor_row.push(
            mouse_area(
                container(text(style.label()).size(12).color(if active { colors::accent_ink() } else { colors::file_text() }))
                    .padding(pad2(5.0, 12.0))
                    .style(move |_| container::Style { background: if active { Some(colors::accent().into()) } else { None }, ..container::Style::default() }),
            )
            .on_press(Message::SetCursorStyle(style)),
        );
    }

    let toggle_row = |label: &'static str, value: bool, msg: Message| -> Element<'_, Message> {
        row![text(label).size(12).color(colors::label_text()), hspace(), mouse_area(toggle_pill(value)).on_press(msg)]
            .width(280.0)
            .align_y(iced::Alignment::Center)
            .into()
    };

    column![
        font_size_row,
        row![tab_size_row, family_row].spacing(32),
        column![settings_label("Cursor Style"), cursor_row].spacing(8),
        toggle_row("Word Wrap", state.settings.word_wrap, Message::ToggleWordWrap),
        toggle_row("Minimap", state.minimap, Message::ToggleMinimap),
        toggle_row("Auto Save", state.settings.auto_save, Message::ToggleAutoSave),
    ]
    .spacing(20)
    .into()
}

fn appearance_settings_pane(state: &AppState) -> Element<'_, Message> {
    let dark_active = state.settings.theme == AppTheme::Dark;
    let swatch = |color: Color, active: bool, theme: AppTheme| -> Element<'_, Message> {
        mouse_area(
            container(text(""))
                .width(90.0)
                .height(56.0)
                .style(move |_| container::Style {
                    background: Some(color.into()),
                    border: Border { color: if active { colors::accent() } else { Color::TRANSPARENT }, width: 2.0, radius: 0.0.into() },
                    ..container::Style::default()
                }),
        )
        .on_press(Message::SetTheme(theme))
        .into()
    };

    let theme_row = row![swatch(colors::root_bg(), dark_active, AppTheme::Dark), swatch(colors::light_swatch(), !dark_active, AppTheme::Light)].spacing(10);

    let mut density_row = row![].spacing(4);
    for d in Density::ALL {
        let active = state.density == d;
        density_row = density_row.push(
            mouse_area(
                container(text(d.label()).size(12).color(if active { colors::accent_ink() } else { colors::file_text() }))
                    .padding(pad2(5.0, 12.0))
                    .style(move |_| container::Style { background: if active { Some(colors::accent().into()) } else { None }, ..container::Style::default() }),
            )
            .on_press(Message::SetDensity(d)),
        );
    }

    column![
        column![settings_label("Theme"), theme_row].spacing(8),
        column![settings_label("UI Density"), density_row].spacing(8),
    ]
    .spacing(20)
    .into()
}

fn keybindings_pane<'a>() -> Element<'a, Message> {
    let entries = [
        ("Save", "Ctrl S"),
        ("Command Palette", "Ctrl K"),
        ("Quick Open", "Ctrl P"),
        ("Toggle Sidebar", "Ctrl B"),
        ("Format Document", "Shift Alt F"),
    ];

    let mut col = column![].spacing(10);
    for (label, kbd) in entries {
        col = col.push(row![text(label).size(12).color(colors::label_text()), hspace(), text(kbd).size(12).color(colors::ext_desc())].width(340.0));
    }
    col.into()
}

fn extensions_settings_pane(state: &AppState) -> Element<'_, Message> {
    let mut col = column![].spacing(0);
    for ext in EXTENSIONS {
        let enabled = state.ext_enabled(ext.id);
        let row_el = container(
            row![
                column![text(ext.name).size(12.5).color(colors::ext_name()), text(ext.desc).size(10.5).color(colors::ext_desc())].spacing(2),
                hspace(),
                mouse_area(toggle_pill(enabled)).on_press(Message::ToggleExtension(ext.id)),
            ]
            .align_y(iced::Alignment::Center)
            .width(420.0),
        )
        .padding(pad2(8.0, 0.0))
        .style(|_| container::Style { border: Border { color: colors::border_soft(), width: 1.0, radius: 0.0.into() }, ..container::Style::default() });
        col = col.push(row_el);
    }
    col.into()
}

fn close_guard_modal(state: &AppState) -> Element<'_, Message> {
    let Some(id) = state.pending_close else {
        return container(text("")).into();
    };
    let title = state.tabs.iter().find(|t| t.id == id).map(|t| t.title.clone()).unwrap_or_default();

    let body = column![
        text(format!("Save changes to {title}?")).size(13).color(colors::active_text()),
        row![
            button(text("Save").size(12)).on_press(Message::ConfirmCloseSave).style(modal_button_style(true)),
            button(text("Don't Save").size(12)).on_press(Message::ConfirmCloseDiscard).style(modal_button_style(false)),
            button(text("Cancel").size(12)).on_press(Message::ConfirmCloseCancel).style(modal_button_style(false)),
        ]
        .spacing(10),
    ]
    .spacing(18)
    .padding(20.0);

    let panel = container(body).width(360.0).style(|_| container::Style {
        background: Some(colors::modal_bg().into()),
        border: Border { color: colors::modal_border(), width: 1.0, radius: 6.0.into() },
        ..container::Style::default()
    });

    let stop_propagation = mouse_area(panel).on_press(Message::Noop);
    backdrop(stop_propagation.into(), Message::ConfirmCloseCancel, 320.0)
}

fn modal_button_style(primary: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, _status| button::Style {
        background: Some((if primary { colors::accent() } else { colors::pill_bg() }).into()),
        text_color: if primary { colors::accent_ink() } else { colors::active_text() },
        border: Border { color: colors::border(), width: 1.0, radius: 4.0.into() },
        ..button::Style::default()
    }
}

fn accent_slider_style() -> iced::widget::slider::Style {
    use iced::widget::slider::{Handle, HandleShape, Rail};

    iced::widget::slider::Style {
        rail: Rail {
            backgrounds: (colors::accent().into(), colors::track_off().into()),
            width: 4.0,
            border: Border::default(),
        },
        handle: Handle {
            shape: HandleShape::Circle { radius: 7.0 },
            background: colors::accent().into(),
            border_width: 0.0,
            border_color: Color::TRANSPARENT,
        },
    }
}

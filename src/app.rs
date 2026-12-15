use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    ops::Range,
    path::{Path, PathBuf},
    rc::Rc,
    time::Duration,
};

use eframe::egui::{
    self, Align, Align2, Key, Layout, Margin, RichText, ScrollArea, Stroke, TextEdit, TextStyle,
    Ui, Vec2,
};
use serde::{Deserialize, Serialize};

use crate::{
    agent,
    markdown::{self, MarkdownAction},
    platform,
    review::{self, Review},
    theme::{self, Palette, ThemeMode, palette},
    vault::{self, SearchHit, Vault},
    vault_watch::VaultWatch,
    widgets::{self, GraphState},
    workspace,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeMode,
    pub left_sidebar: bool,
    pub left_sidebar_width: f32,
    pub right_sidebar: bool,
    pub right_sidebar_width: f32,
    pub vault_states: BTreeMap<String, VaultState>,
    pub auto_save: bool,
    #[cfg(target_os = "linux")]
    pub close_to_tray: bool,
    pub line_numbers: bool,
    #[serde(default, skip_serializing)]
    pub readable_width: bool,
    pub editor_width: DocumentWidth,
    pub editor_alignment: DocumentAlignment,
    pub reader_width: DocumentWidth,
    pub reader_alignment: DocumentAlignment,
    pub editor_font_size: f32,
    pub reader_font_size: f32,
    pub ui_scale: f32,
    pub last_vault: Option<PathBuf>,
    pub bookmarks: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentWidth {
    Narrow,
    #[default]
    Comfortable,
    Wide,
    Full,
}

impl DocumentWidth {
    const ALL: [Self; 4] = [Self::Narrow, Self::Comfortable, Self::Wide, Self::Full];

    fn label(self) -> &'static str {
        match self {
            Self::Narrow => "Narrow",
            Self::Comfortable => "Comfortable",
            Self::Wide => "Wide",
            Self::Full => "Full width",
        }
    }

    fn editor_max_width(self) -> Option<f32> {
        match self {
            Self::Narrow => Some(640.0),
            Self::Comfortable => Some(806.0),
            Self::Wide => Some(1080.0),
            Self::Full => None,
        }
    }

    fn reader_max_width(self) -> Option<f32> {
        match self {
            Self::Narrow => Some(560.0),
            Self::Comfortable => Some(690.0),
            Self::Wide => Some(940.0),
            Self::Full => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentAlignment {
    #[default]
    Center,
    Left,
}

impl DocumentAlignment {
    const ALL: [Self; 2] = [Self::Center, Self::Left];

    fn label(self) -> &'static str {
        match self {
            Self::Center => "Centered",
            Self::Left => "Left aligned",
        }
    }

    fn centered(self) -> bool {
        matches!(self, Self::Center)
    }
}

struct LoadedSettings {
    settings: Settings,
    error: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VaultState {
    pub expanded_folders: BTreeSet<String>,
    pub open_tabs: Vec<OpenTabState>,
    pub focused_note: Option<String>,
    pub focused_caret: Option<usize>,
    pub reader_scroll_lines: BTreeMap<String, usize>,
    view_mode: ViewMode,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct OpenTabState {
    pub path: String,
    pub pinned: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Dark,
            left_sidebar: true,
            left_sidebar_width: 240.0,
            right_sidebar: true,
            right_sidebar_width: 240.0,
            vault_states: BTreeMap::new(),
            auto_save: true,
            #[cfg(target_os = "linux")]
            close_to_tray: true,
            line_numbers: true,
            readable_width: true,
            editor_width: DocumentWidth::Comfortable,
            editor_alignment: DocumentAlignment::Center,
            reader_width: DocumentWidth::Comfortable,
            reader_alignment: DocumentAlignment::Center,
            editor_font_size: 14.0,
            reader_font_size: 16.0,
            ui_scale: 1.0,
            last_vault: None,
            bookmarks: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SideView {
    Files,
    Search,
    Graph,
    Tags,
    Bookmarks,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ViewMode {
    #[default]
    Source,
    Reading,
    Split,
}

#[derive(Clone, Debug)]
struct Tab {
    path: String,
    title: String,
    buffer: String,
    saved: String,
    pinned: bool,
    scroll_to_line: Option<usize>,
}

#[derive(Default)]
struct NoteContext {
    backlinks: Vec<(String, String)>,
    outgoing: Vec<(String, String)>,
    mentions: Vec<vault::UnlinkedMention>,
}

const SIDEBAR_MIN_WIDTH: f32 = 210.0;
const SIDEBAR_MAX_WIDTH: f32 = 420.0;

#[derive(PartialEq, Eq)]
struct VaultViewKey {
    root: PathBuf,
    revision: u64,
    note: Option<String>,
}

impl VaultViewKey {
    fn new(vault: &Vault, note: Option<String>) -> Self {
        Self {
            root: vault.root.clone(),
            revision: vault.revision(),
            note,
        }
    }
}

struct FileRow {
    path: String,
    depth: usize,
    kind: FileRowKind,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
enum FileRowKind {
    Folder,
    Note,
    Image,
}

type FileTreeCache = (VaultViewKey, BTreeSet<String>, Rc<Vec<FileRow>>);

fn file_rows(vault: &Vault, expanded: &BTreeSet<String>) -> Vec<FileRow> {
    #[derive(Default)]
    struct Children<'a> {
        folders: Vec<&'a str>,
        notes: Vec<&'a str>,
        images: Vec<&'a str>,
    }

    fn parent(path: &str) -> &str {
        path.rsplit_once('/').map_or("", |(parent, _)| parent)
    }

    fn visit(
        parent: &str,
        depth: usize,
        tree: &BTreeMap<&str, Children<'_>>,
        expanded: &BTreeSet<String>,
        rows: &mut Vec<FileRow>,
    ) {
        let Some(children) = tree.get(parent) else {
            return;
        };
        for &path in &children.folders {
            rows.push(FileRow {
                path: path.to_owned(),
                depth,
                kind: FileRowKind::Folder,
            });
            if expanded.contains(path) {
                visit(path, depth + 1, tree, expanded, rows);
            }
        }
        for &path in &children.notes {
            rows.push(FileRow {
                path: path.to_owned(),
                depth,
                kind: FileRowKind::Note,
            });
        }
        for &path in &children.images {
            rows.push(FileRow {
                path: path.to_owned(),
                depth,
                kind: FileRowKind::Image,
            });
        }
    }

    let mut tree: BTreeMap<_, Children<'_>> = BTreeMap::new();
    for folder in &vault.folders {
        tree.entry(parent(folder)).or_default().folders.push(folder);
    }
    for note in vault.notes.keys() {
        tree.entry(parent(note)).or_default().notes.push(note);
    }
    for image in &vault.images {
        tree.entry(parent(image)).or_default().images.push(image);
    }
    for children in tree.values_mut() {
        children.folders.sort_unstable();
        children.notes.sort_unstable();
        children.images.sort_unstable();
    }
    let mut rows = Vec::new();
    visit("", 0, &tree, expanded, &mut rows);
    rows
}

impl Tab {
    fn new(path: String, content: String) -> Self {
        let title = Path::new(&path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&path)
            .to_owned();
        Self {
            path,
            title,
            saved: content.clone(),
            buffer: content,
            pinned: false,
            scroll_to_line: None,
        }
    }

    fn dirty(&self) -> bool {
        self.buffer != self.saved
    }
}

#[derive(Clone, Debug)]
enum Dialog {
    CreateNote {
        parent: String,
        name: String,
        template: bool,
    },
    CreateFolder {
        parent: String,
        name: String,
    },
    RenameNote {
        path: String,
        name: String,
    },
    RenameFolder {
        path: String,
        name: String,
    },
    ConfirmDelete {
        path: String,
        folder: bool,
    },
    OpenVault {
        path: String,
    },
    InsertTemplate {
        target_tab: usize,
        template: Option<String>,
    },
    Link {
        target_tab: usize,
        selection: Range<usize>,
        kind: crate::source::LinkKind,
        label: String,
        target: String,
        edit: bool,
    },
}

#[derive(Clone, Debug)]
struct LinkPicker {
    source_path: String,
    source_revision: blake3::Hash,
    selection: Range<usize>,
    label: String,
    query: String,
    selected_note: Option<String>,
    match_index: usize,
    focus_search: bool,
}

enum LinkPickerChoice {
    Note(String),
    Target(String),
    Paragraph(ParagraphTarget),
}

#[derive(Clone, Debug)]
struct ParagraphTarget {
    note_path: String,
    start_line: usize,
    end_line: usize,
    preview: String,
    block_id: Option<String>,
}

#[derive(Clone, Debug)]
enum Command {
    NewNote,
    NewFolder,
    InsertTemplate,
    DailyNote,
    RandomNote,
    QuickSwitcher,
    Search,
    Graph,
    ToggleReading,
    ToggleSplit,
    Present,
    ToggleLeftSidebar,
    ToggleRightSidebar,
    ReviewProposals,
    CopyAgentContext,
    Save,
    CloseTab,
    Bookmark,
    Settings,
    OpenVault,
}

impl Command {
    fn label(&self) -> &'static str {
        match self {
            Self::NewNote => "Create new note",
            Self::NewFolder => "Create new folder",
            Self::InsertTemplate => "Insert a template",
            Self::DailyNote => "Open today's daily note",
            Self::RandomNote => "Open a random note",
            Self::QuickSwitcher => "Quick switcher",
            Self::Search => "Search vault",
            Self::Graph => "Open graph view",
            Self::ToggleReading => "Toggle reading view",
            Self::ToggleSplit => "Toggle split preview",
            Self::Present => "Start presentation",
            Self::ToggleLeftSidebar => "Toggle left sidebar",
            Self::ToggleRightSidebar => "Toggle right sidebar",
            Self::ReviewProposals => "Review proposals",
            Self::CopyAgentContext => "Copy agent context",
            Self::Save => "Save current note",
            Self::CloseTab => "Close current tab",
            Self::Bookmark => "Bookmark current note",
            Self::Settings => "Open settings",
            Self::OpenVault => "Open another vault",
        }
    }

    fn shortcut(&self) -> &'static str {
        match self {
            Self::NewNote => "Ctrl+N",
            Self::DailyNote => "Ctrl+Shift+D",
            Self::QuickSwitcher => "Ctrl+O",
            Self::Search => "Ctrl+Shift+F",
            Self::Graph => "Ctrl+Shift+G",
            Self::ToggleReading => "Ctrl+E",
            Self::ToggleSplit => "Ctrl+Shift+E",
            Self::Present => "F5",
            Self::Save => "Ctrl+S",
            Self::CloseTab => "Ctrl+W",
            Self::Settings => "Ctrl+,",
            Self::ReviewProposals => "Ctrl+Shift+I",
            _ => "",
        }
    }

    fn icon(&self) -> widgets::Icon {
        match self {
            Self::NewNote => widgets::Icon::Plus,
            Self::NewFolder | Self::OpenVault => widgets::Icon::Folder,
            Self::InsertTemplate => widgets::Icon::Files,
            Self::DailyNote => widgets::Icon::Calendar,
            Self::RandomNote | Self::Bookmark => widgets::Icon::Star,
            Self::QuickSwitcher | Self::Search => widgets::Icon::Search,
            Self::Graph => widgets::Icon::Graph,
            Self::ToggleReading => widgets::Icon::Book,
            Self::ToggleSplit => widgets::Icon::Split,
            Self::Present => widgets::Icon::Play,
            Self::ToggleLeftSidebar => widgets::Icon::PanelLeft,
            Self::ToggleRightSidebar => widgets::Icon::PanelRight,
            Self::ReviewProposals => widgets::Icon::Inbox,
            Self::CopyAgentContext => widgets::Icon::Files,
            Self::Save => widgets::Icon::Files,
            Self::CloseTab => widgets::Icon::Close,
            Self::Settings => widgets::Icon::Settings,
        }
    }
}

const COMMANDS: &[Command] = &[
    Command::NewNote,
    Command::NewFolder,
    Command::InsertTemplate,
    Command::DailyNote,
    Command::RandomNote,
    Command::QuickSwitcher,
    Command::Search,
    Command::Graph,
    Command::ToggleReading,
    Command::ToggleSplit,
    Command::Present,
    Command::ToggleLeftSidebar,
    Command::ToggleRightSidebar,
    Command::ReviewProposals,
    Command::CopyAgentContext,
    Command::Save,
    Command::CloseTab,
    Command::Bookmark,
    Command::Settings,
    Command::OpenVault,
];

pub struct RubyApp {
    settings: Settings,
    settings_error: Option<String>,
    settings_write_blocked: bool,
    vault: Option<Vault>,
    vault_error: Option<String>,
    save_error: Option<String>,
    tabs: Vec<Tab>,
    active_tab: usize,
    side_view: SideView,
    main_view: ViewMode,
    show_graph_page: bool,
    graph_state: GraphState,
    graph_center: Option<String>,
    graph_focus: bool,
    expanded_folders: BTreeSet<String>,
    search_query: String,
    search_results: Vec<SearchHit>,
    search_content: bool,
    dialog: Option<Dialog>,
    link_picker: Option<LinkPicker>,
    command_palette: bool,
    command_query: String,
    quick_switcher: bool,
    quick_query: String,
    settings_open: bool,
    review: Review,
    review_open: bool,
    proposals: Vec<agent::Proposal>,
    review_status: Option<String>,
    copy_context: bool,
    status: String,
    last_autosave: f64,
    last_refresh: f64,
    vault_watch: VaultWatch,
    refresh_pending: bool,
    window_focused: Option<bool>,
    note_context: Option<(VaultViewKey, bool, Rc<NoteContext>)>,
    graph_data: Option<(VaultViewKey, Rc<vault::GraphData>)>,
    file_tree: Option<FileTreeCache>,
    tree_scroll_to_focused: bool,
    restore_caret_pending: bool,
    history: Vec<(String, usize)>,
    history_index: isize,
    focus_search: bool,
    focus_palette: bool,
    focus_switcher: bool,
    reader_scroll_to_line: Option<usize>,
    reader_scroll_offset: Option<f32>,
    reader_restore_position: bool,
    reader_state_dirty: bool,
    reader_initialized: BTreeSet<String>,
    split_source_caret: Option<usize>,
    split_source_focused: bool,
    presenting: bool,
    slide_index: usize,
}

impl RubyApp {
    pub fn new() -> Self {
        let loaded = load_settings();
        let settings = loaded.settings;
        let root = settings
            .last_vault
            .clone()
            .or_else(|| std::env::var_os("RUBY_VAULT").map(PathBuf::from))
            .unwrap_or_else(platform::default_vault_path);
        let mut app = Self::from_root(root, settings);
        app.settings_write_blocked = loaded.error.is_some();
        app.settings_error = loaded.error;
        app
    }

    fn from_root(root: PathBuf, mut settings: Settings) -> Self {
        let state_key = vault_state_key(&root);
        let opened = match fs::read_dir(&root) {
            Ok(mut entries) => match entries.next() {
                None => Vault::create_starter_vault(&root),
                Some(Ok(_)) => Vault::open_existing(root),
                Some(Err(err)) => Err(err),
            },
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                Vault::create_starter_vault(&root)
            }
            Err(err) => Err(err),
        };
        let (vault, error, tabs, expanded_folders, active_tab, view_mode, reader_scroll_line) =
            match opened {
                Ok(vault) => {
                    let (expanded_folders, open_tabs, focused_note, _, view_mode) =
                        restore_vault_state(&mut settings, &vault, &state_key);
                    let reader_scroll_line = focused_note.as_deref().and_then(|path| {
                        settings
                            .vault_states
                            .get(&state_key)
                            .and_then(|state| state.reader_scroll_lines.get(path).copied())
                    });
                    let mut tabs: Vec<_> = open_tabs
                        .iter()
                        .filter_map(|saved| {
                            vault.note(&saved.path).map(|note| {
                                let mut tab = Tab::new(note.path.clone(), note.content.clone());
                                tab.pinned = saved.pinned;
                                tab
                            })
                        })
                        .collect();
                    if tabs.is_empty()
                        && let Some(path) = focused_note.as_deref()
                        && let Some(note) = vault.note(path)
                    {
                        tabs.push(Tab::new(note.path.clone(), note.content.clone()));
                    }
                    let active_tab = focused_note
                        .as_deref()
                        .and_then(|path| tabs.iter().position(|tab| tab.path == path))
                        .unwrap_or(0);
                    (
                        Some(vault),
                        None,
                        tabs,
                        expanded_folders,
                        active_tab,
                        view_mode,
                        reader_scroll_line,
                    )
                }
                Err(err) => (
                    None,
                    Some(format!("Could not open vault: {err}")),
                    Vec::new(),
                    default_expanded_folders(),
                    0,
                    ViewMode::Source,
                    None,
                ),
            };
        Self {
            settings,
            settings_error: None,
            // `from_root` is also used by headless UI tests.  Those tests
            // render panels that may persist layout measurements; they must
            // never write a test instance's defaults to the user's config.
            // `new` enables writes again after loading the real settings.
            settings_write_blocked: true,
            vault,
            vault_error: error,
            save_error: None,
            tabs,
            active_tab,
            side_view: SideView::Files,
            main_view: view_mode,
            show_graph_page: false,
            graph_state: GraphState::default(),
            graph_center: None,
            graph_focus: false,
            expanded_folders,
            search_query: String::new(),
            search_results: Vec::new(),
            search_content: true,
            dialog: None,
            link_picker: None,
            command_palette: false,
            command_query: String::new(),
            quick_switcher: false,
            quick_query: String::new(),
            settings_open: false,
            review: Review::default(),
            review_open: false,
            proposals: Vec::new(),
            review_status: None,
            copy_context: false,
            status: "Vault open".to_owned(),
            last_autosave: 0.0,
            last_refresh: 0.0,
            vault_watch: VaultWatch::default(),
            refresh_pending: false,
            window_focused: None,
            note_context: None,
            graph_data: None,
            file_tree: None,
            tree_scroll_to_focused: true,
            restore_caret_pending: true,
            history: Vec::new(),
            history_index: -1,
            focus_search: false,
            focus_palette: false,
            focus_switcher: false,
            reader_scroll_to_line: reader_scroll_line,
            reader_scroll_offset: None,
            reader_restore_position: reader_scroll_line.is_some(),
            reader_state_dirty: false,
            reader_initialized: BTreeSet::new(),
            split_source_caret: None,
            split_source_focused: false,
            presenting: false,
            slide_index: 0,
        }
    }

    fn save_settings(&self) {
        if self.settings_write_blocked {
            return;
        }
        if let Err(error) = platform::write_settings(&platform::settings_path(), &self.settings) {
            eprintln!("Could not save RubyAI settings: {error}");
        }
    }

    fn persist_vault_state(&mut self) {
        let Some(root) = self.vault.as_ref().map(|vault| vault.root.clone()) else {
            return;
        };
        let key = vault_state_key(&root);
        let focused_note = self.active_path();
        let open_tabs = self
            .tabs
            .iter()
            .map(|tab| OpenTabState {
                path: tab.path.clone(),
                pinned: tab.pinned,
            })
            .collect();
        let state = self.settings.vault_states.entry(key).or_default();
        state.expanded_folders = self.expanded_folders.clone();
        if state.focused_note.as_ref() != focused_note.as_ref() {
            state.focused_caret = None;
        }
        state.focused_note = focused_note;
        state.open_tabs = open_tabs;
        state.view_mode = self.main_view;
        self.save_settings();
    }

    fn set_main_view(&mut self, view: ViewMode) {
        if self.main_view == view {
            return;
        }
        self.main_view = view;
        self.split_source_caret = None;
        self.split_source_focused = false;
        if matches!(view, ViewMode::Reading | ViewMode::Split) {
            self.queue_reader_restore();
        } else {
            self.reader_scroll_to_line = None;
            self.reader_restore_position = false;
        }
        self.persist_vault_state();
    }

    fn reader_scroll_line_for(&self, note: &str) -> Option<usize> {
        let root = self.vault.as_ref()?.root.clone();
        self.settings
            .vault_states
            .get(&vault_state_key(&root))
            .and_then(|state| state.reader_scroll_lines.get(note).copied())
    }

    fn saved_reader_scroll_line(&self) -> Option<usize> {
        let note = self.active_path()?;
        self.reader_scroll_line_for(&note)
    }

    fn queue_reader_restore(&mut self) {
        let initialized = self
            .active_path()
            .is_some_and(|path| self.reader_initialized.contains(&path));
        self.reader_scroll_to_line = (!initialized)
            .then(|| self.saved_reader_scroll_line())
            .flatten();
        self.reader_restore_position = self.reader_scroll_to_line.is_some();
        self.reader_scroll_offset = None;
    }

    fn activate_tab(&mut self, index: usize) {
        if index >= self.tabs.len() {
            return;
        }
        let changed = self.active_tab != index;
        self.active_tab = index;
        if changed {
            self.queue_reader_restore();
            self.split_source_caret = None;
            self.split_source_focused = false;
        }
    }

    fn persist_reader_scroll_line(&mut self, line: Option<usize>) {
        let Some(line) = line else { return };
        let Some(root) = self.vault.as_ref().map(|vault| vault.root.clone()) else {
            return;
        };
        let Some(note) = self.active_path() else {
            return;
        };
        let state = self
            .settings
            .vault_states
            .entry(vault_state_key(&root))
            .or_default();
        if state.reader_scroll_lines.insert(note, line) != Some(line) {
            self.reader_state_dirty = true;
        }
    }

    fn saved_focused_caret(&self) -> Option<usize> {
        let root = self.vault.as_ref()?.root.clone();
        let focused_note = self.active_path()?;
        let state = self.settings.vault_states.get(&vault_state_key(&root))?;
        (state.focused_note.as_deref() == Some(focused_note.as_str()))
            .then_some(state.focused_caret)
            .flatten()
    }

    fn persist_focused_caret(&mut self, caret: Option<usize>) {
        let Some(root) = self.vault.as_ref().map(|vault| vault.root.clone()) else {
            return;
        };
        let Some(focused_note) = self.active_path() else {
            return;
        };
        let key = vault_state_key(&root);
        let state = self.settings.vault_states.entry(key).or_default();
        let changed = state.focused_note.as_deref() != Some(focused_note.as_str())
            || state.focused_caret != caret;
        state.focused_note = Some(focused_note);
        state.focused_caret = caret;
        if changed {
            self.save_settings();
        }
    }

    fn active(&self) -> Option<&Tab> {
        self.tabs.get(self.active_tab)
    }

    fn active_path(&self) -> Option<String> {
        self.active().map(|t| t.path.clone())
    }

    fn open_note(&mut self, requested: &str) {
        let Some(vault) = &self.vault else { return };
        let source = self.active_path().unwrap_or_default();
        let anchor = requested
            .split_once('#')
            .map(|(_, anchor)| anchor.trim())
            .filter(|anchor| !anchor.is_empty())
            .map(str::to_owned);
        let Some(path) = vault.resolve(&source, requested) else {
            self.status = format!("Note not found: {requested}");
            return;
        };
        let anchor_line = anchor.as_deref().and_then(|anchor| {
            self.tabs
                .iter()
                .find(|tab| tab.path == path)
                .map(|tab| tab.buffer.as_str())
                .or_else(|| vault.note(&path).map(|note| note.content.as_str()))
                .and_then(|content| anchor_line(content, anchor))
        });
        if let Some(index) = self.tabs.iter().position(|tab| tab.path == path) {
            self.activate_tab(index);
        } else if let Some(note) = vault.note(&path) {
            self.tabs
                .push(Tab::new(note.path.clone(), note.content.clone()));
            self.activate_tab(self.tabs.len() - 1);
        }
        self.push_history();
        self.show_graph_page = false;
        if let Some(line) = anchor_line
            && let Some(tab) = self.tabs.get_mut(self.active_tab)
        {
            tab.scroll_to_line = Some(line);
            self.reader_restore_position = false;
        } else {
            self.queue_reader_restore();
        }
        if self.side_view == SideView::Search {
            self.side_view = SideView::Files;
        }
        self.persist_vault_state();
    }

    fn push_history(&mut self) {
        let Some(path) = self.active_path() else {
            return;
        };
        let entry = (path, self.active_tab);
        if self.history.last() != Some(&entry) {
            self.history
                .truncate((self.history_index + 1).max(0) as usize);
            self.history.push(entry);
            self.history_index = self.history.len() as isize - 1;
        }
    }

    fn navigate_history(&mut self, delta: isize) {
        let next = self.history_index + delta;
        if next >= 0 && (next as usize) < self.history.len() {
            self.history_index = next;
            let (path, _) = self.history[next as usize].clone();
            if !self.tabs.iter().any(|tab| tab.path == path) {
                if let Some(note) = self.vault.as_ref().and_then(|v| v.note(&path)) {
                    self.tabs
                        .push(Tab::new(note.path.clone(), note.content.clone()));
                }
            }
            if let Some(index) = self.tabs.iter().position(|t| t.path == path) {
                self.activate_tab(index);
            }
        }
    }

    fn save_active(&mut self) {
        let Some(path) = self.active_path() else {
            return;
        };
        match self.save_tab(self.active_tab) {
            Ok(()) => {
                self.status = format!("Saved {path}");
                self.save_recovery();
            }
            Err(error) => self.show_save_error(error),
        }
    }

    fn save_tab(&mut self, index: usize) -> Result<(), String> {
        let tab = &mut self.tabs[index];
        let vault = self
            .vault
            .as_mut()
            .ok_or_else(|| format!("Could not save {} because no vault is open.", tab.path))?;
        vault
            .save_note(&tab.path, &tab.buffer)
            .map_err(|err| format!("Could not save {} ({err})", tab.path))?;
        tab.saved.clone_from(&tab.buffer);
        Ok(())
    }

    fn save_all(&mut self) -> Result<usize, String> {
        let mut saved = 0;
        let mut first_error = None;
        for index in 0..self.tabs.len() {
            if self.tabs[index].dirty() {
                match self.save_tab(index) {
                    Ok(()) => saved += 1,
                    Err(error) => {
                        first_error.get_or_insert(error);
                    }
                }
            }
        }
        first_error.map_or(Ok(saved), Err)
    }

    fn show_save_error(&mut self, error: String) {
        self.status.clone_from(&error);
        self.save_error = Some(error);
    }

    pub(crate) fn handle_close_request(&mut self, ctx: &egui::Context) -> bool {
        if !ctx.input(|input| input.viewport().close_requested()) {
            return false;
        }
        if let Err(error) = self.save_all() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.show_save_error(error);
            ctx.request_repaint();
            return false;
        }
        true
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn close_to_tray(&self) -> bool {
        self.settings.close_to_tray
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn reset_window_clock(&mut self) {
        self.last_autosave = 0.0;
        self.last_refresh = 0.0;
        self.vault_watch = VaultWatch::default();
        self.window_focused = None;
    }

    fn save_recovery(&self) {
        let Some(vault) = &self.vault else { return };
        let dir = vault.root.join(".ruby").join("recovery");
        let _ = fs::create_dir_all(&dir);
        let payload = self
            .tabs
            .iter()
            .filter(|t| t.dirty())
            .map(|t| serde_json::json!({"path": t.path, "content": t.buffer}))
            .collect::<Vec<_>>();
        if !payload.is_empty() {
            let _ = fs::write(
                dir.join("session.json"),
                serde_json::to_vec_pretty(&payload).unwrap_or_default(),
            );
        }
    }

    fn create_note_dialog(&mut self, parent: String) {
        self.dialog = Some(Dialog::CreateNote {
            parent,
            name: "Untitled".to_owned(),
            template: false,
        });
    }

    fn create_folder_dialog(&mut self, parent: String) {
        self.dialog = Some(Dialog::CreateFolder {
            parent,
            name: "New folder".to_owned(),
        });
    }

    fn run_command(&mut self, command: Command) {
        match command {
            Command::NewNote => {
                let parent = self
                    .active_path()
                    .and_then(|p| {
                        Path::new(&p)
                            .parent()
                            .map(|p| p.to_string_lossy().replace('\\', "/"))
                    })
                    .unwrap_or_default();
                self.create_note_dialog(parent);
            }
            Command::NewFolder => {
                let parent = self
                    .active_path()
                    .and_then(|p| {
                        Path::new(&p)
                            .parent()
                            .map(|p| p.to_string_lossy().replace('\\', "/"))
                    })
                    .unwrap_or_default();
                self.create_folder_dialog(parent);
            }
            Command::InsertTemplate => {
                if !self.tabs.is_empty() {
                    self.dialog = Some(Dialog::InsertTemplate {
                        target_tab: self.active_tab,
                        template: None,
                    });
                }
            }
            Command::DailyNote => self.open_daily_note(),
            Command::RandomNote => {
                if let Some(path) = self
                    .vault
                    .as_ref()
                    .and_then(Vault::random_note)
                    .map(|n| n.path.clone())
                {
                    self.open_note(&path);
                }
            }
            Command::QuickSwitcher => {
                self.quick_switcher = true;
                self.quick_query.clear();
                self.focus_switcher = true;
            }
            Command::Search => {
                self.side_view = SideView::Search;
                self.show_graph_page = false;
                self.settings.left_sidebar = true;
                self.focus_search = true;
            }
            Command::Graph => {
                self.side_view = SideView::Graph;
                self.show_graph_page = true;
                self.settings.left_sidebar = true;
                self.graph_focus = false;
            }
            Command::ToggleReading => {
                let view = match self.main_view {
                    ViewMode::Source => ViewMode::Reading,
                    ViewMode::Reading => ViewMode::Source,
                    ViewMode::Split => ViewMode::Source,
                };
                self.set_main_view(view);
            }
            Command::ToggleSplit => {
                let view = match self.main_view {
                    ViewMode::Split => ViewMode::Source,
                    _ => ViewMode::Split,
                };
                self.set_main_view(view);
            }
            Command::Present => {
                self.presenting = true;
                self.slide_index = 0;
            }
            Command::ToggleLeftSidebar => self.settings.left_sidebar = !self.settings.left_sidebar,
            Command::ReviewProposals => self.open_review(),
            Command::CopyAgentContext => self.copy_context = true,
            Command::ToggleRightSidebar => {
                self.settings.right_sidebar = !self.settings.right_sidebar
            }
            Command::Save => self.save_active(),
            Command::CloseTab => self.close_tab(self.active_tab),
            Command::Bookmark => self.toggle_bookmark(),
            Command::Settings => self.settings_open = true,
            Command::OpenVault => {
                self.dialog = Some(Dialog::OpenVault {
                    path: self
                        .vault
                        .as_ref()
                        .map(|v| v.root.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                });
            }
        }
        self.command_palette = false;
        self.command_query.clear();
    }

    fn close_tab(&mut self, index: usize) {
        if index >= self.tabs.len() {
            return;
        }
        if self.tabs[index].dirty()
            && let Err(error) = self.save_tab(index)
        {
            self.show_save_error(error);
            return;
        }
        self.tabs.remove(index);
        if self.tabs.is_empty() {
            self.active_tab = 0;
        } else if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        } else if self.active_tab > index {
            self.active_tab -= 1;
        }
        self.queue_reader_restore();
        self.persist_vault_state();
    }

    fn toggle_bookmark(&mut self) {
        let Some(path) = self.active_path() else {
            return;
        };
        if let Some(index) = self.settings.bookmarks.iter().position(|p| p == &path) {
            self.settings.bookmarks.remove(index);
            self.status = "Bookmark removed".to_owned();
        } else {
            self.settings.bookmarks.push(path);
            self.status = "Bookmark added".to_owned();
        }
        self.save_settings();
    }

    fn open_daily_note(&mut self) {
        let template = self
            .vault
            .as_ref()
            .and_then(|v| v.note("Templates/Daily note.md"))
            .map(|n| n.content.clone());
        let Some(vault) = &mut self.vault else { return };
        match vault.ensure_daily_note(template.as_deref()) {
            Ok(path) => {
                let content = vault
                    .note(&path)
                    .map(|n| n.content.clone())
                    .unwrap_or_default();
                if let Some(index) = self.tabs.iter().position(|t| t.path == path) {
                    self.activate_tab(index);
                } else {
                    self.tabs.push(Tab::new(path.clone(), content));
                    self.activate_tab(self.tabs.len() - 1);
                }
                self.main_view = ViewMode::Source;
                self.split_source_caret = None;
                self.split_source_focused = false;
                self.show_graph_page = false;
                self.status = format!("Opened daily note · {path}");
                self.persist_vault_state();
            }
            Err(err) => self.status = format!("Could not open daily note: {err}"),
        }
    }

    fn open_vault(&mut self, path: PathBuf) {
        if let Err(error) = self.save_all() {
            self.show_save_error(error);
            return;
        }
        match Vault::open(path.clone()) {
            Ok(vault) => {
                let state_key = vault_state_key(&vault.root);
                let (expanded_folders, open_tabs, focused_note, _, view_mode) =
                    restore_vault_state(&mut self.settings, &vault, &state_key);
                let reader_scroll_line = focused_note.as_deref().and_then(|path| {
                    self.settings
                        .vault_states
                        .get(&state_key)
                        .and_then(|state| state.reader_scroll_lines.get(path).copied())
                });
                self.tabs = open_tabs
                    .iter()
                    .filter_map(|saved| {
                        vault.note(&saved.path).map(|note| {
                            let mut tab = Tab::new(note.path.clone(), note.content.clone());
                            tab.pinned = saved.pinned;
                            tab
                        })
                    })
                    .collect();
                if self.tabs.is_empty()
                    && let Some(path) = focused_note.as_deref()
                    && let Some(note) = vault.note(path)
                {
                    self.tabs
                        .push(Tab::new(note.path.clone(), note.content.clone()));
                }
                self.active_tab = focused_note
                    .as_deref()
                    .and_then(|path| self.tabs.iter().position(|tab| tab.path == path))
                    .unwrap_or(0);
                self.expanded_folders = expanded_folders;
                self.main_view = view_mode;
                self.reader_scroll_to_line = reader_scroll_line;
                self.reader_scroll_offset = None;
                self.reader_restore_position = reader_scroll_line.is_some();
                self.reader_initialized.clear();
                self.split_source_caret = None;
                self.split_source_focused = false;
                self.settings.last_vault = Some(path.clone());
                self.status = format!("Opened vault {}", path.display());
                self.vault = Some(vault);
                self.tree_scroll_to_focused = true;
                self.note_context = None;
                self.graph_data = None;
                self.file_tree = None;
                self.review_open = false;
                self.proposals.clear();
                self.vault_error = None;
                self.graph_center = None;
                self.save_settings();
            }
            Err(err) => {
                self.vault_error = Some(format!("Could not open {}: {err}", path.display()))
            }
        }
    }

    fn apply_dialog(&mut self) {
        let Some(dialog) = self.dialog.take() else {
            return;
        };
        match dialog {
            Dialog::CreateNote {
                parent,
                name,
                template,
            } => {
                let title = name.trim_end_matches(".md").to_owned();
                let rel = if parent.is_empty() {
                    name
                } else {
                    format!("{}/{}", parent.trim_end_matches('/'), name)
                };
                let content = if template {
                    self.vault
                        .as_ref()
                        .and_then(|v| v.note("Templates/Daily note.md"))
                        .map(|n| n.content.clone())
                        .unwrap_or_else(|| format!("# {title}\n\n"))
                } else {
                    format!("# {title}\n\n")
                };
                let Some(vault) = &mut self.vault else { return };
                match vault.create_note(&rel, &content) {
                    Ok(path) => {
                        self.open_note(&path);
                        self.status = format!("Created {path}");
                    }
                    Err(err) => self.status = format!("Create failed: {err}"),
                }
            }
            Dialog::CreateFolder { parent, name } => {
                let rel = if parent.is_empty() {
                    name
                } else {
                    format!("{}/{}", parent.trim_end_matches('/'), name)
                };
                let Some(vault) = &mut self.vault else { return };
                match vault.create_folder(&rel) {
                    Ok(path) => {
                        self.expanded_folders.insert(path.clone());
                        self.persist_vault_state();
                        self.status = format!("Created folder {path}");
                    }
                    Err(err) => self.status = format!("Create folder failed: {err}"),
                }
            }
            Dialog::RenameNote { path, name } => {
                let parent = Path::new(&path)
                    .parent()
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_default();
                let requested = if parent.is_empty() {
                    name
                } else {
                    format!("{parent}/{name}")
                };
                let Some(vault) = &mut self.vault else { return };
                match vault.rename_note(&path, &requested) {
                    Ok(new_path) => {
                        for tab in &mut self.tabs {
                            if tab.path == path {
                                tab.path = new_path.clone();
                                tab.title = Path::new(&new_path)
                                    .file_stem()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("")
                                    .to_owned();
                            }
                        }
                        self.settings.bookmarks = self
                            .settings
                            .bookmarks
                            .iter()
                            .map(|p| {
                                if p == &path {
                                    new_path.clone()
                                } else {
                                    p.clone()
                                }
                            })
                            .collect();
                        self.status = format!("Renamed to {new_path}");
                    }
                    Err(err) => self.status = format!("Rename failed: {err}"),
                }
            }
            Dialog::RenameFolder { path, name } => {
                let parent = Path::new(&path)
                    .parent()
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_default();
                let requested = if parent.is_empty() {
                    name
                } else {
                    format!("{parent}/{name}")
                };
                let Some(vault) = &mut self.vault else { return };
                match vault.rename_folder(&path, &requested) {
                    Ok(_) => {
                        self.status = format!("Renamed folder to {requested}");
                        let prefix = format!("{path}/");
                        for tab in &mut self.tabs {
                            if tab.path.starts_with(&prefix) {
                                tab.path = tab.path.replacen(&prefix, &format!("{requested}/"), 1);
                            }
                        }
                    }
                    Err(err) => self.status = format!("Rename folder failed: {err}"),
                }
            }
            Dialog::ConfirmDelete { path, folder } => {
                let Some(vault) = &mut self.vault else { return };
                let result = if folder {
                    vault.delete_folder(&path)
                } else {
                    vault.delete_note(&path)
                };
                match result {
                    Ok(()) => {
                        self.tabs.retain(|tab| {
                            if folder {
                                !tab.path.starts_with(&format!("{path}/"))
                            } else {
                                tab.path != path
                            }
                        });
                        self.active_tab = self.active_tab.min(self.tabs.len().saturating_sub(1));
                        self.queue_reader_restore();
                        self.status = format!("Moved {path} to trash");
                    }
                    Err(err) => self.status = format!("Delete failed: {err}"),
                }
            }
            Dialog::OpenVault { path } => self.open_vault(PathBuf::from(path)),
            Dialog::InsertTemplate {
                target_tab,
                template,
            } => {
                if let (Some(name), Some(tab)) = (template, self.tabs.get_mut(target_tab)) {
                    if let Some(vault) = &self.vault {
                        let path = if name.ends_with(".md") {
                            format!("Templates/{name}")
                        } else {
                            format!("Templates/{name}.md")
                        };
                        if let Some(note) = vault.note(&path) {
                            let date = vault::today();
                            let body = note
                                .content
                                .replace("{{date}}", &date)
                                .replace("{{title}}", &tab.title);
                            tab.buffer.push_str("\n\n");
                            tab.buffer.push_str(&body);
                            self.status = format!("Inserted template {name}");
                        }
                    }
                }
            }
            Dialog::Link {
                target_tab,
                selection,
                kind,
                label,
                target,
                edit: _,
            } => {
                if let Some(tab) = self.tabs.get_mut(target_tab) {
                    let replacement = match kind {
                        crate::source::LinkKind::Internal => {
                            let target = target.trim();
                            let label = label.trim();
                            if label.is_empty() || label == target {
                                format!("[[{target}]]")
                            } else {
                                format!("[[{target}|{label}]]")
                            }
                        }
                        crate::source::LinkKind::External => {
                            format!("[{}]({})", label.trim(), target.trim())
                        }
                    };
                    replace_char_range(&mut tab.buffer, selection, &replacement);
                }
            }
        }
    }

    fn open_command_palette(&mut self) {
        self.command_palette = true;
        self.command_query.clear();
        self.focus_palette = true;
    }

    fn process_shortcuts(&mut self, ctx: &egui::Context) {
        let input = ctx.input(|i| i.clone());
        let previous_active = self.active_path();
        if input.key_pressed(Key::Escape) {
            self.presenting = false;
            self.command_palette = false;
            self.quick_switcher = false;
            self.settings_open = false;
            self.review_open = false;
            self.dialog = None;
            self.link_picker = None;
        }
        if input.key_pressed(Key::F5) {
            self.run_command(Command::Present);
        }
        if self.presenting {
            if input.key_pressed(Key::ArrowRight) || input.key_pressed(Key::Space) {
                self.slide_index = self.slide_index.saturating_add(1);
            }
            if input.key_pressed(Key::ArrowLeft) {
                self.slide_index = self.slide_index.saturating_sub(1);
            }
        }
        if input.modifiers.command {
            if input.key_pressed(Key::P) {
                self.open_command_palette();
            }
            if input.key_pressed(Key::O) {
                self.run_command(Command::QuickSwitcher);
            }
            if input.key_pressed(Key::S) {
                self.run_command(Command::Save);
            }
            if input.key_pressed(Key::N) {
                self.run_command(Command::NewNote);
            }
            if input.key_pressed(Key::W) {
                self.run_command(Command::CloseTab);
            }
            if input.key_pressed(Key::F) && input.modifiers.shift {
                self.run_command(Command::Search);
            }
            if input.key_pressed(Key::G) && input.modifiers.shift {
                self.run_command(Command::Graph);
            }
            if input.key_pressed(Key::D) && input.modifiers.shift {
                self.run_command(Command::DailyNote);
            }
            if input.key_pressed(Key::Comma) {
                self.run_command(Command::Settings);
            }
            if input.key_pressed(Key::I) && input.modifiers.shift {
                self.open_review();
            }
            if input.key_pressed(Key::E) {
                if input.modifiers.shift {
                    self.run_command(Command::ToggleSplit);
                } else {
                    self.run_command(Command::ToggleReading);
                }
            }
            if input.key_pressed(Key::Tab) {
                if !self.tabs.is_empty() {
                    if input.modifiers.shift {
                        self.active_tab = (self.active_tab + self.tabs.len() - 1) % self.tabs.len();
                    } else {
                        self.active_tab = (self.active_tab + 1) % self.tabs.len();
                    }
                    self.queue_reader_restore();
                    self.split_source_caret = None;
                    self.split_source_focused = false;
                }
            }
        }
        if self.quick_switcher && input.key_pressed(Key::Enter) {
            let query = self.quick_query.to_lowercase();
            let first = self.vault.as_ref().and_then(|vault| {
                let mut notes: Vec<&crate::vault::Note> = vault
                    .notes
                    .values()
                    .filter(|n| {
                        n.path.to_lowercase().contains(&query)
                            || n.title.to_lowercase().contains(&query)
                    })
                    .collect();
                notes.sort_by_key(|n| {
                    (!n.title.to_lowercase().starts_with(&query), n.title.clone())
                });
                notes.first().map(|n| n.path.clone())
            });
            if let Some(path) = first {
                self.open_note(&path);
                self.quick_switcher = false;
            }
        }
        if self.command_palette && input.key_pressed(Key::Enter) {
            let query = self.command_query.to_lowercase();
            if let Some(command) = COMMANDS
                .iter()
                .find(|c| c.label().to_lowercase().contains(&query))
                .cloned()
            {
                self.run_command(command);
            }
        }
        if matches!(self.side_view, SideView::Search) && input.key_pressed(Key::Enter) {
            if let Some(hit) = self.search_results.first().cloned() {
                self.open_note(&hit.path);
            }
        }
        if input.modifiers.alt && input.key_pressed(Key::ArrowLeft) {
            self.navigate_history(-1);
        }
        if input.modifiers.alt && input.key_pressed(Key::ArrowRight) {
            self.navigate_history(1);
        }
        if self.active_path() != previous_active {
            self.persist_vault_state();
        }
    }

    fn titlebar(&mut self, root: &mut Ui, backlinks: usize) {
        let p = palette(self.settings.theme, self.settings.ui_scale);
        egui::Panel::top("titlebar")
            .exact_size(53.0)
            .frame(
                egui::Frame::new()
                    .fill(p.panel)
                    .inner_margin(Margin::symmetric(12, 6)),
            )
            .show(root, |ui| {
                theme::paint_chrome_dither(
                    ui.painter(),
                    ui.max_rect(),
                    p.accent.gamma_multiply(0.06),
                );
                let compact_brand = ui.available_width() < 980.0;
                ui.horizontal(|ui| {
                    widgets::brand(ui, &p, compact_brand);
                    ui.add_space(6.0);
                    widgets::titlebar_button(
                        ui,
                        widgets::Icon::PanelLeft,
                        "Toggle left sidebar",
                        self.settings.left_sidebar,
                        &p,
                    )
                    .clicked()
                    .then(|| self.settings.left_sidebar = !self.settings.left_sidebar);
                    let vault_name = self
                        .vault
                        .as_ref()
                        .and_then(|v| v.root.file_name())
                        .and_then(|s| s.to_str())
                        .unwrap_or("No vault");
                    if widgets::icon_pill(ui, widgets::Icon::Folder, vault_name, false, &p)
                        .on_hover_text("Open another vault")
                        .clicked()
                    {
                        self.run_command(Command::OpenVault);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if crate::CUSTOM_WINDOW_FRAME {
                            window_controls(ui, &p);
                            ui.separator();
                        }
                        widgets::titlebar_button(
                            ui,
                            widgets::Icon::PanelRight,
                            "Toggle right sidebar",
                            self.settings.right_sidebar,
                            &p,
                        )
                        .clicked()
                        .then(|| self.settings.right_sidebar = !self.settings.right_sidebar);
                        widgets::titlebar_button(
                            ui,
                            widgets::Icon::Settings,
                            "Settings  ·  Ctrl+,",
                            false,
                            &p,
                        )
                        .clicked()
                        .then(|| self.settings_open = true);
                        ui.separator();
                        widgets::titlebar_button(
                            ui,
                            widgets::Icon::Plus,
                            "New note  ·  Ctrl+N",
                            false,
                            &p,
                        )
                        .clicked()
                        .then(|| self.run_command(Command::NewNote));
                        widgets::titlebar_button(
                            ui,
                            widgets::Icon::Search,
                            "Search  ·  Ctrl+Shift+F",
                            self.side_view == SideView::Search,
                            &p,
                        )
                        .clicked()
                        .then(|| self.run_command(Command::Search));
                        if let Some(path) = self.active_path() {
                            let marked = self.settings.bookmarks.contains(&path);
                            widgets::titlebar_button(
                                ui,
                                if marked {
                                    widgets::Icon::StarFilled
                                } else {
                                    widgets::Icon::Star
                                },
                                if marked {
                                    "Remove bookmark"
                                } else {
                                    "Bookmark note"
                                },
                                marked,
                                &p,
                            )
                            .clicked()
                            .then(|| self.toggle_bookmark());
                        }
                        if ui.available_width() >= 192.0
                            && widgets::titlebar_pill(
                                ui,
                                widgets::Icon::Search,
                                "Quick switcher",
                                false,
                                &p,
                            )
                            .on_hover_text("Quick switcher · Ctrl+O")
                            .clicked()
                        {
                            self.run_command(Command::QuickSwitcher);
                        }
                        if crate::CUSTOM_WINDOW_FRAME {
                            let (_, drag) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width().max(0.0), 33.0),
                                egui::Sense::click_and_drag(),
                            );
                            if drag.double_clicked_by(egui::PointerButton::Primary) {
                                let maximized =
                                    ui.input(|i| i.viewport().maximized.unwrap_or(false));
                                ui.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                            } else if drag.drag_started_by(egui::PointerButton::Primary) {
                                ui.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                            }
                        }
                    });
                });
            });
        egui::Panel::bottom("statusbar")
            .exact_size(30.0)
            .frame(
                egui::Frame::new()
                    .fill(p.panel)
                    .inner_margin(Margin::symmetric(12, 3)),
            )
            .show(root, |ui| {
                let width = ui.available_width();
                let concise = width < 1100.0;
                ui.horizontal(|ui| {
                    ui.label(RichText::new(">").monospace().strong().color(p.accent));
                    ui.allocate_ui_with_layout(
                        egui::vec2(width * 0.44, 16.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.set_max_width(width * 0.44);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&self.status)
                                        .monospace()
                                        .size(p.ui_size(11.0))
                                        .color(p.muted),
                                )
                                .truncate(),
                            )
                            .on_hover_text(&self.status);
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(tab) = self.active() {
                            let words = tab.buffer.split_whitespace().count();
                            let chars = tab.buffer.chars().count();
                            ui.label(
                                RichText::new(if concise {
                                    format!("{words} words")
                                } else {
                                    format!("{words} words / {chars} chars")
                                })
                                .monospace()
                                .size(p.ui_size(10.5))
                                .color(p.faint),
                            );
                            ui.label(
                                RichText::new(format!("{backlinks} backlinks"))
                                    .monospace()
                                    .size(p.ui_size(10.5))
                                    .color(p.faint),
                            );
                            if tab.dirty() {
                                ui.label(
                                    RichText::new("* Unsaved")
                                        .monospace()
                                        .size(p.ui_size(10.5))
                                        .color(p.accent),
                                );
                            } else {
                                ui.label(
                                    RichText::new("Saved")
                                        .monospace()
                                        .size(p.ui_size(10.5))
                                        .color(p.success),
                                );
                            }
                            ui.label(
                                RichText::new(match self.main_view {
                                    ViewMode::Source => "Source",
                                    ViewMode::Reading => "Reading",
                                    ViewMode::Split => "Split",
                                })
                                .monospace()
                                .size(p.ui_size(10.5))
                                .color(p.faint),
                            );
                        }
                    });
                });
            });
    }

    fn navigation_rail(&mut self, root: &mut Ui) {
        let p = palette(self.settings.theme, self.settings.ui_scale);
        egui::Panel::left("navigation-rail")
            .exact_size(47.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(p.bg)
                    .stroke(Stroke::new(1.0, p.border)),
            )
            .show(root, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.add_space(6.0);
                for (view, icon, label) in [
                    (SideView::Files, widgets::Icon::Files, "Files"),
                    (SideView::Search, widgets::Icon::Search, "Search"),
                    (SideView::Graph, widgets::Icon::Graph, "Graph"),
                    (SideView::Tags, widgets::Icon::Tags, "Tags"),
                    (SideView::Bookmarks, widgets::Icon::Bookmark, "Bookmarks"),
                ] {
                    let active = (self.settings.left_sidebar && self.side_view == view)
                        || (self.show_graph_page && view == SideView::Graph);
                    if workspace::rail_button(ui, icon, label, active, &p).clicked() {
                        if view == SideView::Search {
                            self.run_command(Command::Search);
                            self.show_graph_page = false;
                        } else {
                            self.settings.left_sidebar = true;
                            self.side_view = view;
                            self.show_graph_page = view == SideView::Graph;
                        }
                    }
                }
                ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                    ui.add_space(6.0);
                    if workspace::rail_button(
                        ui,
                        widgets::Icon::Command,
                        "Command palette",
                        false,
                        &p,
                    )
                    .clicked()
                    {
                        self.open_command_palette();
                    }
                    if workspace::rail_button(
                        ui,
                        widgets::Icon::Calendar,
                        "Today's daily note",
                        false,
                        &p,
                    )
                    .clicked()
                    {
                        self.run_command(Command::DailyNote);
                    }
                    if workspace::rail_button(
                        ui,
                        widgets::Icon::Inbox,
                        "Review proposals",
                        self.review_open,
                        &p,
                    )
                    .clicked()
                    {
                        self.open_review();
                    }
                });
            });
    }

    fn left_panel(&mut self, root: &mut Ui, graph: Option<&vault::GraphData>) {
        if !self.settings.left_sidebar {
            return;
        }
        let p = palette(self.settings.theme, self.settings.ui_scale);
        let default_width = self
            .settings
            .left_sidebar_width
            .clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH);
        let panel_response = egui::Panel::left("left-sidebar")
            .default_size(default_width)
            .size_range(SIDEBAR_MIN_WIDTH..=SIDEBAR_MAX_WIDTH)
            .resizable(true)
            .frame(
                egui::Frame::new()
                    .fill(p.panel)
                    .stroke(Stroke::new(1.0, p.border))
                    .inner_margin(Margin::symmetric(0, 4)),
            )
            .show(root, |ui| match self.side_view {
                SideView::Files => self.files_panel(ui, &p),
                SideView::Search => self.search_panel(ui, &p),
                SideView::Graph => {
                    if let Some(graph) = graph {
                        self.graph_controls(ui, graph, &p);
                    }
                }
                SideView::Tags => self.tags_panel(ui, &p),
                SideView::Bookmarks => self.bookmarks_panel(ui, &p),
            });
        let width = panel_response
            .response
            .rect
            .width()
            .clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH);
        if (self.settings.left_sidebar_width - width).abs() >= 0.5 {
            self.settings.left_sidebar_width = width;
            self.save_settings();
        }
    }

    fn files_panel(&mut self, ui: &mut Ui, p: &Palette) {
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(
                RichText::new("FILES")
                    .monospace()
                    .size(p.ui_size(10.5))
                    .strong()
                    .color(p.faint),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(6.0);
                if widgets::small_icon_button(ui, widgets::Icon::Plus, "New note", p).clicked() {
                    self.create_note_dialog(String::new());
                }
                if widgets::small_icon_button(ui, widgets::Icon::Folder, "New folder", p).clicked()
                {
                    self.create_folder_dialog(String::new());
                }
                if widgets::small_icon_button(ui, widgets::Icon::Refresh, "Refresh vault", p)
                    .clicked()
                {
                    if let Some(vault) = &mut self.vault {
                        let _ = vault.refresh();
                    }
                }
            });
        });
        ui.add_space(3.0);
        let Some(vault) = &self.vault else {
            widgets::empty_state(
                ui,
                widgets::Icon::Files,
                "No vault open",
                "Use the vault menu in the title bar",
                p,
            );
            return;
        };
        let key = VaultViewKey::new(vault, None);
        let rows = match &self.file_tree {
            Some((cached_key, expanded, rows))
                if *cached_key == key && *expanded == self.expanded_folders =>
            {
                rows.clone()
            }
            _ => {
                let rows = Rc::new(file_rows(vault, &self.expanded_folders));
                self.file_tree = Some((key, self.expanded_folders.clone(), rows.clone()));
                rows
            }
        };
        let active = self.active_path();
        let focus_row = self.tree_scroll_to_focused.then(|| {
            active.as_deref().and_then(|active| {
                rows.iter()
                    .position(|row| row.kind == FileRowKind::Note && row.path == active)
            })
        });
        let row_height = 25.0 + ui.spacing().item_spacing.y;
        let viewport_height = ui.available_height().max(0.0);
        let mut tree = ScrollArea::vertical()
            .id_salt("file-tree")
            .auto_shrink([false, false]);
        if let Some(index) = focus_row.flatten() {
            let offset = (index as f32 * row_height
                - (viewport_height - row_height).max(0.0) * 0.5)
                .max(0.0);
            tree = tree.vertical_scroll_offset(offset);
        }
        tree.show_rows(ui, 25.0, rows.len(), |ui, range| {
            for row in &rows[range] {
                ui.push_id((&row.path, row.kind), |ui| {
                    self.file_tree_row(ui, row, active.as_deref(), p);
                });
            }
        });
        if focus_row.is_some() || active.is_none() {
            self.tree_scroll_to_focused = false;
        }
    }

    fn file_tree_row(&mut self, ui: &mut Ui, row: &FileRow, active: Option<&str>, p: &Palette) {
        let indent = 4.0 + row.depth as f32 * 14.0;
        if row.kind == FileRowKind::Folder {
            let folder = &row.path;
            let expanded = self.expanded_folders.contains(folder);
            let label = Path::new(folder)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(folder);
            let response = widgets::folder_sidebar_row(ui, label, expanded, indent, p);
            if response.clicked() {
                if expanded {
                    self.expanded_folders.remove(folder);
                } else {
                    self.expanded_folders.insert(folder.clone());
                }
                self.persist_vault_state();
            }
            response.context_menu(|ui| {
                if ui.button("New note").clicked() {
                    self.create_note_dialog(folder.clone());
                    ui.close();
                }
                if ui.button("New folder").clicked() {
                    self.create_folder_dialog(folder.clone());
                    ui.close();
                }
                if ui.button("Rename folder").clicked() {
                    let name = Path::new(folder)
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_owned();
                    self.dialog = Some(Dialog::RenameFolder {
                        path: folder.clone(),
                        name,
                    });
                    ui.close();
                }
                if ui.button("Delete folder").clicked() {
                    self.dialog = Some(Dialog::ConfirmDelete {
                        path: folder.clone(),
                        folder: true,
                    });
                    ui.close();
                }
            });
        } else if row.kind == FileRowKind::Note {
            let note = &row.path;
            let title = Path::new(note)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(note);
            let selected = active == Some(note.as_str());
            let response = widgets::plain_sidebar_row(ui, title, selected, indent, p);
            if response.clicked() {
                self.open_note(note);
            }
            response.context_menu(|ui| {
                if ui.button("Open in new tab").clicked() {
                    self.open_note(note);
                    ui.close();
                }
                if ui.button("Rename").clicked() {
                    let name = Path::new(note)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("")
                        .to_owned();
                    self.dialog = Some(Dialog::RenameNote {
                        path: note.clone(),
                        name,
                    });
                    ui.close();
                }
                if ui.button("Bookmark").clicked() {
                    if let Some(index) = self.settings.bookmarks.iter().position(|p| p == note) {
                        self.settings.bookmarks.remove(index);
                    } else {
                        self.settings.bookmarks.push(note.clone());
                    }
                    ui.close();
                }
                if ui.button("Delete").clicked() {
                    self.dialog = Some(Dialog::ConfirmDelete {
                        path: note.clone(),
                        folder: false,
                    });
                    ui.close();
                }
            });
        } else {
            let image = &row.path;
            let label = Path::new(image)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(image);
            widgets::plain_sidebar_row(ui, label, false, indent, p).on_hover_text(image);
        }
    }

    fn search_panel(&mut self, ui: &mut Ui, p: &Palette) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            let response = ui.add(
                TextEdit::singleline(&mut self.search_query)
                    .hint_text("Search notes…")
                    .desired_width((ui.available_width() - 48.0).max(70.0)),
            );
            if self.focus_search {
                response.request_focus();
                self.focus_search = false;
            }
            if response.changed() {
                if let Some(vault) = &self.vault {
                    self.search_results = vault.search(&self.search_query, self.search_content);
                }
            }
            if widgets::small_icon_button(ui, widgets::Icon::Search, "Run search", p).clicked() {
                if let Some(vault) = &self.vault {
                    self.search_results = vault.search(&self.search_query, self.search_content);
                }
            }
        });
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            if ui
                .checkbox(
                    &mut self.search_content,
                    RichText::new("Content").size(p.ui_size(11.5)),
                )
                .changed()
            {
                if let Some(vault) = &self.vault {
                    self.search_results = vault.search(&self.search_query, self.search_content);
                }
            }
            ui.label(
                RichText::new(format!("{} results", self.search_results.len()))
                    .size(p.ui_size(10.5))
                    .color(p.faint),
            );
        });
        ui.add_space(4.0);
        widgets::divider(ui, p);
        let results = self.search_results.clone();
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if results.is_empty() {
                    widgets::empty_state(
                        ui,
                        widgets::Icon::Search,
                        "Search your vault",
                        "Find titles, paths, and note contents",
                        p,
                    );
                }
                for hit in results {
                    let title = Path::new(&hit.path)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or(&hit.path);
                    let detail = format!("{} · line {}", hit.snippet, hit.line);
                    let response = widgets::detail_icon_button(
                        ui,
                        widgets::Icon::Search,
                        title,
                        &detail,
                        false,
                        p,
                    );
                    if response.clicked() {
                        self.open_note(&hit.path);
                        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                            tab.scroll_to_line = Some(hit.line);
                        }
                    }
                }
            });
    }

    fn graph_controls(&mut self, ui: &mut Ui, data: &vault::GraphData, p: &Palette) {
        egui::Frame::new()
            .inner_margin(Margin::symmetric(9, 8))
            .show(ui, |ui| {
                let Some(selected) = self.graph_selection(data) else {
                    widgets::section_label(ui, "Connections", p);
                    ui.label(RichText::new("No notes").color(p.faint));
                    return;
                };
                let node = &data.nodes[selected];
                widgets::section_label(ui, "Selected note", p);
                if widgets::detail_icon_button(
                    ui,
                    widgets::Icon::Files,
                    &node.title,
                    &node.path,
                    true,
                    p,
                )
                .on_hover_text("Open note")
                .clicked()
                {
                    self.open_note(&node.path);
                    self.show_graph_page = false;
                    return;
                }
                ui.add_space(6.0);
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (label, outgoing, icon) in [
                            ("Incoming", false, widgets::Icon::ArrowLeft),
                            ("Outgoing", true, widgets::Icon::ArrowRight),
                        ] {
                            let neighbors: Vec<_> = data
                                .edges
                                .iter()
                                .filter_map(|&(from, to)| {
                                    if outgoing && from == selected {
                                        data.nodes.get(to)
                                    } else if !outgoing && to == selected {
                                        data.nodes.get(from)
                                    } else {
                                        None
                                    }
                                })
                                .collect();
                            widgets::section_label(
                                ui,
                                &format!("{label} · {}", neighbors.len()),
                                p,
                            );
                            if neighbors.is_empty() {
                                ui.label(
                                    RichText::new("None").size(p.ui_size(12.0)).color(p.faint),
                                );
                            }
                            for neighbor in neighbors {
                                if widgets::sidebar_row(ui, icon, &neighbor.title, false, 0.0, p)
                                    .on_hover_text(&neighbor.path)
                                    .clicked()
                                {
                                    self.graph_center = Some(neighbor.path.clone());
                                    self.show_graph_page = true;
                                }
                            }
                            ui.add_space(6.0);
                        }
                    });
            });
    }

    fn graph_selection(&self, data: &vault::GraphData) -> Option<usize> {
        let active = self.active().map(|tab| tab.path.as_str());
        self.graph_center
            .as_deref()
            .into_iter()
            .chain(active)
            .find_map(|path| data.nodes.iter().position(|node| node.path == path))
            .or((!data.nodes.is_empty()).then_some(0))
    }

    fn tags_panel(&mut self, ui: &mut Ui, p: &Palette) {
        let tags = self.vault.as_ref().map(|v| v.tags()).unwrap_or_default();
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(
                RichText::new("TAGS")
                    .monospace()
                    .size(p.ui_size(10.5))
                    .strong()
                    .color(p.faint),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(tags.len().to_string())
                        .size(p.ui_size(10.5))
                        .color(p.faint),
                );
            });
        });
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if tags.is_empty() {
                    widgets::empty_state(
                        ui,
                        widgets::Icon::Tags,
                        "No tags yet",
                        "Type #topic inside any note",
                        p,
                    );
                }
                for (tag, notes) in tags {
                    let mut expanded = self.expanded_folders.contains(&format!("#{tag}"));
                    let response = widgets::icon_pill(
                        ui,
                        widgets::Icon::Tags,
                        &format!("#{tag}   {}", notes.len()),
                        expanded,
                        p,
                    );
                    if response.clicked() {
                        let key = format!("#{tag}");
                        if expanded {
                            self.expanded_folders.remove(&key);
                        } else {
                            self.expanded_folders.insert(key);
                        }
                        expanded = !expanded;
                    }
                    if expanded {
                        for note in notes {
                            let title = Path::new(&note)
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or(&note);
                            if widgets::sidebar_row(
                                ui,
                                widgets::note_icon(title),
                                title,
                                false,
                                14.0,
                                p,
                            )
                            .clicked()
                            {
                                self.open_note(&note);
                            }
                        }
                    }
                }
            });
    }

    fn bookmarks_panel(&mut self, ui: &mut Ui, p: &Palette) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(
                RichText::new("BOOKMARKS")
                    .monospace()
                    .size(p.ui_size(10.5))
                    .strong()
                    .color(p.faint),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::small_icon_button(ui, widgets::Icon::Plus, "Bookmark current note", p)
                    .clicked()
                {
                    self.toggle_bookmark();
                }
            });
        });
        let bookmarks = self.settings.bookmarks.clone();
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if bookmarks.is_empty() {
                    widgets::empty_state(
                        ui,
                        widgets::Icon::Bookmark,
                        "Keep a shortcut",
                        "Bookmark a note from its title bar",
                        p,
                    );
                }
                for path in bookmarks {
                    let title = Path::new(&path)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or(&path);
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        if widgets::icon_pill(ui, widgets::Icon::StarFilled, title, false, p)
                            .clicked()
                        {
                            self.open_note(&path);
                        }
                        if widgets::small_icon_button(
                            ui,
                            widgets::Icon::Close,
                            "Remove bookmark",
                            p,
                        )
                        .clicked()
                        {
                            self.settings.bookmarks.retain(|bookmark| bookmark != &path);
                        }
                    });
                }
            });
    }

    fn cached_note_context(&mut self) -> Option<Rc<NoteContext>> {
        let vault = self.vault.as_ref()?;
        let path = self.active()?.path.clone();
        let key = VaultViewKey::new(vault, Some(path.clone()));
        let details = self.settings.right_sidebar;
        if let Some((cached_key, cached_details, value)) = &self.note_context
            && *cached_key == key
            && *cached_details == details
        {
            return Some(value.clone());
        }
        let paths = |notes: Vec<&vault::Note>| -> Vec<_> {
            notes
                .into_iter()
                .map(|note| (note.path.clone(), note.title.clone()))
                .collect()
        };
        let mut value = NoteContext {
            backlinks: paths(vault.backlinks(&path)),
            ..NoteContext::default()
        };
        if details {
            value.outgoing = paths(vault.outgoing(&path));
            value.mentions = vault.unlinked_mentions(&path);
        }
        let value = Rc::new(value);
        self.note_context = Some((key, details, value.clone()));
        Some(value)
    }

    fn cached_graph(&mut self) -> Option<Rc<vault::GraphData>> {
        let vault = self.vault.as_ref()?;
        let center = self.graph_focus.then(|| self.active_path()).flatten();
        let key = VaultViewKey::new(vault, center);
        if let Some((cached_key, value)) = &self.graph_data
            && *cached_key == key
        {
            return Some(value.clone());
        }
        let value = Rc::new(vault.graph(key.note.as_deref(), 2));
        self.graph_data = Some((key, value.clone()));
        Some(value)
    }

    fn right_panel(&mut self, root: &mut Ui) {
        if !self.settings.right_sidebar {
            return;
        }
        let context = self.cached_note_context().unwrap_or_default();
        let p = palette(self.settings.theme, self.settings.ui_scale);
        let default_width = self
            .settings
            .right_sidebar_width
            .clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH);
        let panel_response = egui::Panel::right("right-sidebar")
            .default_size(default_width)
            .size_range(SIDEBAR_MIN_WIDTH..=SIDEBAR_MAX_WIDTH)
            .resizable(true)
            .frame(
                egui::Frame::new()
                    .fill(p.panel)
                    .stroke(Stroke::new(1.0, p.border))
                    .inner_margin(Margin::symmetric(12, 8)),
            )
            .show(root, |ui| {
                let Some(tab) = self.active() else {
                    widgets::empty_state(
                        ui,
                        widgets::Icon::Files,
                        "No note open",
                        "Choose a note to inspect",
                        &p,
                    );
                    return;
                };
                let path = tab.path.clone();
                let buffer = tab.buffer.clone();
                let title = tab.title.clone();
                let NoteContext {
                    backlinks: backlink_paths,
                    outgoing: outgoing_paths,
                    mentions: mention_data,
                } = context.as_ref();
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("NOTE CONTEXT")
                            .monospace()
                            .size(p.ui_size(10.5))
                            .strong()
                            .color(p.faint),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let marked = self.settings.bookmarks.contains(&path);
                        if widgets::icon_pill(
                            ui,
                            if marked {
                                widgets::Icon::StarFilled
                            } else {
                                widgets::Icon::Star
                            },
                            if marked { "Bookmarked" } else { "Bookmark" },
                            marked,
                            &p,
                        )
                        .clicked()
                        {
                            self.toggle_bookmark();
                        }
                    });
                });
                workspace::rule(ui, &p);
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        widgets::section_label(ui, "Properties", &p);
                        let properties = markdown::parse_properties(&buffer);
                        widgets::metadata_grid(ui, &properties, &p);
                        ui.add_space(7.0);
                        let doc = markdown::Document::parse(&buffer);

                        widgets::section_label(ui, "Outline", &p);
                        if doc.headings.is_empty() {
                            ui.label(
                                RichText::new("No headings")
                                    .size(p.ui_size(11.5))
                                    .color(p.faint),
                            );
                        }
                        let mut heading_index = 0;
                        for block in &doc.blocks {
                            let markdown::BlockKind::Heading(level, _) = &block.kind else {
                                continue;
                            };
                            let Some((_, heading)) = doc.headings.get(heading_index) else {
                                break;
                            };
                            heading_index += 1;
                            if widgets::outline_row(ui, heading, *level, &p).clicked() {
                                self.show_graph_page = false;
                                if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                                    tab.scroll_to_line = Some(block.line);
                                }
                            }
                        }
                        ui.add_space(8.0);

                        widgets::section_label(
                            ui,
                            &format!("Backlinks · {}", backlink_paths.len()),
                            &p,
                        );
                        if backlink_paths.is_empty() {
                            ui.label(
                                RichText::new("No notes link here yet")
                                    .size(p.ui_size(11.5))
                                    .color(p.faint),
                            );
                        }
                        for (backlink_path, backlink_title) in backlink_paths {
                            if widgets::sidebar_row(
                                ui,
                                widgets::Icon::ArrowLeft,
                                backlink_title,
                                false,
                                0.0,
                                &p,
                            )
                            .clicked()
                            {
                                self.open_note(backlink_path);
                            }
                        }
                        ui.add_space(8.0);

                        widgets::section_label(
                            ui,
                            &format!("Outgoing links · {}", outgoing_paths.len()),
                            &p,
                        );
                        for (outgoing_path, outgoing_title) in outgoing_paths {
                            if widgets::sidebar_row(
                                ui,
                                widgets::Icon::ArrowRight,
                                outgoing_title,
                                false,
                                0.0,
                                &p,
                            )
                            .clicked()
                            {
                                self.open_note(outgoing_path);
                            }
                        }
                        ui.add_space(8.0);

                        widgets::section_label(
                            ui,
                            &format!("Unlinked mentions · {}", mention_data.len()),
                            &p,
                        );
                        if mention_data.is_empty() {
                            ui.label(
                                RichText::new("No unlinked mentions")
                                    .size(p.ui_size(11.5))
                                    .color(p.faint),
                            );
                        }
                        for mention in mention_data {
                            let detail = format!("line {} · {}", mention.line, mention.snippet);
                            let response = widgets::detail_icon_button(
                                ui,
                                widgets::Icon::Search,
                                &mention.note_title,
                                &detail,
                                false,
                                &p,
                            );
                            if response.clicked() {
                                self.open_note(&mention.note_path);
                                if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                                    tab.scroll_to_line = Some(mention.line);
                                }
                            }
                        }
                        ui.add_space(10.0);
                        widgets::section_label(ui, "Words", &p);
                        ui.label(
                            RichText::new(format!(
                                "{} words · {} characters",
                                buffer.split_whitespace().count(),
                                buffer.chars().count()
                            ))
                            .size(p.ui_size(11.5))
                            .color(p.muted),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{} · {}",
                                title,
                                widgets::relative_time(tab_modified(&path, self.vault.as_ref()))
                            ))
                            .size(p.ui_size(10.5))
                            .color(p.faint),
                        );
                        ui.add_space(20.0);
                    });
            });
        let width = panel_response
            .response
            .rect
            .width()
            .clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH);
        if (self.settings.right_sidebar_width - width).abs() >= 0.5 {
            self.settings.right_sidebar_width = width;
            self.save_settings();
        }
    }

    fn central_panel(&mut self, root: &mut Ui, graph: Option<&vault::GraphData>) {
        let p = palette(self.settings.theme, self.settings.ui_scale);
        egui::CentralPanel::default_margins()
            .frame(egui::Frame::new().fill(p.bg).inner_margin(Margin::ZERO))
            .show(root, |ui| {
                self.tab_bar(ui, &p);
                workspace::rule(ui, &p);
                if self.show_graph_page
                    && let Some(graph) = graph
                {
                    self.full_graph(ui, graph, &p);
                } else {
                    self.editor(ui, &p);
                }
            });
    }

    fn tab_bar(&mut self, ui: &mut Ui, p: &Palette) {
        let mut close = None;
        let mut focus_changed = false;
        let mut tab_state_changed = false;
        egui::Frame::new().fill(p.panel).show(ui, |ui| {
            let width = (ui.available_width() - 37.0).max(0.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.allocate_ui_with_layout(
                    egui::vec2(width, 35.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_max_width(width);
                        ScrollArea::horizontal()
                            .id_salt("note-tab-strip")
                            .auto_shrink([false, true])
                            .scroll_bar_visibility(
                                egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                            )
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 0.0;
                                    for (index, tab) in self.tabs.iter_mut().enumerate() {
                                        ui.push_id(egui::IdSalt::new(&tab.path), |ui| {
                                            let response = workspace::tab(
                                                ui,
                                                &tab.title,
                                                widgets::note_icon(&tab.title),
                                                index == self.active_tab && !self.show_graph_page,
                                                tab.dirty(),
                                                tab.pinned,
                                                p,
                                            );
                                            if response.select.clicked() {
                                                self.active_tab = index;
                                                self.show_graph_page = false;
                                                focus_changed = true;
                                            }
                                            if response.close {
                                                close = Some(index);
                                            }
                                            response.select.context_menu(|ui| {
                                                if ui
                                                    .button(if tab.pinned {
                                                        "Unpin tab"
                                                    } else {
                                                        "Pin tab"
                                                    })
                                                    .clicked()
                                                {
                                                    tab.pinned = !tab.pinned;
                                                    tab_state_changed = true;
                                                    ui.close();
                                                }
                                                if ui.button("Close tab").clicked() {
                                                    close = Some(index);
                                                    ui.close();
                                                }
                                            });
                                        });
                                    }
                                });
                            });
                    },
                );
                if widgets::small_icon_button(ui, widgets::Icon::Plus, "New note", p).clicked() {
                    self.run_command(Command::NewNote);
                }
            });
        });
        if focus_changed || tab_state_changed {
            if focus_changed {
                self.queue_reader_restore();
                self.split_source_caret = None;
                self.split_source_focused = false;
            }
            self.persist_vault_state();
        }
        if let Some(index) = close {
            self.close_tab(index);
        }
    }

    fn editor(&mut self, ui: &mut Ui, p: &Palette) {
        if self.tabs.is_empty() {
            self.no_note_page(ui, p);
            return;
        }
        self.active_tab = self.active_tab.min(self.tabs.len() - 1);
        let path = self.tabs[self.active_tab].path.clone();
        let title = self.tabs[self.active_tab].title.clone();
        egui::Frame::new()
            .fill(p.bg)
            .inner_margin(Margin::symmetric(15, 4))
            .show(ui, |ui| {
                ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                    let title_width = (ui.available_width() - 194.0).max(1.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(title_width, 33.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.set_max_width(title_width);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&title)
                                        .size(p.ui_size(19.0).min(22.0))
                                        .strong()
                                        .color(p.text),
                                )
                                .truncate(),
                            )
                            .on_hover_text(&path);
                        },
                    );
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), 33.0),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 3.0;
                            for (mode, icon, label) in [
                                (ViewMode::Split, widgets::Icon::Split, "Split view"),
                                (ViewMode::Reading, widgets::Icon::Book, "Reading view"),
                                (ViewMode::Source, widgets::Icon::Pencil, "Source editor"),
                            ] {
                                if widgets::titlebar_button(
                                    ui,
                                    icon,
                                    label,
                                    self.main_view == mode,
                                    p,
                                )
                                .clicked()
                                {
                                    self.set_main_view(mode);
                                }
                            }
                            ui.separator();
                            if widgets::titlebar_button(
                                ui,
                                widgets::Icon::Refresh,
                                "Reload note from disk",
                                false,
                                p,
                            )
                            .clicked()
                            {
                                if let Some(note) = self.vault.as_ref().and_then(|v| v.note(&path))
                                {
                                    let tab = &mut self.tabs[self.active_tab];
                                    tab.buffer.clone_from(&note.content);
                                    tab.saved.clone_from(&note.content);
                                    self.status = "Reloaded from disk".to_owned();
                                }
                            }
                            if widgets::titlebar_button(
                                ui,
                                widgets::Icon::Command,
                                "Command palette · Ctrl+P",
                                false,
                                p,
                            )
                            .clicked()
                            {
                                self.open_command_palette();
                            }
                        },
                    );
                });
            });
        workspace::rule(ui, p);
        let jump = self.tabs[self.active_tab].scroll_to_line.take();
        let reader_mode = !matches!(self.main_view, ViewMode::Source);
        let queued_reader_jump = reader_mode
            .then(|| self.reader_scroll_to_line.take())
            .flatten();
        let queued_reader_restore = reader_mode && self.reader_restore_position;
        if reader_mode {
            self.reader_restore_position = false;
        }
        match self.main_view {
            ViewMode::Source => {
                let _ = self.source_editor(ui, p, jump);
            }
            ViewMode::Reading => self.reading_view(
                ui,
                p,
                jump.or(queued_reader_jump),
                queued_reader_restore && jump.is_none(),
            ),
            ViewMode::Split => {
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.x = 1.0;
                    ui.columns(2, |columns| {
                        let [left, right] = columns else {
                            unreachable!()
                        };
                        workspace::split_label(left, "SOURCE", p);
                        let (source_caret, source_focused) = self.source_editor(left, p, jump);
                        let source_sync_line = source_caret
                            .filter(|caret| {
                                source_focused != self.split_source_focused
                                    || self.split_source_caret != Some(*caret)
                            })
                            .map(|caret| line_for_caret(&self.tabs[self.active_tab].buffer, caret));
                        self.split_source_caret = source_caret;
                        self.split_source_focused = source_focused;
                        let spine = right.max_rect();
                        right.painter().vline(
                            spine.left() - 0.5,
                            spine.y_range(),
                            Stroke::new(1.0, p.border),
                        );
                        workspace::split_label(right, "PREVIEW", p);
                        let source_sync_available = source_sync_line.is_some();
                        let reader_jump = if jump.is_some() {
                            None
                        } else {
                            source_sync_line.or(queued_reader_jump)
                        };
                        self.reading_view(
                            right,
                            p,
                            reader_jump,
                            queued_reader_restore && jump.is_none() && !source_sync_available,
                        );
                    });
                });
                if jump.is_some() {
                    self.reader_scroll_to_line = jump;
                    ui.ctx().request_repaint();
                }
            }
        }
    }

    fn source_editor(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        jump: Option<usize>,
    ) -> (Option<usize>, bool) {
        let link_edit = self.link_picker_bar(ui, p);
        let restore_cursor = self
            .restore_caret_pending
            .then(|| self.saved_focused_caret())
            .flatten();
        let output = {
            let tab = &mut self.tabs[self.active_tab];
            crate::source::show(
                ui,
                p,
                &tab.path,
                &mut tab.buffer,
                self.settings.editor_width.editor_max_width(),
                self.settings.editor_alignment.centered(),
                self.settings.line_numbers,
                self.settings.editor_font_size,
                jump,
                link_edit,
                restore_cursor,
            )
        };
        self.restore_caret_pending = false;
        if let Some(action) = output.action {
            match action {
                crate::source::SourceAction::Jumped(line) => {
                    self.status = format!("Jumped to line {line}");
                }
                crate::source::SourceAction::Search(query) => {
                    self.search_query = query;
                    self.search_content = true;
                    self.search_results = self
                        .vault
                        .as_ref()
                        .map(|vault| vault.search(&self.search_query, self.search_content))
                        .unwrap_or_default();
                    self.side_view = SideView::Search;
                    self.show_graph_page = false;
                    self.settings.left_sidebar = true;
                    self.focus_search = true;
                }
                crate::source::SourceAction::Link {
                    kind,
                    selection,
                    label,
                    target,
                    edit,
                } => {
                    if kind == crate::source::LinkKind::Internal && !edit {
                        let tab = &self.tabs[self.active_tab];
                        self.link_picker = Some(LinkPicker {
                            source_path: tab.path.clone(),
                            source_revision: blake3::hash(tab.buffer.as_bytes()),
                            selection,
                            label,
                            query: String::new(),
                            selected_note: None,
                            match_index: 0,
                            focus_search: true,
                        });
                        ui.ctx().request_repaint();
                    } else {
                        self.dialog = Some(Dialog::Link {
                            target_tab: self.active_tab,
                            selection,
                            kind,
                            label,
                            target,
                            edit,
                        });
                    }
                }
            }
        }
        self.persist_focused_caret(output.caret);
        (output.caret, output.focused)
    }

    fn link_picker_bar(&mut self, ui: &mut Ui, p: &Palette) -> Option<(Range<usize>, String)> {
        let mut picker = self.link_picker.take()?;
        let tab = self.tabs.get(self.active_tab)?;
        if tab.path != picker.source_path {
            return None;
        }

        let search_id = ui.make_persistent_id(("link-target", &picker.source_path));
        let mut close = false;
        let mut choice = None;
        egui::Frame::new()
            .fill(p.panel_alt)
            .stroke(Stroke::new(1.0, p.border))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                if std::mem::take(&mut picker.focus_search) {
                    ui.memory_mut(|memory| memory.request_focus(search_id));
                }
                let (up, down, enter) = if ui.memory(|memory| memory.has_focus(search_id)) {
                    ui.input_mut(|input| {
                        let plain = egui::Modifiers::NONE;
                        (
                            input.consume_key(plain, Key::ArrowUp),
                            input.consume_key(plain, Key::ArrowDown),
                            input.consume_key(plain, Key::Enter),
                        )
                    })
                } else {
                    (false, false, false)
                };
                let search = ui
                    .horizontal(|ui| {
                        ui.label(RichText::new("Link target").size(p.ui_size(12.0)).strong());
                        let response = ui.add(
                            TextEdit::singleline(&mut picker.query)
                                .id(search_id)
                                .desired_width(
                                    (ui.available_width() - p.ui_size(72.0)).clamp(48.0, 420.0),
                                )
                                .hint_text("Search notes, headings, or paragraphs")
                                .event_filter(egui::EventFilter {
                                    horizontal_arrows: true,
                                    vertical_arrows: true,
                                    ..Default::default()
                                })
                                .return_key(None),
                        );
                        close = widgets::icon_pill(ui, widgets::Icon::Close, "Close", false, p)
                            .clicked();
                        response
                    })
                    .inner;
                if close {
                    return;
                }

                if search.changed() {
                    picker.match_index = 0;
                    if picker.selected_note.as_ref().is_some_and(|path| {
                        picker.query != *path
                            && !picker
                                .query
                                .strip_prefix(path)
                                .is_some_and(|suffix| suffix.starts_with('#'))
                    }) {
                        picker.selected_note = None;
                    }
                }
                if let Some(path) = &picker.selected_note {
                    let back = ui
                        .horizontal(|ui| {
                            let back =
                                widgets::icon_pill(ui, widgets::Icon::ArrowLeft, "Notes", false, p);
                            ui.label(RichText::new(path).size(p.ui_size(11.5)).color(p.muted));
                            back
                        })
                        .inner;
                    if back.clicked() {
                        picker.selected_note = None;
                        picker.query.clear();
                        picker.match_index = 0;
                        search.request_focus();
                        ui.ctx().request_repaint();
                        return;
                    }
                }

                let rows = self.link_picker_rows(&picker);
                let last = rows.len().saturating_sub(1);
                picker.match_index = picker.match_index.min(last);
                if down {
                    picker.match_index = (picker.match_index + 1).min(last);
                }
                if up {
                    picker.match_index = picker.match_index.saturating_sub(1);
                }
                let mut chosen = enter.then_some(picker.match_index);
                let scroll_id = ("link-target-results", picker.selected_note.as_deref());
                ScrollArea::vertical()
                    .id_salt(scroll_id)
                    .max_height(180.0)
                    .show(ui, |ui| {
                        if rows.is_empty() {
                            ui.label(RichText::new("No matching notes").color(p.faint));
                        }
                        for (index, (label, _)) in rows.iter().enumerate() {
                            let highlighted = picker.match_index == index;
                            let response = ui.selectable_label(
                                highlighted,
                                RichText::new(label).size(p.ui_size(11.5)),
                            );
                            if response.clicked() {
                                chosen = Some(index);
                            }
                            if highlighted && (up || down || search.changed()) {
                                response.scroll_to_me(None);
                            }
                        }
                    });
                if let Some(index) = chosen
                    && index < rows.len()
                {
                    choice = rows.into_iter().nth(index).map(|(_, choice)| choice);
                }
            });

        if close {
            return None;
        }
        let target = match choice {
            Some(LinkPickerChoice::Note(path)) => {
                picker.query.clone_from(&path);
                picker.selected_note = Some(path);
                picker.match_index = 0;
                let mut state =
                    egui::text_edit::TextEditState::load(ui.ctx(), search_id).unwrap_or_default();
                state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::one(
                        egui::text::CCursor::new(picker.query.chars().count()),
                    )));
                state.store(ui.ctx(), search_id);
                ui.memory_mut(|memory| memory.request_focus(search_id));
                ui.ctx().request_repaint();
                self.link_picker = Some(picker);
                return None;
            }
            Some(choice) => {
                if blake3::hash(tab.buffer.as_bytes()) != picker.source_revision {
                    self.status =
                        "The source text changed. Reopen Add link to choose a target.".into();
                    return None;
                }
                match choice {
                    LinkPickerChoice::Target(target) => target,
                    LinkPickerChoice::Paragraph(paragraph) => {
                        let same_note = paragraph.note_path == picker.source_path;
                        if same_note
                            && paragraph.block_id.is_none()
                            && let Some(offset) = block_id_offset(&tab.buffer, paragraph.end_line)
                        {
                            let offset = tab.buffer[..offset].chars().count();
                            if picker.selection.start < offset && offset < picker.selection.end {
                                self.status =
                                    "The selected text crosses the block ID position.".into();
                                self.link_picker = Some(picker);
                                return None;
                            }
                            if offset <= picker.selection.start {
                                // The space, caret, and generated ID precede the source selection.
                                let added = 2 + generated_block_id(&paragraph).len();
                                picker.selection.start += added;
                                picker.selection.end += added;
                            }
                        }
                        match self.ensure_block_id(&paragraph) {
                            Ok(id) => {
                                let path = if same_note { "" } else { &paragraph.note_path };
                                format!("{path}#^{id}")
                            }
                            Err(error) => {
                                self.status = error;
                                picker.focus_search = true;
                                self.link_picker = Some(picker);
                                return None;
                            }
                        }
                    }
                    LinkPickerChoice::Note(_) => unreachable!(),
                }
            }
            None => {
                self.link_picker = Some(picker);
                return None;
            }
        };
        let label = picker.label.trim();
        let replacement = if label.is_empty() {
            format!("[[{target}]]")
        } else {
            format!("[[{target}|{label}]]")
        };
        self.status = format!("Linked to {target}");
        Some((picker.selection, replacement))
    }

    fn link_picker_rows(&self, picker: &LinkPicker) -> Vec<(String, LinkPickerChoice)> {
        let query = picker.query.trim().to_lowercase();
        let Some(path) = &picker.selected_note else {
            return self
                .vault
                .iter()
                .flat_map(|vault| vault.notes.values())
                .filter(|note| target_path_matches(&note.path, &note.title, &query))
                .map(|note| {
                    (
                        format!("{}  ·  {}", note.title, note.path),
                        LinkPickerChoice::Note(note.path.clone()),
                    )
                })
                .collect();
        };
        let filter = picker
            .query
            .strip_prefix(path)
            .unwrap_or_default()
            .trim_start_matches('#')
            .trim()
            .to_lowercase();
        let mut rows = vec![(
            format!("{path}  ·  Link to note"),
            LinkPickerChoice::Target(path.clone()),
        )];
        let content = self
            .tabs
            .iter()
            .find(|tab| tab.path == *path)
            .map(|tab| tab.buffer.as_str())
            .or_else(|| {
                self.vault
                    .as_ref()?
                    .note(path)
                    .map(|note| note.content.as_str())
            });
        let Some(content) = content else {
            return rows;
        };
        let fragment_path = if path == &picker.source_path {
            ""
        } else {
            path.as_str()
        };
        for (index, line) in content.lines().enumerate() {
            if let Some((level, heading)) = markdown::parse_heading(line.trim())
                && heading.to_lowercase().contains(&filter)
            {
                let indent = "  ".repeat(usize::from(level.saturating_sub(1)));
                rows.push((
                    format!("{indent}{heading}  · line {}", index + 1),
                    LinkPickerChoice::Target(format!("{fragment_path}#{heading}")),
                ));
            }
        }
        for paragraph in paragraph_targets(content, path) {
            let matches = paragraph.preview.to_lowercase().contains(&filter)
                || paragraph
                    .block_id
                    .as_ref()
                    .is_some_and(|id| id.to_lowercase().contains(filter.trim_start_matches('^')));
            if matches {
                let suffix = if paragraph.block_id.is_some() {
                    "block ID"
                } else {
                    "add block ID"
                };
                let label = format!(
                    "¶ {}  · lines {}–{}  · {suffix}",
                    paragraph.preview, paragraph.start_line, paragraph.end_line
                );
                rows.push((label, LinkPickerChoice::Paragraph(paragraph)));
            }
        }
        rows
    }

    fn ensure_block_id(&mut self, paragraph: &ParagraphTarget) -> Result<String, String> {
        if let Some(block_id) = &paragraph.block_id {
            return Ok(block_id.clone());
        }
        let block_id = generated_block_id(paragraph);
        let tab_index = self
            .tabs
            .iter()
            .position(|tab| tab.path == paragraph.note_path);
        let content = if let Some(index) = tab_index {
            self.tabs[index].buffer.clone()
        } else {
            self.vault
                .as_ref()
                .and_then(|vault| vault.note(&paragraph.note_path))
                .map(|note| note.content.clone())
                .ok_or_else(|| format!("Note not found: {}", paragraph.note_path))?
        };
        let updated = append_block_id(&content, paragraph.end_line, &block_id)
            .ok_or_else(|| "Could not add a block ID to that paragraph".to_owned())?;
        if let Some(index) = tab_index {
            self.tabs[index].buffer = updated;
        } else {
            self.vault
                .as_mut()
                .ok_or_else(|| "Could not add a block ID because no vault is open".to_owned())?
                .save_note(&paragraph.note_path, &updated)
                .map_err(|error| format!("Could not add a block ID: {error}"))?;
        }
        Ok(block_id)
    }

    fn reading_view(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        jump: Option<usize>,
        restore_position: bool,
    ) {
        let Some(tab) = self.tabs.get_mut(self.active_tab) else {
            return;
        };
        let source = tab.buffer.clone();
        let source_path = tab.path.clone();
        self.reader_initialized.insert(source_path.clone());
        let mut actions = Vec::new();
        let requested_offset = self.reader_scroll_offset.take();
        let applying_requested_offset = requested_offset.is_some();
        let mut target_rect = None;
        let mut reader = ScrollArea::vertical()
            .id_salt(("reader", &source_path))
            .animated(false)
            .auto_shrink([false, false]);
        if let Some(offset) = requested_offset {
            reader = reader.vertical_scroll_offset(offset);
        }
        let output = reader.show(ui, |ui| {
            let available_width = ui.available_width();
            let outer_margin = 22.0;
            let content_width = self
                .settings
                .reader_width
                .reader_max_width()
                .map_or((available_width - outer_margin * 2.0).max(1.0), |max| {
                    max.min((available_width - outer_margin * 2.0).max(1.0))
                });
            let margin = if self.settings.reader_alignment.centered() {
                ((available_width - content_width) * 0.5).max(outer_margin)
            } else {
                outer_margin
            };
            ui.add_space(19.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(margin);
                ui.vertical(|ui| {
                    ui.set_max_width(content_width);
                    let (rendered_actions, rendered_target, visible_line) = markdown::render(
                        ui,
                        &source,
                        p,
                        self.vault.as_ref(),
                        &source_path,
                        self.settings.reader_font_size,
                        jump,
                    );
                    actions = rendered_actions;
                    target_rect = rendered_target;
                    if !restore_position && !applying_requested_offset {
                        self.persist_reader_scroll_line(visible_line);
                    }
                });
            });
        });
        if let Some(target_rect) = target_rect {
            let max_offset = (output.content_size.y - output.inner_rect.height()).max(0.0);
            let target_offset = if restore_position {
                output.state.unclamped_offset().y + target_rect.top() - output.inner_rect.top()
            } else {
                output.state.unclamped_offset().y + target_rect.center().y
                    - output.inner_rect.center().y
            }
            .clamp(0.0, max_offset);
            self.reader_scroll_offset = Some(target_offset);
            ui.ctx().request_repaint();
        }
        for action in actions {
            match action {
                MarkdownAction::OpenNote(target) => self.open_note(&target),
                MarkdownAction::OpenUrl(url) => self.open_web_link(&url),
            }
        }
    }

    fn no_note_page(&mut self, ui: &mut Ui, p: &Palette) {
        ScrollArea::vertical().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(30.0);
                ruby_print(ui, p);
                ui.add_space(18.0);
                ui.label(
                    RichText::new("No note open")
                        .monospace()
                        .size(p.ui_size(18.0))
                        .strong()
                        .color(p.text),
                );
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(((ui.available_width() - 244.0) * 0.5).max(8.0));
                    if widgets::icon_pill(ui, widgets::Icon::Plus, "New note", true, p).clicked() {
                        self.run_command(Command::NewNote);
                    }
                    if widgets::icon_pill(ui, widgets::Icon::Search, "Quick switcher", false, p)
                        .clicked()
                    {
                        self.run_command(Command::QuickSwitcher);
                    }
                });
            });
            ui.add_space(24.0);
            let recent: Vec<(String, String)> = self
                .vault
                .as_ref()
                .map(|v| {
                    let mut notes: Vec<_> = v.notes.values().collect();
                    notes.sort_by_key(|note| std::cmp::Reverse(note.modified));
                    notes
                        .into_iter()
                        .take(8)
                        .map(|n| (n.path.clone(), n.title.clone()))
                        .collect()
                })
                .unwrap_or_default();
            if !recent.is_empty() {
                ui.horizontal(|ui| {
                    ui.add_space(38.0);
                    ui.label(
                        RichText::new("RECENT NOTES")
                            .monospace()
                            .size(p.ui_size(10.5))
                            .strong()
                            .color(p.faint),
                    );
                });
                for (path, title) in recent {
                    if widgets::sidebar_row(ui, widgets::note_icon(&title), &title, false, 28.0, p)
                        .clicked()
                    {
                        self.open_note(&path);
                    }
                }
            }
        });
    }

    fn full_graph(&mut self, ui: &mut Ui, data: &vault::GraphData, p: &Palette) {
        ui.horizontal(|ui| {
            ui.add_space(14.0);
            ui.vertical(|ui| {
                ui.add_space(5.0);
                ui.label(
                    RichText::new("Graph view")
                        .monospace()
                        .size(p.ui_size(19.0))
                        .strong()
                        .color(p.text),
                );
                widgets::icon_label(
                    ui,
                    widgets::Icon::Graph,
                    &format!(
                        "{} notes / {} connections",
                        data.nodes.len(),
                        data.edges.len()
                    ),
                    p,
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(14.0);
                if widgets::icon_pill(ui, widgets::Icon::Fit, "Fit", false, p).clicked() {
                    self.graph_state = GraphState::default();
                }
                for (local, label) in [(true, "Local"), (false, "Vault")] {
                    if ui
                        .selectable_label(self.graph_focus == local, label)
                        .clicked()
                        && self.graph_focus != local
                    {
                        self.graph_focus = local;
                        self.graph_state = GraphState::default();
                        ui.ctx().request_repaint();
                    }
                }
            });
        });
        ui.add_space(4.0);
        let selected = self
            .graph_selection(data)
            .map(|i| data.nodes[i].path.as_str());
        let response = self.graph_state.show(ui, data, selected, p);
        if let Some(path) = response.clicked {
            self.graph_center = Some(path);
        }
        if let Some(path) = response.double_clicked {
            self.open_note(&path);
            self.show_graph_page = false;
        }
    }

    fn overlays(&mut self, ctx: &egui::Context) {
        let p = palette(self.settings.theme, self.settings.ui_scale);
        self.command_palette_window(ctx, &p);
        self.quick_switcher_window(ctx, &p);
        self.dialog_window(ctx, &p);
        self.settings_window(ctx, &p);
        self.presentation_window(ctx, &p);
        if self.review_open {
            if let Some(action) = self.review.show(
                ctx,
                &mut self.review_open,
                &self.proposals,
                self.review_status.as_deref(),
                &p,
            ) {
                self.complete_review(action);
            }
        }
    }

    fn open_review(&mut self) {
        self.review_open = true;
        self.review_status = None;
        self.refresh_proposals();
    }

    fn copy_agent_context(&mut self, ctx: &egui::Context) {
        let (Some(tab), Some(vault)) = (self.active(), self.vault.as_ref()) else {
            self.status = "No note open".into();
            return;
        };
        if tab.dirty() {
            self.status = "Save the note before copying context".into();
            return;
        }
        self.status = match agent::context_json(vault, &tab.path) {
            Ok(context) => {
                ctx.copy_text(context);
                "Agent context copied".into()
            }
            Err(error) => format!("Could not copy context: {error}"),
        };
    }

    fn refresh_proposals(&mut self) {
        let Some(root) = self.vault.as_ref().map(|v| &v.root) else {
            self.proposals.clear();
            return;
        };
        match agent::pending(root) {
            Ok(items) => self.proposals = items,
            Err(error) => {
                self.proposals.clear();
                self.review_status = Some(format!("Inbox unavailable: {error}"));
            }
        }
    }

    fn complete_review(&mut self, action: review::Action) {
        let (id, apply) = match action {
            review::Action::Apply(id) => (id, true),
            review::Action::Reject(id) => (id, false),
        };
        let Some(item) = self.proposals.iter().find(|item| item.id == id) else {
            return;
        };
        let Some(vault) = &mut self.vault else {
            return;
        };
        if apply {
            if self
                .tabs
                .iter()
                .any(|tab| tab.path == item.path && tab.dirty())
            {
                self.review_status = Some("Save your open edits first.".into());
                return;
            }
            if let Err(error) = agent::apply(&vault.root, item) {
                self.review_status = Some(error.to_string());
                return;
            }
            for tab in self.tabs.iter_mut().filter(|tab| tab.path == item.path) {
                tab.buffer.clone_from(&item.after);
                tab.saved.clone_from(&item.after);
            }
            if let Err(error) = vault.refresh() {
                self.review_status = Some(format!("Applied. Index refresh failed: {error}"));
            }
        }
        match agent::discard(&vault.root, &id) {
            Ok(()) => {
                self.review_status = Some(if apply { "Applied" } else { "Rejected" }.into());
                self.refresh_proposals();
            }
            Err(error) => {
                self.review_status = Some(format!(
                    "{}: {error}",
                    if apply {
                        "Applied, but inbox cleanup failed"
                    } else {
                        "Rejection failed"
                    }
                ))
            }
        }
    }

    fn presentation_window(&mut self, ctx: &egui::Context, p: &Palette) {
        if !self.presenting {
            return;
        }
        let Some((buffer, source_path)) = self
            .active()
            .map(|tab| (tab.buffer.clone(), tab.path.clone()))
        else {
            self.presenting = false;
            return;
        };
        let slides = markdown::slides(&buffer);
        self.slide_index = self.slide_index.min(slides.len().saturating_sub(1));
        let source = slides.get(self.slide_index).cloned().unwrap_or_default();
        let mut close = false;
        let mut actions = Vec::new();
        egui::Window::new("Presentation")
            .collapsible(false)
            .resizable(true)
            .default_size([960.0, 680.0])
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(window_frame(p, 22))
            .show(ctx, |ui| {
                workspace::rule(ui, p);
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_min_height(520.0);
                        let (rendered_actions, _, _) = markdown::render(
                            ui,
                            &source,
                            p,
                            self.vault.as_ref(),
                            &source_path,
                            self.settings.reader_font_size,
                            None,
                        );
                        actions = rendered_actions;
                    });
                ui.horizontal(|ui| {
                    if widgets::small_icon_button(ui, widgets::Icon::ArrowLeft, "Previous slide", p)
                        .clicked()
                    {
                        self.slide_index = self.slide_index.saturating_sub(1);
                    }
                    if widgets::small_icon_button(ui, widgets::Icon::ArrowRight, "Next slide", p)
                        .clicked()
                    {
                        self.slide_index =
                            (self.slide_index + 1).min(slides.len().saturating_sub(1));
                    }
                    ui.label(
                        RichText::new(format!("{} / {}", self.slide_index + 1, slides.len()))
                            .size(p.ui_size(11.5))
                            .color(p.faint),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::icon_pill(ui, widgets::Icon::Close, "Exit", false, p).clicked()
                        {
                            close = true;
                        }
                    });
                });
            });
        for action in actions {
            if let MarkdownAction::OpenNote(target) = action {
                self.presenting = false;
                self.open_note(&target);
            } else if let MarkdownAction::OpenUrl(url) = action {
                self.open_web_link(&url);
            }
        }
        if close {
            self.presenting = false;
        }
    }

    fn open_web_link(&mut self, url: &str) {
        if let Err(error) = open::that_detached(url) {
            self.status = format!("Could not open the browser: {error}");
        }
    }

    fn command_palette_window(&mut self, ctx: &egui::Context, p: &Palette) {
        if !self.command_palette {
            return;
        }
        let mut open = true;
        let mut close = false;
        egui::Window::new("Command palette")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(570.0)
            .anchor(Align2::CENTER_TOP, egui::vec2(0.0, 72.0))
            .frame(window_frame(p, 12))
            .show(ctx, |ui| {
                workspace::rule(ui, p);
                ui.horizontal(|ui| {
                    let (icon_rect, _) =
                        ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
                    widgets::paint_icon(
                        ui.painter(),
                        icon_rect,
                        widgets::Icon::Command,
                        p.accent,
                        1.55,
                    );
                    let response = ui.add(
                        TextEdit::singleline(&mut self.command_query)
                            .hint_text("Type a command…")
                            .desired_width(f32::INFINITY)
                            .font(TextStyle::Heading),
                    );
                    if self.focus_palette {
                        response.request_focus();
                        self.focus_palette = false;
                    }
                });
                ui.add_space(5.0);
                let query = self.command_query.to_lowercase();
                let matching: Vec<Command> = COMMANDS
                    .iter()
                    .filter(|c| c.label().to_lowercase().contains(&query))
                    .cloned()
                    .collect();
                if matching.is_empty() {
                    ui.label(RichText::new("No matching commands").color(p.faint));
                }
                ScrollArea::vertical()
                    .max_height(330.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for (index, command) in matching.into_iter().enumerate() {
                            if workspace::command_row(
                                ui,
                                command.icon(),
                                command.label(),
                                command.shortcut(),
                                index == 0,
                                p,
                            )
                            .clicked()
                            {
                                self.run_command(command);
                                close = true;
                            }
                        }
                    });
            });
        if close || !open {
            self.command_palette = false;
        }
    }

    fn quick_switcher_window(&mut self, ctx: &egui::Context, p: &Palette) {
        if !self.quick_switcher {
            return;
        }
        let mut open = true;
        egui::Window::new("Quick switcher")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(600.0)
            .anchor(Align2::CENTER_TOP, egui::vec2(0.0, 82.0))
            .frame(window_frame(p, 12))
            .show(ctx, |ui| {
                workspace::rule(ui, p);
                let response = ui.add(
                    TextEdit::singleline(&mut self.quick_query)
                        .hint_text("Jump to a note…")
                        .desired_width(f32::INFINITY)
                        .font(TextStyle::Heading),
                );
                if self.focus_switcher {
                    response.request_focus();
                    self.focus_switcher = false;
                }
                ui.add_space(4.0);
                let query = self.quick_query.to_lowercase();
                let mut notes: Vec<(String, String)> = self
                    .vault
                    .as_ref()
                    .map(|v| {
                        v.notes
                            .values()
                            .filter(|n| {
                                n.path.to_lowercase().contains(&query)
                                    || n.title.to_lowercase().contains(&query)
                            })
                            .map(|n| (n.path.clone(), n.title.clone()))
                            .collect()
                    })
                    .unwrap_or_default();
                notes.sort_by(|a, b| {
                    let a_start = a.1.to_lowercase().starts_with(&query);
                    let b_start = b.1.to_lowercase().starts_with(&query);
                    b_start.cmp(&a_start).then_with(|| a.1.cmp(&b.1))
                });
                notes.truncate(10);
                for (index, (path, title)) in notes.into_iter().enumerate() {
                    let folder = path.rsplit_once('/').map_or("Vault", |(folder, _)| folder);
                    let response = widgets::detail_icon_button(
                        ui,
                        widgets::note_icon(&title),
                        &title,
                        folder,
                        index == 0,
                        p,
                    )
                    .on_hover_text(&path);
                    if response.clicked() {
                        self.open_note(&path);
                        self.quick_switcher = false;
                    }
                }
            });
        if !open {
            self.quick_switcher = false;
        }
    }

    fn dialog_window(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some(mut dialog) = self.dialog.clone() else {
            return;
        };
        let mut open = true;
        let mut apply = false;
        let mut close = false;
        let title = match &dialog {
            Dialog::CreateNote { .. } => "Create note",
            Dialog::CreateFolder { .. } => "Create folder",
            Dialog::RenameNote { .. } => "Rename note",
            Dialog::RenameFolder { .. } => "Rename folder",
            Dialog::ConfirmDelete { .. } => "Move to trash?",
            Dialog::OpenVault { .. } => "Open vault",
            Dialog::InsertTemplate { .. } => "Insert template",
            Dialog::Link { edit, kind, .. } => {
                if *edit {
                    "Edit link"
                } else if *kind == crate::source::LinkKind::External {
                    "Add external link"
                } else {
                    "Add link"
                }
            }
        };
        let (action_label, action_icon) = match &dialog {
            Dialog::CreateNote { .. } | Dialog::CreateFolder { .. } => {
                ("Continue", widgets::Icon::Plus)
            }
            Dialog::RenameNote { .. } | Dialog::RenameFolder { .. } => {
                ("Rename", widgets::Icon::Pencil)
            }
            Dialog::ConfirmDelete { .. } => ("Move to trash", widgets::Icon::Close),
            Dialog::OpenVault { .. } => ("Open vault", widgets::Icon::Folder),
            Dialog::InsertTemplate { .. } => ("Insert", widgets::Icon::Files),
            Dialog::Link { .. } => ("Apply", widgets::Icon::Files),
        };
        egui::Window::new(title)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(480.0)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(window_frame(p, 16))
            .show(ctx, |ui| {
                workspace::rule(ui, p);
                match &mut dialog {
                    Dialog::CreateNote { parent, name, template } => {
                        if !parent.is_empty() {
                            ui.label(RichText::new(format!("In {parent}/")).size(p.ui_size(11.0)).color(p.faint));
                        }
                        let response = ui.add(TextEdit::singleline(name).desired_width(f32::INFINITY).hint_text("Note name"));
                        response.request_focus();
                        ui.checkbox(template, "Use daily note template");
                    }
                    Dialog::CreateFolder { parent, name } => {
                        if !parent.is_empty() {
                        ui.label(RichText::new(format!("In {parent}/")).size(p.ui_size(11.0)).color(p.faint));
                        }
                        let response = ui.add(TextEdit::singleline(name).desired_width(f32::INFINITY).hint_text("Folder name"));
                        response.request_focus();
                    }
                    Dialog::RenameNote { name, .. } | Dialog::RenameFolder { name, .. } => {
                        let response = ui.add(TextEdit::singleline(name).desired_width(f32::INFINITY));
                        response.request_focus();
                    }
                    Dialog::ConfirmDelete { path, folder } => {
                        ui.label(RichText::new(format!("{path}\n\nIt can be recovered from .ruby/trash.", )).size(p.ui_size(13.0)).color(p.muted));
                        ui.label(RichText::new(if *folder { "The folder and its notes will move together." } else { "The note will be moved, not permanently erased." }).size(p.ui_size(11.0)).color(p.faint));
                    }
                    Dialog::OpenVault { path } => {
                        ui.label(RichText::new("Enter the folder path of an existing Markdown vault, or a new folder to create.").size(p.ui_size(12.0)).color(p.muted));
                        let response = ui.add(TextEdit::singleline(path).desired_width(f32::INFINITY).hint_text("/home/you/Documents/My Vault"));
                        response.request_focus();
                        let current = PathBuf::from(path.as_str());
                        if current.is_dir() {
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                if current.parent().is_some()
                                    && widgets::icon_pill(
                                        ui,
                                        widgets::Icon::ArrowUp,
                                        "Parent",
                                        false,
                                        p,
                                    )
                                    .clicked()
                                {
                                    if let Some(parent) = current.parent() {
                                        *path = parent.to_string_lossy().into_owned();
                                    }
                                }
                                ui.label(RichText::new(current.to_string_lossy()).size(p.ui_size(10.5)).color(p.faint));
                            });
                            let mut directories: Vec<PathBuf> = fs::read_dir(&current)
                                .into_iter()
                                .flatten()
                                .flatten()
                                .map(|entry| entry.path())
                                .filter(|entry| entry.is_dir())
                                .filter(|entry| {
                                    !entry
                                        .file_name()
                                        .and_then(|name| name.to_str())
                                        .is_some_and(|name| name.starts_with('.'))
                                })
                                .collect();
                            directories.sort();
                            ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                                for directory in directories {
                                    let name = directory
                                        .file_name()
                                        .and_then(|name| name.to_str())
                                        .unwrap_or("folder");
                                    if widgets::sidebar_row(
                                        ui,
                                        widgets::Icon::Folder,
                                        name,
                                        false,
                                        0.0,
                                        p,
                                    )
                                    .clicked()
                                    {
                                        *path = directory.to_string_lossy().into_owned();
                                    }
                                }
                            });
                        }
                    }
                    Dialog::InsertTemplate { template, .. } => {
                        let templates: Vec<String> = self.vault.as_ref().map(|v| {
                            v.notes.keys()
                                .filter(|p| p.starts_with("Templates/"))
                                .map(|p| p.trim_start_matches("Templates/").trim_end_matches(".md").to_owned())
                                .collect()
                        }).unwrap_or_default();
                        for name in templates {
                            if ui.selectable_label(template.as_deref() == Some(&name), &name).clicked() {
                                *template = Some(name.clone());
                            }
                        }
                    }
                    Dialog::Link {
                        kind,
                        label,
                        target,
                        ..
                    } => {
                        ui.label(RichText::new("Label").size(p.ui_size(11.5)).color(p.faint));
                        ui.add(
                            TextEdit::singleline(label)
                                .desired_width(f32::INFINITY)
                                .hint_text("Visible text"),
                        );
                        ui.label(
                            RichText::new(if *kind == crate::source::LinkKind::Internal {
                                "Internal note"
                            } else {
                                "URL"
                            })
                            .size(p.ui_size(11.5))
                            .color(p.faint),
                        );
                        ui.add(
                            TextEdit::singleline(target)
                                .desired_width(f32::INFINITY)
                                .hint_text(if *kind == crate::source::LinkKind::Internal {
                                    "Folder/Note.md"
                                } else {
                                    "https://example.com"
                                }),
                        );
                        if *kind == crate::source::LinkKind::Internal {
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new("Vault notes")
                                    .size(p.ui_size(11.5))
                                    .color(p.faint),
                            );
                            let mut notes: Vec<(String, String)> = self
                                .vault
                                .as_ref()
                                .map(|vault| {
                                    vault
                                        .notes
                                        .values()
                                        .map(|note| (note.path.clone(), note.title.clone()))
                                        .collect()
                                })
                                .unwrap_or_default();
                            notes.sort_by(|left, right| left.0.cmp(&right.0));
                            ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                                for (path, title) in notes.into_iter().take(12) {
                                    if ui
                                        .button(
                                            RichText::new(format!("{title}  ·  {path}"))
                                                .size(p.ui_size(11.5)),
                                        )
                                        .clicked()
                                    {
                                        *target = path;
                                    }
                                }
                            });
                        }
                    }
                }
                ui.add_space(12.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::icon_pill(ui, action_icon, action_label, true, p).clicked()
                        || ui.input(|i| i.key_pressed(Key::Enter))
                    {
                        apply = true;
                    }
                    if widgets::icon_pill(ui, widgets::Icon::Close, "Cancel", false, p).clicked() {
                        close = true;
                    }
                });
            });
        if apply {
            self.dialog = Some(dialog);
            self.apply_dialog();
        } else if close || !open {
            self.dialog = None;
        } else {
            self.dialog = Some(dialog);
        }
    }

    fn settings_window(&mut self, ctx: &egui::Context, p: &Palette) {
        if !self.settings_open {
            return;
        }
        let mut open = true;
        let mut changed = false;
        let content_rect = ctx.content_rect();
        let viewport = content_rect.size();
        let size_scale = p.ui_scale.sqrt();
        let default_width = (560.0 * size_scale).clamp(480.0, (viewport.x - 48.0).max(320.0));
        let default_height = (510.0 * size_scale).clamp(420.0, (viewport.y - 48.0).max(300.0));
        let max_size = egui::vec2(
            (viewport.x - 32.0).max(320.0),
            (viewport.y - 32.0).max(300.0),
        );
        let default_pos =
            content_rect.center() - egui::vec2(default_width * 0.5, default_height * 0.5);
        let mut settings_contents = |ui: &mut Ui| {
            workspace::rule(ui, p);
            widgets::brand(ui, p, false);
            widgets::divider(ui, p);
            let scroll_right_padding = (14.0 * p.ui_scale).round() as i8;
            ScrollArea::vertical()
                .auto_shrink([false, true])
                .content_margin(Margin {
                    right: scroll_right_padding,
                    ..Margin::ZERO
                })
                .show(ui, |ui| {
                    widgets::section_label(ui, "Appearance", p);
                    ui.horizontal(|ui| {
                        ui.label("Theme");
                        if widgets::icon_pill(
                            ui,
                            widgets::Icon::Moon,
                            "Dark",
                            self.settings.theme == ThemeMode::Dark,
                            p,
                        )
                        .clicked()
                        {
                            self.settings.theme = ThemeMode::Dark;
                            changed = true;
                        }
                        if widgets::icon_pill(
                            ui,
                            widgets::Icon::Sun,
                            "Light",
                            self.settings.theme == ThemeMode::Light,
                            p,
                        )
                        .clicked()
                        {
                            self.settings.theme = ThemeMode::Light;
                            changed = true;
                        }
                        if widgets::icon_pill(
                            ui,
                            widgets::Icon::Palette,
                            "Papaya Slate",
                            self.settings.theme == ThemeMode::PapayaSlate,
                            p,
                        )
                        .clicked()
                        {
                            self.settings.theme = ThemeMode::PapayaSlate;
                            changed = true;
                        }
                    });
                    changed |= ui
                        .checkbox(&mut self.settings.left_sidebar, "Show left sidebar")
                        .changed();
                    changed |= ui
                        .checkbox(
                            &mut self.settings.right_sidebar,
                            "Show note context sidebar",
                        )
                        .changed();
                    ui.add_space(8.0);
                    widgets::section_label(ui, "Document layout", p);
                    changed |= document_width_setting(
                        ui,
                        "Editor width",
                        &mut self.settings.editor_width,
                        "editor-width",
                    );
                    changed |= document_alignment_setting(
                        ui,
                        "Editor alignment",
                        &mut self.settings.editor_alignment,
                        "editor-alignment",
                    );
                    changed |= document_width_setting(
                        ui,
                        "Reader width",
                        &mut self.settings.reader_width,
                        "reader-width",
                    );
                    changed |= document_alignment_setting(
                        ui,
                        "Reader alignment",
                        &mut self.settings.reader_alignment,
                        "reader-alignment",
                    );
                    ui.add_space(8.0);
                    widgets::section_label(ui, "Typography", p);
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut self.settings.editor_font_size, 10.0..=32.0)
                                .step_by(1.0)
                                .suffix(" pt")
                                .text("Editor font size"),
                        )
                        .changed();
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut self.settings.reader_font_size, 10.0..=32.0)
                                .step_by(1.0)
                                .suffix(" pt")
                                .text("Reader font size"),
                        )
                        .changed();
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut self.settings.ui_scale, 0.75..=2.0)
                                .step_by(0.05)
                                .suffix("×")
                                .text("UI font scale"),
                        )
                        .changed();
                    #[cfg(target_os = "linux")]
                    {
                        ui.add_space(8.0);
                        widgets::section_label(ui, "Window", p);
                        changed |= ui
                            .checkbox(&mut self.settings.close_to_tray, "Close to system tray")
                            .changed();
                    }
                    ui.add_space(8.0);
                    widgets::section_label(ui, "Editor", p);
                    changed |= ui
                        .checkbox(&mut self.settings.auto_save, "Autosave while typing")
                        .changed();
                    changed |= ui
                        .checkbox(&mut self.settings.line_numbers, "Source line rhythm")
                        .changed();
                    ui.add_space(8.0);
                    widgets::section_label(ui, "Storage", p);
                    if let Some(vault) = &self.vault {
                        ui.label(
                            RichText::new("Vault location")
                                .size(p.ui_size(11.5))
                                .color(p.faint),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(vault.root.to_string_lossy())
                                    .monospace()
                                    .size(p.ui_size(11.5))
                                    .color(p.muted),
                            )
                            .selectable(true)
                            .wrap(),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{} notes · {} folders",
                                vault.notes.len(),
                                vault.folders.len()
                            ))
                            .size(p.ui_size(11.0))
                            .color(p.faint),
                        );
                    }
                    if widgets::icon_pill(ui, widgets::Icon::Folder, "Open another vault", false, p)
                        .clicked()
                    {
                        self.dialog = Some(Dialog::OpenVault {
                            path: self
                                .vault
                                .as_ref()
                                .map(|v| v.root.to_string_lossy().into_owned())
                                .unwrap_or_default(),
                        });
                    }
                    if widgets::icon_pill(ui, widgets::Icon::Refresh, "Refresh index", false, p)
                        .clicked()
                    {
                        if let Some(vault) = &mut self.vault {
                            let _ = vault.refresh();
                        }
                    }
                    ui.add_space(10.0);
                    widgets::section_label(ui, "Keyboard", p);
                    for (keys, action) in [
                        ("Ctrl+P", "Command palette"),
                        ("Ctrl+O", "Quick switcher"),
                        ("Ctrl+Shift+F", "Search vault"),
                        ("Ctrl+Shift+G", "Graph view"),
                        ("Ctrl+Shift+D", "Daily note"),
                        ("Ctrl+E", "Reading view"),
                        ("F5", "Start presentation"),
                        ("Ctrl+S", "Save"),
                    ] {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(action).size(p.ui_size(11.5)).color(p.muted));
                            widgets::shortcut_label(ui, keys, p);
                        });
                    }
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(format!(
                            "{} 0.1 · Native Rust · Offline",
                            theme::PRODUCT_NAME
                        ))
                        .size(p.ui_size(10.5))
                        .color(p.faint),
                    );
                });
        };

        let viewport_id = egui::ViewportId::from_hash_of("rubyai-settings");
        let viewport_builder = egui::ViewportBuilder::default()
            .with_title("Settings")
            .with_inner_size([default_width, default_height])
            .with_min_inner_size([320.0, 240.0])
            .with_max_inner_size(max_size)
            .with_position(default_pos)
            .with_resizable(true)
            .with_close_button(true);
        let close_requested =
            ctx.show_viewport_immediate(viewport_id, viewport_builder, |ui, viewport_class| {
                let close_requested = ui.input(|input| input.viewport().close_requested());
                if viewport_class == egui::ViewportClass::EmbeddedWindow {
                    settings_contents(ui);
                } else {
                    egui::Frame::new()
                        .fill(p.panel)
                        .inner_margin(Margin::same(18))
                        .show(ui, |ui| settings_contents(ui));
                }
                close_requested
            });
        if close_requested {
            open = false;
        }
        if changed {
            self.save_settings();
        }
        if !open {
            self.settings_open = false;
        }
    }

    fn draw(&mut self, root: &mut Ui) {
        theme::configure(root, self.settings.theme, self.settings.ui_scale);
        let p = palette(self.settings.theme, self.settings.ui_scale);
        let ctx = root.ctx().clone();
        if self.save_error.is_none() {
            self.process_shortcuts(&ctx);
        }
        self.background_tasks(&ctx);
        let backlinks = self.cached_note_context().map_or(0, |c| c.backlinks.len());
        self.titlebar(root, backlinks);
        self.navigation_rail(root);
        let graph = (self.show_graph_page || self.side_view == SideView::Graph)
            .then(|| self.cached_graph().unwrap_or_default());
        self.left_panel(root, graph.as_deref());
        self.right_panel(root);
        self.central_panel(root, graph.as_deref());
        self.overlays(&ctx);
        if std::mem::take(&mut self.copy_context) {
            self.copy_agent_context(&ctx);
        }
        if crate::CUSTOM_WINDOW_FRAME {
            resize_window_edges(&ctx);
            paint_window_border(root, &p);
        }
        self.autosave(&ctx);

        if let Some(error) = self.settings_error.clone() {
            let response = egui::Modal::new(egui::Id::unique("settings-load-error"))
                .frame(window_frame(&p, 16))
                .show(&ctx, |ui| {
                    ui.set_max_width(520.0);
                    ui.heading(RichText::new("Settings could not be loaded").color(p.warning));
                    ui.label(RichText::new(error).color(p.text));
                    ui.label(
                        RichText::new(
                            "RubyAI is using temporary defaults. The original settings file was preserved; fix it and restart RubyAI.",
                        )
                        .color(p.muted),
                    );
                    ui.button("OK").clicked()
                });
            if response.inner || response.should_close() {
                self.settings_error = None;
                self.status = "Settings are read-only until the file is repaired".to_owned();
            }
        }

        if let Some(error) = self.vault_error.clone() {
            let error_palette = palette(self.settings.theme, self.settings.ui_scale);
            egui::Window::new("Vault error")
                .collapsible(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(&ctx, |ui| {
                    ui.label(RichText::new(error).color(error_palette.negative));
                    if widgets::icon_pill(
                        ui,
                        widgets::Icon::Folder,
                        "Open a vault",
                        true,
                        &error_palette,
                    )
                    .clicked()
                    {
                        self.run_command(Command::OpenVault);
                    }
                });
        }
        if let Some(error) = &self.save_error {
            let p = palette(self.settings.theme, self.settings.ui_scale);
            let response = egui::Modal::new(egui::Id::unique("save-error"))
                .frame(window_frame(&p, 16))
                .show(&ctx, |ui| {
                    ui.set_max_width(440.0);
                    ui.heading(RichText::new("Save failed").color(p.warning));
                    ui.label(RichText::new(error).color(p.text));
                    ui.label(RichText::new("Your edits are still open.").color(p.muted));
                    ui.button("OK").clicked()
                });
            if response.inner || response.should_close() {
                self.save_error = None;
            }
        }
    }

    fn background_tasks(&mut self, ctx: &egui::Context) {
        let (now, focused) = ctx.input(|i| (i.time, i.focused));
        let regained_focus = self.window_focused.replace(focused) == Some(false) && focused;
        if let Some(vault) = &mut self.vault {
            let attached = self.vault_watch.attach(&vault.root, ctx);
            let notified = self.vault_watch.needs_refresh();
            self.refresh_pending |= attached || notified || regained_focus;
            let native = self.vault_watch.is_native();
            let since_refresh = now - self.last_refresh;
            if (self.refresh_pending && since_refresh >= 0.25) || (!native && since_refresh >= 2.5)
            {
                self.last_refresh = now;
                self.refresh_pending = false;
                let _ = vault.refresh();
            }
            if self.refresh_pending {
                ctx.request_repaint_after(Duration::from_secs_f64(
                    (self.last_refresh + 0.25 - now).max(0.01),
                ));
            } else if !native {
                ctx.request_repaint_after(Duration::from_secs_f64(
                    (self.last_refresh + 2.5 - now).max(0.01),
                ));
            }
        }
    }

    fn autosave(&mut self, ctx: &egui::Context) {
        if self.settings.auto_save && self.tabs.iter().any(Tab::dirty) {
            let now = ctx.input(|i| i.time);
            if now - self.last_autosave < 1.4 {
                ctx.request_repaint_after(Duration::from_secs_f64(
                    (self.last_autosave + 1.4 - now).max(0.01),
                ));
                return;
            }
            self.last_autosave = now;
            match self.save_all() {
                Ok(0) => {}
                Ok(saved) => {
                    let suffix = if saved == 1 { "" } else { "s" };
                    self.status = format!("Autosaved {saved} note{suffix}");
                }
                Err(error) => self.status = error,
            }
            ctx.request_repaint();
            if self.tabs.iter().any(Tab::dirty) {
                ctx.request_repaint_after(Duration::from_secs_f64(1.4));
            }
        }
    }
}

impl eframe::App for RubyApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_close_request(ctx);
    }

    fn ui(&mut self, root: &mut Ui, _frame: &mut eframe::Frame) {
        self.draw(root);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Err(error) = self.save_all() {
            self.save_recovery();
            eprintln!("{error}");
        }
        if self.reader_state_dirty {
            self.save_settings();
        }
    }
}

fn window_controls(ui: &mut Ui, p: &Palette) {
    use egui::ViewportCommand as Command;

    if widgets::titlebar_button(ui, widgets::Icon::Close, "Close window", false, p).clicked() {
        ui.send_viewport_cmd(Command::Close);
    }
    let maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
    let (icon, label) = if maximized {
        (widgets::Icon::Restore, "Restore window")
    } else {
        (widgets::Icon::Maximize, "Maximize window")
    };
    if widgets::titlebar_button(ui, icon, label, false, p).clicked() {
        ui.send_viewport_cmd(Command::Maximized(!maximized));
    }
    if widgets::titlebar_button(ui, widgets::Icon::Minimize, "Minimize window", false, p).clicked()
    {
        ui.send_viewport_cmd(Command::Minimized(true));
    }
}

fn document_width_setting(
    ui: &mut Ui,
    label: &str,
    value: &mut DocumentWidth,
    id: &'static str,
) -> bool {
    ui.push_id(id, |ui| {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(label);
            for option in DocumentWidth::ALL {
                changed |= ui.selectable_value(value, option, option.label()).changed();
            }
        });
        changed
    })
    .inner
}

fn document_alignment_setting(
    ui: &mut Ui,
    label: &str,
    value: &mut DocumentAlignment,
    id: &'static str,
) -> bool {
    ui.push_id(id, |ui| {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(label);
            for option in DocumentAlignment::ALL {
                changed |= ui.selectable_value(value, option, option.label()).changed();
            }
        });
        changed
    })
    .inner
}

fn resize_window_edges(ctx: &egui::Context) {
    use egui::{CursorIcon, ViewportCommand, viewport::ResizeDirection};

    const EDGE: f32 = 5.0;
    let (pointer, pressed, rect) = ctx.input(|input| {
        let viewport = input.viewport();
        let pointer = if viewport.maximized == Some(true) || viewport.fullscreen == Some(true) {
            None
        } else {
            input.pointer.hover_pos()
        };
        (
            pointer,
            input.pointer.primary_pressed(),
            input.content_rect(),
        )
    });
    let Some(pointer) = pointer else { return };
    let x =
        i32::from(pointer.x >= rect.right() - EDGE) - i32::from(pointer.x <= rect.left() + EDGE);
    let y =
        i32::from(pointer.y >= rect.bottom() - EDGE) - i32::from(pointer.y <= rect.top() + EDGE);
    let (direction, cursor) = match (x, y) {
        (-1, -1) => (ResizeDirection::NorthWest, CursorIcon::ResizeNwSe),
        (0, -1) => (ResizeDirection::North, CursorIcon::ResizeVertical),
        (1, -1) => (ResizeDirection::NorthEast, CursorIcon::ResizeNeSw),
        (-1, 0) => (ResizeDirection::West, CursorIcon::ResizeHorizontal),
        (1, 0) => (ResizeDirection::East, CursorIcon::ResizeHorizontal),
        (-1, 1) => (ResizeDirection::SouthWest, CursorIcon::ResizeNeSw),
        (0, 1) => (ResizeDirection::South, CursorIcon::ResizeVertical),
        (1, 1) => (ResizeDirection::SouthEast, CursorIcon::ResizeNwSe),
        _ => return,
    };
    ctx.set_cursor_icon(cursor);
    if pressed {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
    }
}

fn paint_window_border(ui: &Ui, p: &Palette) {
    ui.painter().rect_stroke(
        ui.max_rect().shrink(0.5),
        0.0,
        Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );
}

fn window_frame(p: &Palette, padding: i8) -> egui::Frame {
    egui::Frame::new()
        .fill(p.panel)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(6)
        .shadow(theme::WINDOW_SHADOW)
        .inner_margin(Margin::same(padding))
}

fn ruby_print(ui: &mut Ui, p: &Palette) {
    let width = (ui.available_width() - 24.0).clamp(100.0, 498.0);
    let (r, _) = ui.allocate_exact_size(egui::vec2(width, 158.0), egui::Sense::hover());
    paint_ruby_print(ui.painter(), r, p);
}

fn paint_ruby_print(painter: &egui::Painter, r: egui::Rect, p: &Palette) {
    let paint = painter.with_clip_rect(r);
    let point = |x, y| r.min + egui::vec2(x * r.width(), y * r.height());
    let facet = |coords: &[(f32, f32)], color| {
        paint.add(egui::Shape::convex_polygon(
            coords.iter().map(|&(x, y)| point(x, y)).collect(),
            color,
            Stroke::new(1.0, p.bg),
        ));
    };
    paint.rect_filled(r, 0.0, p.panel);
    facet(
        &[(0.0, 0.20), (0.36, 0.0), (0.48, 0.80), (0.0, 0.96)],
        p.border,
    );
    facet(
        &[(0.48, 0.11), (1.0, 0.04), (1.0, 0.62), (0.39, 0.95)],
        p.success.gamma_multiply(0.34),
    );
    facet(
        &[(0.22, 0.26), (0.48, 0.10), (0.58, 0.43), (0.34, 0.56)],
        p.accent.gamma_multiply(0.94),
    );
    facet(&[(0.48, 0.10), (0.78, 0.28), (0.58, 0.43)], p.text);
    facet(
        &[(0.22, 0.26), (0.34, 0.56), (0.50, 0.94)],
        p.accent.gamma_multiply(0.55),
    );
    facet(&[(0.34, 0.56), (0.58, 0.43), (0.50, 0.94)], p.accent);
    facet(
        &[(0.58, 0.43), (0.78, 0.28), (0.50, 0.94)],
        p.accent.gamma_multiply(0.72),
    );
    theme::paint_stipple(
        &paint,
        egui::Rect::from_min_max(point(0.06, 0.16), point(0.96, 0.89)),
        p.bg.gamma_multiply(0.55),
        5,
    );
    for (lo, hi) in [(0.045, 0.23), (0.81, 0.985)] {
        theme::paint_ascii_texture(
            &paint,
            egui::Rect::from_min_max(point(lo, 0.12), point(hi, 0.96)),
            p.faint,
        );
    }
    paint.rect_stroke(r, 0.0, Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
}

fn load_settings() -> LoadedSettings {
    let path = platform::settings_path();
    match fs::read_to_string(&path) {
        Ok(json) => match decode_settings(&json) {
            Ok(settings) => LoadedSettings {
                settings,
                error: None,
            },
            Err(error) => LoadedSettings {
                settings: Settings::default(),
                error: Some(format!(
                    "Could not parse settings at {}: {error}",
                    path.display()
                )),
            },
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => LoadedSettings {
            settings: Settings::default(),
            error: None,
        },
        Err(error) => LoadedSettings {
            settings: Settings::default(),
            error: Some(format!(
                "Could not read settings at {}: {error}",
                path.display()
            )),
        },
    }
}

fn decode_settings(json: &str) -> Result<Settings, String> {
    let raw = serde_json::from_str::<serde_json::Value>(json).map_err(|error| error.to_string())?;
    let mut settings =
        serde_json::from_value::<Settings>(raw.clone()).map_err(|error| error.to_string())?;
    if raw.get("editor_width").is_none() && raw.get("reader_width").is_none() {
        let width = if settings.readable_width {
            DocumentWidth::Comfortable
        } else {
            DocumentWidth::Full
        };
        settings.editor_width = width;
        settings.reader_width = width;
    }
    Ok(settings)
}

fn default_expanded_folders() -> BTreeSet<String> {
    ["Projects", "Ideas", "Daily", "Templates"]
        .into_iter()
        .map(str::to_owned)
        .collect()
}

fn vault_state_key(root: &Path) -> String {
    fs::canonicalize(root)
        .unwrap_or_else(|_| root.to_owned())
        .to_string_lossy()
        .replace('\\', "/")
}

fn restore_vault_state(
    settings: &mut Settings,
    vault: &Vault,
    state_key: &str,
) -> (
    BTreeSet<String>,
    Vec<OpenTabState>,
    Option<String>,
    Option<usize>,
    ViewMode,
) {
    let is_new = !settings.vault_states.contains_key(state_key);
    let state = settings
        .vault_states
        .entry(state_key.to_owned())
        .or_default();
    if is_new {
        state.expanded_folders = default_expanded_folders();
    }
    state
        .expanded_folders
        .retain(|folder| vault.folders.iter().any(|path| path == folder));
    let mut seen_tabs = BTreeSet::new();
    state
        .open_tabs
        .retain(|tab| vault.notes.contains_key(&tab.path) && seen_tabs.insert(tab.path.clone()));
    state.reader_scroll_lines.retain(|path, line| {
        let Some(note) = vault.note(path) else {
            return false;
        };
        *line = (*line).max(1).min(note.content.lines().count().max(1));
        true
    });
    let saved_focused_note = state.focused_note.clone();
    state.focused_note = state
        .focused_note
        .as_deref()
        .filter(|path| vault.notes.contains_key(*path))
        .map(str::to_owned)
        .or_else(|| vault.note("Welcome.md").map(|note| note.path.clone()))
        .or_else(|| vault.notes.keys().next().cloned());
    if saved_focused_note != state.focused_note {
        state.focused_caret = None;
    }
    if let Some(focused_note) = state.focused_note.as_deref() {
        let mut parent = Path::new(focused_note).parent();
        while let Some(folder_path) = parent {
            if folder_path.as_os_str().is_empty() {
                break;
            }
            let folder = folder_path.to_string_lossy().replace('\\', "/");
            if vault.folders.iter().any(|path| path == &folder) {
                state.expanded_folders.insert(folder);
            }
            parent = folder_path.parent();
        }
    }
    state.focused_caret = state
        .focused_note
        .as_deref()
        .and_then(|path| vault.note(path))
        .and_then(|note| {
            state
                .focused_caret
                .map(|caret| caret.min(note.content.chars().count()))
        });
    if let Some(focused_note) = state.focused_note.as_deref()
        && !state.open_tabs.iter().any(|tab| tab.path == focused_note)
    {
        state.open_tabs.push(OpenTabState {
            path: focused_note.to_owned(),
            pinned: false,
        });
    }
    (
        state.expanded_folders.clone(),
        state.open_tabs.clone(),
        state.focused_note.clone(),
        state.focused_caret,
        state.view_mode,
    )
}

fn tab_modified(path: &str, vault: Option<&Vault>) -> u64 {
    vault.and_then(|v| v.note(path)).map_or(0, |n| n.modified)
}

fn anchor_line(content: &str, anchor: &str) -> Option<usize> {
    let anchor = anchor.trim();
    if let Some(block_id) = anchor.strip_prefix('^') {
        return content.lines().enumerate().find_map(|(index, line)| {
            parse_block_id(line)
                .filter(|id| id == block_id)
                .map(|_| index + 1)
        });
    }
    content.lines().enumerate().find_map(|(index, line)| {
        markdown::parse_heading(line.trim()).and_then(|(_, heading)| {
            heading
                .trim()
                .eq_ignore_ascii_case(anchor)
                .then_some(index + 1)
        })
    })
}

fn target_path_matches(path: &str, title: &str, query: &str) -> bool {
    let query = query.trim();
    if query.is_empty() {
        return true;
    }
    let path_lower = path.to_lowercase();
    let title_lower = title.to_lowercase();
    if !query.contains('/') {
        return path_lower.contains(&query.to_lowercase())
            || title_lower.contains(&query.to_lowercase());
    }
    let parts: Vec<&str> = query.split('/').filter(|part| !part.is_empty()).collect();
    let path_parts: Vec<&str> = path_lower.split('/').collect();
    parts.len() <= path_parts.len()
        && parts
            .iter()
            .enumerate()
            .all(|(index, part)| path_parts[index].starts_with(&part.to_lowercase()))
}

fn paragraph_targets(content: &str, note_path: &str) -> Vec<ParagraphTarget> {
    let lines: Vec<&str> = content.lines().collect();
    let mut targets = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        if !is_plain_paragraph_line(lines[index]) {
            index += 1;
            continue;
        }
        let start = index;
        let mut end = index;
        while end + 1 < lines.len() && is_plain_paragraph_line(lines[end + 1]) {
            end += 1;
        }
        let mut preview_parts: Vec<String> = lines[start..=end]
            .iter()
            .map(|line| line.trim().to_owned())
            .collect();
        let block_id = preview_parts
            .last()
            .and_then(|line| parse_block_id(line))
            .or_else(|| parse_block_id(lines[end]));
        if block_id.is_some()
            && let Some(last) = preview_parts.last_mut()
            && let Some((text, suffix)) = last.rsplit_once(' ')
            && suffix.starts_with('^')
        {
            *last = text.to_owned();
        }
        let mut preview = preview_parts.join(" ");
        if preview.chars().count() > 80 {
            preview = preview.chars().take(77).collect::<String>() + "...";
        }
        targets.push(ParagraphTarget {
            note_path: note_path.to_owned(),
            start_line: start + 1,
            end_line: end + 1,
            preview,
            block_id,
        });
        index = end + 1;
    }
    targets
}

fn is_plain_paragraph_line(line: &str) -> bool {
    let line = line.trim();
    !line.is_empty()
        && markdown::parse_heading(line).is_none()
        && !line.starts_with("```")
        && !line.starts_with("~~~")
        && !line.starts_with('>')
        && !line.starts_with("- ")
        && !line.starts_with("* ")
        && !line.starts_with("+ ")
        && !line.starts_with("- [")
        && !line.starts_with("![")
        && !markdown::is_rule(line)
}

fn parse_block_id(line: &str) -> Option<String> {
    let token = line.split_whitespace().last()?;
    let id = token.strip_prefix('^')?;
    (!id.is_empty()
        && id.chars().all(|character| {
            character.is_ascii_alphanumeric() || character == '-' || character == '_'
        }))
    .then(|| id.to_owned())
}

fn generated_block_id(paragraph: &ParagraphTarget) -> String {
    let seed = format!(
        "{}:{}:{}",
        paragraph.note_path, paragraph.start_line, paragraph.preview
    );
    let digest = blake3::hash(seed.as_bytes()).to_hex();
    format!("ruby-{}", &digest[..12])
}

fn block_id_offset(content: &str, line: usize) -> Option<usize> {
    let (start, end) = line_byte_range(content, line)?;
    let trimmed_len = content[start..end].trim_end().len();
    (trimmed_len > 0).then_some(start + trimmed_len)
}

fn append_block_id(content: &str, line: usize, block_id: &str) -> Option<String> {
    let offset = block_id_offset(content, line)?;
    let mut updated = content.to_owned();
    updated.insert_str(offset, &format!(" ^{block_id}"));
    Some(updated)
}

fn line_byte_range(content: &str, line: usize) -> Option<(usize, usize)> {
    let mut start = 0;
    for (index, segment) in content.split_inclusive('\n').enumerate() {
        let end = start + segment.trim_end_matches('\n').len();
        if index + 1 == line {
            return Some((start, end));
        }
        start += segment.len();
    }
    None
}

fn line_for_caret(content: &str, caret: usize) -> usize {
    content
        .chars()
        .take(caret)
        .filter(|character| *character == '\n')
        .count()
        + 1
}

fn replace_char_range(text: &mut String, range: Range<usize>, replacement: &str) {
    let start = text
        .char_indices()
        .nth(range.start)
        .map_or(text.len(), |(index, _)| index);
    let end = text
        .char_indices()
        .nth(range.end)
        .map_or(text.len(), |(index, _)| index);
    text.replace_range(start..end, replacement);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn document_layout_migrates_legacy_readable_width() {
        let full = decode_settings(r#"{"readable_width":false}"#).unwrap();
        assert_eq!(full.editor_width, DocumentWidth::Full);
        assert_eq!(full.reader_width, DocumentWidth::Full);

        let comfortable = decode_settings(r#"{"readable_width":true}"#).unwrap();
        assert_eq!(comfortable.editor_width, DocumentWidth::Comfortable);
        assert_eq!(comfortable.reader_width, DocumentWidth::Comfortable);

        let explicit = decode_settings(
            r#"{"readable_width":false,"editor_width":"wide","reader_width":"narrow","editor_alignment":"left"}"#,
        )
        .unwrap();
        assert_eq!(explicit.editor_width, DocumentWidth::Wide);
        assert_eq!(explicit.reader_width, DocumentWidth::Narrow);
        assert_eq!(explicit.editor_alignment, DocumentAlignment::Left);
        assert!(
            serde_json::to_value(&explicit)
                .unwrap()
                .get("readable_width")
                .is_none()
        );
    }

    #[test]
    fn invalid_settings_are_reported_instead_of_becoming_defaults() {
        let error = decode_settings(r#"{"theme":"not-a-theme"}"#).unwrap_err();
        assert!(!error.is_empty());
        assert!(decode_settings("not json").is_err());
    }

    #[test]
    fn target_picker_queries_respect_nested_paths() {
        assert!(target_path_matches(
            "Projects/Ruby/Notes.md",
            "Notes",
            "pro"
        ));
        assert!(target_path_matches(
            "Projects/Ruby/Notes.md",
            "Notes",
            "Projects/ru"
        ));
        assert!(target_path_matches(
            "Projects/Ruby/Notes.md",
            "Notes",
            "Projects/"
        ));
        assert!(!target_path_matches(
            "Ideas/Notes.md",
            "Notes",
            "Projects/ru"
        ));
        assert!(target_path_matches("Ideas/Notes.md", "Notes", "notes"));
    }

    #[test]
    fn paragraph_targets_find_and_append_block_ids() {
        let content = "# Heading\n\nFirst paragraph\ncontinued ^existing\n\nSecond paragraph\n";
        let targets = paragraph_targets(content, "Note.md");
        assert_eq!(targets.len(), 2);
        assert_eq!(targets[0].start_line, 3);
        assert_eq!(targets[0].end_line, 4);
        assert_eq!(targets[0].block_id.as_deref(), Some("existing"));
        assert_eq!(targets[1].preview, "Second paragraph");
        let updated = append_block_id(content, targets[1].end_line, "generated").unwrap();
        assert!(updated.contains("Second paragraph ^generated"));
        assert_eq!(anchor_line(&updated, "^generated"), Some(6));
    }

    #[test]
    fn link_picker_preserves_search_focus_and_inserts_keyboard_and_mouse_choices() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("Source.md"), "before café after").unwrap();
        fs::write(
            root.path().join("Target.md"),
            "# Heading\n\nParagraph ^block-id\n\nAnother paragraph",
        )
        .unwrap();
        fs::write(root.path().join("Tangent.md"), "# Another note").unwrap();
        let mut app = RubyApp::from_root(
            root.path().to_owned(),
            Settings {
                auto_save: false,
                ..Settings::default()
            },
        );
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        let p = palette(app.settings.theme, app.settings.ui_scale);
        let frame = |app: &mut RubyApp, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(920.0, 600.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    app.source_editor(ui, &p, None);
                },
            );
            output.textures_delta.clear();
            output
        };
        let key = |key| {
            vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }]
        };
        let pointer = |pos, button, pressed| {
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        };
        let text_position = |output: &egui::FullOutput, label: &str| {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text.contains(label) => {
                        Some(text.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("could not find {label:?} in draw output"))
        };
        let start_picker = |app: &mut RubyApp| {
            let tab = &app.tabs[0];
            app.link_picker = Some(LinkPicker {
                source_path: tab.path.clone(),
                source_revision: blake3::hash(tab.buffer.as_bytes()),
                selection: 7..11,
                label: "café".into(),
                query: String::new(),
                selected_note: None,
                match_index: 0,
                focus_search: true,
            });
        };
        start_picker(&mut app);
        frame(&mut app, vec![]);
        frame(&mut app, vec![egui::Event::Text("Ta".into())]);
        let search_focus = ctx.memory(|memory| memory.focused()).unwrap();
        frame(&mut app, key(Key::ArrowDown));
        assert_eq!(app.link_picker.as_ref().unwrap().match_index, 1);
        assert!(ctx.memory(|memory| memory.has_focus(search_focus)));
        frame(&mut app, vec![egui::Event::Text("rg".into())]);
        assert_eq!(app.link_picker.as_ref().unwrap().query, "Targ");
        frame(&mut app, key(Key::Enter));
        assert_eq!(app.link_picker.as_ref().unwrap().query, "Target.md");
        assert!(ctx.memory(|memory| memory.has_focus(search_focus)));
        frame(&mut app, vec![egui::Event::Text("#Hea".into())]);
        assert_eq!(app.link_picker.as_ref().unwrap().query, "Target.md#Hea");
        frame(&mut app, key(Key::ArrowDown));
        assert_eq!(app.link_picker.as_ref().unwrap().match_index, 1);
        frame(&mut app, key(Key::Enter));
        assert!(app.link_picker.is_none());
        assert_eq!(
            app.tabs[0].buffer,
            "before [[Target.md#Heading|café]] after"
        );
        assert!(!ctx.memory(|memory| memory.has_focus(search_focus)));

        app.tabs[0].buffer = "before café after".into();
        start_picker(&mut app);
        frame(&mut app, vec![]);
        let result = frame(&mut app, vec![egui::Event::Text("Targ".into())]);
        let pos = text_position(&result, "Heading  ·  Target.md");
        frame(&mut app, pointer(pos, egui::PointerButton::Primary, true));
        frame(&mut app, pointer(pos, egui::PointerButton::Primary, false));
        assert_eq!(app.link_picker.as_ref().unwrap().query, "Target.md");
        let result = frame(&mut app, vec![]);
        let pos = text_position(&result, "Link to note");
        frame(&mut app, pointer(pos, egui::PointerButton::Primary, true));
        frame(&mut app, pointer(pos, egui::PointerButton::Primary, false));
        assert!(app.link_picker.is_none());
        assert_eq!(app.tabs[0].buffer, "before [[Target.md|café]] after");

        let result = frame(&mut app, vec![]);
        let pos = text_position(&result, "before");
        frame(&mut app, pointer(pos, egui::PointerButton::Secondary, true));
        frame(
            &mut app,
            pointer(pos, egui::PointerButton::Secondary, false),
        );
        let result = frame(&mut app, vec![]);
        let pos = text_position(&result, "Add link");
        frame(&mut app, pointer(pos, egui::PointerButton::Primary, true));
        frame(&mut app, pointer(pos, egui::PointerButton::Primary, false));
        assert!(app.tabs[0].buffer.contains("[[Target note|Display text]]"));
        assert!(app.link_picker.is_some());

        frame(&mut app, vec![]);
        frame(&mut app, vec![egui::Event::Text("Targ".into())]);
        frame(&mut app, key(Key::Enter));
        frame(
            &mut app,
            vec![egui::Event::Text("#Another paragraph".into())],
        );
        frame(&mut app, key(Key::ArrowDown));
        frame(&mut app, key(Key::Enter));
        assert!(app.link_picker.is_none());
        assert!(!app.tabs[0].buffer.contains("[[Target note|Display text]]"));
        let target = fs::read_to_string(root.path().join("Target.md")).unwrap();
        let id = parse_block_id(target.lines().last().unwrap()).unwrap();
        assert!(app.tabs[0].buffer.contains(&format!("[[Target.md#^{id}]]")));
        app.open_note(&format!("Target.md#^{id}"));
        assert_eq!(app.tabs[app.active_tab].scroll_to_line, Some(5));
    }

    #[test]
    fn opening_reader_link_preserves_view_and_consumes_anchor_jump() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("Source.md"), "[[Target.md#Heading]]").unwrap();
        fs::write(
            root.path().join("Target.md"),
            "# Introduction\n\nText\n\n# Heading\n\nTarget paragraph",
        )
        .unwrap();
        let mut app = RubyApp::from_root(root.path().to_owned(), Settings::default());
        app.main_view = ViewMode::Reading;
        app.open_note("Target.md#Heading");
        assert_eq!(app.main_view, ViewMode::Reading);
        assert_eq!(app.tabs[app.active_tab].scroll_to_line, Some(5));

        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        let jump = app.tabs[app.active_tab].scroll_to_line.take();
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(920.0, 600.0),
                )),
                ..Default::default()
            },
            |ui| {
                app.reading_view(
                    ui,
                    &palette(app.settings.theme, app.settings.ui_scale),
                    jump,
                    false,
                )
            },
        );
        output.textures_delta.clear();
        assert!(matches!(app.main_view, ViewMode::Reading));
        assert_eq!(app.tabs[app.active_tab].scroll_to_line, None);
    }

    #[test]
    fn outline_rows_set_navigation_target() {
        let root = tempfile::tempdir().unwrap();
        let content = "# Introduction\n\nText\n\n## Details\n\nMore text";
        fs::write(root.path().join("Note.md"), content).unwrap();
        let mut app = RubyApp::from_root(root.path().to_owned(), Settings::default());
        app.tabs = vec![Tab::new("Note.md".to_owned(), content.to_owned())];

        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        let frame = |app: &mut RubyApp, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(920.0, 600.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| app.right_panel(ui),
            );
            output.textures_delta.clear();
            output
        };
        let text_position = |output: &egui::FullOutput, label: &str| {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text.contains(label) => {
                        Some(text.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("could not find {label:?} in draw output"))
        };
        let position = text_position(&frame(&mut app, vec![]), "Details");
        let pointer = |pressed| {
            vec![
                egui::Event::PointerMoved(position),
                egui::Event::PointerButton {
                    pos: position,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        };
        frame(&mut app, pointer(true));
        frame(&mut app, pointer(false));
        assert_eq!(app.tabs[app.active_tab].scroll_to_line, Some(5));
    }

    #[test]
    fn reader_scroll_target_can_move_between_outline_sections() {
        let root = tempfile::tempdir().unwrap();
        let content = (1..=36)
            .map(|index| format!("## Section {index}\n\nParagraph {index}"))
            .collect::<Vec<_>>()
            .join("\n\n");
        fs::write(root.path().join("Note.md"), &content).unwrap();
        let mut app = RubyApp::from_root(root.path().to_owned(), Settings::default());
        app.tabs = vec![Tab::new("Note.md".to_owned(), content)];
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        let p = palette(ThemeMode::Dark, 1.0);
        let frame = |app: &mut RubyApp, jump| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(920.0, 600.0),
                    )),
                    ..Default::default()
                },
                |ui| app.reading_view(ui, &p, jump, false),
            );
            output.textures_delta.clear();
            app.reader_scroll_offset
        };
        let bottom = frame(&mut app, Some(105)).unwrap();
        frame(&mut app, None);
        let top = frame(&mut app, Some(1)).unwrap();
        assert!(bottom > 0.0);
        assert!(top < bottom, "bottom={bottom}, top={top}");
    }

    #[test]
    fn review_waits_for_unsaved_human_work() {
        let root = tempfile::tempdir().unwrap();
        let mut app = RubyApp::from_root(root.path().to_owned(), Settings::default());
        let original = app.tabs[0].buffer.clone();
        let revision = blake3::hash(original.as_bytes()).to_hex().to_string();
        let draft = agent::propose(
            root.path(),
            "Welcome.md",
            &revision,
            "Add a heading",
            "# Draft\n".into(),
        )
        .unwrap();
        app.open_review();
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(920.0, 600.0),
            )),
            ..Default::default()
        };
        for _ in 0..2 {
            let mut frame = ctx.run_ui(input.clone(), |ui| app.draw(ui));
            assert!(!frame.shapes.is_empty());
            frame.textures_delta.clear();
        }
        app.tabs[0].buffer = "Human edit".into();
        app.complete_review(review::Action::Apply(draft.id.clone()));
        assert_eq!(app.tabs[0].buffer, "Human edit");
        assert_eq!(
            fs::read_to_string(root.path().join("Welcome.md")).unwrap(),
            original
        );
        assert_eq!(app.proposals.len(), 1);
        app.tabs[0].buffer = original;
        app.complete_review(review::Action::Apply(draft.id));
        assert_eq!(app.tabs[0].buffer, "# Draft\n");
        assert!(!app.tabs[0].dirty());
        assert!(app.proposals.is_empty());
    }

    fn test_root(name: &str) -> PathBuf {
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!("ruby-{name}-{}-{id}", std::process::id()))
    }

    #[test]
    fn view_caches_track_vault_edits_and_active_note() {
        let root = tempfile::tempdir().unwrap();
        let mut app = RubyApp::from_root(root.path().to_owned(), Settings::default());
        let first = app.cached_note_context().unwrap();
        let graph = app.cached_graph().unwrap();
        assert!(Rc::ptr_eq(&first, &app.cached_note_context().unwrap()));
        assert!(Rc::ptr_eq(&graph, &app.cached_graph().unwrap()));

        fs::create_dir_all(root.path().join("Reports/2026")).unwrap();
        fs::write(
            root.path().join("Reports/2026/Draft.md"),
            "# Draft\n[[Welcome]]\n",
        )
        .unwrap();
        app.vault.as_mut().unwrap().refresh().unwrap();
        let updated = app.cached_note_context().unwrap();
        assert!(
            updated
                .backlinks
                .iter()
                .any(|(path, _)| path == "Reports/2026/Draft.md")
        );
        assert!(!Rc::ptr_eq(&graph, &app.cached_graph().unwrap()));

        let vault = app.vault.as_ref().unwrap();
        let collapsed = file_rows(vault, &BTreeSet::new());
        assert!(
            collapsed
                .iter()
                .any(|row| row.path == "Reports" && row.kind == FileRowKind::Folder)
        );
        assert!(!collapsed.iter().any(|row| row.path.ends_with("Draft.md")));
        let expanded = file_rows(
            vault,
            &BTreeSet::from(["Reports".into(), "Reports/2026".into()]),
        );
        assert!(
            expanded
                .iter()
                .any(|row| row.path == "Reports/2026/Draft.md" && row.depth == 2)
        );

        app.open_note("Reports/2026/Draft.md");
        let focused = app.cached_note_context().unwrap();
        assert!(
            focused
                .outgoing
                .iter()
                .any(|(path, _)| path == "Welcome.md")
        );
    }

    #[test]
    fn vault_state_prunes_missing_paths_and_falls_back_to_welcome() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("Keep")).unwrap();
        fs::write(root.path().join("Welcome.md"), "# Welcome").unwrap();
        fs::write(root.path().join("Keep/Note.md"), "# Note").unwrap();
        let vault = Vault::open(root.path().to_owned()).unwrap();
        let key = vault_state_key(root.path());
        let mut settings = Settings::default();
        settings.vault_states.insert(
            key.clone(),
            VaultState {
                expanded_folders: ["Keep", "Missing"].into_iter().map(str::to_owned).collect(),
                open_tabs: vec![
                    OpenTabState {
                        path: "Keep/Note.md".to_owned(),
                        pinned: true,
                    },
                    OpenTabState {
                        path: "Missing.md".to_owned(),
                        pinned: false,
                    },
                ],
                focused_note: Some("Missing.md".to_owned()),
                focused_caret: Some(99),
                reader_scroll_lines: BTreeMap::from([
                    ("Keep/Note.md".to_owned(), 99),
                    ("Missing.md".to_owned(), 12),
                ]),
                view_mode: ViewMode::Reading,
            },
        );

        let (expanded, open_tabs, focused, caret, view_mode) =
            restore_vault_state(&mut settings, &vault, &key);
        assert_eq!(expanded.into_iter().collect::<Vec<_>>(), vec!["Keep"]);
        assert_eq!(focused.as_deref(), Some("Welcome.md"));
        assert_eq!(open_tabs.len(), 2);
        assert!(open_tabs.iter().any(|tab| tab.path == "Welcome.md"));
        assert_eq!(caret, None);
        assert_eq!(view_mode, ViewMode::Reading);
        assert_eq!(
            settings.vault_states[&key].focused_note.as_deref(),
            Some("Welcome.md")
        );
        assert!(
            !settings.vault_states[&key]
                .expanded_folders
                .contains("Missing")
        );
        assert_eq!(
            settings.vault_states[&key]
                .reader_scroll_lines
                .get("Keep/Note.md"),
            Some(&1)
        );
        assert!(
            !settings.vault_states[&key]
                .reader_scroll_lines
                .contains_key("Missing.md")
        );
    }

    #[test]
    fn existing_vault_opens_without_starter_notes() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("Existing.md"), "# Existing vault").unwrap();
        let app = RubyApp::from_root(root.path().to_owned(), Settings::default());
        assert_eq!(app.active_path().as_deref(), Some("Existing.md"));
        assert_eq!(app.vault.as_ref().unwrap().notes.len(), 1);
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    }

    #[test]
    fn file_tree_lists_image_assets_under_folders() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("assets")).unwrap();
        fs::write(
            root.path().join("assets/ruby.png"),
            include_bytes!("../assets/ruby.png"),
        )
        .unwrap();
        let vault = Vault::open_existing(root.path().to_owned()).unwrap();
        let rows = file_rows(&vault, &BTreeSet::from(["assets".to_owned()]));

        assert!(
            rows.iter()
                .any(|row| row.path == "assets" && row.kind == FileRowKind::Folder)
        );
        assert!(rows.iter().any(|row| {
            row.path == "assets/ruby.png" && row.depth == 1 && row.kind == FileRowKind::Image
        }));
    }

    fn shortcut(input: &egui::RawInput, key: Key, shift: bool) -> egui::RawInput {
        let modifiers = egui::Modifiers {
            ctrl: true,
            command: true,
            shift,
            ..Default::default()
        };
        egui::RawInput {
            events: vec![
                egui::Event::ModifiersChanged(modifiers),
                egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                },
            ],
            ..input.clone()
        }
    }

    #[test]
    fn renders_all_primary_workspaces_headlessly() {
        let root = test_root("headless-render");
        let mut app = RubyApp::from_root(root.clone(), Settings::default());
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1440.0, 900.0),
            )),
            ..Default::default()
        };

        let mut source = ctx.run_ui(input.clone(), |ui| app.draw(ui));
        assert!(!source.shapes.is_empty());
        source.textures_delta.clear();

        app.main_view = ViewMode::Reading;
        let mut reading = ctx.run_ui(input.clone(), |ui| app.draw(ui));
        assert!(!reading.shapes.is_empty());
        reading.textures_delta.clear();

        let compact = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(930.0, 620.0),
            )),
            ..input.clone()
        };
        app.settings.theme = ThemeMode::Light;
        let mut split = ctx.run_ui(shortcut(&compact, Key::E, true), |ui| app.draw(ui));
        assert!(matches!(app.main_view, ViewMode::Split));
        assert!(!split.shapes.is_empty());
        split.textures_delta.clear();

        app.settings.theme = ThemeMode::PapayaSlate;
        let mut papaya = ctx.run_ui(input.clone(), |ui| app.draw(ui));
        assert!(!papaya.shapes.is_empty());
        papaya.textures_delta.clear();

        app.settings.theme = ThemeMode::Dark;
        let mut graph = ctx.run_ui(shortcut(&input, Key::G, true), |ui| app.draw(ui));
        assert!(app.show_graph_page);
        assert!(matches!(app.side_view, SideView::Graph));
        assert!(!graph.shapes.is_empty());
        graph.textures_delta.clear();

        let mut palette = ctx.run_ui(shortcut(&compact, Key::P, false), |ui| app.draw(ui));
        assert!(app.command_palette);
        assert!(!palette.shapes.is_empty());
        palette.textures_delta.clear();
        app.command_palette = false;

        app.show_graph_page = false;
        app.settings_open = true;
        let mut settings = ctx.run_ui(input, |ui| app.draw(ui));
        assert!(!settings.shapes.is_empty());
        settings.textures_delta.clear();

        app.settings.ui_scale = 2.0;
        let mut large_settings = ctx.run_ui(compact.clone(), |ui| app.draw(ui));
        assert!(!large_settings.shapes.is_empty());
        large_settings.textures_delta.clear();

        app.settings_open = false;
        app.presenting = true;
        let mut presentation = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1440.0, 900.0),
                )),
                ..Default::default()
            },
            |ui| app.draw(ui),
        );
        assert!(!presentation.shapes.is_empty());
        presentation.textures_delta.clear();

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn titlebar_and_action_pills_render_at_supported_ui_scales() {
        let root = test_root("titlebar-scale");
        let mut app = RubyApp::from_root(root.clone(), Settings::default());
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1440.0, 900.0),
            )),
            ..Default::default()
        };

        for scale in [1.0, 1.4, 2.0] {
            app.settings.ui_scale = scale;
            let mut titlebar = ctx.run_ui(input.clone(), |ui| app.titlebar(ui, 0));
            assert!(!titlebar.shapes.is_empty());
            titlebar.textures_delta.clear();

            let mut central = ctx.run_ui(input.clone(), |ui| app.central_panel(ui, None));
            assert!(!central.shapes.is_empty());
            central.textures_delta.clear();

            let p = palette(app.settings.theme, scale);
            let mut empty_state = ctx.run_ui(input.clone(), |ui| app.no_note_page(ui, &p));
            assert!(!empty_state.shapes.is_empty());
            empty_state.textures_delta.clear();
        }

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn failed_save_preserves_edits_when_closing_or_switching_vaults() {
        let root = test_root("blocked-save");
        let mut app = RubyApp::from_root(root.clone(), Settings::default());
        let original = app.tabs[0].saved.clone();
        app.tabs[0].buffer = "Unsaved edits must survive.".to_owned();
        let blocked_write = root.join(".Welcome.md.ruby-tmp");
        fs::create_dir(&blocked_write).unwrap();

        app.close_tab(0);
        assert_eq!(app.tabs.len(), 1);
        assert!(app.tabs[0].dirty());
        assert!(app.save_error.as_deref().unwrap().contains("Welcome.md"));
        assert_eq!(
            fs::read_to_string(root.join("Welcome.md")).unwrap(),
            original
        );

        app.open_note("Projects/Ruby");
        app.tabs[1].buffer = "Edits to another note can still be saved.".to_owned();
        let next_vault = root.join("other-vault");
        app.open_vault(next_vault.clone());
        assert_eq!(app.vault.as_ref().unwrap().root, root);
        assert!(!next_vault.exists());
        assert_eq!(app.tabs[0].buffer, "Unsaved edits must survive.");
        assert!(app.tabs[0].dirty());
        assert!(!app.tabs[1].dirty());
        assert_eq!(
            fs::read_to_string(root.join("Projects/Ruby.md")).unwrap(),
            app.tabs[1].buffer
        );

        let ctx = egui::Context::default();
        let mut input = egui::RawInput::default();
        input
            .viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .events
            .push(egui::ViewportEvent::Close);
        let canceled = |output: egui::LogicOutput| {
            output
                .viewport_commands
                .get(&egui::ViewportId::ROOT)
                .is_some_and(|commands| commands.contains(&egui::ViewportCommand::CancelClose))
        };
        assert!(canceled(ctx.run_logic(&input, |ctx| assert!(
            !app.handle_close_request(ctx)
        ))));
        assert!(app.tabs[0].dirty());

        fs::remove_dir(blocked_write).unwrap();
        assert!(!canceled(ctx.run_logic(&input, |ctx| assert!(
            app.handle_close_request(ctx)
        ))));
        assert!(!app.tabs[0].dirty());
        assert_eq!(
            fs::read_to_string(root.join("Welcome.md")).unwrap(),
            "Unsaved edits must survive."
        );
        fs::remove_dir_all(root).unwrap();
    }
}

//! **Lottus Files** — 165Hz Big Sur Purple file manager with Tabs, Miller Columns,
//! cancellable async search, and spring-animated **`Lottus QuickLook`** (`lottus-view-core`).
//!
//! Launch directly into a directory:
//! `cargo run -p lottus-files -- C:\Projetos\lottus-os`

#![forbid(unsafe_code)]

mod quicklook;
mod views;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use iced::keyboard::key::Named;
use iced::widget::operation;
use iced::{Element, Event, Size, Subscription, Task, Theme, clipboard, event, keyboard, window};
use lottus_core::{OS_NAME, ThemeMode};
use lottus_files_core::{
    DEFAULT_MAX_MILLER_COLUMNS, DEFAULT_SEARCH_LIMIT, DEFAULT_TEXT_PAGE_BYTES, FavoritePlace,
    FileEntry, FileViewMode, MillerColumn, QuickLookPayload, SearchCancellation, SearchReport,
    SortKey, SortOrder, TabManager, TextPreview, VolumeInfo, copy_entry_async, create_folder_async,
    default_home_dir, delete_permanently_async, detect_favorites, detect_volumes,
    filter_entries_local, load_miller_columns_async, load_quicklook_async,
    load_text_preview_page_async, move_entry_async, open_with_default_app, read_directory_async,
    rename_entry_async, search_recursive_async, trash_entry_async,
};
use lottus_motion::MotionClock;
use lottus_ui_kit::{AnimatedTheme, WallpaperCatalog, WallpaperId};

use crate::quicklook::QuickLookState;

/// Default window size for **`Lottus Files`**.
const DEFAULT_WINDOW_SIZE: Size = Size::new(1260.0, 800.0);

/// Double-click window threshold in milliseconds.
const DOUBLE_CLICK_MS: u64 = 420;

/// Widget ID for focusing the search input on `Ctrl+F`.
pub const SEARCH_INPUT_ID: &str = "lottus_files_search_input";

/// Staged file clipboard operation (`Copy` or `Move`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardMode {
    /// Duplicate source into destination folder.
    Copy,
    /// Relocate source into destination folder.
    Move,
}

/// Inline Big Sur translucent modal dialog for safe file mutations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActiveDialog {
    /// Prompt to create a new subfolder (`Ctrl+Shift+N`).
    NewFolder {
        /// Draft folder name.
        name: String,
    },
    /// Prompt to rename the selected file or folder (`F2`).
    Rename {
        /// Original entry path.
        source: PathBuf,
        /// Draft replacement name.
        new_name: String,
    },
    /// Confirmation prompt before Trash or permanent deletion.
    ConfirmDelete {
        /// Target entry path.
        target: PathBuf,
    },
}

/// Application events for **`Lottus Files`**.
#[derive(Debug, Clone)]
pub enum Message {
    /// 165Hz frame tick (active ONLY while springs or `QuickLook` GIF playback run).
    Tick(Instant),
    /// Global keyboard event stream.
    WindowEvent(Event),
    /// Explicit no-op used to absorb clicks inside modal cards.
    Noop,
    /// Navigate active tab to a directory.
    NavigateTo(PathBuf),
    /// Step backward in active tab history (`Alt+Left`).
    GoBack,
    /// Step forward in active tab history (`Alt+Right`).
    GoForward,
    /// Navigate to parent directory (`Alt+Up`).
    GoUp,
    /// Open a new tab rooted at the current directory (`Ctrl+T`).
    NewTab,
    /// Switch active tab.
    SelectTab(usize),
    /// Close a tab (`Ctrl+W`).
    CloseTab(usize),
    /// Switch between Grid (`Grade`), List (`Lista`), and Miller Columns (`Colunas`).
    SetViewMode(FileViewMode),
    /// Change or flip sort column.
    SetSortKey(SortKey),
    /// Cycle sort key quickly from toolbar.
    CycleSortKey,
    /// Toggle display of hidden dotfiles / Windows hidden attributes (`Ctrl+H`).
    ToggleHidden,
    /// Single- or double-click on an entry in Grid/List/Search.
    ClickEntry(PathBuf),
    /// Click inside a Finder Miller column.
    MillerClick {
        /// Clicked entry path.
        entry_path: PathBuf,
        /// Whether the clicked entry is a directory.
        is_dir: bool,
    },
    /// Open the selected folder or launch file with system default app.
    OpenSelected,
    /// Copy the selected entry's absolute path to clipboard.
    CopySelectedPath,
    /// Async directory listing result.
    DirectoryLoaded {
        /// Monotonic request ID to drop stale responses.
        seq: u64,
        /// Directory that was listed.
        dir: PathBuf,
        /// Sorted entries or error message.
        result: Result<Vec<FileEntry>, String>,
    },
    /// Async Miller Columns chain result.
    MillerLoaded {
        /// Monotonic request ID.
        seq: u64,
        /// Loaded column chain or error message.
        result: Result<Vec<MillerColumn>, String>,
    },
    /// Search input text changed (instant local filter).
    SearchQueryChanged(String),
    /// Trigger cancellable background recursive search.
    TriggerRecursiveSearch,
    /// Cancel in-flight recursive search.
    CancelRecursiveSearch,
    /// Clear search query and return to directory listing.
    ClearSearch,
    /// Completed recursive search report.
    RecursiveSearchFinished {
        /// Monotonic search sequence ID.
        seq: u64,
        /// Completed or cancelled report.
        report: SearchReport,
    },
    /// Open or close `Lottus QuickLook` (`Space`).
    ToggleQuickLook,
    /// Close `Lottus QuickLook` (`Esc`).
    CloseQuickLook,
    /// Async `QuickLook` payload ready.
    QuickLookLoaded {
        /// Target file path.
        path: PathBuf,
        /// Loaded preview payload or error message.
        result: Result<QuickLookPayload, String>,
    },
    /// Load a specific bounded page of a text/code/log file in `QuickLook`.
    QuickLookTextPage(usize),
    /// Completed bounded text page load.
    QuickLookTextPageLoaded(Result<TextPreview, String>),
    /// Toggle play/pause for animated GIF/WebP in `QuickLook`.
    QuickLookTogglePlay,
    /// Step animated GIF/WebP forward one frame.
    QuickLookNextFrame,
    /// Step animated GIF/WebP backward one frame.
    QuickLookPrevFrame,
    /// Launch currently inspected `QuickLook` file externally.
    QuickLookOpenExternal,
    /// Stage selected item for Copy or Move.
    StageClipboard(ClipboardMode),
    /// Execute staged Copy or Move into active directory.
    PasteClipboard,
    /// Open New Folder dialog (`Ctrl+Shift+N`).
    OpenNewFolderDialog,
    /// Open Rename dialog (`F2`).
    OpenRenameDialog,
    /// Open Trash / Delete confirmation dialog.
    OpenDeleteConfirm,
    /// Update active dialog text field.
    DialogInputChanged(String),
    /// Confirm dialog primary action (Create / Rename / Send to Trash).
    ConfirmDialog,
    /// Confirm permanent deletion from Delete dialog.
    ConfirmPermanentDelete,
    /// Close active dialog without changes.
    CancelDialog,
    /// Async file operation finished (refresh directory).
    FileOpFinished {
        /// Status message or error.
        result: Result<String, String>,
    },
    /// Toggle Dark (**Purple Obsidian**) / Light (**Lotus Mist**) at 165Hz.
    ToggleTheme,
}

/// Encapsulates instant local filtering and cancellable background recursive search state.
#[derive(Debug, Default)]
pub struct SearchState {
    /// Current search/filter query text.
    pub query: String,
    /// True while the user is actively typing in the search bar.
    pub focused: bool,
    /// True while an asynchronous recursive search task is running.
    pub is_searching: bool,
    /// Most recent completed recursive search report.
    pub report: Option<SearchReport>,
    cancel_token: Option<SearchCancellation>,
    req_seq: u64,
}

impl SearchState {
    /// Returns `true` when recursive search results or progress should replace folder view.
    pub const fn showing_recursive_results(&self) -> bool {
        self.is_searching || self.report.is_some()
    }

    fn cancel(&mut self) {
        if let Some(token) = self.cancel_token.take() {
            token.cancel();
        }
        self.is_searching = false;
    }

    fn clear(&mut self) {
        self.cancel();
        self.query.clear();
        self.report = None;
        self.focused = false;
    }
}

/// Main state container for **`Lottus Files`**.
pub struct LottusFilesApp {
    /// Open tabs and back/forward history.
    pub tabs: TabManager,
    /// Active layout mode (`Grid`, `List`, `Columns`).
    pub view_mode: FileViewMode,
    /// Active sort key.
    pub sort_key: SortKey,
    /// Active sort order.
    pub sort_order: SortOrder,
    /// Whether hidden files are displayed.
    pub show_hidden: bool,
    /// Detected OS sidebar favorites.
    pub favorites: Vec<FavoritePlace>,
    /// Detected OS storage volumes / drives.
    pub volumes: Vec<VolumeInfo>,
    /// Entries currently loaded for the active tab directory.
    pub entries: Vec<FileEntry>,
    /// Loaded Miller Columns chain (used in `Columns` mode).
    pub miller_columns: Vec<MillerColumn>,
    /// True while an async `tokio::fs` listing is pending.
    pub is_loading_dir: bool,
    /// Local filter and cancellable recursive background search state.
    pub search: SearchState,
    /// Staged copy/move clipboard item.
    pub clipboard: Option<(ClipboardMode, PathBuf)>,
    /// Spring-animated `Lottus QuickLook` modal state.
    pub quicklook: QuickLookState,
    /// Active inline action dialog, if any.
    pub active_dialog: Option<ActiveDialog>,
    /// 165Hz animated Purple Obsidian / Lotus Mist theme.
    pub theme: AnimatedTheme,
    /// Bundled 4K authorial wallpaper catalog.
    pub wallpapers: WallpaperCatalog,
    /// Subtle authorial backdrop wallpaper.
    pub backdrop_wallpaper: WallpaperId,
    /// 165Hz frame budget clock & GPU sleep tracker.
    pub clock: MotionClock,
    /// Bottom status bar notification text.
    pub status_message: String,
    dir_req_seq: u64,
    last_click: Option<(PathBuf, Instant)>,
}

impl LottusFilesApp {
    fn boot() -> (Self, Task<Message>) {
        let cli_dir = std::env::args_os()
            .nth(1)
            .map(PathBuf::from)
            .filter(|p| p.is_dir());
        let initial_dir = cli_dir.unwrap_or_else(default_home_dir);
        Self::boot_at(initial_dir)
    }

    /// Initializes **`Lottus Files`** rooted at `initial_dir` (also used by unit tests).
    pub fn boot_at(initial_dir: PathBuf) -> (Self, Task<Message>) {
        let mut app = Self {
            tabs: TabManager::new(initial_dir),
            view_mode: FileViewMode::Grid,
            sort_key: SortKey::Name,
            sort_order: SortOrder::Ascending,
            show_hidden: false,
            favorites: detect_favorites(),
            volumes: detect_volumes(),
            entries: Vec::new(),
            miller_columns: Vec::new(),
            is_loading_dir: false,
            search: SearchState::default(),
            clipboard: None,
            quicklook: QuickLookState::new(),
            active_dialog: None,
            theme: AnimatedTheme::new(ThemeMode::Dark),
            wallpapers: WallpaperCatalog::bundled(),
            backdrop_wallpaper: WallpaperId::ObsidianLotus,
            clock: MotionClock::target_165hz(),
            status_message: "Pronto • Espaço para QuickLook • Ctrl+F para buscar".to_owned(),
            dir_req_seq: 0,
            last_click: None,
        };

        let load_task = app.reload_active_dir();
        (app, load_task)
    }

    /// Window title reflecting active folder and OS context.
    pub fn title(&self) -> String {
        format!("Lottus Files — {} ({OS_NAME})", self.tabs.active().title())
    }

    /// Active dynamic `iced::Theme` interpolated at 165Hz.
    pub fn theme(&self) -> Theme {
        self.theme.iced_theme()
    }

    /// Returns `true` ONLY while springs or `QuickLook` GIF playback require 165Hz frame ticks.
    pub fn needs_frame_ticks(&self) -> bool {
        self.theme.active_spring_count() > 0
            || self.quicklook.has_active_spring()
            || self.quicklook.is_media_animating()
    }

    /// Subscribes to 165Hz frame ticks strictly on demand so the GPU sleeps in `Idle`.
    pub fn subscription(&self) -> Subscription<Message> {
        let input = event::listen().map(Message::WindowEvent);
        if self.needs_frame_ticks() {
            Subscription::batch([input, window::frames().map(Message::Tick)])
        } else {
            input
        }
    }

    /// Returns filtered entries for the active directory (instant in-folder search).
    pub fn filtered_entries(&self) -> Vec<&FileEntry> {
        filter_entries_local(&self.entries, &self.search.query)
    }

    /// Returns `true` when displaying recursive background search results instead of a folder.
    pub const fn showing_recursive_results(&self) -> bool {
        self.search.showing_recursive_results()
    }

    /// Resolves the currently selected [`FileEntry`] from active entries, search, or Miller columns.
    pub fn selected_entry(&self) -> Option<&FileEntry> {
        let target = self.tabs.active().selected_path.as_deref()?;
        if let Some(found) = self.entries.iter().find(|e| e.path.as_path() == target) {
            return Some(found);
        }
        if let Some(report) = &self.search.report
            && let Some(found) = report.matches.iter().find(|e| e.path.as_path() == target)
        {
            return Some(found);
        }
        for col in &self.miller_columns {
            if let Some(found) = col.entries.iter().find(|e| e.path.as_path() == target) {
                return Some(found);
            }
        }
        None
    }

    /// Processes UI messages cleanly without blocking the 165Hz render thread.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick(now) => self.handle_tick(now),
            Message::WindowEvent(evt) => return self.handle_window_event(&evt),
            Message::Noop => {}
            Message::NavigateTo(dir) => return self.navigate_to(dir),
            Message::GoBack => return self.handle_history_step(true),
            Message::GoForward => return self.handle_history_step(false),
            Message::GoUp => return self.handle_go_up(),
            Message::NewTab => return self.handle_new_tab(),
            Message::SelectTab(idx) => return self.handle_select_tab(idx),
            Message::CloseTab(idx) => return self.handle_close_tab(idx),
            Message::SetViewMode(mode) => return self.set_view_mode(mode),
            Message::SetSortKey(key) => return self.set_sort_key(key),
            Message::CycleSortKey => return self.cycle_sort_key(),
            Message::ToggleHidden => return self.toggle_hidden(),
            Message::ClickEntry(path) => return self.handle_click_entry(path),
            Message::MillerClick { entry_path, is_dir } => {
                return self.handle_miller_click(entry_path, is_dir);
            }
            Message::OpenSelected => return self.open_selected(),
            Message::CopySelectedPath => return self.copy_selected_path(),
            Message::DirectoryLoaded { seq, dir, result } => {
                self.handle_directory_loaded(seq, &dir, result);
            }
            Message::MillerLoaded { seq, result } => {
                if seq == self.dir_req_seq
                    && let Ok(cols) = result
                {
                    self.miller_columns = cols;
                }
            }
            Message::SearchQueryChanged(query) => self.handle_search_changed(query),
            Message::TriggerRecursiveSearch => return self.start_recursive_search(),
            Message::CancelRecursiveSearch => {
                self.search.cancel();
                self.set_status("Busca recursiva cancelada.");
            }
            Message::ClearSearch => {
                self.search.clear();
                self.set_status("Filtro de busca limpo.");
            }
            Message::RecursiveSearchFinished { seq, report } => {
                self.handle_recursive_finished(seq, report);
            }
            Message::ToggleQuickLook => return self.toggle_quicklook(),
            Message::CloseQuickLook => {
                self.quicklook.begin_close();
                self.notify_woke();
            }
            Message::QuickLookLoaded { path, result } => {
                self.quicklook.apply_loaded(&path, result);
                self.notify_woke();
            }
            Message::QuickLookTextPage(page) => return self.load_quicklook_text_page(page),
            Message::QuickLookTextPageLoaded(res) => self.quicklook.apply_text_page(res),
            Message::QuickLookTogglePlay => {
                self.quicklook.toggle_media_play();
                self.notify_woke();
            }
            Message::QuickLookNextFrame => self.quicklook.step_media_frame(true),
            Message::QuickLookPrevFrame => self.quicklook.step_media_frame(false),
            Message::QuickLookOpenExternal => {
                if let Some(path) = self.quicklook.target_path().cloned() {
                    self.launch_external(&path);
                }
            }
            Message::StageClipboard(mode) => self.stage_clipboard(mode),
            Message::PasteClipboard => return self.paste_clipboard(),
            Message::OpenNewFolderDialog => self.open_new_folder_dialog(),
            Message::OpenRenameDialog => self.open_rename_dialog(),
            Message::OpenDeleteConfirm => self.open_delete_confirm(),
            Message::DialogInputChanged(val) => self.update_dialog_input(val),
            Message::ConfirmDialog => return self.confirm_dialog(false),
            Message::ConfirmPermanentDelete => return self.confirm_dialog(true),
            Message::CancelDialog => self.active_dialog = None,
            Message::FileOpFinished { result } => return self.handle_file_op_finished(result),
            Message::ToggleTheme => {
                let next = self.theme.toggle();
                self.status_message =
                    format!("Tema em transição 165Hz -> {}.", next.display_name());
                self.notify_woke();
            }
        }
        Task::none()
    }

    fn handle_history_step(&mut self, back: bool) -> Task<Message> {
        let moved = if back {
            self.tabs.active_mut().go_back()
        } else {
            self.tabs.active_mut().go_forward()
        };
        if moved {
            self.search.clear();
            return self.reload_active_dir();
        }
        Task::none()
    }

    fn handle_go_up(&mut self) -> Task<Message> {
        if self.tabs.active_mut().go_up() {
            self.search.clear();
            return self.reload_active_dir();
        }
        Task::none()
    }

    fn handle_new_tab(&mut self) -> Task<Message> {
        let dir = self.tabs.active().current_dir.clone();
        self.tabs.open_tab(dir);
        self.search.clear();
        self.set_status("Nova aba aberta.");
        self.reload_active_dir()
    }

    fn handle_select_tab(&mut self, idx: usize) -> Task<Message> {
        if self.tabs.select_tab(idx) {
            self.search.clear();
            return self.reload_active_dir();
        }
        Task::none()
    }

    fn handle_close_tab(&mut self, idx: usize) -> Task<Message> {
        if self.tabs.close_tab(idx) {
            self.search.clear();
            return self.reload_active_dir();
        }
        Task::none()
    }

    fn cycle_sort_key(&mut self) -> Task<Message> {
        let next = match self.sort_key {
            SortKey::Name => SortKey::Size,
            SortKey::Size => SortKey::Modified,
            SortKey::Modified => SortKey::Kind,
            SortKey::Kind => SortKey::Name,
        };
        self.set_sort_key(next)
    }

    fn toggle_hidden(&mut self) -> Task<Message> {
        self.show_hidden = !self.show_hidden;
        self.set_status(if self.show_hidden {
            "Arquivos ocultos visíveis."
        } else {
            "Arquivos ocultos ocultados."
        });
        self.reload_active_dir()
    }

    fn handle_search_changed(&mut self, query: String) {
        self.search.query = query;
        self.search.focused = true;
        if self.search.query.trim().is_empty() {
            self.search.cancel();
            self.search.report = None;
        }
    }

    fn handle_recursive_finished(&mut self, seq: u64, report: SearchReport) {
        if seq == self.search.req_seq {
            self.search.is_searching = false;
            self.search.cancel_token = None;
            if !report.cancelled {
                self.status_message = format!(
                    "Busca concluída: {} correspondência(s).",
                    report.matches.len()
                );
                self.search.report = Some(report);
            }
        }
    }

    fn open_new_folder_dialog(&mut self) {
        self.search.focused = false;
        self.active_dialog = Some(ActiveDialog::NewFolder {
            name: String::new(),
        });
    }

    fn open_delete_confirm(&mut self) {
        if let Some(target) = self.tabs.active().selected_path.clone() {
            self.search.focused = false;
            self.active_dialog = Some(ActiveDialog::ConfirmDelete { target });
        }
    }

    /// Renders **`Lottus Files`** via [`views::view_app`].
    pub fn view(&self) -> Element<'_, Message> {
        views::view_app(self)
    }

    fn set_status(&mut self, msg: &str) {
        msg.clone_into(&mut self.status_message);
    }

    fn handle_tick(&mut self, now: Instant) {
        let dt = self.clock.begin_frame(now);
        self.theme.step(dt);
        self.quicklook.step(dt);
        self.clock.end_frame(self.active_tick_units());
    }

    fn active_tick_units(&self) -> usize {
        self.theme.active_spring_count()
            + usize::from(self.quicklook.has_active_spring())
            + usize::from(self.quicklook.is_media_animating())
    }

    fn notify_woke(&mut self) {
        self.clock.notify_woke(self.active_tick_units());
    }

    fn handle_window_event(&mut self, evt: &Event) -> Task<Message> {
        if let Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = evt {
            return self.handle_key_pressed(key, *modifiers);
        }
        Task::none()
    }

    fn handle_key_pressed(
        &mut self,
        key: &keyboard::Key,
        modifiers: keyboard::Modifiers,
    ) -> Task<Message> {
        // Dialog active: only Escape closes (input text stays untouched).
        if self.active_dialog.is_some() {
            if matches!(key, keyboard::Key::Named(Named::Escape)) {
                self.active_dialog = None;
            }
            return Task::none();
        }

        // QuickLook open: Space / Esc close cleanly; arrows step animated GIF frames.
        if self.quicklook.is_open() {
            return match key {
                keyboard::Key::Named(Named::Space | Named::Escape) => {
                    self.update(Message::CloseQuickLook)
                }
                keyboard::Key::Named(Named::ArrowRight) => self.update(Message::QuickLookNextFrame),
                keyboard::Key::Named(Named::ArrowLeft) => self.update(Message::QuickLookPrevFrame),
                _ => Task::none(),
            };
        }

        if matches!(key, keyboard::Key::Named(Named::Escape)) {
            self.search.focused = false;
            if self.showing_recursive_results() || !self.search.query.is_empty() {
                return self.update(Message::ClearSearch);
            }
            return Task::none();
        }

        // Ctrl shortcuts work anywhere.
        if modifiers.control()
            && let keyboard::Key::Character(ch) = key
        {
            return match ch.as_str() {
                "t" | "T" => self.update(Message::NewTab),
                "w" | "W" => self.update(Message::CloseTab(self.tabs.active_index())),
                "f" | "F" => {
                    self.search.focused = true;
                    operation::focus(SEARCH_INPUT_ID)
                }
                "h" | "H" => self.update(Message::ToggleHidden),
                "n" | "N" if modifiers.shift() => self.update(Message::OpenNewFolderDialog),
                _ => Task::none(),
            };
        }

        // Alt navigation shortcuts.
        if modifiers.alt() {
            return match key {
                keyboard::Key::Named(Named::ArrowLeft) => self.update(Message::GoBack),
                keyboard::Key::Named(Named::ArrowRight) => self.update(Message::GoForward),
                keyboard::Key::Named(Named::ArrowUp) => self.update(Message::GoUp),
                _ => Task::none(),
            };
        }

        // Do not intercept typing keys while user is editing the search bar.
        if self.search.focused {
            return Task::none();
        }

        match key {
            keyboard::Key::Named(Named::Space) => self.update(Message::ToggleQuickLook),
            keyboard::Key::Named(Named::F2) => self.update(Message::OpenRenameDialog),
            keyboard::Key::Named(Named::Enter) => self.update(Message::OpenSelected),
            keyboard::Key::Named(Named::ArrowDown | Named::ArrowRight) => {
                self.move_selection(1);
                Task::none()
            }
            keyboard::Key::Named(Named::ArrowUp | Named::ArrowLeft) => {
                self.move_selection(-1);
                Task::none()
            }
            _ => Task::none(),
        }
    }

    fn move_selection(&mut self, delta: isize) {
        let paths: Vec<PathBuf> = self
            .filtered_entries()
            .into_iter()
            .map(|e| e.path.clone())
            .collect();
        if paths.is_empty() {
            return;
        }
        let current_idx = self
            .tabs
            .active()
            .selected_path
            .as_ref()
            .and_then(|sel| paths.iter().position(|p| p == sel));

        let next_idx = match current_idx {
            Some(idx) => {
                let len = paths.len();
                if delta >= 0 {
                    (idx + 1).min(len - 1)
                } else {
                    idx.saturating_sub(1)
                }
            }
            None => 0,
        };
        self.tabs.active_mut().selected_path = Some(paths[next_idx].clone());
    }

    fn navigate_to(&mut self, dir: PathBuf) -> Task<Message> {
        self.search.clear();
        self.tabs.active_mut().navigate_to(dir);
        self.reload_active_dir()
    }

    fn set_view_mode(&mut self, mode: FileViewMode) -> Task<Message> {
        self.search.focused = false;
        self.view_mode = mode;
        self.status_message = format!("Modo de visualização: {}.", mode.label());
        if mode == FileViewMode::Columns {
            return self.reload_miller_columns();
        }
        Task::none()
    }

    fn set_sort_key(&mut self, key: SortKey) -> Task<Message> {
        if self.sort_key == key {
            self.sort_order = self.sort_order.toggle();
        } else {
            self.sort_key = key;
            self.sort_order = SortOrder::Ascending;
        }
        self.reload_active_dir()
    }

    fn handle_click_entry(&mut self, path: PathBuf) -> Task<Message> {
        self.search.focused = false;
        let now = Instant::now();
        let is_double = self.last_click.as_ref().is_some_and(|(prev, ts)| {
            prev == &path && now.duration_since(*ts) <= Duration::from_millis(DOUBLE_CLICK_MS)
        });
        self.last_click = Some((path.clone(), now));
        self.tabs.active_mut().selected_path = Some(path);

        if is_double {
            self.last_click = None;
            return self.open_selected();
        }
        Task::none()
    }

    fn handle_miller_click(&mut self, entry_path: PathBuf, is_dir: bool) -> Task<Message> {
        self.search.focused = false;
        if is_dir {
            self.tabs.active_mut().navigate_to(entry_path);
            return self.reload_active_dir();
        }
        if let Some(parent) = entry_path.parent().map(PathBuf::from)
            && parent != self.tabs.active().current_dir
        {
            self.tabs.active_mut().navigate_to(parent);
            self.tabs.active_mut().selected_path = Some(entry_path);
            return self.reload_active_dir();
        }
        self.tabs.active_mut().selected_path = Some(entry_path.clone());
        if let Some(last_col) = self.miller_columns.last_mut() {
            last_col.active_child = Some(entry_path);
        }
        Task::none()
    }

    fn open_selected(&mut self) -> Task<Message> {
        let Some(entry) = self.selected_entry().cloned() else {
            return Task::none();
        };
        if entry.is_dir() {
            return self.navigate_to(entry.path);
        }
        self.launch_external(&entry.path);
        Task::none()
    }

    fn launch_external(&mut self, path: &Path) {
        match open_with_default_app(path) {
            Ok(()) => {
                self.status_message = format!("Abrindo com aplicativo padrão: {}", path.display());
            }
            Err(err) => {
                self.status_message = format!("Falha ao abrir arquivo: {err}");
            }
        }
    }

    fn copy_selected_path(&mut self) -> Task<Message> {
        let Some(path) = self.tabs.active().selected_path.as_ref() else {
            return Task::none();
        };
        let path_str = path.to_string_lossy().into_owned();
        self.status_message = format!("Caminho copiado: {path_str}");
        clipboard::write(path_str)
    }

    fn reload_active_dir(&mut self) -> Task<Message> {
        self.dir_req_seq += 1;
        let seq = self.dir_req_seq;
        let dir = self.tabs.active().current_dir.clone();
        let include_hidden = self.show_hidden;
        let sort_key = self.sort_key;
        let sort_order = self.sort_order;
        self.is_loading_dir = true;

        let dir_for_msg = dir.clone();
        let list_task = Task::perform(
            async move {
                read_directory_async(dir, include_hidden, sort_key, sort_order)
                    .await
                    .map_err(|err| err.to_string())
            },
            move |result| Message::DirectoryLoaded {
                seq,
                dir: dir_for_msg,
                result,
            },
        );

        if self.view_mode == FileViewMode::Columns {
            Task::batch([list_task, self.reload_miller_columns_with_seq(seq)])
        } else {
            list_task
        }
    }

    fn reload_miller_columns(&mut self) -> Task<Message> {
        self.dir_req_seq += 1;
        self.reload_miller_columns_with_seq(self.dir_req_seq)
    }

    fn reload_miller_columns_with_seq(&self, seq: u64) -> Task<Message> {
        let dir = self.tabs.active().current_dir.clone();
        let sel = self.tabs.active().selected_path.clone();
        let include_hidden = self.show_hidden;
        let sort_key = self.sort_key;
        let sort_order = self.sort_order;

        Task::perform(
            async move {
                load_miller_columns_async(
                    dir,
                    sel,
                    include_hidden,
                    sort_key,
                    sort_order,
                    DEFAULT_MAX_MILLER_COLUMNS,
                )
                .await
                .map_err(|err| err.to_string())
            },
            move |result| Message::MillerLoaded { seq, result },
        )
    }

    fn handle_directory_loaded(
        &mut self,
        seq: u64,
        dir: &Path,
        result: Result<Vec<FileEntry>, String>,
    ) {
        if seq != self.dir_req_seq {
            return;
        }
        self.is_loading_dir = false;
        match result {
            Ok(entries) => {
                self.entries = entries;
                self.status_message =
                    format!("{} • {} item(ns)", dir.display(), self.entries.len());
            }
            Err(err) => {
                self.entries.clear();
                self.status_message = format!("Erro ao abrir pasta: {err}");
            }
        }
    }

    fn start_recursive_search(&mut self) -> Task<Message> {
        let query = self.search.query.trim().to_owned();
        if query.is_empty() {
            self.search.clear();
            return Task::none();
        }
        self.search.cancel();
        self.search.req_seq += 1;
        let seq = self.search.req_seq;
        let token = SearchCancellation::new();
        self.search.cancel_token = Some(token.clone());
        self.search.is_searching = true;
        self.search.report = None;
        self.status_message = format!("Buscando recursivamente por \"{query}\"...");

        let root = self.tabs.active().current_dir.clone();
        let include_hidden = self.show_hidden;

        Task::perform(
            async move {
                search_recursive_async(root, query, include_hidden, DEFAULT_SEARCH_LIMIT, token)
                    .await
            },
            move |report| Message::RecursiveSearchFinished { seq, report },
        )
    }

    fn toggle_quicklook(&mut self) -> Task<Message> {
        if self.quicklook.is_open() {
            self.quicklook.begin_close();
            self.notify_woke();
            return Task::none();
        }

        let Some(target) = self.tabs.active().selected_path.clone() else {
            self.set_status("Selecione um arquivo ou pasta e aperte Espaço para QuickLook.");
            return Task::none();
        };

        self.quicklook.begin_open(target.clone());
        self.notify_woke();
        let target_for_msg = target.clone();
        Task::perform(
            async move {
                load_quicklook_async(target)
                    .await
                    .map_err(|err| err.to_string())
            },
            move |result| Message::QuickLookLoaded {
                path: target_for_msg,
                result,
            },
        )
    }

    fn load_quicklook_text_page(&self, page: usize) -> Task<Message> {
        let Some((path, _, total_pages)) = self.quicklook.text_page_info() else {
            return Task::none();
        };
        if page >= total_pages {
            return Task::none();
        }
        Task::perform(
            async move {
                load_text_preview_page_async(&path, page, DEFAULT_TEXT_PAGE_BYTES)
                    .await
                    .map_err(|err| err.to_string())
            },
            Message::QuickLookTextPageLoaded,
        )
    }

    fn stage_clipboard(&mut self, mode: ClipboardMode) {
        let Some(path) = self.tabs.active().selected_path.clone() else {
            return;
        };
        let label = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        self.clipboard = Some((mode, path));
        self.status_message = match mode {
            ClipboardMode::Copy => format!("Pronto para copiar \"{label}\"."),
            ClipboardMode::Move => format!("Pronto para mover \"{label}\"."),
        };
    }

    fn paste_clipboard(&mut self) -> Task<Message> {
        let Some((mode, source)) = self.clipboard.clone() else {
            return Task::none();
        };
        let target_dir = self.tabs.active().current_dir.clone();
        if mode == ClipboardMode::Move {
            self.clipboard = None;
        }
        Task::perform(
            async move {
                match mode {
                    ClipboardMode::Copy => copy_entry_async(&source, &target_dir)
                        .await
                        .map(|dst| format!("Copiado para {}", dst.display()))
                        .map_err(|err| err.to_string()),
                    ClipboardMode::Move => move_entry_async(&source, &target_dir)
                        .await
                        .map(|dst| format!("Movido para {}", dst.display()))
                        .map_err(|err| err.to_string()),
                }
            },
            |result| Message::FileOpFinished { result },
        )
    }

    fn open_rename_dialog(&mut self) {
        let Some(source) = self.tabs.active().selected_path.clone() else {
            return;
        };
        let current_name = source
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        self.search.focused = false;
        self.active_dialog = Some(ActiveDialog::Rename {
            source,
            new_name: current_name,
        });
    }

    fn update_dialog_input(&mut self, val: String) {
        match self.active_dialog.as_mut() {
            Some(ActiveDialog::NewFolder { name }) => *name = val,
            Some(ActiveDialog::Rename { new_name, .. }) => *new_name = val,
            _ => {}
        }
    }

    fn confirm_dialog(&mut self, permanent_delete: bool) -> Task<Message> {
        let Some(dialog) = self.active_dialog.take() else {
            return Task::none();
        };

        match dialog {
            ActiveDialog::NewFolder { name } => {
                let parent = self.tabs.active().current_dir.clone();
                Task::perform(
                    async move {
                        create_folder_async(&parent, &name)
                            .await
                            .map(|created| format!("Pasta criada: {}", created.display()))
                            .map_err(|err| err.to_string())
                    },
                    |result| Message::FileOpFinished { result },
                )
            }
            ActiveDialog::Rename { source, new_name } => Task::perform(
                async move {
                    rename_entry_async(&source, &new_name)
                        .await
                        .map(|dst| format!("Renomeado para {}", dst.display()))
                        .map_err(|err| err.to_string())
                },
                |result| Message::FileOpFinished { result },
            ),
            ActiveDialog::ConfirmDelete { target } => Task::perform(
                async move {
                    if permanent_delete {
                        delete_permanently_async(&target)
                            .await
                            .map(|()| format!("Excluído permanentemente: {}", target.display()))
                            .map_err(|err| err.to_string())
                    } else {
                        let label = target.display().to_string();
                        trash_entry_async(target)
                            .await
                            .map(|()| format!("Enviado para a Lixeira: {label}"))
                            .map_err(|err| err.to_string())
                    }
                },
                |result| Message::FileOpFinished { result },
            ),
        }
    }

    fn handle_file_op_finished(&mut self, result: Result<String, String>) -> Task<Message> {
        match result {
            Ok(msg) => {
                self.status_message = msg;
                self.tabs.active_mut().selected_path = None;
                self.reload_active_dir()
            }
            Err(err) => {
                self.status_message = format!("Operação não concluída: {err}");
                Task::none()
            }
        }
    }
}

fn main() -> iced::Result {
    iced::application(
        LottusFilesApp::boot,
        LottusFilesApp::update,
        LottusFilesApp::view,
    )
    .title(LottusFilesApp::title)
    .theme(LottusFilesApp::theme)
    .subscription(LottusFilesApp::subscription)
    .window_size(DEFAULT_WINDOW_SIZE)
    .centered()
    .antialiasing(true)
    .run()
}

#[cfg(test)]
mod tests {
    use lottus_core::FRAME_BUDGET_165HZ;
    use lottus_files_core::{EntryKind, PreviewKind};

    use super::*;

    fn synthetic_entry(name: &str, kind: EntryKind) -> FileEntry {
        let path = PathBuf::from(r"C:\virtual").join(name);
        FileEntry {
            path,
            name: name.to_owned(),
            kind,
            size_bytes: 128,
            modified: None,
            created: None,
            is_hidden: false,
            extension: None,
            preview_kind: if matches!(kind, EntryKind::Directory) {
                PreviewKind::Folder
            } else {
                PreviewKind::TextCode
            },
        }
    }

    #[test]
    fn files_app_manages_tabs_view_modes_quicklook_and_gpu_idle_sleep() {
        let (mut app, _task) = LottusFilesApp::boot_at(PathBuf::from(r"C:\virtual"));

        // Boots in Grid mode with 0 active springs (GPU Idle).
        assert_eq!(app.view_mode, FileViewMode::Grid);
        assert_eq!(app.tabs.tabs().len(), 1);
        assert!(!app.needs_frame_ticks());

        // Switch through all 3 Big Sur view modes: Grid -> List -> Columns.
        let _ = app.update(Message::SetViewMode(FileViewMode::List));
        assert_eq!(app.view_mode, FileViewMode::List);
        let _ = app.update(Message::SetViewMode(FileViewMode::Columns));
        assert_eq!(app.view_mode, FileViewMode::Columns);
        let _ = app.update(Message::SetViewMode(FileViewMode::Grid));
        assert_eq!(app.view_mode, FileViewMode::Grid);

        // Open, switch, and close tabs (Ctrl+T / Ctrl+W behavior).
        let _ = app.update(Message::NewTab);
        assert_eq!(app.tabs.tabs().len(), 2);
        assert_eq!(app.tabs.active_index(), 1);
        let _ = app.update(Message::SelectTab(0));
        assert_eq!(app.tabs.active_index(), 0);
        let _ = app.update(Message::CloseTab(1));
        assert_eq!(app.tabs.tabs().len(), 1);

        // Populate a synthetic file, select it, and open QuickLook with Space.
        let sample = synthetic_entry("notes.md", EntryKind::File);
        let sample_path = sample.path.clone();
        app.entries = vec![sample.clone()];
        app.tabs.active_mut().selected_path = Some(sample_path.clone());

        let _ = app.update(Message::ToggleQuickLook);
        assert!(app.quicklook.is_open());
        assert!(app.quicklook.is_visible());
        assert!(app.needs_frame_ticks());

        // Deliver a QuickLook payload and settle the open spring at 165Hz.
        let _ = app.update(Message::QuickLookLoaded {
            path: sample_path,
            result: Ok(QuickLookPayload::MetadataOnly(sample)),
        });

        let mut now = Instant::now();
        for _ in 0..600 {
            if !app.needs_frame_ticks() {
                break;
            }
            now += FRAME_BUDGET_165HZ;
            let _ = app.update(Message::Tick(now));
        }
        // Static QuickLook settled -> GPU returns completely to Idle!
        assert!(app.quicklook.is_open());
        assert!(!app.needs_frame_ticks());

        // Close QuickLook -> wakes spring -> settles back to Idle and unmounts overlay.
        let _ = app.update(Message::CloseQuickLook);
        assert!(!app.quicklook.is_open());
        assert!(app.needs_frame_ticks());

        for _ in 0..600 {
            if !app.needs_frame_ticks() {
                break;
            }
            now += FRAME_BUDGET_165HZ;
            let _ = app.update(Message::Tick(now));
        }
        assert!(!app.quicklook.is_visible());
        assert!(!app.needs_frame_ticks());

        // Theme switch wakes 165Hz springs cleanly.
        let _ = app.update(Message::ToggleTheme);
        assert_eq!(app.theme.mode(), ThemeMode::Light);
        assert!(app.needs_frame_ticks());
    }

    #[test]
    fn quicklook_animated_gif_runs_ticks_until_paused_or_closed_and_dialogs_work() {
        use lottus_view_core::{decode_bytes_sync, generate_demo_animated_gif_bytes};

        let (mut app, _task) = LottusFilesApp::boot_at(PathBuf::from(r"C:\virtual"));
        let gif_entry = synthetic_entry("lotus_spin.gif", EntryKind::File);
        let gif_path = gif_entry.path.clone();
        app.entries = vec![
            gif_entry.clone(),
            synthetic_entry("cargo.toml", EntryKind::File),
        ];

        // Instant local search filter narrows entries immediately.
        let _ = app.update(Message::SearchQueryChanged("lotus".to_owned()));
        assert_eq!(app.filtered_entries().len(), 1);
        let _ = app.update(Message::ClearSearch);
        assert_eq!(app.filtered_entries().len(), 2);

        // Open QuickLook on animated GIF decoded by lottus-view-core.
        app.tabs.active_mut().selected_path = Some(gif_path.clone());
        let _ = app.update(Message::ToggleQuickLook);

        let gif_bytes = generate_demo_animated_gif_bytes().expect("demo gif");
        let media = decode_bytes_sync(&gif_bytes, "lotus_spin.gif", Some(gif_path.clone()))
            .expect("decode demo gif");
        let _ = app.update(Message::QuickLookLoaded {
            path: gif_path,
            result: Ok(QuickLookPayload::Media {
                entry: gif_entry,
                media: std::sync::Arc::new(media),
            }),
        });

        // Even after the open spring settles, animated GIF playback keeps 165Hz ticks active.
        let mut now = Instant::now();
        for _ in 0..300 {
            now += FRAME_BUDGET_165HZ;
            let _ = app.update(Message::Tick(now));
        }
        assert!(app.quicklook.is_media_animating());
        assert!(app.needs_frame_ticks());

        // Pausing the GIF returns GPU immediately to Idle (since open spring already settled).
        let _ = app.update(Message::QuickLookTogglePlay);
        assert!(!app.quicklook.is_media_animating());
        assert!(!app.needs_frame_ticks());

        // Closing QuickLook, staging clipboard, and opening Rename/NewFolder dialogs.
        let _ = app.update(Message::CloseQuickLook);
        let _ = app.update(Message::StageClipboard(ClipboardMode::Copy));
        assert!(app.clipboard.is_some());
        let _ = app.update(Message::OpenNewFolderDialog);
        assert!(matches!(
            app.active_dialog,
            Some(ActiveDialog::NewFolder { .. })
        ));
        let _ = app.update(Message::CancelDialog);
        assert!(app.active_dialog.is_none());
    }
}

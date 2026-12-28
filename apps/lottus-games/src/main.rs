//! **`LottusGame Center`** — 165Hz Big Sur Purple unified game library with `SteamGridDB` covers,
//! per-game `Proton-CachyOS`/`GE-Proton`/`DXVK-gplasync`/`vkd3d-proton`/`lsfg-vk`/`OptiScaler`
//! profiles, `.exe` import, and **Modo Seguro Online** anti-cheat protection.
//!
//! Run natively on Windows: `cargo run -p lottus-games`

#![forbid(unsafe_code)]

mod detail_view;
mod views;

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

use iced::{Element, Event, Size, Subscription, Task, Theme, clipboard, event, window};
use lottus_core::{OS_NAME, ThemeMode};
use lottus_games_core::{
    CachedGameArtwork, GameEntry, GameLauncherBackend, GamePlatform, GameRuntime, GamesDatabase,
    GamingStackReport, LaunchMode, LaunchReport, SteamGridDbClient, SyncBackend,
    default_game_launcher, launch_game_async, probe_gaming_stack,
};
use lottus_motion::{MotionClock, RestThresholds, Spring, SpringConfig};
use lottus_ui_kit::{AnimatedTheme, WallpaperCatalog, WallpaperId};

const DEFAULT_WINDOW_SIZE: Size = Size::new(1260.0, 820.0);

/// Active sidebar section inside **`LottusGame Center`**.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GamesSection {
    /// Complete unified library.
    #[default]
    All,
    /// Pinned favorite games.
    Favorites,
    /// Most recently played titles.
    Recent,
    /// Filtered by a single storefront/origin.
    Platform(GamePlatform),
    /// `SteamGridDB` API v2 personal key configuration panel.
    SteamGridDbSettings,
}

impl GamesSection {
    /// Localized Portuguese title displayed at the top of the grid.
    pub fn title(self) -> String {
        match self {
            Self::All => "Todos os Jogos".to_owned(),
            Self::Favorites => "Jogos Favoritos".to_owned(),
            Self::Recent => "Jogados Recentemente".to_owned(),
            Self::Platform(p) => format!("Plataforma: {}", p.label()),
            Self::SteamGridDbSettings => "Configurações SteamGridDB".to_owned(),
        }
    }
}

/// Identifies a boolean toggle inside the per-game profile editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileToggle {
    /// `DXVK-gplasync` toggle.
    DxvkGplasync,
    /// `vkd3d-proton` toggle.
    Vkd3dProton,
    /// Wayland HDR toggle (`ENABLE_HDR_WSI`).
    HdrWayland,
    /// `LottusFPS` overlay toggle.
    LottusFpsOverlay,
    /// `lsfg-vk` frame generation toggle.
    LsfgVk,
    /// `dlssg-open` frame generation toggle.
    DlssgOpen,
    /// `OptiScaler` upscaler bridge toggle.
    OptiScaler,
    /// **Modo Seguro Online** anti-cheat guardrail toggle.
    OnlineSafeMode,
}

/// Application events for **`LottusGame Center`**.
#[derive(Debug, Clone)]
pub enum Message {
    /// 165Hz spring frame tick (subscribed ONLY while springs are moving).
    Tick(Instant),
    /// Global window events (drag-and-drop `.exe` directly onto the window).
    WindowEvent(Event),
    /// Library loaded or refreshed from SQLite.
    LibraryLoaded(Result<Vec<GameEntry>, String>),
    /// Stored `SteamGridDB` API key loaded from SQLite settings.
    SgdbKeyLoaded(Result<String, String>),
    /// Switch sidebar section.
    SelectSection(GamesSection),
    /// Search bar text changed.
    SearchQueryChanged(String),
    /// Toggle quick filter for **Modo Seguro Online** titles.
    ToggleOnlineSafeFilter,
    /// Seed optional demo showcase games into SQLite.
    SeedDemoGames,
    /// Open native `rfd` file picker to import a `.exe` executable.
    OpenAddExeDialog,
    /// Import a chosen or dropped `.exe` path into SQLite.
    ImportExePath(Option<PathBuf>),
    /// Newly imported `.exe` game saved in SQLite.
    ExeImported(Result<GameEntry, String>),
    /// Hover entered/exited on a cover card (triggers 165Hz spring elevation).
    CardHoverChanged(String, bool),
    /// Open the Game Details & Profile Editor screen.
    OpenGameDetails(String),
    /// Return to the cover grid.
    CloseGameDetails,
    /// Toggle Favorite star on a game.
    ToggleFavorite(String),
    /// Delete a game from SQLite library.
    DeleteGame(String),
    /// Change selected runtime (`Proton-CachyOS`, `GE-Proton`, `Nativo Linux`, `Windows Direto`).
    SetRuntime(GameRuntime),
    /// Change Wine/Proton kernel sync primitive (`NTSYNC` / `Fsync` / `Esync`).
    SetSyncBackend(SyncBackend),
    /// Toggle a profile boolean flag (enforcing Online Safe Mode immediately).
    ToggleProfileFlag(ProfileToggle, bool),
    /// Update custom CLI arguments string.
    CustomArgsChanged(String),
    /// Copy generated `umu-launcher` command to clipboard.
    CopyLaunchCommand(String),
    /// Launch or simulate launching the selected game.
    LaunchGame(LaunchMode),
    /// Async launch or dry-run finished.
    LaunchFinished(Result<LaunchReport, String>),
    /// Fetch grids/heroes/logos from `SteamGridDB` API v2 for `game_id`.
    FetchSteamGridDbArtwork(String),
    /// Completed `SteamGridDB` artwork download.
    ArtworkFetched {
        /// Target game ID.
        game_id: String,
        /// Downloaded artwork paths or error message.
        result: Result<CachedGameArtwork, String>,
    },
    /// Open native `rfd` image picker to assign a local cover image.
    PickLocalCover(String),
    /// Local cover image selected by user.
    LocalCoverPicked {
        /// Target game ID.
        game_id: String,
        /// Selected cover path, if not cancelled.
        path: Option<PathBuf>,
    },
    /// Edit `SteamGridDB` API key draft field.
    SgdbKeyInputChanged(String),
    /// Save `SteamGridDB` API key to local SQLite settings.
    SaveSgdbKey,
    /// Async persistence acknowledgment.
    PersistFinished(Result<String, String>),
    /// Toggle Dark (**Purple Obsidian**) / Light (**Lotus Mist**) at 165Hz.
    ToggleTheme,
    /// Re-run the asynchronous Linux Gaming Stack preflight probe.
    RefreshGamingStack,
    /// Updated Gaming Stack diagnostic report completed off the UI thread.
    GamingStackLoaded(GamingStackReport),
}

/// Main state container for **`LottusGame Center`**.
pub struct LottusGamesApp {
    /// Local bundled SQLite game library.
    pub db: GamesDatabase,
    /// Async `SteamGridDB` API v2 client.
    sgdb: SteamGridDbClient,
    /// OS-isolated launcher (`Windows` dry-run/local `.exe` vs `Linux` `umu-launcher` stub).
    pub launcher: Box<dyn GameLauncherBackend>,
    /// Loaded unified game entries.
    pub games: Vec<GameEntry>,
    /// Active sidebar section.
    pub section: GamesSection,
    /// Instant search query.
    pub search_query: String,
    /// Filter toggle restricting grid to **Modo Seguro Online** games.
    pub only_online_safe: bool,
    /// Active game ID opened in the Details & Profile Editor, if any.
    pub selected_game_id: Option<String>,
    /// User-configured `SteamGridDB` API key (never hardcoded).
    pub sgdb_api_key: String,
    /// True while downloading artwork from `SteamGridDB`.
    pub is_fetching_artwork: bool,
    /// Latest simulated dry-run or local launch report.
    pub last_launch_report: Option<LaunchReport>,
    /// Live Gaming Stack health report (`umu-run`, `Proton-CachyOS`, `GE-Proton`, `NTSYNC`, `lsfg-vk`, `OptiScaler`).
    pub stack_report: GamingStackReport,
    /// Per-card hover lift springs (`0.0..=1.0`) powered by `lottus-motion`.
    hover_springs: HashMap<String, Spring>,
    /// 165Hz animated theme.
    pub theme: AnimatedTheme,
    /// Bundled 4K authorial wallpaper catalog.
    pub wallpapers: WallpaperCatalog,
    /// Backdrop wallpaper.
    pub backdrop_wallpaper: WallpaperId,
    /// 165Hz frame budget clock & GPU sleep tracker.
    pub clock: MotionClock,
    /// Status strip message.
    pub status_message: String,
}

impl LottusGamesApp {
    fn boot() -> (Self, Task<Message>) {
        let db = GamesDatabase::open_default()
            .or_else(|_| GamesDatabase::open_in_memory(true))
            .expect("SQLite games library must open");
        Self::boot_with_database(db)
    }

    /// Initializes **`LottusGame Center`** with an explicit [`GamesDatabase`] (used by tests).
    pub fn boot_with_database(db: GamesDatabase) -> (Self, Task<Message>) {
        let app = Self {
            db,
            sgdb: SteamGridDbClient::new(),
            launcher: default_game_launcher(),
            games: Vec::new(),
            section: GamesSection::All,
            search_query: String::new(),
            only_online_safe: false,
            selected_game_id: None,
            sgdb_api_key: String::new(),
            is_fetching_artwork: false,
            last_launch_report: None,
            stack_report: probe_gaming_stack(),
            hover_springs: HashMap::new(),
            theme: AnimatedTheme::new(ThemeMode::Dark),
            wallpapers: WallpaperCatalog::bundled(),
            backdrop_wallpaper: WallpaperId::ObsidianLotus,
            clock: MotionClock::target_165hz(),
            status_message: "Biblioteca unificada pronta • Arraste um .exe para importar."
                .to_owned(),
        };

        let load_games = app.spawn_reload_library();
        let db_key = app.db.clone();
        let load_key = Task::perform(
            async move {
                db_key
                    .get_steamgriddb_key_async()
                    .await
                    .map_err(|e| e.to_string())
            },
            Message::SgdbKeyLoaded,
        );
        let load_stack = Self::spawn_probe_gaming_stack();
        (app, Task::batch([load_games, load_key, load_stack]))
    }

    /// Window title.
    pub fn title(&self) -> String {
        format!("LottusGame Center — {} ({OS_NAME})", self.section.title())
    }

    /// Active dynamic `iced::Theme`.
    pub fn theme(&self) -> Theme {
        self.theme.iced_theme()
    }

    /// Returns `true` ONLY while `lottus-motion` springs (theme or card hover) are moving.
    pub fn needs_frame_ticks(&self) -> bool {
        self.active_spring_count() > 0
    }

    fn active_spring_count(&self) -> usize {
        self.theme.active_spring_count()
            + self
                .hover_springs
                .values()
                .filter(|s| s.is_active())
                .count()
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

    /// Returns current spring hover lift value (`0.0..=1.0`) for `game_id`.
    pub fn hover_value(&self, game_id: &str) -> f32 {
        self.hover_springs.get(game_id).map_or(0.0, Spring::value)
    }

    /// Resolves the currently visible games after applying sidebar section, search, and Online Safe filter.
    pub fn visible_games(&self) -> Vec<&GameEntry> {
        let needle = self.search_query.trim().to_ascii_lowercase();
        let mut list: Vec<&GameEntry> = self
            .games
            .iter()
            .filter(|g| match self.section {
                GamesSection::All | GamesSection::SteamGridDbSettings => true,
                GamesSection::Favorites => g.favorite,
                GamesSection::Recent => g.last_played_epoch.is_some(),
                GamesSection::Platform(plat) => g.platform == plat,
            })
            .filter(|g| !self.only_online_safe || g.profile.online_safe_mode)
            .filter(|g| {
                if needle.is_empty() {
                    return true;
                }
                g.title.to_ascii_lowercase().contains(&needle)
                    || g.platform.label().to_ascii_lowercase().contains(&needle)
                    || g.tags
                        .iter()
                        .any(|t| t.to_ascii_lowercase().contains(&needle))
            })
            .collect();

        if self.section == GamesSection::Recent {
            list.sort_by_key(|a| std::cmp::Reverse(a.last_played_epoch));
        }
        list
    }

    /// Returns the currently selected game in the Details screen, if any.
    pub fn selected_game(&self) -> Option<&GameEntry> {
        let id = self.selected_game_id.as_deref()?;
        self.games.iter().find(|g| g.id == id)
    }

    /// Processes application messages cleanly without blocking the UI thread.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick(now) => self.handle_tick(now),
            Message::WindowEvent(evt) => return self.handle_window_event(&evt),
            Message::LibraryLoaded(res) => self.handle_library_loaded(res),
            Message::SgdbKeyLoaded(Ok(key)) => self.sgdb_api_key = key,
            Message::SgdbKeyLoaded(Err(_)) => {}
            Message::SelectSection(section) => {
                self.section = section;
                self.selected_game_id = None;
                self.last_launch_report = None;
            }
            Message::SearchQueryChanged(q) => self.search_query = q,
            Message::ToggleOnlineSafeFilter => {
                self.only_online_safe = !self.only_online_safe;
            }
            Message::SeedDemoGames => return self.spawn_seed_demos(),
            Message::OpenAddExeDialog => {
                return Task::perform(pick_exe_async(), Message::ImportExePath);
            }
            Message::ImportExePath(opt) => return self.handle_import_exe(opt),
            Message::ExeImported(res) => return self.handle_exe_imported(res),
            Message::CardHoverChanged(id, hovered) => self.handle_card_hover(id, hovered),
            Message::OpenGameDetails(id) => {
                self.selected_game_id = Some(id);
                self.last_launch_report = None;
            }
            Message::CloseGameDetails => {
                self.selected_game_id = None;
                self.last_launch_report = None;
            }
            Message::ToggleFavorite(id) => return self.toggle_favorite(&id),
            Message::DeleteGame(id) => return self.delete_game(id),
            Message::SetRuntime(rt) => return self.mutate_selected_profile(|p| p.runtime = rt),
            Message::SetSyncBackend(sync) => {
                return self.mutate_selected_profile(|p| p.graphics.sync_backend = sync);
            }
            Message::ToggleProfileFlag(flag, on) => return self.toggle_profile_flag(flag, on),
            Message::CustomArgsChanged(args) => {
                return self.mutate_selected_profile(|p| p.custom_args = args);
            }
            Message::CopyLaunchCommand(cmd) => {
                "Comando umu-launcher copiado para a área de transferência."
                    .clone_into(&mut self.status_message);
                return clipboard::write(cmd);
            }
            Message::LaunchGame(mode) => return self.launch_selected(mode),
            Message::LaunchFinished(res) => return self.handle_launch_finished(res),
            Message::FetchSteamGridDbArtwork(id) => return self.fetch_sgdb_artwork(&id),
            Message::ArtworkFetched { game_id, result } => {
                return self.handle_artwork_fetched(game_id, result);
            }
            Message::PickLocalCover(game_id) => {
                return Task::perform(
                    async move {
                        let path = pick_cover_image_async().await;
                        (game_id, path)
                    },
                    |(game_id, path)| Message::LocalCoverPicked { game_id, path },
                );
            }
            Message::LocalCoverPicked { game_id, path } => {
                return self.handle_local_cover_picked(game_id, path);
            }
            Message::SgdbKeyInputChanged(val) => self.sgdb_api_key = val,
            Message::SaveSgdbKey => return self.save_sgdb_key(),
            Message::PersistFinished(res) => match res {
                Ok(msg) => self.status_message = msg,
                Err(err) => self.status_message = format!("Aviso SQLite: {err}"),
            },
            Message::ToggleTheme => {
                let next = self.theme.toggle();
                self.status_message =
                    format!("Tema em transição 165Hz -> {}.", next.display_name());
                self.notify_woke();
            }
            Message::RefreshGamingStack => {
                "Diagnosticando Saúde do Gaming Stack...".clone_into(&mut self.status_message);
                return Self::spawn_probe_gaming_stack();
            }
            Message::GamingStackLoaded(report) => {
                self.status_message = report.summary_line();
                self.stack_report = report;
            }
        }
        Task::none()
    }

    fn spawn_probe_gaming_stack() -> Task<Message> {
        Task::perform(
            async {
                tokio::task::spawn_blocking(probe_gaming_stack)
                    .await
                    .unwrap_or_else(|_| probe_gaming_stack())
            },
            Message::GamingStackLoaded,
        )
    }

    /// Renders **`LottusGame Center`** via [`views::view_app`].
    pub fn view(&self) -> Element<'_, Message> {
        views::view_app(self)
    }

    fn spawn_reload_library(&self) -> Task<Message> {
        let db = self.db.clone();
        Task::perform(
            async move { db.list_games_async().await.map_err(|e| e.to_string()) },
            Message::LibraryLoaded,
        )
    }

    fn handle_library_loaded(&mut self, res: Result<Vec<GameEntry>, String>) {
        match res {
            Ok(list) => {
                self.games = list;
            }
            Err(err) => {
                self.status_message = format!("Erro ao carregar biblioteca: {err}");
            }
        }
    }

    fn handle_window_event(&mut self, evt: &Event) -> Task<Message> {
        if let Event::Window(window::Event::FileDropped(path)) = evt {
            let is_exe = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"));
            if is_exe {
                return self.handle_import_exe(Some(path.clone()));
            }
            "Arraste um arquivo .exe para importar na biblioteca."
                .clone_into(&mut self.status_message);
        }
        Task::none()
    }

    fn spawn_seed_demos(&self) -> Task<Message> {
        let db = self.db.clone();
        Task::perform(
            async move {
                let _ = db.seed_demo_games_async().await;
                db.list_games_async().await.map_err(|e| e.to_string())
            },
            Message::LibraryLoaded,
        )
    }

    fn handle_import_exe(&mut self, opt: Option<PathBuf>) -> Task<Message> {
        let Some(path) = opt else {
            return Task::none();
        };
        self.status_message = format!("Importando executável: {}...", path.display());
        let db = self.db.clone();
        Task::perform(
            async move {
                db.import_custom_exe_async(path)
                    .await
                    .map_err(|e| e.to_string())
            },
            Message::ExeImported,
        )
    }

    fn handle_exe_imported(&mut self, res: Result<GameEntry, String>) -> Task<Message> {
        match res {
            Ok(game) => {
                let id = game.id.clone();
                self.status_message = format!("Jogo '{}' importado com sucesso.", game.title);
                self.games.insert(0, game);
                self.section = GamesSection::All;
                self.selected_game_id = Some(id);
                self.spawn_reload_library()
            }
            Err(err) => {
                self.status_message = format!("Falha ao importar .exe: {err}");
                Task::none()
            }
        }
    }

    fn handle_card_hover(&mut self, id: String, hovered: bool) {
        let mut cfg = SpringConfig::snappy();
        cfg.rest = RestThresholds::new(0.005, 0.01);
        let spring = self
            .hover_springs
            .entry(id)
            .or_insert_with(|| Spring::new(0.0, cfg));
        spring.set_target(if hovered { 1.0 } else { 0.0 });
        self.notify_woke();
    }

    fn toggle_favorite(&mut self, id: &str) -> Task<Message> {
        let Some(game) = self.games.iter_mut().find(|g| g.id == id) else {
            return Task::none();
        };
        game.favorite = !game.favorite;
        let updated = game.clone();
        self.persist_game(updated, "Favorito atualizado no SQLite.")
    }

    fn delete_game(&mut self, id: String) -> Task<Message> {
        self.games.retain(|g| g.id != id);
        if self.selected_game_id.as_deref() == Some(id.as_str()) {
            self.selected_game_id = None;
        }
        let db = self.db.clone();
        Task::perform(
            async move {
                db.delete_game_async(id)
                    .await
                    .map(|()| "Jogo removido da biblioteca.".to_owned())
                    .map_err(|e| e.to_string())
            },
            Message::PersistFinished,
        )
    }

    fn toggle_profile_flag(&mut self, flag: ProfileToggle, on: bool) -> Task<Message> {
        let msg = match flag {
            ProfileToggle::OnlineSafeMode => {
                if on {
                    "Modo Seguro Online ativado — injetores bloqueados."
                } else {
                    "Modo Seguro Online desativado."
                }
            }
            _ => "Perfil do jogo salvo no SQLite.",
        };
        let task = self.mutate_selected_profile(|p| match flag {
            ProfileToggle::DxvkGplasync => p.graphics.dxvk_gplasync = on,
            ProfileToggle::Vkd3dProton => p.graphics.vkd3d_proton = on,
            ProfileToggle::HdrWayland => p.graphics.hdr_wayland = on,
            ProfileToggle::LottusFpsOverlay => p.lottus_fps_overlay = on,
            ProfileToggle::LsfgVk => p.enhancers.lsfg_vk = on,
            ProfileToggle::DlssgOpen => p.enhancers.dlssg_open = on,
            ProfileToggle::OptiScaler => p.enhancers.optiscaler = on,
            ProfileToggle::OnlineSafeMode => p.set_online_safe_mode(on),
        });
        msg.clone_into(&mut self.status_message);
        task
    }

    fn mutate_selected_profile<F>(&mut self, f: F) -> Task<Message>
    where
        F: FnOnce(&mut lottus_games_core::GameProfile),
    {
        let Some(id) = self.selected_game_id.as_deref() else {
            return Task::none();
        };
        let Some(game) = self.games.iter_mut().find(|g| g.id == id) else {
            return Task::none();
        };
        f(&mut game.profile);
        game.profile.enforce_safety();
        let updated = game.clone();
        self.persist_game(updated, "Perfil salvo no SQLite.")
    }

    fn persist_game(&self, game: GameEntry, ok_msg: &'static str) -> Task<Message> {
        let db = self.db.clone();
        Task::perform(
            async move {
                db.upsert_game_async(game)
                    .await
                    .map(|()| ok_msg.to_owned())
                    .map_err(|e| e.to_string())
            },
            Message::PersistFinished,
        )
    }

    fn launch_selected(&mut self, mode: LaunchMode) -> Task<Message> {
        let Some(game) = self.selected_game().cloned() else {
            return Task::none();
        };
        let db = self.db.clone();
        let game_id = game.id.clone();

        Task::perform(
            async move {
                let report = launch_game_async(game, mode)
                    .await
                    .map_err(|e| e.to_string())?;
                let _ = db.record_launch_async(game_id).await;
                Ok(report)
            },
            Message::LaunchFinished,
        )
    }

    fn handle_launch_finished(&mut self, res: Result<LaunchReport, String>) -> Task<Message> {
        match res {
            Ok(report) => {
                self.status_message = if report.process_spawned {
                    "Executável local iniciado com sucesso.".to_owned()
                } else {
                    "Simulação Dry-Run gerada com sucesso (plano umu-launcher pronto).".to_owned()
                };
                self.last_launch_report = Some(report);
                self.spawn_reload_library()
            }
            Err(err) => {
                self.status_message = format!("Aviso de lançamento: {err}");
                Task::none()
            }
        }
    }

    fn fetch_sgdb_artwork(&mut self, game_id: &str) -> Task<Message> {
        if self.sgdb_api_key.trim().is_empty() {
            "Configure sua chave SteamGridDB na aba lateral 'SteamGridDB' ou use 'Capa Local'."
                .clone_into(&mut self.status_message);
            return Task::none();
        }
        let Some(game) = self.games.iter().find(|g| g.id == game_id) else {
            return Task::none();
        };

        self.is_fetching_artwork = true;
        self.status_message = format!("Baixando capas SteamGridDB para '{}'...", game.title);

        let client = self.sgdb.clone();
        let key = self.sgdb_api_key.clone();
        let slug = game.id.clone();
        let title = game.title.clone();
        let id_out = game.id.clone();

        Task::perform(
            async move {
                client
                    .download_artwork_for_game(&key, &slug, &title)
                    .await
                    .map_err(|e| e.to_string())
            },
            move |result| Message::ArtworkFetched {
                game_id: id_out,
                result,
            },
        )
    }

    fn handle_artwork_fetched(
        &mut self,
        game_id: String,
        result: Result<CachedGameArtwork, String>,
    ) -> Task<Message> {
        self.is_fetching_artwork = false;
        match result {
            Ok(art) => {
                if let Some(game) = self.games.iter_mut().find(|g| g.id == game_id) {
                    if art.cover_path.is_some() {
                        game.cover_path.clone_from(&art.cover_path);
                    }
                    if art.hero_path.is_some() {
                        game.hero_path.clone_from(&art.hero_path);
                    }
                    if art.logo_path.is_some() {
                        game.logo_path.clone_from(&art.logo_path);
                    }
                }
                "Capas SteamGridDB baixadas e armazenadas em cache local."
                    .clone_into(&mut self.status_message);
                let db = self.db.clone();
                Task::perform(
                    async move {
                        db.update_artwork_async(game_id, art)
                            .await
                            .map(|()| "Cache de capas atualizado no SQLite.".to_owned())
                            .map_err(|e| e.to_string())
                    },
                    Message::PersistFinished,
                )
            }
            Err(err) => {
                self.status_message = format!("SteamGridDB indisponível (fallback ativo): {err}");
                Task::none()
            }
        }
    }

    fn handle_local_cover_picked(
        &mut self,
        game_id: String,
        path: Option<PathBuf>,
    ) -> Task<Message> {
        let Some(cover_path) = path else {
            return Task::none();
        };
        if let Some(game) = self.games.iter_mut().find(|g| g.id == game_id) {
            game.cover_path = Some(cover_path.clone());
        }
        let art = CachedGameArtwork {
            cover_path: Some(cover_path),
            hero_path: None,
            logo_path: None,
        };
        let db = self.db.clone();
        Task::perform(
            async move {
                db.update_artwork_async(game_id, art)
                    .await
                    .map(|()| "Capa local aplicada e salva no SQLite.".to_owned())
                    .map_err(|e| e.to_string())
            },
            Message::PersistFinished,
        )
    }

    fn save_sgdb_key(&mut self) -> Task<Message> {
        let key = self.sgdb_api_key.clone();
        let db = self.db.clone();
        Task::perform(
            async move {
                db.set_steamgriddb_key_async(key)
                    .await
                    .map(|()| "Chave SteamGridDB salva no SQLite local.".to_owned())
                    .map_err(|e| e.to_string())
            },
            Message::PersistFinished,
        )
    }

    fn handle_tick(&mut self, now: Instant) {
        let dt = self.clock.begin_frame(now);
        self.theme.step(dt);
        for spring in self.hover_springs.values_mut() {
            spring.step(dt);
        }
        self.clock.end_frame(self.active_spring_count());
    }

    fn notify_woke(&mut self) {
        self.clock.notify_woke(self.active_spring_count());
    }
}

async fn pick_exe_async() -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .set_title("Adicionar executável (.exe) — LottusGame Center")
        .add_filter("Executável Windows / Jogo", &["exe", "sh", "AppImage"])
        .pick_file()
        .await
        .map(|h| h.path().to_path_buf())
}

async fn pick_cover_image_async() -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .set_title("Escolher capa local — LottusGame Center")
        .add_filter("Imagens", &["png", "jpg", "jpeg", "webp"])
        .pick_file()
        .await
        .map(|h| h.path().to_path_buf())
}

fn main() -> iced::Result {
    iced::application(
        LottusGamesApp::boot,
        LottusGamesApp::update,
        LottusGamesApp::view,
    )
    .title(LottusGamesApp::title)
    .theme(LottusGamesApp::theme)
    .subscription(LottusGamesApp::subscription)
    .window_size(DEFAULT_WINDOW_SIZE)
    .centered()
    .antialiasing(true)
    .run()
}

#[cfg(test)]
mod tests {
    use lottus_core::FRAME_BUDGET_165HZ;
    use lottus_games_core::build_launch_plan;

    use super::*;

    #[test]
    fn games_app_navigates_imports_exe_enforces_online_safe_and_sleeps_idle() {
        let db = GamesDatabase::open_in_memory(true).expect("seeded in-memory db");
        let seeded = db.list_games_sync().expect("list seeded");
        let (mut app, _task) = LottusGamesApp::boot_with_database(db);
        assert!(!app.needs_frame_ticks());

        let _ = app.update(Message::LibraryLoaded(Ok(seeded)));
        assert_eq!(app.games.len(), 6);

        // Filter by Favorites and Online Safe Mode.
        let _ = app.update(Message::SelectSection(GamesSection::Favorites));
        assert!(app.visible_games().iter().all(|g| g.favorite));
        let _ = app.update(Message::SelectSection(GamesSection::All));
        let _ = app.update(Message::ToggleOnlineSafeFilter);
        assert!(
            app.visible_games()
                .iter()
                .all(|g| g.profile.online_safe_mode)
        );
        let _ = app.update(Message::ToggleOnlineSafeFilter);

        // Import custom .exe into state and open Details.
        let imported = app
            .db
            .import_custom_exe_sync(PathBuf::from(r"C:\Games\Celeste\Celeste.exe"))
            .expect("import exe");
        let celeste_id = imported.id.clone();
        let _ = app.update(Message::ExeImported(Ok(imported)));
        assert_eq!(app.selected_game_id.as_deref(), Some(celeste_id.as_str()));

        // Turn on lsfg-vk & OptiScaler, then flip Modo Seguro Online ON -> injectors locked out!
        let _ = app.update(Message::ToggleProfileFlag(ProfileToggle::LsfgVk, true));
        let _ = app.update(Message::ToggleProfileFlag(ProfileToggle::OptiScaler, true));
        assert!(
            app.selected_game()
                .expect("game")
                .profile
                .enhancers
                .optiscaler
        );

        let _ = app.update(Message::ToggleProfileFlag(
            ProfileToggle::OnlineSafeMode,
            true,
        ));
        let safe_game = app.selected_game().expect("game");
        assert!(safe_game.profile.online_safe_mode);
        assert!(!safe_game.profile.enhancers.lsfg_vk);
        assert!(!safe_game.profile.enhancers.optiscaler);

        let plan = build_launch_plan(safe_game);
        assert_eq!(plan.env_value("OPTISCALER_ENABLE"), None);
        assert_eq!(plan.env_value("LSFG_PROCESS"), None);

        // Hover elevation spring wakes 165Hz ticks and returns cleanly to GPU Idle.
        let _ = app.update(Message::CardHoverChanged(celeste_id, true));
        assert!(app.needs_frame_ticks());

        let mut now = Instant::now();
        for _ in 0..600 {
            if !app.needs_frame_ticks() {
                break;
            }
            now += FRAME_BUDGET_165HZ;
            let _ = app.update(Message::Tick(now));
        }
        assert!(!app.needs_frame_ticks());

        // Theme switch wakes 165Hz theme transition cleanly.
        let _ = app.update(Message::ToggleTheme);
        assert_eq!(app.theme.mode(), ThemeMode::Light);
        assert!(app.needs_frame_ticks());
    }

    #[test]
    fn games_app_handles_search_sgdb_fallback_and_dry_run_launch_report() {
        let db = GamesDatabase::open_in_memory(true).expect("seeded db");
        let seeded = db.list_games_sync().expect("seeded list");
        let (mut app, _task) = LottusGamesApp::boot_with_database(db);
        let _ = app.update(Message::LibraryLoaded(Ok(seeded)));

        // Instant search filters by title/tag cleanly.
        let _ = app.update(Message::SearchQueryChanged("Cyberpunk".to_owned()));
        assert_eq!(app.visible_games().len(), 1);
        assert_eq!(app.visible_games()[0].id, "cyberpunk-2077");

        // Missing SteamGridDB API key falls back gracefully without starting network fetch.
        let _ = app.update(Message::FetchSteamGridDbArtwork(
            "cyberpunk-2077".to_owned(),
        ));
        assert!(!app.is_fetching_artwork);
        assert!(app.status_message.contains("SteamGridDB"));

        // Dry-run launch populates detailed log safely without spawning a process.
        let game = app.games[0].clone();
        let report = app
            .launcher
            .launch(&game, LaunchMode::SimulatedDryRun)
            .expect("dry-run launch must succeed");
        assert!(!report.process_spawned);
        assert!(report.pid.is_none());
        let _ = app.update(Message::LaunchFinished(Ok(report)));
        assert!(app.last_launch_report.is_some());

        // Gaming Stack health report updates cleanly off-thread without waking GPU ticks.
        assert!(app.stack_report.components.len() >= 6);
        let refreshed = probe_gaming_stack();
        let _ = app.update(Message::GamingStackLoaded(refreshed));
        assert!(!app.needs_frame_ticks());
    }
}

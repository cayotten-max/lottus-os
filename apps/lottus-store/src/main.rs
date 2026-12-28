//! **`LottusStore`** — 165Hz Big Sur Purple unified software store with bundled SQLite cache,
//! live Flathub & AUR search, zero-duplicate multi-source cards, and terminal command parity.
//!
//! Run natively on Windows: `cargo run -p lottus-store`

#![forbid(unsafe_code)]

mod views;

use std::time::{Duration, Instant};

use iced::{Element, Size, Subscription, Task, Theme, clipboard, window};
use lottus_core::{OS_NAME, PackageSource, ThemeMode};
use lottus_motion::{MotionClock, RestThresholds, Spring, SpringConfig};
use lottus_store_core::{
    AppCategory, PackageAction, SourceFilter, StoreService, TransactionOutcome, UnifiedApp,
    UnifiedSearchResult,
};
use lottus_ui_kit::{AnimatedTheme, WallpaperCatalog, WallpaperId};

const DEFAULT_WINDOW_SIZE: Size = Size::new(1240.0, 820.0);
const SEARCH_DEBOUNCE: Duration = Duration::from_millis(320);

/// Sidebar section active in **`LottusStore`**.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum StoreSection {
    /// Featured highlights showcase.
    #[default]
    Explore,
    /// Filtered category view.
    Category(AppCategory),
    /// Currently installed packages.
    Installed,
    /// Installed packages with pending updates.
    Updates,
}

impl StoreSection {
    /// Localized Portuguese title for the storefront header.
    pub fn title(self) -> String {
        match self {
            Self::Explore => "Explorar — Destaques LottusOS".to_owned(),
            Self::Category(cat) => format!("Categoria: {}", cat.label()),
            Self::Installed => "Aplicativos Instalados".to_owned(),
            Self::Updates => "Atualizações Disponíveis".to_owned(),
        }
    }
}

/// Active install, update, or remove transaction displayed with spring progress.
#[derive(Debug, Clone)]
pub struct ActiveTransaction {
    /// Canonical app key being updated.
    pub canonical_key: String,
    /// Specific package ID in the selected source.
    pub package_id: String,
    /// Repository source used.
    pub source: PackageSource,
    /// Lifecycle action (`Install`, `Update`, `Remove`).
    pub action: PackageAction,
    /// Human-readable step label.
    pub stage_label: String,
}

/// Application events for **`LottusStore`**.
#[derive(Debug, Clone)]
pub enum Message {
    /// 165Hz frame tick (active ONLY while springs or progress animations run).
    Tick(Instant),
    /// Initial or refreshed deduplicated SQLite catalog loaded.
    CatalogLoaded(Result<Vec<UnifiedApp>, String>),
    /// Switch sidebar section (`Explorar`, `Categoria`, `Instalados`, `Atualizações`).
    SelectSection(StoreSection),
    /// Search input changed (instant local SQLite filter + debounced online query).
    SearchQueryChanged(String),
    /// Debounce timer expired for `seq`; fires live Flathub + AUR query if still latest.
    SearchDebounceElapsed(u64),
    /// User hit Enter or clicked "Buscar Online".
    RunOnlineSearchNow,
    /// Instant local SQLite search hits returned.
    LocalSearchLoaded {
        /// Monotonic query sequence ID.
        seq: u64,
        /// Matching deduplicated apps.
        result: Result<Vec<UnifiedApp>, String>,
    },
    /// Unified online (SQLite + Flathub + AUR) search completed.
    OnlineSearchCompleted {
        /// Monotonic query sequence ID.
        seq: u64,
        /// Deduplicated search report or error.
        result: Result<UnifiedSearchResult, String>,
    },
    /// Clear search box and return to active section.
    ClearSearch,
    /// Filter visible apps by repository group.
    SetSourceFilter(SourceFilter),
    /// Open the App Details screen for `canonical_key`.
    OpenAppDetails(String),
    /// Return from App Details back to the storefront grid.
    CloseAppDetails,
    /// Change the active repository offer inside the App Details **Seletor de Fonte**.
    SelectOfferIndex(usize),
    /// Copy the equivalent terminal command (`pacman -S` / `flatpak install`) to clipboard.
    CopyTerminalCommand(String),
    /// Begin an asynchronous install, update, or remove transaction for the selected source.
    StartPackageAction(PackageAction),
    /// Async package transaction finished.
    PackageActionFinished(Result<TransactionOutcome, String>),
    /// Toggle Dark (**Purple Obsidian**) / Light (**Lotus Mist**) at 165Hz.
    ToggleTheme,
}

/// Main state container for **`LottusStore`**.
pub struct LottusStoreApp {
    /// Shared SQLite + Flathub/AUR + OS transaction service.
    pub service: StoreService,
    /// Active sidebar section.
    pub section: StoreSection,
    /// Active repository filter pill.
    pub source_filter: SourceFilter,
    /// Full deduplicated catalog loaded from SQLite.
    pub catalog: Vec<UnifiedApp>,
    /// Current search query string.
    pub search_query: String,
    /// Active search results (when `search_query` is non-empty).
    pub search_results: Option<Vec<UnifiedApp>>,
    /// True while live Flathub/AUR requests are in flight.
    pub is_searching_online: bool,
    /// Latest Flathub API connectivity indicator.
    pub flathub_online: bool,
    /// Latest AUR RPC v5 connectivity indicator.
    pub aur_online: bool,
    /// Currently opened app canonical key (Details panel), if any.
    pub selected_app_key: Option<String>,
    /// Active source offer index inside the selected app's **Seletor de Fonte**.
    pub selected_offer_index: usize,
    /// Active install/update/remove transaction, if any.
    pub active_tx: Option<ActiveTransaction>,
    /// Spring animating transaction progress smoothly at 165Hz (`0.0..=1.0`).
    pub progress_spring: Spring,
    /// 165Hz animated theme.
    pub theme: AnimatedTheme,
    /// Bundled 4K authorial wallpaper catalog.
    pub wallpapers: WallpaperCatalog,
    /// Subtle backdrop wallpaper.
    pub backdrop_wallpaper: WallpaperId,
    /// 165Hz frame budget clock & GPU sleep tracker.
    pub clock: MotionClock,
    /// Status strip message.
    pub status_message: String,
    search_seq: u64,
}

impl LottusStoreApp {
    fn boot() -> (Self, Task<Message>) {
        let service = StoreService::open_default()
            .or_else(|_| StoreService::open_in_memory_offline())
            .expect("SQLite catalog must open");
        Self::boot_with_service(service)
    }

    /// Initializes **`LottusStore`** with an explicit [`StoreService`] (used by offline unit tests).
    pub fn boot_with_service(service: StoreService) -> (Self, Task<Message>) {
        let mut prog_cfg = SpringConfig::gentle();
        prog_cfg.rest = RestThresholds::new(0.005, 0.01);

        let app = Self {
            service,
            section: StoreSection::Explore,
            source_filter: SourceFilter::All,
            catalog: Vec::new(),
            search_query: String::new(),
            search_results: None,
            is_searching_online: false,
            flathub_online: true,
            aur_online: true,
            selected_app_key: None,
            selected_offer_index: 0,
            active_tx: None,
            progress_spring: Spring::new(0.0, prog_cfg),
            theme: AnimatedTheme::new(ThemeMode::Dark),
            wallpapers: WallpaperCatalog::bundled(),
            backdrop_wallpaper: WallpaperId::ObsidianLotus,
            clock: MotionClock::target_165hz(),
            status_message: "Catálogo SQLite pronto • Digite para buscar no Flathub e AUR."
                .to_owned(),
            search_seq: 0,
        };

        let load_task = app.spawn_reload_catalog();
        (app, load_task)
    }

    /// Window title.
    pub fn title(&self) -> String {
        format!("LottusStore — {} ({OS_NAME})", self.section.title())
    }

    /// Active dynamic `iced::Theme`.
    pub fn theme(&self) -> Theme {
        self.theme.iced_theme()
    }

    /// Returns `true` ONLY while `lottus-motion` springs or transaction progress are animating.
    pub fn needs_frame_ticks(&self) -> bool {
        self.active_spring_count() > 0
    }

    fn active_spring_count(&self) -> usize {
        self.theme.active_spring_count()
            + usize::from(self.progress_spring.is_active())
            + usize::from(self.active_tx.is_some())
    }

    /// Subscribes to 165Hz frame ticks strictly on demand so the GPU sleeps in `Idle`.
    pub fn subscription(&self) -> Subscription<Message> {
        if self.needs_frame_ticks() {
            window::frames().map(Message::Tick)
        } else {
            Subscription::none()
        }
    }

    /// Total installed unified apps in the local catalog.
    pub fn installed_count(&self) -> usize {
        self.catalog.iter().filter(|a| a.is_installed()).count()
    }

    /// Total unified apps with pending updates.
    pub fn updates_count(&self) -> usize {
        self.catalog.iter().filter(|a| a.has_update()).count()
    }

    /// Returns the apps currently visible after applying search, active section, and source filter.
    pub fn visible_apps(&self) -> Vec<&UnifiedApp> {
        let base: &[UnifiedApp] = if !self.search_query.trim().is_empty()
            && let Some(results) = self.search_results.as_deref()
        {
            results
        } else {
            &self.catalog
        };

        base.iter()
            .filter(|app| app.matches_filter(self.source_filter))
            .filter(|app| {
                if !self.search_query.trim().is_empty() {
                    return true;
                }
                match self.section {
                    StoreSection::Explore => app.featured || app.is_installed(),
                    StoreSection::Category(cat) => app.category == cat,
                    StoreSection::Installed => app.is_installed(),
                    StoreSection::Updates => app.has_update(),
                }
            })
            .collect()
    }

    /// Resolves the currently inspected [`UnifiedApp`] in the Details screen, if any.
    pub fn selected_app(&self) -> Option<&UnifiedApp> {
        let key = self.selected_app_key.as_deref()?;
        if let Some(results) = self.search_results.as_deref()
            && let Some(found) = results.iter().find(|a| a.canonical_key == key)
        {
            return Some(found);
        }
        self.catalog.iter().find(|a| a.canonical_key == key)
    }

    /// Processes application events cleanly without blocking the UI thread.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick(now) => self.handle_tick(now),
            Message::CatalogLoaded(res) => self.handle_catalog_loaded(res),
            Message::SelectSection(section) => {
                self.section = section;
                self.selected_app_key = None;
                self.status_message = section.title();
            }
            Message::SearchQueryChanged(query) => return self.handle_search_changed(&query),
            Message::SearchDebounceElapsed(seq) => return self.handle_search_debounce(seq),
            Message::RunOnlineSearchNow => return self.trigger_online_search(),
            Message::LocalSearchLoaded { seq, result } => {
                if seq == self.search_seq
                    && let Ok(apps) = result
                {
                    self.search_results = Some(apps);
                }
            }
            Message::OnlineSearchCompleted { seq, result } => {
                self.handle_online_search_completed(seq, result);
            }
            Message::ClearSearch => {
                self.search_seq += 1;
                self.search_query.clear();
                self.search_results = None;
                self.is_searching_online = false;
                "Busca limpa.".clone_into(&mut self.status_message);
            }
            Message::SetSourceFilter(filter) => {
                self.source_filter = filter;
                self.status_message = format!("Filtro de fonte: {}.", filter.label());
            }
            Message::OpenAppDetails(key) => self.open_app_details(key),
            Message::CloseAppDetails => {
                self.selected_app_key = None;
            }
            Message::SelectOfferIndex(idx) => self.select_offer_index(idx),
            Message::CopyTerminalCommand(cmd) => {
                self.status_message = format!("Comando copiado: {cmd}");
                return clipboard::write(cmd);
            }
            Message::StartPackageAction(action) => return self.start_package_action(action),
            Message::PackageActionFinished(res) => return self.handle_tx_finished(res),
            Message::ToggleTheme => {
                let next = self.theme.toggle();
                self.status_message =
                    format!("Tema em transição 165Hz -> {}.", next.display_name());
                self.notify_woke();
            }
        }
        Task::none()
    }

    /// Renders **`LottusStore`** via [`views::view_app`].
    pub fn view(&self) -> Element<'_, Message> {
        views::view_app(self)
    }

    fn spawn_reload_catalog(&self) -> Task<Message> {
        let svc = self.service.clone();
        Task::perform(
            async move { svc.list_catalog_async().await.map_err(|e| e.to_string()) },
            Message::CatalogLoaded,
        )
    }

    fn handle_catalog_loaded(&mut self, result: Result<Vec<UnifiedApp>, String>) {
        match result {
            Ok(apps) => {
                self.catalog = apps;
                if self.search_query.trim().is_empty() {
                    self.status_message = format!(
                        "Catálogo SQLite pronto • {} apps unificados ({} instalados).",
                        self.catalog.len(),
                        self.installed_count()
                    );
                }
            }
            Err(err) => {
                self.status_message = format!("Erro ao carregar catálogo SQLite: {err}");
            }
        }
    }

    fn handle_search_changed(&mut self, query: &str) -> Task<Message> {
        self.search_seq += 1;
        let seq = self.search_seq;
        query.clone_into(&mut self.search_query);
        self.selected_app_key = None;

        if query.trim().is_empty() {
            self.search_results = None;
            self.is_searching_online = false;
            return Task::none();
        }

        // Instant SQLite cache filter + debounced online query (Flathub + AUR).
        let svc = self.service.clone();
        let q_local = query.to_owned();
        let local_task = Task::perform(
            async move {
                svc.search_local_async(q_local)
                    .await
                    .map_err(|e| e.to_string())
            },
            move |result| Message::LocalSearchLoaded { seq, result },
        );

        let debounce_task = Task::perform(
            async move {
                tokio::time::sleep(SEARCH_DEBOUNCE).await;
                seq
            },
            Message::SearchDebounceElapsed,
        );

        Task::batch([local_task, debounce_task])
    }

    fn handle_search_debounce(&mut self, seq: u64) -> Task<Message> {
        if seq != self.search_seq || self.search_query.trim().len() < 2 {
            return Task::none();
        }
        self.trigger_online_search()
    }

    fn trigger_online_search(&mut self) -> Task<Message> {
        let query = self.search_query.trim().to_owned();
        if query.is_empty() {
            self.search_results = None;
            self.is_searching_online = false;
            return Task::none();
        }

        self.search_seq += 1;
        let seq = self.search_seq;
        self.is_searching_online = true;
        self.status_message = format!("Buscando \"{query}\" no SQLite, Flathub e AUR...");

        let svc = self.service.clone();
        Task::perform(
            async move {
                svc.search_unified_async(query)
                    .await
                    .map_err(|e| e.to_string())
            },
            move |result| Message::OnlineSearchCompleted { seq, result },
        )
    }

    fn handle_online_search_completed(
        &mut self,
        seq: u64,
        result: Result<UnifiedSearchResult, String>,
    ) {
        if seq != self.search_seq {
            return;
        }
        self.is_searching_online = false;
        match result {
            Ok(report) => {
                self.flathub_online = report.flathub_online;
                self.aur_online = report.aur_online;
                let count = report.apps.len();
                self.search_results = Some(report.apps);
                if report.notices.is_empty() {
                    self.status_message =
                        format!("{count} aplicativo(s) unificado(s) via SQLite + Flathub + AUR.");
                } else {
                    self.status_message = format!(
                        "{count} aplicativo(s) via cache SQLite ({}).",
                        report.notices.join(" · ")
                    );
                }
            }
            Err(err) => {
                self.flathub_online = false;
                self.aur_online = false;
                self.status_message = format!("Busca online indisponível (usando cache): {err}");
            }
        }
    }

    fn open_app_details(&mut self, key: String) {
        self.selected_app_key = Some(key);
        let default_idx = self
            .selected_app()
            .map_or(0, UnifiedApp::default_offer_index);
        self.selected_offer_index = default_idx;
    }

    fn select_offer_index(&mut self, idx: usize) {
        let info = self.selected_app().and_then(|app| {
            app.offers
                .get(idx)
                .map(|offer| (offer.source.label(), offer.package_id.clone()))
        });
        if let Some((source_label, package_id)) = info {
            self.selected_offer_index = idx;
            self.status_message = format!("Fonte selecionada: {source_label} ({package_id})");
        }
    }

    fn start_package_action(&mut self, action: PackageAction) -> Task<Message> {
        if self.active_tx.is_some() {
            return Task::none();
        }
        let Some(item) = self.selected_app().cloned() else {
            return Task::none();
        };
        let offer_idx = self
            .selected_offer_index
            .min(item.offers.len().saturating_sub(1));
        let offer = item.offers[offer_idx].clone();

        self.active_tx = Some(ActiveTransaction {
            canonical_key: item.canonical_key,
            package_id: offer.package_id.clone(),
            source: offer.source,
            action,
            stage_label: format!(
                "{} {} via {}...",
                action.label(),
                offer.name,
                offer.source.label()
            ),
        });
        self.progress_spring.snap_to(0.05);
        self.progress_spring.set_target(0.86);
        self.notify_woke();

        let svc = self.service.clone();
        Task::perform(
            async move {
                svc.execute_action_async(action, offer)
                    .await
                    .map_err(|e| e.to_string())
            },
            Message::PackageActionFinished,
        )
    }

    fn handle_tx_finished(&mut self, result: Result<TransactionOutcome, String>) -> Task<Message> {
        self.active_tx = None;
        match result {
            Ok(outcome) => {
                self.progress_spring.set_target(1.0);
                self.status_message = format!("{} ({})", outcome.summary, outcome.terminal_command);
                self.notify_woke();
                if !self.search_query.trim().is_empty() {
                    let svc = self.service.clone();
                    let q = self.search_query.clone();
                    let seq = self.search_seq;
                    return Task::batch([
                        self.spawn_reload_catalog(),
                        Task::perform(
                            async move { svc.search_local_async(q).await.map_err(|e| e.to_string()) },
                            move |res| Message::LocalSearchLoaded { seq, result: res },
                        ),
                    ]);
                }
                return self.spawn_reload_catalog();
            }
            Err(err) => {
                self.progress_spring.set_target(0.0);
                self.status_message = format!("Transação interrompida: {err}");
                self.notify_woke();
            }
        }
        Task::none()
    }

    fn handle_tick(&mut self, now: Instant) {
        let dt = self.clock.begin_frame(now);
        self.theme.step(dt);
        self.progress_spring.step(dt);
        self.clock.end_frame(self.active_spring_count());
    }

    fn notify_woke(&mut self) {
        self.clock.notify_woke(self.active_spring_count());
    }
}

fn main() -> iced::Result {
    iced::application(
        LottusStoreApp::boot,
        LottusStoreApp::update,
        LottusStoreApp::view,
    )
    .title(LottusStoreApp::title)
    .theme(LottusStoreApp::theme)
    .subscription(LottusStoreApp::subscription)
    .window_size(DEFAULT_WINDOW_SIZE)
    .centered()
    .antialiasing(true)
    .run()
}

#[cfg(test)]
mod tests {
    use lottus_core::FRAME_BUDGET_165HZ;
    use lottus_store_core::deduplicate_packages;

    use super::*;

    #[test]
    fn store_app_navigates_switches_source_runs_install_and_returns_to_gpu_idle() {
        let service = StoreService::open_in_memory_offline().expect("offline test service");
        let seeded_rows = service
            .database()
            .load_all_packages_sync()
            .expect("load seeded rows");
        let seeded_apps = deduplicate_packages(seeded_rows);

        let (mut app, _boot_task) = LottusStoreApp::boot_with_service(service);
        assert!(!app.needs_frame_ticks());

        // Deliver initial catalog into state.
        let _ = app.update(Message::CatalogLoaded(Ok(seeded_apps)));
        assert!(app.catalog.len() >= 10);
        assert!(app.installed_count() >= 3);
        assert!(app.updates_count() >= 2);

        // Navigate sections & source filters.
        let _ = app.update(Message::SelectSection(StoreSection::Category(
            AppCategory::Gaming,
        )));
        assert_eq!(app.section, StoreSection::Category(AppCategory::Gaming));
        let _ = app.update(Message::SetSourceFilter(SourceFilter::Flathub));
        assert!(
            app.visible_apps()
                .iter()
                .all(|a| a.matches_filter(SourceFilter::Flathub))
        );
        let _ = app.update(Message::SetSourceFilter(SourceFilter::All));

        // Open Heroic Games Launcher details (multi-source: Chaotic-AUR -> Flathub -> AUR).
        let _ = app.update(Message::OpenAppDetails("heroic-games-launcher".to_owned()));
        let heroic = app.selected_app().expect("heroic selected");
        assert_eq!(heroic.offers.len(), 3);
        assert_eq!(
            heroic.offers[app.selected_offer_index].source,
            PackageSource::ChaoticAur
        );

        // Switch source in Seletor de Fonte to Flathub (index 1).
        let _ = app.update(Message::SelectOfferIndex(1));
        assert_eq!(app.selected_offer_index, 1);
        let selected_offer = &app.selected_app().expect("heroic").offers[1];
        assert_eq!(selected_offer.source, PackageSource::Flatpak);
        assert!(
            selected_offer
                .install_command()
                .contains("flatpak install flathub")
        );

        // Start install -> wakes 165Hz progress spring -> complete -> settles back to GPU Idle!
        let _ = app.update(Message::StartPackageAction(PackageAction::Install));
        assert!(app.active_tx.is_some());
        assert!(app.needs_frame_ticks());

        let _ = app.update(Message::PackageActionFinished(Ok(TransactionOutcome {
            package_id: "com.heroicgameslauncher.hgl".to_owned(),
            source: PackageSource::Flatpak,
            action: PackageAction::Install,
            terminal_command: "flatpak install flathub com.heroicgameslauncher.hgl".to_owned(),
            summary: "Heroic Games Launcher instalado.".to_owned(),
        })));
        assert!(app.active_tx.is_none());

        let mut now = Instant::now();
        for _ in 0..900 {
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
    fn store_app_handles_local_search_and_offline_graceful_fallback() {
        let service = StoreService::open_in_memory_offline().expect("offline service");
        let obs_rows = service
            .database()
            .search_local_sync("obs-studio")
            .expect("search obs-studio");
        let obs_apps = deduplicate_packages(obs_rows);

        let (mut app, _task) = LottusStoreApp::boot_with_service(service);
        let _ = app.update(Message::SearchQueryChanged("obs-studio".to_owned()));
        let seq = app.search_seq;

        let _ = app.update(Message::OnlineSearchCompleted {
            seq,
            result: Ok(UnifiedSearchResult {
                query: "obs-studio".to_owned(),
                apps: obs_apps,
                flathub_online: false,
                aur_online: false,
                notices: vec!["Flathub offline".to_owned()],
            }),
        });

        assert!(!app.flathub_online);
        assert!(!app.aur_online);
        assert_eq!(app.visible_apps().len(), 1);
        assert_eq!(app.visible_apps()[0].canonical_key, "obs-studio");

        let _ = app.update(Message::ClearSearch);
        assert_eq!(app.search_query, "");
        assert!(app.search_results.is_none());
    }
}

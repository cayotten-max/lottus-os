//! Core domain models for **`LottusStore`**: categories, source offers, unified apps, and actions.

use lottus_core::{PackageInfo, PackageSource};
use serde::{Deserialize, Serialize};

/// Storefront browsing categories styled after macOS App Store / Big Sur Purple.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum AppCategory {
    /// Games, launchers, Proton/Wine runtimes, overlays.
    Gaming,
    /// IDEs, compilers, editors, containers, Git tools.
    Development,
    /// 3D modeling, video editing, digital painting, CAD.
    Creativity,
    /// Streaming, media players, browsers, communication.
    #[default]
    Multimedia,
    /// Local AI runtimes, system utilities, monitors, kernel tools.
    AiAndSystem,
}

impl AppCategory {
    /// All 5 storefront categories in sidebar presentation order.
    pub const ALL: [Self; 5] = [
        Self::Gaming,
        Self::Development,
        Self::Creativity,
        Self::Multimedia,
        Self::AiAndSystem,
    ];

    /// Localized Portuguese label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Gaming => "Gaming",
            Self::Development => "Desenvolvimento",
            Self::Creativity => "Criatividade",
            Self::Multimedia => "Multimídia",
            Self::AiAndSystem => "IA & Sistema",
        }
    }

    /// Crisp sidebar glyph.
    pub const fn glyph(self) -> &'static str {
        match self {
            Self::Gaming => "🎮",
            Self::Development => "⌘",
            Self::Creativity => "🎨",
            Self::Multimedia => "🎬",
            Self::AiAndSystem => "✦",
        }
    }

    /// Stable storage key for SQLite.
    pub const fn storage_key(self) -> &'static str {
        match self {
            Self::Gaming => "gaming",
            Self::Development => "development",
            Self::Creativity => "creativity",
            Self::Multimedia => "multimedia",
            Self::AiAndSystem => "ai_system",
        }
    }

    /// Parses a persisted SQLite category key.
    pub fn from_storage_key(key: &str) -> Self {
        match key {
            "gaming" => Self::Gaming,
            "development" => Self::Development,
            "creativity" => Self::Creativity,
            "ai_system" => Self::AiAndSystem,
            _ => Self::Multimedia,
        }
    }

    /// Infers a storefront category from `FreeDesktop` categories, package name, and description.
    pub fn infer(raw_categories: &[String], name: &str, summary: &str) -> Self {
        for cat in raw_categories {
            let low = cat.to_ascii_lowercase();
            if low.contains("game") {
                return Self::Gaming;
            }
            if low.contains("develop") || low.contains("ide") {
                return Self::Development;
            }
            if low.contains("graphics") || low.contains("3d") || low.contains("photography") {
                return Self::Creativity;
            }
            if low.contains("system") || low.contains("science") || low.contains("utility") {
                return Self::AiAndSystem;
            }
            if low.contains("audio") || low.contains("video") || low.contains("network") {
                return Self::Multimedia;
            }
        }

        let hay = format!(
            "{} {}",
            name.to_ascii_lowercase(),
            summary.to_ascii_lowercase()
        );
        if hay.contains("game")
            || hay.contains("steam")
            || hay.contains("proton")
            || hay.contains("lutris")
            || hay.contains("heroic")
            || hay.contains("vulkan")
            || hay.contains("fps")
        {
            Self::Gaming
        } else if hay.contains("code")
            || hay.contains("editor")
            || hay.contains("ide")
            || hay.contains("compiler")
            || hay.contains("rust")
            || hay.contains("git")
            || hay.contains("developer")
        {
            Self::Development
        } else if hay.contains("blender")
            || hay.contains("paint")
            || hay.contains("image editor")
            || hay.contains("video editor")
            || hay.contains("3d")
            || hay.contains("krita")
            || hay.contains("gimp")
            || hay.contains("kdenlive")
        {
            Self::Creativity
        } else if hay.contains("llm")
            || hay.contains("ollama")
            || hay.contains("ai ")
            || hay.contains("cuda")
            || hay.contains("kernel")
            || hay.contains("system")
            || hay.contains("runtime")
        {
            Self::AiAndSystem
        } else {
            Self::Multimedia
        }
    }
}

/// Quick source filter pills displayed alongside the unified search bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum SourceFilter {
    /// Show apps from every available repository.
    #[default]
    All,
    /// Only native Arch Official, `Chaotic-AUR`, or `lottus-repo` packages.
    NativeAndChaotic,
    /// Only Flathub (`Flatpak`) packages.
    Flathub,
    /// Only Arch User Repository (`AUR`) packages.
    Aur,
}

impl SourceFilter {
    /// All quick filter pills in toolbar order.
    pub const ALL: [Self; 4] = [Self::All, Self::NativeAndChaotic, Self::Flathub, Self::Aur];

    /// Localized Portuguese button label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "Todas",
            Self::NativeAndChaotic => "Nativo / Chaotic",
            Self::Flathub => "Flathub",
            Self::Aur => "AUR",
        }
    }

    /// Returns `true` when `source` satisfies this filter.
    pub const fn matches(self, source: PackageSource) -> bool {
        match self {
            Self::All => true,
            Self::NativeAndChaotic => matches!(
                source,
                PackageSource::LottusRepo
                    | PackageSource::PacmanOfficial
                    | PackageSource::ChaoticAur
            ),
            Self::Flathub => matches!(source, PackageSource::Flatpak),
            Self::Aur => matches!(source, PackageSource::Aur),
        }
    }
}

/// Installation lifecycle state of a single repository offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum InstallState {
    /// Available to install from upstream.
    #[default]
    Available,
    /// Installed and up to date.
    Installed,
    /// Installed locally with a newer upstream version ready.
    UpdateAvailable,
}

impl InstallState {
    /// Returns `true` when installed locally (either up-to-date or pending update).
    pub const fn is_installed(self) -> bool {
        matches!(self, Self::Installed | Self::UpdateAvailable)
    }

    /// Returns `true` when installed locally and an update is available.
    pub const fn has_update(self) -> bool {
        matches!(self, Self::UpdateAvailable)
    }

    /// Constructs [`InstallState`] from persisted SQLite integer flags.
    pub const fn from_flags(installed: bool, update_available: bool) -> Self {
        match (installed, update_available) {
            (true, true) => Self::UpdateAvailable,
            (true, false) => Self::Installed,
            (false, _) => Self::Available,
        }
    }
}

/// Single repository offer for an application (e.g., `obs-studio` on Arch vs `com.obsproject.Studio` on Flathub).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourcePackage {
    /// Upstream package identifier (`firefox`, `org.mozilla.firefox`, `heroic-games-launcher-bin`).
    pub package_id: String,
    /// Origin repository (`LottusRepo`, `PacmanOfficial`, `ChaoticAur`, `Flatpak`, `Aur`).
    pub source: PackageSource,
    /// Normalized deduplication key grouping equivalent apps across repositories.
    pub canonical_key: String,
    /// Human-readable display name.
    pub name: String,
    /// Concise summary line.
    pub summary: String,
    /// Storefront category.
    pub category: AppCategory,
    /// Latest available version string.
    pub version: String,
    /// Locally installed version string when installed.
    pub installed_version: Option<String>,
    /// Upstream publisher / maintainer name.
    pub developer: String,
    /// Whether this offer comes from a verified publisher or official Arch repo.
    pub verified: bool,
    /// Whether this app appears in the *Explorar (Destaques)* showcase.
    pub featured: bool,
    /// Local installation and update status.
    pub install_state: InstallState,
}

impl SourcePackage {
    /// Returns `true` when this offer is installed locally.
    pub const fn is_installed(&self) -> bool {
        self.install_state.is_installed()
    }

    /// Returns `true` when this offer has a pending update.
    pub const fn has_update(&self) -> bool {
        self.install_state.has_update()
    }

    /// Converts this offer into the canonical [`lottus_core::PackageInfo`] contract type.
    pub fn to_core_package_info(&self) -> PackageInfo {
        PackageInfo {
            id: self.package_id.clone(),
            name: self.name.clone(),
            version: self.version.clone(),
            source: self.source,
            summary: self.summary.clone(),
            installed: self.is_installed(),
        }
    }

    /// Returns the equivalent CLI command to install this specific source offer.
    pub fn install_command(&self) -> String {
        self.source.terminal_install_command(&self.package_id)
    }

    /// Returns the equivalent CLI command to remove this specific source offer.
    pub fn remove_command(&self) -> String {
        self.source.terminal_remove_command(&self.package_id)
    }
}

/// Deduplicated storefront application unifying one or more prioritized [`SourcePackage`] offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnifiedApp {
    /// Canonical deduplication key (e.g., `"obs-studio"`, `"firefox"`).
    pub canonical_key: String,
    /// Primary display title.
    pub name: String,
    /// Best available description.
    pub summary: String,
    /// Primary storefront category.
    pub category: AppCategory,
    /// Developer / upstream publisher.
    pub developer: String,
    /// True if any offer is official or verified.
    pub verified: bool,
    /// True if highlighted in *Explorar*.
    pub featured: bool,
    /// Available repository offers ordered strictly by priority (Native/Chaotic -> Flathub -> AUR).
    pub offers: Vec<SourcePackage>,
}

impl UnifiedApp {
    /// Returns the highest-priority default offer (always present for non-empty unified apps).
    pub fn primary_offer(&self) -> Option<&SourcePackage> {
        self.offers.first()
    }

    /// Returns the currently installed offer if any source is installed.
    pub fn installed_offer(&self) -> Option<&SourcePackage> {
        self.offers.iter().find(|o| o.is_installed())
    }

    /// Returns `true` if any source offer for this app is installed.
    pub fn is_installed(&self) -> bool {
        self.offers.iter().any(SourcePackage::is_installed)
    }

    /// Returns `true` if any installed offer has an update pending.
    pub fn has_update(&self) -> bool {
        self.offers.iter().any(SourcePackage::has_update)
    }

    /// Returns `true` if at least one offer satisfies `filter`.
    pub fn matches_filter(&self, filter: SourceFilter) -> bool {
        self.offers.iter().any(|o| filter.matches(o.source))
    }

    /// Returns the preferred default source index (installed offer if present, else index `0`).
    pub fn default_offer_index(&self) -> usize {
        self.offers
            .iter()
            .position(SourcePackage::is_installed)
            .unwrap_or(0)
    }
}

/// Package lifecycle operation executed through the OS-isolated transaction backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PackageAction {
    /// Download and install package.
    Install,
    /// Upgrade installed package to latest version.
    Update,
    /// Uninstall package cleanly.
    Remove,
}

impl PackageAction {
    /// Portuguese action verb for progress indicators and notifications.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Install => "Instalando",
            Self::Update => "Atualizando",
            Self::Remove => "Removendo",
        }
    }
}

/// Aggregated result of a unified search combining SQLite cache with live Flathub & AUR queries.
#[derive(Debug, Clone)]
pub struct UnifiedSearchResult {
    /// Search query string.
    pub query: String,
    /// Deduplicated apps combining local SQLite cache and live upstream hits.
    pub apps: Vec<UnifiedApp>,
    /// True when the live Flathub API v2 query succeeded.
    pub flathub_online: bool,
    /// True when the live AUR RPC v5 query succeeded.
    pub aur_online: bool,
    /// Non-fatal notices when one or both upstream APIs were offline/unreachable.
    pub notices: Vec<String>,
}

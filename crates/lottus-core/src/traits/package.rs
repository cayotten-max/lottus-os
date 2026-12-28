//! Package management trait isolating Windows dev mocks and Linux `libalpm` + `libflatpak`.

use serde::{Deserialize, Serialize};

use crate::error::CoreResult;

/// Identifies which package management implementation backs a [`PackageBackend`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PackageBackendKind {
    /// In-memory development mock for Windows.
    MockWindows,
    /// Native Linux `libalpm` + `Chaotic-AUR` + `libflatpak` backend.
    AlpmAndFlatpak,
}

/// Upstream origin of a package indexed by `LottusStore`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PackageSource {
    /// Official Arch Linux repositories (`core`, `extra`).
    PacmanOfficial,
    /// Prebuilt `Chaotic-AUR` binary repository.
    ChaoticAur,
    /// Arch User Repository source build.
    Aur,
    /// Flathub / `libflatpak` sandboxed application.
    Flatpak,
    /// First-party `lottus-repo` package.
    LottusRepo,
}

impl PackageSource {
    /// Deduplication priority rank (`0` = highest preference: native/Chaotic-AUR -> Flathub -> AUR).
    pub const fn priority_rank(self) -> u8 {
        match self {
            Self::LottusRepo => 0,
            Self::PacmanOfficial => 1,
            Self::ChaoticAur => 2,
            Self::Flatpak => 3,
            Self::Aur => 4,
        }
    }

    /// Concise human-readable badge label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::LottusRepo => "Lottus Repo",
            Self::PacmanOfficial => "Arch Oficial",
            Self::ChaoticAur => "Chaotic-AUR",
            Self::Flatpak => "Flathub",
            Self::Aur => "AUR",
        }
    }

    /// Stable lowercase key persisted in SQLite (`lottus-store.db`).
    pub const fn storage_key(self) -> &'static str {
        match self {
            Self::LottusRepo => "lottus_repo",
            Self::PacmanOfficial => "pacman_official",
            Self::ChaoticAur => "chaotic_aur",
            Self::Flatpak => "flatpak",
            Self::Aur => "aur",
        }
    }

    /// Parses a persisted SQLite key back into [`PackageSource`].
    pub fn from_storage_key(key: &str) -> Option<Self> {
        match key {
            "lottus_repo" => Some(Self::LottusRepo),
            "pacman_official" => Some(Self::PacmanOfficial),
            "chaotic_aur" => Some(Self::ChaoticAur),
            "flatpak" => Some(Self::Flatpak),
            "aur" => Some(Self::Aur),
            _ => None,
        }
    }

    /// Returns the equivalent CLI install command reinforcing terminal transparency.
    pub fn terminal_install_command(self, package_id: &str) -> String {
        match self {
            Self::LottusRepo | Self::PacmanOfficial | Self::ChaoticAur => {
                format!("sudo pacman -S {package_id}")
            }
            Self::Flatpak => format!("flatpak install flathub {package_id}"),
            Self::Aur => format!("paru -S {package_id}"),
        }
    }

    /// Returns the equivalent CLI remove command.
    pub fn terminal_remove_command(self, package_id: &str) -> String {
        match self {
            Self::LottusRepo | Self::PacmanOfficial | Self::ChaoticAur | Self::Aur => {
                format!("sudo pacman -Rns {package_id}")
            }
            Self::Flatpak => format!("flatpak uninstall {package_id}"),
        }
    }
}

/// Normalized package metadata shared between `LottusStore`, `lottus` CLI, and `lottusd`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageInfo {
    /// Canonical package identifier (e.g., `firefox`, `org.mozilla.firefox`).
    pub id: String,
    /// Display name.
    pub name: String,
    /// Version string.
    pub version: String,
    /// Origin repository or runtime.
    pub source: PackageSource,
    /// Short one-line description.
    pub summary: String,
    /// Whether this package is currently installed locally.
    pub installed: bool,
}

/// OS-isolated package discovery and lock-inspection contract.
pub trait PackageBackend: Send + Sync {
    /// Returns the underlying package backend implementation kind.
    fn backend_kind(&self) -> PackageBackendKind;

    /// Checks whether the native package database lock (`db.lck`) is currently held.
    fn is_database_locked(&self) -> CoreResult<bool>;

    /// Searches packages matching `query` across configured sources.
    fn search(&self, query: &str) -> CoreResult<Vec<PackageInfo>>;

    /// Lists packages currently installed on the system.
    fn list_installed(&self) -> CoreResult<Vec<PackageInfo>>;

    /// Installs `package_id` from `source`.
    fn install(&self, package_id: &str, source: PackageSource) -> CoreResult<()>;

    /// Removes `package_id` from `source`.
    fn remove(&self, package_id: &str, source: PackageSource) -> CoreResult<()>;

    /// Updates `package_id` from `source`.
    fn update(&self, package_id: &str, source: PackageSource) -> CoreResult<()>;
}

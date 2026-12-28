//! OS-isolated standard favorites, storage volumes, default app launcher, and trash bridge.

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "windows")]
pub mod windows;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{FilesError, FilesResult};

/// Semantic category for sidebar favorite shortcuts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FavoriteKind {
    /// User home directory.
    Home,
    /// Desktop folder.
    Desktop,
    /// Downloads folder.
    Downloads,
    /// Documents folder.
    Documents,
    /// Pictures folder.
    Pictures,
    /// Music folder.
    Music,
    /// Projects / developer workspace folder.
    Projects,
}

impl FavoriteKind {
    /// Returns a crisp icon glyph for the Big Sur sidebar.
    pub const fn glyph(self) -> &'static str {
        match self {
            Self::Home => "⌂",
            Self::Desktop => "🖥",
            Self::Downloads => "⬇",
            Self::Documents => "📄",
            Self::Pictures => "🖼",
            Self::Music => "♫",
            Self::Projects => "⌘",
        }
    }
}

/// Pinned quick-access directory displayed in the Big Sur sidebar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FavoritePlace {
    /// Semantic favorite category.
    pub kind: FavoriteKind,
    /// Localized display label (e.g., `"Downloads"`, `"Documentos"`).
    pub label: String,
    /// Resolved directory path.
    pub path: PathBuf,
}

/// Mounted filesystem volume or drive letter shown under *Dispositivos / Unidades*.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VolumeInfo {
    /// Display name (e.g., `"Sistema (C:)"` or `"Raiz (/)"`).
    pub label: String,
    /// Root mount path (`C:\` on Windows, `/` or `/run/media/...` on Linux).
    pub mount_path: PathBuf,
    /// Whether this volume is the primary operating system volume.
    pub is_system: bool,
}

/// Detects the current user's default home directory (`USERPROFILE` on Windows, `HOME` on Linux).
pub fn default_home_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        windows::default_home_dir()
    }

    #[cfg(target_os = "linux")]
    {
        linux::default_home_dir()
    }
}

/// Detects existing standard user favorite directories for the active OS.
pub fn detect_favorites() -> Vec<FavoritePlace> {
    #[cfg(target_os = "windows")]
    {
        windows::detect_favorites()
    }

    #[cfg(target_os = "linux")]
    {
        linux::detect_favorites()
    }
}

/// Detects mounted drives (`C:\`, `D:\`, ...) on Windows or root & mount points on Linux.
pub fn detect_volumes() -> Vec<VolumeInfo> {
    #[cfg(target_os = "windows")]
    {
        windows::detect_volumes()
    }

    #[cfg(target_os = "linux")]
    {
        linux::detect_volumes()
    }
}

/// Opens a file or folder with the operating system's registered default application.
pub fn open_with_default_app(path: &Path) -> FilesResult<()> {
    #[cfg(target_os = "windows")]
    {
        windows::open_with_default_app(path)
    }

    #[cfg(target_os = "linux")]
    {
        linux::open_with_default_app(path)
    }
}

/// Sends a file or folder to the operating system Recycle Bin / `FreeDesktop` Trash.
pub fn move_to_os_trash(path: &Path) -> FilesResult<()> {
    trash::delete(path).map_err(|err| FilesError::TrashFailed {
        path: path.to_path_buf(),
        message: err.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_platform_detects_home_favorites_and_volumes() {
        let home = default_home_dir();
        assert!(!home.as_os_str().is_empty());

        let favs = detect_favorites();
        assert!(favs.first().is_some_and(|f| f.kind == FavoriteKind::Home));

        let volumes = detect_volumes();
        assert!(volumes.iter().any(|v| v.is_system));
    }
}

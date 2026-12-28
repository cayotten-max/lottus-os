//! Cross-platform directory and IPC endpoint resolution for `LottusOS`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::CoreResult;

/// Standard filesystem locations and local IPC endpoint for `LottusOS` apps and `lottusd`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LottusPaths {
    /// Directory storing user configuration files.
    pub config_dir: PathBuf,
    /// Directory storing persistent application data (indexes, libraries, profiles).
    pub data_dir: PathBuf,
    /// Directory storing transient caches (thumbnails, metadata).
    pub cache_dir: PathBuf,
    /// Local IPC endpoint (`\\.\pipe\lottusd` on Windows or `<runtime>/lottusd.sock` on Linux).
    pub ipc_endpoint: String,
}

impl LottusPaths {
    /// Builds `LottusPaths` following Windows directory conventions (`APPDATA` / `LOCALAPPDATA`).
    pub fn for_windows(app_data: &Path, local_app_data: &Path) -> Self {
        Self {
            config_dir: app_data.join("LottusOS").join("config"),
            data_dir: local_app_data.join("LottusOS").join("data"),
            cache_dir: local_app_data.join("LottusOS").join("cache"),
            ipc_endpoint: r"\\.\pipe\lottusd".to_owned(),
        }
    }

    /// Builds `LottusPaths` following Linux XDG Base Directory conventions.
    pub fn for_linux(
        home: &Path,
        xdg_config: Option<&Path>,
        xdg_data: Option<&Path>,
        xdg_cache: Option<&Path>,
        xdg_runtime: Option<&Path>,
    ) -> Self {
        let config_base = xdg_config.map_or_else(|| home.join(".config"), Path::to_path_buf);
        let data_base =
            xdg_data.map_or_else(|| home.join(".local").join("share"), Path::to_path_buf);
        let cache_base = xdg_cache.map_or_else(|| home.join(".cache"), Path::to_path_buf);
        let runtime_prefix = xdg_runtime.map_or_else(
            || "/tmp".to_owned(),
            |dir| dir.to_string_lossy().into_owned(),
        );
        let trimmed = runtime_prefix.trim_end_matches(['/', '\\']);

        Self {
            config_dir: config_base.join("lottus"),
            data_dir: data_base.join("lottus"),
            cache_dir: cache_base.join("lottus"),
            ipc_endpoint: format!("{trimmed}/lottusd.sock"),
        }
    }

    /// Detects standard paths from the active operating system environment.
    #[cfg(target_os = "windows")]
    pub fn detect() -> CoreResult<Self> {
        use std::env;

        use crate::error::PlatformError;

        let app_data = env::var_os("APPDATA")
            .map(PathBuf::from)
            .ok_or(PlatformError::EnvironmentMissing { var: "APPDATA" })?;
        let local_app_data =
            env::var_os("LOCALAPPDATA").map_or_else(|| app_data.clone(), PathBuf::from);

        Ok(Self::for_windows(&app_data, &local_app_data))
    }

    /// Detects standard paths from the active operating system environment.
    #[cfg(target_os = "linux")]
    pub fn detect() -> CoreResult<Self> {
        use std::env;

        use crate::error::PlatformError;

        let home = env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or(PlatformError::EnvironmentMissing { var: "HOME" })?;
        let xdg_config = env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from);
        let xdg_data = env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from);
        let xdg_cache = env::var_os("XDG_CACHE_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from);
        let xdg_runtime = env::var_os("XDG_RUNTIME_DIR")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from);

        Ok(Self::for_linux(
            &home,
            xdg_config.as_deref(),
            xdg_data.as_deref(),
            xdg_cache.as_deref(),
            xdg_runtime.as_deref(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_layout_uses_appdata_and_named_pipe() {
        let paths = LottusPaths::for_windows(
            Path::new(r"C:\Users\dev\AppData\Roaming"),
            Path::new(r"C:\Users\dev\AppData\Local"),
        );

        assert_eq!(
            paths.config_dir,
            PathBuf::from(r"C:\Users\dev\AppData\Roaming")
                .join("LottusOS")
                .join("config")
        );
        assert_eq!(
            paths.data_dir,
            PathBuf::from(r"C:\Users\dev\AppData\Local")
                .join("LottusOS")
                .join("data")
        );
        assert_eq!(
            paths.cache_dir,
            PathBuf::from(r"C:\Users\dev\AppData\Local")
                .join("LottusOS")
                .join("cache")
        );
        assert_eq!(paths.ipc_endpoint, r"\\.\pipe\lottusd");
    }

    #[test]
    fn linux_layout_respects_xdg_defaults_and_overrides() {
        let home = Path::new("/home/lottus");
        let defaults = LottusPaths::for_linux(home, None, None, None, None);

        assert_eq!(defaults.config_dir, home.join(".config").join("lottus"));
        assert_eq!(
            defaults.data_dir,
            home.join(".local").join("share").join("lottus")
        );
        assert_eq!(defaults.cache_dir, home.join(".cache").join("lottus"));
        assert_eq!(defaults.ipc_endpoint, "/tmp/lottusd.sock");

        let custom = LottusPaths::for_linux(
            home,
            Some(Path::new("/etc/xdg/custom")),
            Some(Path::new("/var/lib/custom")),
            Some(Path::new("/var/cache/custom")),
            Some(Path::new("/run/user/1000/")),
        );

        assert_eq!(
            custom.config_dir,
            PathBuf::from("/etc/xdg/custom").join("lottus")
        );
        assert_eq!(
            custom.data_dir,
            PathBuf::from("/var/lib/custom").join("lottus")
        );
        assert_eq!(
            custom.cache_dir,
            PathBuf::from("/var/cache/custom").join("lottus")
        );
        assert_eq!(custom.ipc_endpoint, "/run/user/1000/lottusd.sock");
    }

    #[test]
    fn detect_succeeds_on_host_environment() {
        let paths = LottusPaths::detect().expect("host OS environment should resolve LottusPaths");
        assert_ne!(paths.ipc_endpoint, "");
        assert_ne!(paths.config_dir.as_os_str(), "");
    }
}

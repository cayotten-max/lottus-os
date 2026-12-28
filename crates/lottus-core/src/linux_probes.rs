//! Pure-Rust, `#![forbid(unsafe_code)]` Linux system parsers (`pacman` local DB, `db.lck`,
//! `sysfs` `sched_ext`/`BORE`, and `/sys/class/drm` display connectors).
//!
//! Compiled across all operating systems with injectable filesystem roots so deterministic unit
//! tests verify the exact Linux parsing logic on both Windows Dev and Arch Linux CI.

use std::fs;
use std::path::Path;

use crate::error::{CoreResult, PlatformError};
use crate::traits::{ColorSpace, DisplayInfo, HdrStatus, PackageInfo, PackageSource, SyncFeatures};

/// Default Arch Linux `pacman` database root (`/var/lib/pacman`).
pub const DEFAULT_PACMAN_DB_ROOT: &str = "/var/lib/pacman";

/// Default Linux `sysfs` mount root (`/sys`).
pub const DEFAULT_SYSFS_ROOT: &str = "/sys";

/// Default Linux `procfs` mount root (`/proc`).
pub const DEFAULT_PROCFS_ROOT: &str = "/proc";

/// Parsed package record from an Arch Linux `/var/lib/pacman/local/<pkg>/desc` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacmanLocalPackage {
    /// Package name (`%NAME%`).
    pub name: String,
    /// Package version (`%VERSION%`).
    pub version: String,
    /// One-line summary (`%DESC%`).
    pub description: String,
    /// Installed size in bytes (`%SIZE%`).
    pub size_bytes: u64,
    /// Unix timestamp when the package was installed (`%INSTALLDATE%`).
    pub install_date_epoch: Option<i64>,
}

impl PacmanLocalPackage {
    /// Converts this local `pacman` record into the canonical [`PackageInfo`] contract type.
    pub fn to_package_info(&self) -> PackageInfo {
        PackageInfo {
            id: self.name.clone(),
            name: self.name.clone(),
            version: self.version.clone(),
            source: PackageSource::PacmanOfficial,
            summary: self.description.clone(),
            installed: true,
        }
    }
}

/// Checks whether a `pacman` write lock (`<db_root>/db.lck`) is currently present.
pub fn is_pacman_db_locked(db_root: &Path) -> bool {
    db_root.join("db.lck").exists()
}

/// Parses the contents of a single Arch Linux `/var/lib/pacman/local/*/desc` file.
///
/// Extracts `%NAME%`, `%VERSION%`, `%DESC%`, `%SIZE%`, and `%INSTALLDATE%` cleanly without
/// requiring `libalpm` C bindings or `unsafe` FFI.
pub fn parse_pacman_desc(contents: &str) -> Option<PacmanLocalPackage> {
    let mut section: Option<&str> = None;
    let mut name = String::new();
    let mut version = String::new();
    let mut description = String::new();
    let mut size_bytes: u64 = 0;
    let mut install_date_epoch: Option<i64> = None;

    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            section = None;
            continue;
        }
        if line.starts_with('%') && line.ends_with('%') && line.len() > 2 {
            section = Some(line);
            continue;
        }

        match section {
            Some("%NAME%") if name.is_empty() => line.clone_into(&mut name),
            Some("%VERSION%") if version.is_empty() => line.clone_into(&mut version),
            Some("%DESC%") => {
                if !description.is_empty() {
                    description.push(' ');
                }
                description.push_str(line);
            }
            Some("%SIZE%") => {
                if let Ok(parsed) = line.parse::<u64>() {
                    size_bytes = parsed;
                }
            }
            Some("%INSTALLDATE%") => {
                if let Ok(parsed) = line.parse::<i64>() {
                    install_date_epoch = Some(parsed);
                }
            }
            _ => {}
        }
    }

    if name.is_empty() || version.is_empty() {
        return None;
    }

    Some(PacmanLocalPackage {
        name,
        version,
        description,
        size_bytes,
        install_date_epoch,
    })
}

/// Reads all installed packages from `<db_root>/local/*/desc` sorted alphabetically by name.
///
/// Returns an empty list if `<db_root>/local` does not exist (for example on non-Arch hosts).
pub fn read_pacman_local_db(db_root: &Path) -> CoreResult<Vec<PacmanLocalPackage>> {
    let local_dir = db_root.join("local");
    if !local_dir.is_dir() {
        return Ok(Vec::new());
    }

    let entries = fs::read_dir(&local_dir).map_err(|err| PlatformError::Backend {
        backend: "pacman-local-db",
        message: format!("failed to read {}: {err}", local_dir.display()),
    })?;

    let mut packages = Vec::new();
    for entry in entries.flatten() {
        let desc_path = entry.path().join("desc");
        if !desc_path.is_file() {
            continue;
        }
        if let Ok(raw) = fs::read_to_string(&desc_path)
            && let Some(pkg) = parse_pacman_desc(&raw)
        {
            packages.push(pkg);
        }
    }

    packages.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(packages)
}

/// Validates a package identifier before passing it to `pacman`, `paru`, or `flatpak`.
pub fn validate_package_id(package_id: &str) -> CoreResult<&str> {
    let trimmed = package_id.trim();
    if trimmed.is_empty() || trimmed.starts_with('-') {
        return Err(PlatformError::Backend {
            backend: "linux-packages",
            message: format!("invalid package identifier: `{package_id}`"),
        });
    }
    let valid = trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '+' | '@' | ':'));
    if !valid {
        return Err(PlatformError::Backend {
            backend: "linux-packages",
            message: format!("unsafe characters in package identifier: `{package_id}`"),
        });
    }
    Ok(trimmed)
}

/// Live snapshot parsed from Linux `/sys/kernel/sched_ext/*` and `/proc/sys/kernel/sched_bore`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchedSysfsSnapshot {
    /// Whether `sched_ext` is currently active in the kernel (`state == "enabled"`).
    pub sched_ext_enabled: bool,
    /// Raw BPF scheduler name reported by `/sys/kernel/sched_ext/root/ops`, if loaded.
    pub sched_ext_ops: Option<String>,
    /// Value of `/proc/sys/kernel/sched_bore` (`Some(true)` when `"1"`, `None` if kernel lacks BORE).
    pub bore_enabled: Option<bool>,
    /// Canonical display identifier (`scx_lavd`, `scx_rusty`, `BORE`, or `EEVDF (Linux)`).
    pub active_scheduler: String,
}

/// Reads real Linux `sched_ext` and `BORE` state from `sys_root` (`/sys`) and `proc_root` (`/proc`).
pub fn read_scheduler_sysfs(sys_root: &Path, proc_root: &Path) -> SchedSysfsSnapshot {
    let state_raw = fs::read_to_string(sys_root.join("kernel").join("sched_ext").join("state"))
        .ok()
        .map(|s| s.trim().to_ascii_lowercase());
    let sched_ext_enabled = matches!(state_raw.as_deref(), Some("enabled"));

    let sched_ext_ops = fs::read_to_string(
        sys_root
            .join("kernel")
            .join("sched_ext")
            .join("root")
            .join("ops"),
    )
    .ok()
    .map(|s| s.trim().to_owned())
    .filter(|s| !s.is_empty());

    let bore_enabled = fs::read_to_string(proc_root.join("sys").join("kernel").join("sched_bore"))
        .ok()
        .and_then(|s| match s.trim() {
            "1" => Some(true),
            "0" => Some(false),
            _ => None,
        });

    let active_scheduler = if sched_ext_enabled {
        sched_ext_ops
            .as_deref()
            .map_or_else(|| "sched_ext".to_owned(), normalize_scx_ops_name)
    } else if bore_enabled == Some(true) {
        "BORE".to_owned()
    } else {
        "EEVDF (Linux)".to_owned()
    };

    SchedSysfsSnapshot {
        sched_ext_enabled,
        sched_ext_ops,
        bore_enabled,
        active_scheduler,
    }
}

fn normalize_scx_ops_name(raw: &str) -> String {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("scx_") {
        lower
    } else if lower.contains("lavd") {
        "scx_lavd".to_owned()
    } else if lower.contains("rusty") {
        "scx_rusty".to_owned()
    } else if lower.contains("bpfland") {
        "scx_bpfland".to_owned()
    } else {
        format!("scx_{lower}")
    }
}

/// Parsed display mode from a Linux `/sys/class/drm/card*-*/modes` entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrmConnectorMode {
    /// Horizontal pixels.
    pub width_px: u32,
    /// Vertical pixels.
    pub height_px: u32,
    /// Refresh rate in Hz (inferred cleanly when DRM omits `@Hz`).
    pub refresh_rate_hz: u32,
}

/// Parses a single DRM `modes` line such as `"2560x1440"`, `"3840x2160"`, or `"2560x1440@165"`.
pub fn parse_drm_mode_line(line: &str) -> Option<DrmConnectorMode> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }

    let (res_part, explicit_hz) = if let Some((res, hz_str)) = trimmed.split_once('@') {
        let hz = hz_str
            .trim_end_matches(|c: char| !c.is_ascii_digit())
            .parse::<u32>()
            .ok();
        (res, hz)
    } else if let Some((res, hz_str)) = trimmed.split_once('p') {
        (res, hz_str.parse::<u32>().ok())
    } else {
        (trimmed, None)
    };

    let (w_str, h_str) = res_part
        .split_once('x')
        .or_else(|| res_part.split_once('X'))?;
    let width_px = w_str.parse::<u32>().ok()?;
    let height_px = h_str
        .trim_end_matches(|c: char| !c.is_ascii_digit())
        .parse::<u32>()
        .ok()?;

    if width_px == 0 || height_px == 0 {
        return None;
    }

    let refresh_rate_hz = explicit_hz.unwrap_or(60).max(30);
    Some(DrmConnectorMode {
        width_px,
        height_px,
        refresh_rate_hz,
    })
}

/// Reads connected physical DRM displays from `<sys_root>/class/drm/card*-*`.
///
/// Returns an empty list in headless containers where `/sys/class/drm` has no connected outputs,
/// allowing callers to degrade gracefully without panicking.
pub fn read_drm_displays(sys_root: &Path, wayland_display: Option<&str>) -> Vec<DisplayInfo> {
    let drm_dir = sys_root.join("class").join("drm");
    let Ok(entries) = fs::read_dir(&drm_dir) else {
        return Vec::new();
    };

    let mut connector_dirs: Vec<(String, std::path::PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let dir_name = entry.file_name().to_string_lossy().into_owned();
        if !dir_name.starts_with("card") {
            continue;
        }
        let Some((card_prefix, connector_id)) = dir_name.split_once('-') else {
            continue;
        };
        if !card_prefix[4..].chars().all(|c| c.is_ascii_digit()) || connector_id.is_empty() {
            continue;
        }
        connector_dirs.push((connector_id.to_owned(), entry.path()));
    }

    connector_dirs.sort_by(|a, b| a.0.cmp(&b.0));

    let wayland_active = wayland_display.is_some_and(|w| !w.trim().is_empty());
    let mut displays = Vec::new();
    let mut cursor_x: i32 = 0;

    for (connector_id, path) in connector_dirs {
        let status = fs::read_to_string(path.join("status"))
            .ok()
            .map(|s| s.trim().to_ascii_lowercase());
        if status.as_deref() != Some("connected") {
            continue;
        }

        let preferred_mode = fs::read_to_string(path.join("modes"))
            .ok()
            .and_then(|raw| raw.lines().find_map(parse_drm_mode_line))
            .unwrap_or(DrmConnectorMode {
                width_px: 1920,
                height_px: 1080,
                refresh_rate_hz: 60,
            });

        let vrr_capable =
            fs::read_to_string(path.join("vrr_capable")).is_ok_and(|v| v.trim() == "1");
        let is_4k = preferred_mode.width_px >= 3840;
        let is_primary = displays.is_empty();
        let session_tag = if wayland_active { "Wayland/DRM" } else { "DRM" };

        displays.push(DisplayInfo {
            id: connector_id.clone(),
            name: format!("{connector_id} ({session_tag})"),
            width_px: preferred_mode.width_px,
            height_px: preferred_mode.height_px,
            refresh_rate_hz: preferred_mode.refresh_rate_hz,
            scale_percent: if is_4k { 150 } else { 100 },
            vrr_enabled: vrr_capable,
            sdr_brightness_nits: 220,
            position_x: cursor_x,
            position_y: 0,
            color_space: ColorSpace::Srgb,
            hdr: if is_4k {
                HdrStatus::SupportedDisabled
            } else {
                HdrStatus::Unsupported
            },
            sync: SyncFeatures {
                explicit_sync: wayland_active,
                direct_scanout: wayland_active,
            },
            is_primary,
        });

        cursor_x = cursor_x.saturating_add(i32::try_from(preferred_mode.width_px).unwrap_or(1920));
    }

    displays
}

/// Checks safely whether the current Linux process has effective UID `0` by reading `/proc/self/status`
/// (pure Rust, zero `unsafe` FFI).
pub fn is_effective_root_from_proc(proc_root: &Path) -> bool {
    let Ok(status) = fs::read_to_string(proc_root.join("self").join("status")) else {
        return false;
    };
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("Uid:") {
            let mut fields = rest.split_whitespace();
            let _real = fields.next();
            if let Some(effective) = fields.next() {
                return effective == "0";
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

    fn temp_probe_dir(tag: &str) -> PathBuf {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "lottus_core_probe_{}_{}_{}",
            std::process::id(),
            seq,
            tag
        ));
        fs::create_dir_all(&dir).expect("create probe temp dir");
        dir
    }

    #[test]
    fn pacman_desc_parser_and_db_lck_detection_work_in_temp_dir() {
        let root = temp_probe_dir("pacman");
        let firefox_dir = root.join("local").join("firefox-134.0-1");
        let obs_dir = root.join("local").join("obs-studio-31.0-1");
        fs::create_dir_all(&firefox_dir).expect("mkdir firefox");
        fs::create_dir_all(&obs_dir).expect("mkdir obs");

        fs::write(
            firefox_dir.join("desc"),
            "%NAME%\nfirefox\n\n%VERSION%\n134.0-1\n\n%DESC%\nFast, Private & Safe Web Browser\n\n%SIZE%\n256000000\n\n%INSTALLDATE%\n1735000000\n",
        )
        .expect("write firefox desc");
        fs::write(
            obs_dir.join("desc"),
            "%NAME%\nobs-studio\n\n%VERSION%\n31.0.1-1\n\n%DESC%\nFree, open source software for live streaming\n\n%SIZE%\n128000000\n",
        )
        .expect("write obs desc");

        assert!(!is_pacman_db_locked(&root));
        fs::write(root.join("db.lck"), b"").expect("create db.lck");
        assert!(is_pacman_db_locked(&root));

        let pkgs = read_pacman_local_db(&root).expect("read pacman local db");
        assert_eq!(pkgs.len(), 2);
        assert_eq!(pkgs[0].name, "firefox");
        assert_eq!(pkgs[0].version, "134.0-1");
        assert_eq!(pkgs[0].description, "Fast, Private & Safe Web Browser");
        assert_eq!(pkgs[0].size_bytes, 256_000_000);
        assert_eq!(pkgs[0].install_date_epoch, Some(1_735_000_000));
        assert_eq!(pkgs[1].name, "obs-studio");

        let info = pkgs[0].to_package_info();
        assert!(info.installed);
        assert_eq!(info.source, PackageSource::PacmanOfficial);

        assert!(validate_package_id("firefox").is_ok());
        assert!(validate_package_id("org.mozilla.firefox").is_ok());
        assert!(validate_package_id("-rf").is_err());
        assert!(validate_package_id("foo;rm -rf /").is_err());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn sysfs_scheduler_probe_detects_sched_ext_bore_and_default_eevdf() {
        let root = temp_probe_dir("sched");
        let sys_root = root.join("sys");
        let proc_root = root.join("proc");

        // 1. sched_ext enabled with lavd
        let scx_root = sys_root.join("kernel").join("sched_ext").join("root");
        fs::create_dir_all(&scx_root).expect("mkdir scx");
        fs::write(sys_root.join("kernel/sched_ext/state"), "enabled\n").expect("write state");
        fs::write(scx_root.join("ops"), "lavd_1.0.8\n").expect("write ops");

        let snap = read_scheduler_sysfs(&sys_root, &proc_root);
        assert!(snap.sched_ext_enabled);
        assert_eq!(snap.active_scheduler, "scx_lavd");

        // 2. sched_ext disabled + BORE enabled via procfs
        fs::write(sys_root.join("kernel/sched_ext/state"), "disabled\n").expect("disable scx");
        fs::create_dir_all(proc_root.join("sys/kernel")).expect("mkdir proc");
        fs::write(proc_root.join("sys/kernel/sched_bore"), "1\n").expect("enable bore");

        let bore_snap = read_scheduler_sysfs(&sys_root, &proc_root);
        assert!(!bore_snap.sched_ext_enabled);
        assert_eq!(bore_snap.bore_enabled, Some(true));
        assert_eq!(bore_snap.active_scheduler, "BORE");

        // 3. BORE disabled -> Linux EEVDF default
        fs::write(proc_root.join("sys/kernel/sched_bore"), "0\n").expect("disable bore");
        let default_snap = read_scheduler_sysfs(&sys_root, &proc_root);
        assert_eq!(default_snap.active_scheduler, "EEVDF (Linux)");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn drm_sysfs_probe_parses_connected_dual_monitors_and_skips_disconnected() {
        let root = temp_probe_dir("drm");
        let drm = root.join("class").join("drm");

        let dp1 = drm.join("card0-DP-1");
        let hdmi1 = drm.join("card0-HDMI-A-1");
        let dp2 = drm.join("card0-DP-2");
        fs::create_dir_all(&dp1).expect("mkdir DP-1");
        fs::create_dir_all(&hdmi1).expect("mkdir HDMI-A-1");
        fs::create_dir_all(&dp2).expect("mkdir DP-2");

        fs::write(dp1.join("status"), "connected\n").expect("status");
        fs::write(dp1.join("modes"), "2560x1440@165\n1920x1080@60\n").expect("modes");
        fs::write(dp1.join("vrr_capable"), "1\n").expect("vrr");

        fs::write(hdmi1.join("status"), "connected\n").expect("status");
        fs::write(hdmi1.join("modes"), "3840x2160\n").expect("modes");

        fs::write(dp2.join("status"), "disconnected\n").expect("status");

        let displays = read_drm_displays(&root, Some("wayland-0"));
        assert_eq!(displays.len(), 2);
        assert_eq!(displays[0].id, "DP-1");
        assert_eq!(displays[0].width_px, 2560);
        assert_eq!(displays[0].height_px, 1440);
        assert_eq!(displays[0].refresh_rate_hz, 165);
        assert!(displays[0].is_primary);
        assert!(displays[0].vrr_enabled);
        assert!(displays[0].sync.explicit_sync);

        assert_eq!(displays[1].id, "HDMI-A-1");
        assert_eq!(displays[1].width_px, 3840);
        assert_eq!(displays[1].height_px, 2160);
        assert_eq!(displays[1].position_x, 2560);
        assert_eq!(displays[1].scale_percent, 150);
        assert!(matches!(displays[1].hdr, HdrStatus::SupportedDisabled));

        let _ = fs::remove_dir_all(&root);
    }
}

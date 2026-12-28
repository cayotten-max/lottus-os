//! Pure-Rust, `#![forbid(unsafe_code)]` Linux system parsers (`pacman` local DB, `db.lck`,
//! `sysfs` `sched_ext`/`BORE`, and `/sys/class/drm` display connectors).
//!
//! Compiled across all operating systems with injectable filesystem roots so deterministic unit
//! tests verify the exact Linux parsing logic on both Windows Dev and Arch Linux CI.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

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

/// Official Rule 4 guardrail notice stating that `gpu-unlock` stays deferred until Phase 7.
pub const GPU_UNLOCK_PHASE7_NOTICE: &str =
    "Reservado para Fase 7 (após boot real Linux — Regra 4 do AI_ROADMAP.md)";

/// Kernel preemption model detected from `/proc/cmdline` and `/proc/version`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KernelPreemptMode {
    /// Full low-latency preemption (`PREEMPT` / `preempt=full`).
    Full,
    /// Dynamic runtime-selectable preemption (`PREEMPT_DYNAMIC`).
    Dynamic,
    /// Voluntary preemption (`PREEMPT_VOLUNTARY` / `preempt=voluntary`).
    Voluntary,
    /// Server / non-preemptible (`PREEMPT_NONE` / `preempt=none`).
    None,
    /// Preemption model could not be determined (e.g., Windows Dev host).
    Unknown,
}

impl KernelPreemptMode {
    /// Human-readable label shown in `lottus kernel` and `lottus status`.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Full => "PREEMPT (Full)",
            Self::Dynamic => "PREEMPT_DYNAMIC",
            Self::Voluntary => "PREEMPT_VOLUNTARY",
            Self::None => "PREEMPT_NONE",
            Self::Unknown => "Desconhecido",
        }
    }
}

/// Structured Linux kernel diagnostic snapshot parsed from `/proc`, `/sys`, and `/dev/ntsync`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KernelInfo {
    /// Kernel release string (`/proc/sys/kernel/osrelease`, e.g., `6.14.11-1-lottus`).
    pub os_release: String,
    /// Full kernel version banner (`/proc/version`).
    pub version_string: String,
    /// Active kernel boot command line (`/proc/cmdline`).
    pub cmdline: String,
    /// `true` when running the custom `linux-lottus` kernel.
    pub is_lottus_kernel: bool,
    /// Detected preemption model (`PREEMPT_DYNAMIC`, `PREEMPT`, etc.).
    pub preempt_mode: KernelPreemptMode,
    /// Active CPU scheduler identifier (`scx_lavd`, `scx_rusty`, `BORE`, `EEVDF (Linux)`).
    pub active_scheduler: String,
    /// `true` when `sched_ext` sysfs interface (`/sys/kernel/sched_ext/state`) is present.
    pub sched_ext_available: bool,
    /// `BORE` scheduler procfs state (`Some(true)` = enabled, `Some(false)` = disabled, `None` = absent).
    pub bore_enabled: Option<bool>,
    /// `true` when kernel `NTSYNC` device node (`/dev/ntsync`) exists.
    pub ntsync_available: bool,
    /// Explicit Rule 4 reminder that `gpu-unlock` is reserved for Phase 7.
    pub gpu_unlock_status: String,
}

impl KernelInfo {
    /// Formats a concise one-line Portuguese kernel summary for `lottus status`.
    pub fn summary_line(&self) -> String {
        let flavor = if self.is_lottus_kernel {
            "linux-lottus"
        } else if self.os_release.starts_with("Windows") {
            "Windows Dev"
        } else {
            "Linux Genérico"
        };
        let ntsync = if self.ntsync_available {
            "NTSYNC OK"
        } else {
            "NTSYNC ausente"
        };
        format!(
            "{} [{}] • {} • {} • {ntsync}",
            self.os_release,
            flavor,
            self.preempt_mode.label(),
            self.active_scheduler
        )
    }
}

/// Probes Linux kernel identity, preemption, `sched_ext`, `BORE`, and `/dev/ntsync` from an
/// injectable filesystem `root` (e.g., `Path::new("/")` on Linux or a temp directory in tests).
pub fn probe_kernel_info_from_root(root: &Path) -> KernelInfo {
    let proc_root = root.join("proc");
    let sys_root = root.join("sys");
    let dev_ntsync = root.join("dev").join("ntsync");

    let os_release = fs::read_to_string(proc_root.join("sys").join("kernel").join("osrelease"))
        .map_or_else(|_| "unknown".to_owned(), |s| s.trim().to_owned());
    let version_string = fs::read_to_string(proc_root.join("version"))
        .map_or_else(|_| String::new(), |s| s.trim().to_owned());
    let cmdline = fs::read_to_string(proc_root.join("cmdline"))
        .map_or_else(|_| String::new(), |s| s.trim().to_owned());

    let sched = read_scheduler_sysfs(&sys_root, &proc_root);
    let sched_ext_available = sys_root
        .join("kernel")
        .join("sched_ext")
        .join("state")
        .exists()
        || sched.sched_ext_enabled;
    let ntsync_available = dev_ntsync.exists();

    let is_lottus_kernel = os_release.to_ascii_lowercase().contains("lottus")
        || version_string.to_ascii_lowercase().contains("lottus");
    let preempt_mode = detect_preempt_mode(&version_string, &cmdline);

    KernelInfo {
        os_release,
        version_string,
        cmdline,
        is_lottus_kernel,
        preempt_mode,
        active_scheduler: sched.active_scheduler,
        sched_ext_available,
        bore_enabled: sched.bore_enabled,
        ntsync_available,
        gpu_unlock_status: GPU_UNLOCK_PHASE7_NOTICE.to_owned(),
    }
}

/// Probes the current host kernel cleanly across platforms.
///
/// - On **Linux**, inspects real `/proc`, `/sys`, and `/dev/ntsync`.
/// - On **Windows**, returns a structured Windows development host descriptor without panicking.
pub fn probe_host_kernel_info() -> KernelInfo {
    #[cfg(target_os = "linux")]
    {
        probe_kernel_info_from_root(Path::new("/"))
    }

    #[cfg(target_os = "windows")]
    {
        KernelInfo {
            os_release: "Windows Dev Host (alvo: linux-lottus 6.14.11)".to_owned(),
            version_string: "Ambiente de desenvolvimento Windows Nativo (sem kernel Linux ativo)"
                .to_owned(),
            cmdline: String::new(),
            is_lottus_kernel: false,
            preempt_mode: KernelPreemptMode::Unknown,
            active_scheduler: "Simulado (Windows Dev)".to_owned(),
            sched_ext_available: false,
            bore_enabled: None,
            ntsync_available: false,
            gpu_unlock_status: GPU_UNLOCK_PHASE7_NOTICE.to_owned(),
        }
    }
}

fn detect_preempt_mode(version_string: &str, cmdline: &str) -> KernelPreemptMode {
    for token in cmdline.split_whitespace() {
        if let Some(val) = token.strip_prefix("preempt=") {
            return match val.to_ascii_lowercase().as_str() {
                "full" => KernelPreemptMode::Full,
                "voluntary" => KernelPreemptMode::Voluntary,
                "none" => KernelPreemptMode::None,
                _ => KernelPreemptMode::Dynamic,
            };
        }
    }

    let upper = version_string.to_ascii_uppercase();
    if upper.contains("PREEMPT_DYNAMIC") {
        KernelPreemptMode::Dynamic
    } else if upper.contains("PREEMPT_VOLUNTARY") {
        KernelPreemptMode::Voluntary
    } else if upper.contains("PREEMPT_NONE") {
        KernelPreemptMode::None
    } else if upper.contains("PREEMPT") {
        KernelPreemptMode::Full
    } else {
        KernelPreemptMode::Unknown
    }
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

    #[test]
    fn kernel_probe_identifies_linux_lottus_versus_generic_linux_from_synthetic_proc() {
        // 1. Custom linux-lottus kernel with PREEMPT_DYNAMIC, sched_ext, BORE, and /dev/ntsync
        let lottus_root = temp_probe_dir("kernel_lottus");
        fs::create_dir_all(lottus_root.join("proc/sys/kernel")).expect("mkdir proc");
        fs::create_dir_all(lottus_root.join("sys/kernel/sched_ext/root")).expect("mkdir scx");
        fs::create_dir_all(lottus_root.join("dev")).expect("mkdir dev");

        fs::write(
            lottus_root.join("proc/sys/kernel/osrelease"),
            "6.14.11-1-lottus\n",
        )
        .expect("osrelease");
        fs::write(
            lottus_root.join("proc/version"),
            "Linux version 6.14.11-1-lottus (lottus@lottus-os) #1 SMP PREEMPT_DYNAMIC\n",
        )
        .expect("version");
        fs::write(
            lottus_root.join("proc/cmdline"),
            "root=UUID=1234 rw quiet splash preempt=full\n",
        )
        .expect("cmdline");
        fs::write(lottus_root.join("proc/sys/kernel/sched_bore"), "1\n").expect("bore");
        fs::write(lottus_root.join("sys/kernel/sched_ext/state"), "enabled\n").expect("scx state");
        fs::write(
            lottus_root.join("sys/kernel/sched_ext/root/ops"),
            "scx_lavd\n",
        )
        .expect("scx ops");
        fs::write(lottus_root.join("dev/ntsync"), "").expect("ntsync");

        let info = probe_kernel_info_from_root(&lottus_root);
        assert!(info.is_lottus_kernel);
        assert_eq!(info.os_release, "6.14.11-1-lottus");
        assert_eq!(info.preempt_mode, KernelPreemptMode::Full);
        assert!(info.sched_ext_available);
        assert_eq!(info.bore_enabled, Some(true));
        assert!(info.ntsync_available);
        assert_eq!(info.active_scheduler, "scx_lavd");
        assert!(info.gpu_unlock_status.contains("Fase 7"));
        assert!(info.summary_line().contains("linux-lottus"));
        assert!(info.summary_line().contains("NTSYNC OK"));

        // 2. Generic stock kernel without sched_ext, BORE, or /dev/ntsync
        let generic_root = temp_probe_dir("kernel_generic");
        fs::create_dir_all(generic_root.join("proc/sys/kernel")).expect("mkdir generic proc");
        fs::write(
            generic_root.join("proc/sys/kernel/osrelease"),
            "6.12.10-arch1-1\n",
        )
        .expect("generic osrelease");
        fs::write(
            generic_root.join("proc/version"),
            "Linux version 6.12.10-arch1-1 (archlinux) #1 SMP PREEMPT_DYNAMIC\n",
        )
        .expect("generic version");
        fs::write(
            generic_root.join("proc/cmdline"),
            "root=/dev/nvme0n1p2 rw\n",
        )
        .expect("generic cmdline");

        let generic = probe_kernel_info_from_root(&generic_root);
        assert!(!generic.is_lottus_kernel);
        assert_eq!(generic.preempt_mode, KernelPreemptMode::Dynamic);
        assert!(!generic.sched_ext_available);
        assert_eq!(generic.bore_enabled, None);
        assert!(!generic.ntsync_available);
        assert_eq!(generic.active_scheduler, "EEVDF (Linux)");
        assert!(generic.summary_line().contains("Linux Genérico"));

        let _ = fs::remove_dir_all(&lottus_root);
        let _ = fs::remove_dir_all(&generic_root);
    }

    #[test]
    fn shipped_linux_lottus_packaging_recipe_enforces_kconfig_headers_and_rule4() {
        let pkg_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("packaging")
            .join("kernel")
            .join("linux-lottus");

        let pkgbuild = fs::read_to_string(pkg_dir.join("PKGBUILD")).expect("read PKGBUILD");
        let kconfig =
            fs::read_to_string(pkg_dir.join("lottus.kconfig")).expect("read lottus.kconfig");
        let udev = fs::read_to_string(pkg_dir.join("99-lottus-ntsync.rules"))
            .expect("read 99-lottus-ntsync.rules");
        let modules_load = fs::read_to_string(pkg_dir.join("lottus-ntsync.conf"))
            .expect("read lottus-ntsync.conf");
        let sysctl = fs::read_to_string(pkg_dir.join("99-lottus-performance.conf"))
            .expect("read 99-lottus-performance.conf");
        let preset = fs::read_to_string(pkg_dir.join("linux-lottus.preset"))
            .expect("read linux-lottus.preset");

        // Split package + DKMS headers + x86-64-v3 compiler flags + merge_config.sh
        assert!(pkgbuild.contains("pkgname=('linux-lottus' 'linux-lottus-headers')"));
        assert!(pkgbuild.contains("package_linux-lottus()"));
        assert!(pkgbuild.contains("package_linux-lottus-headers()"));
        assert!(pkgbuild.contains("-march=x86-64-v3"));
        assert!(pkgbuild.contains("scripts/kconfig/merge_config.sh -m"));
        assert!(pkgbuild.contains("olddefconfig"));

        // Mandatory kconfig symbols
        for required in [
            "CONFIG_X86_64_VERSION=3",
            "CONFIG_HZ_1000=y",
            "CONFIG_PREEMPT=y",
            "CONFIG_PREEMPT_DYNAMIC=y",
            "CONFIG_TICK_CPU_ACCOUNTING=y",
            "CONFIG_NO_HZ_FULL=y",
            "CONFIG_SCHED_CLASS_EXT=y",
            "CONFIG_NTSYNC=y",
            "CONFIG_ZRAM=m",
            "CONFIG_ZSTD_COMPRESS=y",
            "CONFIG_TCP_CONG_BBR=y",
            "CONFIG_DEFAULT_BBR=y",
            "CONFIG_DRM_SIMPLEDRM=y",
            "CONFIG_FB_EFI=y",
        ] {
            assert!(
                kconfig.lines().any(|line| line.trim() == required),
                "missing mandatory symbol `{required}` in packaging/kernel/linux-lottus/lottus.kconfig"
            );
        }

        // System tuning & initramfs preset checks
        assert!(udev.contains("KERNEL==\"ntsync\""));
        assert!(udev.contains("MODE=\"0666\"") || udev.contains("TAG+=\"uaccess\""));
        assert!(modules_load.lines().any(|line| line.trim() == "ntsync"));
        assert!(sysctl.contains("vm.max_map_count = 2147483642"));
        assert!(sysctl.contains("net.ipv4.tcp_congestion_control = bbr"));
        assert!(sysctl.contains("net.core.default_qdisc = fq"));
        assert!(sysctl.contains("vm.swappiness = 10"));
        assert!(sysctl.contains("kernel.nmi_watchdog = 0"));
        assert!(preset.contains("ALL_kver=\"/boot/vmlinuz-linux-lottus\""));
        assert!(preset.contains("initramfs-linux-lottus.img"));

        // Rule 4 audit: ZERO gpu-unlock references anywhere in packaging/kernel/linux-lottus/
        for (name, content) in [
            ("PKGBUILD", &pkgbuild),
            ("lottus.kconfig", &kconfig),
            ("99-lottus-ntsync.rules", &udev),
            ("lottus-ntsync.conf", &modules_load),
            ("99-lottus-performance.conf", &sysctl),
            ("linux-lottus.preset", &preset),
        ] {
            let lower = content.to_ascii_lowercase();
            assert!(
                !lower.contains("gpu-unlock")
                    && !lower.contains("gpu_unlock")
                    && !lower.contains("gpu unlock"),
                "Rule 4 violation: prohibited gpu-unlock reference in {name}"
            );
        }
    }

    #[test]
    fn shipped_boot_theme_enforces_plymouth_grub_greeter_lf_and_rule4() {
        let boot_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("packaging")
            .join("boot");

        let plymouth_conf = fs::read_to_string(boot_dir.join("plymouth/plymouthd.conf"))
            .expect("read plymouthd.conf");
        let plymouth_meta = fs::read_to_string(boot_dir.join("plymouth/lottus/lottus.plymouth"))
            .expect("read lottus.plymouth");
        let plymouth_script = fs::read_to_string(boot_dir.join("plymouth/lottus/lottus.script"))
            .expect("read lottus.script");
        let grub_default =
            fs::read_to_string(boot_dir.join("grub/grub.default")).expect("read grub.default");
        let grub_theme = fs::read_to_string(boot_dir.join("grub/themes/lottus/theme.txt"))
            .expect("read grub theme.txt");
        let greetd_live = fs::read_to_string(boot_dir.join("greeter/greetd-live.toml"))
            .expect("read greetd-live.toml");

        assert!(plymouth_conf.contains("Theme=lottus"));
        assert!(plymouth_conf.contains("ShowDelay=0"));
        assert!(plymouth_meta.contains("ModuleName=script"));
        assert!(plymouth_script.contains("Window.SetBackgroundTopColor"));
        assert!(plymouth_script.contains("LottusOS"));
        assert!(boot_dir.join("plymouth/lottus/logo.png").is_file());
        assert!(boot_dir.join("plymouth/lottus/progress-bg.png").is_file());
        assert!(boot_dir.join("plymouth/lottus/progress-bar.png").is_file());
        assert!(boot_dir.join("grub/themes/lottus/background.png").is_file());

        assert!(grub_default.contains("quiet splash"));
        assert!(grub_default.contains("nvidia_drm.modeset=1 nvidia_drm.fbdev=1"));
        assert!(grub_default.contains("/boot/grub/themes/lottus/theme.txt"));
        assert!(grub_theme.contains("#0B0714"));
        assert!(grub_theme.contains("#8B5CF6"));
        assert!(greetd_live.contains("/usr/bin/lottus-session"));

        for (name, content) in [
            ("plymouthd.conf", &plymouth_conf),
            ("lottus.plymouth", &plymouth_meta),
            ("lottus.script", &plymouth_script),
            ("grub.default", &grub_default),
            ("theme.txt", &grub_theme),
            ("greetd-live.toml", &greetd_live),
        ] {
            assert!(!content.contains('\r'), "CRLF found in {name}");
            let lower = content.to_ascii_lowercase();
            assert!(
                !lower.contains("gpu-unlock") && !lower.contains("gpu_unlock"),
                "Rule 4 violation in {name}"
            );
        }
    }

    #[test]
    fn shipped_archiso_profile_enforces_kms_packages_bootmodes_lf_and_rule4() {
        let iso_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("iso");
        let prof = iso_root.join("profile");

        let profiledef =
            fs::read_to_string(prof.join("profiledef.sh")).expect("read profiledef.sh");
        let pacman_conf = fs::read_to_string(prof.join("pacman.conf")).expect("read pacman.conf");
        let packages =
            fs::read_to_string(prof.join("packages.x86_64")).expect("read packages.x86_64");
        let grub_cfg = fs::read_to_string(prof.join("grub/grub.cfg")).expect("read grub.cfg");
        let mkinit = fs::read_to_string(prof.join("airootfs/etc/mkinitcpio.conf.d/lottus.conf"))
            .expect("read mkinitcpio lottus.conf");
        let modprobe = fs::read_to_string(prof.join("airootfs/etc/modprobe.d/nvidia-lottus.conf"))
            .expect("read nvidia-lottus.conf");
        let preset =
            fs::read_to_string(prof.join("airootfs/etc/systemd/system-preset/90-lottus.preset"))
                .expect("read 90-lottus.preset");
        let stage_sh = fs::read_to_string(iso_root.join("scripts/stage-lottus-payload.sh"))
            .expect("read stage-lottus-payload.sh");

        assert!(profiledef.contains("iso_name=\"lottusos\""));
        assert!(profiledef.contains("LOTTUSOS_"));
        assert!(profiledef.contains("uefi.grub"));
        assert!(profiledef.contains("zstd"));
        assert!(
            pacman_conf.contains("[core]")
                && pacman_conf.contains("[extra]")
                && pacman_conf.contains("[multilib]")
        );
        assert!(pacman_conf.contains("[lottus-repo]"));

        for pkg in [
            "linux-firmware",
            "nvidia-open-dkms",
            "nvidia-utils",
            "egl-wayland",
            "pipewire",
            "wireplumber",
            "wayland",
            "plymouth",
            "grub",
            "networkmanager",
            "zram-generator",
            "btrfs-progs",
            "flatpak",
            "niri",
            "greetd",
        ] {
            assert!(
                packages.lines().any(|l| l.trim() == pkg),
                "missing package `{pkg}` in iso/profile/packages.x86_64"
            );
        }

        assert!(grub_cfg.contains("LottusOS (4K HDR / NVIDIA Wayland)"));
        assert!(grub_cfg.contains("LottusOS (Safe Graphics / nomodeset)"));
        assert!(grub_cfg.contains("quiet splash"));
        assert!(grub_cfg.contains("nvidia_drm.modeset=1 nvidia_drm.fbdev=1"));
        assert!(mkinit.contains("nvidia nvidia_modeset nvidia_uvm nvidia_drm"));
        assert!(mkinit.contains("plymouth"));
        assert!(modprobe.contains("options nvidia_drm modeset=1 fbdev=1"));
        assert!(preset.contains("enable lottusd.service"));
        assert!(preset.contains("enable greetd.service"));

        for (name, content) in [
            ("profiledef.sh", &profiledef),
            ("pacman.conf", &pacman_conf),
            ("packages.x86_64", &packages),
            ("grub.cfg", &grub_cfg),
            ("mkinitcpio lottus.conf", &mkinit),
            ("nvidia-lottus.conf", &modprobe),
            ("90-lottus.preset", &preset),
            ("stage-lottus-payload.sh", &stage_sh),
        ] {
            assert!(!content.contains('\r'), "CRLF found in {name}");
            let lower = content.to_ascii_lowercase();
            assert!(
                !lower.contains("gpu-unlock") && !lower.contains("gpu_unlock"),
                "Rule 4 violation in {name}"
            );
        }
    }
}

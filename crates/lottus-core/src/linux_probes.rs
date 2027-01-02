//! Pure-Rust, `#![forbid(unsafe_code)]` Linux system parsers (`pacman` local DB, `db.lck`,
//! `sysfs` `sched_ext`/`BORE`, and `/sys/class/drm` display connectors).
//!
//! Compiled across all operating systems with injectable filesystem roots so deterministic unit
//! tests verify the exact Linux parsing logic on both Windows Dev and Arch Linux CI.

use std::fs;
use std::path::{Path, PathBuf};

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

/// Severity level for an individual `lottus doctor` first-boot hardware diagnostic check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DoctorSeverity {
    /// Check passed completely on real hardware or live runtime.
    Pass,
    /// Running under Windows development mode (native Linux check activates on live boot).
    DevMode,
    /// Non-fatal warning or optional fallback active (e.g., headless CI or missing optional tool).
    Warn,
    /// Critical subsystem unavailable or misconfigured.
    Fail,
}

impl DoctorSeverity {
    /// Concise badge tag shown in human-readable `lottus doctor` reports.
    pub const fn tag(self) -> &'static str {
        match self {
            Self::Pass => "OK",
            Self::DevMode => "DEV",
            Self::Warn => "AVISO",
            Self::Fail => "FALHA",
        }
    }
}

/// Single diagnostic check inside a [`DoctorReport`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoctorCheck {
    /// Stable machine key (`kernel`, `video_wayland`, `displays`, `audio`, `daemon_ipc`, `gaming_stack`).
    pub id: String,
    /// Human-readable pillar title.
    pub pillar: String,
    /// Resulting severity.
    pub severity: DoctorSeverity,
    /// Short one-line result summary.
    pub summary: String,
    /// Extended diagnostic detail or remediation hint.
    pub detail: String,
}

/// Complete deterministic hardware & Live Boot diagnostic report produced by `lottus doctor`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoctorReport {
    /// Official OS name (`LottusOS`).
    pub os_name: String,
    /// Release codename (`Obsidian Lotus`).
    pub codename: String,
    /// Host operating system (`"linux"` or `"windows"`).
    pub platform_os: String,
    /// `true` when booted inside the `ArchISO` live environment (`/run/archiso` or `lottus-live`).
    pub is_live_iso: bool,
    /// Aggregate severity across all checks.
    pub overall_status: DoctorSeverity,
    /// Count of checks in [`DoctorSeverity::Pass`].
    pub pass_count: usize,
    /// Count of checks in [`DoctorSeverity::Warn`].
    pub warn_count: usize,
    /// Count of checks in [`DoctorSeverity::Fail`].
    pub fail_count: usize,
    /// Ordered list of the 6 first-boot hardware & session diagnostic pillars.
    pub checks: Vec<DoctorCheck>,
}

impl DoctorReport {
    /// Recomputes `pass_count`, `warn_count`, `fail_count`, and `overall_status` from `checks`.
    pub fn recompute_totals(&mut self) {
        self.pass_count = self
            .checks
            .iter()
            .filter(|c| c.severity == DoctorSeverity::Pass)
            .count();
        self.warn_count = self
            .checks
            .iter()
            .filter(|c| c.severity == DoctorSeverity::Warn)
            .count();
        self.fail_count = self
            .checks
            .iter()
            .filter(|c| c.severity == DoctorSeverity::Fail)
            .count();

        self.overall_status = if self.fail_count > 0 {
            DoctorSeverity::Fail
        } else if self.warn_count > 0 {
            DoctorSeverity::Warn
        } else if self
            .checks
            .iter()
            .any(|c| c.severity == DoctorSeverity::DevMode)
        {
            DoctorSeverity::DevMode
        } else {
            DoctorSeverity::Pass
        };
    }

    /// Looks up a mutable diagnostic check by stable `id`.
    pub fn check_mut(&mut self, id: &str) -> Option<&mut DoctorCheck> {
        self.checks.iter_mut().find(|c| c.id == id)
    }
}

/// Probes all 6 first-boot Linux hardware & session pillars against an injectable filesystem `root`.
///
/// Works deterministically on both Windows Dev and headless Arch Linux CI without ever panicking.
pub fn probe_first_boot_pillars_from_root(
    root: &Path,
    wayland_display: Option<&str>,
    xdg_runtime_dir: Option<&Path>,
    path_dirs: &[PathBuf],
) -> DoctorReport {
    let kernel = probe_kernel_info_from_root(root);
    let is_live_iso = root.join("run/archiso").exists()
        || fs::read_to_string(root.join("etc/hostname"))
            .is_ok_and(|h| h.trim().eq_ignore_ascii_case("lottus-live"));

    let wayland_disp = wayland_display
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let wayland_sock = wayland_disp
        .as_deref()
        .is_some_and(|d| xdg_runtime_dir.is_some_and(|rt| rt.join(d).exists()));

    let displays = read_drm_displays(&root.join("sys"), wayland_disp.as_deref());
    let early_kms_param = fs::read_to_string(root.join("sys/module/nvidia_drm/parameters/modeset"))
        .is_ok_and(|v| matches!(v.trim(), "Y" | "y" | "1"))
        || kernel.cmdline.contains("nvidia_drm.modeset=1")
        || root.join("etc/modprobe.d/nvidia-lottus.conf").is_file();

    let pipewire_ok = xdg_runtime_dir.is_some_and(|rt| rt.join("pipewire-0").exists())
        || root.join("run/user/1000/pipewire-0").exists();

    let ipc_sock_ok = root.join("run/lottus/lottusd.sock").exists()
        || xdg_runtime_dir.is_some_and(|rt| rt.join("lottus/lottusd.sock").exists());

    let umu_ok = path_dirs.iter().any(|d| d.join("umu-run").is_file());
    let vulkan_icds = count_vulkan_icds(&root.join("usr/share/vulkan/icd.d"));

    let checks = vec![
        build_kernel_doctor_check(&kernel),
        build_video_doctor_check(wayland_disp.as_deref(), wayland_sock, early_kms_param, displays.len()),
        build_displays_doctor_check(&displays),
        DoctorCheck {
            id: "audio".to_owned(),
            pillar: "4. Audio (PipeWire)".to_owned(),
            severity: if pipewire_ok {
                DoctorSeverity::Pass
            } else {
                DoctorSeverity::Warn
            },
            summary: if pipewire_ok {
                "Socket PipeWire ativo (pipewire-0)".to_owned()
            } else {
                "Socket PipeWire ausente (ambiente headless ou sessao ainda nao iniciada)".to_owned()
            },
            detail: "Stack esperado: pipewire + wireplumber + pipewire-pulse (bit-perfect ready)."
                .to_owned(),
        },
        DoctorCheck {
            id: "daemon_ipc".to_owned(),
            pillar: "5. Daemon lottusd & IPC".to_owned(),
            severity: if ipc_sock_ok {
                DoctorSeverity::Pass
            } else {
                DoctorSeverity::Warn
            },
            summary: if ipc_sock_ok {
                "Socket IPC do lottusd presente".to_owned()
            } else {
                "Socket IPC do lottusd nao encontrado".to_owned()
            },
            detail: "Inicie com `systemctl start lottusd` (Linux) ou `cargo run -p lottusd` (Windows Dev)."
                .to_owned(),
        },
        DoctorCheck {
            id: "gaming_stack".to_owned(),
            pillar: "6. Pacotes & Gaming Stack (umu-run / Vulkan ICD)".to_owned(),
            severity: if vulkan_icds > 0 && umu_ok {
                DoctorSeverity::Pass
            } else {
                DoctorSeverity::Warn
            },
            summary: format!(
                "Vulkan ICDs: {vulkan_icds} • umu-run: {}",
                if umu_ok { "Pronto" } else { "Ausente" }
            ),
            detail: "Verifica /usr/share/vulkan/icd.d/*.json (nvidia_icd.json) e umu-run no PATH."
                .to_owned(),
        },
    ];

    let mut report = DoctorReport {
        os_name: crate::OS_NAME.to_owned(),
        codename: crate::OS_CODENAME.to_owned(),
        platform_os: "linux".to_owned(),
        is_live_iso,
        overall_status: DoctorSeverity::Pass,
        pass_count: 0,
        warn_count: 0,
        fail_count: 0,
        checks,
    };
    report.recompute_totals();
    report
}

/// Probes host hardware pillars cleanly for `lottus doctor` on both Linux and Windows Dev.
pub fn probe_host_doctor_base() -> DoctorReport {
    #[cfg(target_os = "linux")]
    {
        let wayland_display = std::env::var("WAYLAND_DISPLAY").ok();
        let xdg_runtime_dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
        let path_dirs: Vec<PathBuf> = std::env::var_os("PATH")
            .map(|raw| std::env::split_paths(&raw).collect())
            .unwrap_or_default();
        probe_first_boot_pillars_from_root(
            Path::new("/"),
            wayland_display.as_deref(),
            xdg_runtime_dir.as_deref(),
            &path_dirs,
        )
    }

    #[cfg(target_os = "windows")]
    {
        let checks = vec![
            DoctorCheck {
                id: "kernel".to_owned(),
                pillar: "1. Kernel, NTSYNC & Escalonador".to_owned(),
                severity: DoctorSeverity::DevMode,
                summary: "Windows Dev Host (alvo: linux-lottus 6.14.11 + NTSYNC + sched_ext)"
                    .to_owned(),
                detail: "Sondas /proc, /sys/kernel/sched_ext e /dev/ntsync ativam automaticamente no Linux Live."
                    .to_owned(),
            },
            DoctorCheck {
                id: "video_wayland".to_owned(),
                pillar: "2. Video NVIDIA & Wayland Early KMS".to_owned(),
                severity: DoctorSeverity::DevMode,
                summary: "Modo Windows Dev (Wayland + nvidia_drm.modeset=1 ativos no Live USB)"
                    .to_owned(),
                detail: "Telemetria NVML da RTX 3060 enriquecida via lottusd quando conectado."
                    .to_owned(),
            },
            DoctorCheck {
                id: "displays".to_owned(),
                pillar: "3. Monitores (4K HDR / 2 Monitores)".to_owned(),
                severity: DoctorSeverity::DevMode,
                summary: "Perfil 2 Monitores 4K HDR 165Hz (Simulado Windows Dev)".to_owned(),
                detail: "No boot real Linux, le /sys/class/drm/card*-* e compositor Wayland."
                    .to_owned(),
            },
            DoctorCheck {
                id: "audio".to_owned(),
                pillar: "4. Audio (PipeWire)".to_owned(),
                severity: DoctorSeverity::DevMode,
                summary: "Windows WASAPI Dev (PipeWire bit-perfect ativo no Linux Live)".to_owned(),
                detail: "Socket $XDG_RUNTIME_DIR/pipewire-0 verificado automaticamente no Linux."
                    .to_owned(),
            },
            DoctorCheck {
                id: "daemon_ipc".to_owned(),
                pillar: "5. Daemon lottusd & IPC".to_owned(),
                severity: DoctorSeverity::Warn,
                summary: "Aguardando confirmacao IPC do daemon lottusd".to_owned(),
                detail: "Inicie com `cargo run -p lottusd` no Windows Dev.".to_owned(),
            },
            DoctorCheck {
                id: "gaming_stack".to_owned(),
                pillar: "6. Pacotes & Gaming Stack (umu-run / Vulkan ICD)".to_owned(),
                severity: DoctorSeverity::DevMode,
                summary: "Windows Dev (umu-run, Proton-CachyOS e Vulkan ICD ativos no Linux)"
                    .to_owned(),
                detail: "Use `lottus game stack` para detalhes completos por componente.".to_owned(),
            },
        ];

        let mut report = DoctorReport {
            os_name: crate::OS_NAME.to_owned(),
            codename: crate::OS_CODENAME.to_owned(),
            platform_os: "windows".to_owned(),
            is_live_iso: false,
            overall_status: DoctorSeverity::DevMode,
            pass_count: 0,
            warn_count: 0,
            fail_count: 0,
            checks,
        };
        report.recompute_totals();
        report
    }
}

fn build_kernel_doctor_check(kernel: &KernelInfo) -> DoctorCheck {
    let ok = kernel.ntsync_available || kernel.sched_ext_available || kernel.is_lottus_kernel;
    DoctorCheck {
        id: "kernel".to_owned(),
        pillar: "1. Kernel, NTSYNC & Escalonador".to_owned(),
        severity: if ok {
            DoctorSeverity::Pass
        } else {
            DoctorSeverity::Warn
        },
        summary: kernel.summary_line(),
        detail: format!(
            "sched_ext: {} • BORE: {} • NTSYNC: {}",
            if kernel.sched_ext_available {
                "OK"
            } else {
                "Ausente"
            },
            match kernel.bore_enabled {
                Some(true) => "Ativo",
                Some(false) => "Inativo",
                None => "Ausente",
            },
            if kernel.ntsync_available {
                "OK"
            } else {
                "Ausente"
            }
        ),
    }
}

fn build_video_doctor_check(
    wayland_disp: Option<&str>,
    wayland_sock: bool,
    early_kms: bool,
    drm_count: usize,
) -> DoctorCheck {
    let severity = if wayland_sock && early_kms {
        DoctorSeverity::Pass
    } else {
        DoctorSeverity::Warn
    };
    DoctorCheck {
        id: "video_wayland".to_owned(),
        pillar: "2. Video NVIDIA & Wayland Early KMS".to_owned(),
        severity,
        summary: format!(
            "Wayland: {} • Early KMS: {} • Conectores DRM: {drm_count}",
            if wayland_sock {
                wayland_disp.unwrap_or("ativo")
            } else {
                "inativo/headless"
            },
            if early_kms { "Ativo" } else { "Nao detectado" }
        ),
        detail: "Verifica WAYLAND_DISPLAY, /sys/class/drm e nvidia_drm.modeset=1.".to_owned(),
    }
}

fn build_displays_doctor_check(displays: &[DisplayInfo]) -> DoctorCheck {
    let has_4k = displays.iter().any(|d| d.width_px >= 3840);
    let summary = if displays.is_empty() {
        "Nenhum conector DRM conectado (ambiente headless/CI)".to_owned()
    } else {
        let names: Vec<String> = displays
            .iter()
            .map(|d| {
                format!(
                    "{} ({}x{}@{}Hz)",
                    d.id, d.width_px, d.height_px, d.refresh_rate_hz
                )
            })
            .collect();
        format!(
            "{} monitor(es) detectado(s){} — {}",
            displays.len(),
            if has_4k { " [4K]" } else { "" },
            names.join(", ")
        )
    };
    DoctorCheck {
        id: "displays".to_owned(),
        pillar: "3. Monitores (4K HDR / 2 Monitores)".to_owned(),
        severity: if displays.is_empty() {
            DoctorSeverity::Warn
        } else {
            DoctorSeverity::Pass
        },
        summary,
        detail: "Leitura direta de /sys/class/drm/card*-*/{status,modes,vrr_capable}.".to_owned(),
    }
}

fn count_vulkan_icds(icd_dir: &Path) -> usize {
    let Ok(entries) = fs::read_dir(icd_dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|e| {
            e.path()
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
        })
        .count()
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
        assert!(plymouth_script.contains("title.png"));
        assert!(plymouth_script.contains("subtitle.png"));
        assert!(
            !plymouth_script.contains("Image.Text"),
            "lottus.script must use pre-rendered PNGs instead of Image.Text in initramfs"
        );
        assert!(boot_dir.join("plymouth/lottus/logo.png").is_file());
        assert!(boot_dir.join("plymouth/lottus/title.png").is_file());
        assert!(boot_dir.join("plymouth/lottus/subtitle.png").is_file());
        assert!(boot_dir.join("plymouth/lottus/progress-bg.png").is_file());
        assert!(boot_dir.join("plymouth/lottus/progress-bar.png").is_file());
        assert!(boot_dir.join("grub/themes/lottus/background.png").is_file());

        assert!(grub_default.contains("quiet splash nowatchdog"));
        assert!(grub_default.contains("nvidia_drm.modeset=1 nvidia_drm.fbdev=1"));
        assert!(!grub_default.contains("gpu_unlock"));
        assert!(!grub_default.contains("mitigations=off"));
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
                "Prohibited gpu-unlock reference in {name}"
            );
        }
    }

    const REQUIRED_LIVE_ISO_PACKAGES: &[&str] = &[
        "base",
        "systemd-sysvcompat",
        "cachyos-keyring",
        "cachyos-mirrorlist",
        "linux-cachyos",
        "linux-cachyos-headers",
        "linux-lts",
        "linux-lts-headers",
        "scx-scheds",
        "cpupower",
        "mkinitcpio",
        "mkinitcpio-archiso",
        "linux-firmware",
        "dkms",
        "clang",
        "llvm",
        "lld",
        "nvidia-open-dkms",
        "nvidia-utils",
        "egl-wayland",
        "egl-gbm",
        "plasma-desktop",
        "plasma-wayland-protocols",
        "kscreen",
        "plasma-nm",
        "plasma-pa",
        "bluedevil",
        "dolphin",
        "gwenview",
        "konsole",
        "sddm",
        "firefox",
        "elisa",
        "haruna",
        "pipewire",
        "wireplumber",
        "easyeffects",
        "steam",
        "cachyos-gaming-meta",
        "gamemode",
        "mangohud",
        "goverlay",
        "gamescope",
        "libva-nvidia-driver",
        "pacman-contrib",
        "archlinux-appstream-data",
        "power-profiles-daemon",
        "xdg-desktop-portal-gtk",
        "dconf",
        "wayland",
        "plymouth",
        "grub",
        "networkmanager",
        "ufw",
        "zram-generator",
        "btrfs-progs",
        "snapper",
        "snap-pac",
        "grub-btrfs",
        "inotify-tools",
        "flatpak",
        "noto-fonts",
        "noto-fonts-emoji",
        "ttf-dejavu",
        "ttf-liberation",
        "ttf-jetbrains-mono-nerd",
    ];

    #[test]
    fn shipped_archiso_profile_enforces_kms_packages_bootmodes_lf_and_rule4() {
        let iso_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../iso");
        let prof = iso_root.join("profile");

        let profiledef =
            fs::read_to_string(prof.join("profiledef.sh")).expect("read profiledef.sh");
        let pacman_conf = fs::read_to_string(prof.join("pacman.conf")).expect("read pacman.conf");
        let packages =
            fs::read_to_string(prof.join("packages.x86_64")).expect("read packages.x86_64");
        let modprobe = fs::read_to_string(prof.join("airootfs/etc/modprobe.d/nvidia-lottus.conf"))
            .expect("read nvidia-lottus.conf");
        let preset =
            fs::read_to_string(prof.join("airootfs/etc/systemd/system-preset/90-lottus.preset"))
                .expect("read 90-lottus.preset");
        let stage_sh = fs::read_to_string(iso_root.join("scripts/stage-lottus-payload.sh"))
            .expect("read stage-lottus-payload.sh");
        let os_release = fs::read_to_string(prof.join("airootfs/etc/os-release"))
            .expect("read airootfs/etc/os-release");
        let lottus_release = fs::read_to_string(prof.join("airootfs/etc/lottus-release"))
            .expect("read airootfs/etc/lottus-release");

        assert!(profiledef.contains("iso_name=\"lottusos\""));
        assert!(profiledef.contains("iso_version=\"1.0.0\""));
        assert!(profiledef.contains("LottusOS 1.0 Obsidian"));
        assert!(profiledef.contains("[\"/etc/shadow\"]=\"0:0:400\""));
        assert!(os_release.contains("VERSION_ID=\"1.0.0\""));
        assert!(os_release.contains("PRETTY_NAME=\"LottusOS 1.0 Obsidian\""));
        assert!(lottus_release.contains("LOTTUS_VERSION=\"1.0.0\""));
        assert!(!os_release.contains('\r') && !lottus_release.contains('\r'));
        assert!(profiledef.contains("LOTTUSOS_"));
        assert!(profiledef.contains("uefi.grub"));
        assert!(profiledef.contains("zstd"));
        assert!(
            pacman_conf.contains("[cachyos]")
                && pacman_conf.contains("Include = /etc/pacman.d/cachyos-mirrorlist")
                && !pacman_conf.contains("[cachyos-v3]")
                && !pacman_conf.contains("[cachyos-v4]")
                && pacman_conf.contains("[core]")
                && pacman_conf.contains("[extra]")
                && pacman_conf.contains("[multilib]")
                && pacman_conf.contains("[lottus-repo]")
        );
        let live_pacman =
            fs::read_to_string(prof.join("airootfs/etc/pacman.conf")).expect("live pacman.conf");
        assert!(
            live_pacman.contains("[cachyos]")
                && !live_pacman.contains("[cachyos-v3]")
                && !live_pacman.contains("[cachyos-v4]")
                && !live_pacman.contains('\r')
        );

        for pkg in REQUIRED_LIVE_ISO_PACKAGES {
            assert!(
                packages.lines().any(|l| l.trim() == *pkg),
                "missing package `{pkg}` in iso/profile/packages.x86_64"
            );
        }

        // Architectural rule: NO GNOME, Niri, Hyprland, greetd, tuned-ppd conflict, or stock `linux` kernel in default Live ISO
        for forbidden in [
            "gnome-shell",
            "gdm",
            "niri",
            "hyprland",
            "greetd",
            "linux",
            "tuned-ppd",
        ] {
            assert!(
                !packages.lines().any(|l| l.trim() == forbidden),
                "prohibited default package `{forbidden}` found in iso/profile/packages.x86_64"
            );
        }

        assert!(modprobe.contains("options nvidia_drm modeset=1 fbdev=1"));
        assert!(preset.contains("enable lottusd.service"));
        assert!(preset.contains("enable sddm.service"));
        assert!(preset.contains("enable lottus-font-cache.service"));
        assert!(preset.contains("enable lottus-pacman-init.service"));
        assert!(preset.contains("enable lottus-performance.service"));
        assert!(preset.contains("enable power-profiles-daemon.service"));
        assert!(preset.contains("enable ufw.service"));
        assert!(preset.contains("disable systemd-firstboot.service"));
        assert!(preset.contains("disable scx.service"));
        assert!(!preset.contains("greetd.service"));

        // Architecture guardrail: ZERO gpu-unlock anywhere in the LottusOS ISO base
        for (name, content) in [
            ("profiledef.sh", &profiledef),
            ("pacman.conf", &pacman_conf),
            ("packages.x86_64", &packages),
            ("nvidia-lottus.conf", &modprobe),
            ("90-lottus.preset", &preset),
            ("stage-lottus-payload.sh", &stage_sh),
        ] {
            assert!(!content.contains('\r'), "CRLF found in {name}");
            let lower = content.to_ascii_lowercase();
            assert!(
                !lower.contains("gpu-unlock") && !lower.contains("gpu_unlock"),
                "Prohibited gpu-unlock reference in {name}"
            );
        }
    }

    #[test]
    fn shipped_archiso_profile_enforces_udev_hooks_ventoy_loopback_and_unlocked_root() {
        let prof = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../iso/profile");
        let read = |rel: &str| fs::read_to_string(prof.join(rel)).expect(rel);

        let cachy_preset = read("airootfs/etc/mkinitcpio.d/linux-cachyos.preset");
        let lts_preset = read("airootfs/etc/mkinitcpio.d/linux-lts.preset");
        let mkinit = read("airootfs/etc/mkinitcpio.conf.d/lottus.conf");
        let shadow = read("airootfs/etc/shadow");
        let vconsole = read("airootfs/etc/vconsole.conf");

        // Old single-kernel linux.preset must be gone; both dual-kernel presets must point to lottus.conf
        assert!(!prof.join("airootfs/etc/mkinitcpio.d/linux.preset").exists());
        for (name, preset_txt, expected_img) in [
            (
                "linux-cachyos.preset",
                &cachy_preset,
                "/boot/initramfs-linux-cachyos.img",
            ),
            (
                "linux-lts.preset",
                &lts_preset,
                "/boot/initramfs-linux-lts.img",
            ),
        ] {
            assert!(
                !preset_txt.lines().any(|l| {
                    let t = l.trim();
                    !t.starts_with('#')
                        && matches!(
                            t,
                            "archiso_config=\"/etc/mkinitcpio.conf\""
                                | "archiso_config='/etc/mkinitcpio.conf'"
                                | "ALL_config=\"/etc/mkinitcpio.conf\""
                        )
                }),
                "{name} must never point to stock /etc/mkinitcpio.conf"
            );
            assert!(
                preset_txt.contains("archiso_config=\"/etc/mkinitcpio.conf.d/lottus.conf\""),
                "{name}"
            );
            assert!(preset_txt.contains(expected_img), "{name}");
        }
        assert!(mkinit.contains("nvidia nvidia_modeset nvidia_uvm nvidia_drm"));

        // Hooks: udev + archiso + archiso_loop_mnt (NOT systemd / autodetect)
        let hooks_line = mkinit
            .lines()
            .find(|l| l.trim_start().starts_with("HOOKS="))
            .expect("HOOKS= line in lottus.conf");
        let hooks: Vec<&str> = hooks_line
            .trim_start_matches("HOOKS=")
            .trim_matches(|c| matches!(c, '(' | ')' | '"' | '\''))
            .split_whitespace()
            .collect();
        for req in [
            "base",
            "udev",
            "microcode",
            "modconf",
            "kms",
            "plymouth",
            "keyboard",
            "block",
            "archiso",
            "archiso_loop_mnt",
            "filesystems",
        ] {
            assert!(hooks.contains(&req), "missing hook `{req}` in {hooks_line}");
        }
        for bad in ["systemd", "autodetect", "sd-vconsole", "consolefont"] {
            assert!(!hooks.contains(&bad), "prohibited hook `{bad}`");
        }

        // Root emergency shell must stay unlocked in Live ISO
        assert!(shadow.lines().any(|l| l.starts_with("root::")));
        assert!(vconsole.contains("KEYMAP="));

        for (name, content) in [
            ("linux-cachyos.preset", &cachy_preset),
            ("linux-lts.preset", &lts_preset),
            ("lottus.conf", &mkinit),
            ("shadow", &shadow),
            ("vconsole.conf", &vconsole),
        ] {
            assert!(!content.contains('\r'), "CRLF found in {name}");
        }
    }

    #[test]
    fn shipped_bootloaders_enforce_dual_kernel_cachyos_lts_and_no_mitigations_off() {
        let prof = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../iso/profile");
        let read = |rel: &str| fs::read_to_string(prof.join(rel)).expect(rel);

        let grub_cfg = read("grub/grub.cfg");
        let loopback_cfg = read("grub/loopback.cfg");
        let syslinux_cfg = read("syslinux/archiso_sys-linux.cfg");

        // GRUB, Ventoy loopback & Syslinux entries (CachyOS Gaming, LTS Recovery, Debug/Verbose, Safe Graphics)
        for (name, cfg) in [
            ("grub.cfg", &grub_cfg),
            ("loopback.cfg", &loopback_cfg),
            ("archiso_sys-linux.cfg", &syslinux_cfg),
        ] {
            for needle in [
                "LottusOS (CachyOS Gaming — 4K HDR / NVIDIA Wayland)",
                "LottusOS LTS (Recuperação / Estável)",
                "LottusOS (Debug / Verbose - sem quiet splash)",
                "LottusOS (Safe Graphics / nomodeset)",
                "vmlinuz-linux-cachyos",
                "initramfs-linux-cachyos.img",
                "vmlinuz-linux-lts",
                "initramfs-linux-lts.img",
                "nvidia_drm.modeset=1 nvidia_drm.fbdev=1",
                "nowatchdog",
            ] {
                assert!(cfg.contains(needle), "missing `{needle}` in {name}");
            }
            assert!(
                !cfg.contains("gpu_unlock"),
                "gpu_unlock forbidden in {name}"
            );
            assert!(
                !cfg.contains("mitigations=off"),
                "mitigations=off forbidden in {name}"
            );
            assert!(!cfg.contains('\r'), "CRLF found in {name}");
        }
        assert!(grub_cfg.contains("quiet splash"));
        assert!(!grub_cfg.contains("%ARCHISO_SEARCH_FILENAME%"));
        assert!(loopback_cfg.contains("search --no-floppy --set=archiso_img_dev"));
        assert!(loopback_cfg.contains("probe --set archiso_img_dev_uuid"));
        assert!(loopback_cfg.contains("img_dev=UUID=${archiso_img_dev_uuid}"));
        assert!(loopback_cfg.contains("img_loop=\"${iso_path}\""));
    }

    #[test]
    fn first_boot_doctor_probes_all_six_pillars_on_synthetic_live_iso_root() {
        let root = temp_probe_dir("doctor_live");
        let rt_dir = root.join("run/user/1000");
        let bin_dir = root.join("usr/bin");

        fs::create_dir_all(root.join("run/archiso")).expect("archiso marker");
        fs::create_dir_all(root.join("run/lottus")).expect("lottus run");
        fs::create_dir_all(root.join("proc/sys/kernel")).expect("proc");
        fs::create_dir_all(root.join("sys/kernel/sched_ext/root")).expect("scx");
        fs::create_dir_all(root.join("sys/module/nvidia_drm/parameters")).expect("nv");
        fs::create_dir_all(root.join("sys/class/drm/card0-DP-1")).expect("dp1");
        fs::create_dir_all(root.join("sys/class/drm/card0-HDMI-A-1")).expect("hdmi1");
        fs::create_dir_all(root.join("dev")).expect("dev");
        fs::create_dir_all(root.join("usr/share/vulkan/icd.d")).expect("icd");
        fs::create_dir_all(&rt_dir).expect("xdg runtime");
        fs::create_dir_all(&bin_dir).expect("bin");

        fs::write(root.join("proc/sys/kernel/osrelease"), "6.14.11-1-lottus\n").expect("osrel");
        fs::create_dir_all(root.join("usr/lib/modules/6.14.11-1-lottus/build")).expect("headers");
        fs::create_dir_all(root.join("etc/modprobe.d")).expect("modprobe");
        fs::write(
            root.join("proc/version"),
            "Linux 6.14.11-1-lottus PREEMPT_DYNAMIC\n",
        )
        .expect("ver");
        fs::write(
            root.join("proc/cmdline"),
            "quiet splash nowatchdog nvidia_drm.modeset=1\n",
        )
        .expect("cmd");
        fs::write(root.join("sys/kernel/sched_ext/state"), "enabled\n").expect("scx");
        fs::write(root.join("sys/kernel/sched_ext/root/ops"), "scx_lavd\n").expect("ops");
        fs::write(root.join("dev/ntsync"), "").expect("ntsync");
        fs::write(root.join("sys/module/nvidia_drm/parameters/modeset"), "Y\n").expect("kms");
        fs::write(root.join("sys/class/drm/card0-DP-1/status"), "connected\n").expect("s1");
        fs::write(
            root.join("sys/class/drm/card0-DP-1/modes"),
            "3840x2160@165\n",
        )
        .expect("m1");
        fs::write(
            root.join("sys/class/drm/card0-HDMI-A-1/status"),
            "connected\n",
        )
        .expect("s2");
        fs::write(
            root.join("sys/class/drm/card0-HDMI-A-1/modes"),
            "2560x1440@165\n",
        )
        .expect("m2");
        fs::write(rt_dir.join("wayland-0"), "sock").expect("wayland");
        fs::write(rt_dir.join("pipewire-0"), "sock").expect("pw");
        fs::write(root.join("run/lottus/lottusd.sock"), "sock").expect("ipc");
        fs::write(root.join("usr/share/vulkan/icd.d/nvidia_icd.json"), "{}").expect("nv icd");
        fs::write(bin_dir.join("umu-run"), "#!/bin/sh\n").expect("umu");

        let report =
            probe_first_boot_pillars_from_root(&root, Some("wayland-0"), Some(&rt_dir), &[bin_dir]);
        assert!(report.is_live_iso);
        assert_eq!(report.checks.len(), 6);
        assert_eq!(report.pass_count, 6);
        assert_eq!(report.fail_count, 0);
        assert_eq!(report.overall_status, DoctorSeverity::Pass);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn shipped_archiso_profiledef_declares_executable_permissions_for_all_lottus_binaries() {
        let profiledef = fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../iso/profile/profiledef.sh"),
        )
        .expect("read profiledef.sh");

        for exec_bin in [
            "/usr/bin/lottusd",
            "/usr/bin/lottus",
            "/usr/bin/lottus-store",
            "/usr/bin/lottus-store-backend",
            "/usr/lib/lottus/lottus-store-pkexec-helper",
            "/usr/local/bin/lottus-first-boot-check",
            "/usr/local/bin/lottus-install-sf-rounded",
            "/usr/local/bin/lottus-enable-x86-64-v3",
            "/usr/local/bin/lottus-apply-performance",
            "/usr/share/lottus/system-templates/ufw-lottus-rules.sh",
        ] {
            let entry = format!("[\"{exec_bin}\"]=\"0:0:755\"");
            assert!(
                profiledef.contains(&entry),
                "missing `{entry}` in iso/profile/profiledef.sh (mkarchiso resets unlisted files to 0644)"
            );
        }
    }

    #[test]
    fn shipped_stage1_cleanup_ksplash_timezone_and_anti_breakage_are_valid() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let read = |rel: &str| fs::read_to_string(root.join(rel)).expect(rel);

        let ksplash = read("packaging/plasma/skel/.config/ksplashrc");
        let defaults =
            read("packaging/plasma/look-and-feel/org.lottus.obsidian.desktop/contents/defaults");
        let layout_js = read(
            "packaging/plasma/look-and-feel/org.lottus.obsidian.desktop/contents/layouts/org.kde.plasma.desktop-layout.js",
        );
        let tmpfiles = read("iso/profile/airootfs/etc/tmpfiles.d/lottus-live.conf");
        let locale_conf = read("iso/profile/airootfs/etc/locale.conf");
        let ufw_conf = read("iso/profile/airootfs/etc/ufw/ufw.conf");
        let stage_sh = read("iso/scripts/stage-lottus-payload.sh");
        let v3_helper = read("packaging/system/lottus-enable-x86-64-v3");
        let snapper_tpl = read("packaging/system-templates/snapper-root.conf");
        let grub_btrfs_tpl = read("packaging/system-templates/grub-btrfs.conf");
        let ufw_tpl = read("packaging/system-templates/ufw-lottus-rules.sh");
        let mirrorlist = read("packaging/pacman/cachyos-mirrorlist");

        // 1. No KDE splash branding
        assert!(ksplash.contains("Engine=none") && ksplash.contains("Theme=None"));
        assert!(defaults.contains("[ksplashrc][KSplash]") && defaults.contains("Engine=none"));
        assert!(tmpfiles.contains("/home/lottus/.config/ksplashrc"));

        // 2. Timezone / systemd-firstboot prompt eliminated
        assert!(locale_conf.contains("LANG="));
        assert!(stage_sh.contains("ln -snf /usr/share/zoneinfo/UTC"));
        assert!(stage_sh.contains(
            "ln -snf /dev/null \"${AIROOTFS}/etc/systemd/system/systemd-firstboot.service\""
        ));

        // 3. Duplicated Rust GUI apps excluded from default dock, desktop, and active launchers
        for dup in [
            "lottus-control.desktop",
            "lottus-fps.desktop",
            "lottus-music.desktop",
            "lottus-view.desktop",
            "lottus-files.desktop",
        ] {
            assert!(!layout_js.contains(dup), "dock must exclude {dup}");
            assert!(!tmpfiles.contains(dup), "tmpfiles must exclude {dup}");
            assert!(
                !root.join("packaging/desktop").join(dup).exists(),
                "active desktop must exclude {dup}"
            );
            assert!(
                root.join("packaging/desktop/legacy").join(dup).is_file(),
                "legacy backup missing {dup}"
            );
        }
        assert!(
            root.join("packaging/desktop/lottus-store.desktop")
                .is_file()
        );
        assert!(layout_js.contains("applications:lottus-store.desktop"));
        assert!(layout_js.contains("applications:systemsettings.desktop"));

        // 4. Anti-breakage templates, UFW baseline, CachyOS mirrorlist & x86-64-v3 helper
        assert!(ufw_conf.contains("ENABLED=yes"));
        assert!(
            v3_helper.contains("--dry-run")
                && v3_helper.contains("x86-64-v3 (supported, searched)")
        );
        assert!(v3_helper.contains("avx2"));
        assert!(snapper_tpl.contains("FSTYPE=\"btrfs\""));
        assert!(grub_btrfs_tpl.contains("GRUB_BTRFS_SUBMENUNAME="));
        assert!(
            ufw_tpl.contains("ufw default deny incoming")
                && ufw_tpl.contains("ufw default allow outgoing")
        );
        assert!(mirrorlist.contains("https://cdn77.cachyos.org/repo/$arch/$repo"));

        for (name, txt) in [
            ("ksplashrc", &ksplash),
            ("locale.conf", &locale_conf),
            ("ufw.conf", &ufw_conf),
            ("lottus-enable-x86-64-v3", &v3_helper),
            ("snapper-root.conf", &snapper_tpl),
            ("grub-btrfs.conf", &grub_btrfs_tpl),
            ("ufw-lottus-rules.sh", &ufw_tpl),
            ("cachyos-mirrorlist", &mirrorlist),
        ] {
            assert!(!txt.contains('\r'), "CRLF found in {name}");
        }
    }

    #[test]
    fn shipped_plasma6_bigsur_theme_wallpapers_and_sf_rounded_are_valid() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let read = |rel: &str| fs::read_to_string(root.join(rel)).expect(rel);

        // 1. SF Pro Rounded OTF bundled + fontconfig + installer helper
        let otf = fs::read(root.join("assets/fonts/sf-rounded/SF-Pro-Rounded-Regular.otf"))
            .expect("read SF-Pro-Rounded-Regular.otf");
        assert!(otf.len() > 500_000 && &otf[..4] == b"OTTO");
        let fontconf = read("packaging/fonts/99-lottus-rounded.conf");
        assert!(
            fontconf.contains("SF Pro Rounded")
                && fontconf.contains("Noto Color Emoji")
                && fontconf.contains("prepend_first")
                && fontconf.contains("binding=\"strong\"")
        );
        let font_helper = read("packaging/fonts/lottus-install-sf-rounded");
        assert!(font_helper.contains("fc-cache") && !font_helper.contains('\r'));

        // 2. 3 real Google Drive Big Sur wallpapers committed (genuine JPEG/PNG headers)
        for (rel, magic) in [
            (
                "assets/wallpapers/bigsur-purple/01-lottusos-glassy-canyon.jpg",
                &[0xFFu8, 0xD8, 0xFF][..],
            ),
            (
                "assets/wallpapers/bigsur-purple/02-lottusos-canion.png",
                &[0x89u8, 0x50, 0x4E, 0x47][..],
            ),
            (
                "assets/wallpapers/bigsur-purple/03-lottusos-bigsur-alt.jpeg",
                &[0xFFu8, 0xD8, 0xFF][..],
            ),
        ] {
            let bytes = fs::read(root.join(rel)).expect(rel);
            assert!(bytes.len() > 100_000 && bytes.starts_with(magic), "{rel}");
        }

        // 3. Plasma 6 Big Sur Purple overrides, left window buttons, SF Pro Rounded & SDDM autologin
        let kdeglobals = read("packaging/plasma/skel/.config/kdeglobals");
        let kwinrc = read("packaging/plasma/skel/.config/kwinrc");
        let lockrc = read("packaging/plasma/skel/.config/kscreenlockerrc");
        let appletsrc =
            read("packaging/plasma/skel/.config/plasma-org.kde.plasma.desktop-appletsrc");
        let sddm_live = read("iso/profile/airootfs/etc/sddm.conf.d/10-lottus-live.conf");
        let sddm_installed = read("packaging/boot/greeter/sddm-lottus.conf");
        let sddm_user = read("packaging/plasma/sddm-theme.conf.user");
        let layout_js = read(
            "packaging/plasma/look-and-feel/org.lottus.obsidian.desktop/contents/layouts/org.kde.plasma.desktop-layout.js",
        );
        let themes_sh = read("packaging/plasma/install-lottus-themes.sh");

        assert!(kdeglobals.contains("SF Pro Rounded") && kdeglobals.contains("LottusObsidian"));
        assert!(kdeglobals.contains("WhiteSur-purple-dark"));
        assert!(kwinrc.contains("ButtonsOnLeft=\n") && kwinrc.contains("ButtonsOnRight=XIA"));
        assert!(kwinrc.contains("blurEnabled=true") && kwinrc.contains("WhiteSur-dark"));
        assert!(lockrc.contains("LottusGlassyCanyon") && lockrc.contains("FillMode=2"));
        assert!(appletsrc.contains("LottusGlassyCanyon") && appletsrc.contains("FillMode=2"));
        assert!(layout_js.contains("LottusGlassyCanyon") && layout_js.contains("dodgewindows"));
        assert!(
            sddm_live.contains("User=lottus")
                && sddm_live.contains("Session=plasma")
                && sddm_live.contains("CompositorCommand=kwin_wayland")
        );
        assert!(sddm_installed.contains("CompositorCommand=kwin_wayland"));
        assert!(sddm_user.contains("LottusGlassyCanyon") && sddm_user.contains("FillMode=2"));
        assert!(themes_sh.contains("WhiteSur-kde") && themes_sh.contains("WhiteSur-icon-theme"));
        assert!(
            themes_sh.contains("WhiteSur-cursors") && themes_sh.contains("plasma-panel-colorizer")
        );
        assert!(root.join("docs/UPDATE_CENTER_ROADMAP.md").is_file());

        for (name, txt) in [
            ("99-lottus-rounded.conf", &fontconf),
            ("kdeglobals", &kdeglobals),
            ("kwinrc", &kwinrc),
            ("kscreenlockerrc", &lockrc),
            ("sddm-live", &sddm_live),
            ("install-lottus-themes.sh", &themes_sh),
        ] {
            assert!(!txt.contains('\r'), "CRLF found in {name}");
        }
    }

    #[test]
    fn shipped_stage2_unified_lottus_store_and_polkit_are_valid() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let read = |rel: &str| fs::read_to_string(root.join(rel)).expect(rel);

        let store_desktop = read("packaging/desktop/lottus-store.desktop");
        let store_manifest = read("packaging/store/STORE_SOURCES_MANIFEST.txt");
        let store_policy = read("packaging/store/polkit/org.lottus.store.policy");
        let store_helper = read("packaging/store/polkit/lottus-store-pkexec-helper");
        let store_svg = read("packaging/store/icons/lottus-store.svg");
        let store_qml = read("packaging/store/qt/qml/Main.qml");
        let store_cpp = read("packaging/store/qt/src/main.cpp");

        assert!(
            store_desktop.contains("Exec=/usr/bin/lottus-store")
                && store_desktop.contains("Icon=lottus-store")
                && store_desktop.contains("StartupWMClass=lottus-store")
        );
        assert!(
            store_manifest.contains("GloriousEggroll/proton-ge-custom=")
                && store_manifest.contains("CachyOS/proton-cachyos=")
                && store_manifest.contains("DavidoTek/ProtonUp-Qt=")
                && store_manifest.contains("topgrade-rs/topgrade=")
        );
        assert!(store_policy.contains("/usr/lib/lottus/lottus-store-pkexec-helper"));
        assert!(
            store_helper.contains("linux-cachyos")
                && store_helper.contains("nvidia-open-dkms")
                && store_helper.contains("/var/lib/pacman/db.lck")
        );
        assert!(store_svg.contains("<svg") && store_svg.contains("#8B5CF6"));
        assert!(store_cpp.contains("setDesktopFileName(QStringLiteral(\"lottus-store\"))"));
        assert!(
            !store_qml.contains("FramelessWindowHint")
                && !store_qml.contains("window_traffic_lights")
                && !root.join("apps/lottus-store/src/views.rs").exists(),
            "Lottus Store must use native KWin/Aurorae chrome without duplicated traffic lights"
        );
        for (name, txt) in [
            ("lottus-store.desktop", &store_desktop),
            ("STORE_SOURCES_MANIFEST.txt", &store_manifest),
            ("org.lottus.store.policy", &store_policy),
            ("lottus-store-pkexec-helper", &store_helper),
            ("Main.qml", &store_qml),
        ] {
            assert!(!txt.contains('\r'), "CRLF found in {name}");
        }
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn shipped_stage25_performance_right_buttons_gtk_firefox_and_store_detail_are_valid() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let read = |rel: &str| fs::read_to_string(root.join(rel)).expect(rel);

        let perf_sh = read("packaging/system/lottus-apply-performance");
        let perf_unit = read("packaging/systemd/lottus-performance.service");
        let powerdevil = read("packaging/plasma/skel/.config/powerdevilrc");
        let kwinrc = read("packaging/plasma/skel/.config/kwinrc");
        let defaults =
            read("packaging/plasma/look-and-feel/org.lottus.obsidian.desktop/contents/defaults");
        let gtk3 = read("packaging/plasma/skel/.config/gtk-3.0/settings.ini");
        let gtk4 = read("packaging/plasma/skel/.config/gtk-4.0/settings.ini");
        let dconf_gtk = read("packaging/plasma/dconf/00-lottus-gtk");
        let ff_autoconfig = read("packaging/plasma/firefox/lottus-autoconfig.js");
        let ff_cfg = read("packaging/plasma/firefox/lottus.cfg");
        let ff_vaapi = read("packaging/plasma/firefox/lottus-firefox-vaapi.sh");
        let ff_css = read("packaging/plasma/firefox/userChrome.css");
        let themes_sh = read("packaging/plasma/install-lottus-themes.sh");
        let detail_qml = read("packaging/store/qt/qml/AppDetailView.qml");

        // 1. Maximum Performance profile (desktop/gaming + BIOS Turbo Boost untouched)
        assert!(
            perf_sh.contains("powerprofilesctl set performance")
                && perf_sh.contains("cpupower frequency-set -g performance")
                && perf_sh.contains("scaling_governor")
                && perf_sh.contains("energy_performance_preference")
        );
        assert!(
            perf_unit.contains("ExecStart=/usr/local/bin/lottus-apply-performance")
                && perf_unit.contains("power-profiles-daemon.service")
        );
        assert!(
            powerdevil.contains("PowerProfile=performance")
                && powerdevil.contains("AutoSuspendAction=0")
        );

        // 2. Right-side macOS buttons preserving exact XIA sequence (KWin + GTK3/4 + dconf + Firefox)
        assert!(kwinrc.contains("ButtonsOnLeft=\n") && kwinrc.contains("ButtonsOnRight=XIA"));
        assert!(defaults.contains("ButtonsOnLeft=\n") && defaults.contains("ButtonsOnRight=XIA"));
        assert!(
            gtk3.contains("gtk-theme-name=WhiteSur-Dark-purple")
                && gtk3.contains("gtk-decoration-layout=:close,minimize,maximize")
        );
        assert!(
            gtk4.contains("gtk-theme-name=WhiteSur-Dark-purple")
                && gtk4.contains("gtk-decoration-layout=:close,minimize,maximize")
        );
        assert!(
            dconf_gtk.contains("button-layout=':close,minimize,maximize'")
                && dconf_gtk.contains("gtk-theme='WhiteSur-Dark-purple'")
        );
        assert!(
            themes_sh.contains("vinceliuice/WhiteSur-gtk-theme")
                && themes_sh.contains("d5782652d412137e26fb8ff55b55a5572e4c6995")
        );
        assert!(
            ff_autoconfig.contains("general.config.filename")
                && ff_autoconfig.contains("lottus.cfg")
                && ff_cfg.contains(
                    "defaultPref(\"toolkit.legacyUserProfileCustomizations.stylesheets\", true)"
                )
        );
        assert!(
            !ff_cfg.contains("lockPref(")
                && !ff_cfg.contains("network.http.pipelining")
                && !ff_cfg.contains("network.trr.mode")
                && ff_cfg
                    .contains("defaultPref(\"media.hardware-video-decoding.force-enabled\", true)")
                && ff_cfg.contains("defaultPref(\"network.http.http3.enabled\", true)")
                && ff_cfg.contains("defaultPref(\"widget.use-xdg-desktop-portal.file-picker\", 1)")
        );
        assert!(
            ff_vaapi.contains("/sys/module/nvidia")
                && ff_vaapi.contains("LIBVA_DRIVER_NAME=nvidia")
                && ff_vaapi.contains("NVD_BACKEND=direct")
                && ff_vaapi.contains("MOZ_DISABLE_RDD_SANDBOX=1")
                && ff_vaapi.contains("nomodeset")
        );
        assert!(
            ff_css.contains("#FF5F56")
                && ff_css.contains("#FFBD2E")
                && ff_css.contains("#27C93F")
                && ff_css.contains("order: 1")
                && ff_css.contains("order: 2")
                && ff_css.contains("order: 3")
        );

        // 3. Store Detail View present & zero fake chrome
        assert!(
            detail_qml.contains("Avaliações da Comunidade (ODRS)")
                && detail_qml.contains("Capturas de Tela")
                && !detail_qml.contains("FramelessWindowHint")
                && !detail_qml.contains("window_traffic_lights")
        );

        for (name, txt) in [
            ("lottus-apply-performance", &perf_sh),
            ("lottus-performance.service", &perf_unit),
            ("powerdevilrc", &powerdevil),
            ("gtk-3.0/settings.ini", &gtk3),
            ("gtk-4.0/settings.ini", &gtk4),
            ("00-lottus-gtk", &dconf_gtk),
            ("lottus-autoconfig.js", &ff_autoconfig),
            ("lottus.cfg", &ff_cfg),
            ("lottus-firefox-vaapi.sh", &ff_vaapi),
            ("userChrome.css", &ff_css),
            ("AppDetailView.qml", &detail_qml),
        ] {
            assert!(!txt.contains('\r'), "CRLF found in {name}");
        }
    }

    #[test]
    fn shipped_stage3_calamares_welcome_and_update_center_are_valid() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let read = |rel: &str| fs::read_to_string(root.join(rel)).expect(rel);

        let cal_settings = read("packaging/calamares/settings.conf");
        let cal_mount = read("packaging/calamares/modules/mount.conf");
        let cal_part = read("packaging/calamares/modules/partition.conf");
        let cal_post = read("packaging/calamares/lottus-calamares-postinstall");
        let cal_brand = read("packaging/calamares/branding/lottusos/branding.desc");
        let cal_show = read("packaging/calamares/branding/lottusos/show.qml");
        let cal_policy = read("packaging/calamares/org.lottus.calamares.policy");

        let welcome_qml = read("packaging/welcome/qt/qml/Main.qml");
        let welcome_auto = read("packaging/welcome/lottus-welcome-autostart");
        let update_qml = read("packaging/update-center/qt/qml/Main.qml");
        let update_helper = read("packaging/update-center/polkit/lottus-update-pkexec-helper");
        let update_policy = read("packaging/update-center/polkit/org.lottus.update.policy");
        let packages = read("iso/profile/packages.x86_64");

        // 1. Calamares Btrfs subvolumes & post-install guardrails
        assert!(cal_settings.contains("branding: lottusos"));
        assert!(cal_settings.contains("shellprocess@lottus-postinstall"));
        assert!(cal_part.contains("defaultFileSystemType: \"btrfs\""));
        assert!(cal_part.contains("efiSystemPartition: \"/boot/efi\""));
        for sub in ["/@", "/@home", "/@snapshots", "/@log", "/@pkg"] {
            assert!(cal_mount.contains(sub), "Missing Btrfs subvolume {sub}");
        }
        assert!(cal_mount.contains("compress=zstd") && cal_mount.contains("noatime"));
        assert!(
            cal_post.contains("mkinitcpio -P")
                && cal_post.contains("nowatchdog")
                && !cal_post.contains("gpu_unlock")
                && !cal_post.contains("mitigations=off")
                && cal_post.contains("first-boot-pending")
                && cal_post.contains("Base LottusOS recém-instalada")
                && cal_post.contains("grub-btrfsd.service")
        );
        assert!(cal_brand.contains("componentName: lottusos") && cal_show.contains("Presentation"));
        assert!(cal_policy.contains("allow_gui\">true<"));

        // 2. Lean ISO: heavy optional Dev/AI & extra gaming apps stay OUT of packages.x86_64
        assert!(
            packages
                .lines()
                .any(|l| l.trim() == "cachyos-calamares-next")
        );
        for optional_heavy in [
            "antigravity",
            "claude-code",
            "openai-codex",
            "ollama-cuda",
            "vlc",
            "strawberry",
            "obs-studio",
            "lutris",
            "heroic-games-launcher",
        ] {
            assert!(
                !packages.lines().any(|l| l.trim() == optional_heavy),
                "Optional heavy package {optional_heavy} must NOT be pre-baked into Live airootfs!"
            );
        }

        // 3. Lottus Welcome & Update Center Qt 6/QML zero duplicated chrome & Polkit guardrails
        assert!(
            welcome_qml.contains("Lottus Welcome")
                && welcome_qml.contains("Será instalado")
                && welcome_qml.contains("Será removido")
                && !welcome_qml.contains("FramelessWindowHint")
                && !welcome_qml.contains("window_traffic_lights")
        );
        assert!(
            welcome_auto.contains("/run/archiso") && welcome_auto.contains("first-boot-pending")
        );
        assert!(
            update_qml.contains("Lottus Update Center")
                && update_qml.contains("Pontos de Restauração")
                && update_qml.contains("Saúde & Avançado")
                && !update_qml.contains("FramelessWindowHint")
                && !update_qml.contains("window_traffic_lights")
        );
        assert!(
            update_helper.contains("/var/lib/pacman/db.lck")
                && update_helper.contains("LOTTUS_PRE_SNAPSHOT=")
                && update_helper.contains("LOTTUS_MKINITCPIO_OK=")
                && update_helper.contains("dkms status")
                && update_helper.contains("lottus-enable-x86-64-v3 --dry-run")
        );
        assert!(update_policy.contains("/usr/bin/lottus-update-pkexec-helper"));

        for (name, txt) in [
            ("settings.conf", &cal_settings),
            ("mount.conf", &cal_mount),
            ("partition.conf", &cal_part),
            ("lottus-calamares-postinstall", &cal_post),
            ("branding.desc", &cal_brand),
            ("show.qml", &cal_show),
            ("welcome/Main.qml", &welcome_qml),
            ("lottus-welcome-autostart", &welcome_auto),
            ("update-center/Main.qml", &update_qml),
            ("lottus-update-pkexec-helper", &update_helper),
            ("org.lottus.update.policy", &update_policy),
        ] {
            assert!(!txt.contains('\r'), "CRLF found in {name}");
        }
    }

    #[test]
    fn shipped_stage35_gaming_pro_zram_scx_loader_and_wrapper_are_valid() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let read = |rel: &str| fs::read_to_string(root.join(rel)).expect(rel);

        let zram_gen = read("iso/profile/airootfs/etc/systemd/zram-generator.conf");
        let zram_sysctl = read("packaging/system/99-lottus-zram.conf");
        let scx_cfg = read("packaging/system/scx_loader.toml");
        let scx_dropin = read("packaging/systemd/scx_loader-sched-ext-fallback.conf");
        let scx_polkit = read("packaging/system/50-lottus-scx-loader.rules");
        let game_run = read("packaging/system/lottus-game-run");
        let preset = read("iso/profile/airootfs/etc/systemd/system-preset/90-lottus.preset");
        let packages = read("iso/profile/packages.x86_64");
        let welcome_qml = read("packaging/welcome/qt/qml/Main.qml");
        let agents_md = read("AGENTS.md");

        assert!(zram_gen.contains("compression-algorithm = lz4"));
        assert!(zram_gen.contains("zram-size = min(ram / 2, 8192)"));
        for line in [
            "vm.page-cluster = 0",
            "vm.swappiness = 100",
            "vm.watermark_boost_factor = 0",
            "vm.watermark_scale_factor = 125",
        ] {
            assert!(zram_sysctl.contains(line), "Missing ZRAM sysctl: {line}");
        }

        assert!(scx_cfg.contains("default_sched = \"scx_lavd\""));
        assert!(scx_cfg.contains("default_mode = \"Auto\""));
        assert!(scx_dropin.contains("ConditionPathExists=/sys/kernel/sched_ext"));
        assert!(scx_polkit.contains("org.scx.loader.manage-schedulers"));
        assert!(preset.contains("enable scx_loader.service"));
        assert!(preset.contains("disable scx.service"));

        assert!(packages.lines().any(|l| l.trim() == "scx-scheds"));
        assert!(packages.lines().any(|l| l.trim() == "scx-tools"));
        assert!(packages.lines().any(|l| l.trim() == "zram-generator"));
        assert!(packages.lines().any(|l| l.trim() == "gamemode"));
        assert!(
            !packages.to_ascii_lowercase().contains("ananicy-cpp"),
            "ananicy-cpp is strictly prohibited alongside gamemode!"
        );
        assert!(
            !preset.to_ascii_lowercase().contains("ananicy-cpp"),
            "ananicy-cpp must never be enabled in systemd presets!"
        );

        assert!(game_run.contains("gamemoderun"));
        assert!(game_run.contains("__GL_SHADER_DISK_CACHE"));
        assert!(game_run.contains("PROTON_ENABLE_NVAPI"));
        assert!(game_run.contains("LOTTUS_HUD"));
        assert!(game_run.contains("trap cleanup EXIT INT TERM"));
        assert!(!game_run.contains("mitigations=off"));

        assert!(welcome_qml.contains("Lottus Gaming Pro"));
        assert!(welcome_qml.contains("lottus-game-run %command%"));
        assert!(agents_md.contains("ananicy-cpp"));

        for (name, txt) in [
            ("zram-generator.conf", &zram_gen),
            ("99-lottus-zram.conf", &zram_sysctl),
            ("scx_loader.toml", &scx_cfg),
            ("scx_loader-sched-ext-fallback.conf", &scx_dropin),
            ("50-lottus-scx-loader.rules", &scx_polkit),
            ("lottus-game-run", &game_run),
            ("AGENTS.md", &agents_md),
        ] {
            assert!(!txt.contains('\r'), "CRLF found in {name}");
        }
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn shipped_stage36_hardware_tuning_installer_cleanup_and_fastfetch_are_valid() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let read = |rel: &str| fs::read_to_string(root.join(rel)).expect(rel);

        let postinstall = read("packaging/calamares/lottus-calamares-postinstall");
        let iosched = read("packaging/system/60-ioschedulers.rules");
        let tuning_sysctl = read("packaging/system/99-lottus-tuning.conf");
        let opt_mod_script = read("packaging/system/lottus-load-optional-modules");
        let opt_mod_unit = read("packaging/systemd/lottus-optional-modules.service");
        let sys_limits = read("packaging/systemd/90-lottus-system-limits.conf");
        let usr_limits = read("packaging/systemd/90-lottus-user-limits.conf");
        let nvidia_shaders = read("packaging/system/90-lottus-nvidia-shaders.conf");
        let pipewire_q = read("packaging/system/10-lottus-pipewire-quantum.conf");
        let kwinrc = read("packaging/plasma/skel/.config/kwinrc");
        let ff_cfg = read("packaging/fastfetch/config.jsonc");
        let ff_logo = read("packaging/fastfetch/logo.txt");
        let ff_shell = read("packaging/fastfetch/lottus-fastfetch.sh");
        let ff_hook = read("packaging/fastfetch/98-lottus-shell-fastfetch.hook");
        let ff_zshrc = read("packaging/fastfetch/skel.zshrc");
        let packages = read("iso/profile/packages.x86_64");
        let welcome_qml = read("packaging/welcome/qt/qml/Main.qml");

        // 1. gpu-unlock completely removed from base packaging
        assert!(!root.join("packaging/gpu-unlock").exists());
        assert!(!postinstall.contains("gpu_unlock"));

        // 2. Post-install CPU microarchitecture tuning + 100% installer cleanup
        for needle in [
            "cachyos-znver4",
            "cachyos-v4",
            "cachyos-v3",
            "/etc/lottus/hardware-tuning.env",
            "cachyos-calamares-next",
            "lottus-install.desktop",
            "usermod -aG gamemode",
            "nowatchdog",
        ] {
            assert!(
                postinstall.contains(needle),
                "Missing `{needle}` in lottus-calamares-postinstall"
            );
        }

        // 3. I/O schedulers, real sysctl (zero placebo), NOFILE, 10 GB shader cache, KWin & PipeWire
        assert!(iosched.contains("ATTR{queue/scheduler}=\"none\""));
        assert!(iosched.contains("ATTR{queue/scheduler}=\"mq-deadline\""));
        assert!(iosched.contains("ATTR{queue/scheduler}=\"bfq\""));
        assert!(tuning_sysctl.contains("kernel.split_lock_mitigate = 0"));
        assert!(tuning_sysctl.contains("vm.max_map_count = 1048576"));
        assert!(tuning_sysctl.contains("net.ipv4.tcp_congestion_control = bbr"));
        assert!(!tuning_sysctl.contains("unprivileged_userfaultfd"));
        assert!(opt_mod_script.contains("ntsync") && opt_mod_script.contains("tcp_bbr"));
        assert!(opt_mod_unit.contains("Before=systemd-sysctl.service"));
        assert!(sys_limits.contains("DefaultLimitNOFILE=2048:2097152"));
        assert!(usr_limits.contains("DefaultLimitNOFILE=1024:1048576"));
        assert!(nvidia_shaders.contains("__GL_SHADER_DISK_CACHE=1"));
        assert!(nvidia_shaders.contains("__GL_SHADER_DISK_CACHE_SIZE=10737418240"));
        assert!(nvidia_shaders.contains("__GL_SHADER_DISK_CACHE_SKIP_CLEANUP=1"));
        assert!(pipewire_q.contains("default.clock.min-quantum   = 256"));
        assert!(kwinrc.contains("AllowTearing=true") && kwinrc.contains("AdaptiveSync=Automatic"));

        // 4. Official Fastfetch & guarded interactive shells (never neofetch package)
        assert!(packages.lines().any(|l| l.trim() == "fastfetch"));
        assert!(
            packages
                .lines()
                .any(|l| l.trim() == "cachyos-v3-mirrorlist")
        );
        assert!(
            packages
                .lines()
                .any(|l| l.trim() == "cachyos-v4-mirrorlist")
        );
        assert!(!packages.lines().any(|l| l.trim() == "neofetch"));
        assert!(ff_cfg.contains("/usr/share/lottus/fastfetch/logo.txt"));
        assert!(ff_logo.contains("LOTTUS"));
        assert!(
            ff_shell.contains("alias neofetch='fastfetch'")
                && ff_shell.contains("VSCODE_INJECTION")
                && ff_shell.contains("LOTTUS_NO_FASTFETCH")
        );
        assert!(ff_hook.contains("Target = bash") && ff_zshrc.contains("lottus-fastfetch.sh"));
        assert!(welcome_qml.contains("Hardware Tuning:"));

        // 5. Anti-placebo global ban verification
        for (name, txt) in [
            ("lottus-calamares-postinstall", &postinstall),
            ("60-ioschedulers.rules", &iosched),
            ("99-lottus-tuning.conf", &tuning_sysctl),
            ("lottus-load-optional-modules", &opt_mod_script),
            ("lottus-optional-modules.service", &opt_mod_unit),
            ("90-lottus-system-limits.conf", &sys_limits),
            ("90-lottus-user-limits.conf", &usr_limits),
            ("90-lottus-nvidia-shaders.conf", &nvidia_shaders),
            ("10-lottus-pipewire-quantum.conf", &pipewire_q),
            ("config.jsonc", &ff_cfg),
            ("lottus-fastfetch.sh", &ff_shell),
            ("98-lottus-shell-fastfetch.hook", &ff_hook),
            ("skel.zshrc", &ff_zshrc),
        ] {
            assert!(!txt.contains('\r'), "CRLF found in {name}");
            for banned in [
                "mitigations=off",
                "vm.unprivileged_userfaultfd=1",
                "intel_idle.max_cstate=1",
                "pcie_aspm.policy=performance",
                "__GL_VRR_ALLOWED=0",
                "__GL_SYNC_TO_VBLANK=0",
            ] {
                assert!(
                    !txt.contains(banned),
                    "Banned placebo/security flag `{banned}` found in {name}"
                );
            }
        }
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn shipped_stage5_app_harmonizer_and_fastfetch_are_valid() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let read = |rel: &str| fs::read_to_string(root.join(rel)).expect(rel);

        let wayland_env = read("packaging/system/90-lottus-wayland-apps.conf");
        let gaming_env = read("packaging/system/90-lottus-gaming.conf");
        let gtk4_css = read("packaging/plasma/skel/.config/gtk-4.0/gtk.css");
        let flatpak_global = read("packaging/system/flatpak-global-overrides");
        let kwinrules = read("packaging/plasma/skel/.config/kwinrulesrc");
        let packages = read("iso/profile/packages.x86_64");
        let ff_logo = read("packaging/fastfetch/logo.txt");
        let ff_cfg = read("packaging/fastfetch/config.jsonc");
        let harm_qml = read("packaging/store/qt/qml/HarmonizerTab.qml");
        let store_main = read("packaging/store/qt/qml/Main.qml");
        let stage_sh = read("iso/scripts/stage-lottus-payload.sh");

        // 1. Layer 1 — Electron Wayland env + zero global QT/GDK Wayland forcing
        assert!(wayland_env.contains("ELECTRON_OZONE_PLATFORM_HINT=auto"));
        for (name, env_txt) in [
            ("90-lottus-wayland-apps.conf", &wayland_env),
            ("90-lottus-gaming.conf", &gaming_env),
        ] {
            assert!(
                !env_txt.contains("QT_QPA_PLATFORM=wayland")
                    && !env_txt.contains("GDK_BACKEND=wayland"),
                "Global Wayland forcing is prohibited in {name}!"
            );
        }

        // 2. Layer 1 — Safe Libadwaita GTK 4 @define-color variables ONLY (zero widget geometry rules)
        for token in [
            "@define-color accent_bg_color #8B5CF6;",
            "@define-color accent_color #C084FC;",
            "@define-color window_bg_color #0B0714;",
            "@define-color view_bg_color #120D1F;",
            "@define-color headerbar_bg_color #100B1C;",
            "@define-color card_bg_color #171126;",
        ] {
            assert!(
                gtk4_css.contains(token),
                "Missing safe Libadwaita variable `{token}` in gtk-4.0/gtk.css"
            );
        }
        for unsafe_css in ["padding:", "margin:", "min-height:", "min-width:"] {
            assert!(
                !gtk4_css.contains(unsafe_css),
                "Widget-deforming CSS rule `{unsafe_css}` prohibited in gtk-4.0/gtk.css!"
            );
        }

        // 3. Layer 1 — Read-only Flatpak global overrides + official Plasma/Qt5/GTK bridges
        for ro in [
            "xdg-config/gtk-3.0:ro",
            "xdg-config/gtk-4.0:ro",
            "xdg-data/icons:ro",
            "xdg-data/themes:ro",
            "/usr/share/fonts:ro",
            "ELECTRON_OZONE_PLATFORM_HINT=auto",
            "XCURSOR_THEME=WhiteSur-cursors",
            "XCURSOR_SIZE=24",
        ] {
            assert!(
                flatpak_global.contains(ro),
                "Missing `{ro}` in flatpak-global-overrides"
            );
        }
        assert!(
            !flatpak_global.contains(":rw"),
            "Flatpak global override must stay strictly read-only (:ro)!"
        );
        for pkg in [
            "plasma5-integration",
            "breeze5",
            "kvantum-qt5",
            "qt5-wayland",
            "kde-gtk-config",
            "xdg-desktop-portal-kde",
            "xdg-desktop-portal-gtk",
            "ttf-jetbrains-mono-nerd",
        ] {
            assert!(
                packages.lines().any(|l| l.trim() == pkg),
                "Missing Plasma/GTK/Qt5 bridge package `{pkg}` in packages.x86_64"
            );
        }
        for banned_pkg in ["qt5ct", "qt6ct"] {
            assert!(
                !packages.lines().any(|l| l.trim() == banned_pkg),
                "Conflicting Qt theme override `{banned_pkg}` must NOT be in packages.x86_64"
            );
        }

        // 4. Layer 2 — Curated KWin 6 rules
        for rule in [
            "count=4",
            "lottus-steam-dialogs",
            "lottus-heroic-dialogs",
            "lottus-wine-dialogs",
            "lottus-java-swing",
            "ignoregeometry=true",
        ] {
            assert!(
                kwinrules.contains(rule),
                "Missing KWin 6 rule marker `{rule}` in kwinrulesrc"
            );
        }

        // 5. Upgraded Fastfetch art ($1..$4 Purple Obsidian gradient) & Stage 5 QML UI
        for stop in ["$1", "$2", "$3", "$4", "LOTTUS", "OBSIDIAN"] {
            assert!(
                ff_logo.contains(stop),
                "Missing `{stop}` in upgraded fastfetch/logo.txt"
            );
        }
        for rgb in [
            "38;2;245;243;255",
            "38;2;192;132;252",
            "38;2;139;92;246",
            "38;2;91;33;182",
            "LottusOS 1.0 Obsidian",
        ] {
            assert!(
                ff_cfg.contains(rgb),
                "Missing `{rgb}` in upgraded fastfetch/config.jsonc"
            );
        }
        assert!(
            harm_qml.contains("Compatibilidade Visual")
                && harm_qml.contains("Restaurar padrão")
                && !harm_qml.contains("FramelessWindowHint")
                && !harm_qml.contains("window_traffic_lights")
        );
        assert!(
            store_main.contains("Compatibilidade Visual") && store_main.contains("HarmonizerTab")
        );
        assert!(stage_sh.contains("/var/lib/flatpak/overrides/global"));
        assert!(stage_sh.contains("90-lottus-wayland-apps.conf"));

        for (name, txt) in [
            ("90-lottus-wayland-apps.conf", &wayland_env),
            ("gtk-4.0/gtk.css", &gtk4_css),
            ("flatpak-global-overrides", &flatpak_global),
            ("kwinrulesrc", &kwinrules),
            ("fastfetch/logo.txt", &ff_logo),
            ("fastfetch/config.jsonc", &ff_cfg),
            ("HarmonizerTab.qml", &harm_qml),
        ] {
            assert!(!txt.contains('\r'), "CRLF found in {name}");
        }
    }

    #[test]
    fn shipped_stage51_lottus_appbox_and_mime_are_valid() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let read = |rel: &str| fs::read_to_string(root.join(rel)).expect(rel);

        let packages = read("iso/profile/packages.x86_64");
        let mimeapps = read("packaging/plasma/skel/.config/mimeapps.list");
        let desktop = read("packaging/desktop/lottus-appbox.desktop");
        let icon_svg = read("packaging/appbox/icons/lottus-appbox.svg");
        let appbox_qml = read("packaging/appbox/qt/qml/Main.qml");
        let appbox_cmake = read("packaging/appbox/qt/CMakeLists.txt");
        let store_qml = read("packaging/store/qt/qml/Main.qml");
        let stage_sh = read("iso/scripts/stage-lottus-payload.sh");
        let profiledef = read("iso/profile/profiledef.sh");

        for pkg in ["fuse2", "squashfs-tools", "desktop-file-utils"] {
            assert!(
                packages.lines().any(|l| l.trim() == pkg),
                "Missing AppBox package `{pkg}` in packages.x86_64"
            );
        }
        assert!(
            !packages.to_ascii_lowercase().contains("appimagelauncher"),
            "AppImageLauncher is strictly prohibited!"
        );

        assert!(mimeapps.contains("application/vnd.appimage=lottus-appbox.desktop"));
        assert!(mimeapps.contains("application/x-iso9660-appimage=lottus-appbox.desktop"));
        assert!(desktop.contains("Exec=/usr/bin/lottus-appbox %U"));
        assert!(
            desktop.contains("MimeType=application/vnd.appimage;application/x-iso9660-appimage;")
        );
        assert!(desktop.contains("Icon=lottus-appbox"));
        assert!(icon_svg.contains("<svg"));

        assert!(appbox_cmake.contains("lottus-appbox"));
        assert!(
            appbox_qml.contains("DropArea")
                && appbox_qml.contains("FileDialog")
                && appbox_qml.contains("Instalar no Sistema")
                && appbox_qml.contains("Compatibilidade Visual")
                && !appbox_qml.contains("FramelessWindowHint")
                && !appbox_qml.contains("window_traffic_lights")
        );
        assert!(store_qml.contains("Instalar AppImage (AppBox)"));
        assert!(stage_sh.contains("lottus-appbox.svg") && stage_sh.contains("lottus-appbox"));
        assert!(profiledef.contains("[\"/usr/bin/lottus-appbox\"]=\"0:0:755\""));

        for (name, txt) in [
            ("mimeapps.list", &mimeapps),
            ("lottus-appbox.desktop", &desktop),
            ("lottus-appbox.svg", &icon_svg),
            ("appbox/Main.qml", &appbox_qml),
            ("appbox/CMakeLists.txt", &appbox_cmake),
        ] {
            assert!(!txt.contains('\r'), "CRLF found in {name}");
        }
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn shipped_stage61_liquid_glass_dock_motion_and_blur_are_valid() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let read = |rel: &str| fs::read_to_string(root.join(rel)).expect(rel);

        let plasmarc = read("packaging/plasma/skel/.config/plasmarc");
        let kwinrc = read("packaging/plasma/skel/.config/kwinrc");
        let kdeglobals = read("packaging/plasma/skel/.config/kdeglobals");
        let lnf_defaults =
            read("packaging/plasma/look-and-feel/org.lottus.obsidian.desktop/contents/defaults");
        let layout_js = read(
            "packaging/plasma/look-and-feel/org.lottus.obsidian.desktop/contents/layouts/org.kde.plasma.desktop-layout.js",
        );
        let lottus_icon = read("packaging/plasma/icons/lottus-os.svg");
        let glass_helper = read("packaging/common/qt/LottusGlassWindow.h");
        let packages = read("iso/profile/packages.x86_64");
        let stage_sh = read("iso/scripts/stage-lottus-payload.sh");
        let welcome_qml = read("packaging/welcome/qt/qml/Main.qml");

        // 1. Both official Plasma 6 desktop themes exist with metadata, colors, plasmarc & 5 valid gzipped .svgz files
        for theme in ["Lottus-LiquidGlass-Obsidian", "Lottus-Obsidian-Solid"] {
            let base = root.join("packaging/plasma/desktoptheme").join(theme);
            let meta = fs::read_to_string(base.join("metadata.json")).expect("theme metadata.json");
            let rc = fs::read_to_string(base.join("plasmarc")).expect("theme plasmarc");
            let colors = fs::read_to_string(base.join("colors")).expect("theme colors");
            assert!(meta.contains(theme) && meta.contains("KPlugin"));
            assert!(rc.contains("fallbackTheme=default"));
            assert!(colors.contains("139,92,246"));
            for svgz in [
                "widgets/panel-background.svgz",
                "dialogs/background.svgz",
                "widgets/tasks.svgz",
                "widgets/tooltip.svgz",
                "widgets/translucentbackground.svgz",
            ] {
                let bytes = fs::read(base.join(svgz)).expect(svgz);
                assert!(
                    bytes.len() > 64 && bytes[0] == 0x1f && bytes[1] == 0x8b,
                    "{theme}/{svgz} must be a valid gzip-compressed SVGZ"
                );
            }
        }
        assert!(lottus_icon.contains("<svg"));
        assert!(plasmarc.contains("name=Lottus-LiquidGlass-Obsidian"));
        assert!(lnf_defaults.contains("name=Lottus-LiquidGlass-Obsidian"));
        assert!(lnf_defaults.contains("AnimationDurationFactor=0.8"));
        assert!(kdeglobals.contains("AnimationDurationFactor=0.8"));

        // 2. Native Plasma 6 floating dock + thin top bar (zero Latte Dock / external C++ plugins)
        for token in [
            "topBar.location = \"top\"",
            "topBar.height = 28",
            "\"lottus-os\"",
            "org.kde.plasma.kickoff",
            "org.kde.plasma.appmenu",
            "org.kde.plasma.digitalclock",
            "org.kde.plasma.systemtray",
            "dock.location = \"bottom\"",
            "dock.alignment = \"center\"",
            "dock.floating = true",
            "dock.lengthMode = \"fit\"",
            "dock.hiding = \"dodgewindows\"",
            "applications:firefox.desktop",
            "applications:org.kde.dolphin.desktop",
            "applications:org.kde.konsole.desktop",
            "applications:lottus-store.desktop",
            "applications:lottus-appbox.desktop",
            "applications:systemsettings.desktop",
            "org.kde.plasma.marginsseparator",
            "org.kde.plasma.trash",
        ] {
            assert!(
                layout_js.contains(token),
                "Missing native Plasma 6 dock/topbar token `{token}` in desktop-layout.js"
            );
        }
        let pkgs_lower = packages.to_ascii_lowercase();
        for banned in [
            "latte-dock",
            "kwin-effects-forceblur",
            "kwin-effect-rounded-corners",
            "lightlyshaders",
        ] {
            assert!(
                !pkgs_lower.contains(banned),
                "Prohibited fragile dock/KWin C++ plugin `{banned}` found in packages.x86_64!"
            );
        }

        // 3. Fluid macOS KWin 6 animations + ZERO FPS penalty gaming flags preserved
        for kwin_key in [
            "AllowTearing=true",
            "LatencyPolicy=Low",
            "AdaptiveSync=Automatic",
            "ButtonsOnLeft=",
            "ButtonsOnRight=XIA",
            "BlurStrength=8",
            "NoiseStrength=1",
            "AnimationDuration=180",
            "blurEnabled=true",
            "contrastEnabled=true",
            "magiclampEnabled=true",
            "squashEnabled=false",
            "scaleEnabled=true",
            "fadeEnabled=false",
            "glideEnabled=false",
            "overviewEnabled=true",
            "slideEnabled=true",
        ] {
            assert!(
                kwinrc.contains(kwin_key),
                "Missing Stage 6.1 KWin key `{kwin_key}` in kwinrc"
            );
        }

        // 4. Native KF6WindowSystem blur in all 4 Qt 6/QML apps + Liquid Glass/Solid toggle in Welcome
        assert!(
            glass_helper.contains("KWindowEffects::enableBlurBehind")
                && glass_helper.contains("KWindowEffects::enableBackgroundContrast")
        );
        for app_dir in ["store", "welcome", "update-center", "appbox"] {
            let cmake = read(&format!("packaging/{app_dir}/qt/CMakeLists.txt"));
            let main_cpp = read(&format!("packaging/{app_dir}/qt/src/main.cpp"));
            let main_qml = read(&format!("packaging/{app_dir}/qt/qml/Main.qml"));
            assert!(cmake.contains("KF6WindowSystem") && cmake.contains("KF6::WindowSystem"));
            assert!(
                main_cpp.contains("LottusGlassWindow.h") && main_cpp.contains("applyToRootObjects")
            );
            assert!(
                main_qml.contains("liquidGlassEnabled")
                    && !main_qml.contains("FramelessWindowHint")
                    && !main_qml.contains("window_traffic_lights")
            );
        }
        assert!(
            welcome_qml.contains("Liquid Glass")
                && welcome_qml.contains("Obsidian Solid")
                && welcome_qml.contains("setVisualThemeMode")
        );
        assert!(
            stage_sh.contains("Lottus-LiquidGlass-Obsidian")
                && stage_sh.contains("Lottus-Obsidian-Solid")
                && stage_sh.contains("lottus-os.svg")
        );

        for (name, txt) in [
            ("plasmarc", &plasmarc),
            ("kwinrc", &kwinrc),
            ("kdeglobals", &kdeglobals),
            ("defaults", &lnf_defaults),
            ("desktop-layout.js", &layout_js),
            ("lottus-os.svg", &lottus_icon),
            ("LottusGlassWindow.h", &glass_helper),
        ] {
            assert!(!txt.contains('\r'), "CRLF found in {name}");
        }
    }
}

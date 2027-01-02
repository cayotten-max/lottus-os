//! **Lottus Gaming Pro & Hardware Tuning** (Stages 3.5 & 3.6) — pure-Rust (`#![forbid(unsafe_code)]`)
//! status prober and mode controller for low-latency LZ4 ZRAM, `scx_loader` (`sched_ext` with EEVDF
//! fallback), Feral `GameMode` (verifying zero `ananicy-cpp` conflict), GPU vendor detection (NVIDIA
//! with clean AMD/Intel/generic fallback), `/usr/bin/lottus-game-run`, and Stage 3.6 post-install
//! hardware tuning (`x86-64-v3`/`v4`/`znver4`, `NTSYNC`, 10 GB NVIDIA Shader Cache, dynamic NVMe/SSD/HDD
//! I/O schedulers, and Desktop vs. Notebook form factor).

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

/// Default NVIDIA global shader disk cache size configured by Stage 3.6 (`10 GiB`).
pub const DEFAULT_NVIDIA_SHADER_CACHE_BYTES: u64 = 10_737_418_240;

/// Active **Lottus Gaming Pro** scheduling & power mode (`lottus gaming mode <auto|gaming|balanced>`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GamingProMode {
    /// Default adaptive desktop + gaming responsiveness (`scx_lavd` Auto + `performance` profile).
    #[default]
    Auto,
    /// Maximum gaming responsiveness (`scx_lavd` Gaming mode + `performance` profile).
    Gaming,
    /// Balanced daily/notebook mode (`scx_lavd` Auto + `balanced` profile).
    Balanced,
}

impl GamingProMode {
    /// Canonical CLI slug (`auto`, `gaming`, `balanced`).
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Gaming => "gaming",
            Self::Balanced => "balanced",
        }
    }

    /// Localized Portuguese label for CLI and Qt 6/QML UI badges.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto (Desktop + Gaming)",
            Self::Gaming => "Gaming (Latência Mínima)",
            Self::Balanced => "Equilibrado",
        }
    }

    /// Parses a user-provided mode string cleanly.
    pub fn from_slug(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "auto" | "padrao" | "padrão" | "default" => Some(Self::Auto),
            "gaming" | "game" | "jogos" | "performance" => Some(Self::Gaming),
            "balanced" | "equilibrado" => Some(Self::Balanced),
            _ => None,
        }
    }

    /// Corresponding `scxctl` mode flag (`auto` or `gaming`).
    pub const fn scxctl_mode_arg(self) -> &'static str {
        match self {
            Self::Auto | Self::Balanced => "auto",
            Self::Gaming => "gaming",
        }
    }

    /// Corresponding `powerprofilesctl` profile name (`performance` or `balanced`).
    pub const fn power_profile_arg(self) -> &'static str {
        match self {
            Self::Auto | Self::Gaming => "performance",
            Self::Balanced => "balanced",
        }
    }
}

/// Detected primary GPU vendor used by Lottus Gaming Pro (NVIDIA target + clean fallback).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GpuVendor {
    /// Dedicated NVIDIA GPU (`nvidia` module or PCI vendor `0x10de`).
    Nvidia,
    /// AMD Radeon GPU (PCI vendor `0x1002`) — clean Mesa/RADV fallback without NVIDIA flags.
    Amd,
    /// Intel GPU (PCI vendor `0x8086`) — clean Mesa fallback without NVIDIA flags.
    Intel,
    /// Generic / virtualized / headless GPU without dedicated vendor detection.
    Unknown,
}

impl GpuVendor {
    /// Human-readable Portuguese vendor label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Nvidia => "NVIDIA",
            Self::Amd => "AMD",
            Self::Intel => "Intel",
            Self::Unknown => "Genérica / Fallback",
        }
    }
}

/// Detected x86-64 CPU microarchitecture level for post-install `CachyOS` repository optimization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CpuMicroarchTier {
    /// AMD Zen 4/5 (`AVX-512` + `AuthenticAMD`) -> `[cachyos-znver4]`.
    Znver4,
    /// Intel/Generic `x86-64-v4` (`AVX-512`) -> `[cachyos-v4]`.
    X86_64V4,
    /// Modern `x86-64-v3` (`AVX2`, `FMA`, `BMI1/2`) -> `[cachyos-v3]`.
    X86_64V3,
    /// Universal baseline `x86-64` -> generic `[cachyos]`.
    X86_64,
}

impl CpuMicroarchTier {
    /// Canonical tier slug (`znver4`, `x86-64-v4`, `x86-64-v3`, `x86-64`).
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Znver4 => "znver4",
            Self::X86_64V4 => "x86-64-v4",
            Self::X86_64V3 => "x86-64-v3",
            Self::X86_64 => "x86-64",
        }
    }

    /// Concise badge label for CLI and `lottus-welcome`.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Znver4 => "znver4",
            Self::X86_64V4 => "x86-64-v4",
            Self::X86_64V3 => "x86-64-v3",
            Self::X86_64 => "x86-64",
        }
    }

    /// Matching official `CachyOS` repository prefix.
    pub const fn cachyos_repo_tier(self) -> &'static str {
        match self {
            Self::Znver4 => "cachyos-znver4",
            Self::X86_64V4 => "cachyos-v4",
            Self::X86_64V3 => "cachyos-v3",
            Self::X86_64 => "cachyos",
        }
    }

    /// Parses a persisted tier slug (`znver4`, `x86-64-v4`, `x86-64-v3`, `x86-64`).
    pub fn from_slug(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "znver4" | "cachyos-znver4" => Some(Self::Znver4),
            "x86-64-v4" | "v4" | "cachyos-v4" => Some(Self::X86_64V4),
            "x86-64-v3" | "v3" | "cachyos-v3" => Some(Self::X86_64V3),
            "x86-64" | "x86_64" | "cachyos" | "generic" => Some(Self::X86_64),
            _ => None,
        }
    }
}

/// Primary storage device class matched by `60-ioschedulers.rules`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageIoClass {
    /// `NVMe` SSD (`none` scheduler).
    Nvme,
    /// Non-rotational SATA/SCSI/MMC SSD (`mq-deadline` scheduler).
    SataSsd,
    /// Mechanical rotational HDD (`bfq` scheduler).
    Hdd,
    /// Virtualized or undetected block device.
    Unknown,
}

impl StorageIoClass {
    /// Concise badge label (`NVMe`, `SATA SSD`, `HDD`, `Disco`).
    pub const fn label(self) -> &'static str {
        match self {
            Self::Nvme => "NVMe",
            Self::SataSsd => "SATA SSD",
            Self::Hdd => "HDD",
            Self::Unknown => "Disco",
        }
    }

    /// Target kernel I/O scheduler defined by `60-ioschedulers.rules`.
    pub const fn recommended_scheduler(self) -> &'static str {
        match self {
            Self::Nvme => "none",
            Self::SataSsd => "mq-deadline",
            Self::Hdd => "bfq",
            Self::Unknown => "auto",
        }
    }

    /// Parses a persisted storage class slug (`nvme`, `ssd`, `hdd`).
    pub fn from_slug(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "nvme" => Some(Self::Nvme),
            "ssd" | "sata" | "sata_ssd" => Some(Self::SataSsd),
            "hdd" | "rotational" => Some(Self::Hdd),
            _ => None,
        }
    }
}

/// Hardware form factor used to select the default power profile (`Desktop` vs `Notebook`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemFormFactor {
    /// Desktop workstation / tower (no battery detected -> default `performance`).
    Desktop,
    /// Portable notebook / handheld (battery detected -> default `balanced`).
    Laptop,
}

impl SystemFormFactor {
    /// Localized Portuguese label (`Desktop` vs `Notebook`).
    pub const fn label(self) -> &'static str {
        match self {
            Self::Desktop => "Desktop",
            Self::Laptop => "Notebook",
        }
    }

    /// Recommended initial `power-profiles-daemon` profile for this form factor.
    pub const fn recommended_power_profile(self) -> &'static str {
        match self {
            Self::Desktop => "performance",
            Self::Laptop => "balanced",
        }
    }
}

/// Stage 3.6 **Lottus Post-Install Hardware Tuning** runtime & configuration summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HardwareTuningStatus {
    /// Detected CPU microarchitecture tier (`znver4`, `x86-64-v4`, `x86-64-v3`, `x86-64`).
    pub cpu_tier: CpuMicroarchTier,
    /// Human-readable CPU tier label (e.g. `"x86-64-v3"`).
    pub cpu_tier_label: String,
    /// Active or matching `CachyOS` repository tier (`cachyos-znver4`, `cachyos-v4`, `cachyos-v3`, `cachyos`).
    pub cachyos_repo_tier: String,
    /// `true` when `/dev/ntsync` is active or `ntsync` is confirmed ready.
    pub ntsync_active: bool,
    /// Concise `NTSYNC` status label (`"NTSYNC"` or `"NTSYNC (fallback)"`).
    pub ntsync_label: String,
    /// Configured NVIDIA shader disk cache size in GiB (e.g. `10` for 10 GB).
    pub shader_cache_gb: u64,
    /// Detected primary storage device class (`nvme`, `sata_ssd`, `hdd`, `unknown`).
    pub storage_class: StorageIoClass,
    /// Active or expected I/O scheduler (`none`, `mq-deadline`, `bfq`).
    pub io_scheduler: String,
    /// Human-readable storage I/O badge (e.g. `"NVMe I/O"`).
    pub storage_label: String,
    /// Detected machine form factor (`desktop` vs `laptop`).
    pub form_factor: SystemFormFactor,
    /// Localized Portuguese form factor label (`Desktop` vs `Notebook`).
    pub form_factor_label: String,
    /// `true` when `kernel.split_lock_mitigate = 0` is configured or active.
    pub split_lock_mitigate_off: bool,
    /// `true` when TCP `bbr` congestion control is configured or active.
    pub tcp_bbr_configured: bool,
    /// Compact one-line badge shown in `lottus-welcome` and `lottus gaming status`.
    pub compact_badge: String,
}

impl HardwareTuningStatus {
    /// Formats the canonical compact badge string for `lottus-welcome` and CLI output.
    pub fn build_compact_badge(
        cpu_tier: CpuMicroarchTier,
        ntsync_active: bool,
        shader_cache_gb: u64,
        storage_class: StorageIoClass,
        form_factor: SystemFormFactor,
    ) -> String {
        let ntsync_part = if ntsync_active {
            "NTSYNC"
        } else {
            "NTSYNC fallback"
        };
        let shader_part = if shader_cache_gb > 0 {
            format!("Shader Cache {shader_cache_gb} GB")
        } else {
            "Shader Cache padrão".to_owned()
        };
        format!(
            "CPU {} · {} · {} · {} I/O · {}",
            cpu_tier.label(),
            ntsync_part,
            shader_part,
            storage_class.label(),
            form_factor.label()
        )
    }
}

/// Probed ZRAM configuration and live runtime state (`/etc/systemd/zram-generator.conf` + sysfs).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZramStatus {
    /// `true` when `/etc/systemd/zram-generator.conf` defines `[zram0]`.
    pub configured: bool,
    /// `true` when `/sys/block/zram0/disksize` is non-zero or `/dev/zram0` is active in `/proc/swaps`.
    pub active: bool,
    /// Effective compression algorithm (e.g. `"lz4"`, `"zstd"`, `"desconhecido"`).
    pub algorithm: String,
    /// Configured `zram-size` expression from `zram-generator.conf`, if present.
    pub configured_size: Option<String>,
    /// Live active ZRAM capacity in MiB, when active.
    pub active_size_mib: Option<u64>,
    /// Effective `vm.swappiness` value from `/proc/sys/vm/swappiness` or `99-lottus-zram.conf`.
    pub swappiness: Option<u32>,
}

/// Complete **Lottus Gaming Pro & Hardware Tuning** runtime diagnostic snapshot (`lottus gaming status`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct GamingProStatus {
    /// Currently selected Gaming Pro mode (`auto`, `gaming`, `balanced`).
    pub mode: GamingProMode,
    /// Localized label for [`Self::mode`].
    pub mode_label: String,
    /// Detected GPU vendor (`nvidia`, `amd`, `intel`, `unknown`).
    pub gpu_vendor: GpuVendor,
    /// `true` when NVIDIA kernel driver is active (and `nomodeset` is not set).
    pub nvidia_active: bool,
    /// Human-readable GPU summary including fallback note for non-NVIDIA hardware.
    pub gpu_summary: String,
    /// `true` when `/sys/kernel/sched_ext` exists on the running kernel.
    pub sched_ext_available: bool,
    /// Active CPU scheduler (e.g. `"scx_lavd"` or `"EEVDF (fallback nativo do kernel)"`).
    pub active_scheduler: String,
    /// `true` when `scxctl` / `scx_loader` is installed.
    pub scx_loader_available: bool,
    /// ZRAM low-latency LZ4 status.
    pub zram: ZramStatus,
    /// `true` when `gamemoderun` is available on `$PATH`.
    pub gamemode_available: bool,
    /// `true` if conflicting `ananicy-cpp` binary/service was detected (must be `false`).
    pub ananicy_conflict_detected: bool,
    /// `true` when `mangohud` is available for `LOTTUS_HUD=1`.
    pub mangohud_available: bool,
    /// `true` when `/usr/bin/lottus-game-run` is present.
    pub wrapper_available: bool,
    /// Active or expected power profile (`performance`, `balanced`, etc.).
    pub power_profile: String,
    /// Stage 3.6 Hardware Tuning status (CPU tier, `NTSYNC`, Shader Cache 10 GB, I/O, form factor).
    pub hardware_tuning: HardwareTuningStatus,
    /// Recommended Steam/Heroic/Lutris launch command (`lottus-game-run %command%`).
    pub launch_command: String,
    /// One-line Portuguese status headline.
    pub summary: String,
    /// Actionable non-fatal notes (e.g. fallback active on `linux-lts` or non-NVIDIA GPU).
    pub notes: Vec<String>,
}

/// Injectable filesystem paths for deterministic cross-platform probing and unit testing.
#[derive(Debug, Clone)]
pub struct GamingProProbePaths {
    /// Root filesystem directory (default: `/`).
    pub root_dir: PathBuf,
    /// Linux `sysfs` mount root (default: `/sys`).
    pub sysfs_root: PathBuf,
    /// Linux `procfs` mount root (default: `/proc`).
    pub procfs_root: PathBuf,
    /// Executable search directories (default: `$PATH` + `/usr/bin`).
    pub path_dirs: Vec<PathBuf>,
    /// File storing the user's persisted Gaming Pro mode (`auto`, `gaming`, `balanced`).
    pub mode_state_file: PathBuf,
}

impl GamingProProbePaths {
    /// Builds default Linux host probe paths.
    pub fn linux_defaults() -> Self {
        let mut path_dirs: Vec<PathBuf> = std::env::var_os("PATH")
            .map(|raw| std::env::split_paths(&raw).collect())
            .unwrap_or_default();
        let usr_bin = PathBuf::from("/usr/bin");
        if !path_dirs.contains(&usr_bin) {
            path_dirs.push(usr_bin);
        }

        Self {
            root_dir: PathBuf::from("/"),
            sysfs_root: PathBuf::from("/sys"),
            procfs_root: PathBuf::from("/proc"),
            path_dirs,
            mode_state_file: default_mode_state_path(),
        }
    }
}

/// Resolves the persisted mode file path (`$XDG_CONFIG_HOME/lottus/gaming-pro-mode` or `~/.config/...`).
pub fn default_mode_state_path() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
        && !xdg.is_empty()
    {
        return PathBuf::from(xdg).join("lottus/gaming-pro-mode");
    }
    if let Some(home) = std::env::var_os("HOME")
        && !home.is_empty()
    {
        return PathBuf::from(home).join(".config/lottus/gaming-pro-mode");
    }
    std::env::temp_dir().join("lottus-gaming-pro-mode")
}

/// Parses the active algorithm inside `/sys/block/zram0/comp_algorithm` (e.g. `lzo [lz4] zstd`).
pub fn parse_zram_comp_algorithm(raw: &str) -> Option<String> {
    for token in raw.split_whitespace() {
        if let Some(active) = token.strip_prefix('[').and_then(|s| s.strip_suffix(']'))
            && !active.is_empty()
        {
            return Some(active.to_owned());
        }
    }
    raw.split_whitespace().next().map(ToOwned::to_owned)
}

/// Parses `compression-algorithm` and `zram-size` keys from `zram-generator.conf`.
pub fn parse_zram_generator_conf(raw: &str) -> (bool, Option<String>, Option<String>) {
    let mut in_zram0 = false;
    let mut found_zram0 = false;
    let mut algo = None;
    let mut size = None;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_zram0 = trimmed.eq_ignore_ascii_case("[zram0]");
            if in_zram0 {
                found_zram0 = true;
            }
            continue;
        }
        if !in_zram0 {
            continue;
        }
        if let Some((key, val)) = trimmed.split_once('=') {
            let k = key.trim();
            let v = val.trim();
            if k.eq_ignore_ascii_case("compression-algorithm") && !v.is_empty() {
                algo = Some(v.to_owned());
            } else if k.eq_ignore_ascii_case("zram-size") && !v.is_empty() {
                size = Some(v.to_owned());
            }
        }
    }

    (found_zram0, algo, size)
}

/// Parses `vm.swappiness` from a sysctl drop-in file.
pub fn parse_sysctl_swappiness(raw: &str) -> Option<u32> {
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=')
            && k.trim() == "vm.swappiness"
        {
            return v.trim().parse::<u32>().ok();
        }
    }
    None
}

/// Parses `KEY=VALUE` pairs from `/etc/lottus/hardware-tuning.env` or `/etc/environment.d/*.conf`.
pub fn parse_key_value_env(raw: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((key, val)) = trimmed.split_once('=') {
            let k = key.trim();
            let v = val.trim().trim_matches('"').trim_matches('\'');
            if !k.is_empty() {
                map.insert(k.to_owned(), v.to_owned());
            }
        }
    }
    map
}

/// Detects the CPU microarchitecture tier (`znver4`, `x86-64-v4`, `x86-64-v3`, `x86-64`)
/// deterministically from `ld-linux-x86-64.so.2 --help` output and/or `/proc/cpuinfo`.
pub fn detect_cpu_microarch_tier(ld_help_stdout: Option<&str>, cpuinfo: &str) -> CpuMicroarchTier {
    let is_amd = cpuinfo.lines().any(|line| {
        line.split_once(':').is_some_and(|(k, v)| {
            k.trim() == "vendor_id" && v.trim().eq_ignore_ascii_case("AuthenticAMD")
        })
    });

    if let Some(ld_out) = ld_help_stdout {
        if ld_out.contains("x86-64-v4 (supported, searched)") {
            return if is_amd {
                CpuMicroarchTier::Znver4
            } else {
                CpuMicroarchTier::X86_64V4
            };
        }
        if ld_out.contains("x86-64-v3 (supported, searched)") {
            return CpuMicroarchTier::X86_64V3;
        }
        if !ld_out.trim().is_empty() {
            return CpuMicroarchTier::X86_64;
        }
    }

    // Fallback: inspect `/proc/cpuinfo` flags when ld.so output is unavailable (e.g. unit tests)
    let flags_line = cpuinfo
        .lines()
        .find_map(|line| {
            let (k, v) = line.split_once(':')?;
            if k.trim() == "flags" { Some(v) } else { None }
        })
        .unwrap_or_default();
    let has_flag = |flag: &str| flags_line.split_whitespace().any(|tok| tok == flag);

    let has_v4 = ["avx512f", "avx512bw", "avx512cd", "avx512dq", "avx512vl"]
        .iter()
        .all(|f| has_flag(f));
    if has_v4 {
        return if is_amd {
            CpuMicroarchTier::Znver4
        } else {
            CpuMicroarchTier::X86_64V4
        };
    }

    let has_v3 = ["avx2", "bmi1", "bmi2", "fma", "movbe", "xsave"]
        .iter()
        .all(|f| has_flag(f));
    if has_v3 {
        return CpuMicroarchTier::X86_64V3;
    }

    CpuMicroarchTier::X86_64
}

/// Parses configured NVIDIA shader disk cache size in GiB from `90-lottus-nvidia-shaders.conf`.
pub fn parse_nvidia_shader_cache_gb(raw: &str) -> Option<u64> {
    let env = parse_key_value_env(raw);
    if env.get("__GL_SHADER_DISK_CACHE").map(String::as_str) == Some("0") {
        return Some(0);
    }
    let bytes = env
        .get("__GL_SHADER_DISK_CACHE_SIZE")
        .and_then(|v| v.parse::<u64>().ok())?;
    Some(bytes / (1024 * 1024 * 1024))
}

/// Reads the persisted [`GamingProMode`] from `path`, defaulting to [`GamingProMode::Auto`].
pub fn read_persisted_gaming_mode(path: &Path) -> GamingProMode {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| GamingProMode::from_slug(&raw))
        .unwrap_or(GamingProMode::Auto)
}

/// Writes the selected [`GamingProMode`] cleanly to `path`.
pub fn write_persisted_gaming_mode(path: &Path, mode: GamingProMode) -> std::io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, format!("{}\n", mode.slug()))
}

/// Probes the full **Lottus Gaming Pro & Hardware Tuning** status on the active host.
pub fn probe_host_gaming_pro() -> GamingProStatus {
    #[cfg(target_os = "linux")]
    {
        let paths = GamingProProbePaths::linux_defaults();
        probe_gaming_pro_with_paths(&paths, None)
    }

    #[cfg(not(target_os = "linux"))]
    {
        simulated_gaming_pro_status(GamingProMode::Auto)
    }
}

/// Produces a deterministic Windows/test fallback status snapshot.
pub fn simulated_gaming_pro_status(mode: GamingProMode) -> GamingProStatus {
    let hardware_tuning = HardwareTuningStatus {
        cpu_tier: CpuMicroarchTier::X86_64V3,
        cpu_tier_label: CpuMicroarchTier::X86_64V3.label().to_owned(),
        cachyos_repo_tier: CpuMicroarchTier::X86_64V3.cachyos_repo_tier().to_owned(),
        ntsync_active: true,
        ntsync_label: "NTSYNC".to_owned(),
        shader_cache_gb: 10,
        storage_class: StorageIoClass::Nvme,
        io_scheduler: "none".to_owned(),
        storage_label: "NVMe I/O (none)".to_owned(),
        form_factor: SystemFormFactor::Desktop,
        form_factor_label: SystemFormFactor::Desktop.label().to_owned(),
        split_lock_mitigate_off: true,
        tcp_bbr_configured: true,
        compact_badge: HardwareTuningStatus::build_compact_badge(
            CpuMicroarchTier::X86_64V3,
            true,
            10,
            StorageIoClass::Nvme,
            SystemFormFactor::Desktop,
        ),
    };

    GamingProStatus {
        mode,
        mode_label: mode.label().to_owned(),
        gpu_vendor: GpuVendor::Nvidia,
        nvidia_active: true,
        gpu_summary: "NVIDIA (modo dev/simulado — NVAPI + shader cache 10 GB prontos no Linux)"
            .to_owned(),
        sched_ext_available: true,
        active_scheduler: "scx_lavd".to_owned(),
        scx_loader_available: true,
        zram: ZramStatus {
            configured: true,
            active: true,
            algorithm: "lz4".to_owned(),
            configured_size: Some("min(ram / 2, 8192)".to_owned()),
            active_size_mib: Some(8_192),
            swappiness: Some(100),
        },
        gamemode_available: true,
        ananicy_conflict_detected: false,
        mangohud_available: true,
        wrapper_available: true,
        power_profile: mode.power_profile_arg().to_owned(),
        hardware_tuning,
        launch_command: "lottus-game-run %command%".to_owned(),
        summary: format!(
            "Lottus Gaming Pro [{}] • scx_lavd • ZRAM lz4 • GameMode OK (zero ananicy-cpp)",
            mode.label()
        ),
        notes: vec!["Ambiente de desenvolvimento/simulação ativo.".to_owned()],
    }
}

/// Probes **Lottus Gaming Pro & Hardware Tuning** state deterministically using injectable filesystem paths.
#[allow(clippy::too_many_lines)]
pub fn probe_gaming_pro_with_paths(
    paths: &GamingProProbePaths,
    mode_override: Option<GamingProMode>,
) -> GamingProStatus {
    let mode = mode_override.unwrap_or_else(|| read_persisted_gaming_mode(&paths.mode_state_file));
    let mut notes = Vec::new();

    let cmdline = fs::read_to_string(paths.procfs_root.join("cmdline")).unwrap_or_default();
    let nomodeset = cmdline.split_whitespace().any(|tok| tok == "nomodeset");

    let (gpu_vendor, nvidia_active, gpu_summary) =
        detect_gpu_from_sysfs(&paths.sysfs_root, nomodeset);
    if !nvidia_active {
        notes.push(
            "GPU NVIDIA não detectada (ou nomodeset ativo): lottus-game-run usa fallback limpo sem flags NVIDIA."
                .to_owned(),
        );
    }

    let sched_ext_root = paths.sysfs_root.join("kernel/sched_ext");
    let sched_ext_available = sched_ext_root.exists();
    let scx_loader_available = find_bin(&paths.path_dirs, "scxctl").is_some()
        || find_bin(&paths.path_dirs, "scx_loader").is_some();

    let active_scheduler = if sched_ext_available {
        let state = fs::read_to_string(sched_ext_root.join("state"))
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        let ops = fs::read_to_string(sched_ext_root.join("root/ops"))
            .unwrap_or_default()
            .trim()
            .to_owned();
        if state == "enabled" && !ops.is_empty() {
            ops
        } else if scx_loader_available {
            "scx_lavd (configurado via scx_loader)".to_owned()
        } else {
            "EEVDF (sched_ext disponível, inativo)".to_owned()
        }
    } else {
        notes.push(
            "sched_ext ausente neste kernel (ex.: linux-lts): fallback silencioso para EEVDF nativo sem erros."
                .to_owned(),
        );
        "EEVDF (fallback nativo do kernel)".to_owned()
    };

    let zram = probe_zram_from_paths(paths);
    let hardware_tuning = probe_hardware_tuning_from_paths(paths);
    let gamemode_available = find_bin(&paths.path_dirs, "gamemoderun").is_some();
    let mangohud_available = find_bin(&paths.path_dirs, "mangohud").is_some();
    let wrapper_available = find_bin(&paths.path_dirs, "lottus-game-run").is_some()
        || paths.root_dir.join("usr/bin/lottus-game-run").is_file();

    let ananicy_conflict_detected = find_bin(&paths.path_dirs, "ananicy-cpp").is_some()
        || paths
            .root_dir
            .join("etc/systemd/system/multi-user.target.wants/ananicy-cpp.service")
            .exists();
    if ananicy_conflict_detected {
        notes.push(
            "ALERTA: ananicy-cpp detectado; remova/desative para evitar conflito com gamemode."
                .to_owned(),
        );
    }

    let power_profile = probe_power_profile_from_sysfs(&paths.sysfs_root).unwrap_or_else(|| {
        if mode == GamingProMode::Auto {
            hardware_tuning
                .form_factor
                .recommended_power_profile()
                .to_owned()
        } else {
            mode.power_profile_arg().to_owned()
        }
    });

    let mut summary = String::new();
    let _ = write!(
        summary,
        "Lottus Gaming Pro [{}] • {} • ZRAM {} • {}",
        mode.label(),
        active_scheduler,
        zram.algorithm,
        if gamemode_available && !ananicy_conflict_detected {
            "GameMode OK (zero ananicy-cpp)"
        } else if ananicy_conflict_detected {
            "Conflito ananicy-cpp detectado"
        } else {
            "GameMode ausente"
        }
    );

    GamingProStatus {
        mode,
        mode_label: mode.label().to_owned(),
        gpu_vendor,
        nvidia_active,
        gpu_summary,
        sched_ext_available,
        active_scheduler,
        scx_loader_available,
        zram,
        gamemode_available,
        ananicy_conflict_detected,
        mangohud_available,
        wrapper_available,
        power_profile,
        hardware_tuning,
        launch_command: "lottus-game-run %command%".to_owned(),
        summary,
        notes,
    }
}

/// Persists and applies a **Lottus Gaming Pro** mode safely on the active host.
///
/// Never fails when `/sys/kernel/sched_ext` is missing (such as on `linux-lts`) or when
/// `scxctl` / `powerprofilesctl` are unavailable (containers, headless tests, Windows Dev).
pub fn apply_host_gaming_pro_mode(mode: GamingProMode) -> GamingProStatus {
    #[cfg(target_os = "linux")]
    {
        let paths = GamingProProbePaths::linux_defaults();
        let _ = write_persisted_gaming_mode(&paths.mode_state_file, mode);

        // Switch scx_loader mode ONLY when kernel exposes /sys/kernel/sched_ext
        if paths.sysfs_root.join("kernel/sched_ext").exists()
            && find_bin(&paths.path_dirs, "scxctl").is_some()
        {
            let switched = Command::new("scxctl")
                .args(["switch", "-s", "scx_lavd", "-m", mode.scxctl_mode_arg()])
                .status()
                .is_ok_and(|s| s.success());
            if !switched {
                let _ = Command::new("scxctl")
                    .args(["start", "-s", "scx_lavd", "-m", mode.scxctl_mode_arg()])
                    .status();
            }
        }

        if find_bin(&paths.path_dirs, "powerprofilesctl").is_some() {
            let _ = Command::new("powerprofilesctl")
                .args(["set", mode.power_profile_arg()])
                .status();
        }

        probe_gaming_pro_with_paths(&paths, Some(mode))
    }

    #[cfg(not(target_os = "linux"))]
    {
        simulated_gaming_pro_status(mode)
    }
}

fn find_bin(path_dirs: &[PathBuf], name: &str) -> Option<PathBuf> {
    path_dirs
        .iter()
        .map(|d| d.join(name))
        .find(|candidate| candidate.is_file())
}

fn detect_gpu_from_sysfs(sysfs_root: &Path, nomodeset: bool) -> (GpuVendor, bool, String) {
    if !nomodeset && sysfs_root.join("module/nvidia").exists() {
        return (
            GpuVendor::Nvidia,
            true,
            "NVIDIA (módulo ativo — shader cache 10 GB + NVAPI prontos)".to_owned(),
        );
    }

    let drm_dir = sysfs_root.join("class/drm");
    if let Ok(entries) = fs::read_dir(&drm_dir) {
        let mut cards: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("card") && !n.contains('-'))
            })
            .collect();
        cards.sort();

        for card in cards {
            let Ok(raw_vendor) = fs::read_to_string(card.join("device/vendor")) else {
                continue;
            };
            match raw_vendor.trim().to_ascii_lowercase().as_str() {
                "0x10de" => {
                    return if nomodeset {
                        (
                            GpuVendor::Nvidia,
                            false,
                            "NVIDIA detectada em Safe Graphics (nomodeset) — fallback limpo ativo"
                                .to_owned(),
                        )
                    } else {
                        (
                            GpuVendor::Nvidia,
                            false,
                            "NVIDIA PCI detectada (módulo nvidia inativo — fallback seguro ativo)"
                                .to_owned(),
                        )
                    };
                }
                "0x1002" => {
                    return (
                        GpuVendor::Amd,
                        false,
                        "AMD Radeon (fallback limpo Mesa/RADV sem flags NVIDIA)".to_owned(),
                    );
                }
                "0x8086" => {
                    return (
                        GpuVendor::Intel,
                        false,
                        "Intel Graphics (fallback limpo Mesa sem flags NVIDIA)".to_owned(),
                    );
                }
                _ => {}
            }
        }
    }

    (
        GpuVendor::Unknown,
        false,
        "GPU genérica / headless (fallback limpo sem flags NVIDIA)".to_owned(),
    )
}

fn probe_zram_from_paths(paths: &GamingProProbePaths) -> ZramStatus {
    let conf_path = paths.root_dir.join("etc/systemd/zram-generator.conf");
    let (configured, conf_algo, configured_size) = fs::read_to_string(&conf_path)
        .ok()
        .map_or((false, None, None), |raw| parse_zram_generator_conf(&raw));

    let sysfs_zram = paths.sysfs_root.join("block/zram0");
    let live_algo = fs::read_to_string(sysfs_zram.join("comp_algorithm"))
        .ok()
        .and_then(|raw| parse_zram_comp_algorithm(&raw));

    let disksize_bytes = fs::read_to_string(sysfs_zram.join("disksize"))
        .ok()
        .and_then(|raw| raw.trim().parse::<u64>().ok())
        .filter(|&bytes| bytes > 0);

    let swaps_active = fs::read_to_string(paths.procfs_root.join("swaps"))
        .is_ok_and(|raw| raw.contains("/dev/zram0"));

    let active = disksize_bytes.is_some() || swaps_active;
    let active_size_mib = disksize_bytes.map(|b| b / (1024 * 1024));

    let algorithm = live_algo
        .or(conf_algo)
        .unwrap_or_else(|| "não configurado".to_owned());

    let swappiness = fs::read_to_string(paths.procfs_root.join("sys/vm/swappiness"))
        .ok()
        .and_then(|raw| raw.trim().parse::<u32>().ok())
        .or_else(|| {
            fs::read_to_string(paths.root_dir.join("usr/lib/sysctl.d/99-lottus-zram.conf"))
                .ok()
                .and_then(|raw| parse_sysctl_swappiness(&raw))
        });

    ZramStatus {
        configured,
        active,
        algorithm,
        configured_size,
        active_size_mib,
        swappiness,
    }
}

fn probe_hardware_tuning_from_paths(paths: &GamingProProbePaths) -> HardwareTuningStatus {
    let env_map = fs::read_to_string(paths.root_dir.join("etc/lottus/hardware-tuning.env"))
        .ok()
        .map(|raw| parse_key_value_env(&raw))
        .unwrap_or_default();

    let cpuinfo = fs::read_to_string(paths.procfs_root.join("cpuinfo")).unwrap_or_default();
    let cpu_tier = env_map
        .get("LOTTUS_CPU_TIER")
        .and_then(|v| CpuMicroarchTier::from_slug(v))
        .unwrap_or_else(|| detect_cpu_microarch_tier(None, &cpuinfo));

    let cachyos_repo_tier = env_map
        .get("LOTTUS_CACHYOS_REPO_TIER")
        .cloned()
        .or_else(|| {
            let pac = fs::read_to_string(paths.root_dir.join("etc/pacman.conf")).ok()?;
            if pac.contains("[cachyos-znver4]") {
                Some("cachyos-znver4".to_owned())
            } else if pac.contains("[cachyos-v4]") {
                Some("cachyos-v4".to_owned())
            } else if pac.contains("[cachyos-v3]") {
                Some("cachyos-v3".to_owned())
            } else {
                None
            }
        })
        .unwrap_or_else(|| cpu_tier.cachyos_repo_tier().to_owned());

    let ntsync_active = paths.root_dir.join("dev/ntsync").exists()
        || env_map.get("LOTTUS_NTSYNC_READY").map(String::as_str) == Some("1");
    let ntsync_label = if ntsync_active {
        "NTSYNC".to_owned()
    } else {
        "NTSYNC (fallback)".to_owned()
    };

    let shader_cache_gb = fs::read_to_string(
        paths
            .root_dir
            .join("etc/environment.d/90-lottus-nvidia-shaders.conf"),
    )
    .ok()
    .and_then(|raw| parse_nvidia_shader_cache_gb(&raw))
    .or_else(|| {
        env_map
            .get("LOTTUS_SHADER_CACHE_BYTES")
            .and_then(|v| v.parse::<u64>().ok())
            .map(|bytes| bytes / (1024 * 1024 * 1024))
    })
    .unwrap_or(0);

    let (storage_class, io_scheduler) = detect_storage_io_from_paths(paths, &env_map);
    let storage_label = format!("{} I/O ({io_scheduler})", storage_class.label());

    let form_factor = detect_form_factor_from_paths(&paths.sysfs_root, &env_map);
    let form_factor_label = form_factor.label().to_owned();

    let tuning_sysctl = fs::read_to_string(
        paths
            .root_dir
            .join("usr/lib/sysctl.d/99-lottus-tuning.conf"),
    )
    .unwrap_or_default();
    let split_lock_mitigate_off =
        fs::read_to_string(paths.procfs_root.join("sys/kernel/split_lock_mitigate"))
            .is_ok_and(|v| v.trim() == "0")
            || tuning_sysctl.contains("kernel.split_lock_mitigate = 0");
    let tcp_bbr_configured = fs::read_to_string(
        paths
            .procfs_root
            .join("sys/net/ipv4/tcp_congestion_control"),
    )
    .is_ok_and(|v| v.trim() == "bbr")
        || tuning_sysctl.contains("net.ipv4.tcp_congestion_control = bbr");

    let compact_badge = HardwareTuningStatus::build_compact_badge(
        cpu_tier,
        ntsync_active,
        shader_cache_gb,
        storage_class,
        form_factor,
    );

    HardwareTuningStatus {
        cpu_tier,
        cpu_tier_label: cpu_tier.label().to_owned(),
        cachyos_repo_tier,
        ntsync_active,
        ntsync_label,
        shader_cache_gb,
        storage_class,
        io_scheduler,
        storage_label,
        form_factor,
        form_factor_label,
        split_lock_mitigate_off,
        tcp_bbr_configured,
        compact_badge,
    }
}

fn detect_storage_io_from_paths(
    paths: &GamingProProbePaths,
    env_map: &HashMap<String, String>,
) -> (StorageIoClass, String) {
    if let Some(cls) = env_map
        .get("LOTTUS_ROOT_DISK_TYPE")
        .and_then(|v| StorageIoClass::from_slug(v))
    {
        let sched = env_map
            .get("LOTTUS_IO_SCHEDULER")
            .cloned()
            .unwrap_or_else(|| cls.recommended_scheduler().to_owned());
        return (cls, sched);
    }

    let block_dir = paths.sysfs_root.join("block");
    let Ok(entries) = fs::read_dir(&block_dir) else {
        return (
            StorageIoClass::Unknown,
            StorageIoClass::Unknown.recommended_scheduler().to_owned(),
        );
    };

    let mut names: Vec<(String, PathBuf)> = entries
        .flatten()
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .filter(|(name, _)| {
            name.starts_with("nvme") || name.starts_with("sd") || name.starts_with("mmcblk")
        })
        .collect();
    names.sort_by(|a, b| a.0.cmp(&b.0));

    // Prefer NVMe > non-rotational SSD > rotational HDD for summary display
    if let Some((_, path)) = names.iter().find(|(n, _)| n.starts_with("nvme")) {
        let sched = read_active_io_scheduler(path).unwrap_or_else(|| "none".to_owned());
        return (StorageIoClass::Nvme, sched);
    }
    for (_, path) in &names {
        let rot = fs::read_to_string(path.join("queue/rotational"))
            .ok()
            .map(|s| s.trim().to_owned());
        if rot.as_deref() == Some("0") {
            let sched = read_active_io_scheduler(path).unwrap_or_else(|| "mq-deadline".to_owned());
            return (StorageIoClass::SataSsd, sched);
        }
    }
    for (_, path) in &names {
        let rot = fs::read_to_string(path.join("queue/rotational"))
            .ok()
            .map(|s| s.trim().to_owned());
        if rot.as_deref() == Some("1") {
            let sched = read_active_io_scheduler(path).unwrap_or_else(|| "bfq".to_owned());
            return (StorageIoClass::Hdd, sched);
        }
    }

    (
        StorageIoClass::Unknown,
        StorageIoClass::Unknown.recommended_scheduler().to_owned(),
    )
}

fn read_active_io_scheduler(block_dev_path: &Path) -> Option<String> {
    let raw = fs::read_to_string(block_dev_path.join("queue/scheduler")).ok()?;
    parse_zram_comp_algorithm(&raw)
}

fn detect_form_factor_from_paths(
    sysfs_root: &Path,
    env_map: &HashMap<String, String>,
) -> SystemFormFactor {
    if let Some(raw) = env_map.get("LOTTUS_FORM_FACTOR") {
        if raw.eq_ignore_ascii_case("laptop") || raw.eq_ignore_ascii_case("notebook") {
            return SystemFormFactor::Laptop;
        }
        if raw.eq_ignore_ascii_case("desktop") {
            return SystemFormFactor::Desktop;
        }
    }

    let ps_dir = sysfs_root.join("class/power_supply");
    if let Ok(entries) = fs::read_dir(&ps_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("BAT") {
                return SystemFormFactor::Laptop;
            }
            if fs::read_to_string(entry.path().join("type"))
                .is_ok_and(|t| t.trim().eq_ignore_ascii_case("Battery"))
            {
                return SystemFormFactor::Laptop;
            }
        }
    }

    SystemFormFactor::Desktop
}

fn probe_power_profile_from_sysfs(sysfs_root: &Path) -> Option<String> {
    let raw = fs::read_to_string(sysfs_root.join("firmware/acpi/platform_profile")).ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir = std::env::temp_dir().join(format!(
            "lottus-gaming-pro-{tag}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp root");
        dir
    }

    #[test]
    fn parses_mode_slugs_zram_conf_and_comp_algorithm() {
        assert_eq!(GamingProMode::from_slug("auto"), Some(GamingProMode::Auto));
        assert_eq!(
            GamingProMode::from_slug("GAMING"),
            Some(GamingProMode::Gaming)
        );
        assert_eq!(
            GamingProMode::from_slug("balanced"),
            Some(GamingProMode::Balanced)
        );
        assert_eq!(GamingProMode::from_slug("invalid"), None);

        assert_eq!(
            parse_zram_comp_algorithm("lzo lzo-rle [lz4] lz4hc zstd"),
            Some("lz4".to_owned())
        );
        let conf = "[zram0]\nzram-size = min(ram / 2, 8192)\ncompression-algorithm = lz4\n";
        let (found, algo, size) = parse_zram_generator_conf(conf);
        assert!(found);
        assert_eq!(algo.as_deref(), Some("lz4"));
        assert_eq!(size.as_deref(), Some("min(ram / 2, 8192)"));
    }

    #[test]
    fn detects_cpu_microarchitecture_tiers_v3_v4_znver4_and_generic_x86_64() {
        let ld_v4 = "Subdirectories of glibc-hwcaps directories, in priority order:\n  x86-64-v4 (supported, searched)\n  x86-64-v3 (supported, searched)\n";
        let ld_v3 =
            "  x86-64-v4\n  x86-64-v3 (supported, searched)\n  x86-64-v2 (supported, searched)\n";
        let ld_v2 = "  x86-64-v3\n  x86-64-v2 (supported, searched)\n";

        let amd_cpuinfo = "vendor_id\t: AuthenticAMD\nflags\t\t: avx2 avx512f avx512bw avx512cd avx512dq avx512vl\n";
        let intel_v4_cpuinfo = "vendor_id\t: GenuineIntel\nflags\t\t: avx2 avx512f avx512bw avx512cd avx512dq avx512vl\n";
        let xeon_v3_cpuinfo =
            "vendor_id\t: GenuineIntel\nflags\t\t: avx avx2 bmi1 bmi2 fma movbe xsave\n";
        let old_cpuinfo = "vendor_id\t: GenuineIntel\nflags\t\t: sse4_1 sse4_2 popcnt\n";

        // 1. ld.so detection (primary path used in post-install)
        assert_eq!(
            detect_cpu_microarch_tier(Some(ld_v4), amd_cpuinfo),
            CpuMicroarchTier::Znver4
        );
        assert_eq!(
            detect_cpu_microarch_tier(Some(ld_v4), intel_v4_cpuinfo),
            CpuMicroarchTier::X86_64V4
        );
        assert_eq!(
            detect_cpu_microarch_tier(Some(ld_v3), xeon_v3_cpuinfo),
            CpuMicroarchTier::X86_64V3
        );
        assert_eq!(
            detect_cpu_microarch_tier(Some(ld_v2), old_cpuinfo),
            CpuMicroarchTier::X86_64
        );

        // 2. /proc/cpuinfo fallback detection (runtime without ld.so exec)
        assert_eq!(
            detect_cpu_microarch_tier(None, amd_cpuinfo),
            CpuMicroarchTier::Znver4
        );
        assert_eq!(
            detect_cpu_microarch_tier(None, intel_v4_cpuinfo),
            CpuMicroarchTier::X86_64V4
        );
        assert_eq!(
            detect_cpu_microarch_tier(None, xeon_v3_cpuinfo),
            CpuMicroarchTier::X86_64V3
        );
        assert_eq!(
            detect_cpu_microarch_tier(None, old_cpuinfo),
            CpuMicroarchTier::X86_64
        );
    }

    #[test]
    fn probes_full_nvidia_sched_ext_lz4_zram_and_hardware_tuning_desktop_nvme() {
        let root = temp_root("nvidia-full");
        let sysfs = root.join("sys");
        let procfs = root.join("proc");
        let bin_dir = root.join("usr/bin");

        fs::create_dir_all(sysfs.join("module/nvidia")).expect("nvidia module");
        fs::create_dir_all(sysfs.join("kernel/sched_ext/root")).expect("sched_ext");
        fs::create_dir_all(sysfs.join("block/zram0")).expect("zram0");
        fs::create_dir_all(sysfs.join("block/nvme0n1/queue")).expect("nvme0n1");
        fs::create_dir_all(procfs.join("sys/vm")).expect("proc vm");
        fs::create_dir_all(root.join("dev")).expect("dev");
        fs::create_dir_all(root.join("etc/systemd")).expect("etc systemd");
        fs::create_dir_all(root.join("etc/environment.d")).expect("env.d");
        fs::create_dir_all(root.join("usr/lib/sysctl.d")).expect("sysctl.d");
        fs::create_dir_all(&bin_dir).expect("usr bin");

        fs::write(sysfs.join("kernel/sched_ext/state"), "enabled\n").expect("state");
        fs::write(sysfs.join("kernel/sched_ext/root/ops"), "scx_lavd\n").expect("ops");
        fs::write(sysfs.join("block/zram0/comp_algorithm"), "lzo [lz4] zstd\n").expect("algo");
        fs::write(
            sysfs.join("block/zram0/disksize"),
            format!("{}\n", 8_192u64 * 1024 * 1024),
        )
        .expect("disksize");
        fs::write(sysfs.join("block/nvme0n1/queue/rotational"), "0\n").expect("nvme rot");
        fs::write(
            sysfs.join("block/nvme0n1/queue/scheduler"),
            "[none] mq-deadline\n",
        )
        .expect("nvme sched");
        fs::write(root.join("dev/ntsync"), "").expect("dev ntsync");
        fs::write(procfs.join("cmdline"), "quiet splash nowatchdog\n").expect("cmdline");
        fs::write(
            procfs.join("cpuinfo"),
            "vendor_id\t: GenuineIntel\nflags\t\t: avx2 bmi1 bmi2 fma movbe xsave\n",
        )
        .expect("cpuinfo");
        fs::write(procfs.join("sys/vm/swappiness"), "100\n").expect("swappiness");
        fs::write(
            root.join("etc/systemd/zram-generator.conf"),
            "[zram0]\nzram-size = min(ram / 2, 8192)\ncompression-algorithm = lz4\n",
        )
        .expect("zram conf");
        fs::write(
            root.join("etc/environment.d/90-lottus-nvidia-shaders.conf"),
            "__GL_SHADER_DISK_CACHE=1\n__GL_SHADER_DISK_CACHE_SIZE=10737418240\n__GL_SHADER_DISK_CACHE_SKIP_CLEANUP=1\n",
        )
        .expect("shader cache conf");
        fs::write(
            root.join("usr/lib/sysctl.d/99-lottus-tuning.conf"),
            "kernel.split_lock_mitigate = 0\nvm.max_map_count = 1048576\nnet.ipv4.tcp_congestion_control = bbr\n",
        )
        .expect("tuning sysctl");
        for bin in ["gamemoderun", "mangohud", "scxctl", "lottus-game-run"] {
            fs::write(bin_dir.join(bin), "#!/bin/sh\n").expect("write bin");
        }

        let mode_file = root.join("state/gaming-pro-mode");
        write_persisted_gaming_mode(&mode_file, GamingProMode::Gaming).expect("persist mode");

        let paths = GamingProProbePaths {
            root_dir: root.clone(),
            sysfs_root: sysfs,
            procfs_root: procfs,
            path_dirs: vec![bin_dir],
            mode_state_file: mode_file,
        };

        let status = probe_gaming_pro_with_paths(&paths, None);
        assert_eq!(status.mode, GamingProMode::Gaming);
        assert_eq!(status.gpu_vendor, GpuVendor::Nvidia);
        assert!(status.nvidia_active);
        assert!(status.sched_ext_available);
        assert_eq!(status.active_scheduler, "scx_lavd");
        assert!(status.scx_loader_available);
        assert!(status.zram.configured);
        assert!(status.zram.active);
        assert_eq!(status.zram.algorithm, "lz4");
        assert_eq!(status.zram.active_size_mib, Some(8_192));
        assert_eq!(status.zram.swappiness, Some(100));
        assert!(status.gamemode_available);
        assert!(!status.ananicy_conflict_detected);
        assert!(status.mangohud_available);
        assert!(status.wrapper_available);
        assert_eq!(status.launch_command, "lottus-game-run %command%");

        // Stage 3.6 Hardware Tuning assertions
        assert_eq!(status.hardware_tuning.cpu_tier, CpuMicroarchTier::X86_64V3);
        assert_eq!(status.hardware_tuning.cachyos_repo_tier, "cachyos-v3");
        assert!(status.hardware_tuning.ntsync_active);
        assert_eq!(status.hardware_tuning.shader_cache_gb, 10);
        assert_eq!(status.hardware_tuning.storage_class, StorageIoClass::Nvme);
        assert_eq!(status.hardware_tuning.io_scheduler, "none");
        assert_eq!(
            status.hardware_tuning.form_factor,
            SystemFormFactor::Desktop
        );
        assert!(status.hardware_tuning.split_lock_mitigate_off);
        assert!(status.hardware_tuning.tcp_bbr_configured);
        assert!(
            status
                .hardware_tuning
                .compact_badge
                .contains("CPU x86-64-v3 · NTSYNC · Shader Cache 10 GB · NVMe I/O")
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn handles_non_nvidia_amd_laptop_hdd_and_missing_sched_ext_ntsync_fallback() {
        let root = temp_root("amd-laptop-hdd-fallback");
        let sysfs = root.join("sys");
        let procfs = root.join("proc");
        let bin_dir = root.join("usr/bin");

        fs::create_dir_all(sysfs.join("class/drm/card0/device")).expect("amd drm");
        fs::create_dir_all(sysfs.join("class/power_supply/BAT0")).expect("battery");
        fs::create_dir_all(sysfs.join("block/sda/queue")).expect("hdd");
        fs::create_dir_all(&procfs).expect("proc");
        fs::create_dir_all(&bin_dir).expect("bin");
        fs::create_dir_all(root.join("etc/systemd")).expect("etc systemd");
        fs::create_dir_all(root.join("usr/lib/sysctl.d")).expect("sysctl");

        fs::write(sysfs.join("class/drm/card0/device/vendor"), "0x1002\n").expect("amd vendor");
        fs::write(sysfs.join("class/power_supply/BAT0/type"), "Battery\n").expect("bat type");
        fs::write(sysfs.join("block/sda/queue/rotational"), "1\n").expect("hdd rot");
        fs::write(
            sysfs.join("block/sda/queue/scheduler"),
            "mq-deadline [bfq] none\n",
        )
        .expect("hdd sched");
        fs::write(procfs.join("cmdline"), "quiet nowatchdog\n").expect("cmdline");
        fs::write(
            procfs.join("cpuinfo"),
            "vendor_id\t: AuthenticAMD\nflags\t\t: avx2 avx512f avx512bw avx512cd avx512dq avx512vl\n",
        )
        .expect("amd zen4 cpuinfo");
        fs::write(
            root.join("etc/systemd/zram-generator.conf"),
            "[zram0]\nzram-size = min(ram / 2, 8192)\ncompression-algorithm = lz4\n",
        )
        .expect("zram conf");
        fs::write(
            root.join("usr/lib/sysctl.d/99-lottus-zram.conf"),
            "vm.page-cluster = 0\nvm.swappiness = 100\n",
        )
        .expect("zram sysctl");
        fs::write(bin_dir.join("gamemoderun"), "#!/bin/sh\n").expect("gamemode");

        let paths = GamingProProbePaths {
            root_dir: root.clone(),
            sysfs_root: sysfs,
            procfs_root: procfs,
            path_dirs: vec![bin_dir],
            mode_state_file: root.join("missing/mode"),
        };

        let status = probe_gaming_pro_with_paths(&paths, None);
        assert_eq!(status.gpu_vendor, GpuVendor::Amd);
        assert!(!status.nvidia_active);
        assert!(status.gpu_summary.contains("AMD"));
        assert!(!status.sched_ext_available);
        assert!(status.active_scheduler.contains("EEVDF"));
        assert_eq!(status.power_profile, "balanced");
        assert_eq!(status.hardware_tuning.cpu_tier, CpuMicroarchTier::Znver4);
        assert_eq!(status.hardware_tuning.cachyos_repo_tier, "cachyos-znver4");
        assert!(!status.hardware_tuning.ntsync_active);
        assert_eq!(status.hardware_tuning.storage_class, StorageIoClass::Hdd);
        assert_eq!(status.hardware_tuning.io_scheduler, "bfq");
        assert_eq!(status.hardware_tuning.form_factor, SystemFormFactor::Laptop);
        assert!(status.hardware_tuning.compact_badge.contains("HDD I/O"));
        assert!(status.hardware_tuning.compact_badge.contains("Notebook"));
        assert!(status.notes.iter().any(|n| n.contains("sched_ext ausente")));
        assert!(
            status
                .notes
                .iter()
                .any(|n| n.contains("GPU NVIDIA não detectada"))
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn probes_sata_ssd_and_persisted_hardware_tuning_env_file() {
        let root = temp_root("sata-ssd-env");
        let sysfs = root.join("sys");
        fs::create_dir_all(sysfs.join("block/sda/queue")).expect("sata ssd");
        fs::create_dir_all(root.join("etc/lottus")).expect("etc lottus");
        fs::write(sysfs.join("block/sda/queue/rotational"), "0\n").expect("ssd rot");
        fs::write(
            sysfs.join("block/sda/queue/scheduler"),
            "[mq-deadline] bfq none\n",
        )
        .expect("ssd sched");
        fs::write(
            root.join("etc/lottus/hardware-tuning.env"),
            "LOTTUS_CPU_TIER=x86-64-v4\nLOTTUS_CACHYOS_REPO_TIER=cachyos-v4\nLOTTUS_FORM_FACTOR=desktop\nLOTTUS_ROOT_DISK_TYPE=ssd\nLOTTUS_IO_SCHEDULER=mq-deadline\nLOTTUS_SHADER_CACHE_BYTES=10737418240\nLOTTUS_NTSYNC_READY=1\n",
        )
        .expect("env file");

        let paths = GamingProProbePaths {
            root_dir: root.clone(),
            sysfs_root: sysfs,
            procfs_root: root.join("proc"),
            path_dirs: Vec::new(),
            mode_state_file: root.join("mode"),
        };

        let status = probe_gaming_pro_with_paths(&paths, None);
        assert_eq!(status.hardware_tuning.cpu_tier, CpuMicroarchTier::X86_64V4);
        assert_eq!(status.hardware_tuning.cachyos_repo_tier, "cachyos-v4");
        assert!(status.hardware_tuning.ntsync_active);
        assert_eq!(status.hardware_tuning.shader_cache_gb, 10);
        assert_eq!(
            status.hardware_tuning.storage_class,
            StorageIoClass::SataSsd
        );
        assert_eq!(status.hardware_tuning.io_scheduler, "mq-deadline");
        assert_eq!(
            status.hardware_tuning.form_factor,
            SystemFormFactor::Desktop
        );
        assert!(
            status
                .hardware_tuning
                .compact_badge
                .contains("SATA SSD I/O")
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn flags_ananicy_cpp_conflict_if_present() {
        let root = temp_root("ananicy-conflict");
        let bin_dir = root.join("usr/bin");
        fs::create_dir_all(&bin_dir).expect("bin");
        fs::write(bin_dir.join("ananicy-cpp"), "#!/bin/sh\n").expect("ananicy");
        fs::write(bin_dir.join("gamemoderun"), "#!/bin/sh\n").expect("gamemode");

        let paths = GamingProProbePaths {
            root_dir: root.clone(),
            sysfs_root: root.join("sys"),
            procfs_root: root.join("proc"),
            path_dirs: vec![bin_dir],
            mode_state_file: root.join("mode"),
        };

        let status = probe_gaming_pro_with_paths(&paths, None);
        assert!(status.ananicy_conflict_detected);
        assert!(status.notes.iter().any(|n| n.contains("ananicy-cpp")));

        let _ = fs::remove_dir_all(&root);
    }
}

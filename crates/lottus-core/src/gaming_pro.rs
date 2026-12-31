//! **Lottus Gaming Pro** (Stage 3.5) — pure-Rust (`#![forbid(unsafe_code)]`) status prober and
//! mode controller for low-latency LZ4 ZRAM, `scx_loader` (`sched_ext` with EEVDF fallback),
//! Feral `GameMode` (verifying zero `ananicy-cpp` conflict), GPU vendor detection (NVIDIA with
//! clean AMD/Intel/generic fallback), and `/usr/bin/lottus-game-run`.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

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

/// Complete **Lottus Gaming Pro** runtime diagnostic snapshot (`lottus gaming status`).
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
    /// `true` when `lottus.gpu_unlock=0` opt-in safety is preserved.
    pub gpu_unlock_opt_in_safe: bool,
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

/// Probes the full **Lottus Gaming Pro** status on the active host.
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
    GamingProStatus {
        mode,
        mode_label: mode.label().to_owned(),
        gpu_vendor: GpuVendor::Nvidia,
        nvidia_active: true,
        gpu_summary: "NVIDIA (modo dev/simulado — NVAPI + shader cache prontos no Linux)"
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
        gpu_unlock_opt_in_safe: true,
        launch_command: "lottus-game-run %command%".to_owned(),
        summary: format!(
            "Lottus Gaming Pro [{}] • scx_lavd • ZRAM lz4 • GameMode OK (zero ananicy-cpp)",
            mode.label()
        ),
        notes: vec!["Ambiente de desenvolvimento/simulação ativo.".to_owned()],
    }
}

/// Probes **Lottus Gaming Pro** state deterministically using injectable filesystem paths.
#[allow(clippy::too_many_lines)]
pub fn probe_gaming_pro_with_paths(
    paths: &GamingProProbePaths,
    mode_override: Option<GamingProMode>,
) -> GamingProStatus {
    let mode = mode_override.unwrap_or_else(|| read_persisted_gaming_mode(&paths.mode_state_file));
    let mut notes = Vec::new();

    let cmdline = fs::read_to_string(paths.procfs_root.join("cmdline")).unwrap_or_default();
    let nomodeset = cmdline.split_whitespace().any(|tok| tok == "nomodeset");
    let gpu_unlock_forced_on = cmdline
        .split_whitespace()
        .any(|tok| tok == "lottus.gpu_unlock=1");
    let gpu_unlock_opt_in_safe = !gpu_unlock_forced_on;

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

    let power_profile = probe_power_profile_from_sysfs(&paths.sysfs_root)
        .unwrap_or_else(|| mode.power_profile_arg().to_owned());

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
        gpu_unlock_opt_in_safe,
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
            "NVIDIA (módulo ativo — shader cache persistente + NVAPI prontos)".to_owned(),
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
    fn probes_full_nvidia_sched_ext_lz4_zram_and_gamemode_cleanly() {
        let root = temp_root("nvidia-full");
        let sysfs = root.join("sys");
        let procfs = root.join("proc");
        let bin_dir = root.join("usr/bin");

        fs::create_dir_all(sysfs.join("module/nvidia")).expect("nvidia module");
        fs::create_dir_all(sysfs.join("kernel/sched_ext/root")).expect("sched_ext");
        fs::create_dir_all(sysfs.join("block/zram0")).expect("zram0");
        fs::create_dir_all(procfs.join("sys/vm")).expect("proc vm");
        fs::create_dir_all(root.join("etc/systemd")).expect("etc systemd");
        fs::create_dir_all(&bin_dir).expect("usr bin");

        fs::write(sysfs.join("kernel/sched_ext/state"), "enabled\n").expect("state");
        fs::write(sysfs.join("kernel/sched_ext/root/ops"), "scx_lavd\n").expect("ops");
        fs::write(sysfs.join("block/zram0/comp_algorithm"), "lzo [lz4] zstd\n").expect("algo");
        fs::write(
            sysfs.join("block/zram0/disksize"),
            format!("{}\n", 8_192u64 * 1024 * 1024),
        )
        .expect("disksize");
        fs::write(procfs.join("cmdline"), "quiet splash lottus.gpu_unlock=0\n").expect("cmdline");
        fs::write(procfs.join("sys/vm/swappiness"), "100\n").expect("swappiness");
        fs::write(
            root.join("etc/systemd/zram-generator.conf"),
            "[zram0]\nzram-size = min(ram / 2, 8192)\ncompression-algorithm = lz4\n",
        )
        .expect("zram conf");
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
        assert!(status.gpu_unlock_opt_in_safe);
        assert_eq!(status.launch_command, "lottus-game-run %command%");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn handles_non_nvidia_amd_fallback_and_missing_sched_ext_on_lts_cleanly() {
        let root = temp_root("amd-lts-fallback");
        let sysfs = root.join("sys");
        let procfs = root.join("proc");
        let bin_dir = root.join("usr/bin");

        fs::create_dir_all(sysfs.join("class/drm/card0/device")).expect("amd drm");
        fs::create_dir_all(&procfs).expect("proc");
        fs::create_dir_all(&bin_dir).expect("bin");
        fs::create_dir_all(root.join("etc/systemd")).expect("etc systemd");
        fs::create_dir_all(root.join("usr/lib/sysctl.d")).expect("sysctl");

        fs::write(sysfs.join("class/drm/card0/device/vendor"), "0x1002\n").expect("amd vendor");
        fs::write(procfs.join("cmdline"), "quiet lottus.gpu_unlock=0\n").expect("cmdline");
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

        let status = probe_gaming_pro_with_paths(&paths, Some(GamingProMode::Balanced));
        assert_eq!(status.mode, GamingProMode::Balanced);
        assert_eq!(status.gpu_vendor, GpuVendor::Amd);
        assert!(!status.nvidia_active);
        assert!(status.gpu_summary.contains("AMD"));
        assert!(!status.sched_ext_available);
        assert!(status.active_scheduler.contains("EEVDF"));
        assert_eq!(status.zram.algorithm, "lz4");
        assert_eq!(status.zram.swappiness, Some(100));
        assert!(!status.ananicy_conflict_detected);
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

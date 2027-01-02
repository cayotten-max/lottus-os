//! Versioned NDJSON request/response protocol and typed snapshots shared by `lottusd` and `lottus`.

use lottus_core::{
    AppBoxEntry, AppBoxInstallOptions, AppBoxMutationReport, AppImageInspection, DisplayInfo,
    DoctorReport, GamingProMode, GamingProStatus, GpuTelemetry, HarmonizedAppEntry,
    HarmonizerMutationReport, HarmonizerProfile, KernelInfo, SchedulerStatus, VisualThemeMode,
    VisualThemeStatus,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::error::{IpcError, IpcResult};

/// Current wire protocol version validated on every NDJSON envelope.
pub const IPC_PROTOCOL_VERSION: u32 = 1;

/// Maximum NDJSON message frame size (`1 MiB`) guarding against unbounded memory allocation.
pub const MAX_NDJSON_LINE_BYTES: usize = 1_048_576;

/// Versioned request envelope written as a single NDJSON line from client to `lottusd`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IpcRequestEnvelope {
    /// Wire protocol version (`IPC_PROTOCOL_VERSION`).
    pub protocol_version: u32,
    /// Client-assigned correlation identifier echoed back in [`IpcResponseEnvelope`].
    pub request_id: u64,
    /// Requested operation payload.
    pub request: IpcRequest,
}

impl IpcRequestEnvelope {
    /// Wraps an [`IpcRequest`] using [`IPC_PROTOCOL_VERSION`].
    pub const fn new(request_id: u64, request: IpcRequest) -> Self {
        Self {
            protocol_version: IPC_PROTOCOL_VERSION,
            request_id,
            request,
        }
    }
}

/// Versioned response envelope written as a single NDJSON line from `lottusd` to client.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IpcResponseEnvelope {
    /// Wire protocol version (`IPC_PROTOCOL_VERSION`).
    pub protocol_version: u32,
    /// Correlation identifier matching the initiating [`IpcRequestEnvelope`].
    pub request_id: u64,
    /// Structured daemon reply payload.
    pub response: IpcResponse,
}

impl IpcResponseEnvelope {
    /// Wraps an [`IpcResponse`] using [`IPC_PROTOCOL_VERSION`].
    pub const fn new(request_id: u64, response: IpcResponse) -> Self {
        Self {
            protocol_version: IPC_PROTOCOL_VERSION,
            request_id,
            response,
        }
    }
}

/// Named multi-monitor display presets accepted by `lottus display profile`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DisplayProfileArg {
    /// `4k-hdr`: 4K HDR10 (`BT.2020 PQ`) with 280 nits SDR brightness and 150% scale.
    #[serde(rename = "4k-hdr")]
    FourKHdr,
    /// `competitive`: 165Hz, VRR ON, HDR OFF, 100% scale for lowest latency.
    Competitive,
    /// `dual`: balanced dual-monitor preset (165Hz SDR primary + 4K HDR secondary).
    Dual,
}

impl DisplayProfileArg {
    /// Canonical CLI slug.
    pub const fn slug(self) -> &'static str {
        match self {
            Self::FourKHdr => "4k-hdr",
            Self::Competitive => "competitive",
            Self::Dual => "dual",
        }
    }

    /// Parses a CLI slug cleanly.
    pub fn from_slug(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "4k-hdr" | "4khdr" | "hdr" => Some(Self::FourKHdr),
            "competitive" | "165hz" | "competitivo" => Some(Self::Competitive),
            "dual" | "balanced" | "balanced-dual" => Some(Self::Dual),
            _ => None,
        }
    }
}

/// Named CPU schedulers accepted by `lottus scheduler set`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SchedulerChoiceArg {
    /// `scx_lavd` (`sched_ext`) ultra-low latency scheduler.
    ScxLavd,
    /// `scx_rusty` (`sched_ext`) multi-core Intel Xeon scheduler.
    ScxRusty,
    /// `BORE` Burst-Oriented Response Enhancer kernel scheduler.
    Bore,
}

impl SchedulerChoiceArg {
    /// Canonical CLI slug.
    pub const fn slug(self) -> &'static str {
        match self {
            Self::ScxLavd => "scx-lavd",
            Self::ScxRusty => "scx-rusty",
            Self::Bore => "bore",
        }
    }

    /// Parses a CLI slug (`scx-lavd`, `scx_lavd`, `scx-rusty`, `bore`) cleanly.
    pub fn from_slug(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "scx-lavd" | "scx_lavd" | "lavd" => Some(Self::ScxLavd),
            "scx-rusty" | "scx_rusty" | "rusty" => Some(Self::ScxRusty),
            "bore" => Some(Self::Bore),
            _ => None,
        }
    }
}

/// Named **Lottus Gaming Pro** modes accepted by `lottus gaming mode <auto|gaming|balanced>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GamingModeArg {
    /// Default adaptive desktop + gaming responsiveness (`scx_lavd` Auto + `performance`).
    Auto,
    /// Dedicated gaming responsiveness (`scx_lavd` Gaming + `performance`).
    Gaming,
    /// Balanced power profile (`scx_lavd` Auto + `balanced`).
    Balanced,
}

impl From<GamingModeArg> for GamingProMode {
    fn from(value: GamingModeArg) -> Self {
        match value {
            GamingModeArg::Auto => Self::Auto,
            GamingModeArg::Gaming => Self::Gaming,
            GamingModeArg::Balanced => Self::Balanced,
        }
    }
}

/// Operations accepted by `lottusd` over local IPC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "method", content = "params", rename_all = "snake_case")]
pub enum IpcRequest {
    /// Health check verifying `lottusd` connectivity and protocol version.
    Ping,
    /// Requests clean asynchronous shutdown of `lottusd`.
    DaemonStop,
    /// Returns overall `LottusOS` system, GPU, CPU/RAM, scheduler, and overlay summary.
    SystemStatus,
    /// Returns live or simulated RTX 3060 GPU telemetry.
    GpuTelemetry,
    /// Lists attached or simulated monitors and HDR/VRR settings.
    DisplayList,
    /// Applies one of the coordinated multi-monitor display presets.
    DisplaySetProfile {
        /// Target display preset.
        profile: DisplayProfileArg,
    },
    /// Queries active CPU scheduler (`sched_ext` / `BORE`) status.
    SchedulerStatus,
    /// Switches the active CPU scheduler engine.
    SchedulerSet {
        /// Target scheduler engine.
        engine: SchedulerChoiceArg,
    },
    /// Searches the local `LottusStore` SQLite package catalog.
    PkgSearch {
        /// Search term.
        query: String,
    },
    /// Lists installed packages tracked in `LottusStore`.
    PkgListInstalled,
    /// Installs a package by ID/key via the active OS package backend.
    PkgInstall {
        /// Package identifier or canonical app key.
        id: String,
    },
    /// Removes an installed package by ID/key via the active OS package backend.
    PkgRemove {
        /// Package identifier or canonical app key.
        id: String,
    },
    /// Lists games registered in `LottusGame Center`.
    GameList,
    /// Computes the deterministic `umu-launcher` execution plan for a game ID.
    GamePlan {
        /// Game identifier (or case-insensitive title match).
        id: String,
    },
    /// Runs the Linux Gaming Stack preflight diagnostic (`umu-run`, `Proton-CachyOS`, `GE-Proton`, `NTSYNC`, `lsfg-vk`, `OptiScaler`).
    GameStack,
    /// Launches (or dry-run simulates) a registered game via `lottusd`.
    GameLaunch {
        /// Game identifier (or case-insensitive title match).
        id: String,
        /// When `true`, performs a safe dry-run without spawning an external process.
        dry_run: bool,
    },
    /// Queries `LottusFPS` overlay backend status and Linux/Vulkan layer env plan.
    FpsOverlayStatus,
    /// Queries runtime kernel diagnostics (`linux-lottus`, preemption, `sched_ext`, `BORE`, `NTSYNC`).
    KernelInfo,
    /// Queries `lottus-shell` Wayland session, compositor, 2-monitor layout, and 4K HDR/165Hz status.
    ShellStatus,
    /// Runs the 6-pillar first-boot hardware & session diagnostic (`lottus doctor`).
    Doctor,
    /// Queries **Lottus AI Hub** runtimes (`Ollama`, `ComfyUI`, `llama.cpp`) and 12 GB VRAM budget.
    AiStatus,
    /// Executes the FP16 / Compute benchmark, persists it to `fp16_history.json`, and returns A/B delta.
    AiBench {
        /// When `true`, runs the fast deterministic `--quick` FP16 emulated kernel.
        quick: bool,
    },
    /// Lists saved FP16 benchmark runs and current A/B comparison (`Baseline` vs `Unlocked`).
    AiHistory,
    /// Queries **Lottus Gaming Pro** status (GPU vendor/fallback, `scx_loader`/EEVDF, LZ4 ZRAM, `GameMode`, wrapper).
    GamingProStatus,
    /// Sets the active **Lottus Gaming Pro** mode (`auto`, `gaming`, `balanced`).
    GamingProSetMode {
        /// Target Gaming Pro mode.
        mode: GamingModeArg,
    },
    /// Lists installed desktop/`Flatpak` applications and their **Lottus App Harmonizer** state.
    HarmonizeList,
    /// Inspects the **Lottus App Harmonizer** state for a single application.
    HarmonizeStatus {
        /// Application ID or display name.
        app: String,
    },
    /// Applies a reversible user-space compatibility profile via **Lottus App Harmonizer**.
    HarmonizeApply {
        /// Application ID or display name.
        app: String,
        /// Compatibility profile (`backend`, `scale`, `appearance`).
        profile: HarmonizerProfile,
    },
    /// Resets a Lottus-managed user-space override back to default behavior.
    HarmonizeReset {
        /// Application ID or display name.
        app: String,
    },
    /// Lists all `AppImage`s installed and managed by **Lottus `AppBox`**.
    AppBoxList,
    /// Safely inspects an `.AppImage` file without executing it.
    AppBoxInspect {
        /// Path to the `.AppImage` file.
        file: String,
    },
    /// Installs or updates an `.AppImage` into user space (`~/Applications/`).
    AppBoxInstall {
        /// Path to the `.AppImage` file.
        file: String,
        /// Installation options (`move_file`, `extract_and_run`).
        options: AppBoxInstallOptions,
    },
    /// Cleanly removes an installed `AppImage`, its icon, shortcut, and Harmonizer override.
    AppBoxRemove {
        /// `AppBox` slug, desktop ID, or name.
        id: String,
    },
    /// Queries the active **Lottus Liquid Glass / Obsidian Solid** visual mode status.
    ThemeStatus,
    /// Switches the visual mode between `liquid-glass` and `obsidian-solid`.
    ThemeSet {
        /// Target visual theme mode.
        mode: VisualThemeMode,
    },
}

/// Structured remote error returned inside [`IpcResponse::Error`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IpcErrorPayload {
    /// Machine-readable error code (e.g., `not_found`, `invalid_request`, `backend_error`).
    pub code: String,
    /// Human-readable diagnostic message.
    pub message: String,
}

/// Overall `LottusOS` daemon and hardware status summary (`lottus status`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DaemonStatus {
    /// Official OS name (`LottusOS`).
    pub os_name: String,
    /// Release codename (`Obsidian Lotus`).
    pub codename: String,
    /// Daemon semantic version.
    pub version: String,
    /// Active IPC wire protocol version.
    pub protocol_version: u32,
    /// Active OS/backend identifier (`windows` vs `linux`).
    pub platform_os: String,
    /// Active platform context description.
    pub platform_backend: String,
    /// Active Named Pipe or Unix Socket path.
    pub endpoint: String,
    /// Daemon process uptime in seconds.
    pub uptime_secs: u64,
    /// Daemon process ID.
    pub pid: u32,
    /// Whether `lottusd` is running with isolated `:memory:` SQLite databases.
    pub in_memory_db: bool,
    /// Detected or simulated GPU model name.
    pub gpu_model: String,
    /// `"NVML Real"` vs `"Modo Simulado"`.
    pub gpu_source: String,
    /// Live GPU temperature in °C.
    pub gpu_temp_c: u32,
    /// Live GPU utilization percentage (`0..=100`).
    pub gpu_util_percent: u32,
    /// Used GPU VRAM in MiB.
    pub vram_used_mib: u64,
    /// Total GPU VRAM in MiB.
    pub vram_total_mib: u64,
    /// Host CPU brand string.
    pub cpu_brand: String,
    /// Host logical CPU threads.
    pub logical_cores: usize,
    /// Aggregate host CPU utilization percentage (`0.0..=100.0`).
    pub cpu_usage_percent: f32,
    /// Used host RAM in MiB.
    pub ram_used_mib: u64,
    /// Total host RAM in MiB.
    pub ram_total_mib: u64,
    /// Active CPU scheduler identifier (`scx_lavd`, `scx_rusty`, `BORE`).
    pub active_scheduler: String,
    /// Active scheduler profile label.
    pub scheduler_profile: String,
    /// Active `LottusFPS` overlay preset key.
    pub fps_overlay_preset: String,
    /// Active `LottusFPS` overlay host backend label.
    pub fps_overlay_backend: String,
    /// Concise runtime kernel summary (`linux-lottus` / preemption / scheduler / `NTSYNC`).
    pub kernel_summary: String,
}

/// Detailed GPU telemetry snapshot (`lottus gpu`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GpuSnapshot {
    /// Full GPU sensor metrics (`lottus_core::GpuTelemetry`).
    pub telemetry: GpuTelemetry,
    /// Concise source badge (`"NVML Real"` vs `"Modo Simulado"`).
    pub source_label: String,
    /// `true` when metrics come from physical NVIDIA `NVML`.
    pub is_real_nvml: bool,
    /// Optional fallback reason when `NVML` is unavailable.
    pub fallback_reason: Option<String>,
}

/// Multi-monitor display & HDR state snapshot (`lottus display ...`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplaySnapshot {
    /// Active display backend description.
    pub backend_label: String,
    /// `true` when simulated on Windows dev or Linux pre-Wayland.
    pub simulated: bool,
    /// Currently active named preset, if any.
    pub active_preset: Option<String>,
    /// Attached or simulated display outputs.
    pub displays: Vec<DisplayInfo>,
}

/// Active CPU scheduler state snapshot (`lottus scheduler ...`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchedulerSnapshot {
    /// Active scheduler backend description.
    pub backend_label: String,
    /// `true` when simulated on Windows dev.
    pub simulated: bool,
    /// Current `lottus_core::SchedulerStatus`.
    pub status: SchedulerStatus,
}

/// Concise package entry returned by `lottus pkg search` / `lottus pkg list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageSummary {
    /// Preferred repository package identifier.
    pub package_id: String,
    /// Canonical unified app key.
    pub canonical_key: String,
    /// Human-readable application name.
    pub name: String,
    /// Concise summary.
    pub summary: String,
    /// Latest available version.
    pub version: String,
    /// Installed version if present.
    pub installed_version: Option<String>,
    /// Store category label.
    pub category: String,
    /// Active preferred repository source label.
    pub source: String,
    /// All available deduplicated repository sources.
    pub available_sources: Vec<String>,
    /// Whether this app is installed.
    pub installed: bool,
    /// Equivalent native terminal command (`pacman -S ...` / `flatpak install ...`).
    pub terminal_command: String,
}

/// Result of a package install or remove action (`lottus pkg install` / `remove`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageActionReport {
    /// Package identifier acted upon.
    pub package_id: String,
    /// Action performed (`"install"` or `"remove"`).
    pub action: String,
    /// Repository source label.
    pub source: String,
    /// Equivalent terminal command.
    pub terminal_command: String,
    /// Human-readable completion summary.
    pub summary: String,
    /// Resulting installed state (`true` after install, `false` after remove).
    pub installed: bool,
}

/// Concise game library entry returned by `lottus game list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameSummary {
    /// Stable game slug ID.
    pub id: String,
    /// Display title.
    pub title: String,
    /// Platform label (`Steam`, `Heroic / Epic / GOG`, `.exe Personalizado`, etc.).
    pub platform: String,
    /// Configured runtime (`Proton-CachyOS`, `GE-Proton`, `Nativo Linux`, etc.).
    pub runtime: String,
    /// Whether **Modo Seguro Online** (Anti-Cheat Safe) is enabled.
    pub online_safe_mode: bool,
    /// Favorite indicator.
    pub favorite: bool,
    /// Configured executable path.
    pub executable_path: String,
    /// Recorded playtime in minutes.
    pub playtime_minutes: u32,
}

/// Deterministic `umu-launcher` execution plan returned by `lottus game plan <id>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameLaunchPlanSnapshot {
    /// Stable game slug ID.
    pub id: String,
    /// Display title.
    pub title: String,
    /// Platform label.
    pub platform: String,
    /// Configured runtime label.
    pub runtime: String,
    /// Whether **Modo Seguro Online** was enforced during planning.
    pub online_safe_mode: bool,
    /// Human-readable anti-cheat guardrail notice.
    pub online_safe_notice: String,
    /// Executable invoked (`umu-run` or direct binary).
    pub program: String,
    /// Ordered CLI arguments.
    pub args: Vec<String>,
    /// Ordered environment variables.
    pub env: Vec<(String, String)>,
    /// Injectors or unsafe flags stripped by **Modo Seguro Online**.
    pub blocked_items: Vec<String>,
    /// Copy-ready POSIX shell invocation preview.
    pub shell_preview: String,
}

/// Diagnostic row for a single Linux Gaming Stack component (`lottus game stack`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameStackComponentSnapshot {
    /// Stable component key (`umu-run`, `proton-cachyos`, `ntsync`, `lsfg-vk`, `optiscaler`, etc.).
    pub id: String,
    /// Human-readable component name.
    pub name: String,
    /// Machine-readable status slug (`"ready"`, `"missing"`, `"windows_dev"`).
    pub status: String,
    /// Localized Portuguese badge label (`"Pronto"`, `"Ausente"`, `"Windows Dev"`).
    pub status_label: String,
    /// Resolved filesystem path when detected.
    pub detected_path: Option<String>,
    /// Short Portuguese diagnostic detail.
    pub detail: String,
    /// Whether this component is optional for basic game launching.
    pub optional: bool,
}

/// Discovered `Proton` runtime summary returned inside [`GameStackSnapshot`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtonRuntimeSnapshot {
    /// Directory / distribution name (e.g., `proton-cachyos-9.0`, `GE-Proton9-27`).
    pub name: String,
    /// Classified family (`"Proton-CachyOS"`, `"GE-Proton"`, `"Outro Proton"`).
    pub kind: String,
    /// Full `PROTONPATH` directory.
    pub path: String,
}

/// Complete Linux Gaming Stack preflight health report (`lottus game stack`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameStackSnapshot {
    /// Platform that executed the probe (`"linux"` or `"windows"`).
    pub platform: String,
    /// `true` under Windows development mode.
    pub is_windows_dev: bool,
    /// Resolved `umu-run` executable path, if found.
    pub umu_run_path: Option<String>,
    /// `true` when `/dev/ntsync` is available.
    pub ntsync_available: bool,
    /// Count of components currently in `"ready"` state.
    pub ready_count: usize,
    /// Count of components currently in `"missing"` state.
    pub missing_count: usize,
    /// Concise one-line health summary.
    pub summary: String,
    /// Discovered `Proton` runtimes sorted by preference.
    pub proton_runtimes: Vec<ProtonRuntimeSnapshot>,
    /// Ordered per-component health checks.
    pub components: Vec<GameStackComponentSnapshot>,
}

/// Result returned after executing or dry-running a game via `lottus game launch <id>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameLaunchResultSnapshot {
    /// Stable game slug ID.
    pub id: String,
    /// Display title.
    pub title: String,
    /// Launch mode slug (`"dry-run"` or `"native"`).
    pub mode: String,
    /// Active OS launcher backend label.
    pub backend_label: String,
    /// `true` when an external OS process was spawned.
    pub process_spawned: bool,
    /// Spawned OS process identifier (`PID`), if any.
    pub pid: Option<u32>,
    /// Whether **Modo Seguro Online** guardrails were enforced.
    pub online_safe_mode: bool,
    /// Resolved executable invoked (`umu-run` or native binary).
    pub program: String,
    /// Copy-ready POSIX shell invocation preview.
    pub shell_preview: String,
    /// Injectors or unsafe flags blocked by **Modo Seguro Online**.
    pub blocked_items: Vec<String>,
    /// Inherited parent environment keys stripped via `.env_remove(...)`.
    pub removed_env_keys: Vec<String>,
    /// Structured launch log lines.
    pub log_lines: Vec<String>,
}

/// `LottusFPS` overlay status and Linux/Vulkan layer env plan snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FpsOverlaySnapshot {
    /// Active overlay host backend label.
    pub backend_label: String,
    /// Active preset key (`compact`, `bar`, `standard`, `full`).
    pub preset: String,
    /// Active visual style key (`amoled`, `obsidian`).
    pub style: String,
    /// Active corner key (`top-left`, etc.).
    pub corner: String,
    /// Target Linux Wayland / Vulkan layer stack description.
    pub layer_stack: String,
    /// Ready-to-use `LOTTUS_FPS_OVERLAY=1 ...` environment prefix.
    pub shell_env_prefix: String,
    /// Structured environment key/value pairs.
    pub env: Vec<(String, String)>,
    /// Runtime backend note.
    pub note: String,
}

/// Runtime kernel diagnostics snapshot returned by `lottus kernel`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KernelSnapshot {
    /// Active OS identifier (`"linux"` or `"windows"`).
    pub platform_os: String,
    /// `true` when running on Windows development mode rather than a live Linux kernel.
    pub simulated: bool,
    /// Concise one-line kernel summary.
    pub summary: String,
    /// Structured [`lottus_core::KernelInfo`] probe result.
    pub info: KernelInfo,
}

/// Live `lottus-shell` `Wayland` session, compositor, and 2-monitor 4K HDR snapshot (`lottus shell status`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShellStatusSnapshot {
    /// Active OS identifier (`"linux"` or `"windows"`).
    pub platform_os: String,
    /// `true` when running inside an active Linux `Wayland` session.
    pub wayland_session_active: bool,
    /// Value of `WAYLAND_DISPLAY`, if active.
    pub wayland_display: Option<String>,
    /// Target Rust `Wayland` compositor (`niri`, `cosmic-comp`, or fallback).
    pub target_compositor: String,
    /// Detected `Wayland` compositors installed on `$PATH`.
    pub detected_compositors: Vec<String>,
    /// `true` when the `lottus-shell` binary was detected locally.
    pub shell_binary_available: bool,
    /// Concise HDR + refresh profile label (e.g., `4K HDR10 • 165Hz`).
    pub hdr_profile_label: String,
    /// Peak refresh rate across configured displays.
    pub target_refresh_hz: u32,
    /// Configured multi-monitor outputs.
    pub displays: Vec<DisplayInfo>,
    /// Generated NVIDIA `Wayland` + 4K HDR environment variables.
    pub wayland_env: Vec<(String, String)>,
    /// Actionable Portuguese session status note.
    pub note: String,
}

/// Local AI runtime discovery row returned inside [`AiStatusSnapshot`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiRuntimeSnapshot {
    /// Runtime slug (`ollama`, `comfyui`, `llama_cpp`).
    pub kind: String,
    /// Display name.
    pub name: String,
    /// State slug (`running`, `installed_stopped`, `not_found`).
    pub state: String,
    /// Localized Portuguese badge label.
    pub state_label: String,
    /// Resolved executable or installation path, if detected.
    pub detected_path: Option<String>,
    /// Local loopback API URL.
    pub endpoint: String,
    /// `true` when loopback API port accepted a quick TCP handshake.
    pub api_reachable: bool,
    /// Concise diagnostic note.
    pub detail: String,
}

/// Model-tier VRAM fit recommendation returned inside [`AiVramBudgetSnapshot`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiVramModelTierSnapshot {
    /// Model family name.
    pub family: String,
    /// Recommended quantization / precision.
    pub quantization: String,
    /// Required VRAM in MiB.
    pub required_vram_mib: u64,
    /// Fit badge (`Ideal`, `Ajustado`, `Offload CPU`).
    pub fit_label: String,
    /// Concise sizing note.
    pub note: String,
}

/// Live VRAM budget and model sizing report (`lottus ai status`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiVramBudgetSnapshot {
    /// GPU model name.
    pub gpu_model: String,
    /// `"NVML Real"` vs `"Modo Simulado"`.
    pub gpu_source: String,
    /// Total VRAM in MiB.
    pub total_mib: u64,
    /// Used VRAM in MiB.
    pub used_mib: u64,
    /// Free VRAM in MiB.
    pub free_mib: u64,
    /// Safe AI VRAM budget in MiB after desktop compositor reserve.
    pub safe_ai_budget_mib: u64,
    /// Hardware class headline.
    pub tier_label: String,
    /// Ordered model recommendations.
    pub recommendations: Vec<AiVramModelTierSnapshot>,
}

/// Persisted FP16 benchmark run returned by `lottus ai bench` and `lottus ai history`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiBenchEntrySnapshot {
    /// Unix epoch timestamp (seconds).
    pub timestamp_epoch_secs: u64,
    /// Mode slug (`fp16_compute` or `cpu_fp16_emulated`).
    pub mode: String,
    /// Localized mode label.
    pub mode_label: String,
    /// GPU model recorded during the run.
    pub gpu_model: String,
    /// Timed iterations executed.
    pub iterations: u32,
    /// Square matrix dimension (`N x N`).
    pub matrix_dim: usize,
    /// Median iteration latency (ms).
    pub p50_ms: f64,
    /// 95th percentile iteration latency (ms).
    pub p95_ms: f64,
    /// Measured compute throughput (GFLOPS).
    pub measured_gflops: f64,
    /// Estimated FP16 throughput (TFLOPS).
    pub estimated_tflops: f64,
    /// Estimated 8B `Q4_K_M` LLM decode speed (`tokens/s`).
    pub estimated_tokens_per_sec: f64,
    /// Peak VRAM in MiB.
    pub peak_vram_mib: u64,
    /// GPU temperature (°C).
    pub gpu_temp_c: u32,
    /// GPU graphics clock (MHz).
    pub gpu_clock_mhz: u32,
    /// Run cohort label (e.g. `"Baseline"` or `"GPU Compute"`).
    pub cohort_label: String,
}

/// Delta comparing reference and latest FP16 benchmark runs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiAbComparisonSnapshot {
    /// Earliest reference TFLOPS.
    pub baseline_tflops: f64,
    /// Latest TFLOPS.
    pub latest_tflops: f64,
    /// Percentage delta (`+X.X%`).
    pub delta_percent: f64,
    /// Earliest reference estimated `tokens/s`.
    pub baseline_tokens_per_sec: f64,
    /// Latest estimated `tokens/s`.
    pub latest_tokens_per_sec: f64,
    /// Formatted Portuguese comparison headline.
    pub summary: String,
}

/// Complete **Lottus AI Hub** diagnostic status (`lottus ai status`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiStatusSnapshot {
    /// Active AI execution profile (`Balanced`, `MaxVRAM`, `LowLatency`).
    pub execution_profile: String,
    /// Active AI execution profile description.
    pub execution_profile_desc: String,
    /// Discovered local AI runtimes (`Ollama`, `ComfyUI`, `llama.cpp`).
    pub runtimes: Vec<AiRuntimeSnapshot>,
    /// Live VRAM capacity & model recommendations.
    pub vram_budget: AiVramBudgetSnapshot,
    /// Historical delta comparison if >= 2 benchmark runs exist.
    pub ab_comparison: Option<AiAbComparisonSnapshot>,
    /// Total benchmark runs stored in history.
    pub history_count: usize,
}

/// Reply returned after executing `lottus ai bench [--quick]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiBenchSnapshot {
    /// Newly recorded benchmark entry.
    pub result: AiBenchEntrySnapshot,
    /// Updated A/B comparison if both `Baseline` and `Unlocked` runs exist.
    pub ab_comparison: Option<AiAbComparisonSnapshot>,
    /// Total entries now stored in history.
    pub history_count: usize,
    /// Backing `fp16_history.json` path (or `None` when running `--in-memory-db`).
    pub history_path: Option<String>,
}

/// Reply returned by `lottus ai history`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiHistorySnapshot {
    /// Saved benchmark entries ordered newest-first.
    pub entries: Vec<AiBenchEntrySnapshot>,
    /// Current A/B comparison if both `Baseline` and `Unlocked` runs exist.
    pub ab_comparison: Option<AiAbComparisonSnapshot>,
    /// Backing `fp16_history.json` path (or `None` when running `--in-memory-db`).
    pub history_path: Option<String>,
}

/// Structured responses sent by `lottusd` to `lottus` CLI and native apps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "data", rename_all = "snake_case")]
pub enum IpcResponse {
    /// Reply to [`IpcRequest::Ping`].
    Pong {
        /// Daemon semantic version.
        version: String,
        /// Active protocol version.
        protocol_version: u32,
        /// Daemon uptime in seconds.
        uptime_secs: u64,
        /// Active endpoint path.
        endpoint: String,
    },
    /// Reply confirming clean daemon shutdown was scheduled.
    ShuttingDown {
        /// Human-readable confirmation message.
        message: String,
    },
    /// Reply to [`IpcRequest::SystemStatus`].
    Status(DaemonStatus),
    /// Reply to [`IpcRequest::GpuTelemetry`].
    Gpu(GpuSnapshot),
    /// Reply to [`IpcRequest::DisplayList`] or [`IpcRequest::DisplaySetProfile`].
    Displays(DisplaySnapshot),
    /// Reply to [`IpcRequest::SchedulerStatus`] or [`IpcRequest::SchedulerSet`].
    Scheduler(SchedulerSnapshot),
    /// Reply to [`IpcRequest::PkgSearch`] or [`IpcRequest::PkgListInstalled`].
    Packages {
        /// Query used for search, or `None` when listing installed apps.
        query: Option<String>,
        /// Active package backend label.
        backend_label: String,
        /// Deduplicated package entries.
        items: Vec<PackageSummary>,
    },
    /// Reply to [`IpcRequest::PkgInstall`] or [`IpcRequest::PkgRemove`].
    PackageAction(PackageActionReport),
    /// Reply to [`IpcRequest::GameList`].
    Games {
        /// Unified games library entries.
        items: Vec<GameSummary>,
    },
    /// Reply to [`IpcRequest::GamePlan`].
    GamePlan(GameLaunchPlanSnapshot),
    /// Reply to [`IpcRequest::GameStack`].
    GameStack(GameStackSnapshot),
    /// Reply to [`IpcRequest::GameLaunch`].
    GameLaunch(GameLaunchResultSnapshot),
    /// Reply to [`IpcRequest::FpsOverlayStatus`].
    FpsOverlay(FpsOverlaySnapshot),
    /// Reply to [`IpcRequest::KernelInfo`].
    Kernel(KernelSnapshot),
    /// Reply to [`IpcRequest::ShellStatus`].
    ShellStatus(ShellStatusSnapshot),
    /// Reply to [`IpcRequest::Doctor`].
    Doctor(DoctorReport),
    /// Reply to [`IpcRequest::AiStatus`].
    AiStatus(AiStatusSnapshot),
    /// Reply to [`IpcRequest::AiBench`].
    AiBench(AiBenchSnapshot),
    /// Reply to [`IpcRequest::AiHistory`].
    AiHistory(AiHistorySnapshot),
    /// Reply to [`IpcRequest::GamingProStatus`] or [`IpcRequest::GamingProSetMode`].
    GamingPro(GamingProStatus),
    /// Reply to [`IpcRequest::HarmonizeList`].
    HarmonizeApps {
        /// Discovered installed applications with active/recommended compatibility profiles.
        items: Vec<HarmonizedAppEntry>,
    },
    /// Reply to [`IpcRequest::HarmonizeStatus`].
    HarmonizeApp(HarmonizedAppEntry),
    /// Reply to [`IpcRequest::HarmonizeApply`] or [`IpcRequest::HarmonizeReset`].
    HarmonizeMutation(HarmonizerMutationReport),
    /// Reply to [`IpcRequest::AppBoxList`].
    AppBoxApps {
        /// Installed `AppImage` entries managed by **Lottus `AppBox`**.
        items: Vec<AppBoxEntry>,
    },
    /// Reply to [`IpcRequest::AppBoxInspect`].
    AppBoxInspection(AppImageInspection),
    /// Reply to [`IpcRequest::AppBoxInstall`] or [`IpcRequest::AppBoxRemove`].
    AppBoxMutation(AppBoxMutationReport),
    /// Reply to [`IpcRequest::ThemeStatus`] or [`IpcRequest::ThemeSet`].
    VisualTheme(VisualThemeStatus),
    /// Structured domain/protocol error returned by `lottusd`.
    Error(IpcErrorPayload),
}

/// Serializes any protocol envelope into a single newline-delimited JSON line.
pub fn encode_ndjson_line<T: Serialize>(value: &T) -> IpcResult<String> {
    let mut line = serde_json::to_string(value)?;
    if line.len() >= MAX_NDJSON_LINE_BYTES {
        return Err(IpcError::Protocol(format!(
            "encoded NDJSON frame exceeds {MAX_NDJSON_LINE_BYTES} bytes"
        )));
    }
    line.push('\n');
    Ok(line)
}

/// Parses one NDJSON line into a typed protocol envelope.
pub fn decode_ndjson_line<T: DeserializeOwned>(raw: &str) -> IpcResult<T> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(IpcError::Protocol("empty NDJSON frame".to_owned()));
    }
    if trimmed.len() > MAX_NDJSON_LINE_BYTES {
        return Err(IpcError::Protocol(format!(
            "NDJSON frame exceeds {MAX_NDJSON_LINE_BYTES} bytes"
        )));
    }
    Ok(serde_json::from_str(trimmed)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ndjson_envelope_roundtrips_requests_and_responses() {
        let req = IpcRequestEnvelope::new(
            42,
            IpcRequest::DisplaySetProfile {
                profile: DisplayProfileArg::FourKHdr,
            },
        );
        let line = encode_ndjson_line(&req).expect("request must serialize");
        assert!(line.ends_with('\n'));
        assert_eq!(line.matches('\n').count(), 1);

        let decoded: IpcRequestEnvelope =
            decode_ndjson_line(&line).expect("request must deserialize");
        assert_eq!(decoded, req);

        let resp = IpcResponseEnvelope::new(
            42,
            IpcResponse::Pong {
                version: "0.1.0".to_owned(),
                protocol_version: IPC_PROTOCOL_VERSION,
                uptime_secs: 12,
                endpoint: r"\\.\pipe\lottusd".to_owned(),
            },
        );
        let resp_line = encode_ndjson_line(&resp).expect("response must serialize");
        let decoded_resp: IpcResponseEnvelope =
            decode_ndjson_line(&resp_line).expect("response must deserialize");
        assert_eq!(decoded_resp, resp);
    }

    #[test]
    fn cli_slug_parsers_accept_canonical_names() {
        assert_eq!(
            DisplayProfileArg::from_slug("4k-hdr"),
            Some(DisplayProfileArg::FourKHdr)
        );
        assert_eq!(
            DisplayProfileArg::from_slug("competitive"),
            Some(DisplayProfileArg::Competitive)
        );
        assert_eq!(
            DisplayProfileArg::from_slug("dual"),
            Some(DisplayProfileArg::Dual)
        );
        assert_eq!(DisplayProfileArg::from_slug("unknown"), None);

        assert_eq!(
            SchedulerChoiceArg::from_slug("scx-lavd"),
            Some(SchedulerChoiceArg::ScxLavd)
        );
        assert_eq!(
            SchedulerChoiceArg::from_slug("scx_rusty"),
            Some(SchedulerChoiceArg::ScxRusty)
        );
        assert_eq!(
            SchedulerChoiceArg::from_slug("BORE"),
            Some(SchedulerChoiceArg::Bore)
        );
        assert_eq!(SchedulerChoiceArg::from_slug("invalid"), None);
    }
}

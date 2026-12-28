//! Local AI Hub runtime discovery (`Ollama`, `ComfyUI`, `llama.cpp`), RTX 3060 12 GB VRAM
//! budget recommendations, execution profiles (`Balanced`, `MaxVRAM`, `LowLatency`), and
//! Phase 7 atomic **`lottus-gpu-unlock`** orchestration.
//!
//! All probes accept injectable directories/addresses so unit tests stay 100% deterministic
//! and offline-safe on Windows Dev and headless Arch Linux CI.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

use lottus_core::{
    GpuTelemetry, GpuUnlockAction, GpuUnlockPreflight, GpuUnlockTransactionReport, LottusPaths,
};
use serde::{Deserialize, Serialize};

use crate::error::ControlResult;
use crate::gpu_unlock::GpuUnlockController;
use crate::scheduler::SchedulerEngine;

/// Default local `Ollama` TCP endpoint (`127.0.0.1:11434`).
pub const DEFAULT_OLLAMA_PORT: u16 = 11_434;

/// Default fast non-blocking TCP probe timeout (`120 ms`).
pub const DEFAULT_AI_PROBE_TIMEOUT: Duration = Duration::from_millis(120);

/// VRAM safety reserve (MiB) kept free for the 165Hz Wayland compositor and desktop apps.
pub const COMPOSITOR_VRAM_RESERVE_MIB: u64 = 768;

/// Supported local AI inference and image-generation runtimes managed by **`Lottus AI Hub`**.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocalAiServiceKind {
    /// Local LLM daemon (`http://127.0.0.1:11434`).
    Ollama,
    /// High-performance C++/CUDA GGUF server (`http://127.0.0.1:8080`).
    LlamaCpp,
    /// Node-based Stable Diffusion / Flux workflow backend (`http://127.0.0.1:8188`).
    ComfyUi,
}

impl LocalAiServiceKind {
    /// Stable machine key.
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Ollama => "ollama",
            Self::LlamaCpp => "llama_cpp",
            Self::ComfyUi => "comfyui",
        }
    }

    /// Display name shown across CLI and UI.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ollama => "Ollama",
            Self::LlamaCpp => "llama.cpp",
            Self::ComfyUi => "ComfyUI",
        }
    }
}

/// Quantization format applied to Transformer KV Cache when enabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KvCacheQuantFormat {
    /// Unquantized FP16 KV Cache (baseline VRAM).
    Fp16,
    /// 8-bit KV Cache (`Q8_0`) — near-lossless with ~45% KV VRAM savings.
    #[default]
    Q8_0,
    /// 4-bit KV Cache (`Q4_0`) — maximum context length inside 12 GB RTX 3060 VRAM.
    Q4_0,
}

impl KvCacheQuantFormat {
    /// Concise badge label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fp16 => "FP16",
            Self::Q8_0 => "Q8_0",
            Self::Q4_0 => "Q4_0",
        }
    }

    /// Cycles to the next KV cache precision option.
    #[must_use]
    pub const fn cycle(self) -> Self {
        match self {
            Self::Fp16 => Self::Q8_0,
            Self::Q8_0 => Self::Q4_0,
            Self::Q4_0 => Self::Fp16,
        }
    }
}

/// Coordinated AI workload execution profiles integrated with VRAM management and `sched_ext`/`BORE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiExecutionProfile {
    /// Balanced desktop responsiveness (165Hz) + local AI throughput (`Q8_0` KV Cache).
    #[default]
    Balanced,
    /// Frees transient caches and uses `Q4_0` KV Cache to maximize usable 12 GB VRAM.
    MaxVram,
    /// Lowers time-to-first-token (TTFT) and prioritizes interactive scheduling via `scx_lavd`.
    LowLatency,
}

impl AiExecutionProfile {
    /// All AI execution profiles in canonical UI order.
    pub const ALL: [Self; 3] = [Self::Balanced, Self::MaxVram, Self::LowLatency];

    /// Machine-readable slug.
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Balanced => "balanced",
            Self::MaxVram => "max_vram",
            Self::LowLatency => "low_latency",
        }
    }

    /// Concise label shown in UI and CLI.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Balanced => "Balanced",
            Self::MaxVram => "MaxVRAM",
            Self::LowLatency => "LowLatency",
        }
    }

    /// Actionable Portuguese profile description.
    pub const fn description(self) -> &'static str {
        match self {
            Self::Balanced => {
                "Equilibra VRAM para modelos 7B–12B mantendo a fluidez 165Hz do desktop."
            }
            Self::MaxVram => {
                "Prioriza VRAM máxima (KV Cache Q4_0 + reserva enxuta) para 14B Q4 e Flux FP8."
            }
            Self::LowLatency => {
                "Prioriza latência mínima (TTFT) integrado ao escalonador scx_lavd / BORE."
            }
        }
    }

    /// Recommended CPU scheduler engine paired with this AI profile.
    pub const fn recommended_scheduler_engine(self) -> SchedulerEngine {
        match self {
            Self::Balanced => SchedulerEngine::ScxRusty,
            Self::MaxVram => SchedulerEngine::Bore,
            Self::LowLatency => SchedulerEngine::ScxLavd,
        }
    }

    /// Recommended KV Cache precision for this AI profile.
    pub const fn recommended_kv_format(self) -> KvCacheQuantFormat {
        match self {
            Self::Balanced => KvCacheQuantFormat::Q8_0,
            Self::MaxVram => KvCacheQuantFormat::Q4_0,
            Self::LowLatency => KvCacheQuantFormat::Fp16,
        }
    }
}

/// Live detection state for a local AI runtime (`Ollama`, `ComfyUI`, `llama.cpp`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiRuntimeState {
    /// Binary/directory found AND local loopback API port responded.
    Running,
    /// Binary or installation directory found on disk, service currently stopped.
    InstalledStopped,
    /// Not detected in searched `$PATH` or standard installation directories.
    NotFound,
}

impl AiRuntimeState {
    /// Stable slug.
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::InstalledStopped => "installed_stopped",
            Self::NotFound => "not_found",
        }
    }

    /// Localized Portuguese badge label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Running => "Em Execução",
            Self::InstalledStopped => "Instalado (Parado)",
            Self::NotFound => "Não Detectado",
        }
    }
}

/// Discovery report for one local AI runtime.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalAiRuntimeStatus {
    /// Runtime category (`Ollama`, `ComfyUI`, `llama.cpp`).
    pub kind: LocalAiServiceKind,
    /// Display name.
    pub name: String,
    /// Detection status.
    pub state: AiRuntimeState,
    /// Resolved executable or installation path, if found.
    pub detected_path: Option<String>,
    /// Local loopback API URL.
    pub endpoint: String,
    /// `true` when the local loopback port accepted a quick TCP handshake.
    pub api_reachable: bool,
    /// Concise Portuguese diagnostic detail.
    pub detail: String,
}

/// Injectable search configuration for deterministic runtime discovery tests.
#[derive(Debug, Clone)]
pub struct AiProbeConfig {
    /// Directories scanned for `ollama`, `llama-server`, and `llama-cli`.
    pub path_dirs: Vec<PathBuf>,
    /// Candidate directories scanned for a `ComfyUI` installation (`main.py`).
    pub comfyui_dirs: Vec<PathBuf>,
    /// Optional TCP loopback socket address probed for `Ollama` (`127.0.0.1:11434`).
    pub ollama_addr: Option<SocketAddr>,
    /// Short non-blocking TCP handshake timeout.
    pub probe_timeout: Duration,
}

impl AiProbeConfig {
    /// Builds default host discovery paths from `$PATH`, home directory, and `LottusPaths`.
    pub fn host_default() -> Self {
        let path_dirs: Vec<PathBuf> = std::env::var_os("PATH")
            .map(|raw| std::env::split_paths(&raw).collect())
            .unwrap_or_default();

        let mut comfyui_dirs = Vec::new();
        if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
            let home_pb = PathBuf::from(home);
            comfyui_dirs.push(home_pb.join("ComfyUI"));
            comfyui_dirs.push(home_pb.join("AI").join("ComfyUI"));
        }
        if let Ok(paths) = LottusPaths::detect() {
            comfyui_dirs.push(paths.data_dir.join("ComfyUI"));
        }
        #[cfg(target_os = "linux")]
        {
            comfyui_dirs.push(PathBuf::from("/opt/ComfyUI"));
            comfyui_dirs.push(PathBuf::from("/usr/share/comfyui"));
        }
        #[cfg(target_os = "windows")]
        {
            comfyui_dirs.push(PathBuf::from(r"C:\ComfyUI"));
        }

        Self {
            path_dirs,
            comfyui_dirs,
            ollama_addr: Some(SocketAddr::new(
                IpAddr::V4(Ipv4Addr::LOCALHOST),
                DEFAULT_OLLAMA_PORT,
            )),
            probe_timeout: DEFAULT_AI_PROBE_TIMEOUT,
        }
    }
}

/// Probes `Ollama`, `ComfyUI`, and `llama.cpp` deterministically against `config`.
///
/// Always run off the UI thread via `tokio::task::spawn_blocking`.
pub fn probe_ai_runtimes(config: &AiProbeConfig) -> Vec<LocalAiRuntimeStatus> {
    let ollama_bin = find_binary_in_dirs(&config.path_dirs, &["ollama", "ollama.exe"]);
    let ollama_live = config
        .ollama_addr
        .is_some_and(|addr| TcpStream::connect_timeout(&addr, config.probe_timeout).is_ok());
    let ollama_state = if ollama_live {
        AiRuntimeState::Running
    } else if ollama_bin.is_some() {
        AiRuntimeState::InstalledStopped
    } else {
        AiRuntimeState::NotFound
    };
    let ollama_detail = match ollama_state {
        AiRuntimeState::Running => "API local ativa em 127.0.0.1:11434.".to_owned(),
        AiRuntimeState::InstalledStopped => {
            "Binário encontrado; inicie com `ollama serve`.".to_owned()
        }
        AiRuntimeState::NotFound => "Instale via LottusStore (`pacman -S ollama`).".to_owned(),
    };

    let llama_bin = find_binary_in_dirs(
        &config.path_dirs,
        &[
            "llama-server",
            "llama-server.exe",
            "llama-cli",
            "llama-cli.exe",
        ],
    );
    let llama_state = if llama_bin.is_some() {
        AiRuntimeState::InstalledStopped
    } else {
        AiRuntimeState::NotFound
    };
    let llama_detail = if llama_bin.is_some() {
        "CLI/Servidor GGUF pronto com suporte a Flash Attention e CUDA.".to_owned()
    } else {
        "Instale `llama.cpp` para inferência GGUF direta em CUDA/Vulkan.".to_owned()
    };

    let comfy_dir = find_comfyui_dir(&config.comfyui_dirs);
    let comfy_state = if comfy_dir.is_some() {
        AiRuntimeState::InstalledStopped
    } else {
        AiRuntimeState::NotFound
    };
    let comfy_detail = if comfy_dir.is_some() {
        "Diretório ComfyUI detectado (`main.py` pronto para SDXL/Flux).".to_owned()
    } else {
        "Nenhum diretório ComfyUI em ~/ComfyUI ou /opt/ComfyUI.".to_owned()
    };

    vec![
        LocalAiRuntimeStatus {
            kind: LocalAiServiceKind::Ollama,
            name: "Ollama".to_owned(),
            state: ollama_state,
            detected_path: ollama_bin.map(|p| p.to_string_lossy().into_owned()),
            endpoint: "http://127.0.0.1:11434".to_owned(),
            api_reachable: ollama_live,
            detail: ollama_detail,
        },
        LocalAiRuntimeStatus {
            kind: LocalAiServiceKind::ComfyUi,
            name: "ComfyUI".to_owned(),
            state: comfy_state,
            detected_path: comfy_dir.map(|p| p.to_string_lossy().into_owned()),
            endpoint: "http://127.0.0.1:8188".to_owned(),
            api_reachable: false,
            detail: comfy_detail,
        },
        LocalAiRuntimeStatus {
            kind: LocalAiServiceKind::LlamaCpp,
            name: "llama.cpp".to_owned(),
            state: llama_state,
            detected_path: llama_bin.map(|p| p.to_string_lossy().into_owned()),
            endpoint: "http://127.0.0.1:8080".to_owned(),
            api_reachable: false,
            detail: llama_detail,
        },
    ]
}

/// Probes host local AI runtimes using default OS paths and loopback timeout.
pub fn probe_host_ai_runtimes() -> Vec<LocalAiRuntimeStatus> {
    probe_ai_runtimes(&AiProbeConfig::host_default())
}

/// Runs [`probe_host_ai_runtimes`] off the calling async/UI thread.
pub async fn probe_host_ai_runtimes_async() -> Vec<LocalAiRuntimeStatus> {
    tokio::task::spawn_blocking(probe_host_ai_runtimes)
        .await
        .unwrap_or_default()
}

fn find_binary_in_dirs(dirs: &[PathBuf], names: &[&str]) -> Option<PathBuf> {
    for dir in dirs {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn find_comfyui_dir(dirs: &[PathBuf]) -> Option<PathBuf> {
    for dir in dirs {
        if dir.join("main.py").is_file() || dir.join("comfy").is_dir() {
            return Some(dir.clone());
        }
    }
    None
}

/// Suitability level of a local AI model tier for the currently available GPU VRAM.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelFitLevel {
    /// Fits completely in VRAM with comfortable headroom for KV cache / desktop 165Hz.
    Optimal,
    /// Fits in VRAM when using `Q4` quantization / `MaxVRAM` profile (tight headroom).
    Tight,
    /// Exceeds available GPU VRAM; requires partial CPU offload or smaller quantization.
    Insufficient,
}

impl ModelFitLevel {
    /// Concise Portuguese label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Optimal => "Ideal",
            Self::Tight => "Ajustado",
            Self::Insufficient => "Offload CPU",
        }
    }
}

/// One model-class VRAM sizing recommendation for the detected GPU.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VramModelRecommendation {
    /// Model family description (e.g., `LLM 7B–8B (Llama 3 / Qwen 2.5)`).
    pub family: String,
    /// Recommended quantization / precision (e.g., `Q4_K_M / Q8_0`, `FP8 / FP16`).
    pub quantization: String,
    /// Approximate VRAM footprint in MiB.
    pub required_vram_mib: u64,
    /// Fit assessment against current safe AI VRAM budget.
    pub fit: ModelFitLevel,
    /// Short Portuguese guidance note.
    pub note: String,
}

/// Live VRAM capacity & model budget recommendation snapshot (calibrated for RTX 3060 12 GB).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VramBudgetReport {
    /// GPU model name.
    pub gpu_model: String,
    /// `"NVML Real"` vs `"Modo Simulado"`.
    pub gpu_source: String,
    /// Total GPU VRAM in MiB.
    pub total_mib: u64,
    /// Currently used GPU VRAM in MiB.
    pub used_mib: u64,
    /// Currently free GPU VRAM in MiB.
    pub free_mib: u64,
    /// Usable VRAM budget for AI after keeping desktop compositor reserve free.
    pub safe_ai_budget_mib: u64,
    /// Concise hardware tier classification.
    pub tier_label: String,
    /// Recommended model tiers and quantizations.
    pub recommendations: Vec<VramModelRecommendation>,
}

/// Computes the VRAM budget and automatic model quantization recommendations for a GPU snapshot.
pub fn compute_vram_budget(
    gpu: &GpuTelemetry,
    gpu_source: &str,
    profile: AiExecutionProfile,
) -> VramBudgetReport {
    let total_mib = gpu.vram_total_mib;
    let used_mib = gpu.vram_used_mib.min(total_mib);
    let free_mib = total_mib.saturating_sub(used_mib);

    let reserve = match profile {
        AiExecutionProfile::MaxVram => COMPOSITOR_VRAM_RESERVE_MIB / 2,
        AiExecutionProfile::Balanced | AiExecutionProfile::LowLatency => {
            COMPOSITOR_VRAM_RESERVE_MIB
        }
    };
    let safe_ai_budget_mib = total_mib.saturating_sub(reserve);

    let tier_label = if total_mib >= 16_000 {
        format!(
            "Classe {} GB — Ideal até 14B Q8 / Flux FP16",
            total_mib / 1024
        )
    } else if total_mib >= 11_000 {
        "RTX 3060 12 GB — Ideal para 7B–8B Q8, 12B–14B Q4 e SDXL/Flux FP8".to_owned()
    } else if total_mib >= 7_500 {
        format!(
            "Classe {} GB — Ideal para 7B–8B Q4 e SDXL FP16",
            total_mib / 1024
        )
    } else {
        format!(
            "Classe {} GB — Modelos 3B–7B Q4 compactos",
            total_mib / 1024
        )
    };

    let classify = |req: u64| -> ModelFitLevel {
        if safe_ai_budget_mib >= req.saturating_add(1_536) {
            ModelFitLevel::Optimal
        } else if safe_ai_budget_mib >= req {
            ModelFitLevel::Tight
        } else {
            ModelFitLevel::Insufficient
        }
    };

    let recommendations = vec![
        VramModelRecommendation {
            family: "LLM 7B–8B (Llama 3.1 / Qwen 2.5 / Mistral)".to_owned(),
            quantization: "Q4_K_M / Q8_0".to_owned(),
            required_vram_mib: 6_144,
            fit: classify(6_144),
            note: "Contexto amplo (8k–32k) 100% em VRAM com Flash Attention.".to_owned(),
        },
        VramModelRecommendation {
            family: "LLM 12B–14B (Qwen 2.5 14B / Gemma 2 / Mistral Nemo)".to_owned(),
            quantization: "Q4_K_M + KV Q4_0".to_owned(),
            required_vram_mib: 9_600,
            fit: classify(9_600),
            note: "Excelente qualidade em 12 GB usando perfil MaxVRAM e KV quantizado.".to_owned(),
        },
        VramModelRecommendation {
            family: "Difusão SDXL / Flux.1 Dev (ComfyUI)".to_owned(),
            quantization: "FP8 / FP16".to_owned(),
            required_vram_mib: 10_240,
            fit: classify(10_240),
            note: "Flux FP8 ou SDXL FP16 fluido em 12 GB sem swap para RAM.".to_owned(),
        },
        VramModelRecommendation {
            family: "LLM 27B–32B (Modelos Densos Maiores)".to_owned(),
            quantization: "Q4_K_M (Offload Híbrido)".to_owned(),
            required_vram_mib: 18_432,
            fit: classify(18_432),
            note: "Exige offload parcial de camadas para a RAM/Intel Xeon.".to_owned(),
        },
    ];

    VramBudgetReport {
        gpu_model: gpu.name.clone(),
        gpu_source: gpu_source.to_owned(),
        total_mib,
        used_mib,
        free_mib,
        safe_ai_budget_mib,
        tier_label,
        recommendations,
    }
}

/// Configuration card state for a single local AI runtime.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalAiServiceConfig {
    /// Service kind identifier.
    pub kind: LocalAiServiceKind,
    /// Display name.
    pub name: String,
    /// Local loopback API endpoint.
    pub endpoint: String,
    /// Concise Portuguese role summary.
    pub description: String,
    /// Whether this service profile is enabled for launch.
    pub enabled: bool,
    /// Enables Flash Attention 2 / fused attention kernels.
    pub flash_attention: bool,
    /// Enables quantized KV Cache for longer context in 12 GB VRAM.
    pub kv_cache_quantized: bool,
    /// Precision used when `kv_cache_quantized` is enabled.
    pub kv_cache_format: KvCacheQuantFormat,
    /// Recommended VRAM allocation cap in MiB (`RTX 3060 12GB` friendly).
    pub vram_budget_mib: u32,
}

/// Manages local AI service preferences (`Ollama`, `llama.cpp`, `ComfyUI`), active execution
/// profile (`Balanced`, `MaxVRAM`, `LowLatency`), and the Phase 7 atomic **`lottus-gpu-unlock`**
/// controller.
#[derive(Debug, Clone)]
pub struct AiConfigManager {
    services: Vec<LocalAiServiceConfig>,
    execution_profile: AiExecutionProfile,
    gpu_unlock: GpuUnlockController,
}

impl Default for AiConfigManager {
    fn default() -> Self {
        Self::new()
    }
}

impl AiConfigManager {
    /// Initializes tuned default settings for `RTX 3060 12GB` + `Intel Xeon` with host `gpu-unlock` probes.
    pub fn new() -> Self {
        Self::with_gpu_unlock_controller(GpuUnlockController::new())
    }

    /// Initializes deterministic simulated settings (used by headless unit tests).
    pub fn simulated() -> Self {
        Self::with_gpu_unlock_controller(GpuUnlockController::simulated())
    }

    /// Initializes with an explicit [`GpuUnlockController`].
    pub fn with_gpu_unlock_controller(gpu_unlock: GpuUnlockController) -> Self {
        Self {
            services: vec![
                LocalAiServiceConfig {
                    kind: LocalAiServiceKind::Ollama,
                    name: "Ollama".to_owned(),
                    endpoint: "http://127.0.0.1:11434".to_owned(),
                    description: "Gerenciador local de LLMs com offloading CUDA para RTX 3060."
                        .to_owned(),
                    enabled: true,
                    flash_attention: true,
                    kv_cache_quantized: true,
                    kv_cache_format: KvCacheQuantFormat::Q8_0,
                    vram_budget_mib: 10_240,
                },
                LocalAiServiceConfig {
                    kind: LocalAiServiceKind::LlamaCpp,
                    name: "llama.cpp Server".to_owned(),
                    endpoint: "http://127.0.0.1:8080".to_owned(),
                    description: "Servidor GGUF ultra-leve com paralelismo Xeon + CUDA.".to_owned(),
                    enabled: false,
                    flash_attention: true,
                    kv_cache_quantized: true,
                    kv_cache_format: KvCacheQuantFormat::Q4_0,
                    vram_budget_mib: 10_752,
                },
                LocalAiServiceConfig {
                    kind: LocalAiServiceKind::ComfyUi,
                    name: "ComfyUI".to_owned(),
                    endpoint: "http://127.0.0.1:8188".to_owned(),
                    description: "Pipeline nodal para Flux / SDXL com otimização de VRAM."
                        .to_owned(),
                    enabled: false,
                    flash_attention: true,
                    kv_cache_quantized: false,
                    kv_cache_format: KvCacheQuantFormat::Fp16,
                    vram_budget_mib: 11_000,
                },
            ],
            execution_profile: AiExecutionProfile::Balanced,
            gpu_unlock,
        }
    }

    /// Returns all configured local AI services.
    pub fn services(&self) -> &[LocalAiServiceConfig] {
        &self.services
    }

    /// Returns the active [`AiExecutionProfile`].
    pub const fn execution_profile(&self) -> AiExecutionProfile {
        self.execution_profile
    }

    /// Applies an [`AiExecutionProfile`] and tunes default KV Cache format across LLM runtimes.
    pub fn set_execution_profile(&mut self, profile: AiExecutionProfile) {
        self.execution_profile = profile;
        let recommended_kv = profile.recommended_kv_format();
        for svc in &mut self.services {
            if matches!(
                svc.kind,
                LocalAiServiceKind::Ollama | LocalAiServiceKind::LlamaCpp
            ) {
                svc.kv_cache_format = recommended_kv;
                svc.kv_cache_quantized = profile != AiExecutionProfile::LowLatency;
            }
        }
    }

    /// Runs the Phase 7 atomic **`lottus-gpu-unlock`** preflight probe.
    pub fn gpu_unlock_preflight(&self, nvidia_gpu_model: Option<&str>) -> GpuUnlockPreflight {
        self.gpu_unlock.preflight(nvidia_gpu_model)
    }

    /// Returns the most recent atomic **`lottus-gpu-unlock`** transaction report, if any.
    pub const fn gpu_unlock_last_transaction(&self) -> Option<&GpuUnlockTransactionReport> {
        self.gpu_unlock.last_transaction()
    }

    /// Applies an atomic `enable`, `disable`, or `rollback` action (live or `--dry-run`).
    pub fn apply_gpu_unlock_action(
        &mut self,
        action: GpuUnlockAction,
        dry_run: bool,
        nvidia_gpu_model: Option<&str>,
    ) -> ControlResult<GpuUnlockTransactionReport> {
        self.gpu_unlock
            .apply_action(action, dry_run, nvidia_gpu_model)
    }

    /// Toggles whether a local AI service is enabled.
    pub fn set_enabled(&mut self, kind: LocalAiServiceKind, enabled: bool) {
        if let Some(svc) = self.services.iter_mut().find(|s| s.kind == kind) {
            svc.enabled = enabled;
        }
    }

    /// Toggles Flash Attention on a local AI service.
    pub fn set_flash_attention(&mut self, kind: LocalAiServiceKind, enabled: bool) {
        if let Some(svc) = self.services.iter_mut().find(|s| s.kind == kind) {
            svc.flash_attention = enabled;
        }
    }

    /// Toggles quantized KV Cache on a local AI service.
    pub fn set_kv_cache_quantized(&mut self, kind: LocalAiServiceKind, enabled: bool) {
        if let Some(svc) = self.services.iter_mut().find(|s| s.kind == kind) {
            svc.kv_cache_quantized = enabled;
        }
    }

    /// Cycles the KV Cache quantization precision on a local AI service.
    pub fn cycle_kv_format(&mut self, kind: LocalAiServiceKind) {
        if let Some(svc) = self.services.iter_mut().find(|s| s.kind == kind) {
            svc.kv_cache_format = svc.kv_cache_format.cycle();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicU64, Ordering};

    use lottus_core::GpuUnlockState;

    use super::*;

    static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

    fn temp_dir(tag: &str) -> PathBuf {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "lottus_ai_hub_{}_{}_{}",
            std::process::id(),
            seq,
            tag
        ));
        fs::create_dir_all(&dir).expect("create temp ai dir");
        dir
    }

    #[test]
    fn ai_hub_manages_toggles_profiles_and_atomic_phase_7_gpu_unlock() {
        let mut hub = AiConfigManager::simulated();
        assert_eq!(hub.services().len(), 3);
        assert_eq!(hub.execution_profile(), AiExecutionProfile::Balanced);
        assert_eq!(
            hub.gpu_unlock_preflight(Some("NVIDIA GeForce RTX 3060"))
                .state,
            GpuUnlockState::Disabled
        );

        hub.set_execution_profile(AiExecutionProfile::MaxVram);
        assert_eq!(hub.execution_profile(), AiExecutionProfile::MaxVram);
        assert_eq!(hub.services()[0].kv_cache_format, KvCacheQuantFormat::Q4_0);

        hub.set_execution_profile(AiExecutionProfile::LowLatency);
        assert_eq!(
            hub.execution_profile().recommended_scheduler_engine(),
            SchedulerEngine::ScxLavd
        );

        let tx = hub
            .apply_gpu_unlock_action(
                GpuUnlockAction::Enable,
                false,
                Some("NVIDIA GeForce RTX 3060"),
            )
            .expect("atomic enable");
        assert_eq!(tx.resulting_state, GpuUnlockState::Enabled);
        assert!(hub.gpu_unlock_last_transaction().is_some());

        let rb = hub
            .apply_gpu_unlock_action(
                GpuUnlockAction::Rollback,
                false,
                Some("NVIDIA GeForce RTX 3060"),
            )
            .expect("atomic rollback");
        assert_eq!(rb.resulting_state, GpuUnlockState::Disabled);

        hub.set_flash_attention(LocalAiServiceKind::Ollama, false);
        assert!(!hub.services()[0].flash_attention);
    }

    #[test]
    fn runtime_discovery_detects_ollama_comfyui_and_llama_cpp_in_temp_dir() {
        let root = temp_dir("runtimes");
        let bin_dir = root.join("bin");
        let comfy_dir = root.join("ComfyUI");
        fs::create_dir_all(&bin_dir).expect("mkdir bin");
        fs::create_dir_all(&comfy_dir).expect("mkdir comfy");
        fs::write(bin_dir.join("ollama"), "#!/bin/sh\n").expect("write ollama");
        fs::write(bin_dir.join("llama-server"), "#!/bin/sh\n").expect("write llama-server");
        fs::write(comfy_dir.join("main.py"), "print('comfy')\n").expect("write main.py");

        // Ephemeral localhost listener simulating an active Ollama daemon without touching port 11434.
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let addr = listener.local_addr().expect("local addr");

        let cfg = AiProbeConfig {
            path_dirs: vec![bin_dir],
            comfyui_dirs: vec![comfy_dir],
            ollama_addr: Some(addr),
            probe_timeout: Duration::from_millis(100),
        };
        let found = probe_ai_runtimes(&cfg);
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].kind, LocalAiServiceKind::Ollama);
        assert_eq!(found[0].state, AiRuntimeState::Running);
        assert!(found[0].api_reachable);
        assert_eq!(found[1].kind, LocalAiServiceKind::ComfyUi);
        assert_eq!(found[1].state, AiRuntimeState::InstalledStopped);
        assert_eq!(found[2].kind, LocalAiServiceKind::LlamaCpp);
        assert_eq!(found[2].state, AiRuntimeState::InstalledStopped);

        drop(listener);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn vram_budget_calibrates_rtx_3060_12gb_model_tiers() {
        let rtx3060 = GpuTelemetry {
            name: "NVIDIA GeForce RTX 3060".to_owned(),
            temperature_celsius: 46,
            utilization_percent: 12,
            vram_used_mib: 1_536,
            vram_total_mib: 12_288,
            graphics_clock_mhz: 1_860,
            memory_clock_mhz: 7_500,
            power_draw_mw: Some(45_000),
            fan_speed_percent: Some(32),
        };

        let balanced = compute_vram_budget(&rtx3060, "NVML Real", AiExecutionProfile::Balanced);
        assert_eq!(balanced.total_mib, 12_288);
        assert_eq!(balanced.free_mib, 10_752);
        assert_eq!(balanced.safe_ai_budget_mib, 11_520);
        assert!(balanced.tier_label.contains("12 GB"));
        assert_eq!(balanced.recommendations[0].fit, ModelFitLevel::Optimal);
        assert_eq!(balanced.recommendations[1].fit, ModelFitLevel::Optimal);
        assert_eq!(balanced.recommendations[2].fit, ModelFitLevel::Tight);
        assert_eq!(balanced.recommendations[3].fit, ModelFitLevel::Insufficient);

        let max_vram = compute_vram_budget(&rtx3060, "NVML Real", AiExecutionProfile::MaxVram);
        assert!(max_vram.safe_ai_budget_mib > balanced.safe_ai_budget_mib);
        assert_eq!(max_vram.recommendations[2].fit, ModelFitLevel::Optimal);
    }
}

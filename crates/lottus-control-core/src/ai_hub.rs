//! Local AI runtime configurations (`Ollama`, `llama.cpp`, `ComfyUI`) and Phase 7 atomic
//! **`lottus-gpu-unlock`** integration.
//!
//! Enforces the Phase 7 Atomic Safety Contract: `lottus-gpu-unlock` is strictly opt-in,
//! disabled by default, decoupled from `linux-lottus`, and supports instant rollback.

use lottus_core::{GpuUnlockAction, GpuUnlockPreflight, GpuUnlockTransactionReport};
use serde::{Deserialize, Serialize};

use crate::error::ControlResult;
use crate::gpu_unlock::GpuUnlockController;

/// Supported local AI inference and image-generation runtimes managed by **`Lottus Control`**.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LocalAiServiceKind {
    /// Local LLM daemon (`http://127.0.0.1:11434`).
    Ollama,
    /// High-performance C++/CUDA GGUF server (`http://127.0.0.1:8080`).
    LlamaCpp,
    /// Node-based Stable Diffusion / Flux workflow backend (`http://127.0.0.1:8188`).
    ComfyUi,
}

/// Quantization format applied to Transformer KV Cache when enabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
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

/// Manages local AI service preferences (`Ollama`, `llama.cpp`, `ComfyUI`) and the Phase 7
/// atomic **`lottus-gpu-unlock`** controller.
#[derive(Debug, Clone)]
pub struct AiConfigManager {
    services: Vec<LocalAiServiceConfig>,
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
            gpu_unlock,
        }
    }

    /// Returns all configured local AI services.
    pub fn services(&self) -> &[LocalAiServiceConfig] {
        &self.services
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
    use lottus_core::GpuUnlockState;

    use super::*;

    #[test]
    fn ai_hub_manages_toggles_and_atomic_phase_7_gpu_unlock() {
        let mut hub = AiConfigManager::simulated();
        assert_eq!(hub.services().len(), 3);
        assert_eq!(
            hub.gpu_unlock_preflight(Some("NVIDIA GeForce RTX 3060"))
                .state,
            GpuUnlockState::Disabled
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

        hub.cycle_kv_format(LocalAiServiceKind::Ollama);
        assert_eq!(hub.services()[0].kv_cache_format, KvCacheQuantFormat::Q4_0);
    }
}

//! Local AI runtime configurations (`Ollama`, `llama.cpp`, `ComfyUI`) and Phase 7 `gpu-unlock` placeholder.
//!
//! Per Golden Rule 4 of `AI_ROADMAP.md`, no `gpu-unlock` kernel module is compiled or activated
//! prior to Phase 7 (90% -> 100%, after real Linux bare-metal boot).

use serde::{Deserialize, Serialize};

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

/// Strictly informational Phase 7 placeholder obeying Golden Rule 4 (`AI_ROADMAP.md`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GpuUnlockPlaceholder {
    /// Always `false` prior to Phase 7.
    pub kernel_module_compiled: bool,
    /// Always `false` prior to Phase 7.
    pub active: bool,
    /// Official phase gate message displayed in **`Lottus Control`**.
    pub status_badge: &'static str,
    /// Architectural explanation for the user.
    pub notice: &'static str,
}

impl Default for GpuUnlockPlaceholder {
    fn default() -> Self {
        Self {
            kernel_module_compiled: false,
            active: false,
            status_badge: "Reservado para Fase 7 (após boot real Linux)",
            notice: "Regra 4 do AI_ROADMAP.md: nenhum módulo de kernel gpu-unlock é compilado ou ativado durante o desenvolvimento no Windows. A integração atômica com linux-lottus e perfis de boot (IA + Gaming / Gaming Puro) ocorrerá na Etapa 7.1.",
        }
    }
}

/// Manages local AI service preferences (`Ollama`, `llama.cpp`, `ComfyUI`) and Phase 7 guardrails.
#[derive(Debug, Clone)]
pub struct AiConfigManager {
    services: Vec<LocalAiServiceConfig>,
    gpu_unlock: GpuUnlockPlaceholder,
}

impl Default for AiConfigManager {
    fn default() -> Self {
        Self::new()
    }
}

impl AiConfigManager {
    /// Initializes tuned default settings for `RTX 3060 12GB` + `Intel Xeon`.
    pub fn new() -> Self {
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
            gpu_unlock: GpuUnlockPlaceholder::default(),
        }
    }

    /// Returns all configured local AI services.
    pub fn services(&self) -> &[LocalAiServiceConfig] {
        &self.services
    }

    /// Returns the Phase 7 read-only `gpu-unlock` placeholder info.
    pub const fn gpu_unlock_info(&self) -> &GpuUnlockPlaceholder {
        &self.gpu_unlock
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
    use super::*;

    #[test]
    fn ai_hub_manages_toggles_and_enforces_phase_7_gpu_unlock_guardrail() {
        let mut hub = AiConfigManager::new();
        assert_eq!(hub.services().len(), 3);
        assert!(!hub.gpu_unlock_info().kernel_module_compiled);
        assert!(!hub.gpu_unlock_info().active);
        assert!(hub.gpu_unlock_info().status_badge.contains("Fase 7"));

        hub.set_flash_attention(LocalAiServiceKind::Ollama, false);
        assert!(!hub.services()[0].flash_attention);

        hub.cycle_kv_format(LocalAiServiceKind::Ollama);
        assert_eq!(hub.services()[0].kv_cache_format, KvCacheQuantFormat::Q4_0);
    }
}

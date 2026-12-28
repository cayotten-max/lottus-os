//! # `lottus-control-core`
//!
//! Hardware telemetry (`NVML` RTX 3060 + `sysinfo` Intel Xeon/RAM), circular chart history,
//! dual-monitor 4K HDR display profiles, `sched_ext`/`BORE` scheduler controller, and local
//! AI Hub configuration for **`Lottus Control`** (`#![forbid(unsafe_code)]`).
//!
//! - Uses `nvml-wrapper` for real NVIDIA GPU metrics with automatic, panic-free fallback to
//!   [`MockGpuBackend`] when `NVML` or a physical NVIDIA adapter is absent (e.g. cloud CI).
//! - Runs all hardware reads off the UI thread via `tokio::task::spawn_blocking`.
//! - Integrates directly with `lottus_core::{GpuBackend, DisplayBackend, SchedulerBackend}`.

#![forbid(unsafe_code)]

pub mod ai_hub;
pub mod benchmark;
pub mod display;
pub mod error;
pub mod gpu;
pub mod gpu_unlock;
pub mod scheduler;
pub mod system;
pub mod telemetry;

pub use ai_hub::{
    AiConfigManager, AiExecutionProfile, AiProbeConfig, AiRuntimeState,
    COMPOSITOR_VRAM_RESERVE_MIB, DEFAULT_AI_PROBE_TIMEOUT, DEFAULT_OLLAMA_PORT, KvCacheQuantFormat,
    LocalAiRuntimeStatus, LocalAiServiceConfig, LocalAiServiceKind, ModelFitLevel,
    VramBudgetReport, VramModelRecommendation, compute_vram_budget, probe_ai_runtimes,
    probe_host_ai_runtimes, probe_host_ai_runtimes_async,
};
pub use benchmark::{
    AbComparison, BenchmarkHistoryStore, BenchmarkMode, BenchmarkRunOptions, Fp16BenchmarkResult,
    MAX_BENCHMARK_HISTORY, compute_ab_comparison, run_fp16_benchmark_async,
    run_fp16_benchmark_sync,
};
pub use display::{DisplayController, DisplayPreset};
pub use error::{ControlError, ControlResult};
pub use gpu::{AutoGpuBackend, GpuTelemetrySource, MockGpuBackend, NvmlGpuBackend};
pub use gpu_unlock::GpuUnlockController;
pub use scheduler::{ALL_SCHEDULER_PROFILES, SchedulerController, SchedulerEngine, profile_label};
pub use system::{CpuMemoryTelemetry, SystemProbe};
pub use telemetry::{
    DEFAULT_HISTORY_CAPACITY, TelemetryCollector, TelemetryHistory, TelemetrySample,
};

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
pub mod display;
pub mod error;
pub mod gpu;
pub mod gpu_unlock;
pub mod scheduler;
pub mod system;
pub mod telemetry;

pub use ai_hub::{AiConfigManager, KvCacheQuantFormat, LocalAiServiceConfig, LocalAiServiceKind};
pub use display::{DisplayController, DisplayPreset};
pub use error::{ControlError, ControlResult};
pub use gpu::{AutoGpuBackend, GpuTelemetrySource, MockGpuBackend, NvmlGpuBackend};
pub use gpu_unlock::GpuUnlockController;
pub use scheduler::{ALL_SCHEDULER_PROFILES, SchedulerController, SchedulerEngine, profile_label};
pub use system::{CpuMemoryTelemetry, SystemProbe};
pub use telemetry::{
    DEFAULT_HISTORY_CAPACITY, TelemetryCollector, TelemetryHistory, TelemetrySample,
};

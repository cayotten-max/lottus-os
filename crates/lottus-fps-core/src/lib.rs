//! # `lottus-fps-core`
//!
//! Core frame-pacing analytics, configurable HUD presets, and OS-isolated overlay host engine
//! for **`LottusFPS`** (`#![forbid(unsafe_code)]`).
//!
//! - Reuses `lottus-control-core` directly for real `NVML` RTX 3060 metrics (with safe automatic
//!   fallback) and real `sysinfo` Intel Xeon/RAM telemetry off the UI thread.
//! - Computes live FPS, average FPS, **1% Low**, **0.1% Low**, and 165Hz (`~6.06 ms`) frame budget
//!   adherence across a bounded 120-sample circular frametime ring buffer.
//! - Isolates Windows preview overlay hosting (`WindowsPreviewOverlay`) from Linux `Wayland`
//!   `wlr-layer-shell` + `VK_LAYER_LOTTUS_fps` detection and fallback planning
//!   (`LinuxWaylandOverlay`), exporting an environment plan directly compatible with
//!   **`LottusGame Center`**.

#![forbid(unsafe_code)]

pub mod config;
pub mod error;
pub mod host;
pub mod metrics;
pub mod telemetry;

pub use config::{
    FrameMetricFlags, GpuMetricFlags, MAX_OVERLAY_OPACITY, MAX_OVERLAY_SCALE, MIN_OVERLAY_OPACITY,
    MIN_OVERLAY_SCALE, MetricToggle, MetricVisibility, OverlayConfig, OverlayCorner, OverlayLayout,
    OverlayThemeStyle, SystemMetricFlags,
};
pub use error::{FpsError, FpsResult};
#[cfg(target_os = "linux")]
pub use host::LinuxWaylandOverlay;
#[cfg(target_os = "windows")]
pub use host::WindowsPreviewOverlay;
pub use host::{
    LOTTUS_FPS_VK_LAYER_FILENAME, LOTTUS_FPS_VK_LAYER_NAME, LinuxOverlayEnvironment,
    LinuxOverlayMode, OverlayHostBackend, OverlayHostStatus, OverlayRuntimePlan, OverlayWindowMode,
    VulkanLayerDescriptor, VulkanLayerManifest, build_game_overlay_env_plan,
    build_overlay_env_plan, default_overlay_host, detect_linux_overlay_env,
    detect_linux_overlay_env_with_inputs, validate_vulkan_layer_manifest_json,
};
pub use metrics::{DEFAULT_FRAMETIME_CAPACITY, FrameLoadScenario, FrameMetrics, FrameStats};
pub use telemetry::{FpsTelemetryBridge, GpuTelemetrySource, TelemetryCollector, TelemetrySample};

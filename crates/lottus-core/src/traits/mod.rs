//! Platform-agnostic trait contracts for all OS-dependent `LottusOS` subsystems.

pub mod audio;
pub mod display;
pub mod gpu;
pub mod package;
pub mod scheduler;

use serde::{Deserialize, Serialize};

use crate::paths::LottusPaths;

pub use self::audio::{AudioBackend, AudioBackendKind, AudioDevice, MediaPlaybackState};
pub use self::display::{
    ColorSpace, DisplayBackend, DisplayBackendKind, DisplayInfo, HdrStatus, SyncFeatures,
};
pub use self::gpu::{GpuBackend, GpuBackendKind, GpuTelemetry};
pub use self::package::{PackageBackend, PackageBackendKind, PackageInfo, PackageSource};
pub use self::scheduler::{
    SchedulerBackend, SchedulerBackendKind, SchedulerProfile, SchedulerStatus,
};

/// High-level target environment identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlatformKind {
    /// Native Windows development host (Phases 1 to 4).
    WindowsDev,
    /// Native Arch-based `LottusOS` Linux target (Phases 4 to 7).
    LinuxProduction,
}

/// Unified entry point exposing all OS-isolated subsystem backends.
pub trait PlatformContext: Send + Sync {
    /// Returns whether this context targets Windows dev or Linux production.
    fn platform_kind(&self) -> PlatformKind;

    /// Returns resolved `LottusOS` filesystem directories and IPC endpoint.
    fn paths(&self) -> &LottusPaths;

    /// Returns the audio subsystem backend (`WASAPI` / `PipeWire`).
    fn audio(&self) -> &dyn AudioBackend;

    /// Returns the display and HDR subsystem backend (`Win32Mock` / `Wayland`).
    fn display(&self) -> &dyn DisplayBackend;

    /// Returns the GPU telemetry subsystem backend.
    fn gpu(&self) -> &dyn GpuBackend;

    /// Returns the package management backend (`MockWindows` / `libalpm` + `libflatpak`).
    fn packages(&self) -> &dyn PackageBackend;

    /// Returns the CPU scheduler backend (`MockWindows` / `sched_ext`).
    fn scheduler(&self) -> &dyn SchedulerBackend;
}

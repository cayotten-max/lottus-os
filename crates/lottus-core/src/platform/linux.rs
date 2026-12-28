//! Native Linux production backend (`#[cfg(target_os = "linux")]`).
//!
//! Resolves real XDG paths and Arch Linux lock checks now, while isolating future
//! native `PipeWire`, `Wayland`, `libalpm`, `libflatpak`, and `sched_ext` bindings
//! planned for Phases 4 and 5.

use std::path::Path;

use crate::error::{CoreResult, PlatformError};
use crate::paths::LottusPaths;
use crate::traits::{
    AudioBackend, AudioBackendKind, AudioDevice, DisplayBackend, DisplayBackendKind, DisplayInfo,
    GpuBackend, GpuBackendKind, GpuTelemetry, PackageBackend, PackageBackendKind, PackageInfo,
    PackageSource, PlatformContext, PlatformKind, SchedulerBackend, SchedulerBackendKind,
    SchedulerProfile, SchedulerStatus,
};

const PACMAN_DB_LOCK_PATH: &str = "/var/lib/pacman/db.lck";

/// Linux production implementation of [`PlatformContext`].
#[derive(Debug)]
pub struct LinuxPlatform {
    paths: LottusPaths,
    audio: LinuxAudioBackend,
    display: LinuxDisplayBackend,
    gpu: LinuxGpuBackend,
    packages: LinuxPackageBackend,
    scheduler: LinuxSchedulerBackend,
}

impl LinuxPlatform {
    /// Initializes the Linux platform context by detecting XDG directories.
    pub fn detect() -> CoreResult<Self> {
        let paths = LottusPaths::detect()?;
        Ok(Self::with_paths(paths))
    }

    /// Initializes the Linux platform context with explicit [`LottusPaths`].
    pub fn with_paths(paths: LottusPaths) -> Self {
        Self {
            paths,
            audio: LinuxAudioBackend,
            display: LinuxDisplayBackend,
            gpu: LinuxGpuBackend,
            packages: LinuxPackageBackend,
            scheduler: LinuxSchedulerBackend,
        }
    }
}

impl PlatformContext for LinuxPlatform {
    fn platform_kind(&self) -> PlatformKind {
        PlatformKind::LinuxProduction
    }

    fn paths(&self) -> &LottusPaths {
        &self.paths
    }

    fn audio(&self) -> &dyn AudioBackend {
        &self.audio
    }

    fn display(&self) -> &dyn DisplayBackend {
        &self.display
    }

    fn gpu(&self) -> &dyn GpuBackend {
        &self.gpu
    }

    fn packages(&self) -> &dyn PackageBackend {
        &self.packages
    }

    fn scheduler(&self) -> &dyn SchedulerBackend {
        &self.scheduler
    }
}

#[derive(Debug)]
struct LinuxAudioBackend;

impl AudioBackend for LinuxAudioBackend {
    fn backend_kind(&self) -> AudioBackendKind {
        AudioBackendKind::PipeWire
    }

    fn list_output_devices(&self) -> CoreResult<Vec<AudioDevice>> {
        Err(PlatformError::NotImplemented {
            feature: "pipewire-device-enumeration",
            planned_phase: "Stage 4.2",
        })
    }

    fn default_output_device(&self) -> CoreResult<Option<AudioDevice>> {
        Err(PlatformError::NotImplemented {
            feature: "pipewire-default-device",
            planned_phase: "Stage 4.2",
        })
    }
}

#[derive(Debug)]
struct LinuxDisplayBackend;

impl DisplayBackend for LinuxDisplayBackend {
    fn backend_kind(&self) -> DisplayBackendKind {
        DisplayBackendKind::Wayland
    }

    fn list_displays(&self) -> CoreResult<Vec<DisplayInfo>> {
        Err(PlatformError::NotImplemented {
            feature: "wayland-display-enumeration",
            planned_phase: "Stage 5.2",
        })
    }

    fn set_hdr_enabled(&self, _display_id: &str, _enabled: bool) -> CoreResult<()> {
        Err(PlatformError::NotImplemented {
            feature: "wayland-wp-color-management-v1",
            planned_phase: "Stage 5.2",
        })
    }

    fn set_vrr_enabled(&self, _display_id: &str, _enabled: bool) -> CoreResult<()> {
        Err(PlatformError::NotImplemented {
            feature: "wayland-vrr-control",
            planned_phase: "Stage 5.2",
        })
    }

    fn set_scale_percent(&self, _display_id: &str, _scale_percent: u16) -> CoreResult<()> {
        Err(PlatformError::NotImplemented {
            feature: "wayland-fractional-scale",
            planned_phase: "Stage 5.2",
        })
    }

    fn set_sdr_brightness_nits(&self, _display_id: &str, _nits: u32) -> CoreResult<()> {
        Err(PlatformError::NotImplemented {
            feature: "wayland-hdr-sdr-brightness",
            planned_phase: "Stage 5.2",
        })
    }

    fn set_refresh_rate(&self, _display_id: &str, _refresh_rate_hz: u32) -> CoreResult<()> {
        Err(PlatformError::NotImplemented {
            feature: "wayland-mode-setting",
            planned_phase: "Stage 5.2",
        })
    }
}

#[derive(Debug)]
struct LinuxGpuBackend;

impl GpuBackend for LinuxGpuBackend {
    fn backend_kind(&self) -> GpuBackendKind {
        GpuBackendKind::Nvml
    }

    fn read_telemetry(&self) -> CoreResult<GpuTelemetry> {
        Err(PlatformError::NotImplemented {
            feature: "nvml-telemetry",
            planned_phase: "Stage 2.4",
        })
    }
}

#[derive(Debug)]
struct LinuxPackageBackend;

impl PackageBackend for LinuxPackageBackend {
    fn backend_kind(&self) -> PackageBackendKind {
        PackageBackendKind::AlpmAndFlatpak
    }

    fn is_database_locked(&self) -> CoreResult<bool> {
        Ok(Path::new(PACMAN_DB_LOCK_PATH).exists())
    }

    fn search(&self, _query: &str) -> CoreResult<Vec<PackageInfo>> {
        if self.is_database_locked()? {
            return Err(PlatformError::DatabaseLocked {
                path: PACMAN_DB_LOCK_PATH.to_owned(),
            });
        }

        Err(PlatformError::NotImplemented {
            feature: "libalpm-and-flatpak-search",
            planned_phase: "Stage 4.2",
        })
    }

    fn list_installed(&self) -> CoreResult<Vec<PackageInfo>> {
        Err(PlatformError::NotImplemented {
            feature: "libalpm-and-flatpak-installed",
            planned_phase: "Stage 4.2",
        })
    }

    fn install(&self, _package_id: &str, _source: PackageSource) -> CoreResult<()> {
        if self.is_database_locked()? {
            return Err(PlatformError::DatabaseLocked {
                path: PACMAN_DB_LOCK_PATH.to_owned(),
            });
        }
        Err(PlatformError::NotImplemented {
            feature: "libalpm-and-flatpak-install",
            planned_phase: "Stage 4.2",
        })
    }

    fn remove(&self, _package_id: &str, _source: PackageSource) -> CoreResult<()> {
        if self.is_database_locked()? {
            return Err(PlatformError::DatabaseLocked {
                path: PACMAN_DB_LOCK_PATH.to_owned(),
            });
        }
        Err(PlatformError::NotImplemented {
            feature: "libalpm-and-flatpak-remove",
            planned_phase: "Stage 4.2",
        })
    }

    fn update(&self, _package_id: &str, _source: PackageSource) -> CoreResult<()> {
        if self.is_database_locked()? {
            return Err(PlatformError::DatabaseLocked {
                path: PACMAN_DB_LOCK_PATH.to_owned(),
            });
        }
        Err(PlatformError::NotImplemented {
            feature: "libalpm-and-flatpak-update",
            planned_phase: "Stage 4.2",
        })
    }
}

#[derive(Debug)]
struct LinuxSchedulerBackend;

impl SchedulerBackend for LinuxSchedulerBackend {
    fn backend_kind(&self) -> SchedulerBackendKind {
        SchedulerBackendKind::SchedExt
    }

    fn status(&self) -> CoreResult<SchedulerStatus> {
        Err(PlatformError::NotImplemented {
            feature: "sched-ext-status",
            planned_phase: "Stage 4.2",
        })
    }

    fn set_profile(&self, _profile: SchedulerProfile) -> CoreResult<()> {
        Err(PlatformError::NotImplemented {
            feature: "sched-ext-profile-switch",
            planned_phase: "Stage 4.2",
        })
    }

    fn set_active_scheduler(&self, _scheduler: &str) -> CoreResult<()> {
        Err(PlatformError::NotImplemented {
            feature: "sched-ext-engine-switch",
            planned_phase: "Stage 4.2",
        })
    }
}

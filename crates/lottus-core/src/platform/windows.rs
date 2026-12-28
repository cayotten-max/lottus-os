//! Native Windows development backend (`#[cfg(target_os = "windows")]`).
//!
//! Provides real Windows filesystem path detection alongside deterministic, stateful
//! dev mocks for Linux-only subsystems so Phases 1 through 4 run natively on Windows
//! without WSL2 or VMs.

use std::sync::RwLock;

use crate::error::{CoreResult, PlatformError};
use crate::paths::LottusPaths;
use crate::traits::{
    AudioBackend, AudioBackendKind, AudioDevice, ColorSpace, DisplayBackend, DisplayBackendKind,
    DisplayInfo, GpuBackend, GpuBackendKind, GpuTelemetry, HdrStatus, PackageBackend,
    PackageBackendKind, PackageInfo, PackageSource, PlatformContext, PlatformKind,
    SchedulerBackend, SchedulerBackendKind, SchedulerProfile, SchedulerStatus, SyncFeatures,
};

/// Windows development implementation of [`PlatformContext`].
#[derive(Debug)]
pub struct WindowsPlatform {
    paths: LottusPaths,
    audio: WindowsAudioMock,
    display: WindowsDisplayMock,
    gpu: WindowsGpuMock,
    packages: WindowsPackageMock,
    scheduler: WindowsSchedulerMock,
}

impl WindowsPlatform {
    /// Initializes the Windows development platform context by detecting local paths.
    pub fn detect() -> CoreResult<Self> {
        let paths = LottusPaths::detect()?;
        Ok(Self::with_paths(paths))
    }

    /// Initializes the Windows development platform context with explicit [`LottusPaths`].
    pub fn with_paths(paths: LottusPaths) -> Self {
        Self {
            paths,
            audio: WindowsAudioMock,
            display: WindowsDisplayMock::default(),
            gpu: WindowsGpuMock,
            packages: WindowsPackageMock::default(),
            scheduler: WindowsSchedulerMock::default(),
        }
    }
}

impl PlatformContext for WindowsPlatform {
    fn platform_kind(&self) -> PlatformKind {
        PlatformKind::WindowsDev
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
struct WindowsAudioMock;

impl AudioBackend for WindowsAudioMock {
    fn backend_kind(&self) -> AudioBackendKind {
        AudioBackendKind::Wasapi
    }

    fn list_output_devices(&self) -> CoreResult<Vec<AudioDevice>> {
        Ok(vec![AudioDevice {
            id: "wasapi-default".to_owned(),
            name: "Windows Default Output (WASAPI Dev)".to_owned(),
            sample_rate_hz: 48_000,
            channels: 2,
            is_default: true,
        }])
    }

    fn default_output_device(&self) -> CoreResult<Option<AudioDevice>> {
        Ok(self
            .list_output_devices()?
            .into_iter()
            .find(|dev| dev.is_default))
    }
}

#[derive(Debug)]
struct WindowsDisplayMock {
    displays: RwLock<Vec<DisplayInfo>>,
}

impl Default for WindowsDisplayMock {
    fn default() -> Self {
        Self {
            displays: RwLock::new(vec![
                DisplayInfo {
                    id: "DP-1".to_owned(),
                    name: "Primary Gaming Display (165Hz Mock)".to_owned(),
                    width_px: 2560,
                    height_px: 1440,
                    refresh_rate_hz: 165,
                    scale_percent: 100,
                    vrr_enabled: true,
                    sdr_brightness_nits: 220,
                    position_x: 0,
                    position_y: 0,
                    color_space: ColorSpace::Srgb,
                    hdr: HdrStatus::SupportedDisabled,
                    sync: SyncFeatures {
                        explicit_sync: true,
                        direct_scanout: true,
                    },
                    is_primary: true,
                },
                DisplayInfo {
                    id: "HDMI-A-1".to_owned(),
                    name: "Secondary 4K HDR Display (Mock)".to_owned(),
                    width_px: 3840,
                    height_px: 2160,
                    refresh_rate_hz: 60,
                    scale_percent: 150,
                    vrr_enabled: true,
                    sdr_brightness_nits: 260,
                    position_x: 2560,
                    position_y: 0,
                    color_space: ColorSpace::Bt2020Pq,
                    hdr: HdrStatus::Enabled {
                        max_luminance_nits: 1000,
                    },
                    sync: SyncFeatures {
                        explicit_sync: true,
                        direct_scanout: false,
                    },
                    is_primary: false,
                },
            ]),
        }
    }
}

impl DisplayBackend for WindowsDisplayMock {
    fn backend_kind(&self) -> DisplayBackendKind {
        DisplayBackendKind::Win32Mock
    }

    fn list_displays(&self) -> CoreResult<Vec<DisplayInfo>> {
        let guard = self.displays.read().map_err(|_| PlatformError::Backend {
            backend: "windows-display-mock",
            message: "display state lock poisoned".to_owned(),
        })?;
        Ok(guard.clone())
    }

    fn set_hdr_enabled(&self, display_id: &str, enabled: bool) -> CoreResult<()> {
        let mut guard = self.displays.write().map_err(|_| PlatformError::Backend {
            backend: "windows-display-mock",
            message: "display state lock poisoned".to_owned(),
        })?;

        let display = guard
            .iter_mut()
            .find(|d| d.id == display_id)
            .ok_or_else(|| PlatformError::NotFound {
                resource: "display",
                id: display_id.to_owned(),
            })?;

        if matches!(display.hdr, HdrStatus::Unsupported) {
            return Err(PlatformError::Unsupported {
                feature: "hdr",
                platform: "display",
            });
        }

        if enabled {
            display.hdr = HdrStatus::Enabled {
                max_luminance_nits: 1000,
            };
            display.color_space = ColorSpace::Bt2020Pq;
        } else {
            display.hdr = HdrStatus::SupportedDisabled;
            display.color_space = ColorSpace::Srgb;
        }

        Ok(())
    }

    fn set_vrr_enabled(&self, display_id: &str, enabled: bool) -> CoreResult<()> {
        let mut guard = self.displays.write().map_err(|_| PlatformError::Backend {
            backend: "windows-display-mock",
            message: "display state lock poisoned".to_owned(),
        })?;
        let display = guard
            .iter_mut()
            .find(|d| d.id == display_id)
            .ok_or_else(|| PlatformError::NotFound {
                resource: "display",
                id: display_id.to_owned(),
            })?;
        display.vrr_enabled = enabled;
        Ok(())
    }

    fn set_scale_percent(&self, display_id: &str, scale_percent: u16) -> CoreResult<()> {
        let mut guard = self.displays.write().map_err(|_| PlatformError::Backend {
            backend: "windows-display-mock",
            message: "display state lock poisoned".to_owned(),
        })?;
        let display = guard
            .iter_mut()
            .find(|d| d.id == display_id)
            .ok_or_else(|| PlatformError::NotFound {
                resource: "display",
                id: display_id.to_owned(),
            })?;
        display.scale_percent = scale_percent.clamp(100, 200);
        Ok(())
    }

    fn set_sdr_brightness_nits(&self, display_id: &str, nits: u32) -> CoreResult<()> {
        let mut guard = self.displays.write().map_err(|_| PlatformError::Backend {
            backend: "windows-display-mock",
            message: "display state lock poisoned".to_owned(),
        })?;
        let display = guard
            .iter_mut()
            .find(|d| d.id == display_id)
            .ok_or_else(|| PlatformError::NotFound {
                resource: "display",
                id: display_id.to_owned(),
            })?;
        display.sdr_brightness_nits = nits.clamp(80, 400);
        Ok(())
    }

    fn set_refresh_rate(&self, display_id: &str, refresh_rate_hz: u32) -> CoreResult<()> {
        let mut guard = self.displays.write().map_err(|_| PlatformError::Backend {
            backend: "windows-display-mock",
            message: "display state lock poisoned".to_owned(),
        })?;
        let display = guard
            .iter_mut()
            .find(|d| d.id == display_id)
            .ok_or_else(|| PlatformError::NotFound {
                resource: "display",
                id: display_id.to_owned(),
            })?;
        display.refresh_rate_hz = refresh_rate_hz.max(30);
        Ok(())
    }
}

#[derive(Debug)]
struct WindowsGpuMock;

impl GpuBackend for WindowsGpuMock {
    fn backend_kind(&self) -> GpuBackendKind {
        GpuBackendKind::NvmlMock
    }

    fn read_telemetry(&self) -> CoreResult<GpuTelemetry> {
        Ok(GpuTelemetry {
            name: "NVIDIA GeForce RTX 3060 (Mock)".to_owned(),
            temperature_celsius: 46,
            utilization_percent: 12,
            vram_used_mib: 1_536,
            vram_total_mib: 12_288,
            graphics_clock_mhz: 1_777,
            memory_clock_mhz: 7_500,
            power_draw_mw: Some(42_500),
            fan_speed_percent: Some(34),
        })
    }
}

#[derive(Debug)]
struct WindowsPackageMock {
    catalog: RwLock<Vec<PackageInfo>>,
}

impl Default for WindowsPackageMock {
    fn default() -> Self {
        Self {
            catalog: RwLock::new(vec![
                PackageInfo {
                    id: "lottus-core".to_owned(),
                    name: "Lottus Core Runtime".to_owned(),
                    version: env!("CARGO_PKG_VERSION").to_owned(),
                    source: PackageSource::LottusRepo,
                    summary: "Core multiplatform abstractions for LottusOS".to_owned(),
                    installed: true,
                },
                PackageInfo {
                    id: "proton-cachyos".to_owned(),
                    name: "Proton-CachyOS".to_owned(),
                    version: "9.0-lottus".to_owned(),
                    source: PackageSource::ChaoticAur,
                    summary: "Performance-tuned Proton runtime for LottusGame Center".to_owned(),
                    installed: false,
                },
                PackageInfo {
                    id: "org.mozilla.firefox".to_owned(),
                    name: "Firefox".to_owned(),
                    version: "134.0".to_owned(),
                    source: PackageSource::Flatpak,
                    summary: "Web browser distributed via Flathub".to_owned(),
                    installed: false,
                },
            ]),
        }
    }
}

impl PackageBackend for WindowsPackageMock {
    fn backend_kind(&self) -> PackageBackendKind {
        PackageBackendKind::MockWindows
    }

    fn is_database_locked(&self) -> CoreResult<bool> {
        Ok(false)
    }

    fn search(&self, query: &str) -> CoreResult<Vec<PackageInfo>> {
        let guard = self.catalog.read().map_err(|_| PlatformError::Backend {
            backend: "windows-package-mock",
            message: "package catalog lock poisoned".to_owned(),
        })?;
        let needle = query.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return Ok(guard.clone());
        }

        Ok(guard
            .iter()
            .filter(|pkg| {
                pkg.id.to_ascii_lowercase().contains(&needle)
                    || pkg.name.to_ascii_lowercase().contains(&needle)
                    || pkg.summary.to_ascii_lowercase().contains(&needle)
            })
            .cloned()
            .collect())
    }

    fn list_installed(&self) -> CoreResult<Vec<PackageInfo>> {
        let guard = self.catalog.read().map_err(|_| PlatformError::Backend {
            backend: "windows-package-mock",
            message: "package catalog lock poisoned".to_owned(),
        })?;
        Ok(guard.iter().filter(|pkg| pkg.installed).cloned().collect())
    }

    fn install(&self, package_id: &str, source: PackageSource) -> CoreResult<()> {
        let mut guard = self.catalog.write().map_err(|_| PlatformError::Backend {
            backend: "windows-package-mock",
            message: "package catalog lock poisoned".to_owned(),
        })?;
        if let Some(pkg) = guard
            .iter_mut()
            .find(|p| p.id == package_id && p.source == source)
        {
            pkg.installed = true;
        } else {
            guard.push(PackageInfo {
                id: package_id.to_owned(),
                name: package_id.to_owned(),
                version: "latest".to_owned(),
                source,
                summary: "Installed via Windows dev mock".to_owned(),
                installed: true,
            });
        }
        Ok(())
    }

    fn remove(&self, package_id: &str, source: PackageSource) -> CoreResult<()> {
        let mut guard = self.catalog.write().map_err(|_| PlatformError::Backend {
            backend: "windows-package-mock",
            message: "package catalog lock poisoned".to_owned(),
        })?;
        if let Some(pkg) = guard
            .iter_mut()
            .find(|p| p.id == package_id && p.source == source)
        {
            pkg.installed = false;
            Ok(())
        } else {
            Err(PlatformError::NotFound {
                resource: "package",
                id: package_id.to_owned(),
            })
        }
    }

    fn update(&self, package_id: &str, source: PackageSource) -> CoreResult<()> {
        let guard = self.catalog.read().map_err(|_| PlatformError::Backend {
            backend: "windows-package-mock",
            message: "package catalog lock poisoned".to_owned(),
        })?;
        if guard
            .iter()
            .any(|p| p.id == package_id && p.source == source && p.installed)
        {
            Ok(())
        } else {
            Err(PlatformError::NotFound {
                resource: "installed-package",
                id: package_id.to_owned(),
            })
        }
    }
}

#[derive(Debug)]
struct WindowsSchedulerMock {
    active_scheduler: RwLock<String>,
    profile: RwLock<SchedulerProfile>,
}

impl Default for WindowsSchedulerMock {
    fn default() -> Self {
        Self {
            active_scheduler: RwLock::new("scx_lavd".to_owned()),
            profile: RwLock::new(SchedulerProfile::Balanced),
        }
    }
}

impl SchedulerBackend for WindowsSchedulerMock {
    fn backend_kind(&self) -> SchedulerBackendKind {
        SchedulerBackendKind::MockWindows
    }

    fn status(&self) -> CoreResult<SchedulerStatus> {
        let active_scheduler = self
            .active_scheduler
            .read()
            .map_err(|_| PlatformError::Backend {
                backend: "windows-scheduler-mock",
                message: "scheduler state lock poisoned".to_owned(),
            })?
            .clone();
        let profile = *self.profile.read().map_err(|_| PlatformError::Backend {
            backend: "windows-scheduler-mock",
            message: "scheduler state lock poisoned".to_owned(),
        })?;

        Ok(SchedulerStatus {
            active_scheduler,
            profile,
            sched_ext_active: false,
        })
    }

    fn set_profile(&self, profile: SchedulerProfile) -> CoreResult<()> {
        let mut guard = self.profile.write().map_err(|_| PlatformError::Backend {
            backend: "windows-scheduler-mock",
            message: "scheduler state lock poisoned".to_owned(),
        })?;
        *guard = profile;
        Ok(())
    }

    fn set_active_scheduler(&self, scheduler: &str) -> CoreResult<()> {
        let mut guard = self
            .active_scheduler
            .write()
            .map_err(|_| PlatformError::Backend {
                backend: "windows-scheduler-mock",
                message: "scheduler state lock poisoned".to_owned(),
            })?;
        scheduler.clone_into(&mut guard);
        Ok(())
    }
}

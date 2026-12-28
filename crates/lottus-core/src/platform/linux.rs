//! Native Linux production backend (`#[cfg(target_os = "linux")]`).
//!
//! Integrates real Arch Linux `pacman` local DB parsing + `db.lck` protection + `pacman`/`paru`/
//! `flatpak` execution, real `sysfs`/`procfs` `sched_ext` & `BORE` inspection + `scxctl`/`systemctl`
//! switching, and real `/sys/class/drm` + `WAYLAND_DISPLAY` monitor probing (`#![forbid(unsafe_code)]`).

use std::env;
use std::path::Path;
use std::process::Command;
use std::sync::RwLock;

use crate::error::{CoreResult, PlatformError};
use crate::linux_probes::{
    DEFAULT_PACMAN_DB_ROOT, DEFAULT_PROCFS_ROOT, DEFAULT_SYSFS_ROOT, is_effective_root_from_proc,
    is_pacman_db_locked, read_drm_displays, read_pacman_local_db, read_scheduler_sysfs,
    validate_package_id,
};
use crate::paths::LottusPaths;
use crate::traits::{
    AudioBackend, AudioBackendKind, AudioDevice, ColorSpace, DisplayBackend, DisplayBackendKind,
    DisplayInfo, GpuBackend, GpuBackendKind, GpuTelemetry, HdrStatus, PackageBackend,
    PackageBackendKind, PackageInfo, PackageSource, PlatformContext, PlatformKind,
    SchedulerBackend, SchedulerBackendKind, SchedulerProfile, SchedulerStatus,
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
    /// Initializes the Linux platform context by detecting XDG directories and probing `DRM`/`sysfs`.
    pub fn detect() -> CoreResult<Self> {
        let paths = LottusPaths::detect()?;
        Ok(Self::with_paths(paths))
    }

    /// Initializes the Linux platform context with explicit [`LottusPaths`].
    pub fn with_paths(paths: LottusPaths) -> Self {
        Self {
            paths,
            audio: LinuxAudioBackend,
            display: LinuxDisplayBackend::detect(),
            gpu: LinuxGpuBackend,
            packages: LinuxPackageBackend,
            scheduler: LinuxSchedulerBackend::default(),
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
        // Real PipeWire/ALSA stream & device enumeration lives in `lottus-music-core` via `cpal`;
        // `lottus-core` probes the PipeWire runtime socket safely without pulling audio deps.
        let runtime_dir = env::var("XDG_RUNTIME_DIR").unwrap_or_default();
        let pw_socket = Path::new(&runtime_dir).join("pipewire-0");
        if !runtime_dir.is_empty() && pw_socket.exists() {
            Ok(vec![AudioDevice {
                id: "pipewire-default".to_owned(),
                name: "PipeWire Default Output".to_owned(),
                sample_rate_hz: 48_000,
                channels: 2,
                is_default: true,
            }])
        } else {
            Ok(Vec::new())
        }
    }

    fn default_output_device(&self) -> CoreResult<Option<AudioDevice>> {
        Ok(self.list_output_devices()?.into_iter().next())
    }
}

#[derive(Debug)]
struct LinuxDisplayBackend {
    displays: RwLock<Vec<DisplayInfo>>,
}

impl LinuxDisplayBackend {
    fn detect() -> Self {
        let wayland = env::var("WAYLAND_DISPLAY").ok();
        let detected = read_drm_displays(Path::new(DEFAULT_SYSFS_ROOT), wayland.as_deref());
        Self {
            displays: RwLock::new(detected),
        }
    }
}

impl DisplayBackend for LinuxDisplayBackend {
    fn backend_kind(&self) -> DisplayBackendKind {
        DisplayBackendKind::Wayland
    }

    fn list_displays(&self) -> CoreResult<Vec<DisplayInfo>> {
        let guard = self.displays.read().map_err(|_| PlatformError::Backend {
            backend: "linux-drm-wayland",
            message: "display state lock poisoned".to_owned(),
        })?;
        Ok(guard.clone())
    }

    fn set_hdr_enabled(&self, display_id: &str, enabled: bool) -> CoreResult<()> {
        let mut guard = self.displays.write().map_err(|_| PlatformError::Backend {
            backend: "linux-drm-wayland",
            message: "display state lock poisoned".to_owned(),
        })?;
        let display = guard
            .iter_mut()
            .find(|d| d.id == display_id)
            .ok_or_else(|| PlatformError::NotFound {
                resource: "display",
                id: display_id.to_owned(),
            })?;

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
            backend: "linux-drm-wayland",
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
            backend: "linux-drm-wayland",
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
            backend: "linux-drm-wayland",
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
            backend: "linux-drm-wayland",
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
struct LinuxGpuBackend;

impl GpuBackend for LinuxGpuBackend {
    fn backend_kind(&self) -> GpuBackendKind {
        GpuBackendKind::Nvml
    }

    fn read_telemetry(&self) -> CoreResult<GpuTelemetry> {
        // Real NVML RTX 3060 reading (with automatic fallback) lives in `lottus-control-core`.
        Err(PlatformError::NotImplemented {
            feature: "nvml-telemetry-via-control-core",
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
        Ok(is_pacman_db_locked(Path::new(DEFAULT_PACMAN_DB_ROOT)))
    }

    fn search(&self, query: &str) -> CoreResult<Vec<PackageInfo>> {
        let needle = query.trim().to_ascii_lowercase();
        let installed = self.list_installed()?;
        if needle.is_empty() {
            return Ok(installed);
        }
        Ok(installed
            .into_iter()
            .filter(|pkg| {
                pkg.id.to_ascii_lowercase().contains(&needle)
                    || pkg.name.to_ascii_lowercase().contains(&needle)
                    || pkg.summary.to_ascii_lowercase().contains(&needle)
            })
            .collect())
    }

    fn list_installed(&self) -> CoreResult<Vec<PackageInfo>> {
        let mut out: Vec<PackageInfo> = read_pacman_local_db(Path::new(DEFAULT_PACMAN_DB_ROOT))?
            .into_iter()
            .map(|pkg| pkg.to_package_info())
            .collect();

        if let Ok(output) = Command::new("flatpak")
            .args([
                "list",
                "--app",
                "--columns=application,name,version,description",
            ])
            .output()
            && output.status.success()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                let mut cols = line.split('\t');
                let Some(app_id) = cols.next().map(str::trim).filter(|s| !s.is_empty()) else {
                    continue;
                };
                let name = cols
                    .next()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(app_id);
                let version = cols
                    .next()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("flatpak");
                let summary = cols.next().map(str::trim).unwrap_or_default();

                out.push(PackageInfo {
                    id: app_id.to_owned(),
                    name: name.to_owned(),
                    version: version.to_owned(),
                    source: PackageSource::Flatpak,
                    summary: summary.to_owned(),
                    installed: true,
                });
            }
        }

        Ok(out)
    }

    fn install(&self, package_id: &str, source: PackageSource) -> CoreResult<()> {
        let clean_id = validate_package_id(package_id)?;
        if !matches!(source, PackageSource::Flatpak) && self.is_database_locked()? {
            return Err(PlatformError::DatabaseLocked {
                path: PACMAN_DB_LOCK_PATH.to_owned(),
            });
        }
        run_package_command(source, clean_id, PkgOp::Install)
    }

    fn remove(&self, package_id: &str, source: PackageSource) -> CoreResult<()> {
        let clean_id = validate_package_id(package_id)?;
        if !matches!(source, PackageSource::Flatpak) && self.is_database_locked()? {
            return Err(PlatformError::DatabaseLocked {
                path: PACMAN_DB_LOCK_PATH.to_owned(),
            });
        }
        run_package_command(source, clean_id, PkgOp::Remove)
    }

    fn update(&self, package_id: &str, source: PackageSource) -> CoreResult<()> {
        let clean_id = validate_package_id(package_id)?;
        if !matches!(source, PackageSource::Flatpak) && self.is_database_locked()? {
            return Err(PlatformError::DatabaseLocked {
                path: PACMAN_DB_LOCK_PATH.to_owned(),
            });
        }
        run_package_command(source, clean_id, PkgOp::Update)
    }
}

#[derive(Debug, Clone, Copy)]
enum PkgOp {
    Install,
    Remove,
    Update,
}

fn run_package_command(source: PackageSource, package_id: &str, op: PkgOp) -> CoreResult<()> {
    let is_root = is_effective_root_from_proc(Path::new(DEFAULT_PROCFS_ROOT));
    let (program, args): (&str, Vec<&str>) = match (source, op) {
        (PackageSource::Flatpak, PkgOp::Install) => {
            ("flatpak", vec!["install", "-y", "flathub", package_id])
        }
        (PackageSource::Flatpak, PkgOp::Remove) => ("flatpak", vec!["uninstall", "-y", package_id]),
        (PackageSource::Flatpak, PkgOp::Update) => ("flatpak", vec!["update", "-y", package_id]),
        (PackageSource::Aur, PkgOp::Install) => ("paru", vec!["-S", "--noconfirm", package_id]),
        (PackageSource::Aur, PkgOp::Update) => ("paru", vec!["-Syu", "--noconfirm", package_id]),
        (_, PkgOp::Install) => ("pacman", vec!["-S", "--noconfirm", package_id]),
        (_, PkgOp::Remove) => ("pacman", vec!["-Rns", "--noconfirm", package_id]),
        (_, PkgOp::Update) => ("pacman", vec!["-Syu", "--noconfirm"]),
    };

    let needs_root = program == "pacman" && !is_root;
    let output = if needs_root {
        Command::new("pkexec").arg(program).args(&args).output()
    } else {
        Command::new(program).args(&args).output()
    }
    .map_err(|err| PlatformError::Backend {
        backend: "linux-packages",
        message: format!(
            "failed to invoke `{}`: {err}",
            if needs_root { "pkexec" } else { program }
        ),
    })?;

    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        Err(PlatformError::Backend {
            backend: "linux-packages",
            message: format!("`{program}` exited with {}: {stderr}", output.status),
        })
    }
}

#[derive(Debug)]
struct LinuxSchedulerBackend {
    profile: RwLock<SchedulerProfile>,
}

impl Default for LinuxSchedulerBackend {
    fn default() -> Self {
        Self {
            profile: RwLock::new(SchedulerProfile::Balanced),
        }
    }
}

impl SchedulerBackend for LinuxSchedulerBackend {
    fn backend_kind(&self) -> SchedulerBackendKind {
        SchedulerBackendKind::SchedExt
    }

    fn status(&self) -> CoreResult<SchedulerStatus> {
        let sysfs = read_scheduler_sysfs(
            Path::new(DEFAULT_SYSFS_ROOT),
            Path::new(DEFAULT_PROCFS_ROOT),
        );
        let profile = self
            .profile
            .read()
            .map_or(SchedulerProfile::Balanced, |guard| *guard);

        Ok(SchedulerStatus {
            active_scheduler: sysfs.active_scheduler,
            profile,
            sched_ext_active: sysfs.sched_ext_enabled,
        })
    }

    fn set_profile(&self, profile: SchedulerProfile) -> CoreResult<()> {
        let mut guard = self.profile.write().map_err(|_| PlatformError::Backend {
            backend: "linux-sched-ext",
            message: "scheduler profile lock poisoned".to_owned(),
        })?;
        *guard = profile;
        Ok(())
    }

    fn set_active_scheduler(&self, scheduler: &str) -> CoreResult<()> {
        let target = scheduler.trim().to_ascii_lowercase();
        let scx_present = Path::new(DEFAULT_SYSFS_ROOT)
            .join("kernel")
            .join("sched_ext")
            .exists();

        if !scx_present && target != "bore" {
            return Err(PlatformError::Backend {
                backend: "linux-sched-ext",
                message: format!(
                    "sched_ext não está habilitado neste kernel Linux (impossível ativar `{scheduler}`)"
                ),
            });
        }

        let scxctl_args: Vec<&str> = match target.as_str() {
            "bore" => vec!["stop"],
            "scx_lavd" | "lavd" => vec!["switch", "--sched", "lavd"],
            "scx_rusty" | "rusty" => vec!["switch", "--sched", "rusty"],
            other => {
                let stripped = other.strip_prefix("scx_").unwrap_or(other);
                vec!["switch", "--sched", stripped]
            }
        };

        if let Ok(output) = Command::new("scxctl").args(&scxctl_args).output() {
            if output.status.success() {
                return Ok(());
            }
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            return Err(PlatformError::Backend {
                backend: "linux-sched-ext",
                message: format!("scxctl falhou ({}): {stderr}", output.status),
            });
        }

        // Fallback via `systemctl` for standard Arch `scx` systemd service when `scxctl` is absent.
        let svc_action = if target == "bore" { "stop" } else { "restart" };
        let output = Command::new("systemctl")
            .args([svc_action, "scx.service"])
            .output()
            .map_err(|err| PlatformError::Backend {
                backend: "linux-sched-ext",
                message: format!(
                    "nem `scxctl` nem `systemctl` disponíveis para trocar para `{scheduler}`: {err}"
                ),
            })?;

        if output.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            Err(PlatformError::Backend {
                backend: "linux-sched-ext",
                message: format!("systemctl {svc_action} scx.service falhou: {stderr}"),
            })
        }
    }
}

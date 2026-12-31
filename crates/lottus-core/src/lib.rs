//! # `lottus-core`
//!
//! Cross-platform foundation crate for **`LottusOS` (*Obsidian Lotus*)**.
//!
//! All operating-system-dependent capabilities (`WASAPI` vs `PipeWire`, `Win32` dev mocks
//! vs `Wayland`, `libalpm` + `libflatpak`, `sched_ext`, and `NVML` telemetry) live behind
//! traits isolated via `#[cfg(target_os = "windows")]` and `#[cfg(target_os = "linux")]`.

#![forbid(unsafe_code)]

pub mod error;
pub mod gaming_pro;
pub mod gpu_unlock;
pub mod identity;
pub mod linux_probes;
pub mod paths;
pub mod platform;
pub mod traits;

pub use error::{CoreResult, PlatformError};
pub use gaming_pro::{
    GamingProMode, GamingProProbePaths, GamingProStatus, GpuVendor, ZramStatus,
    apply_host_gaming_pro_mode, default_mode_state_path, parse_sysctl_swappiness,
    parse_zram_comp_algorithm, parse_zram_generator_conf, probe_gaming_pro_with_paths,
    probe_host_gaming_pro, read_persisted_gaming_mode, simulated_gaming_pro_status,
    write_persisted_gaming_mode,
};
pub use gpu_unlock::{
    AtomicFileOp, DEFAULT_BLACKLIST_CONF, DEFAULT_MODULES_LOAD_CONF, DkmsStatus,
    GPU_UNLOCK_BACKUP_REL, GPU_UNLOCK_BLACKLIST_REL, GPU_UNLOCK_MODULES_LOAD_REL, GpuUnlockAction,
    GpuUnlockConfigState, GpuUnlockPreflight, GpuUnlockState, GpuUnlockTransactionReport,
    SecureBootState, execute_gpu_unlock_transaction_in_root, probe_gpu_unlock_from_root,
    probe_host_gpu_unlock,
};
pub use identity::{
    CoreThemePalette, FRAME_BUDGET_165HZ, FrameBudget, OS_CODENAME, OS_NAME, OS_RELEASE_TITLE,
    OS_VERSION, RgbaColor, TARGET_REFRESH_RATE_HZ, ThemeMode, palette,
};
pub use linux_probes::{
    DEFAULT_PACMAN_DB_ROOT, DEFAULT_PROCFS_ROOT, DEFAULT_SYSFS_ROOT, DoctorCheck, DoctorReport,
    DoctorSeverity, DrmConnectorMode, GPU_UNLOCK_PHASE7_NOTICE, KernelInfo, KernelPreemptMode,
    PacmanLocalPackage, SchedSysfsSnapshot, is_effective_root_from_proc, is_pacman_db_locked,
    parse_drm_mode_line, parse_pacman_desc, probe_first_boot_pillars_from_root,
    probe_host_doctor_base, probe_host_kernel_info, probe_kernel_info_from_root, read_drm_displays,
    read_pacman_local_db, read_scheduler_sysfs, validate_package_id,
};
pub use paths::LottusPaths;
pub use platform::{ActivePlatform, active_platform, active_platform_boxed};
pub use traits::{
    AudioBackend, AudioBackendKind, AudioDevice, ColorSpace, DisplayBackend, DisplayBackendKind,
    DisplayInfo, GpuBackend, GpuBackendKind, GpuTelemetry, HdrStatus, MediaPlaybackState,
    PackageBackend, PackageBackendKind, PackageInfo, PackageSource, PlatformContext, PlatformKind,
    SchedulerBackend, SchedulerBackendKind, SchedulerProfile, SchedulerStatus, SyncFeatures,
};

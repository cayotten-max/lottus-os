//! # `lottus-core`
//!
//! Cross-platform foundation crate for **`LottusOS` (*Obsidian Lotus*)**.
//!
//! All operating-system-dependent capabilities (`WASAPI` vs `PipeWire`, `Win32` dev mocks
//! vs `Wayland`, `libalpm` + `libflatpak`, `sched_ext`, and `NVML` telemetry) live behind
//! traits isolated via `#[cfg(target_os = "windows")]` and `#[cfg(target_os = "linux")]`.

#![forbid(unsafe_code)]

pub mod app_harmonizer;
pub mod appbox;
pub mod error;
pub mod gaming_pro;
pub mod identity;
pub mod linux_probes;
pub mod paths;
pub mod platform;
pub mod theme_mode;
pub mod traits;

pub use app_harmonizer::{
    AppAppearanceMode, AppKind, AppScaleFactor, AppToolkit, CuratedAppRecommendation,
    HARMONIZER_MANAGED_MARKER, HarmonizedAppEntry, HarmonizerMutationReport, HarmonizerPaths,
    HarmonizerProfile, RenderBackend, apply_app_profile, apply_host_app_profile,
    build_flatpak_override_content, curated_recommendations, get_app_status, get_host_app_status,
    list_host_installed_apps, list_installed_apps, reset_app_profile, reset_host_app_profile,
    rewrite_desktop_content, rewrite_exec_line,
};
pub use appbox::{
    APPBOX_DESKTOP_PREFIX, APPBOX_MANAGED_MARKER, AppBoxEntry, AppBoxInstallOptions,
    AppBoxMutationReport, AppBoxPaths, AppImageFormat, AppImageInspection,
    build_appbox_desktop_entry, inspect_appimage, inspect_host_appimage, install_appimage,
    install_host_appimage, launch_host_appimage, launch_installed_appimage,
    list_host_installed_appimages, list_installed_appimages, probe_elf_appimage, remove_appimage,
    remove_host_appimage, sanitize_appimage_slug,
};
pub use error::{CoreResult, PlatformError};
pub use gaming_pro::{
    CpuMicroarchTier, DEFAULT_NVIDIA_SHADER_CACHE_BYTES, GamingProMode, GamingProProbePaths,
    GamingProStatus, GpuVendor, HardwareTuningStatus, StorageIoClass, SystemFormFactor, ZramStatus,
    apply_host_gaming_pro_mode, default_mode_state_path, detect_cpu_microarch_tier,
    parse_key_value_env, parse_nvidia_shader_cache_gb, parse_sysctl_swappiness,
    parse_zram_comp_algorithm, parse_zram_generator_conf, probe_gaming_pro_with_paths,
    probe_host_gaming_pro, read_persisted_gaming_mode, simulated_gaming_pro_status,
    write_persisted_gaming_mode,
};
pub use identity::{
    CoreThemePalette, FRAME_BUDGET_165HZ, FrameBudget, OS_CODENAME, OS_NAME, OS_RELEASE_TITLE,
    OS_VERSION, RgbaColor, TARGET_REFRESH_RATE_HZ, ThemeMode, palette,
};
pub use linux_probes::{
    DEFAULT_PACMAN_DB_ROOT, DEFAULT_PROCFS_ROOT, DEFAULT_SYSFS_ROOT, DoctorCheck, DoctorReport,
    DoctorSeverity, DrmConnectorMode, KernelInfo, KernelPreemptMode, PacmanLocalPackage,
    SchedSysfsSnapshot, is_effective_root_from_proc, is_pacman_db_locked, parse_drm_mode_line,
    parse_pacman_desc, probe_first_boot_pillars_from_root, probe_host_doctor_base,
    probe_host_kernel_info, probe_kernel_info_from_root, read_drm_displays, read_pacman_local_db,
    read_scheduler_sysfs, validate_package_id,
};
pub use paths::LottusPaths;
pub use platform::{ActivePlatform, active_platform, active_platform_boxed};
pub use theme_mode::{
    LIQUID_GLASS_THEME_NAME, OBSIDIAN_SOLID_THEME_NAME, VisualThemeMode, VisualThemePaths,
    VisualThemeStatus, apply_host_visual_theme, apply_visual_theme, probe_host_visual_theme,
    probe_visual_theme, read_ini_value, upsert_ini_value,
};
pub use traits::{
    AudioBackend, AudioBackendKind, AudioDevice, ColorSpace, DisplayBackend, DisplayBackendKind,
    DisplayInfo, GpuBackend, GpuBackendKind, GpuTelemetry, HdrStatus, MediaPlaybackState,
    PackageBackend, PackageBackendKind, PackageInfo, PackageSource, PlatformContext, PlatformKind,
    SchedulerBackend, SchedulerBackendKind, SchedulerProfile, SchedulerStatus, SyncFeatures,
};

//! Integration tests validating the multiplatform `lottus-core` contract.

use lottus_core::{
    FRAME_BUDGET_165HZ, FrameBudget, GpuTelemetry, OS_CODENAME, OS_NAME, PlatformContext,
    PlatformKind, TARGET_REFRESH_RATE_HZ, active_platform, active_platform_boxed,
};

fn assert_send_sync<T: Send + Sync + ?Sized>() {}

#[test]
fn platform_context_is_object_safe_and_thread_safe() {
    assert_send_sync::<dyn PlatformContext>();
    let ctx = active_platform_boxed().expect("active platform should initialize");

    #[cfg(target_os = "windows")]
    assert_eq!(ctx.platform_kind(), PlatformKind::WindowsDev);

    #[cfg(target_os = "linux")]
    assert_eq!(ctx.platform_kind(), PlatformKind::LinuxProduction);

    assert_ne!(ctx.paths().ipc_endpoint, "");
}

#[test]
fn identity_and_165hz_constants_are_consistent() {
    assert_eq!(OS_NAME, "LottusOS");
    assert_eq!(OS_CODENAME, "Obsidian Lotus");
    assert_eq!(TARGET_REFRESH_RATE_HZ, 165);
    assert_eq!(FrameBudget::target_165hz().budget(), FRAME_BUDGET_165HZ);
}

#[test]
fn gpu_telemetry_vram_percentage_handles_edge_cases() {
    let sample = GpuTelemetry {
        name: "NVIDIA GeForce RTX 3060".to_owned(),
        temperature_celsius: 50,
        utilization_percent: 40,
        vram_used_mib: 6_144,
        vram_total_mib: 12_288,
        graphics_clock_mhz: 1_800,
        memory_clock_mhz: 7_500,
        power_draw_mw: Some(115_000),
        fan_speed_percent: Some(48),
    };
    assert_eq!(sample.vram_usage_percent(), 50);
    assert_eq!(sample.power_draw_watts(), Some(115.0));

    let zero_total = GpuTelemetry {
        vram_total_mib: 0,
        ..sample
    };
    assert_eq!(zero_total.vram_usage_percent(), 0);
}

#[cfg(target_os = "windows")]
#[test]
fn windows_dev_backends_satisfy_full_contract() {
    use lottus_core::{
        AudioBackendKind, ColorSpace, DisplayBackendKind, GpuBackendKind, HdrStatus,
        PackageBackendKind, PlatformError, SchedulerBackendKind, SchedulerProfile,
    };

    let platform = active_platform().expect("Windows platform must initialize");
    assert_eq!(platform.platform_kind(), PlatformKind::WindowsDev);

    // Audio
    assert_eq!(platform.audio().backend_kind(), AudioBackendKind::Wasapi);
    let default_audio = platform
        .audio()
        .default_output_device()
        .expect("audio query should succeed")
        .expect("default mock output device must exist");
    assert!(default_audio.is_default);
    assert_eq!(default_audio.sample_rate_hz, 48_000);

    // Displays & HDR toggle
    assert_eq!(
        platform.display().backend_kind(),
        DisplayBackendKind::Win32Mock
    );
    let displays = platform
        .display()
        .list_displays()
        .expect("display query should succeed");
    assert_eq!(displays.len(), 2);
    assert_eq!(displays[0].refresh_rate_hz, 165);

    platform
        .display()
        .set_hdr_enabled("DP-1", true)
        .expect("enabling HDR on DP-1 should succeed");
    let updated = platform
        .display()
        .list_displays()
        .expect("display query after HDR toggle should succeed");
    assert!(matches!(updated[0].hdr, HdrStatus::Enabled { .. }));
    assert_eq!(updated[0].color_space, ColorSpace::Bt2020Pq);

    let missing_err = platform
        .display()
        .set_hdr_enabled("NON-EXISTENT", true)
        .expect_err("unknown display id must return NotFound");
    assert!(matches!(
        missing_err,
        PlatformError::NotFound {
            resource: "display",
            ..
        }
    ));

    // GPU telemetry mock
    assert_eq!(platform.gpu().backend_kind(), GpuBackendKind::NvmlMock);
    let gpu = platform
        .gpu()
        .read_telemetry()
        .expect("GPU telemetry mock should succeed");
    assert_eq!(gpu.vram_total_mib, 12_288);
    assert_eq!(gpu.vram_usage_percent(), 12);

    // Packages mock
    assert_eq!(
        platform.packages().backend_kind(),
        PackageBackendKind::MockWindows
    );
    assert!(
        !platform
            .packages()
            .is_database_locked()
            .expect("lock check should succeed")
    );
    let proton_hits = platform
        .packages()
        .search("proton")
        .expect("package search should succeed");
    assert_eq!(proton_hits.len(), 1);
    assert_eq!(proton_hits[0].id, "proton-cachyos");

    let installed = platform
        .packages()
        .list_installed()
        .expect("installed query should succeed");
    assert!(installed.iter().any(|pkg| pkg.id == "lottus-core"));

    // Scheduler mock
    assert_eq!(
        platform.scheduler().backend_kind(),
        SchedulerBackendKind::MockWindows
    );
    let initial_sched = platform
        .scheduler()
        .status()
        .expect("scheduler status should succeed");
    assert_eq!(initial_sched.profile, SchedulerProfile::Balanced);
    assert!(!initial_sched.sched_ext_active);

    platform
        .scheduler()
        .set_profile(SchedulerProfile::GamingLowLatency)
        .expect("switching scheduler profile should succeed");
    let updated_sched = platform
        .scheduler()
        .status()
        .expect("scheduler status after update should succeed");
    assert_eq!(updated_sched.profile, SchedulerProfile::GamingLowLatency);
}

#[cfg(target_os = "linux")]
#[test]
fn linux_backends_expose_expected_kinds_and_real_headless_probes() {
    use lottus_core::{
        AudioBackendKind, DisplayBackendKind, GpuBackendKind, PackageBackendKind,
        SchedulerBackendKind,
    };

    let platform = active_platform().expect("Linux platform must initialize");
    assert_eq!(platform.platform_kind(), PlatformKind::LinuxProduction);
    assert_eq!(platform.audio().backend_kind(), AudioBackendKind::PipeWire);
    assert_eq!(
        platform.display().backend_kind(),
        DisplayBackendKind::Wayland
    );
    assert_eq!(platform.gpu().backend_kind(), GpuBackendKind::Nvml);
    assert_eq!(
        platform.packages().backend_kind(),
        PackageBackendKind::AlpmAndFlatpak
    );
    assert_eq!(
        platform.scheduler().backend_kind(),
        SchedulerBackendKind::SchedExt
    );

    // Stage 4.2 real probes must succeed cleanly even in headless Arch Linux CI containers.
    let _audio = platform
        .audio()
        .list_output_devices()
        .expect("Linux audio probe must not error");
    let _displays = platform
        .display()
        .list_displays()
        .expect("Linux DRM display probe must not error");
    let _pkgs = platform
        .packages()
        .list_installed()
        .expect("Linux pacman local DB read must succeed");
    let sched = platform
        .scheduler()
        .status()
        .expect("Linux sysfs/procfs scheduler status must succeed");
    assert_ne!(sched.active_scheduler, "");
}

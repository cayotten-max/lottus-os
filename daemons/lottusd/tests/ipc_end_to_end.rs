//! End-to-end deterministic offline integration tests exercising `lottusd` over real local IPC
//! (`Named Pipe` on Windows / `Unix Socket` on Linux) with unique per-test endpoints.

#![forbid(unsafe_code)]

use lottus_core::HdrStatus;
use lottus_ipc::{
    DisplayProfileArg, IPC_PROTOCOL_VERSION, IpcClient, IpcRequest, IpcResponse,
    SchedulerChoiceArg, unique_test_endpoint,
};
use lottusd::{DaemonConfig, start_daemon};

async fn assert_ping(client: &IpcClient, expected_endpoint: &str) {
    match client.send(IpcRequest::Ping).await.expect("ping must work") {
        IpcResponse::Pong {
            protocol_version,
            endpoint,
            version,
            ..
        } => {
            assert_eq!(protocol_version, IPC_PROTOCOL_VERSION);
            assert_eq!(endpoint, expected_endpoint);
            assert_eq!(version, "1.0.0");
        }
        other => panic!("unexpected ping response: {other:?}"),
    }
}

#[tokio::test]
async fn end_to_end_ipc_daemon_handles_status_gpu_display_scheduler_fps_and_stop() {
    let endpoint = unique_test_endpoint("e2e-hardware");
    let daemon = start_daemon(&DaemonConfig::for_test(&endpoint)).expect("daemon must start");
    let client = IpcClient::new(daemon.endpoint());

    // 1. Ping
    assert_ping(&client, &endpoint).await;

    // 2. System Status & GPU Telemetry
    match client
        .send(IpcRequest::SystemStatus)
        .await
        .expect("system status must work")
    {
        IpcResponse::Status(s) => {
            assert_eq!(s.os_name, "LottusOS");
            assert_eq!(s.version, "1.0.0");
            assert!(s.codename.contains("Obsidian"));
            assert!(s.in_memory_db);
            assert_eq!(s.gpu_source, "Modo Simulado");
            assert_eq!(s.vram_total_mib, 12_288);
            assert!(s.ram_total_mib > 0);
            assert_ne!(s.kernel_summary, "");
        }
        other => panic!("unexpected status response: {other:?}"),
    }

    match client
        .send(IpcRequest::GpuTelemetry)
        .await
        .expect("gpu telemetry must work")
    {
        IpcResponse::Gpu(g) => {
            assert_eq!(g.telemetry.vram_total_mib, 12_288);
            assert!(!g.is_real_nvml);
        }
        other => panic!("unexpected gpu response: {other:?}"),
    }

    // 3. Display profiles (4k-hdr -> competitive)
    match client
        .send(IpcRequest::DisplaySetProfile {
            profile: DisplayProfileArg::FourKHdr,
        })
        .await
        .expect("set 4k-hdr profile")
    {
        IpcResponse::Displays(d) => {
            assert_eq!(d.displays.len(), 2);
            assert!(matches!(d.displays[0].hdr, HdrStatus::Enabled { .. }));
        }
        other => panic!("unexpected display response: {other:?}"),
    }

    match client
        .send(IpcRequest::DisplaySetProfile {
            profile: DisplayProfileArg::Competitive,
        })
        .await
        .expect("set competitive profile")
    {
        IpcResponse::Displays(d) => {
            assert!(matches!(d.displays[0].hdr, HdrStatus::SupportedDisabled));
            assert_eq!(d.displays[0].refresh_rate_hz, 165);
        }
        other => panic!("unexpected display response: {other:?}"),
    }

    // 4. Scheduler switch (scx-rusty -> bore) & LottusFPS overlay status
    match client
        .send(IpcRequest::SchedulerSet {
            engine: SchedulerChoiceArg::ScxRusty,
        })
        .await
        .expect("set scx-rusty")
    {
        IpcResponse::Scheduler(s) => assert_eq!(s.status.active_scheduler, "scx_rusty"),
        other => panic!("unexpected scheduler response: {other:?}"),
    }

    match client
        .send(IpcRequest::SchedulerSet {
            engine: SchedulerChoiceArg::Bore,
        })
        .await
        .expect("set bore")
    {
        IpcResponse::Scheduler(s) => assert_eq!(s.status.active_scheduler, "BORE"),
        other => panic!("unexpected scheduler response: {other:?}"),
    }

    match client
        .send(IpcRequest::FpsOverlayStatus)
        .await
        .expect("fps overlay status")
    {
        IpcResponse::FpsOverlay(f) => {
            assert!(f.shell_env_prefix.contains("LOTTUS_FPS_OVERLAY=1"));
        }
        other => panic!("unexpected fps response: {other:?}"),
    }

    // 5. Graceful IPC shutdown (`lottus daemon stop`)
    let stop = client.send(IpcRequest::DaemonStop).await.expect("stop");
    assert!(matches!(stop, IpcResponse::ShuttingDown { .. }));
    daemon.wait().await.expect("clean daemon shutdown");
}

#[tokio::test]
async fn end_to_end_ipc_daemon_handles_packages_and_game_plans_in_parallel() {
    let endpoint = unique_test_endpoint("e2e-store-games");
    let daemon = start_daemon(&DaemonConfig::for_test(&endpoint)).expect("daemon must start");
    let client = IpcClient::new(daemon.endpoint());

    // 1. Package search, install, list installed, remove
    match client
        .send(IpcRequest::PkgSearch {
            query: "blender".to_owned(),
        })
        .await
        .expect("pkg search")
    {
        IpcResponse::Packages { items, .. } => {
            assert!(
                items.iter().any(
                    |p| p.canonical_key.contains("blender") || p.package_id.contains("blender")
                )
            );
        }
        other => panic!("unexpected pkg search response: {other:?}"),
    }

    match client
        .send(IpcRequest::PkgInstall {
            id: "blender".to_owned(),
        })
        .await
        .expect("pkg install blender")
    {
        IpcResponse::PackageAction(r) => {
            assert!(r.installed);
            assert_eq!(r.action, "install");
        }
        other => panic!("unexpected pkg install response: {other:?}"),
    }

    match client
        .send(IpcRequest::PkgListInstalled)
        .await
        .expect("pkg list")
    {
        IpcResponse::Packages { items, .. } => {
            assert!(items.iter().any(|p| p.canonical_key == "blender"));
        }
        other => panic!("unexpected pkg list response: {other:?}"),
    }

    match client
        .send(IpcRequest::PkgRemove {
            id: "blender".to_owned(),
        })
        .await
        .expect("pkg remove blender")
    {
        IpcResponse::PackageAction(r) => {
            assert!(!r.installed);
            assert_eq!(r.action, "remove");
        }
        other => panic!("unexpected pkg remove response: {other:?}"),
    }

    // 2. Games list & umu-launcher plan with Modo Seguro Online enforcement
    let safe_game_id = match client.send(IpcRequest::GameList).await.expect("game list") {
        IpcResponse::Games { items } => {
            assert!(items.len() >= 2);
            items
                .iter()
                .find(|g| g.online_safe_mode)
                .map(|g| g.id.clone())
                .expect("demo library must include at least one Online Safe Mode game")
        }
        other => panic!("unexpected games response: {other:?}"),
    };

    match client
        .send(IpcRequest::GamePlan { id: safe_game_id })
        .await
        .expect("game plan")
    {
        IpcResponse::GamePlan(p) => {
            assert!(p.online_safe_mode);
            assert!(
                p.env
                    .iter()
                    .all(|(k, _)| k != "OPTISCALER_ENABLE" && k != "LSFG_PROCESS")
            );
            assert_ne!(p.shell_preview, "");
        }
        other => panic!("unexpected game plan response: {other:?}"),
    }

    // 3. Clean IPC shutdown
    let stop = client.send(IpcRequest::DaemonStop).await.expect("stop");
    assert!(matches!(stop, IpcResponse::ShuttingDown { .. }));
    daemon.wait().await.expect("clean daemon shutdown");
}

#[tokio::test]
async fn end_to_end_ipc_daemon_handles_gaming_stack_and_dry_run_launch() {
    let endpoint = unique_test_endpoint("e2e-gaming-stack");
    let daemon = start_daemon(&DaemonConfig::for_test(&endpoint)).expect("daemon must start");
    let client = IpcClient::new(daemon.endpoint());

    match client
        .send(IpcRequest::GameStack)
        .await
        .expect("game stack diagnostic")
    {
        IpcResponse::GameStack(stack) => {
            assert!(stack.components.iter().any(|c| c.id == "umu-run"));
            assert!(stack.components.iter().any(|c| c.id == "proton-cachyos"));
            assert!(stack.components.iter().any(|c| c.id == "ge-proton"));
            assert!(stack.components.iter().any(|c| c.id == "ntsync"));
            assert!(stack.components.iter().any(|c| c.id == "lsfg-vk"));
            assert!(stack.components.iter().any(|c| c.id == "optiscaler"));
            assert_ne!(stack.summary, "");
        }
        other => panic!("unexpected game stack response: {other:?}"),
    }

    let safe_game_id = match client.send(IpcRequest::GameList).await.expect("game list") {
        IpcResponse::Games { items } => items
            .iter()
            .find(|g| g.online_safe_mode)
            .map(|g| g.id.clone())
            .expect("demo library must include an Online Safe Mode game"),
        other => panic!("unexpected games response: {other:?}"),
    };

    match client
        .send(IpcRequest::GameLaunch {
            id: safe_game_id,
            dry_run: true,
        })
        .await
        .expect("game launch dry-run")
    {
        IpcResponse::GameLaunch(res) => {
            assert_eq!(res.mode, "dry-run");
            assert!(!res.process_spawned);
            assert!(res.pid.is_none());
            assert!(res.online_safe_mode);
            assert!(res.removed_env_keys.iter().any(|k| k == "LD_PRELOAD"));
            assert!(
                res.removed_env_keys
                    .iter()
                    .any(|k| k == "OPTISCALER_ENABLE")
            );
            assert_ne!(res.log_lines, Vec::<String>::new());
        }
        other => panic!("unexpected game launch response: {other:?}"),
    }

    let stop = client.send(IpcRequest::DaemonStop).await.expect("stop");
    assert!(matches!(stop, IpcResponse::ShuttingDown { .. }));
    daemon.wait().await.expect("clean daemon shutdown");
}

#[tokio::test]
async fn end_to_end_ipc_daemon_handles_kernel_shell_and_doctor() {
    let endpoint = unique_test_endpoint("e2e-kernel-shell-doctor");
    let daemon = start_daemon(&DaemonConfig::for_test(&endpoint)).expect("daemon must start");
    let client = IpcClient::new(daemon.endpoint());

    match client
        .send(IpcRequest::KernelInfo)
        .await
        .expect("kernel info")
    {
        IpcResponse::Kernel(k) => {
            assert_ne!(k.info.os_release, "");
            assert_ne!(k.summary, "");
        }
        other => panic!("unexpected kernel response: {other:?}"),
    }

    match client
        .send(IpcRequest::ShellStatus)
        .await
        .expect("shell status")
    {
        IpcResponse::ShellStatus(s) => {
            assert!(s.displays.len() >= 2);
            assert_ne!(s.target_compositor, "");
            assert_ne!(s.hdr_profile_label, "");
            assert!(
                s.wayland_env
                    .iter()
                    .any(|(k, v)| k == "ENABLE_HDR_WSI" && v == "1")
            );
            assert!(
                s.wayland_env
                    .iter()
                    .any(|(k, v)| k == "GBM_BACKEND" && v == "nvidia-drm")
            );
        }
        other => panic!("unexpected shell status response: {other:?}"),
    }

    match client
        .send(IpcRequest::Doctor)
        .await
        .expect("lottus doctor")
    {
        IpcResponse::Doctor(doc) => {
            assert_eq!(doc.checks.len(), 6);
            assert!(
                doc.checks.iter().any(
                    |c| c.id == "daemon_ipc" && c.severity == lottus_core::DoctorSeverity::Pass
                )
            );
        }
        other => panic!("unexpected doctor response: {other:?}"),
    }

    let stop = client.send(IpcRequest::DaemonStop).await.expect("stop");
    assert!(matches!(stop, IpcResponse::ShuttingDown { .. }));
    daemon.wait().await.expect("clean daemon shutdown");
}

#[tokio::test]
async fn end_to_end_ipc_daemon_handles_ai_hub_status_bench_and_history() {
    let endpoint = unique_test_endpoint("e2e-ai-hub");
    let daemon = start_daemon(&DaemonConfig::for_test(&endpoint)).expect("daemon must start");
    let client = IpcClient::new(daemon.endpoint());

    // 1. `lottus ai status` reports runtimes and 12 GB VRAM budget
    match client
        .send(IpcRequest::AiStatus)
        .await
        .expect("lottus ai status")
    {
        IpcResponse::AiStatus(st) => {
            assert_eq!(st.execution_profile, "Balanced");
            assert_eq!(st.runtimes.len(), 3);
            assert_eq!(st.vram_budget.total_mib, 12_288);
            assert!(st.vram_budget.recommendations.len() >= 3);
            assert_eq!(st.history_count, 0);
        }
        other => panic!("unexpected ai status response: {other:?}"),
    }

    // 2. Run first quick benchmark
    match client
        .send(IpcRequest::AiBench { quick: true })
        .await
        .expect("baseline quick bench")
    {
        IpcResponse::AiBench(b) => {
            assert_eq!(b.result.cohort_label, "Baseline");
            assert!(b.result.measured_gflops > 0.0);
            assert_eq!(b.history_count, 1);
            assert!(b.ab_comparison.is_none());
        }
        other => panic!("unexpected baseline ai bench response: {other:?}"),
    }

    // 3. Run second quick benchmark -> history delta computed
    match client
        .send(IpcRequest::AiBench { quick: true })
        .await
        .expect("second quick bench")
    {
        IpcResponse::AiBench(b) => {
            assert_eq!(b.history_count, 2);
            assert!(b.ab_comparison.is_some());
        }
        other => panic!("unexpected second ai bench response: {other:?}"),
    }

    // 4. `lottus ai history` returns both entries newest-first with delta summary
    match client
        .send(IpcRequest::AiHistory)
        .await
        .expect("lottus ai history")
    {
        IpcResponse::AiHistory(h) => {
            assert_eq!(h.entries.len(), 2);
            assert!(h.ab_comparison.is_some());
        }
        other => panic!("unexpected ai history response: {other:?}"),
    }

    let stop = client.send(IpcRequest::DaemonStop).await.expect("stop");
    assert!(matches!(stop, IpcResponse::ShuttingDown { .. }));
    daemon.wait().await.expect("clean daemon shutdown");
}

#[tokio::test]
async fn ipc_end_to_end_gaming_pro_status_and_mode_switching() {
    let endpoint = unique_test_endpoint("gaming-pro");
    let daemon = start_daemon(&DaemonConfig::for_test(&endpoint)).expect("start test daemon");
    let client = IpcClient::new(&endpoint);

    match client
        .send(IpcRequest::GamingProStatus)
        .await
        .expect("gaming pro status")
    {
        IpcResponse::GamingPro(st) => {
            assert_eq!(st.mode, lottus_core::GamingProMode::Auto);
            assert_eq!(st.zram.algorithm, "lz4");
            assert!(!st.ananicy_conflict_detected);
            assert_eq!(st.launch_command, "lottus-game-run %command%");
        }
        other => panic!("unexpected gaming pro status response: {other:?}"),
    }

    match client
        .send(IpcRequest::GamingProSetMode {
            mode: lottus_ipc::GamingModeArg::Gaming,
        })
        .await
        .expect("gaming pro mode gaming")
    {
        IpcResponse::GamingPro(st) => {
            assert_eq!(st.mode, lottus_core::GamingProMode::Gaming);
            assert_eq!(st.power_profile, "performance");
        }
        other => panic!("unexpected gaming pro mode response: {other:?}"),
    }

    match client
        .send(IpcRequest::GamingProSetMode {
            mode: lottus_ipc::GamingModeArg::Balanced,
        })
        .await
        .expect("gaming pro mode balanced")
    {
        IpcResponse::GamingPro(st) => {
            assert_eq!(st.mode, lottus_core::GamingProMode::Balanced);
            assert_eq!(st.power_profile, "balanced");
        }
        other => panic!("unexpected gaming pro balanced response: {other:?}"),
    }

    let stop = client.send(IpcRequest::DaemonStop).await.expect("stop");
    assert!(matches!(stop, IpcResponse::ShuttingDown { .. }));
    daemon.wait().await.expect("clean daemon shutdown");
}

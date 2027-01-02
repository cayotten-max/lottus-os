//! Request dispatcher connecting `lottus-ipc` operations to real `LottusOS` workspace engines.

use std::path::PathBuf;
use std::sync::Arc;

use lottus_control_core::{
    AbComparison, BenchmarkRunOptions, DisplayPreset, Fp16BenchmarkResult, GpuTelemetrySource,
    LocalAiRuntimeStatus, SchedulerEngine, VramBudgetReport, compute_ab_comparison,
    compute_vram_budget, probe_host_ai_runtimes_async, profile_label, run_fp16_benchmark_async,
};
use lottus_core::{
    AppBoxInstallOptions, DoctorSeverity, GamingProMode, HarmonizerProfile, OS_CODENAME, OS_NAME,
    VisualThemeMode, apply_host_app_profile, apply_host_gaming_pro_mode, apply_host_visual_theme,
    get_host_app_status, inspect_host_appimage, install_host_appimage,
    list_host_installed_appimages, list_host_installed_apps, probe_host_doctor_base,
    probe_host_gaming_pro, probe_host_kernel_info, probe_host_visual_theme, remove_host_appimage,
    reset_host_app_profile, simulated_gaming_pro_status,
};
use lottus_fps_core::build_overlay_env_plan;
use lottus_games_core::{
    GameEntry, LaunchMode, build_launch_plan_with_stack, default_game_launcher, launch_game_async,
    probe_gaming_stack,
};
use lottus_ipc::{
    AiAbComparisonSnapshot, AiBenchEntrySnapshot, AiBenchSnapshot, AiHistorySnapshot,
    AiRuntimeSnapshot, AiStatusSnapshot, AiVramBudgetSnapshot, AiVramModelTierSnapshot,
    DaemonStatus, DisplayProfileArg, DisplaySnapshot, FpsOverlaySnapshot, GameLaunchPlanSnapshot,
    GameLaunchResultSnapshot, GameStackComponentSnapshot, GameStackSnapshot, GameSummary,
    GamingModeArg, GpuSnapshot, IPC_PROTOCOL_VERSION, IpcErrorPayload, IpcRequest, IpcResponse,
    KernelSnapshot, PackageActionReport, PackageSummary, ProtonRuntimeSnapshot, SchedulerChoiceArg,
    SchedulerSnapshot, ShellStatusSnapshot,
};
use lottus_shell_core::{build_wayland_session_plan, probe_host_wayland_session};
use lottus_store_core::{PackageAction, UnifiedApp};

use crate::DaemonState;

/// Dispatches one versioned [`IpcRequest`] against the active [`DaemonState`].
pub(crate) async fn dispatch(state: Arc<DaemonState>, request: IpcRequest) -> IpcResponse {
    match request {
        IpcRequest::Ping => IpcResponse::Pong {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            protocol_version: IPC_PROTOCOL_VERSION,
            uptime_secs: state.uptime_secs(),
            endpoint: state.endpoint.clone(),
        },
        IpcRequest::DaemonStop => IpcResponse::ShuttingDown {
            message: "lottusd encerrando com segurança via IPC.".to_owned(),
        },
        IpcRequest::SystemStatus => handle_system_status(&state).await,
        IpcRequest::GpuTelemetry => handle_gpu_telemetry(&state).await,
        IpcRequest::DisplayList => handle_display_list(&state).await,
        IpcRequest::DisplaySetProfile { profile } => handle_display_profile(&state, profile).await,
        IpcRequest::SchedulerStatus => handle_scheduler_status(&state).await,
        IpcRequest::SchedulerSet { engine } => handle_scheduler_set(&state, engine).await,
        IpcRequest::PkgSearch { query } => handle_pkg_search(&state, query).await,
        IpcRequest::PkgListInstalled => handle_pkg_list_installed(&state).await,
        IpcRequest::PkgInstall { id } => {
            handle_pkg_action(&state, &id, PackageAction::Install).await
        }
        IpcRequest::PkgRemove { id } => handle_pkg_action(&state, &id, PackageAction::Remove).await,
        IpcRequest::GameList => handle_game_list(&state).await,
        IpcRequest::GamePlan { id } => handle_game_plan(&state, &id).await,
        IpcRequest::GameStack => handle_game_stack().await,
        IpcRequest::GameLaunch { id, dry_run } => handle_game_launch(&state, &id, dry_run).await,
        IpcRequest::FpsOverlayStatus => handle_fps_overlay_status(&state),
        IpcRequest::KernelInfo => handle_kernel_info().await,
        IpcRequest::ShellStatus => handle_shell_status(&state).await,
        IpcRequest::Doctor => handle_doctor(&state).await,
        IpcRequest::AiStatus => handle_ai_status(&state).await,
        IpcRequest::AiBench { quick } => handle_ai_bench(&state, quick).await,
        IpcRequest::AiHistory => handle_ai_history(&state).await,
        IpcRequest::GamingProStatus => handle_gaming_pro_status(&state).await,
        IpcRequest::GamingProSetMode { mode } => handle_gaming_pro_set_mode(&state, mode).await,
        IpcRequest::HarmonizeList => handle_harmonize_list().await,
        IpcRequest::HarmonizeStatus { app } => handle_harmonize_status(app).await,
        IpcRequest::HarmonizeApply { app, profile } => handle_harmonize_apply(app, profile).await,
        IpcRequest::HarmonizeReset { app } => handle_harmonize_reset(app).await,
        IpcRequest::AppBoxList => handle_appbox_list().await,
        IpcRequest::AppBoxInspect { file } => handle_appbox_inspect(file).await,
        IpcRequest::AppBoxInstall { file, options } => handle_appbox_install(file, options).await,
        IpcRequest::AppBoxRemove { id } => handle_appbox_remove(id).await,
        IpcRequest::ThemeStatus => handle_theme_status().await,
        IpcRequest::ThemeSet { mode } => handle_theme_set(mode).await,
    }
}

fn err_response(code: &str, message: impl Into<String>) -> IpcResponse {
    IpcResponse::Error(IpcErrorPayload {
        code: code.to_owned(),
        message: message.into(),
    })
}

async fn handle_system_status(state: &DaemonState) -> IpcResponse {
    let sample = match state.telemetry.sample_async().await {
        Ok(s) => s,
        Err(err) => return err_response("telemetry_error", err.to_string()),
    };

    let (active_scheduler, scheduler_profile) = {
        let sched = state.scheduler.lock().await;
        match sched.status() {
            Ok(st) => (st.active_scheduler, profile_label(st.profile).to_owned()),
            Err(_) => ("scx_lavd".to_owned(), "Equilibrado".to_owned()),
        }
    };

    let kernel_summary = tokio::task::spawn_blocking(probe_host_kernel_info)
        .await
        .map_or_else(|_| "Indisponível".to_owned(), |info| info.summary_line());

    IpcResponse::Status(DaemonStatus {
        os_name: OS_NAME.to_owned(),
        codename: OS_CODENAME.to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
        protocol_version: IPC_PROTOCOL_VERSION,
        platform_os: std::env::consts::OS.to_owned(),
        platform_backend: state.platform_backend.clone(),
        endpoint: state.endpoint.clone(),
        uptime_secs: state.uptime_secs(),
        pid: std::process::id(),
        in_memory_db: state.in_memory_db,
        gpu_model: sample.gpu.name,
        gpu_source: sample.gpu_source.badge_label().to_owned(),
        gpu_temp_c: sample.gpu.temperature_celsius,
        gpu_util_percent: sample.gpu.utilization_percent,
        vram_used_mib: sample.gpu.vram_used_mib,
        vram_total_mib: sample.gpu.vram_total_mib,
        cpu_brand: sample.system.cpu_brand,
        logical_cores: sample.system.logical_cores,
        cpu_usage_percent: sample.system.cpu_usage_percent,
        ram_used_mib: sample.system.ram_used_mib,
        ram_total_mib: sample.system.ram_total_mib,
        active_scheduler,
        scheduler_profile,
        fps_overlay_preset: state.fps_config.layout.label().to_owned(),
        fps_overlay_backend: state.fps_host.backend_label().to_owned(),
        kernel_summary,
    })
}

async fn handle_gpu_telemetry(state: &DaemonState) -> IpcResponse {
    let sample = match state.telemetry.sample_async().await {
        Ok(s) => s,
        Err(err) => return err_response("gpu_error", err.to_string()),
    };

    let fallback_reason = match &sample.gpu_source {
        GpuTelemetrySource::NvmlReal => None,
        GpuTelemetrySource::SimulatedFallback { reason } => Some(reason.clone()),
    };

    IpcResponse::Gpu(GpuSnapshot {
        telemetry: sample.gpu,
        source_label: sample.gpu_source.badge_label().to_owned(),
        is_real_nvml: sample.gpu_source.is_real_nvml(),
        fallback_reason,
    })
}

async fn handle_display_list(state: &DaemonState) -> IpcResponse {
    let ctrl = state.displays.lock().await;
    match ctrl.displays() {
        Ok(displays) => IpcResponse::Displays(DisplaySnapshot {
            backend_label: format!("{:?}", ctrl.backend_kind()),
            simulated: ctrl.is_simulated(),
            active_preset: ctrl.active_preset().map(|p| p.label().to_owned()),
            displays,
        }),
        Err(err) => err_response("display_error", err.to_string()),
    }
}

async fn handle_display_profile(state: &DaemonState, profile: DisplayProfileArg) -> IpcResponse {
    let preset = match profile {
        DisplayProfileArg::FourKHdr => DisplayPreset::FourKHdr,
        DisplayProfileArg::Competitive => DisplayPreset::Competitive165Hz,
        DisplayProfileArg::Dual => DisplayPreset::BalancedDual,
    };

    let mut ctrl = state.displays.lock().await;
    match ctrl.apply_preset(preset) {
        Ok(displays) => IpcResponse::Displays(DisplaySnapshot {
            backend_label: format!("{:?}", ctrl.backend_kind()),
            simulated: ctrl.is_simulated(),
            active_preset: ctrl.active_preset().map(|p| p.label().to_owned()),
            displays,
        }),
        Err(err) => err_response("display_error", err.to_string()),
    }
}

async fn handle_scheduler_status(state: &DaemonState) -> IpcResponse {
    let ctrl = state.scheduler.lock().await;
    match ctrl.status() {
        Ok(status) => IpcResponse::Scheduler(SchedulerSnapshot {
            backend_label: format!("{:?}", ctrl.backend_kind()),
            simulated: ctrl.is_simulated(),
            status,
        }),
        Err(err) => err_response("scheduler_error", err.to_string()),
    }
}

async fn handle_scheduler_set(state: &DaemonState, engine: SchedulerChoiceArg) -> IpcResponse {
    let target = match engine {
        SchedulerChoiceArg::ScxLavd => SchedulerEngine::ScxLavd,
        SchedulerChoiceArg::ScxRusty => SchedulerEngine::ScxRusty,
        SchedulerChoiceArg::Bore => SchedulerEngine::Bore,
    };

    let mut ctrl = state.scheduler.lock().await;
    match ctrl.select_engine(target) {
        Ok(status) => IpcResponse::Scheduler(SchedulerSnapshot {
            backend_label: format!("{:?}", ctrl.backend_kind()),
            simulated: ctrl.is_simulated(),
            status,
        }),
        Err(err) => err_response("scheduler_error", err.to_string()),
    }
}

async fn handle_pkg_search(state: &DaemonState, query: String) -> IpcResponse {
    let trimmed = query.trim().to_owned();
    let res = if trimmed.is_empty() {
        state.store.list_catalog_async().await
    } else {
        state.store.search_local_async(trimmed.clone()).await
    };

    match res {
        Ok(apps) => IpcResponse::Packages {
            query: Some(trimmed),
            backend_label: state.store.backend_label().to_owned(),
            items: apps.iter().filter_map(map_package_summary).collect(),
        },
        Err(err) => err_response("pkg_error", err.to_string()),
    }
}

async fn handle_pkg_list_installed(state: &DaemonState) -> IpcResponse {
    match state.store.list_catalog_async().await {
        Ok(apps) => IpcResponse::Packages {
            query: None,
            backend_label: state.store.backend_label().to_owned(),
            items: apps
                .iter()
                .filter(|app| app.is_installed())
                .filter_map(map_package_summary)
                .collect(),
        },
        Err(err) => err_response("pkg_error", err.to_string()),
    }
}

async fn handle_pkg_action(state: &DaemonState, id: &str, action: PackageAction) -> IpcResponse {
    let needle = id.trim();
    if needle.is_empty() {
        return err_response("invalid_request", "package id cannot be empty");
    }

    let catalog = match state.store.list_catalog_async().await {
        Ok(apps) => apps,
        Err(err) => return err_response("pkg_error", err.to_string()),
    };

    let Some(app) = find_matching_app(&catalog, needle) else {
        return err_response(
            "not_found",
            format!("pacote '{needle}' não encontrado no índice local da LottusStore"),
        );
    };

    let offer = match action {
        PackageAction::Remove => app.installed_offer().or_else(|| app.primary_offer()),
        PackageAction::Install | PackageAction::Update => app
            .offers
            .get(app.default_offer_index())
            .or_else(|| app.primary_offer()),
    };

    let Some(offer) = offer.cloned() else {
        return err_response(
            "not_found",
            format!("nenhuma fonte disponível para '{needle}'"),
        );
    };

    match state.store.execute_action_async(action, offer).await {
        Ok(outcome) => {
            let action_str = match outcome.action {
                PackageAction::Install => "install",
                PackageAction::Update => "update",
                PackageAction::Remove => "remove",
            };
            IpcResponse::PackageAction(PackageActionReport {
                package_id: outcome.package_id,
                action: action_str.to_owned(),
                source: outcome.source.label().to_owned(),
                terminal_command: outcome.terminal_command,
                summary: outcome.summary,
                installed: !matches!(outcome.action, PackageAction::Remove),
            })
        }
        Err(err) => err_response("pkg_action_error", err.to_string()),
    }
}

async fn handle_game_list(state: &DaemonState) -> IpcResponse {
    match state.games.list_games_async().await {
        Ok(games) => IpcResponse::Games {
            items: games.iter().map(map_game_summary).collect(),
        },
        Err(err) => err_response("games_error", err.to_string()),
    }
}

async fn handle_game_plan(state: &DaemonState, id: &str) -> IpcResponse {
    let needle = id.trim();
    if needle.is_empty() {
        return err_response("invalid_request", "game id cannot be empty");
    }

    let games = match state.games.list_games_async().await {
        Ok(list) => list,
        Err(err) => return err_response("games_error", err.to_string()),
    };

    let Some(game) = games
        .iter()
        .find(|g| g.id.eq_ignore_ascii_case(needle) || g.title.eq_ignore_ascii_case(needle))
    else {
        return err_response(
            "not_found",
            format!("jogo '{needle}' não encontrado na biblioteca do LottusGame Center"),
        );
    };

    let stack = tokio::task::spawn_blocking(probe_gaming_stack).await.ok();
    let plan = build_launch_plan_with_stack(game, stack.as_ref());
    let notice = game
        .profile
        .online_safe_notice()
        .unwrap_or("Modo Seguro Online desativado (perfil offline/single-player livre).")
        .to_owned();

    IpcResponse::GamePlan(GameLaunchPlanSnapshot {
        id: game.id.clone(),
        title: game.title.clone(),
        platform: game.platform.label().to_owned(),
        runtime: game.profile.runtime.label().to_owned(),
        online_safe_mode: plan.online_safe_enforced,
        online_safe_notice: notice,
        shell_preview: plan.shell_preview(),
        program: plan.program,
        args: plan.args,
        env: plan.env,
        blocked_items: plan.blocked_items,
    })
}

async fn handle_game_stack() -> IpcResponse {
    let report = match tokio::task::spawn_blocking(probe_gaming_stack).await {
        Ok(r) => r,
        Err(err) => return err_response("game_stack_error", err.to_string()),
    };

    let proton_runtimes = report
        .proton_runtimes
        .iter()
        .map(|rt| ProtonRuntimeSnapshot {
            name: rt.name.clone(),
            kind: rt.kind.label().to_owned(),
            path: rt.path.to_string_lossy().into_owned(),
        })
        .collect();

    let components = report
        .components
        .iter()
        .map(|c| GameStackComponentSnapshot {
            id: c.id.clone(),
            name: c.name.clone(),
            status: c.status.slug().to_owned(),
            status_label: c.status.label().to_owned(),
            detected_path: c
                .detected_path
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned()),
            detail: c.detail.clone(),
            optional: c.optional,
        })
        .collect();

    IpcResponse::GameStack(GameStackSnapshot {
        ready_count: report.ready_count(),
        missing_count: report.missing_count(),
        summary: report.summary_line(),
        platform: report.platform,
        is_windows_dev: report.is_windows_dev,
        umu_run_path: report
            .umu_run_path
            .map(|p| p.to_string_lossy().into_owned()),
        ntsync_available: report.ntsync_available,
        proton_runtimes,
        components,
    })
}

async fn handle_game_launch(state: &DaemonState, id: &str, dry_run: bool) -> IpcResponse {
    let needle = id.trim();
    if needle.is_empty() {
        return err_response("invalid_request", "game id cannot be empty");
    }

    let games = match state.games.list_games_async().await {
        Ok(list) => list,
        Err(err) => return err_response("games_error", err.to_string()),
    };

    let Some(game) = games
        .into_iter()
        .find(|g| g.id.eq_ignore_ascii_case(needle) || g.title.eq_ignore_ascii_case(needle))
    else {
        return err_response(
            "not_found",
            format!("jogo '{needle}' não encontrado na biblioteca do LottusGame Center"),
        );
    };

    let mode = if dry_run {
        LaunchMode::SimulatedDryRun
    } else {
        LaunchMode::NativeExecute
    };
    let backend_label = default_game_launcher().backend_label().to_owned();
    let game_id = game.id.clone();
    let game_title = game.title.clone();

    match launch_game_async(game, mode).await {
        Ok(report) => {
            if report.process_spawned {
                let _ = state.games.record_launch_async(game_id.clone()).await;
            }
            IpcResponse::GameLaunch(GameLaunchResultSnapshot {
                id: game_id,
                title: game_title,
                mode: report.mode.slug().to_owned(),
                backend_label,
                process_spawned: report.process_spawned,
                pid: report.pid,
                online_safe_mode: report.plan.online_safe_enforced,
                shell_preview: report.plan.shell_preview(),
                program: report.plan.program,
                blocked_items: report.plan.blocked_items,
                removed_env_keys: report.plan.removed_env_keys,
                log_lines: report.log_lines,
            })
        }
        Err(err) => err_response("game_launch_error", err.to_string()),
    }
}

fn handle_fps_overlay_status(state: &DaemonState) -> IpcResponse {
    let status = state.fps_host.status();
    match build_overlay_env_plan(&state.fps_config) {
        Ok(plan) => IpcResponse::FpsOverlay(FpsOverlaySnapshot {
            backend_label: status.backend_label.to_owned(),
            preset: state.fps_config.layout.env_key().to_owned(),
            style: state.fps_config.style.env_key().to_owned(),
            corner: state.fps_config.corner.env_key().to_owned(),
            shell_env_prefix: plan.shell_env_prefix(),
            layer_stack: plan.layer_stack,
            env: plan.env,
            note: status.note,
        }),
        Err(err) => err_response("fps_overlay_error", err.to_string()),
    }
}

async fn handle_kernel_info() -> IpcResponse {
    let info = match tokio::task::spawn_blocking(probe_host_kernel_info).await {
        Ok(k) => k,
        Err(err) => return err_response("kernel_probe_error", err.to_string()),
    };

    IpcResponse::Kernel(KernelSnapshot {
        platform_os: std::env::consts::OS.to_owned(),
        simulated: cfg!(target_os = "windows"),
        summary: info.summary_line(),
        info,
    })
}

async fn handle_shell_status(state: &DaemonState) -> IpcResponse {
    let displays = {
        let ctrl = state.displays.lock().await;
        ctrl.displays().unwrap_or_default()
    };

    let displays_for_probe = displays.clone();
    let probe_res = tokio::task::spawn_blocking(move || {
        let status = probe_host_wayland_session(&displays_for_probe);
        let plan = build_wayland_session_plan(status.target_compositor, &displays_for_probe);
        (status, plan)
    })
    .await;

    let (status, plan) = match probe_res {
        Ok(pair) => pair,
        Err(err) => return err_response("shell_probe_error", err.to_string()),
    };

    IpcResponse::ShellStatus(ShellStatusSnapshot {
        platform_os: status.platform_os,
        wayland_session_active: status.wayland_session_active,
        wayland_display: status.wayland_display,
        target_compositor: status.target_compositor.label().to_owned(),
        detected_compositors: status.detected_compositors,
        shell_binary_available: status.shell_binary_available,
        hdr_profile_label: status.hdr_profile_label,
        target_refresh_hz: status.target_refresh_hz,
        displays,
        wayland_env: plan.env,
        note: status.note,
    })
}

async fn handle_doctor(state: &DaemonState) -> IpcResponse {
    let mut report = match tokio::task::spawn_blocking(probe_host_doctor_base).await {
        Ok(r) => r,
        Err(err) => return err_response("doctor_error", err.to_string()),
    };

    if let Ok(sample) = state.telemetry.sample_async().await
        && let Some(video) = report.check_mut("video_wayland")
    {
        video.detail = format!(
            "GPU: {} [{}] ({}°C, VRAM {}/{} MiB) • {}",
            sample.gpu.name,
            sample.gpu_source.badge_label(),
            sample.gpu.temperature_celsius,
            sample.gpu.vram_used_mib,
            sample.gpu.vram_total_mib,
            video.detail
        );
    }

    if let Some(daemon_chk) = report.check_mut("daemon_ipc") {
        daemon_chk.severity = DoctorSeverity::Pass;
        daemon_chk.summary = format!(
            "lottusd ativo (PID {}, uptime {}s) em {}",
            std::process::id(),
            state.uptime_secs(),
            state.endpoint
        );
    }

    if let Ok(stack) = tokio::task::spawn_blocking(probe_gaming_stack).await
        && let Some(gaming_chk) = report.check_mut("gaming_stack")
    {
        gaming_chk.detail = stack.summary_line();
    }

    report.recompute_totals();
    IpcResponse::Doctor(report)
}

async fn handle_ai_status(state: &DaemonState) -> IpcResponse {
    let sample = match state.telemetry.sample_async().await {
        Ok(s) => s,
        Err(err) => return err_response("ai_telemetry_error", err.to_string()),
    };
    let profile = *state.ai_profile.lock().await;
    let vram_budget = compute_vram_budget(&sample.gpu, sample.gpu_source.badge_label(), profile);
    let runtimes = probe_host_ai_runtimes_async().await;
    let entries = {
        let store = state.bench_store.lock().await;
        store.load_entries().unwrap_or_default()
    };
    let ab = compute_ab_comparison(&entries).map(map_ab_comparison);

    IpcResponse::AiStatus(AiStatusSnapshot {
        execution_profile: profile.label().to_owned(),
        execution_profile_desc: profile.description().to_owned(),
        runtimes: runtimes.into_iter().map(map_ai_runtime).collect(),
        vram_budget: map_vram_budget(vram_budget),
        ab_comparison: ab,
        history_count: entries.len(),
    })
}

async fn handle_ai_bench(state: &DaemonState, quick: bool) -> IpcResponse {
    let sample = match state.telemetry.sample_async().await {
        Ok(s) => s,
        Err(err) => return err_response("ai_bench_error", err.to_string()),
    };
    let opts = BenchmarkRunOptions {
        quick,
        has_real_nvidia_gpu: sample.gpu_source.is_real_nvml(),
    };

    let result = match run_fp16_benchmark_async(opts, sample.gpu).await {
        Ok(res) => res,
        Err(err) => return err_response("ai_bench_error", err.to_string()),
    };

    let (entries, history_path) = {
        let mut store = state.bench_store.lock().await;
        let path = store.path().map(|p| p.to_string_lossy().into_owned());
        match store.record_entry(result.clone()) {
            Ok(all) => (all, path),
            Err(err) => return err_response("ai_bench_history_error", err.to_string()),
        }
    };
    let ab_comparison = compute_ab_comparison(&entries).map(map_ab_comparison);

    IpcResponse::AiBench(AiBenchSnapshot {
        result: map_bench_entry(&result),
        ab_comparison,
        history_count: entries.len(),
        history_path,
    })
}

async fn handle_ai_history(state: &DaemonState) -> IpcResponse {
    let (entries, history_path) = {
        let store = state.bench_store.lock().await;
        let path = store.path().map(|p| p.to_string_lossy().into_owned());
        match store.load_entries() {
            Ok(all) => (all, path),
            Err(err) => return err_response("ai_history_error", err.to_string()),
        }
    };
    let ab_comparison = compute_ab_comparison(&entries).map(map_ab_comparison);
    let newest_first = entries.iter().rev().map(map_bench_entry).collect();

    IpcResponse::AiHistory(AiHistorySnapshot {
        entries: newest_first,
        ab_comparison,
        history_path,
    })
}

async fn handle_gaming_pro_status(state: &DaemonState) -> IpcResponse {
    let mode = *state.gaming_pro_mode.lock().await;
    if state.simulated_hardware {
        return IpcResponse::GamingPro(simulated_gaming_pro_status(mode));
    }
    match tokio::task::spawn_blocking(probe_host_gaming_pro).await {
        Ok(status) => IpcResponse::GamingPro(status),
        Err(err) => err_response("gaming_pro_error", err.to_string()),
    }
}

async fn handle_gaming_pro_set_mode(state: &DaemonState, mode_arg: GamingModeArg) -> IpcResponse {
    let mode: GamingProMode = mode_arg.into();
    {
        let mut guard = state.gaming_pro_mode.lock().await;
        *guard = mode;
    }
    if state.simulated_hardware {
        return IpcResponse::GamingPro(simulated_gaming_pro_status(mode));
    }
    match tokio::task::spawn_blocking(move || apply_host_gaming_pro_mode(mode)).await {
        Ok(status) => IpcResponse::GamingPro(status),
        Err(err) => err_response("gaming_pro_error", err.to_string()),
    }
}

async fn handle_harmonize_list() -> IpcResponse {
    match tokio::task::spawn_blocking(list_host_installed_apps).await {
        Ok(items) => IpcResponse::HarmonizeApps { items },
        Err(err) => err_response("harmonizer_error", err.to_string()),
    }
}

async fn handle_harmonize_status(app: String) -> IpcResponse {
    let query = app.clone();
    match tokio::task::spawn_blocking(move || get_host_app_status(&query)).await {
        Ok(Some(entry)) => IpcResponse::HarmonizeApp(entry),
        Ok(None) => err_response(
            "not_found",
            format!("aplicativo '{app}' não encontrado no Lottus App Harmonizer"),
        ),
        Err(err) => err_response("harmonizer_error", err.to_string()),
    }
}

async fn handle_harmonize_apply(app: String, profile: HarmonizerProfile) -> IpcResponse {
    match tokio::task::spawn_blocking(move || apply_host_app_profile(&app, profile)).await {
        Ok(Ok(report)) => IpcResponse::HarmonizeMutation(report),
        Ok(Err(err)) => err_response("harmonizer_error", err.to_string()),
        Err(err) => err_response("harmonizer_error", err.to_string()),
    }
}

async fn handle_harmonize_reset(app: String) -> IpcResponse {
    match tokio::task::spawn_blocking(move || reset_host_app_profile(&app)).await {
        Ok(Ok(report)) => IpcResponse::HarmonizeMutation(report),
        Ok(Err(err)) => err_response("harmonizer_error", err.to_string()),
        Err(err) => err_response("harmonizer_error", err.to_string()),
    }
}

async fn handle_appbox_list() -> IpcResponse {
    match tokio::task::spawn_blocking(list_host_installed_appimages).await {
        Ok(items) => IpcResponse::AppBoxApps { items },
        Err(err) => err_response("appbox_error", err.to_string()),
    }
}

async fn handle_appbox_inspect(file: String) -> IpcResponse {
    let path = PathBuf::from(file);
    match tokio::task::spawn_blocking(move || inspect_host_appimage(&path)).await {
        Ok(Ok(info)) => IpcResponse::AppBoxInspection(info),
        Ok(Err(err)) => err_response("appbox_error", err.to_string()),
        Err(err) => err_response("appbox_error", err.to_string()),
    }
}

async fn handle_appbox_install(file: String, options: AppBoxInstallOptions) -> IpcResponse {
    let path = PathBuf::from(file);
    match tokio::task::spawn_blocking(move || install_host_appimage(&path, &options)).await {
        Ok(Ok(report)) => IpcResponse::AppBoxMutation(report),
        Ok(Err(err)) => err_response("appbox_error", err.to_string()),
        Err(err) => err_response("appbox_error", err.to_string()),
    }
}

async fn handle_appbox_remove(id: String) -> IpcResponse {
    match tokio::task::spawn_blocking(move || remove_host_appimage(&id)).await {
        Ok(Ok(report)) => IpcResponse::AppBoxMutation(report),
        Ok(Err(err)) => err_response("appbox_error", err.to_string()),
        Err(err) => err_response("appbox_error", err.to_string()),
    }
}

async fn handle_theme_status() -> IpcResponse {
    match tokio::task::spawn_blocking(probe_host_visual_theme).await {
        Ok(status) => IpcResponse::VisualTheme(status),
        Err(err) => err_response("theme_error", err.to_string()),
    }
}

async fn handle_theme_set(mode: VisualThemeMode) -> IpcResponse {
    match tokio::task::spawn_blocking(move || apply_host_visual_theme(mode)).await {
        Ok(Ok(status)) => IpcResponse::VisualTheme(status),
        Ok(Err(err)) => err_response("theme_error", err.to_string()),
        Err(err) => err_response("theme_error", err.to_string()),
    }
}

fn map_ai_runtime(rt: LocalAiRuntimeStatus) -> AiRuntimeSnapshot {
    AiRuntimeSnapshot {
        kind: rt.kind.slug().to_owned(),
        name: rt.name,
        state: rt.state.slug().to_owned(),
        state_label: rt.state.label().to_owned(),
        detected_path: rt.detected_path,
        endpoint: rt.endpoint,
        api_reachable: rt.api_reachable,
        detail: rt.detail,
    }
}

fn map_vram_budget(b: VramBudgetReport) -> AiVramBudgetSnapshot {
    AiVramBudgetSnapshot {
        gpu_model: b.gpu_model,
        gpu_source: b.gpu_source,
        total_mib: b.total_mib,
        used_mib: b.used_mib,
        free_mib: b.free_mib,
        safe_ai_budget_mib: b.safe_ai_budget_mib,
        tier_label: b.tier_label,
        recommendations: b
            .recommendations
            .into_iter()
            .map(|r| AiVramModelTierSnapshot {
                family: r.family,
                quantization: r.quantization,
                required_vram_mib: r.required_vram_mib,
                fit_label: r.fit.label().to_owned(),
                note: r.note,
            })
            .collect(),
    }
}

fn map_bench_entry(e: &Fp16BenchmarkResult) -> AiBenchEntrySnapshot {
    AiBenchEntrySnapshot {
        timestamp_epoch_secs: e.timestamp_epoch_secs,
        mode: e.mode.slug().to_owned(),
        mode_label: e.mode.label().to_owned(),
        gpu_model: e.gpu_model.clone(),
        iterations: e.iterations,
        matrix_dim: e.matrix_dim,
        p50_ms: e.p50_ms,
        p95_ms: e.p95_ms,
        measured_gflops: e.measured_gflops,
        estimated_tflops: e.estimated_tflops,
        estimated_tokens_per_sec: e.estimated_tokens_per_sec,
        peak_vram_mib: e.peak_vram_mib,
        gpu_temp_c: e.gpu_temp_c,
        gpu_clock_mhz: e.gpu_clock_mhz,
        cohort_label: e.cohort_label.clone(),
    }
}

fn map_ab_comparison(ab: AbComparison) -> AiAbComparisonSnapshot {
    AiAbComparisonSnapshot {
        baseline_tflops: ab.baseline_tflops,
        latest_tflops: ab.latest_tflops,
        delta_percent: ab.delta_percent,
        baseline_tokens_per_sec: ab.baseline_tokens_per_sec,
        latest_tokens_per_sec: ab.latest_tokens_per_sec,
        summary: ab.summary,
    }
}

fn map_package_summary(app: &UnifiedApp) -> Option<PackageSummary> {
    let offer = app
        .offers
        .get(app.default_offer_index())
        .or_else(|| app.primary_offer())?;
    let available_sources = app
        .offers
        .iter()
        .map(|o| o.source.label().to_owned())
        .collect();
    let terminal_command = if offer.is_installed() {
        offer.remove_command()
    } else {
        offer.install_command()
    };

    Some(PackageSummary {
        package_id: offer.package_id.clone(),
        canonical_key: app.canonical_key.clone(),
        name: app.name.clone(),
        summary: app.summary.clone(),
        version: offer.version.clone(),
        installed_version: offer.installed_version.clone(),
        category: app.category.label().to_owned(),
        source: offer.source.label().to_owned(),
        available_sources,
        installed: app.is_installed(),
        terminal_command,
    })
}

fn find_matching_app<'a>(apps: &'a [UnifiedApp], needle: &str) -> Option<&'a UnifiedApp> {
    apps.iter().find(|app| {
        app.canonical_key.eq_ignore_ascii_case(needle)
            || app.name.eq_ignore_ascii_case(needle)
            || app
                .offers
                .iter()
                .any(|o| o.package_id.eq_ignore_ascii_case(needle))
    })
}

fn map_game_summary(game: &GameEntry) -> GameSummary {
    GameSummary {
        id: game.id.clone(),
        title: game.title.clone(),
        platform: game.platform.label().to_owned(),
        runtime: game.profile.runtime.label().to_owned(),
        online_safe_mode: game.profile.online_safe_mode,
        favorite: game.favorite,
        executable_path: game.executable_path.to_string_lossy().into_owned(),
        playtime_minutes: game.playtime_minutes,
    }
}

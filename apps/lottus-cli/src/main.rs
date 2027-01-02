//! **`lottus`** — Unified `LottusOS` command-line tool speaking to `lottusd` over local IPC.

#![forbid(unsafe_code)]

mod cli;
mod format;

use std::fmt::Write as _;
use std::path::Path;
use std::process::ExitCode;

use clap::Parser;
use lottus_core::{
    AppBoxInstallOptions, DoctorSeverity, GamingProMode, HarmonizerProfile, VisualThemeMode,
    apply_host_app_profile, apply_host_gaming_pro_mode, apply_host_visual_theme,
    get_host_app_status, inspect_host_appimage, install_host_appimage,
    list_host_installed_appimages, list_host_installed_apps, probe_host_doctor_base,
    probe_host_gaming_pro, probe_host_visual_theme, remove_host_appimage, reset_host_app_profile,
};
use lottus_ipc::{IpcClient, IpcErrorPayload, IpcResponse, resolve_endpoint};

use crate::cli::{
    AppBoxCommand, Command, GamingCommand, HarmonizeCommand, LottusCli, ThemeCommand,
};
use crate::format::{format_ipc_error, format_response};

#[tokio::main]
async fn main() -> ExitCode {
    let parsed = LottusCli::parse();
    let (output, success) = execute_cli(parsed).await;

    if success {
        println!("{output}");
        ExitCode::SUCCESS
    } else {
        eprintln!("{output}");
        ExitCode::FAILURE
    }
}

async fn execute_cli(parsed: LottusCli) -> (String, bool) {
    let endpoint = resolve_endpoint(parsed.endpoint.as_deref());
    let save_report_path = match &parsed.command {
        Command::Doctor { save_report } => save_report.clone(),
        _ => None,
    };
    let is_doctor = matches!(parsed.command, Command::Doctor { .. });
    let offline_gaming_action: Option<Option<GamingProMode>> = match &parsed.command {
        Command::Gaming {
            action: GamingCommand::Status,
        } => Some(None),
        Command::Gaming {
            action: GamingCommand::Mode { mode },
        } => {
            let arg: lottus_ipc::GamingModeArg = (*mode).into();
            Some(Some(arg.into()))
        }
        _ => None,
    };
    let offline_harmonize_action: Option<HarmonizeCommand> = match &parsed.command {
        Command::Harmonize { action } => Some(action.clone()),
        _ => None,
    };
    let offline_appbox_action: Option<AppBoxCommand> = match &parsed.command {
        Command::Appbox { action } => Some(action.clone()),
        _ => None,
    };
    let offline_theme_action: Option<ThemeCommand> = match &parsed.command {
        Command::Theme { action } => Some(*action),
        _ => None,
    };
    let client = IpcClient::new(endpoint.clone());
    let request = parsed.command.into_ipc_request();

    let (mut output, ok) = match client.send(request).await {
        Ok(resp) => {
            let (rendered, is_err) = format_response(&resp, parsed.json);
            (rendered, !is_err)
        }
        Err(_) if offline_theme_action.is_some() => {
            let resp = offline_theme_action.map_or_else(
                || IpcResponse::VisualTheme(probe_host_visual_theme()),
                execute_offline_theme,
            );
            let (rendered, is_err) = format_response(&resp, parsed.json);
            (rendered, !is_err)
        }
        Err(_) if offline_appbox_action.is_some() => {
            let resp = offline_appbox_action.map_or_else(
                || IpcResponse::AppBoxApps { items: Vec::new() },
                execute_offline_appbox,
            );
            let (rendered, is_err) = format_response(&resp, parsed.json);
            (rendered, !is_err)
        }
        Err(_) if offline_harmonize_action.is_some() => {
            let resp = offline_harmonize_action.map_or_else(
                || IpcResponse::HarmonizeApps { items: Vec::new() },
                execute_offline_harmonize,
            );
            let (rendered, is_err) = format_response(&resp, parsed.json);
            (rendered, !is_err)
        }
        Err(_) if offline_gaming_action.is_some() => {
            // Works seamlessly even when lottusd is stopped (e.g. Live shell or headless test).
            let status = match offline_gaming_action.flatten() {
                Some(target_mode) => apply_host_gaming_pro_mode(target_mode),
                None => probe_host_gaming_pro(),
            };
            let resp = IpcResponse::GamingPro(status);
            let (rendered, _) = format_response(&resp, parsed.json);
            (rendered, true)
        }
        Err(err) if is_doctor => {
            let resp = execute_offline_doctor(&endpoint, &err);
            let (rendered, _) = format_response(&resp, parsed.json);
            (rendered, true)
        }
        Err(err) => (format_ipc_error(&err, parsed.json), false),
    };

    if let Some(path) = save_report_path.as_deref()
        && let Err(write_err) = save_report_file(path, &output)
    {
        if !parsed.json {
            let _ = write!(
                output,
                "\n[Aviso] Falha ao salvar relatorio em {}: {write_err}",
                path.display()
            );
        }
        return (output, false);
    }

    (output, ok)
}

fn execute_offline_harmonize(action: HarmonizeCommand) -> IpcResponse {
    match action {
        HarmonizeCommand::List => IpcResponse::HarmonizeApps {
            items: list_host_installed_apps(),
        },
        HarmonizeCommand::Status { app } => match get_host_app_status(&app) {
            Some(entry) => IpcResponse::HarmonizeApp(entry),
            None => IpcResponse::Error(IpcErrorPayload {
                code: "not_found".to_owned(),
                message: format!("aplicativo '{app}' não encontrado no Lottus App Harmonizer"),
            }),
        },
        HarmonizeCommand::Apply {
            app,
            backend,
            scale,
            appearance,
        } => {
            let profile = HarmonizerProfile {
                backend: backend.into(),
                scale: scale.into(),
                appearance: appearance.into(),
            };
            match apply_host_app_profile(&app, profile) {
                Ok(report) => IpcResponse::HarmonizeMutation(report),
                Err(err) => IpcResponse::Error(IpcErrorPayload {
                    code: "harmonizer_error".to_owned(),
                    message: err.to_string(),
                }),
            }
        }
        HarmonizeCommand::Reset { app } => match reset_host_app_profile(&app) {
            Ok(report) => IpcResponse::HarmonizeMutation(report),
            Err(err) => IpcResponse::Error(IpcErrorPayload {
                code: "harmonizer_error".to_owned(),
                message: err.to_string(),
            }),
        },
    }
}

fn execute_offline_appbox(action: AppBoxCommand) -> IpcResponse {
    match action {
        AppBoxCommand::List => IpcResponse::AppBoxApps {
            items: list_host_installed_appimages(),
        },
        AppBoxCommand::Inspect { file } => match inspect_host_appimage(&file) {
            Ok(info) => IpcResponse::AppBoxInspection(info),
            Err(err) => IpcResponse::Error(IpcErrorPayload {
                code: "appbox_error".to_owned(),
                message: err.to_string(),
            }),
        },
        AppBoxCommand::Install {
            file,
            move_file,
            extract_and_run,
        } => {
            let opts = AppBoxInstallOptions {
                move_file,
                extract_and_run,
                custom_name: None,
            };
            match install_host_appimage(&file, &opts) {
                Ok(report) => IpcResponse::AppBoxMutation(report),
                Err(err) => IpcResponse::Error(IpcErrorPayload {
                    code: "appbox_error".to_owned(),
                    message: err.to_string(),
                }),
            }
        }
        AppBoxCommand::Remove { id } => match remove_host_appimage(&id) {
            Ok(report) => IpcResponse::AppBoxMutation(report),
            Err(err) => IpcResponse::Error(IpcErrorPayload {
                code: "appbox_error".to_owned(),
                message: err.to_string(),
            }),
        },
    }
}

fn execute_offline_theme(action: ThemeCommand) -> IpcResponse {
    match action {
        ThemeCommand::Status => IpcResponse::VisualTheme(probe_host_visual_theme()),
        ThemeCommand::Set { mode } => {
            let target: VisualThemeMode = mode.into();
            match apply_host_visual_theme(target) {
                Ok(status) => IpcResponse::VisualTheme(status),
                Err(err) => IpcResponse::Error(IpcErrorPayload {
                    code: "theme_error".to_owned(),
                    message: err.to_string(),
                }),
            }
        }
    }
}

fn execute_offline_doctor(endpoint: &str, err: &lottus_ipc::IpcError) -> IpcResponse {
    let mut report = probe_host_doctor_base();
    if let Some(daemon_chk) = report.check_mut("daemon_ipc") {
        daemon_chk.severity = DoctorSeverity::Fail;
        daemon_chk.summary = format!("lottusd offline em {endpoint}");
        daemon_chk.detail = format!(
            "Detalhe: {err} • Inicie com `systemctl start lottusd` (Linux) ou `cargo run -p lottusd` (Windows)."
        );
    }
    report.recompute_totals();
    IpcResponse::Doctor(report)
}

fn save_report_file(path: &Path, content: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let mut normalized = content.replace("\r\n", "\n");
    if !normalized.ends_with('\n') {
        normalized.push('\n');
    }
    std::fs::write(path, normalized)
}

#[cfg(test)]
mod tests {
    use clap::Parser;
    use lottus_core::{
        ColorSpace, CpuMicroarchTier, DisplayInfo, GamingProMode, GamingProStatus, GpuTelemetry,
        GpuVendor, HardwareTuningStatus, HdrStatus, KernelInfo, KernelPreemptMode, StorageIoClass,
        SyncFeatures, SystemFormFactor, ZramStatus,
    };
    use lottus_ipc::{
        AiAbComparisonSnapshot, AiBenchEntrySnapshot, AiBenchSnapshot, AiHistorySnapshot,
        AiRuntimeSnapshot, AiStatusSnapshot, AiVramBudgetSnapshot, AiVramModelTierSnapshot,
        DaemonStatus, DisplayProfileArg, GameLaunchPlanSnapshot, GameLaunchResultSnapshot,
        GameStackComponentSnapshot, GameStackSnapshot, GamingModeArg, GpuSnapshot,
        IPC_PROTOCOL_VERSION, IpcError, IpcRequest, IpcResponse, KernelSnapshot,
        ProtonRuntimeSnapshot, SchedulerChoiceArg, ShellStatusSnapshot, unique_test_endpoint,
    };

    use super::*;

    #[test]
    fn clap_parses_all_required_subcommands_and_global_flags() {
        let cases: &[(&[&str], IpcRequest)] = &[
            (&["lottus", "status"], IpcRequest::SystemStatus),
            (&["lottus", "--json", "gpu"], IpcRequest::GpuTelemetry),
            (&["lottus", "display", "list"], IpcRequest::DisplayList),
            (
                &["lottus", "display", "profile", "4k-hdr"],
                IpcRequest::DisplaySetProfile {
                    profile: DisplayProfileArg::FourKHdr,
                },
            ),
            (
                &["lottus", "display", "profile", "competitive"],
                IpcRequest::DisplaySetProfile {
                    profile: DisplayProfileArg::Competitive,
                },
            ),
            (
                &["lottus", "display", "profile", "dual"],
                IpcRequest::DisplaySetProfile {
                    profile: DisplayProfileArg::Dual,
                },
            ),
            (
                &["lottus", "scheduler", "status"],
                IpcRequest::SchedulerStatus,
            ),
            (
                &["lottus", "scheduler", "set", "scx-lavd"],
                IpcRequest::SchedulerSet {
                    engine: SchedulerChoiceArg::ScxLavd,
                },
            ),
            (
                &["lottus", "scheduler", "set", "scx-rusty"],
                IpcRequest::SchedulerSet {
                    engine: SchedulerChoiceArg::ScxRusty,
                },
            ),
            (
                &["lottus", "scheduler", "set", "bore"],
                IpcRequest::SchedulerSet {
                    engine: SchedulerChoiceArg::Bore,
                },
            ),
            (
                &["lottus", "pkg", "search", "obs"],
                IpcRequest::PkgSearch {
                    query: "obs".to_owned(),
                },
            ),
            (&["lottus", "pkg", "list"], IpcRequest::PkgListInstalled),
            (
                &["lottus", "pkg", "install", "blender"],
                IpcRequest::PkgInstall {
                    id: "blender".to_owned(),
                },
            ),
            (
                &["lottus", "pkg", "remove", "blender"],
                IpcRequest::PkgRemove {
                    id: "blender".to_owned(),
                },
            ),
            (&["lottus", "game", "list"], IpcRequest::GameList),
            (
                &["lottus", "game", "plan", "cyberpunk-2077"],
                IpcRequest::GamePlan {
                    id: "cyberpunk-2077".to_owned(),
                },
            ),
            (&["lottus", "daemon", "ping"], IpcRequest::Ping),
            (&["lottus", "daemon", "stop"], IpcRequest::DaemonStop),
        ];

        for (argv, expected) in cases {
            let parsed = LottusCli::try_parse_from(*argv)
                .unwrap_or_else(|e| panic!("failed to parse {argv:?}: {e}"));
            assert_eq!(parsed.command.into_ipc_request(), *expected);
        }

        // Verify global --json and --endpoint work after subcommands too.
        let trailing = LottusCli::try_parse_from([
            "lottus",
            "daemon",
            "ping",
            "--json",
            "--endpoint",
            r"\\.\pipe\custom",
        ])
        .expect("trailing global flags must parse");
        assert!(trailing.json);
        assert_eq!(trailing.endpoint.as_deref(), Some(r"\\.\pipe\custom"));

        let version_banner = <LottusCli as clap::CommandFactory>::command().render_version();
        assert!(version_banner.contains("1.0.0"));
        assert!(version_banner.contains("Obsidian"));
    }

    #[test]
    fn clap_parses_gaming_stack_and_launch_subcommands() {
        let cases: &[(&[&str], IpcRequest)] = &[
            (&["lottus", "game", "stack"], IpcRequest::GameStack),
            (
                &["lottus", "game", "launch", "apex-legends", "--dry-run"],
                IpcRequest::GameLaunch {
                    id: "apex-legends".to_owned(),
                    dry_run: true,
                },
            ),
            (
                &["lottus", "game", "launch", "cyberpunk-2077"],
                IpcRequest::GameLaunch {
                    id: "cyberpunk-2077".to_owned(),
                    dry_run: false,
                },
            ),
            (&["lottus", "kernel"], IpcRequest::KernelInfo),
            (&["lottus", "--json", "kernel"], IpcRequest::KernelInfo),
            (&["lottus", "shell", "status"], IpcRequest::ShellStatus),
            (
                &["lottus", "--json", "shell", "status"],
                IpcRequest::ShellStatus,
            ),
            (&["lottus", "doctor"], IpcRequest::Doctor),
            (
                &["lottus", "--json", "doctor", "--save-report", "report.json"],
                IpcRequest::Doctor,
            ),
            (&["lottus", "ai", "status"], IpcRequest::AiStatus),
            (&["lottus", "--json", "ai", "status"], IpcRequest::AiStatus),
            (
                &["lottus", "ai", "bench", "--quick"],
                IpcRequest::AiBench { quick: true },
            ),
            (
                &["lottus", "ai", "bench"],
                IpcRequest::AiBench { quick: false },
            ),
            (&["lottus", "ai", "history"], IpcRequest::AiHistory),
            (&["lottus", "gaming", "status"], IpcRequest::GamingProStatus),
            (
                &["lottus", "--json", "gaming", "status"],
                IpcRequest::GamingProStatus,
            ),
            (
                &["lottus", "gaming", "mode", "auto"],
                IpcRequest::GamingProSetMode {
                    mode: GamingModeArg::Auto,
                },
            ),
            (
                &["lottus", "gaming", "mode", "gaming"],
                IpcRequest::GamingProSetMode {
                    mode: GamingModeArg::Gaming,
                },
            ),
            (
                &["lottus", "gaming", "mode", "balanced"],
                IpcRequest::GamingProSetMode {
                    mode: GamingModeArg::Balanced,
                },
            ),
        ];
        for (argv, expected) in cases {
            let parsed = LottusCli::try_parse_from(*argv)
                .unwrap_or_else(|e| panic!("failed to parse {argv:?}: {e}"));
            assert_eq!(parsed.command.into_ipc_request(), *expected);
        }
    }

    #[test]
    fn human_and_json_formatters_produce_valid_output() {
        let status_resp = IpcResponse::Status(DaemonStatus {
            os_name: "LottusOS".to_owned(),
            codename: "Obsidian Lotus".to_owned(),
            version: "0.1.0".to_owned(),
            protocol_version: IPC_PROTOCOL_VERSION,
            platform_os: "windows".to_owned(),
            platform_backend: "WindowsDev".to_owned(),
            endpoint: r"\\.\pipe\lottusd".to_owned(),
            uptime_secs: 42,
            pid: 9999,
            in_memory_db: true,
            gpu_model: "NVIDIA GeForce RTX 3060".to_owned(),
            gpu_source: "NVML Real".to_owned(),
            gpu_temp_c: 52,
            gpu_util_percent: 38,
            vram_used_mib: 3_072,
            vram_total_mib: 12_288,
            cpu_brand: "Intel Xeon".to_owned(),
            logical_cores: 16,
            cpu_usage_percent: 14.5,
            ram_used_mib: 8_192,
            ram_total_mib: 32_768,
            active_scheduler: "scx_lavd".to_owned(),
            scheduler_profile: "Equilibrado".to_owned(),
            fps_overlay_preset: "Standard".to_owned(),
            fps_overlay_backend: "Windows Preview Overlay".to_owned(),
            kernel_summary:
                "6.14.11-1-lottus [linux-lottus] • PREEMPT_DYNAMIC • scx_lavd • NTSYNC OK"
                    .to_owned(),
        });

        let (human, is_err) = format_response(&status_resp, false);
        assert!(!is_err);
        assert!(human.contains("LottusOS (Obsidian Lotus)"));
        assert!(human.contains("RTX 3060"));
        assert!(human.contains("scx_lavd"));

        let (json_out, is_err_json) = format_response(&status_resp, true);
        assert!(!is_err_json);
        let parsed: serde_json::Value =
            serde_json::from_str(&json_out).expect("--json output must be valid JSON");
        assert_eq!(parsed["kind"], "status");
        assert_eq!(parsed["data"]["gpu_source"], "NVML Real");

        let gpu_resp = IpcResponse::Gpu(GpuSnapshot {
            telemetry: GpuTelemetry {
                name: "NVIDIA GeForce RTX 3060".to_owned(),
                temperature_celsius: 49,
                utilization_percent: 25,
                vram_used_mib: 2_048,
                vram_total_mib: 12_288,
                graphics_clock_mhz: 1_890,
                memory_clock_mhz: 7_500,
                power_draw_mw: Some(68_000),
                fan_speed_percent: Some(36),
            },
            source_label: "NVML Real".to_owned(),
            is_real_nvml: true,
            fallback_reason: None,
        });
        let (gpu_human, _) = format_response(&gpu_resp, false);
        assert!(gpu_human.contains("68.0 W"));
        assert!(gpu_human.contains("36%"));

        let plan_resp = IpcResponse::GamePlan(GameLaunchPlanSnapshot {
            id: "apex-legends".to_owned(),
            title: "Apex Legends".to_owned(),
            platform: "Steam".to_owned(),
            runtime: "Proton-CachyOS".to_owned(),
            online_safe_mode: true,
            online_safe_notice: "Modo Seguro Online ativo".to_owned(),
            program: "umu-run".to_owned(),
            args: vec!["r5apex.exe".to_owned()],
            env: vec![("PROTON_EAC_RUNTIME".to_owned(), "1".to_owned())],
            blocked_items: vec!["OptiScaler".to_owned()],
            shell_preview: "PROTON_EAC_RUNTIME=1 umu-run r5apex.exe".to_owned(),
        });
        let (plan_human, _) = format_response(&plan_resp, false);
        assert!(plan_human.contains("ATIVO (Anti-Cheat Protegido)"));
        assert!(plan_human.contains("umu-run"));
    }

    #[test]
    fn gaming_stack_and_launch_formatters_produce_valid_human_and_json_output() {
        let stack_resp = IpcResponse::GameStack(GameStackSnapshot {
            platform: "linux".to_owned(),
            is_windows_dev: false,
            umu_run_path: Some("/usr/bin/umu-run".to_owned()),
            ntsync_available: true,
            ready_count: 2,
            missing_count: 0,
            summary: "Linux Gaming Stack: 2/2 componentes prontos".to_owned(),
            proton_runtimes: vec![ProtonRuntimeSnapshot {
                name: "proton-cachyos".to_owned(),
                kind: "Proton-CachyOS".to_owned(),
                path: "/usr/share/steam/compatibilitytools.d/proton-cachyos".to_owned(),
            }],
            components: vec![GameStackComponentSnapshot {
                id: "umu-run".to_owned(),
                name: "umu-launcher (umu-run)".to_owned(),
                status: "ready".to_owned(),
                status_label: "Pronto".to_owned(),
                detected_path: Some("/usr/bin/umu-run".to_owned()),
                detail: "Pronto.".to_owned(),
                optional: false,
            }],
        });
        let (stack_human, stack_err) = format_response(&stack_resp, false);
        assert!(!stack_err);
        assert!(stack_human.contains("Proton-CachyOS"));
        let (stack_json, _) = format_response(&stack_resp, true);
        let stack_val: serde_json::Value =
            serde_json::from_str(&stack_json).expect("game stack --json must be valid JSON");
        assert_eq!(stack_val["kind"], "game_stack");

        let launch_resp = IpcResponse::GameLaunch(GameLaunchResultSnapshot {
            id: "apex-legends".to_owned(),
            title: "Apex Legends".to_owned(),
            mode: "dry-run".to_owned(),
            backend_label: "Linux umu-launcher (Real)".to_owned(),
            process_spawned: false,
            pid: None,
            online_safe_mode: true,
            program: "umu-run".to_owned(),
            shell_preview: "PROTON_EAC_RUNTIME=1 umu-run r5apex.exe".to_owned(),
            blocked_items: vec!["OptiScaler".to_owned()],
            removed_env_keys: vec!["LD_PRELOAD".to_owned(), "OPTISCALER_ENABLE".to_owned()],
            log_lines: vec!["[Dry-Run Linux] OK".to_owned()],
        });
        let (launch_human, launch_err) = format_response(&launch_resp, false);
        assert!(!launch_err);
        assert!(launch_human.contains("Simulação Dry-Run Concluída"));
        assert!(launch_human.contains("LD_PRELOAD"));
        let (launch_json, _) = format_response(&launch_resp, true);
        let launch_val: serde_json::Value =
            serde_json::from_str(&launch_json).expect("game launch --json must be valid JSON");
        assert_eq!(launch_val["kind"], "game_launch");

        let kernel_resp = IpcResponse::Kernel(KernelSnapshot {
            platform_os: "linux".to_owned(),
            simulated: false,
            summary: "6.14.11-1-lottus [linux-lottus] • PREEMPT_DYNAMIC • scx_lavd • NTSYNC OK"
                .to_owned(),
            info: KernelInfo {
                os_release: "6.14.11-1-lottus".to_owned(),
                version_string: "Linux version 6.14.11-1-lottus #1 SMP PREEMPT_DYNAMIC".to_owned(),
                cmdline: "quiet splash".to_owned(),
                is_lottus_kernel: true,
                preempt_mode: KernelPreemptMode::Dynamic,
                active_scheduler: "scx_lavd".to_owned(),
                sched_ext_available: true,
                bore_enabled: Some(true),
                ntsync_available: true,
            },
        });
        let (kernel_human, kernel_err) = format_response(&kernel_resp, false);
        assert!(!kernel_err);
        assert!(kernel_human.contains("linux-lottus (Oficial)"));
        assert!(kernel_human.contains("NTSYNC"));
        let (kernel_json, _) = format_response(&kernel_resp, true);
        let kernel_val: serde_json::Value =
            serde_json::from_str(&kernel_json).expect("kernel --json must be valid JSON");
        assert_eq!(kernel_val["kind"], "kernel");
        assert_eq!(kernel_val["data"]["info"]["is_lottus_kernel"], true);
    }

    #[test]
    fn shell_status_formatter_produces_valid_human_and_json_output() {
        let resp = IpcResponse::ShellStatus(ShellStatusSnapshot {
            platform_os: "linux".to_owned(),
            wayland_session_active: true,
            wayland_display: Some("wayland-0".to_owned()),
            target_compositor: "niri (Rust/Smithay Wayland)".to_owned(),
            detected_compositors: vec!["niri".to_owned()],
            shell_binary_available: true,
            hdr_profile_label: "4K HDR10 • 165Hz".to_owned(),
            target_refresh_hz: 165,
            displays: vec![DisplayInfo {
                id: "DP-1".to_owned(),
                name: "Monitor 1 — 4K HDR".to_owned(),
                width_px: 3840,
                height_px: 2160,
                refresh_rate_hz: 165,
                scale_percent: 150,
                vrr_enabled: true,
                sdr_brightness_nits: 280,
                position_x: 0,
                position_y: 0,
                color_space: ColorSpace::Bt2020Pq,
                hdr: HdrStatus::Enabled {
                    max_luminance_nits: 1000,
                },
                sync: SyncFeatures {
                    explicit_sync: true,
                    direct_scanout: true,
                },
                is_primary: true,
            }],
            wayland_env: vec![("ENABLE_HDR_WSI".to_owned(), "1".to_owned())],
            note: "Sessão Wayland ativa.".to_owned(),
        });
        let (human, is_err) = format_response(&resp, false);
        assert!(!is_err);
        assert!(human.contains("wayland-0"));
        assert!(human.contains("4K HDR10"));
        let (json_out, _) = format_response(&resp, true);
        let parsed: serde_json::Value =
            serde_json::from_str(&json_out).expect("shell status --json must be valid JSON");
        assert_eq!(parsed["kind"], "shell_status");
    }

    #[tokio::test]
    async fn doctor_runs_offline_and_saves_clean_report_to_disk() {
        let dead_endpoint = unique_test_endpoint("cli-doctor-offline");
        let report_path =
            std::env::temp_dir().join(format!("lottus-doctor-test-{}.txt", std::process::id()));
        let report_str = report_path.to_string_lossy().into_owned();

        let cli = LottusCli::try_parse_from([
            "lottus",
            "--endpoint",
            &dead_endpoint,
            "doctor",
            "--save-report",
            &report_str,
        ])
        .expect("parse lottus doctor --save-report");
        let (out, ok) = execute_cli(cli).await;
        assert!(ok);
        assert!(out.contains("lottus doctor"));

        let saved = std::fs::read_to_string(&report_path).expect("saved doctor report must exist");
        assert!(saved.contains("1. Kernel, NTSYNC"));
        assert!(!saved.contains('\r'));

        let cli_json =
            LottusCli::try_parse_from(["lottus", "--json", "--endpoint", &dead_endpoint, "doctor"])
                .expect("parse lottus --json doctor");
        let (json_out, ok_json) = execute_cli(cli_json).await;
        assert!(ok_json);
        let parsed: serde_json::Value =
            serde_json::from_str(&json_out).expect("doctor --json must be valid JSON");
        assert_eq!(parsed["kind"], "doctor");
        assert_eq!(parsed["data"]["checks"].as_array().map(Vec::len), Some(6));

        let _ = std::fs::remove_file(&report_path);
    }

    #[test]
    fn ai_hub_formatters_produce_valid_human_and_json_output() {
        let bench_entry = AiBenchEntrySnapshot {
            timestamp_epoch_secs: 1_798_400_000,
            mode: "fp16_compute".to_owned(),
            mode_label: "GPU FP16 Compute (Calibrado NVML)".to_owned(),
            gpu_model: "NVIDIA GeForce RTX 3060".to_owned(),
            iterations: 16,
            matrix_dim: 64,
            p50_ms: 1.42,
            p95_ms: 1.65,
            measured_gflops: 12.5,
            estimated_tflops: 13.3,
            estimated_tokens_per_sec: 58.5,
            peak_vram_mib: 2_048,
            gpu_temp_c: 55,
            gpu_clock_mhz: 1_860,
            cohort_label: "GPU Compute".to_owned(),
        };
        let ab = AiAbComparisonSnapshot {
            baseline_tflops: 12.7,
            latest_tflops: 13.3,
            delta_percent: 4.7,
            baseline_tokens_per_sec: 55.8,
            latest_tokens_per_sec: 58.5,
            summary: "+4.7% FP16 (Ref 12.70 -> Atual 13.30 TFLOPS)".to_owned(),
        };
        let ai_status = IpcResponse::AiStatus(AiStatusSnapshot {
            execution_profile: "Balanced".to_owned(),
            execution_profile_desc: "Equilibra VRAM e 165Hz".to_owned(),
            runtimes: vec![AiRuntimeSnapshot {
                kind: "ollama".to_owned(),
                name: "Ollama".to_owned(),
                state: "running".to_owned(),
                state_label: "Em Execução".to_owned(),
                detected_path: Some("/usr/bin/ollama".to_owned()),
                endpoint: "http://127.0.0.1:11434".to_owned(),
                api_reachable: true,
                detail: "API ativa".to_owned(),
            }],
            vram_budget: AiVramBudgetSnapshot {
                gpu_model: "NVIDIA GeForce RTX 3060".to_owned(),
                gpu_source: "NVML Real".to_owned(),
                total_mib: 12_288,
                used_mib: 1_536,
                free_mib: 10_752,
                safe_ai_budget_mib: 11_520,
                tier_label: "RTX 3060 12 GB".to_owned(),
                recommendations: vec![AiVramModelTierSnapshot {
                    family: "LLM 7B–8B".to_owned(),
                    quantization: "Q4_K_M / Q8_0".to_owned(),
                    required_vram_mib: 6_144,
                    fit_label: "Ideal".to_owned(),
                    note: "100% em VRAM".to_owned(),
                }],
            },
            ab_comparison: Some(ab.clone()),
            history_count: 2,
        });
        let (ai_human, ai_err) = format_response(&ai_status, false);
        assert!(!ai_err);
        assert!(ai_human.contains("Lottus AI Hub"));
        assert!(ai_human.contains("Ollama"));
        assert!(ai_human.contains("+4.7% FP16"));

        let ai_bench = IpcResponse::AiBench(AiBenchSnapshot {
            result: bench_entry.clone(),
            ab_comparison: Some(ab.clone()),
            history_count: 2,
            history_path: Some(
                "/home/lottus/.local/share/lottus/benchmarks/fp16_history.json".to_owned(),
            ),
        });
        let (bench_json, bench_err) = format_response(&ai_bench, true);
        assert!(!bench_err);
        let bench_val: serde_json::Value =
            serde_json::from_str(&bench_json).expect("ai bench --json must be valid JSON");
        assert_eq!(bench_val["kind"], "ai_bench");

        let ai_hist = IpcResponse::AiHistory(AiHistorySnapshot {
            entries: vec![bench_entry],
            ab_comparison: Some(ab),
            history_path: None,
        });
        let (hist_human, hist_err) = format_response(&ai_hist, false);
        assert!(!hist_err);
        assert!(hist_human.contains("Histórico (1 registros)"));
    }

    #[tokio::test]
    async fn offline_daemon_produces_friendly_message_in_human_and_json_modes() {
        let dead_endpoint = unique_test_endpoint("cli-offline");

        let cli_human =
            LottusCli::try_parse_from(["lottus", "--endpoint", &dead_endpoint, "daemon", "ping"])
                .expect("parse offline human CLI");
        let (msg, ok) = execute_cli(cli_human).await;
        assert!(!ok);
        assert!(msg.contains("cargo run -p lottusd"));
        assert!(msg.contains("systemctl start lottusd"));

        let cli_json =
            LottusCli::try_parse_from(["lottus", "--json", "--endpoint", &dead_endpoint, "status"])
                .expect("parse offline json CLI");
        let (json_msg, ok_json) = execute_cli(cli_json).await;
        assert!(!ok_json);
        let val: serde_json::Value =
            serde_json::from_str(&json_msg).expect("offline --json error must be valid JSON");
        assert_eq!(val["ok"], false);
        assert_eq!(val["error"], "daemon_unavailable");
        assert_eq!(val["hint_windows"], "cargo run -p lottusd");

        let direct = format_ipc_error(
            &IpcError::DaemonUnavailable {
                endpoint: dead_endpoint,
                detail: "not found".to_owned(),
            },
            false,
        );
        assert!(direct.contains("lottusd"));
    }

    #[test]
    fn gaming_pro_formatter_handles_nvidia_and_non_nvidia_lts_fallback() {
        let fallback_resp = IpcResponse::GamingPro(GamingProStatus {
            mode: GamingProMode::Balanced,
            mode_label: GamingProMode::Balanced.label().to_owned(),
            gpu_vendor: GpuVendor::Amd,
            nvidia_active: false,
            gpu_summary: "AMD Radeon (fallback limpo Mesa/RADV sem flags NVIDIA)".to_owned(),
            sched_ext_available: false,
            active_scheduler: "EEVDF (fallback nativo do kernel)".to_owned(),
            scx_loader_available: true,
            zram: ZramStatus {
                configured: true,
                active: true,
                algorithm: "lz4".to_owned(),
                configured_size: Some("min(ram / 2, 8192)".to_owned()),
                active_size_mib: Some(8_192),
                swappiness: Some(100),
            },
            gamemode_available: true,
            ananicy_conflict_detected: false,
            mangohud_available: true,
            wrapper_available: true,
            power_profile: "balanced".to_owned(),
            hardware_tuning: HardwareTuningStatus {
                cpu_tier: CpuMicroarchTier::X86_64V3,
                cpu_tier_label: "x86-64-v3".to_owned(),
                cachyos_repo_tier: "cachyos-v3".to_owned(),
                ntsync_active: true,
                ntsync_label: "NTSYNC".to_owned(),
                shader_cache_gb: 10,
                storage_class: StorageIoClass::Nvme,
                io_scheduler: "none".to_owned(),
                storage_label: "NVMe I/O (none)".to_owned(),
                form_factor: SystemFormFactor::Laptop,
                form_factor_label: "Notebook".to_owned(),
                split_lock_mitigate_off: true,
                tcp_bbr_configured: true,
                compact_badge: "CPU x86-64-v3 · NTSYNC · Shader Cache 10 GB · NVMe I/O · Notebook"
                    .to_owned(),
            },
            launch_command: "lottus-game-run %command%".to_owned(),
            summary: "Lottus Gaming Pro [Equilibrado] • EEVDF • ZRAM lz4 • GameMode OK".to_owned(),
            notes: vec![
                "sched_ext ausente neste kernel (ex.: linux-lts): fallback silencioso para EEVDF."
                    .to_owned(),
            ],
        });

        let (human, is_err) = format_response(&fallback_resp, false);
        assert!(!is_err);
        assert!(human.contains("Lottus Gaming Pro"));
        assert!(human.contains("AMD"));
        assert!(human.contains("Fallback EEVDF"));
        assert!(human.contains("lz4"));
        assert!(human.contains("Nenhum (0 conflito)"));
        assert!(human.contains("lottus-game-run %command%"));

        let (json_out, is_json_err) = format_response(&fallback_resp, true);
        assert!(!is_json_err);
        let parsed: serde_json::Value =
            serde_json::from_str(&json_out).expect("gaming status --json must be valid JSON");
        assert_eq!(parsed["kind"], "gaming_pro");
        assert_eq!(parsed["data"]["nvidia_active"], false);
        assert_eq!(parsed["data"]["sched_ext_available"], false);
        assert_eq!(parsed["data"]["zram"]["algorithm"], "lz4");
    }

    #[tokio::test]
    async fn gaming_status_runs_cleanly_even_when_daemon_is_offline() {
        let dead_endpoint = unique_test_endpoint("cli-gaming-offline");
        let cli = LottusCli::try_parse_from([
            "lottus",
            "--json",
            "--endpoint",
            &dead_endpoint,
            "gaming",
            "status",
        ])
        .expect("parse lottus --json gaming status");
        let (out, ok) = execute_cli(cli).await;
        assert!(ok);
        let parsed: serde_json::Value =
            serde_json::from_str(&out).expect("offline gaming status --json must be valid JSON");
        assert_eq!(parsed["kind"], "gaming_pro");
        assert_eq!(
            parsed["data"]["launch_command"],
            "lottus-game-run %command%"
        );
    }

    #[tokio::test]
    async fn harmonize_cli_parses_all_subcommands_and_lists_offline_as_valid_json() {
        let cases: &[(&[&str], IpcRequest)] = &[
            (&["lottus", "harmonize", "list"], IpcRequest::HarmonizeList),
            (
                &["lottus", "harmonize", "status", "discord"],
                IpcRequest::HarmonizeStatus {
                    app: "discord".to_owned(),
                },
            ),
            (
                &[
                    "lottus",
                    "harmonize",
                    "apply",
                    "code",
                    "--backend",
                    "wayland",
                    "--scale",
                    "125",
                    "--appearance",
                    "purple-obsidian",
                ],
                IpcRequest::HarmonizeApply {
                    app: "code".to_owned(),
                    profile: HarmonizerProfile {
                        backend: lottus_core::RenderBackend::Wayland,
                        scale: lottus_core::AppScaleFactor::Scale125,
                        appearance: lottus_core::AppAppearanceMode::PurpleObsidian,
                    },
                },
            ),
            (
                &["lottus", "harmonize", "reset", "code"],
                IpcRequest::HarmonizeReset {
                    app: "code".to_owned(),
                },
            ),
        ];
        for (argv, expected) in cases {
            let parsed = LottusCli::try_parse_from(*argv)
                .unwrap_or_else(|e| panic!("failed to parse {argv:?}: {e}"));
            assert_eq!(parsed.command.into_ipc_request(), *expected);
        }

        let dead_endpoint = unique_test_endpoint("cli-harmonize-offline");
        let cli = LottusCli::try_parse_from([
            "lottus",
            "--json",
            "--endpoint",
            &dead_endpoint,
            "harmonize",
            "list",
        ])
        .expect("parse offline harmonize list");
        let (out, ok) = execute_cli(cli).await;
        assert!(ok);
        let parsed: serde_json::Value =
            serde_json::from_str(&out).expect("offline harmonize list --json must be valid JSON");
        assert_eq!(parsed["kind"], "harmonize_apps");
        assert!(parsed["data"]["items"].is_array());
    }

    #[tokio::test]
    async fn appbox_cli_parses_all_subcommands_and_lists_offline_as_valid_json() {
        let cases: &[(&[&str], IpcRequest)] = &[
            (&["lottus", "appbox", "list"], IpcRequest::AppBoxList),
            (
                &["lottus", "appbox", "inspect", "/tmp/demo.AppImage"],
                IpcRequest::AppBoxInspect {
                    file: "/tmp/demo.AppImage".to_owned(),
                },
            ),
            (
                &[
                    "lottus",
                    "appbox",
                    "install",
                    "/tmp/demo.AppImage",
                    "--move",
                    "--extract-and-run",
                ],
                IpcRequest::AppBoxInstall {
                    file: "/tmp/demo.AppImage".to_owned(),
                    options: AppBoxInstallOptions {
                        move_file: true,
                        extract_and_run: true,
                        custom_name: None,
                    },
                },
            ),
            (
                &["lottus", "appbox", "remove", "demo"],
                IpcRequest::AppBoxRemove {
                    id: "demo".to_owned(),
                },
            ),
        ];
        for (argv, expected) in cases {
            let parsed = LottusCli::try_parse_from(*argv)
                .unwrap_or_else(|e| panic!("failed to parse {argv:?}: {e}"));
            assert_eq!(parsed.command.into_ipc_request(), *expected);
        }

        let dead_endpoint = unique_test_endpoint("cli-appbox-offline");
        let cli = LottusCli::try_parse_from([
            "lottus",
            "--json",
            "--endpoint",
            &dead_endpoint,
            "appbox",
            "list",
        ])
        .expect("parse offline appbox list");
        let (out, ok) = execute_cli(cli).await;
        assert!(ok);
        let parsed: serde_json::Value =
            serde_json::from_str(&out).expect("offline appbox list --json must be valid JSON");
        assert_eq!(parsed["kind"], "app_box_apps");
        assert!(parsed["data"]["items"].is_array());
    }

    #[tokio::test]
    async fn theme_cli_parses_all_subcommands_and_queries_offline_as_valid_json() {
        let cases: &[(&[&str], IpcRequest)] = &[
            (&["lottus", "theme", "status"], IpcRequest::ThemeStatus),
            (
                &["lottus", "theme", "set", "liquid-glass"],
                IpcRequest::ThemeSet {
                    mode: VisualThemeMode::LiquidGlass,
                },
            ),
            (
                &["lottus", "theme", "set", "obsidian-solid"],
                IpcRequest::ThemeSet {
                    mode: VisualThemeMode::ObsidianSolid,
                },
            ),
        ];
        for (argv, expected) in cases {
            let parsed = LottusCli::try_parse_from(*argv)
                .unwrap_or_else(|e| panic!("failed to parse {argv:?}: {e}"));
            assert_eq!(parsed.command.into_ipc_request(), *expected);
        }

        let dead_endpoint = unique_test_endpoint("cli-theme-offline");
        let cli = LottusCli::try_parse_from([
            "lottus",
            "--json",
            "--endpoint",
            &dead_endpoint,
            "theme",
            "status",
        ])
        .expect("parse offline theme status");
        let (out, ok) = execute_cli(cli).await;
        assert!(ok);
        let parsed: serde_json::Value =
            serde_json::from_str(&out).expect("offline theme status --json must be valid JSON");
        assert_eq!(parsed["kind"], "visual_theme");
        assert!(parsed["data"]["mode_slug"].is_string());
        assert!(parsed["data"]["plasma_theme"].is_string());
    }
}

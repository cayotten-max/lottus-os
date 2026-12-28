//! **`lottus`** — Unified `LottusOS` command-line tool speaking to `lottusd` over local IPC.

#![forbid(unsafe_code)]

mod cli;
mod format;

use std::fmt::Write as _;
use std::path::Path;
use std::process::ExitCode;

use clap::Parser;
use lottus_core::{DoctorSeverity, probe_host_doctor_base};
use lottus_ipc::{IpcClient, IpcResponse, resolve_endpoint};

use crate::cli::{Command, LottusCli};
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
    let client = IpcClient::new(endpoint.clone());
    let request = parsed.command.into_ipc_request();

    let (mut output, ok) = match client.send(request).await {
        Ok(resp) => {
            let (rendered, is_err) = format_response(&resp, parsed.json);
            (rendered, !is_err)
        }
        Err(err) if is_doctor => {
            // Even if lottusd is offline during an emergency Live Boot check,
            // run local probes cleanly so `--save-report` still writes diagnostics!
            let mut report = probe_host_doctor_base();
            if let Some(daemon_chk) = report.check_mut("daemon_ipc") {
                daemon_chk.severity = DoctorSeverity::Fail;
                daemon_chk.summary = format!("lottusd offline em {endpoint}");
                daemon_chk.detail = format!(
                    "Detalhe: {err} • Inicie com `systemctl start lottusd` (Linux) ou `cargo run -p lottusd` (Windows)."
                );
            }
            report.recompute_totals();
            let resp = IpcResponse::Doctor(report);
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
        AtomicFileOp, ColorSpace, DisplayInfo, DkmsStatus, GPU_UNLOCK_PHASE7_NOTICE, GpuTelemetry,
        GpuUnlockAction, GpuUnlockConfigState, GpuUnlockPreflight, GpuUnlockState,
        GpuUnlockTransactionReport, HdrStatus, KernelInfo, KernelPreemptMode, SecureBootState,
        SyncFeatures,
    };
    use lottus_ipc::{
        DaemonStatus, DisplayProfileArg, GameLaunchPlanSnapshot, GameLaunchResultSnapshot,
        GameStackComponentSnapshot, GameStackSnapshot, GpuSnapshot, IPC_PROTOCOL_VERSION, IpcError,
        IpcRequest, IpcResponse, KernelSnapshot, ProtonRuntimeSnapshot, SchedulerChoiceArg,
        ShellStatusSnapshot, unique_test_endpoint,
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
            (
                &["lottus", "gpu-unlock", "status"],
                IpcRequest::GpuUnlockStatus,
            ),
            (
                &["lottus", "--json", "gpu-unlock", "status"],
                IpcRequest::GpuUnlockStatus,
            ),
            (
                &["lottus", "gpu-unlock", "enable", "--dry-run"],
                IpcRequest::GpuUnlockAction {
                    action: GpuUnlockAction::Enable,
                    dry_run: true,
                },
            ),
            (
                &["lottus", "gpu-unlock", "disable", "--dry-run"],
                IpcRequest::GpuUnlockAction {
                    action: GpuUnlockAction::Disable,
                    dry_run: true,
                },
            ),
            (
                &["lottus", "gpu-unlock", "rollback"],
                IpcRequest::GpuUnlockAction {
                    action: GpuUnlockAction::Rollback,
                    dry_run: false,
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
                gpu_unlock_status: GPU_UNLOCK_PHASE7_NOTICE.to_owned(),
            },
        });
        let (kernel_human, kernel_err) = format_response(&kernel_resp, false);
        assert!(!kernel_err);
        assert!(kernel_human.contains("linux-lottus (Oficial)"));
        assert!(kernel_human.contains("Fase 7"));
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
        assert!(out.contains("Fase 7"));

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
        assert_eq!(parsed["data"]["checks"].as_array().map(Vec::len), Some(7));

        let _ = std::fs::remove_file(&report_path);
    }

    #[test]
    fn gpu_unlock_formatters_produce_valid_human_and_json_output() {
        let preflight = GpuUnlockPreflight {
            platform_os: "linux".to_owned(),
            kernel_release: "6.14.11-1-lottus".to_owned(),
            nvidia_gpu_detected: true,
            nvidia_gpu_model: Some("NVIDIA GeForce RTX 3060".to_owned()),
            kernel_headers_installed: true,
            kernel_headers_path: Some("/usr/lib/modules/6.14.11-1-lottus/build".to_owned()),
            dkms_status: DkmsStatus::Installed("0.1.0".to_owned()),
            secure_boot: SecureBootState::Disabled,
            cmdline_safe_block: None,
            module_loaded: false,
            config_state: GpuUnlockConfigState::BlacklistedDisabled,
            state: GpuUnlockState::Disabled,
            warnings: Vec::new(),
            summary: "Desativado (Opt-in Padrão) • Perfil: Gaming Puro".to_owned(),
        };

        let status_resp = IpcResponse::GpuUnlockStatus(preflight.clone());
        let (human, err) = format_response(&status_resp, false);
        assert!(!err);
        assert!(human.contains("RTX 3060"));
        assert!(human.contains("DKMS v0.1.0"));

        let (json_out, _) = format_response(&status_resp, true);
        let parsed: serde_json::Value =
            serde_json::from_str(&json_out).expect("gpu-unlock status --json must be valid JSON");
        assert_eq!(parsed["kind"], "gpu_unlock_status");
        assert_eq!(parsed["data"]["state"], "disabled");

        let tx_resp = IpcResponse::GpuUnlockAction(GpuUnlockTransactionReport {
            action: GpuUnlockAction::Enable,
            dry_run: true,
            applied: false,
            previous_state: GpuUnlockState::Disabled,
            resulting_state: GpuUnlockState::Enabled,
            backup_path: Some("/var/lib/lottus/gpu-unlock/backup-latest".to_owned()),
            planned_ops: vec![AtomicFileOp {
                path: "/etc/modules-load.d/lottus-gpu-unlock.conf".to_owned(),
                operation: "write_atomic".to_owned(),
                detail: "Opt-in".to_owned(),
            }],
            summary: "[Dry-Run] Plano validado".to_owned(),
            preflight,
        });
        let (tx_human, tx_err) = format_response(&tx_resp, false);
        assert!(!tx_err);
        assert!(tx_human.contains("DRY-RUN"));
        assert!(tx_human.contains("write_atomic"));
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
}

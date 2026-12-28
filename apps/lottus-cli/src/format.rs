//! Human-readable Portuguese output, valid `--json` serialization, and friendly offline error messages.

use std::fmt::Write as _;

use lottus_core::{DoctorReport, GpuUnlockPreflight, GpuUnlockTransactionReport, HdrStatus};
use lottus_ipc::{
    DaemonStatus, DisplaySnapshot, FpsOverlaySnapshot, GameLaunchPlanSnapshot,
    GameLaunchResultSnapshot, GameStackSnapshot, GameSummary, GpuSnapshot, IpcError, IpcResponse,
    KernelSnapshot, PackageActionReport, PackageSummary, SchedulerSnapshot, ShellStatusSnapshot,
};
use serde::Serialize;

#[derive(Debug, Serialize)]
struct JsonErrorOutput<'a> {
    ok: bool,
    error: &'a str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    endpoint: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hint_windows: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hint_linux: Option<&'static str>,
}

/// Formats an [`IpcResponse`] as either pretty JSON (`--json`) or human-readable terminal text.
///
/// Returns `(output_text, is_error)` so callers can set the process exit code cleanly.
pub fn format_response(response: &IpcResponse, as_json: bool) -> (String, bool) {
    let is_error = matches!(response, IpcResponse::Error(_));
    if as_json {
        let json = serde_json::to_string_pretty(response).unwrap_or_else(|err| {
            format!(r#"{{"kind":"error","data":{{"code":"serialize","message":"{err}"}}}}"#)
        });
        return (json, is_error);
    }

    let text = match response {
        IpcResponse::Pong {
            version,
            protocol_version,
            uptime_secs,
            endpoint,
        } => format!(
            "PONG — lottusd v{version} (protocolo v{protocol_version}, uptime {uptime_secs}s)\nEndpoint: {endpoint}"
        ),
        IpcResponse::ShuttingDown { message } => format!("[lottusd] {message}"),
        IpcResponse::Status(s) => format_status(s),
        IpcResponse::Gpu(g) => format_gpu(g),
        IpcResponse::Displays(d) => format_displays(d),
        IpcResponse::Scheduler(s) => format_scheduler(s),
        IpcResponse::Packages {
            query,
            backend_label,
            items,
        } => format_packages(query.as_deref(), backend_label, items),
        IpcResponse::PackageAction(report) => format_pkg_action(report),
        IpcResponse::Games { items } => format_games(items),
        IpcResponse::GamePlan(plan) => format_game_plan(plan),
        IpcResponse::GameStack(stack) => format_game_stack(stack),
        IpcResponse::GameLaunch(res) => format_game_launch(res),
        IpcResponse::FpsOverlay(fps) => format_fps_overlay(fps),
        IpcResponse::Kernel(kernel) => format_kernel(kernel),
        IpcResponse::ShellStatus(shell) => format_shell_status(shell),
        IpcResponse::Doctor(report) => format_doctor(report),
        IpcResponse::GpuUnlockStatus(preflight) => format_gpu_unlock_status(preflight),
        IpcResponse::GpuUnlockAction(report) => format_gpu_unlock_action(report),
        IpcResponse::Error(err) => format!("Erro [{}]: {}", err.code, err.message),
    };

    (text, is_error)
}

/// Formats an [`IpcError`] into a friendly, actionable message (or valid JSON under `--json`).
pub fn format_ipc_error(err: &IpcError, as_json: bool) -> String {
    match err {
        IpcError::DaemonUnavailable { endpoint, detail } => {
            if as_json {
                let payload = JsonErrorOutput {
                    ok: false,
                    error: "daemon_unavailable",
                    message: format!(
                        "O daemon lottusd não está em execução em {endpoint} ({detail})."
                    ),
                    endpoint: Some(endpoint),
                    hint_windows: Some("cargo run -p lottusd"),
                    hint_linux: Some("systemctl start lottusd"),
                };
                serde_json::to_string_pretty(&payload)
                    .unwrap_or_else(|_| r#"{"ok":false,"error":"daemon_unavailable"}"#.to_owned())
            } else {
                format!(
                    "O daemon `lottusd` não está rodando em `{endpoint}`.\n\
                     Para iniciá-lo:\n  \
                     • Windows (Dev): cargo run -p lottusd\n  \
                     • Linux:         systemctl start lottusd\n\
                     (Ou informe outro caminho com --endpoint <caminho>)"
                )
            }
        }
        other => {
            if as_json {
                let payload = JsonErrorOutput {
                    ok: false,
                    error: "ipc_error",
                    message: other.to_string(),
                    endpoint: None,
                    hint_windows: None,
                    hint_linux: None,
                };
                serde_json::to_string_pretty(&payload)
                    .unwrap_or_else(|_| r#"{"ok":false,"error":"ipc_error"}"#.to_owned())
            } else {
                format!("Falha de comunicação IPC com lottusd: {other}")
            }
        }
    }
}

fn format_status(s: &DaemonStatus) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{} ({}) — lottusd v{} (protocolo v{})",
        s.os_name, s.codename, s.version, s.protocol_version
    );
    let _ = writeln!(
        out,
        "  Sistema:     {} • Backend: {} • PID: {} • Uptime: {}s",
        s.platform_os, s.platform_backend, s.pid, s.uptime_secs
    );
    let _ = writeln!(
        out,
        "  IPC:         {}{}",
        s.endpoint,
        if s.in_memory_db {
            " (SQLite em memória)"
        } else {
            ""
        }
    );
    let _ = writeln!(
        out,
        "  GPU:         {} [{}] — {}°C • Uso {}% • VRAM {} / {} MiB",
        s.gpu_model,
        s.gpu_source,
        s.gpu_temp_c,
        s.gpu_util_percent,
        s.vram_used_mib,
        s.vram_total_mib
    );
    let _ = writeln!(
        out,
        "  CPU / RAM:   {} ({} threads, {:.1}%) • RAM {} / {} MiB",
        s.cpu_brand, s.logical_cores, s.cpu_usage_percent, s.ram_used_mib, s.ram_total_mib
    );
    let _ = writeln!(
        out,
        "  Escalonador: {} ({})",
        s.active_scheduler, s.scheduler_profile
    );
    let _ = writeln!(out, "  Kernel:      {}", s.kernel_summary);
    let _ = write!(
        out,
        "  LottusFPS:   {} ({})",
        s.fps_overlay_preset, s.fps_overlay_backend
    );
    out
}

fn format_gpu(g: &GpuSnapshot) -> String {
    let t = &g.telemetry;
    let power = t
        .power_draw_watts()
        .map_or_else(|| "N/D".to_owned(), |w| format!("{w:.1} W"));
    let fan = t
        .fan_speed_percent
        .map_or_else(|| "N/D".to_owned(), |f| format!("{f}%"));

    let mut out = String::new();
    let _ = writeln!(out, "GPU: {} [{}]", t.name, g.source_label);
    let _ = writeln!(out, "  Temperatura: {} °C", t.temperature_celsius);
    let _ = writeln!(out, "  Uso GPU:     {}%", t.utilization_percent);
    let _ = writeln!(
        out,
        "  VRAM:        {} / {} MiB ({}%)",
        t.vram_used_mib,
        t.vram_total_mib,
        t.vram_usage_percent()
    );
    let _ = writeln!(
        out,
        "  Clocks:      Núcleo {} MHz • Memória {} MHz",
        t.graphics_clock_mhz, t.memory_clock_mhz
    );
    let _ = write!(out, "  Potência:    {power} • Ventoinha: {fan}");
    if let Some(reason) = &g.fallback_reason {
        let _ = write!(out, "\n  Fallback:    {reason}");
    }
    out
}

fn format_displays(d: &DisplaySnapshot) -> String {
    let mut out = String::new();
    let mode = if d.simulated { "Simulado" } else { "Real" };
    let preset = d.active_preset.as_deref().unwrap_or("Personalizado");
    let _ = writeln!(
        out,
        "Displays ({} • {mode}) — Perfil ativo: {preset}",
        d.backend_label
    );
    for disp in &d.displays {
        let hdr = match disp.hdr {
            HdrStatus::Enabled { max_luminance_nits } => {
                format!("HDR10 ON ({max_luminance_nits} nits)")
            }
            HdrStatus::SupportedDisabled => "HDR OFF (suportado)".to_owned(),
            HdrStatus::Unsupported => "SDR".to_owned(),
        };
        let primary = if disp.is_primary { " [Principal]" } else { "" };
        let _ = writeln!(
            out,
            "  • {} ({}){} — {}x{} @ {}Hz | Escala {}% | VRR {} | {} | SDR {} nits",
            disp.id,
            disp.name,
            primary,
            disp.width_px,
            disp.height_px,
            disp.refresh_rate_hz,
            disp.scale_percent,
            if disp.vrr_enabled { "ON" } else { "OFF" },
            hdr,
            disp.sdr_brightness_nits
        );
    }
    out.trim_end().to_owned()
}

fn format_scheduler(s: &SchedulerSnapshot) -> String {
    let mode = if s.simulated { "Simulado" } else { "Ativo" };
    format!(
        "Escalonador CPU ({} • {mode})\n  Ativo:     {}\n  Perfil:    {:?}\n  sched_ext: {}",
        s.backend_label,
        s.status.active_scheduler,
        s.status.profile,
        if s.status.sched_ext_active {
            "Sim"
        } else {
            "Não"
        }
    )
}

fn format_packages(query: Option<&str>, backend_label: &str, items: &[PackageSummary]) -> String {
    let mut out = String::new();
    match query {
        Some(q) => {
            let _ = writeln!(
                out,
                "Busca LottusStore \"{q}\" ({backend_label}) — {} resultado(s)",
                items.len()
            );
        }
        None => {
            let _ = writeln!(
                out,
                "Pacotes instalados ({backend_label}) — {} pacote(s)",
                items.len()
            );
        }
    }

    if items.is_empty() {
        out.push_str("  Nenhum pacote encontrado.");
        return out;
    }

    for pkg in items {
        let badge = if pkg.installed {
            "[Instalado]"
        } else {
            "[Disponível]"
        };
        let _ = writeln!(
            out,
            "  • {} ({}) v{} {} — {} [{}]",
            pkg.name, pkg.package_id, pkg.version, badge, pkg.source, pkg.category
        );
        let _ = writeln!(out, "    Comando: {}", pkg.terminal_command);
    }
    out.trim_end().to_owned()
}

fn format_pkg_action(report: &PackageActionReport) -> String {
    format!(
        "{}\n  Pacote:  {} ({})\n  Comando: {}",
        report.summary, report.package_id, report.source, report.terminal_command
    )
}

fn format_games(items: &[GameSummary]) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "LottusGame Center — {} jogo(s)", items.len());
    if items.is_empty() {
        out.push_str("  Biblioteca vazia.");
        return out;
    }
    for g in items {
        let safe = if g.online_safe_mode {
            "Modo Seguro Online"
        } else {
            "Perfil Livre"
        };
        let fav = if g.favorite { "★ " } else { "" };
        let _ = writeln!(
            out,
            "  • {fav}{} [id: {}] — {} • {} • {}",
            g.title, g.id, g.platform, g.runtime, safe
        );
    }
    out.trim_end().to_owned()
}

fn format_game_plan(p: &GameLaunchPlanSnapshot) -> String {
    let mut out = String::new();
    let safe_badge = if p.online_safe_mode {
        "ATIVO (Anti-Cheat Protegido)"
    } else {
        "Desativado"
    };
    let _ = writeln!(out, "Plano umu-launcher — {} ({})", p.title, p.platform);
    let _ = writeln!(out, "  Runtime:            {}", p.runtime);
    let _ = writeln!(out, "  Modo Seguro Online: {safe_badge}");
    let _ = writeln!(out, "  Aviso:              {}", p.online_safe_notice);
    if !p.blocked_items.is_empty() {
        let _ = writeln!(out, "  Bloqueados:         {}", p.blocked_items.join(", "));
    }
    let _ = write!(out, "  Comando:            {}", p.shell_preview);
    out
}

fn format_game_stack(s: &GameStackSnapshot) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "Saúde do Gaming Stack — {}", s.summary);
    let _ = writeln!(
        out,
        "  Plataforma: {} • NTSYNC: {}",
        s.platform,
        if s.ntsync_available {
            "Ativo"
        } else {
            "Ausente"
        }
    );
    if !s.proton_runtimes.is_empty() {
        let _ = writeln!(out, "  Runtimes Proton detectados:");
        for rt in &s.proton_runtimes {
            let _ = writeln!(out, "    • {} [{}] — {}", rt.name, rt.kind, rt.path);
        }
    }
    let _ = writeln!(out, "  Componentes:");
    for comp in &s.components {
        let path_suffix = comp
            .detected_path
            .as_deref()
            .map_or_else(String::new, |p| format!(" ({p})"));
        let opt_tag = if comp.optional { " [Opcional]" } else { "" };
        let _ = writeln!(
            out,
            "    • [{}] {}{opt_tag}{path_suffix} — {}",
            comp.status_label, comp.name, comp.detail
        );
    }
    out.trim_end().to_owned()
}

fn format_game_launch(r: &GameLaunchResultSnapshot) -> String {
    let mut out = String::new();
    let status = if r.process_spawned {
        r.pid.map_or_else(
            || "Processo Iniciado".to_owned(),
            |pid| format!("Processo Iniciado (PID {pid})"),
        )
    } else {
        "Simulação Dry-Run Concluída".to_owned()
    };
    let _ = writeln!(
        out,
        "Lançamento LottusGame Center — {} [{} • {}]",
        r.title, r.mode, status
    );
    let _ = writeln!(out, "  Backend:            {}", r.backend_label);
    let _ = writeln!(
        out,
        "  Modo Seguro Online: {}",
        if r.online_safe_mode {
            "ATIVO (Anti-Cheat Protegido)"
        } else {
            "Desativado"
        }
    );
    if !r.removed_env_keys.is_empty() {
        let _ = writeln!(
            out,
            "  Env Sanitizado:     {}",
            r.removed_env_keys.join(", ")
        );
    }
    if !r.blocked_items.is_empty() {
        let _ = writeln!(out, "  Bloqueados:         {}", r.blocked_items.join(", "));
    }
    let _ = writeln!(out, "  Comando:            {}", r.shell_preview);
    for line in &r.log_lines {
        let _ = writeln!(out, "  {line}");
    }
    out.trim_end().to_owned()
}

fn format_fps_overlay(f: &FpsOverlaySnapshot) -> String {
    format!(
        "LottusFPS Overlay ({})\n  Preset: {} • Estilo: {} • Canto: {}\n  Stack:  {}\n  Env:    {}",
        f.backend_label, f.preset, f.style, f.corner, f.layer_stack, f.shell_env_prefix
    )
}

fn format_kernel(k: &KernelSnapshot) -> String {
    let mut out = String::new();
    let flavor = if k.simulated {
        "Windows Dev"
    } else if k.info.is_lottus_kernel {
        "linux-lottus (Oficial)"
    } else {
        "Linux Genérico"
    };
    let bore_label = match k.info.bore_enabled {
        Some(true) => "Ativo",
        Some(false) => "Disponível (Desativado)",
        None => "Ausente",
    };

    let _ = writeln!(out, "Kernel LottusOS — {} [{flavor}]", k.info.os_release);
    let _ = writeln!(out, "  Preempção:   {}", k.info.preempt_mode.label());
    let _ = writeln!(
        out,
        "  Escalonador: {} • sched_ext: {} • BORE: {bore_label}",
        k.info.active_scheduler,
        if k.info.sched_ext_available {
            "Disponível"
        } else {
            "Ausente"
        }
    );
    let _ = writeln!(
        out,
        "  NTSYNC:      {}",
        if k.info.ntsync_available {
            "Ativo (/dev/ntsync)"
        } else {
            "Ausente"
        }
    );
    let _ = writeln!(out, "  gpu-unlock:  {}", k.info.gpu_unlock_status);
    if !k.info.version_string.is_empty() {
        let _ = writeln!(out, "  Versão:      {}", k.info.version_string);
    }
    if !k.info.cmdline.is_empty() {
        let _ = writeln!(out, "  Cmdline:     {}", k.info.cmdline);
    }
    out.trim_end().to_owned()
}

fn format_shell_status(s: &ShellStatusSnapshot) -> String {
    let mut out = String::new();
    let wayland_state = if s.wayland_session_active {
        format!(
            "Ativa ({})",
            s.wayland_display.as_deref().unwrap_or("wayland-0")
        )
    } else {
        "Inativa / Prévia".to_owned()
    };
    let _ = writeln!(
        out,
        "LottusOS Shell ({}) — Sessão Wayland: {wayland_state}",
        s.platform_os
    );
    let _ = writeln!(out, "  Compositor:   {}", s.target_compositor);
    let _ = writeln!(
        out,
        "  lottus-shell: {}",
        if s.shell_binary_available {
            "Binário pronto"
        } else {
            "Não encontrado no PATH"
        }
    );
    let _ = writeln!(
        out,
        "  Perfil HDR:   {} • Monitores: {} • Alvo: {}Hz",
        s.hdr_profile_label,
        s.displays.len(),
        s.target_refresh_hz
    );
    for disp in &s.displays {
        let hdr = match disp.hdr {
            HdrStatus::Enabled { max_luminance_nits } => {
                format!("HDR10 ({max_luminance_nits} nits)")
            }
            HdrStatus::SupportedDisabled => "HDR OFF".to_owned(),
            HdrStatus::Unsupported => "SDR".to_owned(),
        };
        let _ = writeln!(
            out,
            "    • {} ({}) — {}x{} @ {}Hz | Escala {}% | {}",
            disp.id,
            disp.name,
            disp.width_px,
            disp.height_px,
            disp.refresh_rate_hz,
            disp.scale_percent,
            hdr
        );
    }
    let _ = write!(out, "  Nota:         {}", s.note);
    out
}

fn format_doctor(r: &DoctorReport) -> String {
    let mut out = String::new();
    let mode = if r.is_live_iso { "Live ISO" } else { "Sistema" };
    let _ = writeln!(
        out,
        "{} ({}) — lottus doctor [{mode} • {} • Geral: {}]",
        r.os_name,
        r.codename,
        r.platform_os,
        r.overall_status.tag()
    );
    let _ = writeln!(
        out,
        "  Resumo: {} OK • {} AVISO • {} FALHA",
        r.pass_count, r.warn_count, r.fail_count
    );
    for chk in &r.checks {
        let _ = writeln!(
            out,
            "  [{}] {} — {}",
            chk.severity.tag(),
            chk.pillar,
            chk.summary
        );
        let _ = writeln!(out, "        {}", chk.detail);
    }
    let _ = write!(
        out,
        "  GPU Unlock (Fase 7 Atômico): {}",
        r.gpu_unlock_notice
    );
    out
}

fn format_gpu_unlock_status(p: &GpuUnlockPreflight) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "LottusOS GPU Unlock Atômico ({}) — {}",
        p.platform_os,
        p.state.label()
    );
    let _ = writeln!(out, "  Perfil Boot:   {}", p.state.boot_profile_label());
    let _ = writeln!(out, "  Kernel:        {}", p.kernel_release);
    let _ = writeln!(
        out,
        "  GPU NVIDIA:    {}",
        p.nvidia_gpu_model
            .as_deref()
            .unwrap_or(if p.nvidia_gpu_detected {
                "Detectada"
            } else {
                "Não detectada"
            })
    );
    let _ = writeln!(
        out,
        "  Headers DKMS:  {}",
        p.kernel_headers_path
            .as_deref()
            .unwrap_or(if p.kernel_headers_installed {
                "Instalados"
            } else {
                "Ausentes (instale linux-lottus-headers ou linux-headers)"
            })
    );
    let _ = writeln!(out, "  Status DKMS:   {}", p.dkms_status.label());
    let _ = writeln!(out, "  Secure Boot:   {}", p.secure_boot.label());
    let _ = writeln!(out, "  Configuração:  {}", p.config_state.label());
    let _ = writeln!(
        out,
        "  Módulo ativo:  {}",
        if p.module_loaded {
            "Carregado (/sys/module/lottus_gpu_unlock)"
        } else {
            "Inativo"
        }
    );
    if let Some(flag) = &p.cmdline_safe_block {
        let _ = writeln!(out, "  Bloqueio Boot: {flag} (Modo Seguro ativo)");
    }
    for warn in &p.warnings {
        let _ = writeln!(out, "  [Aviso] {warn}");
    }
    out.trim_end().to_owned()
}

fn format_gpu_unlock_action(r: &GpuUnlockTransactionReport) -> String {
    let mut out = String::new();
    let mode_tag = if r.dry_run { "DRY-RUN" } else { "APLICADO" };
    let _ = writeln!(
        out,
        "LottusOS GPU Unlock [{mode_tag}] — Ação: {}",
        r.action.label()
    );
    let _ = writeln!(
        out,
        "  Transição: {} -> {}",
        r.previous_state.label(),
        r.resulting_state.label()
    );
    let _ = writeln!(out, "  Resumo:    {}", r.summary);
    if let Some(backup) = &r.backup_path {
        let _ = writeln!(out, "  Backup:    {backup}");
    }
    if !r.planned_ops.is_empty() {
        let _ = writeln!(out, "  Plano atômico de arquivos:");
        for op in &r.planned_ops {
            let _ = writeln!(out, "    • [{}] {} — {}", op.operation, op.path, op.detail);
        }
    }
    out.trim_end().to_owned()
}

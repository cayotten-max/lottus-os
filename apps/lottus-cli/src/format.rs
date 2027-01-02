//! Human-readable Portuguese output, valid `--json` serialization, and friendly offline error messages.

use std::fmt::Write as _;

use lottus_core::{
    AppBoxEntry, AppBoxMutationReport, AppImageInspection, DoctorReport, GamingProStatus,
    HarmonizedAppEntry, HarmonizerMutationReport, HdrStatus, VisualThemeStatus,
};
use lottus_ipc::{
    AiBenchSnapshot, AiHistorySnapshot, AiStatusSnapshot, DaemonStatus, DisplaySnapshot,
    FpsOverlaySnapshot, GameLaunchPlanSnapshot, GameLaunchResultSnapshot, GameStackSnapshot,
    GameSummary, GpuSnapshot, IpcError, IpcResponse, KernelSnapshot, PackageActionReport,
    PackageSummary, SchedulerSnapshot, ShellStatusSnapshot,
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
        IpcResponse::AiStatus(status) => format_ai_status(status),
        IpcResponse::AiBench(bench) => format_ai_bench(bench),
        IpcResponse::AiHistory(history) => format_ai_history(history),
        IpcResponse::GamingPro(gaming) => format_gaming_pro(gaming),
        IpcResponse::HarmonizeApps { items } => format_harmonize_list(items),
        IpcResponse::HarmonizeApp(app) => format_harmonize_app(app),
        IpcResponse::HarmonizeMutation(report) => format_harmonize_mutation(report),
        IpcResponse::AppBoxApps { items } => format_appbox_list(items),
        IpcResponse::AppBoxInspection(info) => format_appbox_inspection(info),
        IpcResponse::AppBoxMutation(report) => format_appbox_mutation(report),
        IpcResponse::VisualTheme(theme) => format_visual_theme(theme),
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
    out.trim_end().to_owned()
}

fn format_ai_status(s: &AiStatusSnapshot) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "Lottus AI Hub — Perfil: {} (Histórico: {} execuções)",
        s.execution_profile, s.history_count
    );
    let _ = writeln!(out, "  Descrição:   {}", s.execution_profile_desc);
    let _ = writeln!(
        out,
        "  GPU / VRAM:  {} [{}] — {}/{} MiB usados ({} MiB livres | Orçamento IA: {} MiB)",
        s.vram_budget.gpu_model,
        s.vram_budget.gpu_source,
        s.vram_budget.used_mib,
        s.vram_budget.total_mib,
        s.vram_budget.free_mib,
        s.vram_budget.safe_ai_budget_mib
    );
    let _ = writeln!(out, "  Classe VRAM: {}", s.vram_budget.tier_label);
    let _ = writeln!(out, "  Runtimes Locais:");
    for rt in &s.runtimes {
        let _ = writeln!(
            out,
            "    • {:<10} [{}] {} — {}",
            rt.name, rt.state_label, rt.endpoint, rt.detail
        );
    }
    let _ = writeln!(out, "  Modelos Recomendados (12 GB):");
    for rec in &s.vram_budget.recommendations {
        let _ = writeln!(
            out,
            "    • [{}] {} ({}, ~{} MiB) — {}",
            rec.fit_label, rec.family, rec.quantization, rec.required_vram_mib, rec.note
        );
    }
    if let Some(ab) = &s.ab_comparison {
        let _ = writeln!(out, "  Comparativo: {}", ab.summary);
    }
    out.trim_end().to_owned()
}

fn format_ai_bench(b: &AiBenchSnapshot) -> String {
    let mut out = String::new();
    let r = &b.result;
    let _ = writeln!(
        out,
        "Lottus AI Benchmark FP16 [{}] — {}",
        r.cohort_label, r.mode_label
    );
    let _ = writeln!(
        out,
        "  GPU:        {} ({}°C • {} MHz • VRAM pico: {} MiB)",
        r.gpu_model, r.gpu_temp_c, r.gpu_clock_mhz, r.peak_vram_mib
    );
    let _ = writeln!(
        out,
        "  Desempenho: {:.2} TFLOPS est. ({:.2} GFLOPS medidos) • ~{:.1} tokens/s",
        r.estimated_tflops, r.measured_gflops, r.estimated_tokens_per_sec
    );
    let _ = writeln!(
        out,
        "  Latência:   p50 {:.2} ms • p95 {:.2} ms ({} iterações {}x{})",
        r.p50_ms, r.p95_ms, r.iterations, r.matrix_dim, r.matrix_dim
    );
    if let Some(ab) = &b.ab_comparison {
        let _ = writeln!(out, "  Delta:      {}", ab.summary);
    }
    if let Some(path) = &b.history_path {
        let _ = writeln!(
            out,
            "  Histórico:  {} ({} registros)",
            path, b.history_count
        );
    }
    out.trim_end().to_owned()
}

fn format_ai_history(h: &AiHistorySnapshot) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "Lottus AI Benchmark — Histórico ({} registros)",
        h.entries.len()
    );
    if let Some(ab) = &h.ab_comparison {
        let _ = writeln!(out, "  Comparativo A/B: {}", ab.summary);
    }
    if h.entries.is_empty() {
        let _ = writeln!(
            out,
            "  Nenhum benchmark salvo ainda. Execute `lottus ai bench --quick`."
        );
    } else {
        for (idx, e) in h.entries.iter().take(15).enumerate() {
            let _ = writeln!(
                out,
                "  {:>2}. [{}] {:.2} TFLOPS ({:.2} GFLOPS) | ~{:.1} tok/s | p50 {:.2} ms | {}°C | {} MiB | {}",
                idx + 1,
                e.cohort_label,
                e.estimated_tflops,
                e.measured_gflops,
                e.estimated_tokens_per_sec,
                e.p50_ms,
                e.gpu_temp_c,
                e.peak_vram_mib,
                e.mode
            );
        }
    }
    out.trim_end().to_owned()
}

fn format_gaming_pro(g: &GamingProStatus) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "Lottus Gaming Pro — Modo: {}", g.mode_label);
    let _ = writeln!(
        out,
        "  GPU:          {} ({})",
        g.gpu_vendor.label(),
        g.gpu_summary
    );
    let _ = writeln!(
        out,
        "  Escalonador:  {} (sched_ext: {} • scx_loader: {})",
        g.active_scheduler,
        if g.sched_ext_available {
            "Disponível"
        } else {
            "Ausente — Fallback EEVDF"
        },
        if g.scx_loader_available {
            "Pronto"
        } else {
            "Ausente"
        }
    );
    let zram_size = g.zram.active_size_mib.map_or_else(
        || {
            g.zram
                .configured_size
                .clone()
                .unwrap_or_else(|| "N/D".to_owned())
        },
        |mib| format!("{mib} MiB ativos"),
    );
    let swappiness = g
        .zram
        .swappiness
        .map_or_else(|| "N/D".to_owned(), |v| v.to_string());
    let _ = writeln!(
        out,
        "  ZRAM:         {} ({}) • swappiness={} • Estado: {}",
        g.zram.algorithm,
        zram_size,
        swappiness,
        if g.zram.active {
            "Ativo"
        } else if g.zram.configured {
            "Configurado"
        } else {
            "Inativo"
        }
    );
    let _ = writeln!(
        out,
        "  GameMode:     {} • Conflito ananicy-cpp: {} • MangoHud: {}",
        if g.gamemode_available {
            "Pronto"
        } else {
            "Ausente"
        },
        if g.ananicy_conflict_detected {
            "DETECTADO (desative ananicy-cpp)"
        } else {
            "Nenhum (0 conflito)"
        },
        if g.mangohud_available {
            "Pronto (LOTTUS_HUD=1)"
        } else {
            "Ausente"
        }
    );
    let _ = writeln!(
        out,
        "  Energia:      perfil '{}' ({})",
        g.power_profile, g.hardware_tuning.form_factor_label
    );
    let _ = writeln!(
        out,
        "  Hardware:     {} [repo: {} • I/O: {}]",
        g.hardware_tuning.compact_badge,
        g.hardware_tuning.cachyos_repo_tier,
        g.hardware_tuning.storage_label
    );
    let _ = writeln!(
        out,
        "  Wrapper:      {} ({})",
        g.launch_command,
        if g.wrapper_available {
            "/usr/bin/lottus-game-run pronto"
        } else {
            "wrapper ausente no PATH"
        }
    );
    for note in &g.notes {
        let _ = writeln!(out, "  [Nota] {note}");
    }
    out.trim_end().to_owned()
}

fn format_harmonize_list(items: &[HarmonizedAppEntry]) -> String {
    let mut out = String::new();
    let managed = items.iter().filter(|a| a.managed_by_lottus).count();
    let _ = writeln!(
        out,
        "Lottus App Harmonizer — {} aplicativo(s) detectado(s) ({managed} harmonizado(s))",
        items.len()
    );
    if items.is_empty() {
        out.push_str("  Nenhum aplicativo .desktop ou Flatpak encontrado.");
        return out;
    }
    for app in items {
        let status_tag = if app.managed_by_lottus {
            "[Harmonizado]"
        } else if app.curated_profile.is_some() {
            "[Recomendado]"
        } else {
            "[Padrão]"
        };
        let _ = writeln!(
            out,
            "  • {} ({}) [{} • {}] {} — {}",
            app.name, app.id, app.kind_label, app.toolkit_label, status_tag, app.summary
        );
    }
    out.trim_end().to_owned()
}

fn format_harmonize_app(app: &HarmonizedAppEntry) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "Lottus App Harmonizer — {} ({})", app.name, app.id);
    let _ = writeln!(
        out,
        "  Origem:       {} • Toolkit: {}",
        app.kind_label, app.toolkit_label
    );
    let _ = writeln!(
        out,
        "  Estado:       {}",
        if app.managed_by_lottus {
            "Harmonizado pelo LottusOS"
        } else {
            "Padrão do sistema"
        }
    );
    let _ = writeln!(
        out,
        "  Perfil ativo: {} | Escala {} | {}",
        app.active_profile.backend.label(),
        app.active_profile.scale.label(),
        app.active_profile.appearance.label()
    );
    if let Some(path) = &app.override_path {
        let _ = writeln!(out, "  Override:     {path}");
    }
    if let Some(rec) = app.curated_profile {
        let _ = writeln!(
            out,
            "  Recomendado:  {} ({})",
            rec.summary_label(),
            app.curated_reason
                .as_deref()
                .unwrap_or("Perfil curado LottusOS")
        );
    }
    out.trim_end().to_owned()
}

fn format_harmonize_mutation(report: &HarmonizerMutationReport) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{}", report.message);
    let _ = writeln!(
        out,
        "  Aplicativo:   {} ({}) [{}]",
        report.app.name, report.app.id, report.app.kind_label
    );
    let _ = writeln!(out, "  Perfil:       {}", report.app.summary);
    if let Some(path) = &report.override_path {
        let _ = writeln!(out, "  Arquivo:      {path}");
    }
    out.trim_end().to_owned()
}

fn format_appbox_list(items: &[AppBoxEntry]) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "Lottus AppBox — {} AppImage(s) instalado(s)",
        items.len()
    );
    if items.is_empty() {
        out.push_str(
            "  Nenhum AppImage instalado ainda. Use `lottus appbox install <arquivo.AppImage>` ou abra o Lottus AppBox.",
        );
        return out;
    }
    for app in items {
        let ver = app
            .version
            .as_deref()
            .map_or_else(String::new, |v| format!(" v{v}"));
        let harm = if app.harmonized { " [Harmonizado]" } else { "" };
        let _ = writeln!(
            out,
            "  • {}{ver} (id: {} • desktop: {}){harm}",
            app.name, app.id, app.desktop_id
        );
        let _ = writeln!(
            out,
            "    Binário: {} (SHA-256: {})",
            app.installed_path, app.sha256_short
        );
    }
    out.trim_end().to_owned()
}

fn format_appbox_inspection(info: &AppImageInspection) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "Lottus AppBox — Inspeção Segura: {}", info.name);
    let _ = writeln!(
        out,
        "  Slug / ID:    {} (Harmonizer: {})",
        info.slug, info.desktop_id
    );
    if let Some(ver) = &info.version {
        let _ = writeln!(out, "  Versão:       {ver}");
    }
    let _ = writeln!(
        out,
        "  Formato:      {} (offset SquashFS: {})",
        info.format_label,
        info.squashfs_offset
            .map_or_else(|| "N/D".to_owned(), |o| o.to_string())
    );
    let _ = writeln!(
        out,
        "  Tamanho:      {} bytes • SHA-256: {}",
        info.size_bytes, info.sha256_short
    );
    let _ = writeln!(
        out,
        "  Estado:       {} • FUSE: {}",
        if info.already_installed {
            "Já instalado (reinstalação atualizará o app)"
        } else {
            "Pronto para instalar"
        },
        if info.fuse_available {
            "Disponível"
        } else {
            "Indisponível (recomendado --extract-and-run)"
        }
    );
    out.trim_end().to_owned()
}

fn format_appbox_mutation(report: &AppBoxMutationReport) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{}", report.message);
    let _ = writeln!(
        out,
        "  Aplicativo:   {} (id: {} • desktop: {})",
        report.entry.name, report.entry.id, report.entry.desktop_id
    );
    let _ = writeln!(out, "  AppImage:     {}", report.entry.installed_path);
    let _ = writeln!(out, "  Atalho:       {}", report.entry.desktop_path);
    out.trim_end().to_owned()
}

fn format_visual_theme(theme: &VisualThemeStatus) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "LottusOS Visual Theme — {}", theme.mode_label);
    let _ = writeln!(out, "  Modo:         {}", theme.mode_slug);
    let _ = writeln!(out, "  Tema Plasma:  {}", theme.plasma_theme);
    let _ = writeln!(
        out,
        "  KWin Vidro:   Blur {} • Contraste {}",
        if theme.blur_enabled { "ON" } else { "OFF" },
        if theme.contrast_enabled { "ON" } else { "OFF" }
    );
    let _ = writeln!(
        out,
        "  Animações:    Lâmpada Mágica {} • Scale {} • Ritmo {}x",
        if theme.magic_lamp_enabled {
            "ON"
        } else {
            "OFF"
        },
        if theme.scale_enabled { "ON" } else { "OFF" },
        theme.animation_duration_factor
    );
    let _ = writeln!(
        out,
        "  Gaming 0 FPS: {}",
        if theme.gaming_direct_scanout_safe {
            "Direct Scanout / AllowTearing / VRR preservados"
        } else {
            "Verifique [Compositing]/[Wayland] em kwinrc"
        }
    );
    let _ = write!(out, "  Aplicado via: {}", theme.applied_via);
    out
}

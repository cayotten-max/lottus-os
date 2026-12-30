//! Runtime backend operations for **Lottus Update Center** (`update-center-status`,
//! `update-center-upgrade-system`, `update-center-snapshot-create`,
//! `update-center-snapshot-rollback`, `update-center-toggle-gpu-unlock`,
//! `update-center-enable-v3`) — `#![forbid(unsafe_code)]`.

use std::fs;
use std::path::Path;
use std::process::Command;

use lottus_store_core::{
    PostUpgradeVerification, SnapperSnapshot, StoreError, StoreResult, UpdateHelperAction,
    UpdatePreflightResult, build_update_helper_command, evaluate_update_preflight,
    parse_snapper_csv, verify_post_upgrade_dual_kernel,
};
use serde::Serialize;

use crate::ops::{append_history, emit_progress, has_btrfs_snapper_host, is_live_iso_host};

/// Read-only system health diagnostics displayed in Tab 3 (*Saúde & Avançado*) with Copy Report.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Serialize)]
pub struct SystemHealthDiagnostics {
    /// Active kernel string (`uname -r`).
    pub kernel: String,
    /// Concise GPU / `nvidia-smi` summary.
    pub nvidia_summary: String,
    /// Raw `dkms status` summary.
    pub dkms_status: String,
    /// `PipeWire` status (`"Ativo"` / `"Inativo"`).
    pub pipewire_status: String,
    /// Root filesystem & free space summary.
    pub disk_summary: String,
    /// Total Snapper snapshots detected.
    pub snapshot_count: usize,
    /// UFW firewall status.
    pub ufw_status: String,
    /// Active power profile (`powerprofilesctl get`) and CPU governor.
    pub power_summary: String,
    /// Kernel command line (`/proc/cmdline`).
    pub cmdline: String,
    /// `true` if `lottus.gpu_unlock=1` is active in `/proc/cmdline` or `/etc/default/grub`.
    pub gpu_unlock_enabled: bool,
    /// `true` if CPU supports `x86-64-v3` (AVX2) according to `lottus-enable-x86-64-v3 --dry-run`.
    pub x86_64_v3_supported: bool,
    /// `true` if `[cachyos-v3]` is already enabled in `/etc/pacman.conf`.
    pub x86_64_v3_enabled: bool,
    /// Ready-to-copy formatted diagnostic report text.
    pub copy_report: String,
}

/// Complete JSON status returned by `lottus-store-backend update-center-status`.
#[derive(Debug, Clone, Serialize)]
pub struct UpdateCenterStatusResponse {
    /// `true` on Live ISO (`/run/archiso`).
    pub is_live_iso: bool,
    /// `true` when Btrfs + Snapper root config exists.
    pub has_btrfs_snapper: bool,
    /// Preflight safety check result.
    pub preflight: UpdatePreflightResult,
    /// Detected Snapper Btrfs snapshots (newest first).
    pub snapshots: Vec<SnapperSnapshot>,
    /// Read-only hardware/system health diagnostics.
    pub health: SystemHealthDiagnostics,
}

fn run_cmd_stdout(bin: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(bin).args(args).output().ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    } else {
        None
    }
}

fn detect_free_root_mib() -> u64 {
    if let Some(raw) = run_cmd_stdout("df", &["-Pm", "/"])
        && let Some(line) = raw.lines().nth(1)
        && let Some(avail) = line.split_whitespace().nth(3)
        && let Ok(mib) = avail.parse::<u64>()
    {
        return mib;
    }
    16384
}

fn detect_battery_status() -> (Option<u8>, bool) {
    let ps_dir = Path::new("/sys/class/power_supply");
    let Ok(entries) = fs::read_dir(ps_dir) else {
        return (None, false);
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let kind = fs::read_to_string(p.join("type")).unwrap_or_default();
        if kind.trim().eq_ignore_ascii_case("Battery") {
            let cap = fs::read_to_string(p.join("capacity"))
                .ok()
                .and_then(|s| s.trim().parse::<u8>().ok());
            let status = fs::read_to_string(p.join("status")).unwrap_or_default();
            let discharging = status.trim().eq_ignore_ascii_case("Discharging");
            return (cap, discharging);
        }
    }
    (None, false)
}

/// Reads Snapper Btrfs snapshots using `snapper --csvout list` (read-only if permitted, empty on Live/Windows).
pub fn read_snapper_snapshots() -> Vec<SnapperSnapshot> {
    if !has_btrfs_snapper_host() {
        return Vec::new();
    }
    if let Some(csv) = run_cmd_stdout("snapper", &["-c", "root", "--csvout", "list"]) {
        return parse_snapper_csv(&csv);
    }
    Vec::new()
}

/// Builds the full `update-center-status` JSON payload (read-only, safe on Live ISO & Windows).
pub fn run_update_center_status() -> UpdateCenterStatusResponse {
    let is_live = is_live_iso_host();
    let has_snapper = has_btrfs_snapper_host();
    let free_mib = detect_free_root_mib();
    let (battery_pct, on_battery) = detect_battery_status();
    let pacman_locked = Path::new("/var/lib/pacman/db.lck").exists();

    let preflight =
        evaluate_update_preflight(is_live, free_mib, battery_pct, on_battery, pacman_locked);
    let snapshots = read_snapper_snapshots();

    let kernel =
        run_cmd_stdout("uname", &["-r"]).unwrap_or_else(|| std::env::consts::OS.to_owned());
    let nvidia_summary = run_cmd_stdout(
        "nvidia-smi",
        &[
            "--query-gpu=name,driver_version,temperature.gpu,memory.used,memory.total",
            "--format=csv,noheader",
        ],
    )
    .unwrap_or_else(|| "Não detectada / Modo headless".to_owned());
    let dkms_status =
        run_cmd_stdout("dkms", &["status"]).unwrap_or_else(|| "dkms indisponível".to_owned());
    let pipewire_status =
        if run_cmd_stdout("systemctl", &["--user", "is-active", "pipewire.service"]).as_deref()
            == Some("active")
        {
            "PipeWire ativo".to_owned()
        } else {
            "Inativo ou headless".to_owned()
        };
    let disk_summary = run_cmd_stdout("df", &["-hT", "/"])
        .and_then(|s| s.lines().nth(1).map(str::to_owned))
        .unwrap_or_else(|| format!("{free_mib} MiB livres"));
    let ufw_status = if run_cmd_stdout("systemctl", &["is-active", "ufw.service"]).as_deref()
        == Some("active")
    {
        "UFW ativo (entrada bloqueada / saída liberada)".to_owned()
    } else {
        "UFW inativo".to_owned()
    };
    let profile =
        run_cmd_stdout("powerprofilesctl", &["get"]).unwrap_or_else(|| "desconhecido".to_owned());
    let gov = fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor")
        .map_or_else(|_| "n/d".to_owned(), |s| s.trim().to_owned());
    let power_summary = format!("Perfil: {profile} • Governor: {gov}");
    let cmdline = fs::read_to_string("/proc/cmdline")
        .map_or_else(|_| "indisponível".to_owned(), |s| s.trim().to_owned());
    let gpu_unlock_enabled = cmdline.contains("lottus.gpu_unlock=1");

    let v3_out = run_cmd_stdout("/usr/local/bin/lottus-enable-x86-64-v3", &["--dry-run"])
        .unwrap_or_default();
    let x86_64_v3_supported =
        v3_out.contains("dry_run_v3_supported") || v3_out.contains("SUPORTADO");
    let x86_64_v3_enabled =
        fs::read_to_string("/etc/pacman.conf").is_ok_and(|c| c.contains("[cachyos-v3]"));

    let copy_report = format!(
        "=== LottusOS 1.0 Obsidian — Relatório de Saúde ===\n\
         Kernel: {kernel}\n\
         NVIDIA: {nvidia_summary}\n\
         DKMS:\n{dkms_status}\n\
         Áudio: {pipewire_status}\n\
         Disco /: {disk_summary}\n\
         Snapshots Btrfs: {}\n\
         Firewall: {ufw_status}\n\
         Energia: {power_summary}\n\
         gpu-unlock: {}\n\
         x86-64-v3: suportado={} | ativo={}\n\
         cmdline: {cmdline}\n",
        snapshots.len(),
        if gpu_unlock_enabled {
            "Ativado (opt-in)"
        } else {
            "Desativado (padrão 0)"
        },
        x86_64_v3_supported,
        x86_64_v3_enabled
    );

    UpdateCenterStatusResponse {
        is_live_iso: is_live,
        has_btrfs_snapper: has_snapper,
        preflight,
        snapshots,
        health: SystemHealthDiagnostics {
            kernel,
            nvidia_summary,
            dkms_status,
            pipewire_status,
            disk_summary,
            snapshot_count: 0, // populated below
            ufw_status,
            power_summary,
            cmdline,
            gpu_unlock_enabled,
            x86_64_v3_supported,
            x86_64_v3_enabled,
            copy_report,
        },
    }
    .with_snapshot_count()
}

trait WithSnapCount {
    fn with_snapshot_count(self) -> Self;
}

impl WithSnapCount for UpdateCenterStatusResponse {
    fn with_snapshot_count(mut self) -> Self {
        self.health.snapshot_count = self.snapshots.len();
        self
    }
}

fn run_update_helper(action: &UpdateHelperAction, start_msg: &str) -> StoreResult<String> {
    let cmd = build_update_helper_command(action)?;
    emit_progress("progress", 25, start_msg);
    let out = Command::new(&cmd.program)
        .args(&cmd.args)
        .output()
        .map_err(|e| StoreError::Backend(format!("Falha ao executar pkexec helper: {e}")))?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    if !out.status.success() {
        return Err(StoreError::Backend(format!(
            "Operação privilegiada falhou: {}",
            if stderr.trim().is_empty() {
                stdout.trim()
            } else {
                stderr.trim()
            }
        )));
    }
    Ok(stdout)
}

/// Runs transactional full base/kernel/NVIDIA upgrade via `lottus-update-pkexec-helper` and emits
/// a strict dual-kernel (`linux-cachyos` + `linux-lts`) `mkinitcpio` & `dkms status` verification gate.
pub fn run_update_center_upgrade_system(
    ignore_battery: bool,
) -> StoreResult<PostUpgradeVerification> {
    let status = run_update_center_status();
    let battery_only_override =
        ignore_battery && status.preflight.blockers.len() == 1 && status.preflight.on_battery;
    if !status.preflight.ok && !battery_only_override {
        return Err(StoreError::Backend(status.preflight.blockers.join(" ")));
    }

    let stdout = run_update_helper(
        &UpdateHelperAction::UpgradeSystem { ignore_battery },
        "Criando snapshot Btrfs pré-atualização e atualizando base + kernels + NVIDIA...",
    )?;

    let mut pre_snap: Option<u32> = None;
    let mut mkinitcpio_ok = false;
    for line in stdout.lines() {
        if let Some(rest) = line.strip_prefix("LOTTUS_PRE_SNAPSHOT=") {
            pre_snap = rest.trim().parse::<u32>().ok();
        } else if line.trim() == "LOTTUS_MKINITCPIO_OK=1" {
            mkinitcpio_ok = true;
        }
    }

    let dkms_out = run_cmd_stdout("dkms", &["status"]).unwrap_or_default();
    let gate = verify_post_upgrade_dual_kernel(mkinitcpio_ok, &dkms_out, pre_snap);
    append_history(
        "Atualização do Sistema (Camada 4)",
        if gate.safe_to_reboot { "ok" } else { "error" },
        &gate.summary,
    );
    emit_progress(
        if gate.safe_to_reboot { "done" } else { "error" },
        100,
        gate.summary.clone(),
    );
    Ok(gate)
}

/// Creates a manual Btrfs snapshot via Polkit helper.
pub fn run_update_center_snapshot_create(description: &str) -> StoreResult<()> {
    let _ = run_update_helper(
        &UpdateHelperAction::SnapshotCreate(description.to_owned()),
        "Criando ponto de restauração Btrfs...",
    )?;
    let msg = format!("Snapshot Btrfs criado: {description}");
    append_history("Snapshot Manual", "ok", &msg);
    emit_progress("done", 100, msg);
    Ok(())
}

/// Executes assisted `snapper rollback <id>` via Polkit helper.
pub fn run_update_center_snapshot_rollback(id: u32) -> StoreResult<()> {
    let _ = run_update_helper(
        &UpdateHelperAction::SnapshotRollback(id),
        &format!("Aplicando rollback para o snapshot #{id}..."),
    )?;
    let msg = format!(
        "Rollback para o snapshot #{id} preparado com sucesso. Reinicie o computador para carregar o estado restaurado."
    );
    append_history("Rollback Btrfs", "ok", &msg);
    emit_progress("done", 100, msg);
    Ok(())
}

/// Toggles opt-in `lottus-gpu-unlock` on installed systems after an automatic Btrfs snapshot.
pub fn run_update_center_toggle_gpu_unlock(enable: bool) -> StoreResult<()> {
    let _ = run_update_helper(
        &UpdateHelperAction::ToggleGpuUnlock(enable),
        if enable {
            "Criando snapshot Btrfs e habilitando lottus-gpu-unlock (opt-in)..."
        } else {
            "Criando snapshot Btrfs e desativando lottus-gpu-unlock (padrão 0)..."
        },
    )?;
    let msg = if enable {
        "lottus-gpu-unlock ativado (lottus.gpu_unlock=1) com snapshot prévio. Reinicie para aplicar."
    } else {
        "lottus-gpu-unlock desativado (lottus.gpu_unlock=0) com snapshot prévio. Reinicie para aplicar."
    };
    append_history("GPU Unlock (Opt-in)", "ok", msg);
    emit_progress("done", 100, msg);
    Ok(())
}

/// Enables opt-in `[cachyos-v3]` after AVX2 dry-run check and automatic Btrfs snapshot.
pub fn run_update_center_enable_v3() -> StoreResult<()> {
    let _ = run_update_helper(
        &UpdateHelperAction::EnableX8664V3,
        "Validando AVX2, criando snapshot Btrfs e habilitando repositórios x86-64-v3...",
    )?;
    let msg = "Repositórios [cachyos-v3] habilitados com snapshot prévio Btrfs.";
    append_history("Repositórios x86-64-v3", "ok", msg);
    emit_progress("done", 100, msg);
    Ok(())
}

//! Lottus Update Center — Btrfs Snapper Parser, Scoped Polkit Helper Argv Builder & Preflight
//! Guardrails (`#![forbid(unsafe_code)]`).
//!
//! Pure, deterministic logic shared by `lottus-store-backend` and `/usr/bin/lottus-update-center`:
//! - Strict `argv` builder for `/usr/bin/lottus-update-pkexec-helper` (zero shell concatenation).
//! - Parser for `snapper -c root --csvout list` snapshot tables.
//! - Preflight guardrails (minimum free disk MiB, laptop battery threshold, `/var/lib/pacman/db.lck`).
//! - Dual-kernel `dkms status` verifier checking both `linux-cachyos` and `linux-lts` after upgrades.

use serde::{Deserialize, Serialize};

use crate::error::{StoreError, StoreResult};
use crate::polkit::{PKEXEC_BIN, ScopedCommand};
use crate::welcome::validate_timezone_id;

/// Canonical path of the scoped privileged Update Center helper.
pub const UPDATE_HELPER_PATH: &str = "/usr/bin/lottus-update-pkexec-helper";

/// Canonical Polkit policy path for Lottus Update Center.
pub const UPDATE_POLICY_PATH: &str = "/usr/share/polkit-1/actions/org.lottus.update.policy";

/// Minimum free space on `/` (in MiB) required before a full base/kernel system upgrade.
pub const MIN_SYSTEM_UPGRADE_FREE_MIB: u64 = 2048;

/// Minimum laptop battery percentage when discharging before a full system upgrade.
pub const MIN_DISCHARGING_BATTERY_PERCENT: u8 = 20;

/// Single Btrfs snapshot entry parsed from `snapper -c root --csvout list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapperSnapshot {
    /// Numeric snapshot ID (`0` is current active system, excluded from restore targets).
    pub id: u32,
    /// Snapshot type (`single`, `pre`, `post`).
    pub kind: String,
    /// Matching pre-snapshot ID if `kind == "post"`.
    pub pre_id: Option<u32>,
    /// Date/time string reported by Snapper.
    pub date: String,
    /// Owner user.
    pub user: String,
    /// Cleanup algorithm (`number`, `timeline`, etc.).
    pub cleanup: String,
    /// Human-readable Portuguese-BR / system description.
    pub description: String,
}

/// Preflight safety check result evaluated before full base/kernel updates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdatePreflightResult {
    /// `true` when safe to proceed with a full base/kernel transaction.
    pub ok: bool,
    /// Free disk space on `/` in MiB.
    pub free_disk_mib: u64,
    /// Laptop battery percentage (`None` on desktop/Xeon systems without a battery).
    pub battery_percent: Option<u8>,
    /// `true` if running on battery (discharging).
    pub on_battery: bool,
    /// `true` if `/var/lib/pacman/db.lck` currently exists.
    pub pacman_locked: bool,
    /// Blocking reasons in Portuguese-BR (empty when `ok == true`).
    pub blockers: Vec<String>,
}

/// Post-upgrade verification gate confirming dual-kernel NVIDIA DKMS & `mkinitcpio` health before reboot.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostUpgradeVerification {
    /// `true` only when both `mkinitcpio` AND dual-kernel NVIDIA DKMS checks passed.
    pub safe_to_reboot: bool,
    /// Whether `mkinitcpio -P` succeeded.
    pub mkinitcpio_ok: bool,
    /// Whether `nvidia` DKMS is `installed` for `linux-cachyos`.
    pub cachyos_dkms_ok: bool,
    /// Whether `nvidia` DKMS is `installed` for `linux-lts`.
    pub lts_dkms_ok: bool,
    /// Pre-update snapshot ID created automatically before the upgrade (for rollback guidance).
    pub pre_snapshot_id: Option<u32>,
    /// Clear Portuguese-BR status / recovery message.
    pub summary: String,
}

/// Strongly typed actions accepted by `/usr/bin/lottus-update-pkexec-helper`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateHelperAction {
    /// Full base/kernel/NVIDIA transaction (creates pre/post snapshots & validates `mkinitcpio` + DKMS).
    UpgradeSystem {
        /// Skip low-battery warning block if user explicitly confirmed.
        ignore_battery: bool,
    },
    /// Lists Snapper snapshots via CSV output.
    SnapshotList,
    /// Creates a manual Btrfs snapshot with validated description.
    SnapshotCreate(String),
    /// Performs `snapper rollback <id>` for a validated positive snapshot ID.
    SnapshotRollback(u32),
    /// Sets system timezone via `timedatectl set-timezone <tz>`.
    SetTimezone(String),
    /// Opt-in toggle for `lottus-gpu-unlock` (`enable` / `disable`) after automatic Btrfs snapshot.
    ToggleGpuUnlock(bool),
    /// Opt-in activation of `[cachyos-v3]` after `--dry-run` AVX2 check and automatic Btrfs snapshot.
    EnableX8664V3,
}

/// Validates a manual Snapper snapshot description (safe UTF-8/ASCII printable text, no control chars
/// or leading `-` flags).
pub fn validate_snapshot_description(desc: &str) -> StoreResult<String> {
    let trimmed = desc.trim();
    if trimmed.is_empty() || trimmed.len() > 120 {
        return Err(StoreError::Backend(
            "Descrição do snapshot deve ter entre 1 e 120 caracteres.".to_owned(),
        ));
    }
    if trimmed.starts_with('-') {
        return Err(StoreError::Backend(
            "Descrição do snapshot não pode começar com '-'.".to_owned(),
        ));
    }
    if trimmed.chars().any(|c| {
        c.is_control()
            || matches!(
                c,
                '`' | '$' | ';' | '|' | '&' | '<' | '>' | '\\' | '\n' | '\r'
            )
    }) {
        return Err(StoreError::Backend(
            "Descrição do snapshot contém caracteres não permitidos.".to_owned(),
        ));
    }
    Ok(trimmed.to_owned())
}

/// Builds a strictly validated `pkexec /usr/bin/lottus-update-pkexec-helper ...` argv command.
pub fn build_update_helper_command(action: &UpdateHelperAction) -> StoreResult<ScopedCommand> {
    let mut args = vec![UPDATE_HELPER_PATH.to_owned()];
    match action {
        UpdateHelperAction::UpgradeSystem { ignore_battery } => {
            args.push("upgrade-system".to_owned());
            if *ignore_battery {
                args.push("--ignore-battery".to_owned());
            }
        }
        UpdateHelperAction::SnapshotList => {
            args.push("snapshot-list".to_owned());
        }
        UpdateHelperAction::SnapshotCreate(desc) => {
            let clean = validate_snapshot_description(desc)?;
            args.push("snapshot-create".to_owned());
            args.push(clean);
        }
        UpdateHelperAction::SnapshotRollback(id) => {
            if *id == 0 {
                return Err(StoreError::Backend(
                    "Snapshot ID 0 representa o sistema atual e não pode sofrer rollback."
                        .to_owned(),
                ));
            }
            args.push("snapshot-rollback".to_owned());
            args.push(id.to_string());
        }
        UpdateHelperAction::SetTimezone(tz) => {
            if !validate_timezone_id(tz) {
                return Err(StoreError::Backend(format!(
                    "Fuso horário inválido rejeitado: {tz}"
                )));
            }
            args.push("set-timezone".to_owned());
            args.push(tz.trim().to_owned());
        }
        UpdateHelperAction::ToggleGpuUnlock(enable) => {
            args.push("toggle-gpu-unlock".to_owned());
            args.push(if *enable {
                "enable".to_owned()
            } else {
                "disable".to_owned()
            });
        }
        UpdateHelperAction::EnableX8664V3 => {
            args.push("enable-x86-64-v3".to_owned());
        }
    }

    Ok(ScopedCommand {
        program: PKEXEC_BIN.to_owned(),
        args,
    })
}

/// Evaluates preflight safety guardrails before running a full base/kernel update.
pub fn evaluate_update_preflight(
    is_live_iso: bool,
    free_disk_mib: u64,
    battery_percent: Option<u8>,
    on_battery: bool,
    pacman_locked: bool,
) -> UpdatePreflightResult {
    let mut blockers = Vec::new();
    if is_live_iso {
        blockers.push(
            "Modo Live ISO ativo: atualizações de base/kernel/NVIDIA são restritas ao sistema instalado."
                .to_owned(),
        );
    }
    if pacman_locked {
        blockers.push(
            "Banco do pacman travado (/var/lib/pacman/db.lck): aguarde outra transação finalizar."
                .to_owned(),
        );
    }
    if free_disk_mib < MIN_SYSTEM_UPGRADE_FREE_MIB {
        blockers.push(format!(
            "Espaço livre insuficiente em /: {free_disk_mib} MiB disponíveis (mínimo recomendado: {MIN_SYSTEM_UPGRADE_FREE_MIB} MiB)."
        ));
    }
    if on_battery
        && let Some(pct) = battery_percent
        && pct < MIN_DISCHARGING_BATTERY_PERCENT
    {
        blockers.push(format!(
            "Bateria baixa ({pct}% descarregando): conecte à energia antes de atualizar kernel/driver NVIDIA (mínimo {MIN_DISCHARGING_BATTERY_PERCENT}%)."
        ));
    }

    UpdatePreflightResult {
        ok: blockers.is_empty(),
        free_disk_mib,
        battery_percent,
        on_battery,
        pacman_locked,
        blockers,
    }
}

/// Parses `snapper -c root --csvout list` into structured [`SnapperSnapshot`] entries (newest first,
/// skipping snapshot `0`).
pub fn parse_snapper_csv(csv_stdout: &str) -> Vec<SnapperSnapshot> {
    let mut out = Vec::new();
    for (idx, line) in csv_stdout.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Header row starts with `config,subvolume,number,...` or `number,type,...`
        if idx == 0 && (trimmed.starts_with("config,") || trimmed.starts_with("number,")) {
            continue;
        }
        let cols: Vec<&str> = trimmed.split(',').collect();
        // snapper --csvout list columns (default):
        // config,subvolume,number,default,active,type,pre-number,date,user,used-space,cleanup,description,userdata
        // OR compact: number,type,pre-number,date,user,cleanup,description
        if cols.len() >= 12 {
            let Ok(id) = cols[2].trim().parse::<u32>() else {
                continue;
            };
            if id == 0 {
                continue;
            }
            out.push(SnapperSnapshot {
                id,
                kind: cols[5].trim().to_owned(),
                pre_id: cols[6].trim().parse::<u32>().ok(),
                date: cols[7].trim().to_owned(),
                user: cols[8].trim().to_owned(),
                cleanup: cols[10].trim().to_owned(),
                description: cols[11].trim().to_owned(),
            });
        } else if cols.len() >= 7 {
            let Ok(id) = cols[0].trim().parse::<u32>() else {
                continue;
            };
            if id == 0 {
                continue;
            }
            out.push(SnapperSnapshot {
                id,
                kind: cols[1].trim().to_owned(),
                pre_id: cols[2].trim().parse::<u32>().ok(),
                date: cols[3].trim().to_owned(),
                user: cols[4].trim().to_owned(),
                cleanup: cols[5].trim().to_owned(),
                description: cols[6].trim().to_owned(),
            });
        }
    }
    out.sort_by_key(|a| std::cmp::Reverse(a.id));
    out
}

/// Evaluates `dkms status` output + `mkinitcpio` exit status after a system upgrade to verify both
/// `linux-cachyos` and `linux-lts` have valid NVIDIA modules before enabling reboot.
pub fn verify_post_upgrade_dual_kernel(
    mkinitcpio_ok: bool,
    dkms_status_stdout: &str,
    pre_snapshot_id: Option<u32>,
) -> PostUpgradeVerification {
    let mut cachyos_dkms_ok = false;
    let mut lts_dkms_ok = false;
    for line in dkms_status_stdout.lines() {
        let lower = line.to_ascii_lowercase();
        if lower.contains("nvidia") && lower.contains("installed") {
            if lower.contains("cachyos") {
                cachyos_dkms_ok = true;
            }
            if lower.contains("lts") {
                lts_dkms_ok = true;
            }
        }
    }

    let safe_to_reboot = mkinitcpio_ok && cachyos_dkms_ok && lts_dkms_ok;
    let summary = if safe_to_reboot {
        "Validação concluída: mkinitcpio e nvidia-open-dkms estão íntegros em linux-cachyos e linux-lts. Seguro reiniciar agora."
            .to_owned()
    } else {
        let mut issues = Vec::new();
        if !mkinitcpio_ok {
            issues.push("falha na geração do initramfs (mkinitcpio)");
        }
        if !cachyos_dkms_ok {
            issues.push("módulo NVIDIA DKMS ausente em linux-cachyos");
        }
        if !lts_dkms_ok {
            issues.push("módulo NVIDIA DKMS ausente em linux-lts");
        }
        let snap_hint = pre_snapshot_id.map_or_else(
            || "Use a aba Pontos de Restauração para reverter antes de reiniciar.".to_owned(),
            |id| {
                format!(
                    "Snapshot pré-atualização #{id} disponível — reverta na aba Pontos de Restauração ou inicie por ele no menu GRUB antes de reiniciar."
                )
            },
        );
        format!(
            "ATENÇÃO — Reinício bloqueado por segurança ({}). {snap_hint}",
            issues.join("; ")
        )
    };

    PostUpgradeVerification {
        safe_to_reboot,
        mkinitcpio_ok,
        cachyos_dkms_ok,
        lts_dkms_ok,
        pre_snapshot_id,
        summary,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_snapper_csv_newest_first_and_skips_zero() {
        let csv = "\
config,subvolume,number,default,active,type,pre-number,date,user,used-space,cleanup,description,userdata
root,/,0,yes,yes,single,,,root,,,current,
root,/,1,no,no,single,,2026-12-30 14:00:00,root,12 MiB,number,Base LottusOS recém-instalada,
root,/,2,no,no,pre,,2026-12-30 15:10:00,root,4 MiB,number,Antes de atualizar: Sistema Base,
root,/,3,no,no,post,2,2026-12-30 15:12:00,root,18 MiB,number,Após atualizar: Sistema Base,
";
        let snaps = parse_snapper_csv(csv);
        assert_eq!(snaps.len(), 3);
        assert_eq!(snaps[0].id, 3);
        assert_eq!(snaps[0].pre_id, Some(2));
        assert_eq!(snaps[2].id, 1);
        assert_eq!(snaps[2].description, "Base LottusOS recém-instalada");
    }

    #[test]
    fn update_helper_builder_enforces_strict_guardrails() {
        assert!(build_update_helper_command(&UpdateHelperAction::SnapshotRollback(0)).is_err());
        assert!(
            build_update_helper_command(&UpdateHelperAction::SnapshotCreate(
                "--evil-flag".to_owned()
            ))
            .is_err()
        );
        assert!(
            build_update_helper_command(&UpdateHelperAction::SnapshotCreate(
                "ok; rm -rf /".to_owned()
            ))
            .is_err()
        );
        assert!(
            build_update_helper_command(&UpdateHelperAction::SetTimezone(
                "../etc/passwd".to_owned()
            ))
            .is_err()
        );

        let cmd = build_update_helper_command(&UpdateHelperAction::SnapshotCreate(
            "Antes de testar driver".to_owned(),
        ))
        .expect("valid snapshot create");
        assert_eq!(cmd.program, PKEXEC_BIN);
        assert_eq!(
            cmd.args,
            vec![
                UPDATE_HELPER_PATH,
                "snapshot-create",
                "Antes de testar driver"
            ]
        );
    }

    #[test]
    fn preflight_blocks_live_locked_low_disk_and_low_battery() {
        let ok = evaluate_update_preflight(false, 8192, None, false, false);
        assert!(ok.ok);
        assert_eq!(ok.blockers.len(), 0);

        let bad = evaluate_update_preflight(true, 512, Some(12), true, true);
        assert!(!bad.ok);
        assert_eq!(bad.blockers.len(), 4);
    }

    #[test]
    fn dual_kernel_post_upgrade_gate_blocks_reboot_if_either_kernel_fails() {
        let good_dkms = "\
nvidia/620.85.02, 6.18.71-2-lts, x86_64: installed
nvidia/620.85.02, 7.3.9-1-cachyos, x86_64: installed
";
        let ok = verify_post_upgrade_dual_kernel(true, good_dkms, Some(14));
        assert!(ok.safe_to_reboot);

        let missing_lts = "nvidia/620.85.02, 7.3.9-1-cachyos, x86_64: installed\n";
        let fail = verify_post_upgrade_dual_kernel(true, missing_lts, Some(14));
        assert!(!fail.safe_to_reboot);
        assert!(fail.summary.contains("#14"));
        assert!(fail.summary.contains("linux-lts"));
    }
}

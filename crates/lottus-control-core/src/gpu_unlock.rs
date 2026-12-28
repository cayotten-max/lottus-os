//! Stateful controller for the Phase 7 atomic **`lottus-gpu-unlock`** module.
//!
//! Bridges `lottus_core::gpu_unlock` preflight/transactions cleanly across:
//! - **Linux hosts**: probes `/` (or an injected root in tests) and executes atomic transactions
//!   in `/etc/modprobe.d` + `/etc/modules-load.d` (automatically degrading to audited dry-run
//!   when running without root privileges unless an isolated test root is provided).
//! - **Windows Dev / simulated test mode**: runs deterministic, panic-free opt-in state
//!   transitions (`Disabled` <-> `Enabled` <-> `Rollback`) with complete auditable file plans so
//!   **`Lottus Control`** and `lottus gpu-unlock` work interactively on Windows.

use std::path::PathBuf;

use lottus_core::{
    AtomicFileOp, DkmsStatus, GPU_UNLOCK_BACKUP_REL, GPU_UNLOCK_BLACKLIST_REL,
    GPU_UNLOCK_MODULES_LOAD_REL, GpuUnlockAction, GpuUnlockConfigState, GpuUnlockPreflight,
    GpuUnlockState, GpuUnlockTransactionReport, SecureBootState,
    execute_gpu_unlock_transaction_in_root, probe_gpu_unlock_from_root, probe_host_gpu_unlock,
};

use crate::error::{ControlError, ControlResult};

/// Execution mode for [`GpuUnlockController`].
#[derive(Debug, Clone)]
enum ControllerMode {
    /// Live OS host mode (`Linux` `/` or `WindowsDevMode` simulation).
    Host,
    /// Injectable Linux root directory (used by deterministic integration tests on any OS).
    SyntheticRoot(PathBuf),
    /// Pure in-memory deterministic simulation (used by Windows Dev UI & `lottusd` tests).
    Simulated,
}

/// Manages preflight diagnostics and atomic `enable` / `disable` / `rollback` operations for
/// **`lottus-gpu-unlock`**.
#[derive(Debug, Clone)]
pub struct GpuUnlockController {
    mode: ControllerMode,
    simulated_enabled: bool,
    last_transaction: Option<GpuUnlockTransactionReport>,
}

impl Default for GpuUnlockController {
    fn default() -> Self {
        Self::new()
    }
}

impl GpuUnlockController {
    /// Creates a controller bound to the active operating system host.
    pub const fn new() -> Self {
        Self {
            mode: ControllerMode::Host,
            simulated_enabled: false,
            last_transaction: None,
        }
    }

    /// Creates a deterministic simulated controller (always starts in safe `Disabled` opt-in state).
    pub const fn simulated() -> Self {
        Self {
            mode: ControllerMode::Simulated,
            simulated_enabled: false,
            last_transaction: None,
        }
    }

    /// Creates a controller bound to an injectable Linux root directory (for offline tests).
    pub const fn with_root(root: PathBuf) -> Self {
        Self {
            mode: ControllerMode::SyntheticRoot(root),
            simulated_enabled: false,
            last_transaction: None,
        }
    }

    /// Returns the most recent atomic transaction audit report, if any.
    pub const fn last_transaction(&self) -> Option<&GpuUnlockTransactionReport> {
        self.last_transaction.as_ref()
    }

    /// Runs the full Phase 7 safety preflight check cleanly without panicking.
    pub fn preflight(&self, nvidia_gpu_model: Option<&str>) -> GpuUnlockPreflight {
        match &self.mode {
            ControllerMode::SyntheticRoot(root) => {
                probe_gpu_unlock_from_root(root, nvidia_gpu_model)
            }
            ControllerMode::Simulated => self.simulated_preflight(nvidia_gpu_model),
            ControllerMode::Host => {
                #[cfg(target_os = "linux")]
                {
                    probe_host_gpu_unlock(nvidia_gpu_model)
                }
                #[cfg(target_os = "windows")]
                {
                    let mut p = probe_host_gpu_unlock(nvidia_gpu_model);
                    if self.simulated_enabled {
                        p.config_state = GpuUnlockConfigState::OptInEnabled;
                        p.state = GpuUnlockState::Enabled;
                        p.summary = format!(
                            "{} (Simulação Windows Dev) • Perfil: {}",
                            p.state.label(),
                            p.state.boot_profile_label()
                        );
                    }
                    p
                }
            }
        }
    }

    /// Executes an atomic `enable`, `disable`, or `rollback` operation (live or `--dry-run`).
    pub fn apply_action(
        &mut self,
        action: GpuUnlockAction,
        dry_run: bool,
        nvidia_gpu_model: Option<&str>,
    ) -> ControlResult<GpuUnlockTransactionReport> {
        let report = match &self.mode {
            ControllerMode::SyntheticRoot(root) => {
                execute_gpu_unlock_transaction_in_root(root, action, dry_run, nvidia_gpu_model)
                    .map_err(ControlError::Platform)?
            }
            ControllerMode::Simulated => self.apply_simulated(action, dry_run, nvidia_gpu_model),
            ControllerMode::Host => {
                #[cfg(target_os = "linux")]
                {
                    let root = std::path::Path::new("/");
                    let is_root =
                        lottus_core::is_effective_root_from_proc(std::path::Path::new("/proc"));
                    let effective_dry_run = dry_run || !is_root;
                    let mut rep = execute_gpu_unlock_transaction_in_root(
                        root,
                        action,
                        effective_dry_run,
                        nvidia_gpu_model,
                    )
                    .map_err(ControlError::Platform)?;
                    if !dry_run && !is_root {
                        rep.summary = format!(
                            "[Sem privilégio root -> Dry-Run Seguro] {} Execute com `sudo` ou via `lottusd` como root para gravar em /etc.",
                            rep.summary
                        );
                    }
                    rep
                }
                #[cfg(target_os = "windows")]
                {
                    self.apply_simulated(action, dry_run, nvidia_gpu_model)
                }
            }
        };

        self.last_transaction = Some(report.clone());
        Ok(report)
    }

    fn simulated_preflight(&self, nvidia_gpu_model: Option<&str>) -> GpuUnlockPreflight {
        let model = nvidia_gpu_model.map_or_else(
            || "NVIDIA GeForce RTX 3060 (Simulado)".to_owned(),
            ToOwned::to_owned,
        );
        let (state, config_state) = if self.simulated_enabled {
            (GpuUnlockState::Enabled, GpuUnlockConfigState::OptInEnabled)
        } else {
            (
                GpuUnlockState::Disabled,
                GpuUnlockConfigState::BlacklistedDisabled,
            )
        };

        GpuUnlockPreflight {
            platform_os: std::env::consts::OS.to_owned(),
            kernel_release: "6.14.11-1-lottus (alvo)".to_owned(),
            nvidia_gpu_detected: true,
            nvidia_gpu_model: Some(model),
            kernel_headers_installed: true,
            kernel_headers_path: Some("/usr/lib/modules/6.14.11-1-lottus/build".to_owned()),
            dkms_status: DkmsStatus::WindowsDev,
            secure_boot: SecureBootState::Disabled,
            cmdline_safe_block: None,
            module_loaded: self.simulated_enabled,
            config_state,
            state,
            warnings: vec![
                "Modo Simulação Segura: opt-in desativado por padrão; nenhuma modificação no host Windows."
                    .to_owned(),
            ],
            summary: format!("{} • Perfil: {}", state.label(), state.boot_profile_label()),
        }
    }

    fn apply_simulated(
        &mut self,
        action: GpuUnlockAction,
        dry_run: bool,
        nvidia_gpu_model: Option<&str>,
    ) -> GpuUnlockTransactionReport {
        let before = self.preflight(nvidia_gpu_model);
        let previous_state = before.state;

        let target_enabled = match action {
            GpuUnlockAction::Enable => true,
            GpuUnlockAction::Disable | GpuUnlockAction::Rollback => false,
        };

        if !dry_run {
            self.simulated_enabled = target_enabled;
        }

        let planned_ops = vec![
            AtomicFileOp {
                path: format!("/{GPU_UNLOCK_BACKUP_REL}"),
                operation: "backup".to_owned(),
                detail: "Snapshot atômico de segurança (simulação dev).".to_owned(),
            },
            AtomicFileOp {
                path: format!("/{GPU_UNLOCK_MODULES_LOAD_REL}"),
                operation: if target_enabled {
                    "write_atomic".to_owned()
                } else {
                    "remove".to_owned()
                },
                detail: if target_enabled {
                    "Ativa opt-in `lottus_gpu_unlock` no perfil IA + Gaming.".to_owned()
                } else {
                    "Remove carregamento automático de `lottus_gpu_unlock`.".to_owned()
                },
            },
            AtomicFileOp {
                path: format!("/{GPU_UNLOCK_BLACKLIST_REL}"),
                operation: if target_enabled {
                    "remove".to_owned()
                } else {
                    "write_atomic".to_owned()
                },
                detail: if target_enabled {
                    "Desativa blacklist padrão após opt-in explícito.".to_owned()
                } else {
                    "Restaura blacklist padrão `blacklist lottus_gpu_unlock`.".to_owned()
                },
            },
        ];

        let mut post = self.preflight(nvidia_gpu_model);
        let resulting_state = if dry_run {
            if target_enabled {
                post.state = GpuUnlockState::Enabled;
                post.config_state = GpuUnlockConfigState::OptInEnabled;
            } else {
                post.state = GpuUnlockState::Disabled;
                post.config_state = GpuUnlockConfigState::BlacklistedDisabled;
            }
            post.state
        } else {
            post.state
        };

        let summary = if dry_run {
            format!(
                "[Dry-Run] Plano atômico `{}` validado ({} operações, nenhum arquivo alterado).",
                action.slug(),
                planned_ops.len()
            )
        } else {
            format!(
                "Transação atômica `{}` aplicada em modo seguro: {} -> {}.",
                action.slug(),
                previous_state.label(),
                resulting_state.label()
            )
        };

        GpuUnlockTransactionReport {
            action,
            dry_run,
            applied: !dry_run,
            previous_state,
            resulting_state,
            backup_path: Some(format!("/{GPU_UNLOCK_BACKUP_REL}")),
            planned_ops,
            summary,
            preflight: post,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simulated_controller_starts_disabled_and_supports_opt_in_and_rollback() {
        let mut ctrl = GpuUnlockController::simulated();
        let initial = ctrl.preflight(Some("NVIDIA GeForce RTX 3060"));
        assert_eq!(initial.state, GpuUnlockState::Disabled);
        assert!(!initial.state.is_active());

        let dry = ctrl
            .apply_action(
                GpuUnlockAction::Enable,
                true,
                Some("NVIDIA GeForce RTX 3060"),
            )
            .expect("dry-run enable");
        assert!(dry.dry_run);
        assert!(!dry.applied);
        assert_eq!(
            ctrl.preflight(Some("NVIDIA GeForce RTX 3060")).state,
            GpuUnlockState::Disabled
        );

        let enabled = ctrl
            .apply_action(
                GpuUnlockAction::Enable,
                false,
                Some("NVIDIA GeForce RTX 3060"),
            )
            .expect("enable");
        assert!(enabled.applied);
        assert_eq!(enabled.resulting_state, GpuUnlockState::Enabled);
        assert!(
            ctrl.preflight(Some("NVIDIA GeForce RTX 3060"))
                .state
                .is_active()
        );

        let rb = ctrl
            .apply_action(
                GpuUnlockAction::Rollback,
                false,
                Some("NVIDIA GeForce RTX 3060"),
            )
            .expect("rollback");
        assert!(rb.applied);
        assert_eq!(rb.resulting_state, GpuUnlockState::Disabled);
        assert!(
            !ctrl
                .preflight(Some("NVIDIA GeForce RTX 3060"))
                .state
                .is_active()
        );
    }
}

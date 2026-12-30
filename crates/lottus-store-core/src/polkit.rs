//! Scoped Polkit privilege boundary for Arch/CachyOS `pacman` transactions
//! (`#![forbid(unsafe_code)]`).
//!
//! Lottus Store UI never runs as `root`. Every privileged operation goes exclusively through
//! `/usr/bin/pkexec /usr/lib/lottus/lottus-store-pkexec-helper <action> <validated-args...>`,
//! zero shell concatenation.

use serde::{Deserialize, Serialize};

use crate::curated::{is_protected_critical_package, validate_pacman_package};
use crate::error::{StoreError, StoreResult};

/// Canonical `pkexec` binary path on Arch Linux.
pub const PKEXEC_BIN: &str = "/usr/bin/pkexec";

/// Scoped privileged helper installed by `LottusOS` (`0755`, `root:root`).
pub const POLKIT_HELPER_PATH: &str = "/usr/lib/lottus/lottus-store-pkexec-helper";

/// Official Polkit policy file path on `LottusOS`.
pub const POLKIT_POLICY_PATH: &str = "/usr/share/polkit-1/actions/org.lottus.store.policy";

/// Allowed scoped actions for `/usr/lib/lottus/lottus-store-pkexec-helper`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PolkitAction {
    /// Install one or more validated Arch/CachyOS packages.
    Install(Vec<String>),
    /// Remove one or more validated non-critical packages.
    Remove(Vec<String>),
    /// Upgrade a validated subset of media/gaming system packages (installed systems only).
    UpgradeSubset(Vec<String>),
    /// Full `pacman -Syu` upgrade (installed systems only; blocked on Live ISO).
    UpgradeSystem,
    /// Refresh sync databases (`pacman -Sy`).
    SyncDb,
}

/// Safe `argv`-only command specification (zero shell evaluation).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScopedCommand {
    /// Executable path (`pkexec` or direct helper when already root).
    pub program: String,
    /// Strict argument vector passed directly to `execve`.
    pub args: Vec<String>,
}

/// Builds a validated `argv`-only command targeting [`POLKIT_HELPER_PATH`].
pub fn build_polkit_command(action: &PolkitAction, is_root: bool) -> StoreResult<ScopedCommand> {
    let mut helper_args: Vec<String> = Vec::new();
    match action {
        PolkitAction::Install(pkgs) => {
            if pkgs.is_empty() {
                return Err(StoreError::Backend(
                    "Nenhum pacote informado para instalação".to_owned(),
                ));
            }
            helper_args.push("install".to_owned());
            for p in pkgs {
                helper_args.push(validate_pacman_package(p)?.to_owned());
            }
        }
        PolkitAction::Remove(pkgs) => {
            if pkgs.is_empty() {
                return Err(StoreError::Backend(
                    "Nenhum pacote informado para remoção".to_owned(),
                ));
            }
            helper_args.push("remove".to_owned());
            for p in pkgs {
                let clean = validate_pacman_package(p)?;
                if is_protected_critical_package(clean) {
                    return Err(StoreError::Backend(format!(
                        "Remoção bloqueada: '{clean}' é um pacote crítico protegido do LottusOS."
                    )));
                }
                helper_args.push(clean.to_owned());
            }
        }
        PolkitAction::UpgradeSubset(pkgs) => {
            if pkgs.is_empty() {
                return Err(StoreError::Backend(
                    "Nenhum pacote informado para atualização".to_owned(),
                ));
            }
            helper_args.push("upgrade-subset".to_owned());
            for p in pkgs {
                helper_args.push(validate_pacman_package(p)?.to_owned());
            }
        }
        PolkitAction::UpgradeSystem => {
            helper_args.push("upgrade-system".to_owned());
        }
        PolkitAction::SyncDb => {
            helper_args.push("sync-db".to_owned());
        }
    }

    if is_root {
        Ok(ScopedCommand {
            program: POLKIT_HELPER_PATH.to_owned(),
            args: helper_args,
        })
    } else {
        let mut args = Vec::with_capacity(helper_args.len() + 1);
        args.push(POLKIT_HELPER_PATH.to_owned());
        args.extend(helper_args);
        Ok(ScopedCommand {
            program: PKEXEC_BIN.to_owned(),
            args,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polkit_builder_wraps_scoped_helper_and_blocks_critical_removals() {
        let cmd = build_polkit_command(&PolkitAction::Install(vec!["vlc".to_owned()]), false)
            .expect("install vlc");
        assert_eq!(cmd.program, PKEXEC_BIN);
        assert_eq!(cmd.args, vec![POLKIT_HELPER_PATH, "install", "vlc"]);

        let rm_ok = build_polkit_command(&PolkitAction::Remove(vec!["vlc".to_owned()]), false)
            .expect("remove vlc allowed");
        assert_eq!(rm_ok.args, vec![POLKIT_HELPER_PATH, "remove", "vlc"]);

        let rm_blocked = build_polkit_command(
            &PolkitAction::Remove(vec!["linux-cachyos".to_owned()]),
            false,
        );
        assert!(rm_blocked.is_err());

        let rm_nvidia = build_polkit_command(
            &PolkitAction::Remove(vec!["nvidia-open-dkms".to_owned()]),
            false,
        );
        assert!(rm_nvidia.is_err());

        let injection = build_polkit_command(
            &PolkitAction::Install(vec!["--overwrite=*".to_owned()]),
            false,
        );
        assert!(injection.is_err());
    }
}

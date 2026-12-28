//! Phase 7 Atomic Safety Contract & Control Engine for **`lottus-gpu-unlock`**.
//!
//! All filesystem probes accept an injectable `root: &Path` so preflight checks and atomic
//! transactions (`enable`, `disable`, `rollback`, `--dry-run`) can be tested deterministically
//! on both Windows Dev and headless Arch Linux CI without touching host `/etc`.
//!
//! Safety Contract:
//! - Strictly **opt-in**: disabled/blacklisted by default on boot and Live ISO.
//! - Decoupled from `linux-lottus`: packaged independently via `DKMS`.
//! - Automatically blocked if kernel cmdline contains `lottus.gpu_unlock=0` or `nomodeset`.
//! - Creates an atomic backup before mutating `/etc/modprobe.d` or `/etc/modules-load.d`
//!   and guarantees clean rollback on failure.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{CoreResult, PlatformError};

/// Relative path under system root for the default opt-in blacklist config.
pub const GPU_UNLOCK_BLACKLIST_REL: &str = "etc/modprobe.d/99-lottus-gpu-unlock-disabled.conf";

/// Relative path under system root for the explicit opt-in `modules-load.d` entry.
pub const GPU_UNLOCK_MODULES_LOAD_REL: &str = "etc/modules-load.d/lottus-gpu-unlock.conf";

/// Relative path under system root where the latest atomic backup snapshot is stored.
pub const GPU_UNLOCK_BACKUP_REL: &str = "var/lib/lottus/gpu-unlock/backup-latest";

/// Default opt-in blacklist written during `disable`, `rollback`, and initial package install.
pub const DEFAULT_BLACKLIST_CONF: &str = "# LottusOS Phase 7 Atomic Safety Contract — Strictly Opt-In Default Blacklist\nblacklist lottus_gpu_unlock\ninstall lottus_gpu_unlock /bin/false\n";

/// Explicit opt-in module auto-load configuration written only when the user enables the module.
pub const DEFAULT_MODULES_LOAD_CONF: &str =
    "# LottusOS Phase 7 — Explicit Opt-In Activation\nlottus_gpu_unlock\n";

/// Effective runtime/safety state of **`lottus-gpu-unlock`**.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GpuUnlockState {
    /// Default safe state: blacklisted/inactive until explicit user opt-in.
    Disabled,
    /// Explicitly enabled by the user via atomic opt-in (`IA + Gaming` profile).
    Enabled,
    /// Forced off by kernel command line (`lottus.gpu_unlock=0`, `nomodeset`, or Safe Graphics).
    BlockedBySafeMode,
    /// Active kernel headers (`/usr/lib/modules/<kver>/build`) are missing for `DKMS`.
    MissingHeaders,
    /// Running under Windows Native development mode (atomic control activates on Linux host).
    WindowsDevMode,
}

impl GpuUnlockState {
    /// Stable machine-readable slug.
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::Enabled => "enabled",
            Self::BlockedBySafeMode => "blocked_by_safe_mode",
            Self::MissingHeaders => "missing_headers",
            Self::WindowsDevMode => "windows_dev_mode",
        }
    }

    /// Concise localized Portuguese badge label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Disabled => "Desativado (Opt-in Padrão)",
            Self::Enabled => "Ativo (Opt-in • IA + Gaming)",
            Self::BlockedBySafeMode => "Bloqueado (Safe Mode / cmdline)",
            Self::MissingHeaders => "Headers do Kernel Ausentes",
            Self::WindowsDevMode => "Modo Windows Dev (Simulação Segura)",
        }
    }

    /// Corresponding `LottusOS` boot profile label (`Gaming Puro` vs `IA + Gaming`).
    pub const fn boot_profile_label(self) -> &'static str {
        match self {
            Self::Enabled => "IA + Gaming (GPU Unlock Ativo)",
            Self::Disabled
            | Self::BlockedBySafeMode
            | Self::MissingHeaders
            | Self::WindowsDevMode => "Gaming Puro (Padrão Seguro)",
        }
    }

    /// Returns `true` only when the module is explicitly active.
    pub const fn is_active(self) -> bool {
        matches!(self, Self::Enabled)
    }
}

/// Detected UEFI `SecureBoot` state read from `/sys/firmware/efi/efivars/SecureBoot-*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SecureBootState {
    /// UEFI `SecureBoot` is enabled (requires MOK signing or disabling before loading out-of-tree `DKMS`).
    Enabled,
    /// UEFI `SecureBoot` is disabled (`DKMS` unsigned modules load cleanly).
    Disabled,
    /// EFI variables are unavailable (BIOS boot, container, headless CI, or Windows Dev).
    UnsupportedOrUnknown,
}

impl SecureBootState {
    /// Human-readable Portuguese label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Enabled => "Ativo (requer MOK ou desativar no UEFI)",
            Self::Disabled => "Desativado (OK para DKMS)",
            Self::UnsupportedOrUnknown => "Indisponível / Não detectado",
        }
    }
}

/// Detected `DKMS` installation status for `lottus-gpu-unlock`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "version", rename_all = "snake_case")]
pub enum DkmsStatus {
    /// `DKMS` state tree present under `/var/lib/dkms/lottus-gpu-unlock/<version>`.
    Installed(String),
    /// Source tree installed under `/usr/src/lottus-gpu-unlock-<version>`, awaiting `dkms autoinstall`.
    SourceOnly(String),
    /// Package `lottus-gpu-unlock-dkms` is not installed yet.
    NotInstalled,
    /// Windows Dev simulation environment.
    WindowsDev,
}

impl DkmsStatus {
    /// Human-readable Portuguese description.
    pub fn label(&self) -> String {
        match self {
            Self::Installed(v) => format!("Instalado (DKMS v{v})"),
            Self::SourceOnly(v) => format!("Fonte presente (v{v}, pendente dkms install)"),
            Self::NotInstalled => "Não instalado (lottus-gpu-unlock-dkms)".to_owned(),
            Self::WindowsDev => "Simulado (Windows Dev)".to_owned(),
        }
    }
}

/// Current on-disk opt-in configuration state in `/etc/modprobe.d` and `/etc/modules-load.d`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GpuUnlockConfigState {
    /// Safe default: blacklist file active and auto-load absent.
    BlacklistedDisabled,
    /// Explicit opt-in active: `modules-load.d` entry present and blacklist absent.
    OptInEnabled,
    /// Neither file is present yet (treated as disabled/opt-in safe).
    Absent,
}

impl GpuUnlockConfigState {
    /// Concise Portuguese label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::BlacklistedDisabled => "Blacklist Padrão Ativa (/etc/modprobe.d)",
            Self::OptInEnabled => "Opt-in Configurado (/etc/modules-load.d)",
            Self::Absent => "Não configurado (Inativo)",
        }
    }
}

/// Supported atomic control transactions for **`lottus-gpu-unlock`**.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GpuUnlockAction {
    /// Explicit opt-in activation after passing all safety preflight gates.
    Enable,
    /// Safe deactivation restoring `/etc/modprobe.d/99-lottus-gpu-unlock-disabled.conf`.
    Disable,
    /// Emergency instant rollback restoring backup or guaranteed safe blacklisted state.
    Rollback,
}

impl GpuUnlockAction {
    /// Canonical CLI slug.
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Enable => "enable",
            Self::Disable => "disable",
            Self::Rollback => "rollback",
        }
    }

    /// Human-readable Portuguese label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Enable => "Ativar (Opt-in)",
            Self::Disable => "Desativar",
            Self::Rollback => "Rollback de Emergência",
        }
    }
}

/// Complete Phase 7 safety preflight snapshot for **`lottus-gpu-unlock`**.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GpuUnlockPreflight {
    /// Host operating system (`"linux"` or `"windows"`).
    pub platform_os: String,
    /// Detected kernel release (`/proc/sys/kernel/osrelease` or Windows Dev target).
    pub kernel_release: String,
    /// `true` when an `NVIDIA` GPU or driver node was detected.
    pub nvidia_gpu_detected: bool,
    /// Detected GPU model string (e.g., `NVIDIA GeForce RTX 3060`), if available.
    pub nvidia_gpu_model: Option<String>,
    /// `true` when kernel headers exist for `DKMS` compilation.
    pub kernel_headers_installed: bool,
    /// Resolved kernel headers directory path, if present.
    pub kernel_headers_path: Option<String>,
    /// `DKMS` registration status.
    pub dkms_status: DkmsStatus,
    /// UEFI `SecureBoot` status.
    pub secure_boot: SecureBootState,
    /// Blocking kernel boot flag if active (`lottus.gpu_unlock=0`, `nomodeset`, `nvidia_drm.modeset=0`).
    pub cmdline_safe_block: Option<String>,
    /// `true` when `lottus_gpu_unlock` is currently loaded in `/sys/module` or `/proc/modules`.
    pub module_loaded: bool,
    /// On-disk config state (`/etc/modprobe.d` vs `/etc/modules-load.d`).
    pub config_state: GpuUnlockConfigState,
    /// Computed overall safety/activation state.
    pub state: GpuUnlockState,
    /// Actionable safety warnings or notices.
    pub warnings: Vec<String>,
    /// Concise one-line Portuguese status summary.
    pub summary: String,
}

impl GpuUnlockPreflight {
    /// Returns `true` when preflight gates allow an atomic `enable` transition.
    pub const fn can_enable(&self) -> bool {
        !matches!(
            self.state,
            GpuUnlockState::BlockedBySafeMode | GpuUnlockState::MissingHeaders
        )
    }
}

/// Single auditable filesystem step inside an atomic **`lottus-gpu-unlock`** transaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtomicFileOp {
    /// Target filesystem path touched (or planned in `--dry-run`).
    pub path: String,
    /// Step verb (`"backup"`, `"write_atomic"`, `"remove"`, `"restore_backup"`, `"verify"`).
    pub operation: String,
    /// Human-readable audit description.
    pub detail: String,
}

/// Detailed audit report returned after `enable`, `disable`, or `rollback` (live or `--dry-run`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GpuUnlockTransactionReport {
    /// Requested atomic action.
    pub action: GpuUnlockAction,
    /// `true` when executed in non-destructive `--dry-run` simulation mode.
    pub dry_run: bool,
    /// `true` when changes were actually committed to disk or state.
    pub applied: bool,
    /// State observed prior to executing the action.
    pub previous_state: GpuUnlockState,
    /// Resulting (or projected, in `--dry-run`) state.
    pub resulting_state: GpuUnlockState,
    /// Atomic backup snapshot path created or consulted during the transaction.
    pub backup_path: Option<String>,
    /// Ordered list of all filesystem operations audited/executed.
    pub planned_ops: Vec<AtomicFileOp>,
    /// Concise Portuguese transaction summary.
    pub summary: String,
    /// Post-transaction (or projected) preflight snapshot.
    pub preflight: GpuUnlockPreflight,
}

/// Probes all Phase 7 `lottus-gpu-unlock` safety preflight signals against an injectable `root`.
///
/// Works deterministically on Windows Dev and headless Arch Linux CI without panicking.
pub fn probe_gpu_unlock_from_root(
    root: &Path,
    nvidia_gpu_model: Option<&str>,
) -> GpuUnlockPreflight {
    let kernel_release = fs::read_to_string(root.join("proc/sys/kernel/osrelease"))
        .map_or_else(|_| "unknown".to_owned(), |s| s.trim().to_owned());
    let cmdline = fs::read_to_string(root.join("proc/cmdline"))
        .map_or_else(|_| String::new(), |s| s.trim().to_owned());

    let cmdline_safe_block = detect_cmdline_safe_block(&cmdline);
    let (nvidia_gpu_detected, detected_model) = detect_nvidia_gpu(root, nvidia_gpu_model);
    let kernel_headers_path = detect_kernel_headers(root, &kernel_release);
    let kernel_headers_installed = kernel_headers_path.is_some();
    let dkms_status = detect_dkms_status(root);
    let secure_boot = detect_secure_boot(root);
    let module_loaded = detect_module_loaded(root);
    let config_state = detect_config_state(root);

    let state = if cmdline_safe_block.is_some() {
        GpuUnlockState::BlockedBySafeMode
    } else if !kernel_headers_installed {
        GpuUnlockState::MissingHeaders
    } else if config_state == GpuUnlockConfigState::OptInEnabled || module_loaded {
        GpuUnlockState::Enabled
    } else {
        GpuUnlockState::Disabled
    };

    let mut warnings = Vec::new();
    if let Some(flag) = &cmdline_safe_block {
        warnings.push(format!(
            "Parâmetro de segurança `{flag}` ativo no /proc/cmdline — ativação bloqueada."
        ));
    }
    if !kernel_headers_installed {
        warnings.push(format!(
            "Headers do kernel `{kernel_release}` não encontrados (instale `linux-lottus-headers` ou `linux-headers`)."
        ));
    }
    if secure_boot == SecureBootState::Enabled {
        warnings.push(
            "UEFI Secure Boot ativo: assine o módulo DKMS com MOK ou desative Secure Boot no UEFI."
                .to_owned(),
        );
    }
    if !nvidia_gpu_detected {
        warnings.push(
            "GPU NVIDIA não detectada no host (esperado em CI headless sem placa física)."
                .to_owned(),
        );
    }

    let summary = format!(
        "{} • Perfil: {} • Headers: {} • DKMS: {}",
        state.label(),
        state.boot_profile_label(),
        if kernel_headers_installed {
            "OK"
        } else {
            "Ausentes"
        },
        dkms_status.label()
    );

    GpuUnlockPreflight {
        platform_os: "linux".to_owned(),
        kernel_release,
        nvidia_gpu_detected,
        nvidia_gpu_model: detected_model,
        kernel_headers_installed,
        kernel_headers_path,
        dkms_status,
        secure_boot,
        cmdline_safe_block,
        module_loaded,
        config_state,
        state,
        warnings,
        summary,
    }
}

/// Probes the current host cleanly across platforms (`Linux` real probes vs `WindowsDevMode`).
pub fn probe_host_gpu_unlock(nvidia_gpu_model: Option<&str>) -> GpuUnlockPreflight {
    #[cfg(target_os = "linux")]
    {
        probe_gpu_unlock_from_root(Path::new("/"), nvidia_gpu_model)
    }

    #[cfg(target_os = "windows")]
    {
        let model = nvidia_gpu_model.map(ToOwned::to_owned);
        let nvidia_gpu_detected = model
            .as_deref()
            .is_some_and(|m| m.to_ascii_lowercase().contains("nvidia") || m.contains("RTX"));

        GpuUnlockPreflight {
            platform_os: "windows".to_owned(),
            kernel_release: "Windows Dev Host (alvo: linux-lottus 6.14.11)".to_owned(),
            nvidia_gpu_detected,
            nvidia_gpu_model: model,
            kernel_headers_installed: false,
            kernel_headers_path: None,
            dkms_status: DkmsStatus::WindowsDev,
            secure_boot: SecureBootState::UnsupportedOrUnknown,
            cmdline_safe_block: None,
            module_loaded: false,
            config_state: GpuUnlockConfigState::BlacklistedDisabled,
            state: GpuUnlockState::WindowsDevMode,
            warnings: vec![
                "Ambiente Windows Dev: transações reais de DKMS/modprobe ativam automaticamente no Linux nativo."
                    .to_owned(),
            ],
            summary: format!(
                "{} • Perfil: {}",
                GpuUnlockState::WindowsDevMode.label(),
                GpuUnlockState::WindowsDevMode.boot_profile_label()
            ),
        }
    }
}

/// Executes an atomic `enable`, `disable`, or `rollback` transaction against an injectable `root`.
///
/// - In `--dry-run`, builds the exact audit plan (`planned_ops`) without writing any files.
/// - On real execution, creates an atomic backup before editing `/etc/modprobe.d` or
///   `/etc/modules-load.d` and automatically rolls back if any filesystem step fails.
pub fn execute_gpu_unlock_transaction_in_root(
    root: &Path,
    action: GpuUnlockAction,
    dry_run: bool,
    nvidia_gpu_model: Option<&str>,
) -> CoreResult<GpuUnlockTransactionReport> {
    let preflight = probe_gpu_unlock_from_root(root, nvidia_gpu_model);
    let previous_state = preflight.state;

    if action == GpuUnlockAction::Enable {
        if let Some(flag) = &preflight.cmdline_safe_block {
            return Err(unlock_err(format!(
                "Ativação bloqueada pelo Contrato de Segurança Atômica: parâmetro `{flag}` ativo no kernel cmdline."
            )));
        }
        if !preflight.kernel_headers_installed {
            return Err(unlock_err(format!(
                "Headers do kernel `{}` ausentes; instale `linux-lottus-headers` ou `linux-headers` antes de ativar.",
                preflight.kernel_release
            )));
        }
    }

    let blacklist_path = root.join(GPU_UNLOCK_BLACKLIST_REL);
    let modules_load_path = root.join(GPU_UNLOCK_MODULES_LOAD_REL);
    let backup_dir = root.join(GPU_UNLOCK_BACKUP_REL);
    let planned_ops = build_planned_ops(
        action,
        &blacklist_path,
        &modules_load_path,
        &backup_dir,
        backup_dir.is_dir(),
    );

    if dry_run {
        let mut projected = preflight;
        let resulting_state = match action {
            GpuUnlockAction::Enable => {
                projected.config_state = GpuUnlockConfigState::OptInEnabled;
                projected.state = GpuUnlockState::Enabled;
                GpuUnlockState::Enabled
            }
            GpuUnlockAction::Disable | GpuUnlockAction::Rollback => {
                projected.config_state = GpuUnlockConfigState::BlacklistedDisabled;
                if projected.cmdline_safe_block.is_none() && projected.kernel_headers_installed {
                    projected.state = GpuUnlockState::Disabled;
                }
                projected.state
            }
        };
        projected.summary = format!(
            "[DRY-RUN] {} • Perfil: {}",
            resulting_state.label(),
            resulting_state.boot_profile_label()
        );
        let ops_len = planned_ops.len();
        return Ok(GpuUnlockTransactionReport {
            action,
            dry_run: true,
            applied: false,
            previous_state,
            resulting_state,
            backup_path: Some(backup_dir.to_string_lossy().into_owned()),
            planned_ops,
            summary: format!(
                "[Dry-Run] Plano atômico `{}` validado ({ops_len} operações, nenhum arquivo alterado).",
                action.slug(),
            ),
            preflight: projected,
        });
    }

    apply_atomic_action(action, &blacklist_path, &modules_load_path, &backup_dir)?;

    let post = probe_gpu_unlock_from_root(root, nvidia_gpu_model);
    let resulting_state = post.state;
    Ok(GpuUnlockTransactionReport {
        action,
        dry_run: false,
        applied: true,
        previous_state,
        resulting_state,
        backup_path: Some(backup_dir.to_string_lossy().into_owned()),
        planned_ops,
        summary: format!(
            "Transação atômica `{}` concluída: {} -> {}.",
            action.slug(),
            previous_state.label(),
            resulting_state.label()
        ),
        preflight: post,
    })
}

fn build_planned_ops(
    action: GpuUnlockAction,
    blacklist_path: &Path,
    modules_load_path: &Path,
    backup_dir: &Path,
    backup_exists: bool,
) -> Vec<AtomicFileOp> {
    let bl = blacklist_path.to_string_lossy().into_owned();
    let ml = modules_load_path.to_string_lossy().into_owned();
    let bk = backup_dir.to_string_lossy().into_owned();

    match action {
        GpuUnlockAction::Enable => vec![
            AtomicFileOp {
                path: bk,
                operation: "backup".to_owned(),
                detail: "Salva snapshot atômico do estado anterior de modprobe.d e modules-load.d."
                    .to_owned(),
            },
            AtomicFileOp {
                path: ml,
                operation: "write_atomic".to_owned(),
                detail: "Grava entrada opt-in `lottus_gpu_unlock` via arquivo temporário + rename."
                    .to_owned(),
            },
            AtomicFileOp {
                path: bl,
                operation: "remove".to_owned(),
                detail: "Remove blacklist padrão após ativação opt-in explícita.".to_owned(),
            },
        ],
        GpuUnlockAction::Disable => vec![
            AtomicFileOp {
                path: bk,
                operation: "backup".to_owned(),
                detail: "Salva snapshot atômico antes de desativar o módulo.".to_owned(),
            },
            AtomicFileOp {
                path: ml,
                operation: "remove".to_owned(),
                detail: "Remove entrada de carregamento automático em /etc/modules-load.d."
                    .to_owned(),
            },
            AtomicFileOp {
                path: bl,
                operation: "write_atomic".to_owned(),
                detail: "Restaura `blacklist lottus_gpu_unlock` + `install ... /bin/false`."
                    .to_owned(),
            },
        ],
        GpuUnlockAction::Rollback => vec![
            AtomicFileOp {
                path: ml,
                operation: "remove".to_owned(),
                detail: "Remove imediatamente carregamento automático em /etc/modules-load.d."
                    .to_owned(),
            },
            AtomicFileOp {
                path: bl,
                operation: if backup_exists {
                    "restore_backup".to_owned()
                } else {
                    "write_atomic".to_owned()
                },
                detail: if backup_exists {
                    format!("Restaura blacklist segura a partir do snapshot `{bk}`.")
                } else {
                    "Garante blacklist segura padrão (sem snapshot anterior).".to_owned()
                },
            },
            AtomicFileOp {
                path: bk,
                operation: "verify".to_owned(),
                detail: "Confirma retorno ao perfil Gaming Puro (Padrão Seguro).".to_owned(),
            },
        ],
    }
}

fn unlock_err(message: impl Into<String>) -> PlatformError {
    PlatformError::Backend {
        backend: "lottus-gpu-unlock",
        message: message.into(),
    }
}

fn io_err(err: &std::io::Error) -> PlatformError {
    unlock_err(err.to_string())
}

fn apply_atomic_action(
    action: GpuUnlockAction,
    blacklist_path: &Path,
    modules_load_path: &Path,
    backup_dir: &Path,
) -> CoreResult<()> {
    match action {
        GpuUnlockAction::Enable => {
            save_backup_snapshot(blacklist_path, modules_load_path, backup_dir)?;
            if let Err(err) = atomic_write_file(modules_load_path, DEFAULT_MODULES_LOAD_CONF) {
                let _ = restore_safe_disabled(blacklist_path, modules_load_path, backup_dir);
                return Err(io_err(&err));
            }
            if blacklist_path.exists()
                && let Err(err) = fs::remove_file(blacklist_path)
            {
                let _ = restore_safe_disabled(blacklist_path, modules_load_path, backup_dir);
                return Err(io_err(&err));
            }
            Ok(())
        }
        GpuUnlockAction::Disable => {
            save_backup_snapshot(blacklist_path, modules_load_path, backup_dir)?;
            if modules_load_path.exists() {
                fs::remove_file(modules_load_path).map_err(|e| io_err(&e))?;
            }
            atomic_write_file(blacklist_path, DEFAULT_BLACKLIST_CONF).map_err(|e| io_err(&e))?;
            Ok(())
        }
        GpuUnlockAction::Rollback => {
            restore_safe_disabled(blacklist_path, modules_load_path, backup_dir)
        }
    }
}

fn save_backup_snapshot(
    blacklist_path: &Path,
    modules_load_path: &Path,
    backup_dir: &Path,
) -> CoreResult<()> {
    fs::create_dir_all(backup_dir).map_err(|e| io_err(&e))?;
    let bl_bak = backup_dir.join("99-lottus-gpu-unlock-disabled.conf");
    let ml_bak = backup_dir.join("lottus-gpu-unlock.conf");

    if blacklist_path.is_file() {
        let data = fs::read_to_string(blacklist_path).map_err(|e| io_err(&e))?;
        atomic_write_file(&bl_bak, &data).map_err(|e| io_err(&e))?;
    } else if bl_bak.exists() {
        let _ = fs::remove_file(&bl_bak);
    }

    if modules_load_path.is_file() {
        let data = fs::read_to_string(modules_load_path).map_err(|e| io_err(&e))?;
        atomic_write_file(&ml_bak, &data).map_err(|e| io_err(&e))?;
    } else if ml_bak.exists() {
        let _ = fs::remove_file(&ml_bak);
    }

    Ok(())
}

fn restore_safe_disabled(
    blacklist_path: &Path,
    modules_load_path: &Path,
    backup_dir: &Path,
) -> CoreResult<()> {
    if modules_load_path.exists() {
        fs::remove_file(modules_load_path).map_err(|e| io_err(&e))?;
    }
    let bl_bak = backup_dir.join("99-lottus-gpu-unlock-disabled.conf");
    let content = fs::read_to_string(&bl_bak)
        .ok()
        .filter(|s| s.contains("blacklist lottus_gpu_unlock"))
        .unwrap_or_else(|| DEFAULT_BLACKLIST_CONF.to_owned());
    atomic_write_file(blacklist_path, &content).map_err(|e| io_err(&e))?;
    Ok(())
}

fn atomic_write_file(dest: &Path, contents: &str) -> std::io::Result<()> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let file_name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("lottus-gpu-unlock.conf");
    let tmp_path = dest.with_file_name(format!(".{file_name}.tmp.{}", std::process::id()));
    fs::write(&tmp_path, contents)?;
    fs::rename(&tmp_path, dest)?;
    Ok(())
}

fn detect_cmdline_safe_block(cmdline: &str) -> Option<String> {
    for token in cmdline.split_whitespace() {
        let lower = token.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "lottus.gpu_unlock=0" | "nomodeset" | "nvidia_drm.modeset=0"
        ) {
            return Some(token.to_owned());
        }
    }
    None
}

fn detect_nvidia_gpu(root: &Path, nvidia_gpu_model: Option<&str>) -> (bool, Option<String>) {
    if let Some(model) = nvidia_gpu_model.map(str::trim).filter(|s| !s.is_empty()) {
        let is_nv = model.to_ascii_lowercase().contains("nvidia") || model.contains("RTX");
        return (is_nv, Some(model.to_owned()));
    }
    if root.join("sys/module/nvidia").exists()
        || root.join("proc/driver/nvidia/version").is_file()
        || root.join("dev/nvidia0").exists()
    {
        let model = fs::read_to_string(root.join("proc/driver/nvidia/gpus/0/information"))
            .ok()
            .and_then(|raw| {
                raw.lines()
                    .find_map(|line| line.strip_prefix("Model:"))
                    .map(|v| v.trim().to_owned())
            })
            .or_else(|| Some("NVIDIA GPU (driver ativo)".to_owned()));
        return (true, model);
    }
    (false, None)
}

fn detect_kernel_headers(root: &Path, kernel_release: &str) -> Option<String> {
    if kernel_release.is_empty() || kernel_release == "unknown" {
        return None;
    }
    let candidates: [PathBuf; 2] = [
        root.join("usr/lib/modules")
            .join(kernel_release)
            .join("build"),
        root.join("lib/modules").join(kernel_release).join("build"),
    ];
    candidates
        .into_iter()
        .find(|p| p.is_dir())
        .map(|p| p.to_string_lossy().into_owned())
}

fn detect_dkms_status(root: &Path) -> DkmsStatus {
    let dkms_dir = root.join("var/lib/dkms/lottus-gpu-unlock");
    if let Ok(entries) = fs::read_dir(&dkms_dir) {
        for entry in entries.flatten() {
            if entry.path().is_dir() {
                let ver = entry.file_name().to_string_lossy().into_owned();
                if !ver.is_empty() && ver != "kernel" {
                    return DkmsStatus::Installed(ver);
                }
            }
        }
    }

    let usr_src = root.join("usr/src");
    if let Ok(entries) = fs::read_dir(&usr_src) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(ver) = name.strip_prefix("lottus-gpu-unlock-")
                && entry.path().join("dkms.conf").is_file()
            {
                return DkmsStatus::SourceOnly(ver.to_owned());
            }
        }
    }

    DkmsStatus::NotInstalled
}

fn detect_secure_boot(root: &Path) -> SecureBootState {
    let efivars = root.join("sys/firmware/efi/efivars");
    let Ok(entries) = fs::read_dir(&efivars) else {
        return SecureBootState::UnsupportedOrUnknown;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("SecureBoot-")
            && let Ok(bytes) = fs::read(entry.path())
        {
            // EFI efivarfs format: 4-byte attributes header + payload byte (1 = enabled, 0 = disabled).
            if let Some(&flag) = bytes.get(4) {
                return if flag == 1 {
                    SecureBootState::Enabled
                } else {
                    SecureBootState::Disabled
                };
            }
        }
    }
    SecureBootState::UnsupportedOrUnknown
}

fn detect_module_loaded(root: &Path) -> bool {
    if root.join("sys/module/lottus_gpu_unlock").is_dir() {
        return true;
    }
    fs::read_to_string(root.join("proc/modules")).is_ok_and(|raw| {
        raw.lines()
            .any(|line| line.split_whitespace().next() == Some("lottus_gpu_unlock"))
    })
}

fn detect_config_state(root: &Path) -> GpuUnlockConfigState {
    let blacklist = root.join(GPU_UNLOCK_BLACKLIST_REL);
    let modules_load = root.join(GPU_UNLOCK_MODULES_LOAD_REL);

    let bl_active =
        fs::read_to_string(&blacklist).is_ok_and(|raw| raw.contains("blacklist lottus_gpu_unlock"));
    let ml_active = fs::read_to_string(&modules_load)
        .is_ok_and(|raw| raw.lines().any(|l| l.trim() == "lottus_gpu_unlock"));

    if bl_active {
        GpuUnlockConfigState::BlacklistedDisabled
    } else if ml_active {
        GpuUnlockConfigState::OptInEnabled
    } else {
        GpuUnlockConfigState::Absent
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

    fn temp_root(tag: &str) -> PathBuf {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "lottus_gpu_unlock_{}_{}_{}",
            std::process::id(),
            seq,
            tag
        ));
        fs::create_dir_all(&dir).expect("create temp root");
        dir
    }

    fn seed_healthy_linux_root(root: &Path, cmdline: &str, with_headers: bool, secure_boot: bool) {
        fs::create_dir_all(root.join("proc/sys/kernel")).expect("mkdir proc");
        fs::create_dir_all(root.join("sys/module/nvidia")).expect("mkdir nvidia");
        fs::create_dir_all(root.join("var/lib/dkms/lottus-gpu-unlock/0.1.0")).expect("mkdir dkms");
        fs::create_dir_all(root.join("sys/firmware/efi/efivars")).expect("mkdir efivars");
        fs::create_dir_all(root.join("etc/modprobe.d")).expect("mkdir modprobe.d");

        fs::write(root.join("proc/sys/kernel/osrelease"), "6.14.11-1-lottus\n").expect("osrelease");
        fs::write(root.join("proc/cmdline"), format!("{cmdline}\n")).expect("cmdline");
        fs::write(root.join(GPU_UNLOCK_BLACKLIST_REL), DEFAULT_BLACKLIST_CONF).expect("blacklist");

        let sb_byte: u8 = u8::from(secure_boot);
        fs::write(
            root.join("sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c"),
            [0x06, 0x00, 0x00, 0x00, sb_byte],
        )
        .expect("efivar");

        if with_headers {
            fs::create_dir_all(root.join("usr/lib/modules/6.14.11-1-lottus/build"))
                .expect("mkdir headers");
        }
    }

    #[test]
    fn preflight_detects_disabled_enabled_blocked_and_missing_headers_on_synthetic_roots() {
        // 1. Default safe Disabled (headers OK, Secure Boot OFF, NVIDIA OK)
        let r_disabled = temp_root("disabled");
        seed_healthy_linux_root(
            &r_disabled,
            "quiet splash nvidia_drm.modeset=1",
            true,
            false,
        );
        let p = probe_gpu_unlock_from_root(&r_disabled, Some("NVIDIA GeForce RTX 3060"));
        assert_eq!(p.state, GpuUnlockState::Disabled);
        assert!(p.nvidia_gpu_detected);
        assert!(p.kernel_headers_installed);
        assert_eq!(p.secure_boot, SecureBootState::Disabled);
        assert_eq!(p.dkms_status, DkmsStatus::Installed("0.1.0".to_owned()));
        assert_eq!(p.config_state, GpuUnlockConfigState::BlacklistedDisabled);
        assert!(p.can_enable());

        // 2. BlockedBySafeMode via lottus.gpu_unlock=0
        let r_blocked = temp_root("blocked_param");
        seed_healthy_linux_root(&r_blocked, "quiet splash lottus.gpu_unlock=0", true, true);
        let p_blocked = probe_gpu_unlock_from_root(&r_blocked, None);
        assert_eq!(p_blocked.state, GpuUnlockState::BlockedBySafeMode);
        assert_eq!(
            p_blocked.cmdline_safe_block.as_deref(),
            Some("lottus.gpu_unlock=0")
        );
        assert_eq!(p_blocked.secure_boot, SecureBootState::Enabled);
        assert!(!p_blocked.can_enable());

        // 3. BlockedBySafeMode via nomodeset (Safe Graphics)
        let r_nomodeset = temp_root("blocked_nomodeset");
        seed_healthy_linux_root(&r_nomodeset, "nomodeset loglevel=3", true, false);
        let p_nomodeset = probe_gpu_unlock_from_root(&r_nomodeset, None);
        assert_eq!(p_nomodeset.state, GpuUnlockState::BlockedBySafeMode);
        assert_eq!(p_nomodeset.cmdline_safe_block.as_deref(), Some("nomodeset"));

        // 4. MissingHeaders
        let r_no_hdr = temp_root("missing_headers");
        seed_healthy_linux_root(&r_no_hdr, "quiet splash", false, false);
        let p_hdr = probe_gpu_unlock_from_root(&r_no_hdr, None);
        assert_eq!(p_hdr.state, GpuUnlockState::MissingHeaders);
        assert!(!p_hdr.kernel_headers_installed);
        assert!(!p_hdr.can_enable());

        let _ = fs::remove_dir_all(&r_disabled);
        let _ = fs::remove_dir_all(&r_blocked);
        let _ = fs::remove_dir_all(&r_nomodeset);
        let _ = fs::remove_dir_all(&r_no_hdr);
    }

    #[test]
    fn atomic_enable_disable_rollback_and_dry_run_work_safely_in_temp_root() {
        let root = temp_root("atomic_tx");
        seed_healthy_linux_root(&root, "quiet splash nvidia_drm.modeset=1", true, false);

        // 1. Dry-run enable MUST NOT mutate disk
        let dry_en = execute_gpu_unlock_transaction_in_root(
            &root,
            GpuUnlockAction::Enable,
            true,
            Some("NVIDIA GeForce RTX 3060"),
        )
        .expect("dry-run enable succeeds");
        assert!(dry_en.dry_run);
        assert!(!dry_en.applied);
        assert_eq!(dry_en.previous_state, GpuUnlockState::Disabled);
        assert_eq!(dry_en.resulting_state, GpuUnlockState::Enabled);
        assert_eq!(dry_en.planned_ops.len(), 3);
        assert!(root.join(GPU_UNLOCK_BLACKLIST_REL).is_file());
        assert!(!root.join(GPU_UNLOCK_MODULES_LOAD_REL).exists());

        // 2. Real enable creates backup, writes modules-load.d, removes blacklist
        let en = execute_gpu_unlock_transaction_in_root(
            &root,
            GpuUnlockAction::Enable,
            false,
            Some("NVIDIA GeForce RTX 3060"),
        )
        .expect("real enable succeeds");
        assert!(en.applied);
        assert_eq!(en.resulting_state, GpuUnlockState::Enabled);
        assert!(root.join(GPU_UNLOCK_MODULES_LOAD_REL).is_file());
        assert!(!root.join(GPU_UNLOCK_BLACKLIST_REL).exists());
        assert!(
            root.join(GPU_UNLOCK_BACKUP_REL)
                .join("99-lottus-gpu-unlock-disabled.conf")
                .is_file()
        );

        // 3. Real rollback restores safe disabled state immediately
        let rb = execute_gpu_unlock_transaction_in_root(
            &root,
            GpuUnlockAction::Rollback,
            false,
            Some("NVIDIA GeForce RTX 3060"),
        )
        .expect("rollback succeeds");
        assert!(rb.applied);
        assert_eq!(rb.previous_state, GpuUnlockState::Enabled);
        assert_eq!(rb.resulting_state, GpuUnlockState::Disabled);
        assert!(root.join(GPU_UNLOCK_BLACKLIST_REL).is_file());
        assert!(!root.join(GPU_UNLOCK_MODULES_LOAD_REL).exists());

        // 4. Enable refused under lottus.gpu_unlock=0
        fs::write(
            root.join("proc/cmdline"),
            "quiet splash lottus.gpu_unlock=0\n",
        )
        .expect("write safe cmdline");
        let blocked = execute_gpu_unlock_transaction_in_root(
            &root,
            GpuUnlockAction::Enable,
            false,
            Some("NVIDIA GeForce RTX 3060"),
        );
        assert!(blocked.is_err());

        // 5. Disable still allowed even under safe mode
        let dis = execute_gpu_unlock_transaction_in_root(
            &root,
            GpuUnlockAction::Disable,
            true,
            Some("NVIDIA GeForce RTX 3060"),
        )
        .expect("dry-run disable always allowed");
        assert!(dis.dry_run);
        assert_eq!(dis.planned_ops.len(), 3);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn shipped_gpu_unlock_packaging_enforces_phase7_atomic_safety_contract() {
        let pkg_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("packaging")
            .join("gpu-unlock");

        let pkgbuild = fs::read_to_string(pkg_dir.join("PKGBUILD")).expect("read PKGBUILD");
        let dkms = fs::read_to_string(pkg_dir.join("dkms.conf")).expect("read dkms.conf");
        let blacklist = fs::read_to_string(pkg_dir.join("99-lottus-gpu-unlock-disabled.conf"))
            .expect("read blacklist");
        let ctl = fs::read_to_string(pkg_dir.join("lottus-gpu-unlock-ctl")).expect("read ctl");
        let makefile = fs::read_to_string(pkg_dir.join("Makefile")).expect("read Makefile");
        let module_c =
            fs::read_to_string(pkg_dir.join("lottus_gpu_unlock.c")).expect("read module c");

        assert!(pkgbuild.contains("pkgname=lottus-gpu-unlock-dkms"));
        assert!(pkgbuild.contains("linux-lottus-headers"));
        assert!(pkgbuild.contains("linux-headers"));
        assert!(dkms.contains("AUTOINSTALL=\"yes\""));
        assert!(dkms.contains("REMAKE_INITRD=\"no\""));
        assert!(blacklist.contains("blacklist lottus_gpu_unlock"));
        assert!(blacklist.contains("install lottus_gpu_unlock /bin/false"));
        assert!(ctl.contains("--dry-run"));
        assert!(ctl.contains("rollback"));
        assert!(ctl.contains("lottus.gpu_unlock=0"));
        assert!(module_c.contains("lottus.gpu_unlock=0"));
        assert!(makefile.contains("lottus_gpu_unlock.o"));

        for (name, content) in [
            ("PKGBUILD", &pkgbuild),
            ("dkms.conf", &dkms),
            ("99-lottus-gpu-unlock-disabled.conf", &blacklist),
            ("lottus-gpu-unlock-ctl", &ctl),
            ("Makefile", &makefile),
            ("lottus_gpu_unlock.c", &module_c),
        ] {
            assert!(
                !content.contains('\r'),
                "CRLF detected in packaging/gpu-unlock/{name}"
            );
        }
    }
}

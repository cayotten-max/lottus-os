//! Pure, deterministic `umu-launcher` command & environment planner + OS-isolated launcher.

use std::collections::BTreeMap;
use std::path::Path;

use tokio::process::Command as TokioCommand;

use crate::error::{GamesError, GamesResult};
use crate::model::{GameEntry, GameRuntime, SyncBackend};
use crate::stack::GamingStackReport;
#[cfg(target_os = "linux")]
use crate::stack::{GamingStackProbePaths, probe_gaming_stack_with_paths};

/// Environment variables explicitly removed via `.env_remove(...)` from any inherited
/// parent process environment when **Modo Seguro Online (Anti-Cheat Safe)** is active.
pub const ONLINE_SAFE_STRIPPED_ENV_KEYS: &[&str] = &[
    "LD_PRELOAD",
    "WINEDLLOVERRIDES",
    "DXVK_ASYNC",
    "ENABLE_LSFG_VK",
    "LSFG_PROCESS",
    "DLSSG_OPEN",
    "OPTISCALER_ENABLE",
];

/// Unsafe environment variable prefixes stripped from custom CLI arguments under **Modo Seguro Online**.
const UNSAFE_ONLINE_ENV_PREFIXES: &[&str] = &[
    "LD_PRELOAD=",
    "WINEDLLOVERRIDES=",
    "DXVK_ASYNC=",
    "ENABLE_LSFG_VK=",
    "LSFG_",
    "OPTISCALER_",
    "DLSSG_OPEN=",
];

/// Complete, reproducible launch plan generated from a [`GameEntry`] and its [`crate::model::GameProfile`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchPlan {
    /// Executable invoked (`umu-run` on Proton runtimes, or direct binary path).
    pub program: String,
    /// Ordered CLI arguments passed to `program`.
    pub args: Vec<String>,
    /// Ordered environment variables (`KEY`, `VALUE`).
    pub env: Vec<(String, String)>,
    /// Inherited parent environment variable keys explicitly removed via `.env_remove(...)`.
    pub removed_env_keys: Vec<String>,
    /// Whether **Modo Seguro Online** guardrails were enforced during planning.
    pub online_safe_enforced: bool,
    /// List of injectors or unsafe overrides blocked by **Modo Seguro Online**.
    pub blocked_items: Vec<String>,
    /// Optional runtime resolution note (e.g., detected `Proton-CachyOS` path or fallback).
    pub runtime_resolution_note: Option<String>,
}

impl LaunchPlan {
    /// Renders a clean, copy-ready POSIX shell invocation preview (`KEY=VAL umu-run ...`).
    pub fn shell_preview(&self) -> String {
        let mut parts = Vec::with_capacity(self.env.len() + self.args.len() + 1);
        for (k, v) in &self.env {
            parts.push(format!("{k}={}", quote_if_needed(v)));
        }
        parts.push(quote_if_needed(&self.program));
        for arg in &self.args {
            parts.push(quote_if_needed(arg));
        }
        parts.join(" ")
    }

    /// Returns the value of an environment variable in this plan, if present.
    pub fn env_value(&self, key: &str) -> Option<&str> {
        self.env
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

/// Builds a deterministic [`LaunchPlan`] enforcing all **Modo Seguro Online** invariants.
pub fn build_launch_plan(game: &GameEntry) -> LaunchPlan {
    build_launch_plan_with_stack(game, None)
}

/// Builds a deterministic [`LaunchPlan`] using an optional probed [`GamingStackReport`]
/// to resolve the real installed `PROTONPATH` (`Proton-CachyOS` / `GE-Proton`) and `umu-run`.
pub fn build_launch_plan_with_stack(
    game: &GameEntry,
    stack: Option<&GamingStackReport>,
) -> LaunchPlan {
    let profile = &game.profile;
    let safe_mode = profile.online_safe_mode;
    let mut env: Vec<(String, String)> = Vec::new();
    let mut blocked_items: Vec<String> = Vec::new();

    let is_proton = matches!(
        profile.runtime,
        GameRuntime::ProtonCachyOs | GameRuntime::GeProton
    );

    let (resolved_proton, runtime_resolution_note) = resolve_proton_path(profile.runtime, stack);
    if let Some(proton_path) = resolved_proton {
        env.push(("PROTONPATH".to_owned(), proton_path));
        let game_id = game.steam_app_id.map_or_else(
            || format!("umu-{}", game.id),
            |app_id| format!("umu-{app_id}"),
        );
        env.push(("GAMEID".to_owned(), game_id));
    }

    if is_proton && let Some(prefix) = &game.wine_prefix {
        env.push((
            "WINEPREFIX".to_owned(),
            prefix.to_string_lossy().into_owned(),
        ));
    }

    append_graphics_env(game, is_proton, safe_mode, &mut env, &mut blocked_items);
    append_enhancer_env(game, is_proton, safe_mode, &mut env, &mut blocked_items);

    if profile.lottus_fps_overlay {
        env.push(("LOTTUS_FPS_OVERLAY".to_owned(), "1".to_owned()));
    }

    let exe_str = game.executable_path.to_string_lossy().into_owned();
    let umu_program = stack.and_then(|s| s.umu_run_path.as_ref()).map_or_else(
        || "umu-run".to_owned(),
        |p| p.to_string_lossy().into_owned(),
    );

    let (program, mut args) = if is_proton {
        (umu_program, vec![exe_str])
    } else {
        (exe_str, Vec::new())
    };

    append_sanitized_custom_args(
        &profile.custom_args,
        safe_mode,
        &mut args,
        &mut blocked_items,
    );

    let removed_env_keys = if safe_mode {
        ONLINE_SAFE_STRIPPED_ENV_KEYS
            .iter()
            .map(|k| (*k).to_owned())
            .collect()
    } else {
        Vec::new()
    };

    LaunchPlan {
        program,
        args,
        env,
        removed_env_keys,
        online_safe_enforced: safe_mode,
        blocked_items,
        runtime_resolution_note,
    }
}

fn resolve_proton_path(
    runtime: GameRuntime,
    stack: Option<&GamingStackReport>,
) -> (Option<String>, Option<String>) {
    let Some(default_token) = runtime.proton_path_env() else {
        return (None, None);
    };

    let Some(report) = stack.filter(|r| !r.is_windows_dev) else {
        return (Some(default_token.to_owned()), None);
    };

    if let Some(exact) = report.preferred_proton_path(runtime) {
        let path_str = exact.to_string_lossy().into_owned();
        let note = format!(
            "{} resolvido automaticamente em {path_str}.",
            runtime.label()
        );
        return (Some(path_str), Some(note));
    }

    if let Some(fallback) = report.fallback_proton_runtime(runtime) {
        let path_str = fallback.path.to_string_lossy().into_owned();
        let note = format!(
            "{} não instalado; fallback automático para {} em {path_str}.",
            runtime.label(),
            fallback.name
        );
        return (Some(path_str), Some(note));
    }

    let note = format!(
        "{} não encontrado em compatibilitytools.d; mantendo PROTONPATH padrão ({default_token}).",
        runtime.label()
    );
    (Some(default_token.to_owned()), Some(note))
}

fn append_graphics_env(
    game: &GameEntry,
    is_proton: bool,
    safe_mode: bool,
    env: &mut Vec<(String, String)>,
    blocked_items: &mut Vec<String>,
) {
    let graphics = &game.profile.graphics;
    if is_proton {
        match graphics.sync_backend {
            SyncBackend::Ntsync => {
                env.push(("PROTON_ENABLE_NTSYNC".to_owned(), "1".to_owned()));
                env.push(("PROTON_USE_NTSYNC".to_owned(), "1".to_owned()));
            }
            SyncBackend::Fsync => env.push(("PROTON_NO_ESYNC".to_owned(), "1".to_owned())),
            SyncBackend::Esync => env.push(("PROTON_NO_FSYNC".to_owned(), "1".to_owned())),
        }

        env.push(("PROTON_ENABLE_NVAPI".to_owned(), "1".to_owned()));

        if graphics.dxvk_gplasync {
            if safe_mode {
                blocked_items.push("DXVK_ASYNC (bloqueado em Modo Seguro Online)".to_owned());
            } else {
                env.push(("DXVK_ASYNC".to_owned(), "1".to_owned()));
            }
        }

        if graphics.vkd3d_proton {
            env.push(("VKD3D_CONFIG".to_owned(), "dxr11".to_owned()));
        }
    }

    if graphics.hdr_wayland {
        env.push(("ENABLE_HDR_WSI".to_owned(), "1".to_owned()));
        env.push(("DXVK_HDR".to_owned(), "1".to_owned()));
        if is_proton {
            env.push(("PROTON_ENABLE_WAYLAND".to_owned(), "1".to_owned()));
        }
    }
}

fn append_enhancer_env(
    game: &GameEntry,
    is_proton: bool,
    safe_mode: bool,
    env: &mut Vec<(String, String)>,
    blocked_items: &mut Vec<String>,
) {
    let enhancers = &game.profile.enhancers;
    if safe_mode {
        if is_proton {
            env.push(("PROTON_EAC_RUNTIME".to_owned(), "1".to_owned()));
            env.push(("PROTON_BATTLEYE_RUNTIME".to_owned(), "1".to_owned()));
        }
        if enhancers.lsfg_vk {
            blocked_items.push("lsfg-vk (Frame Generation)".to_owned());
        }
        if enhancers.dlssg_open {
            blocked_items.push("dlssg-open".to_owned());
        }
        if enhancers.optiscaler {
            blocked_items.push("OptiScaler".to_owned());
        }
    } else {
        if enhancers.lsfg_vk {
            env.push(("LSFG_PROCESS".to_owned(), game.id.clone()));
            env.push(("ENABLE_LSFG_VK".to_owned(), "1".to_owned()));
        }
        if enhancers.dlssg_open {
            env.push(("DLSSG_OPEN".to_owned(), "1".to_owned()));
        }
        if enhancers.optiscaler {
            env.push(("OPTISCALER_ENABLE".to_owned(), "1".to_owned()));
        }
    }
}

fn append_sanitized_custom_args(
    custom_args: &str,
    safe_mode: bool,
    args: &mut Vec<String>,
    blocked_items: &mut Vec<String>,
) {
    for token in custom_args.split_whitespace() {
        let upper = token.to_ascii_uppercase();
        if safe_mode
            && UNSAFE_ONLINE_ENV_PREFIXES
                .iter()
                .any(|prefix| upper.starts_with(prefix))
        {
            blocked_items.push(format!("Flag bloqueada: {token}"));
            continue;
        }
        args.push(token.to_owned());
    }
}

/// Builds a configured [`tokio::process::Command`] applying explicit `.env_remove(...)`
/// stripping for every key in [`ONLINE_SAFE_STRIPPED_ENV_KEYS`] whenever **Modo Seguro Online**
/// is active, preventing any inherited parent environment variable from leaking into the game.
pub fn build_tokio_launch_command(plan: &LaunchPlan, working_dir: Option<&Path>) -> TokioCommand {
    let mut cmd = TokioCommand::new(&plan.program);
    if let Some(dir) = working_dir.filter(|d| d.is_dir()) {
        cmd.current_dir(dir);
    }

    if plan.online_safe_enforced {
        for key in ONLINE_SAFE_STRIPPED_ENV_KEYS {
            cmd.env_remove(key);
        }
    }
    for key in &plan.removed_env_keys {
        cmd.env_remove(key);
    }

    for (key, value) in &plan.env {
        cmd.env(key, value);
    }
    cmd.args(&plan.args);
    cmd
}

/// Pure simulation of the effective child environment map given an inherited `parent_env`
/// and a [`LaunchPlan`], matching [`build_tokio_launch_command`] semantics exactly.
pub fn resolve_effective_env<I, K, V>(parent_env: I, plan: &LaunchPlan) -> BTreeMap<String, String>
where
    I: IntoIterator<Item = (K, V)>,
    K: Into<String>,
    V: Into<String>,
{
    let mut merged: BTreeMap<String, String> = parent_env
        .into_iter()
        .map(|(k, v)| (k.into(), v.into()))
        .collect();

    if plan.online_safe_enforced {
        for key in ONLINE_SAFE_STRIPPED_ENV_KEYS {
            merged.remove(*key);
        }
    }
    for key in &plan.removed_env_keys {
        merged.remove(key);
    }
    for (key, value) in &plan.env {
        merged.insert(key.clone(), value.clone());
    }
    merged
}

fn quote_if_needed(value: &str) -> String {
    if value.is_empty()
        || value
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '$' | '&' | ';'))
    {
        format!("\"{}\"", value.replace('"', "\\\""))
    } else {
        value.to_owned()
    }
}

/// Execution mode requested from the OS-isolated [`GameLauncherBackend`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchMode {
    /// Safe dry-run logging the generated `umu-launcher` command and environment without spawning.
    SimulatedDryRun,
    /// Actual OS execution (local `.exe` on Windows, or real `umu-launcher` on Linux).
    NativeExecute,
}

impl LaunchMode {
    /// Concise slug used in IPC snapshots and CLI output.
    pub const fn slug(self) -> &'static str {
        match self {
            Self::SimulatedDryRun => "dry-run",
            Self::NativeExecute => "native",
        }
    }
}

/// Detailed result returned after launching or simulating a game.
#[derive(Debug, Clone)]
pub struct LaunchReport {
    /// Mode used.
    pub mode: LaunchMode,
    /// Exact computed launch plan.
    pub plan: LaunchPlan,
    /// Whether an external OS process was actually spawned.
    pub process_spawned: bool,
    /// OS process identifier (`PID`) when a child process was spawned.
    pub pid: Option<u32>,
    /// Structured log lines displayed inside the UI launch drawer and CLI output.
    pub log_lines: Vec<String>,
}

/// OS-isolated game execution contract (`Windows` dry-run / `.exe` vs `Linux` `umu-launcher`).
pub trait GameLauncherBackend: Send + Sync {
    /// Returns human-readable backend label.
    fn backend_label(&self) -> &'static str;

    /// Executes or simulates launching `game` according to `mode`.
    fn launch(&self, game: &GameEntry, mode: LaunchMode) -> GamesResult<LaunchReport>;
}

/// Creates the platform-native [`GameLauncherBackend`].
pub fn default_game_launcher() -> Box<dyn GameLauncherBackend> {
    #[cfg(target_os = "windows")]
    {
        Box::new(WindowsGameLauncher)
    }

    #[cfg(target_os = "linux")]
    {
        Box::new(LinuxGameLauncher::default())
    }
}

/// Launches or dry-runs `game` asynchronously using the active OS backend without blocking UI/IPC threads.
pub async fn launch_game_async(game: GameEntry, mode: LaunchMode) -> GamesResult<LaunchReport> {
    #[cfg(target_os = "linux")]
    {
        LinuxGameLauncher::default().launch_async(&game, mode).await
    }

    #[cfg(target_os = "windows")]
    {
        tokio::task::spawn_blocking(move || WindowsGameLauncher.launch(&game, mode))
            .await
            .map_err(|err| GamesError::Worker(err.to_string()))?
    }
}

fn format_common_launch_logs(game: &GameEntry, plan: &LaunchPlan) -> Vec<String> {
    let mut logs = vec![
        format!(
            "[LottusGame Center] Jogo: {} ({})",
            game.title,
            game.platform.label()
        ),
        format!(
            "[Runtime] {} • Sync: {}",
            game.profile.runtime.label(),
            game.profile.graphics.sync_backend.label()
        ),
        format!(
            "[Modo Seguro Online] {}",
            if plan.online_safe_enforced {
                "ATIVO (anti-cheat protegido — variáveis invasivas removidas do ambiente)"
            } else {
                "Desativado"
            }
        ),
    ];

    if let Some(note) = &plan.runtime_resolution_note {
        logs.push(format!("[Proton] {note}"));
    }

    if !plan.removed_env_keys.is_empty() {
        logs.push(format!(
            "[Env Sanitizado] Removido do ambiente pai: {}",
            plan.removed_env_keys.join(", ")
        ));
    }

    logs.push(format!(
        "[Plano Linux umu-launcher] {}",
        plan.shell_preview()
    ));

    for blocked in &plan.blocked_items {
        logs.push(format!("[Bloqueado] {blocked}"));
    }

    logs
}

/// Windows development launcher: safe dry-run with full Linux plan log + optional real `.exe` start.
#[cfg(target_os = "windows")]
#[derive(Debug, Default)]
pub struct WindowsGameLauncher;

#[cfg(target_os = "windows")]
impl GameLauncherBackend for WindowsGameLauncher {
    fn backend_label(&self) -> &'static str {
        "Windows Dev (Dry-Run umu + .exe Local)"
    }

    fn launch(&self, game: &GameEntry, mode: LaunchMode) -> GamesResult<LaunchReport> {
        let plan = build_launch_plan(game);
        let mut logs = format_common_launch_logs(game, &plan);

        match mode {
            LaunchMode::SimulatedDryRun => {
                logs.push(
                    "[Dry-Run Windows] Simulação concluída com sucesso (nenhum processo spawned)."
                        .to_owned(),
                );
                Ok(LaunchReport {
                    mode,
                    plan,
                    process_spawned: false,
                    pid: None,
                    log_lines: logs,
                })
            }
            LaunchMode::NativeExecute => {
                let exe: &Path = &game.executable_path;
                if !exe.is_file() {
                    return Err(GamesError::LaunchFailed {
                        path: game.executable_path.clone(),
                        message: "executável .exe não encontrado neste computador Windows (use Simular Lançamento ou importe um .exe local)".to_owned(),
                    });
                }

                let mut cmd = std::process::Command::new(exe);
                if let Some(parent) = exe.parent() {
                    cmd.current_dir(parent);
                }
                if plan.online_safe_enforced {
                    for key in ONLINE_SAFE_STRIPPED_ENV_KEYS {
                        cmd.env_remove(key);
                    }
                }
                for arg in game.profile.custom_args.split_whitespace() {
                    cmd.arg(arg);
                }
                let child = cmd.spawn().map_err(|err| GamesError::LaunchFailed {
                    path: game.executable_path.clone(),
                    message: err.to_string(),
                })?;
                let pid = child.id();

                logs.push(format!(
                    "[Windows Local] Processo iniciado diretamente (PID {pid}): {}",
                    exe.display()
                ));
                Ok(LaunchReport {
                    mode,
                    plan,
                    process_spawned: true,
                    pid: Some(pid),
                    log_lines: logs,
                })
            }
        }
    }
}

/// Real Linux game launcher executing via `tokio::process::Command` (`umu-run` + `Proton-CachyOS` / `GE-Proton`),
/// with safe `WINEPREFIX` creation and strict **Modo Seguro Online** `.env_remove(...)` sanitization.
#[cfg(target_os = "linux")]
#[derive(Debug, Clone)]
pub struct LinuxGameLauncher {
    probe_paths: GamingStackProbePaths,
}

#[cfg(target_os = "linux")]
impl Default for LinuxGameLauncher {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_os = "linux")]
impl LinuxGameLauncher {
    /// Creates a [`LinuxGameLauncher`] probing the host's default Arch Linux / `LottusOS` paths.
    pub fn new() -> Self {
        Self {
            probe_paths: GamingStackProbePaths::linux_defaults(),
        }
    }

    /// Creates a [`LinuxGameLauncher`] with injectable [`GamingStackProbePaths`] for isolated testing.
    pub const fn with_probe_paths(probe_paths: GamingStackProbePaths) -> Self {
        Self { probe_paths }
    }

    /// Executes or dry-runs `game` asynchronously using `tokio::process::Command` and `tokio::fs`.
    pub async fn launch_async(
        &self,
        game: &GameEntry,
        mode: LaunchMode,
    ) -> GamesResult<LaunchReport> {
        let stack = probe_gaming_stack_with_paths(&self.probe_paths);
        let plan = build_launch_plan_with_stack(game, Some(&stack));
        let mut logs = format_common_launch_logs(game, &plan);
        logs.push(format!("[Gaming Stack] {}", stack.summary_line()));

        let is_proton = matches!(
            game.profile.runtime,
            GameRuntime::ProtonCachyOs | GameRuntime::GeProton
        );

        match mode {
            LaunchMode::SimulatedDryRun => {
                if is_proton && stack.umu_run_path.is_none() {
                    logs.push(
                        "[Aviso Preflight] umu-run não detectado neste host (Dry-Run gerou o plano mesmo assim)."
                            .to_owned(),
                    );
                }
                if !game.executable_path.is_file() {
                    logs.push(format!(
                        "[Aviso Preflight] Executável ainda não existe em disco: {}",
                        game.executable_path.display()
                    ));
                }
                logs.push(
                    "[Dry-Run Linux] Simulação concluída com segurança (nenhum processo spawned)."
                        .to_owned(),
                );
                Ok(LaunchReport {
                    mode,
                    plan,
                    process_spawned: false,
                    pid: None,
                    log_lines: logs,
                })
            }
            LaunchMode::NativeExecute => {
                if !game.executable_path.is_file() {
                    return Err(GamesError::LaunchFailed {
                        path: game.executable_path.clone(),
                        message: "executável do jogo não encontrado em disco no Linux".to_owned(),
                    });
                }

                if is_proton {
                    if stack.umu_run_path.is_none() {
                        return Err(GamesError::LaunchFailed {
                            path: std::path::PathBuf::from("umu-run"),
                            message: "umu-run não encontrado no PATH nem em /usr/bin/umu-run ou ~/.local/bin/umu-run (instale `umu-launcher`)".to_owned(),
                        });
                    }

                    if let Some(prefix) = &game.wine_prefix {
                        tokio::fs::create_dir_all(prefix).await.map_err(|source| {
                            GamesError::Io {
                                path: prefix.clone(),
                                source,
                            }
                        })?;
                        logs.push(format!(
                            "[WINEPREFIX] Diretório preparado com segurança: {}",
                            prefix.display()
                        ));
                    }
                }

                let mut cmd = build_tokio_launch_command(&plan, game.executable_path.parent());
                let child = cmd.spawn().map_err(|err| GamesError::LaunchFailed {
                    path: std::path::PathBuf::from(&plan.program),
                    message: format!("falha ao iniciar processo '{}': {err}", plan.program),
                })?;

                let pid = child.id();
                logs.push(format!(
                    "[Linux Execução] Processo '{}' iniciado com sucesso (PID {}).",
                    plan.program,
                    pid.map_or_else(|| "desconhecido".to_owned(), |p| format!("{p}"))
                ));

                Ok(LaunchReport {
                    mode,
                    plan,
                    process_spawned: true,
                    pid,
                    log_lines: logs,
                })
            }
        }
    }
}

#[cfg(target_os = "linux")]
impl GameLauncherBackend for LinuxGameLauncher {
    fn backend_label(&self) -> &'static str {
        "Linux umu-launcher (Real)"
    }

    fn launch(&self, game: &GameEntry, mode: LaunchMode) -> GamesResult<LaunchReport> {
        if let Ok(handle) = tokio::runtime::Handle::try_current()
            && handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread
        {
            return tokio::task::block_in_place(|| handle.block_on(self.launch_async(game, mode)));
        }

        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|err| GamesError::Worker(err.to_string()))?;
        rt.block_on(self.launch_async(game, mode))
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::path::PathBuf;

    use super::*;
    use crate::model::{FrameEnhancers, GamePlatform, GameProfile, GraphicsLayers};
    use crate::stack::{DetectedProtonRuntime, ProtonRuntimeKind};

    fn sample_game(online_safe: bool) -> GameEntry {
        GameEntry {
            id: "cyberpunk-2077".to_owned(),
            title: "Cyberpunk 2077".to_owned(),
            platform: GamePlatform::Steam,
            executable_path: PathBuf::from("/games/Cyberpunk 2077/bin/x64/Cyberpunk2077.exe"),
            wine_prefix: Some(PathBuf::from("/home/lotus/Games/prefixes/cyberpunk")),
            steam_app_id: Some(1_091_500),
            favorite: true,
            tags: vec!["RPG".to_owned()],
            playtime_minutes: 120,
            last_played_epoch: None,
            cover_path: None,
            hero_path: None,
            logo_path: None,
            accent_rgb: [0x9D, 0x4E, 0xDD],
            profile: GameProfile {
                runtime: GameRuntime::ProtonCachyOs,
                graphics: GraphicsLayers {
                    dxvk_gplasync: true,
                    vkd3d_proton: true,
                    sync_backend: SyncBackend::Ntsync,
                    hdr_wayland: true,
                },
                enhancers: FrameEnhancers {
                    lsfg_vk: true,
                    dlssg_open: true,
                    optiscaler: true,
                },
                lottus_fps_overlay: true,
                online_safe_mode: online_safe,
                custom_args: "--skipStartScreen LD_PRELOAD=/tmp/bad.so".to_owned(),
            },
        }
    }

    #[test]
    fn offline_singleplayer_profile_generates_full_umu_launcher_env() {
        let game = sample_game(false);
        let plan = build_launch_plan(&game);

        assert_eq!(plan.program, "umu-run");
        assert!(!plan.online_safe_enforced);
        assert_eq!(plan.removed_env_keys, Vec::<String>::new());
        assert_eq!(plan.env_value("GAMEID"), Some("umu-1091500"));
        assert_eq!(plan.env_value("DXVK_ASYNC"), Some("1"));
        assert_eq!(plan.env_value("PROTON_ENABLE_NTSYNC"), Some("1"));
        assert_eq!(plan.env_value("PROTON_USE_NTSYNC"), Some("1"));
        assert_eq!(plan.env_value("PROTON_ENABLE_NVAPI"), Some("1"));
        assert_eq!(plan.env_value("ENABLE_HDR_WSI"), Some("1"));
        assert_eq!(plan.env_value("LSFG_PROCESS"), Some("cyberpunk-2077"));
        assert_eq!(plan.env_value("ENABLE_LSFG_VK"), Some("1"));
        assert_eq!(plan.env_value("DLSSG_OPEN"), Some("1"));
        assert_eq!(plan.env_value("OPTISCALER_ENABLE"), Some("1"));
        assert_eq!(plan.env_value("LOTTUS_FPS_OVERLAY"), Some("1"));
        assert!(plan.shell_preview().contains("umu-run"));
    }

    #[test]
    fn online_safe_mode_guarantees_all_invasive_injectors_and_parent_env_are_stripped() {
        let game = sample_game(true);
        let plan = build_launch_plan(&game);

        assert!(plan.online_safe_enforced);
        assert_eq!(plan.env_value("PROTON_EAC_RUNTIME"), Some("1"));
        assert_eq!(plan.env_value("PROTON_BATTLEYE_RUNTIME"), Some("1"));

        // Guaranteed absence of every invasive injector or unsafe override in plan env!
        for stripped in ONLINE_SAFE_STRIPPED_ENV_KEYS {
            assert_eq!(plan.env_value(stripped), None);
            assert!(plan.removed_env_keys.iter().any(|k| k == stripped));
        }

        // Unsafe custom arg LD_PRELOAD must be stripped while benign --skipStartScreen stays.
        assert!(plan.args.iter().any(|a| a == "--skipStartScreen"));
        assert!(!plan.args.iter().any(|a| a.contains("LD_PRELOAD")));
        assert!(plan.blocked_items.len() >= 4);

        // Prove nothing leaks from a poisoned parent environment map!
        let poisoned_parent = [
            ("PATH", "/usr/bin"),
            ("LD_PRELOAD", "/tmp/cheat_or_injector.so"),
            ("WINEDLLOVERRIDES", "dxgi=n,b"),
            ("DXVK_ASYNC", "1"),
            ("ENABLE_LSFG_VK", "1"),
            ("LSFG_PROCESS", "poisoned"),
            ("DLSSG_OPEN", "1"),
            ("OPTISCALER_ENABLE", "1"),
        ];
        let effective = resolve_effective_env(poisoned_parent, &plan);
        assert_eq!(effective.get("PATH").map(String::as_str), Some("/usr/bin"));
        for stripped in ONLINE_SAFE_STRIPPED_ENV_KEYS {
            assert!(
                !effective.contains_key(*stripped),
                "inherited env key {stripped} leaked under Modo Seguro Online"
            );
        }

        // Verify tokio::process::Command itself received explicit .env_remove(key) calls!
        let cmd = build_tokio_launch_command(&plan, None);
        let removed_in_cmd: Vec<&OsStr> = cmd
            .as_std()
            .get_envs()
            .filter_map(|(k, v)| v.is_none().then_some(k))
            .collect();
        for stripped in ONLINE_SAFE_STRIPPED_ENV_KEYS {
            assert!(
                removed_in_cmd.contains(&OsStr::new(stripped)),
                "tokio::process::Command missing explicit env_remove({stripped})"
            );
        }
    }

    #[test]
    fn launch_plan_with_detected_stack_resolves_proton_cachyos_and_falls_back_cleanly() {
        let mut stack = GamingStackReport {
            platform: "linux".to_owned(),
            is_windows_dev: false,
            umu_run_path: Some(PathBuf::from("/usr/bin/umu-run")),
            ntsync_available: true,
            proton_runtimes: vec![
                DetectedProtonRuntime {
                    name: "proton-cachyos-9.0-20260401".to_owned(),
                    kind: ProtonRuntimeKind::ProtonCachyOs,
                    path: PathBuf::from(
                        "/home/lotus/.local/share/Steam/compatibilitytools.d/proton-cachyos-9.0-20260401",
                    ),
                },
                DetectedProtonRuntime {
                    name: "GE-Proton9-27".to_owned(),
                    kind: ProtonRuntimeKind::GeProton,
                    path: PathBuf::from(
                        "/home/lotus/.local/share/Steam/compatibilitytools.d/GE-Proton9-27",
                    ),
                },
            ],
            components: Vec::new(),
        };

        let game = sample_game(false);
        let resolved = build_launch_plan_with_stack(&game, Some(&stack));
        assert_eq!(resolved.program, "/usr/bin/umu-run");
        assert_eq!(
            resolved.env_value("PROTONPATH"),
            Some("/home/lotus/.local/share/Steam/compatibilitytools.d/proton-cachyos-9.0-20260401")
        );

        // Remove Proton-CachyOS -> must cleanly fall back to installed GE-Proton with note.
        stack.proton_runtimes.remove(0);
        let fallback = build_launch_plan_with_stack(&game, Some(&stack));
        assert_eq!(
            fallback.env_value("PROTONPATH"),
            Some("/home/lotus/.local/share/Steam/compatibilitytools.d/GE-Proton9-27")
        );
        assert!(
            fallback
                .runtime_resolution_note
                .as_deref()
                .is_some_and(|n| n.contains("fallback"))
        );
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn linux_launcher_creates_wineprefix_spawns_and_reports_clear_missing_errors() {
        use std::os::unix::fs::PermissionsExt;
        use std::time::{SystemTime, UNIX_EPOCH};

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "lottus-linux-launcher-{}-{nanos}",
            std::process::id()
        ));
        let bin_dir = root.join("bin");
        let compat_dir = root.join("compat");
        let prefix_dir = root.join("prefixes/test-game");
        let game_exe = root.join("game/TestGame.exe");
        std::fs::create_dir_all(&bin_dir).expect("bin dir");
        std::fs::create_dir_all(compat_dir.join("proton-cachyos")).expect("compat dir");
        std::fs::create_dir_all(game_exe.parent().expect("game parent")).expect("game dir");
        std::fs::write(compat_dir.join("proton-cachyos/proton"), "#!/bin/sh\n").expect("proton");
        std::fs::write(&game_exe, "fake-exe").expect("exe");

        // 1. Missing umu-run returns clear diagnostic error.
        let missing_launcher = LinuxGameLauncher::with_probe_paths(GamingStackProbePaths {
            path_dirs: vec![bin_dir.clone()],
            umu_candidates: Vec::new(),
            compat_tool_dirs: vec![compat_dir.clone()],
            dev_ntsync_path: root.join("dev/ntsync"),
            layer_search_dirs: Vec::new(),
        });
        let mut game = sample_game(true);
        game.executable_path = game_exe;
        game.wine_prefix = Some(prefix_dir.clone());

        let err = missing_launcher
            .launch_async(&game, LaunchMode::NativeExecute)
            .await
            .expect_err("missing umu-run must fail cleanly");
        assert!(err.to_string().contains("umu-run"));

        // 2. Present executable umu-run script creates WINEPREFIX and spawns with PID.
        let fake_umu = bin_dir.join("umu-run");
        std::fs::write(&fake_umu, "#!/bin/sh\nexit 0\n").expect("write fake umu-run");
        std::fs::set_permissions(&fake_umu, std::fs::Permissions::from_mode(0o755))
            .expect("chmod +x");

        let report = missing_launcher
            .launch_async(&game, LaunchMode::NativeExecute)
            .await
            .expect("real linux spawn with fake umu-run must succeed");
        assert!(report.process_spawned);
        assert!(report.pid.is_some());
        assert!(prefix_dir.is_dir());

        let _ = std::fs::remove_dir_all(&root);
    }
}

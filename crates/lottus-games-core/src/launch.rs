//! Pure, deterministic `umu-launcher` command & environment planner + OS-isolated launcher.

#[cfg(target_os = "windows")]
use std::path::Path;

use crate::error::{GamesError, GamesResult};
use crate::model::{GameEntry, GameRuntime, SyncBackend};

/// Unsafe environment variable prefixes stripped automatically under **Modo Seguro Online**.
const UNSAFE_ONLINE_ENV_PREFIXES: &[&str] = &[
    "LD_PRELOAD=",
    "WINEDLLOVERRIDES=",
    "DXVK_ASYNC=",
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
    /// Whether **Modo Seguro Online** guardrails were enforced during planning.
    pub online_safe_enforced: bool,
    /// List of injectors or unsafe overrides blocked by **Modo Seguro Online**.
    pub blocked_items: Vec<String>,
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
    let profile = &game.profile;
    let safe_mode = profile.online_safe_mode;
    let mut env: Vec<(String, String)> = Vec::new();
    let mut blocked_items: Vec<String> = Vec::new();

    let is_proton = matches!(
        profile.runtime,
        GameRuntime::ProtonCachyOs | GameRuntime::GeProton
    );

    // 1. Runtime & umu-launcher identity
    if let Some(proton_path) = profile.runtime.proton_path_env() {
        env.push(("PROTONPATH".to_owned(), proton_path.to_owned()));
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

    // 2. Kernel sync & graphics translation layers
    if is_proton {
        match profile.graphics.sync_backend {
            SyncBackend::Ntsync => env.push(("PROTON_ENABLE_NTSYNC".to_owned(), "1".to_owned())),
            SyncBackend::Fsync => env.push(("PROTON_NO_ESYNC".to_owned(), "1".to_owned())),
            SyncBackend::Esync => env.push(("PROTON_NO_FSYNC".to_owned(), "1".to_owned())),
        }

        if profile.graphics.dxvk_gplasync {
            if safe_mode {
                blocked_items.push("DXVK_ASYNC (bloqueado em Modo Seguro Online)".to_owned());
            } else {
                env.push(("DXVK_ASYNC".to_owned(), "1".to_owned()));
            }
        }

        if profile.graphics.vkd3d_proton {
            env.push(("VKD3D_CONFIG".to_owned(), "dxr11".to_owned()));
        }
    }

    // 3. Wayland 4K HDR & Anti-Cheat runtimes
    if profile.graphics.hdr_wayland {
        env.push(("ENABLE_HDR_WSI".to_owned(), "1".to_owned()));
        env.push(("DXVK_HDR".to_owned(), "1".to_owned()));
        if is_proton {
            env.push(("PROTON_ENABLE_WAYLAND".to_owned(), "1".to_owned()));
        }
    }

    if safe_mode {
        if is_proton {
            env.push(("PROTON_EAC_RUNTIME".to_owned(), "1".to_owned()));
            env.push(("PROTON_BATTLEYE_RUNTIME".to_owned(), "1".to_owned()));
        }
        if profile.enhancers.lsfg_vk {
            blocked_items.push("lsfg-vk (Frame Generation)".to_owned());
        }
        if profile.enhancers.dlssg_open {
            blocked_items.push("dlssg-open".to_owned());
        }
        if profile.enhancers.optiscaler {
            blocked_items.push("OptiScaler".to_owned());
        }
    } else {
        if profile.enhancers.lsfg_vk {
            env.push(("LSFG_PROCESS".to_owned(), game.id.clone()));
            env.push(("ENABLE_LSFG_VK".to_owned(), "1".to_owned()));
        }
        if profile.enhancers.dlssg_open {
            env.push(("DLSSG_OPEN".to_owned(), "1".to_owned()));
        }
        if profile.enhancers.optiscaler {
            env.push(("OPTISCALER_ENABLE".to_owned(), "1".to_owned()));
        }
    }

    if profile.lottus_fps_overlay {
        env.push(("LOTTUS_FPS_OVERLAY".to_owned(), "1".to_owned()));
    }

    // 4. Program & sanitized custom CLI args
    let exe_str = game.executable_path.to_string_lossy().into_owned();
    let (program, mut args) = if is_proton {
        ("umu-run".to_owned(), vec![exe_str])
    } else {
        (exe_str, Vec::new())
    };

    for token in profile.custom_args.split_whitespace() {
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

    LaunchPlan {
        program,
        args,
        env,
        online_safe_enforced: safe_mode,
        blocked_items,
    }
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
    /// Actual OS execution (local `.exe` on Windows, or `umu-launcher` on Linux in Stage 4.3).
    NativeExecute,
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
    /// Structured log lines displayed inside the UI launch drawer.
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
        Box::new(LinuxGameLauncher)
    }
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
                    "ATIVO (anti-cheat protegido)"
                } else {
                    "Desativado"
                }
            ),
            format!("[Plano Linux umu-launcher] {}", plan.shell_preview()),
        ];

        for blocked in &plan.blocked_items {
            logs.push(format!("[Bloqueado] {blocked}"));
        }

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
                for arg in game.profile.custom_args.split_whitespace() {
                    cmd.arg(arg);
                }
                cmd.spawn().map_err(|err| GamesError::LaunchFailed {
                    path: game.executable_path.clone(),
                    message: err.to_string(),
                })?;

                logs.push(format!(
                    "[Windows Local] Processo iniciado diretamente: {}",
                    exe.display()
                ));
                Ok(LaunchReport {
                    mode,
                    plan,
                    process_spawned: true,
                    log_lines: logs,
                })
            }
        }
    }
}

/// Linux production launcher stub ready for real `umu-launcher` execution in Stage 4.3.
#[cfg(target_os = "linux")]
#[derive(Debug, Default)]
pub struct LinuxGameLauncher;

#[cfg(target_os = "linux")]
impl GameLauncherBackend for LinuxGameLauncher {
    fn backend_label(&self) -> &'static str {
        "Linux umu-launcher (Stub Etapa 4.3)"
    }

    fn launch(&self, game: &GameEntry, mode: LaunchMode) -> GamesResult<LaunchReport> {
        let plan = build_launch_plan(game);
        match mode {
            LaunchMode::SimulatedDryRun => {
                let preview = plan.shell_preview();
                Ok(LaunchReport {
                    mode,
                    plan,
                    process_spawned: false,
                    log_lines: vec![
                        format!("[Dry-Run Linux] {preview}"),
                        "[Info] Execução real via umu-launcher será ativada na Etapa 4.3."
                            .to_owned(),
                    ],
                })
            }
            LaunchMode::NativeExecute => Err(GamesError::NotImplemented {
                feature: "umu-launcher-linux-exec",
                planned_phase: "Stage 4.3",
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::model::{FrameEnhancers, GamePlatform, GameProfile, GraphicsLayers};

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
        assert_eq!(plan.env_value("GAMEID"), Some("umu-1091500"));
        assert_eq!(plan.env_value("DXVK_ASYNC"), Some("1"));
        assert_eq!(plan.env_value("PROTON_ENABLE_NTSYNC"), Some("1"));
        assert_eq!(plan.env_value("ENABLE_HDR_WSI"), Some("1"));
        assert_eq!(plan.env_value("LSFG_PROCESS"), Some("cyberpunk-2077"));
        assert_eq!(plan.env_value("DLSSG_OPEN"), Some("1"));
        assert_eq!(plan.env_value("OPTISCALER_ENABLE"), Some("1"));
        assert!(plan.shell_preview().contains("umu-run"));
    }

    #[test]
    fn online_safe_mode_guarantees_all_invasive_injectors_and_flags_are_blocked() {
        let game = sample_game(true);
        let plan = build_launch_plan(&game);

        assert!(plan.online_safe_enforced);
        assert_eq!(plan.env_value("PROTON_EAC_RUNTIME"), Some("1"));
        assert_eq!(plan.env_value("PROTON_BATTLEYE_RUNTIME"), Some("1"));

        // Guaranteed absence of every invasive injector or unsafe override!
        assert_eq!(plan.env_value("DXVK_ASYNC"), None);
        assert_eq!(plan.env_value("LSFG_PROCESS"), None);
        assert_eq!(plan.env_value("ENABLE_LSFG_VK"), None);
        assert_eq!(plan.env_value("DLSSG_OPEN"), None);
        assert_eq!(plan.env_value("OPTISCALER_ENABLE"), None);

        // Unsafe custom arg LD_PRELOAD must be stripped while benign --skipStartScreen stays.
        assert!(plan.args.iter().any(|a| a == "--skipStartScreen"));
        assert!(!plan.args.iter().any(|a| a.contains("LD_PRELOAD")));
        assert!(plan.blocked_items.len() >= 4);
    }
}

//! # `lottus-games-core`
//!
//! Unified SQLite game library, Linux Gaming Stack preflight diagnostics (`umu-run`,
//! `Proton-CachyOS`, `GE-Proton`, `NTSYNC`, `DXVK-gplasync`, `vkd3d-proton`, `lsfg-vk`,
//! `dlssg-open` / `OptiScaler`), **Modo Seguro Online** anti-cheat guardrails, real Linux
//! `umu-launcher` execution, and `SteamGridDB` API v2 client for **`LottusGame Center`**
//! (`#![forbid(unsafe_code)]`).

#![forbid(unsafe_code)]

pub mod db;
pub mod error;
pub mod launch;
pub mod model;
pub mod seed;
pub mod stack;
pub mod steamgriddb;

pub use db::GamesDatabase;
pub use error::{GamesError, GamesResult};
#[cfg(target_os = "linux")]
pub use launch::LinuxGameLauncher;
#[cfg(target_os = "windows")]
pub use launch::WindowsGameLauncher;
pub use launch::{
    GameLauncherBackend, LaunchMode, LaunchPlan, LaunchReport, ONLINE_SAFE_STRIPPED_ENV_KEYS,
    build_launch_plan, build_launch_plan_with_stack, build_tokio_launch_command,
    default_game_launcher, launch_game_async, resolve_effective_env,
};
pub use model::{
    FrameEnhancers, GameEntry, GamePlatform, GameProfile, GameRuntime, GraphicsLayers, SyncBackend,
};
pub use seed::demo_showcase_games;
pub use stack::{
    DetectedProtonRuntime, GamingStackProbePaths, GamingStackReport, ProtonRuntimeKind,
    StackComponentCheck, StackComponentStatus, probe_gaming_stack, probe_gaming_stack_windows_dev,
    probe_gaming_stack_with_paths,
};
pub use steamgriddb::{
    CachedGameArtwork, STEAMGRIDDB_API_BASE, SgdbArtworkAsset, SgdbGameMatch, SteamGridDbClient,
    artwork_cache_dir, encode_sgdb_term, parse_sgdb_assets_json, parse_sgdb_search_json,
};

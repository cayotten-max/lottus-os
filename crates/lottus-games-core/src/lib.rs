//! # `lottus-games-core`
//!
//! Unified SQLite game library, per-game `Proton-CachyOS` / `GE-Proton` / `DXVK-gplasync` /
//! `vkd3d-proton` / `lsfg-vk` / `dlssg-open` / `OptiScaler` profiles, **Modo Seguro Online**
//! anti-cheat guardrails, `umu-launcher` command planner, and `SteamGridDB` API v2 client for
//! **`LottusGame Center`** (`#![forbid(unsafe_code)]`).

#![forbid(unsafe_code)]

pub mod db;
pub mod error;
pub mod launch;
pub mod model;
pub mod seed;
pub mod steamgriddb;

pub use db::GamesDatabase;
pub use error::{GamesError, GamesResult};
pub use launch::{
    GameLauncherBackend, LaunchMode, LaunchPlan, LaunchReport, build_launch_plan,
    default_game_launcher,
};
pub use model::{
    FrameEnhancers, GameEntry, GamePlatform, GameProfile, GameRuntime, GraphicsLayers, SyncBackend,
};
pub use seed::demo_showcase_games;
pub use steamgriddb::{
    CachedGameArtwork, STEAMGRIDDB_API_BASE, SgdbArtworkAsset, SgdbGameMatch, SteamGridDbClient,
    artwork_cache_dir, encode_sgdb_term, parse_sgdb_assets_json, parse_sgdb_search_json,
};

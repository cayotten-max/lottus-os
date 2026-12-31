//! # `lottusd`
//!
//! System daemon for **`LottusOS` (*Obsidian Lotus*)** (`#![forbid(unsafe_code)]`).
//!
//! Exposes a versioned NDJSON local IPC service over Windows Named Pipes (`\\.\pipe\lottusd`)
//! and Linux Unix Sockets (`lottusd.sock`), orchestrating all native core engines:
//! - `lottus-core`: OS identity, paths, and platform contracts.
//! - `lottus-control-core`: real `NVML` RTX 3060 telemetry (with safe fallback) + `sysinfo`
//!   Intel Xeon/RAM metrics, dual-monitor 4K HDR profiles, and `sched_ext` / `BORE` control.
//! - `lottus-store-core`: local bundled SQLite catalog, installed list, and OS-isolated package ops.
//! - `lottus-games-core`: unified game library and deterministic `umu-launcher` planning with
//!   **Modo Seguro Online** enforcement.
//! - `lottus-fps-core`: overlay host status and `LOTTUS_FPS_OVERLAY` environment plan.

#![forbid(unsafe_code)]

mod handlers;

use std::sync::Arc;
use std::time::Instant;

use lottus_control_core::{
    AiExecutionProfile, BenchmarkHistoryStore, DisplayController, GpuUnlockController,
    SchedulerController, TelemetryCollector,
};
use lottus_core::{GamingProMode, active_platform_boxed};
use lottus_fps_core::{OverlayConfig, OverlayHostBackend, default_overlay_host};
use lottus_games_core::GamesDatabase;
use lottus_ipc::{IpcError, IpcListener, IpcResult, resolve_endpoint};
use lottus_store_core::StoreService;
use tokio::sync::{Mutex, watch};
use tokio::task::JoinHandle;

/// Runtime configuration for starting a [`RunningDaemon`] instance.
#[derive(Debug, Clone)]
pub struct DaemonConfig {
    /// Local Named Pipe (Windows) or Unix Socket (Linux) endpoint.
    pub endpoint: String,
    /// When `true`, runs `LottusStore` and `LottusGame Center` SQLite databases purely in `:memory:`.
    pub in_memory_db: bool,
    /// When `true`, forces simulated GPU/display/scheduler backends (for deterministic offline tests).
    pub simulated_hardware: bool,
}

impl DaemonConfig {
    /// Builds default daemon configuration using host `LottusPaths` and real `NVML` auto-detection.
    pub fn from_cli(endpoint_override: Option<&str>, in_memory_db: bool) -> Self {
        Self {
            endpoint: resolve_endpoint(endpoint_override),
            in_memory_db,
            simulated_hardware: false,
        }
    }

    /// Builds an isolated, deterministic in-memory daemon config for automated tests.
    pub fn for_test(endpoint: impl Into<String>) -> Self {
        Self {
            endpoint: endpoint.into(),
            in_memory_db: true,
            simulated_hardware: true,
        }
    }
}

/// Shared runtime state held by `lottusd` across concurrent IPC connections.
pub(crate) struct DaemonState {
    pub endpoint: String,
    pub in_memory_db: bool,
    pub started_at: Instant,
    pub platform_backend: String,
    pub simulated_hardware: bool,
    pub telemetry: TelemetryCollector,
    pub displays: Mutex<DisplayController>,
    pub scheduler: Mutex<SchedulerController>,
    pub gaming_pro_mode: Mutex<GamingProMode>,
    pub gpu_unlock: Mutex<GpuUnlockController>,
    pub ai_profile: Mutex<AiExecutionProfile>,
    pub bench_store: Mutex<BenchmarkHistoryStore>,
    pub store: StoreService,
    pub games: GamesDatabase,
    pub fps_config: OverlayConfig,
    pub fps_host: Box<dyn OverlayHostBackend>,
}

impl DaemonState {
    fn initialize(config: &DaemonConfig) -> IpcResult<Self> {
        let platform_backend = active_platform_boxed().map_or_else(
            |_| format!("{}-fallback", std::env::consts::OS),
            |ctx| format!("{:?}", ctx.platform_kind()),
        );

        let telemetry = if config.simulated_hardware {
            TelemetryCollector::simulated("lottusd test mode")
        } else {
            TelemetryCollector::detect()
        };

        let displays = if config.simulated_hardware {
            DisplayController::simulated()
        } else {
            DisplayController::new()
        };

        let scheduler = if config.simulated_hardware {
            SchedulerController::simulated()
        } else {
            SchedulerController::new()
        };

        let gpu_unlock = if config.simulated_hardware {
            GpuUnlockController::simulated()
        } else {
            GpuUnlockController::new()
        };

        let bench_store = if config.in_memory_db {
            BenchmarkHistoryStore::in_memory()
        } else {
            BenchmarkHistoryStore::default_disk()
        };

        let store = if config.in_memory_db {
            StoreService::open_in_memory_offline()
        } else {
            StoreService::open_default()
        }
        .map_err(|err| IpcError::Remote {
            code: "store_init".to_owned(),
            message: err.to_string(),
        })?;

        let games = if config.in_memory_db {
            GamesDatabase::open_in_memory(true)
        } else {
            GamesDatabase::open_default()
        }
        .map_err(|err| IpcError::Remote {
            code: "games_init".to_owned(),
            message: err.to_string(),
        })?;

        let fps_config = OverlayConfig::default();
        let fps_host = default_overlay_host();
        let _ = fps_host.apply_config(&fps_config);

        Ok(Self {
            endpoint: config.endpoint.clone(),
            in_memory_db: config.in_memory_db,
            started_at: Instant::now(),
            platform_backend,
            simulated_hardware: config.simulated_hardware,
            telemetry,
            displays: Mutex::new(displays),
            scheduler: Mutex::new(scheduler),
            gaming_pro_mode: Mutex::new(GamingProMode::Auto),
            gpu_unlock: Mutex::new(gpu_unlock),
            ai_profile: Mutex::new(AiExecutionProfile::Balanced),
            bench_store: Mutex::new(bench_store),
            store,
            games,
            fps_config,
            fps_host,
        })
    }

    pub fn uptime_secs(&self) -> u64 {
        self.started_at.elapsed().as_secs()
    }
}

/// Active `lottusd` server instance bound immediately to its local IPC endpoint.
pub struct RunningDaemon {
    endpoint: String,
    shutdown_tx: watch::Sender<bool>,
    server_task: JoinHandle<IpcResult<()>>,
}

impl RunningDaemon {
    /// Returns the bound Named Pipe / Unix Socket path.
    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    /// Triggers graceful shutdown asynchronously (equivalent to `Ctrl+C` or `lottus daemon stop`).
    pub fn request_shutdown(&self) {
        let _ = self.shutdown_tx.send(true);
    }

    /// Subscribes to daemon shutdown notifications.
    pub fn subscribe_shutdown(&self) -> watch::Receiver<bool> {
        self.shutdown_tx.subscribe()
    }

    /// Awaits clean completion of the IPC accept loop and socket cleanup.
    pub async fn wait(self) -> IpcResult<()> {
        self.server_task
            .await
            .map_err(|err| IpcError::Protocol(format!("daemon task join failed: {err}")))?
    }
}

/// Binds the IPC listener synchronously and spawns the `lottusd` request loop.
///
/// Once this returns `Ok`, the Named Pipe or Unix Socket is guaranteed to be listening immediately.
pub fn start_daemon(config: &DaemonConfig) -> IpcResult<RunningDaemon> {
    let state = Arc::new(DaemonState::initialize(config)?);
    let listener = IpcListener::bind(&config.endpoint)?;
    let endpoint = listener.endpoint().to_owned();
    let (shutdown_tx, shutdown_rx) = watch::channel(false);

    let handler_state = Arc::clone(&state);
    let handler = Arc::new(move |request| {
        let st = Arc::clone(&handler_state);
        async move { handlers::dispatch(st, request).await }
    });

    let tx_for_server = shutdown_tx.clone();
    if !config.in_memory_db {
        let store_sync = state.store.clone();
        tokio::spawn(async move {
            let _ = store_sync.sync_installed_from_system_async().await;
        });
    }
    let server_task = tokio::spawn(listener.serve(handler, tx_for_server, shutdown_rx));

    Ok(RunningDaemon {
        endpoint,
        shutdown_tx,
        server_task,
    })
}

//! # `lottus-ipc`
//!
//! Versioned NDJSON local IPC protocol and 100% safe async client/server transport for
//! **`LottusOS`** (`lottusd` ↔ `lottus` CLI & native apps, `#![forbid(unsafe_code)]`).
//!
//! - Uses `LottusPaths::ipc_endpoint` (`\\.\pipe\lottusd` on Windows, `<runtime>/lottusd.sock`
//!   on Linux) with `--endpoint` override support for dev sandboxes and isolated tests.
//! - Windows transport: `tokio::net::windows::named_pipe::{ServerOptions, ClientOptions}`
//!   supporting concurrent clients and clean reconnection.
//! - Linux transport: `tokio::net::{UnixListener, UnixStream}` with automatic parent directory
//!   creation and orphan socket cleanup.

#![forbid(unsafe_code)]

pub mod endpoint;
pub mod error;
pub mod protocol;
pub mod transport;

pub use endpoint::{default_ipc_endpoint, resolve_endpoint, unique_test_endpoint};
pub use error::{IpcError, IpcResult};
pub use protocol::{
    AiAbComparisonSnapshot, AiBenchEntrySnapshot, AiBenchSnapshot, AiHistorySnapshot,
    AiRuntimeSnapshot, AiStatusSnapshot, AiVramBudgetSnapshot, AiVramModelTierSnapshot,
    DaemonStatus, DisplayProfileArg, DisplaySnapshot, FpsOverlaySnapshot, GameLaunchPlanSnapshot,
    GameLaunchResultSnapshot, GameStackComponentSnapshot, GameStackSnapshot, GameSummary,
    GamingModeArg, GpuSnapshot, IPC_PROTOCOL_VERSION, IpcErrorPayload, IpcRequest,
    IpcRequestEnvelope, IpcResponse, IpcResponseEnvelope, KernelSnapshot, MAX_NDJSON_LINE_BYTES,
    PackageActionReport, PackageSummary, ProtonRuntimeSnapshot, SchedulerChoiceArg,
    SchedulerSnapshot, ShellStatusSnapshot, decode_ndjson_line, encode_ndjson_line,
};
pub use transport::{DEFAULT_CLIENT_TIMEOUT, IpcClient, IpcListener};

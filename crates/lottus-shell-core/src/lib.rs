//! # `lottus-shell-core`
//!
//! Testable core engine for **`lottus-shell`** (`#![forbid(unsafe_code)]`), the 165Hz Big Sur
//! Purple desktop shell of **`LottusOS` (*Obsidian Lotus*)**:
//!
//! - [`dock`]: 165Hz spring-physics magnetic Dock magnification, pinned native app catalog,
//!   running dots, notification badges, and local binary launcher.
//! - [`workspace`]: Independent 2-monitor & workspace management (`4K HDR10 165Hz` + secondary
//!   output) synchronized with `lottus-core` / `lottus-control-core`.
//! - [`launcher`]: Instant Spotlight search engine with relevance scoring and pure-Rust XDG
//!   `.desktop` file parser.
//! - [`panel`]: Top Bar, `MPRIS2` mini media controls, compact GPU/CPU/RAM telemetry pill, and
//!   Quick Settings state.
//! - [`wayland_session`]: Deterministic `Wayland` NVIDIA + 4K HDR session environment generator
//!   and host compositor detector (`niri` / `cosmic-comp` / fallback).

#![forbid(unsafe_code)]

pub mod dock;
pub mod launcher;
pub mod panel;
pub mod wayland_session;
pub mod workspace;

pub use dock::{
    DockAppEntry, DockLaunchOutcome, DockMagnificationCurve, MagneticDockState, activate_dock_app,
    default_binary_search_dirs, resolve_binary_in_dirs,
};
pub use launcher::{
    DesktopEntry, SpotlightEngine, SpotlightResult, SpotlightResultKind, SystemQuickAction,
    parse_desktop_entry, scan_desktop_entries_in_dirs, scan_host_desktop_entries,
};
pub use panel::{MediaQuickState, ShellOverlay, TelemetryPill, TopBarState};
pub use wayland_session::{
    CompositorBackend, WaylandSessionPlan, WaylandSessionStatus, build_wayland_session_plan,
    probe_host_wayland_session, probe_wayland_session_with_inputs,
};
pub use workspace::{
    DesktopWorkspace, MonitorViewMode, MonitorWorkspaceState, MultiMonitorManager, VirtualWindow,
};

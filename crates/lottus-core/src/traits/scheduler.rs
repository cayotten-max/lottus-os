//! CPU scheduler backend trait isolating Windows dev mocks and Linux `sched_ext`.

use serde::{Deserialize, Serialize};

use crate::error::CoreResult;

/// Identifies which scheduler engine backs a [`SchedulerBackend`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SchedulerBackendKind {
    /// Stateful mock backend for Windows UI and daemon development.
    MockWindows,
    /// Linux `sched_ext` BPF scheduler controller.
    SchedExt,
}

/// High-level CPU scheduling profile exposed by `Lottus Control` and `lottusd`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SchedulerProfile {
    /// Balanced desktop responsiveness and multi-core throughput.
    Balanced,
    /// Minimum frame pacing jitter for 165Hz gaming workloads.
    GamingLowLatency,
    /// High multi-core throughput tuned for Intel Xeon local AI workloads.
    AiThroughput,
    /// Conservative power and thermal envelope.
    PowerSave,
}

/// Current state of the active CPU scheduler.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchedulerStatus {
    /// Active scheduler name (e.g., `scx_lavd`, `scx_bpfland`, `windows-mock`).
    pub active_scheduler: String,
    /// Currently selected `LottusOS` scheduling profile.
    pub profile: SchedulerProfile,
    /// Indicates whether a Linux `sched_ext` scheduler is loaded in the kernel.
    pub sched_ext_active: bool,
}

/// OS-isolated CPU scheduler management contract.
pub trait SchedulerBackend: Send + Sync {
    /// Returns the underlying scheduler backend kind.
    fn backend_kind(&self) -> SchedulerBackendKind;

    /// Reads the active scheduler status and profile.
    fn status(&self) -> CoreResult<SchedulerStatus>;

    /// Switches the active CPU scheduling profile.
    fn set_profile(&self, profile: SchedulerProfile) -> CoreResult<()>;

    /// Switches the active scheduler engine (`scx_lavd`, `scx_rusty`, `BORE`, etc.).
    fn set_active_scheduler(&self, scheduler: &str) -> CoreResult<()>;
}

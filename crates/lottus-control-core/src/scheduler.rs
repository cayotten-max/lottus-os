//! `sched_ext` & `BORE` CPU scheduler controller integrated with `lottus_core::SchedulerBackend`.

use std::sync::RwLock;

use lottus_core::{
    CoreResult, PlatformContext, PlatformError, SchedulerBackend, SchedulerBackendKind,
    SchedulerProfile, SchedulerStatus, active_platform_boxed,
};
use serde::{Deserialize, Serialize};

use crate::error::ControlResult;

/// Selectable Linux kernel CPU schedulers managed by **`Lottus Control`** / `lottusd`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum SchedulerEngine {
    /// Latency-criticality Aware Virtual Deadline (`sched_ext`) — ideal for 165Hz gaming & desktop.
    #[default]
    ScxLavd,
    /// Multi-domain load-balancing BPF scheduler (`sched_ext`) — strong on multi-core Intel Xeon.
    ScxRusty,
    /// Burst-Oriented Response Enhancer (`BORE`) kernel scheduler built into `linux-lottus`.
    Bore,
}

impl SchedulerEngine {
    /// Ordered scheduler engines presented in `Lottus Control`.
    pub const ALL: [Self; 3] = [Self::ScxLavd, Self::ScxRusty, Self::Bore];

    /// Canonical identifier passed to `SchedulerBackend::set_active_scheduler` and `lottusd`.
    pub const fn id(self) -> &'static str {
        match self {
            Self::ScxLavd => "scx_lavd",
            Self::ScxRusty => "scx_rusty",
            Self::Bore => "BORE",
        }
    }

    /// Parses a backend scheduler string into [`SchedulerEngine`].
    pub fn from_id(id: &str) -> Self {
        match id.trim().to_ascii_lowercase().as_str() {
            "scx_rusty" | "rusty" => Self::ScxRusty,
            "bore" => Self::Bore,
            _ => Self::ScxLavd,
        }
    }

    /// Concise Portuguese summary of the scheduler's target workload.
    pub const fn summary(self) -> &'static str {
        match self {
            Self::ScxLavd => "Latência ultrabaixa para 165Hz e jogos competitivos (sched_ext).",
            Self::ScxRusty => "Escalabilidade multi-core para Intel Xeon e IA local (sched_ext).",
            Self::Bore => "Escalonador BORE nativo no kernel para responsividade constante.",
        }
    }
}

/// Ordered [`SchedulerProfile`] options with Portuguese labels for UI rendering.
pub const ALL_SCHEDULER_PROFILES: [SchedulerProfile; 4] = [
    SchedulerProfile::Balanced,
    SchedulerProfile::GamingLowLatency,
    SchedulerProfile::AiThroughput,
    SchedulerProfile::PowerSave,
];

/// Returns a concise Portuguese display label for a [`SchedulerProfile`].
pub const fn profile_label(profile: SchedulerProfile) -> &'static str {
    match profile {
        SchedulerProfile::Balanced => "Equilibrado",
        SchedulerProfile::GamingLowLatency => "Gaming 165Hz",
        SchedulerProfile::AiThroughput => "IA / Xeon Throughput",
        SchedulerProfile::PowerSave => "Economia",
    }
}

/// Stateful controller coordinating `SchedulerEngine` and `SchedulerProfile` via `lottus-core`.
pub struct SchedulerController {
    platform: Option<Box<dyn PlatformContext>>,
    fallback: FallbackScheduler,
    using_platform_backend: bool,
}

impl Default for SchedulerController {
    fn default() -> Self {
        Self::new()
    }
}

impl SchedulerController {
    /// Initializes backed by `lottus_core::active_platform_boxed()` when implemented,
    /// falling back safely to an in-memory stateful controller until Stage 4.2 `lottusd`.
    pub fn new() -> Self {
        let platform = active_platform_boxed().ok();
        let using_platform_backend = platform
            .as_ref()
            .is_some_and(|ctx| ctx.scheduler().status().is_ok());

        Self {
            platform,
            fallback: FallbackScheduler::default(),
            using_platform_backend,
        }
    }

    /// Creates an isolated deterministic scheduler controller for automated unit tests.
    pub fn simulated() -> Self {
        Self {
            platform: None,
            fallback: FallbackScheduler::default(),
            using_platform_backend: false,
        }
    }

    fn backend(&self) -> &dyn SchedulerBackend {
        if self.using_platform_backend
            && let Some(ctx) = self.platform.as_deref()
        {
            return ctx.scheduler();
        }
        &self.fallback
    }

    /// Returns the active [`SchedulerBackendKind`].
    pub fn backend_kind(&self) -> SchedulerBackendKind {
        self.backend().backend_kind()
    }

    /// Returns `true` when operating in Windows/pre-`lottusd` simulated mode.
    pub fn is_simulated(&self) -> bool {
        !matches!(self.backend_kind(), SchedulerBackendKind::SchedExt)
            || !self.using_platform_backend
    }

    /// Reads the current [`SchedulerStatus`].
    pub fn status(&self) -> ControlResult<SchedulerStatus> {
        Ok(self.backend().status()?)
    }

    /// Returns the currently selected [`SchedulerEngine`].
    pub fn active_engine(&self) -> SchedulerEngine {
        self.status().map_or(SchedulerEngine::ScxLavd, |s| {
            SchedulerEngine::from_id(&s.active_scheduler)
        })
    }

    /// Switches the active scheduler engine (`scx_lavd`, `scx_rusty`, `BORE`).
    pub fn select_engine(&mut self, engine: SchedulerEngine) -> ControlResult<SchedulerStatus> {
        self.backend().set_active_scheduler(engine.id())?;
        self.status()
    }

    /// Switches the active [`SchedulerProfile`].
    pub fn select_profile(&mut self, profile: SchedulerProfile) -> ControlResult<SchedulerStatus> {
        self.backend().set_profile(profile)?;
        self.status()
    }
}

#[derive(Debug)]
struct FallbackScheduler {
    active_scheduler: RwLock<String>,
    profile: RwLock<SchedulerProfile>,
}

impl Default for FallbackScheduler {
    fn default() -> Self {
        Self {
            active_scheduler: RwLock::new(SchedulerEngine::ScxLavd.id().to_owned()),
            profile: RwLock::new(SchedulerProfile::Balanced),
        }
    }
}

impl SchedulerBackend for FallbackScheduler {
    fn backend_kind(&self) -> SchedulerBackendKind {
        SchedulerBackendKind::MockWindows
    }

    fn status(&self) -> CoreResult<SchedulerStatus> {
        let active_scheduler = self
            .active_scheduler
            .read()
            .map_err(|_| PlatformError::Backend {
                backend: "fallback-scheduler",
                message: "scheduler lock poisoned".to_owned(),
            })?
            .clone();
        let profile = *self.profile.read().map_err(|_| PlatformError::Backend {
            backend: "fallback-scheduler",
            message: "scheduler lock poisoned".to_owned(),
        })?;
        Ok(SchedulerStatus {
            active_scheduler,
            profile,
            sched_ext_active: false,
        })
    }

    fn set_profile(&self, profile: SchedulerProfile) -> CoreResult<()> {
        let mut guard = self.profile.write().map_err(|_| PlatformError::Backend {
            backend: "fallback-scheduler",
            message: "scheduler lock poisoned".to_owned(),
        })?;
        *guard = profile;
        Ok(())
    }

    fn set_active_scheduler(&self, scheduler: &str) -> CoreResult<()> {
        let mut guard = self
            .active_scheduler
            .write()
            .map_err(|_| PlatformError::Backend {
                backend: "fallback-scheduler",
                message: "scheduler lock poisoned".to_owned(),
            })?;
        scheduler.clone_into(&mut guard);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scheduler_controller_switches_engines_and_profiles_cleanly() {
        let mut ctrl = SchedulerController::simulated();
        assert_eq!(ctrl.active_engine(), SchedulerEngine::ScxLavd);
        assert_eq!(
            ctrl.status().expect("status").profile,
            SchedulerProfile::Balanced
        );

        let st = ctrl
            .select_engine(SchedulerEngine::ScxRusty)
            .expect("select scx_rusty");
        assert_eq!(st.active_scheduler, "scx_rusty");
        assert_eq!(ctrl.active_engine(), SchedulerEngine::ScxRusty);

        let st2 = ctrl
            .select_engine(SchedulerEngine::Bore)
            .expect("select BORE");
        assert_eq!(st2.active_scheduler, "BORE");

        let st3 = ctrl
            .select_profile(SchedulerProfile::AiThroughput)
            .expect("select AI throughput");
        assert_eq!(st3.profile, SchedulerProfile::AiThroughput);
    }
}

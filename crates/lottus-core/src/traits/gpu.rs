//! GPU telemetry backend trait for NVIDIA monitoring with clean fallback for AMD/Intel.
//!
//! Custom kernel driver patches are kept strictly outside the `LottusOS` base distribution
//! for update stability across kernel and NVIDIA releases.

use serde::{Deserialize, Serialize};

use crate::error::CoreResult;

/// Identifies which GPU telemetry provider backs a [`GpuBackend`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GpuBackendKind {
    /// Deterministic development mock used before `nvml-wrapper` integration (Stage 2.4).
    NvmlMock,
    /// Real NVIDIA Management Library (`NVML`) backend.
    Nvml,
}

/// Snapshot of real-time GPU telemetry metrics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GpuTelemetry {
    /// Adapter marketing name (e.g., `NVIDIA GeForce RTX 3060`).
    pub name: String,
    /// Core temperature in degrees Celsius.
    pub temperature_celsius: u32,
    /// Core compute/graphics utilization percentage (`0..=100`).
    pub utilization_percent: u32,
    /// Currently allocated VRAM in MiB.
    pub vram_used_mib: u64,
    /// Total installed VRAM in MiB.
    pub vram_total_mib: u64,
    /// Current graphics core clock in MHz.
    pub graphics_clock_mhz: u32,
    /// Current memory clock in MHz.
    pub memory_clock_mhz: u32,
    /// Instantaneous board power draw in milliwatts (`None` if sensor unsupported).
    pub power_draw_mw: Option<u32>,
    /// Cooling fan speed percentage (`0..=100`, `None` if unavailable/passive).
    pub fan_speed_percent: Option<u32>,
}

impl GpuTelemetry {
    /// Returns board power draw in Watts, when reported by hardware telemetry.
    pub fn power_draw_watts(&self) -> Option<f32> {
        #[allow(clippy::cast_precision_loss)]
        self.power_draw_mw.map(|mw| (mw as f32) / 1_000.0)
    }

    /// Computes integer VRAM utilization percentage (`0..=100`) without floating-point loss.
    pub fn vram_usage_percent(&self) -> u32 {
        if self.vram_total_mib == 0 {
            return 0;
        }

        let percent = self
            .vram_used_mib
            .saturating_mul(100)
            .checked_div(self.vram_total_mib)
            .unwrap_or(0)
            .min(100);

        u32::try_from(percent).unwrap_or(100)
    }
}

/// OS-isolated GPU telemetry contract consumed by `Lottus Control` and `LottusFPS`.
pub trait GpuBackend: Send + Sync {
    /// Returns the underlying GPU telemetry provider kind.
    fn backend_kind(&self) -> GpuBackendKind;

    /// Reads an instantaneous snapshot of GPU telemetry.
    fn read_telemetry(&self) -> CoreResult<GpuTelemetry>;
}

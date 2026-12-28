//! Zero-duplication hardware telemetry bridge reusing `lottus-control-core` (`NVML` + `sysinfo`).

pub use lottus_control_core::{GpuTelemetrySource, TelemetryCollector, TelemetrySample};

use crate::error::FpsResult;

/// Lightweight async telemetry bridge for `LottusFPS`, delegating directly to
/// [`TelemetryCollector`] in `lottus-control-core` (real RTX 3060 `NVML` with automatic
/// safe fallback + real `sysinfo` Intel Xeon/RAM metrics off the UI thread).
#[derive(Clone)]
pub struct FpsTelemetryBridge {
    collector: TelemetryCollector,
}

impl FpsTelemetryBridge {
    /// Auto-detects live NVIDIA `NVML` with panic-free fallback to simulated RTX 3060 + real `sysinfo`.
    pub fn detect() -> Self {
        Self {
            collector: TelemetryCollector::detect(),
        }
    }

    /// Creates a deterministic simulated GPU bridge for offline tests and headless CI.
    pub fn simulated(reason: impl Into<String>) -> Self {
        Self {
            collector: TelemetryCollector::simulated(reason),
        }
    }

    /// Collects one combined GPU + CPU/RAM snapshot asynchronously off the 165Hz UI thread.
    pub async fn sample_async(&self) -> FpsResult<TelemetrySample> {
        Ok(self.collector.sample_async().await?)
    }

    /// Collects one combined GPU + CPU/RAM snapshot synchronously.
    pub fn sample_sync(&self) -> FpsResult<TelemetrySample> {
        Ok(self.collector.sample_sync()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn telemetry_bridge_reuses_control_core_safely_without_physical_gpu() {
        let bridge = FpsTelemetryBridge::simulated("LottusFPS offline unit test");
        let sample = bridge
            .sample_async()
            .await
            .expect("simulated async sample must succeed");

        assert_eq!(sample.gpu_source.badge_label(), "Modo Simulado");
        assert_eq!(sample.gpu.vram_total_mib, 12_288);
        assert!(sample.system.logical_cores >= 1);
        assert!(sample.system.ram_total_mib > 0);
    }
}

//! Real NVIDIA `NVML` (`RTX 3060`) telemetry backend with safe automatic fallback to [`MockGpuBackend`].

use std::sync::atomic::{AtomicU64, Ordering};

use lottus_core::{CoreResult, GpuBackend, GpuBackendKind, GpuTelemetry, PlatformError};
use nvml_wrapper::Nvml;
use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};

/// Indicates whether live GPU metrics come from hardware `NVML` or the deterministic CI/dev fallback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GpuTelemetrySource {
    /// Physical NVIDIA GPU read directly via `nvml.dll` / `libnvidia-ml.so`.
    NvmlReal,
    /// Graceful automatic fallback when `NVML` or an NVIDIA GPU is absent.
    SimulatedFallback {
        /// Diagnostic reason why real `NVML` could not be initialized.
        reason: String,
    },
}

impl GpuTelemetrySource {
    /// Returns the concise UI status badge text (`"NVML Real"` vs `"Modo Simulado"`).
    pub const fn badge_label(&self) -> &'static str {
        match self {
            Self::NvmlReal => "NVML Real",
            Self::SimulatedFallback { .. } => "Modo Simulado",
        }
    }

    /// Returns `true` when reading live hardware telemetry via `NVML`.
    pub const fn is_real_nvml(&self) -> bool {
        matches!(self, Self::NvmlReal)
    }
}

/// Deterministic simulated `RTX 3060 12GB` [`GpuBackend`] used whenever `NVML` is unavailable
/// (for example in cloud CI or non-NVIDIA hosts).
#[derive(Debug, Default)]
pub struct MockGpuBackend {
    tick: AtomicU64,
}

impl MockGpuBackend {
    /// Creates a new deterministic simulated `RTX 3060` backend.
    pub const fn new() -> Self {
        Self {
            tick: AtomicU64::new(0),
        }
    }
}

impl GpuBackend for MockGpuBackend {
    fn backend_kind(&self) -> GpuBackendKind {
        GpuBackendKind::NvmlMock
    }

    fn read_telemetry(&self) -> CoreResult<GpuTelemetry> {
        let step = self.tick.fetch_add(1, Ordering::Relaxed);
        let wave = (step % 12) as u32;
        let pulse = if wave <= 6 { wave } else { 12 - wave };

        Ok(GpuTelemetry {
            name: "NVIDIA GeForce RTX 3060 12GB (Simulado)".to_owned(),
            temperature_celsius: 44 + pulse * 2,
            utilization_percent: 16 + pulse * 7,
            vram_used_mib: 1_920 + u64::from(pulse) * 240,
            vram_total_mib: 12_288,
            graphics_clock_mhz: 1_740 + pulse * 24,
            memory_clock_mhz: 7_500,
            power_draw_mw: Some(46_000 + pulse * 11_500),
            fan_speed_percent: Some(32 + pulse * 4),
        })
    }
}

/// Real NVIDIA Management Library (`NVML`) telemetry provider reading GPU 0 safely.
pub struct NvmlGpuBackend {
    nvml: Nvml,
    device_index: u32,
}

impl NvmlGpuBackend {
    /// Attempts to initialize `NVML` dynamically and confirm at least one NVIDIA GPU exists.
    pub fn try_init() -> Result<Self, String> {
        let nvml = Nvml::init().map_err(|err| err.to_string())?;
        let count = nvml.device_count().map_err(|err| err.to_string())?;
        if count == 0 {
            return Err("no physical NVIDIA GPU reported by NVML".to_owned());
        }
        // Validate device 0 is accessible before declaring real NVML active.
        let _ = nvml.device_by_index(0).map_err(|err| err.to_string())?;
        Ok(Self {
            nvml,
            device_index: 0,
        })
    }
}

impl GpuBackend for NvmlGpuBackend {
    fn backend_kind(&self) -> GpuBackendKind {
        GpuBackendKind::Nvml
    }

    fn read_telemetry(&self) -> CoreResult<GpuTelemetry> {
        let device = self
            .nvml
            .device_by_index(self.device_index)
            .map_err(|err| PlatformError::Backend {
                backend: "nvml",
                message: err.to_string(),
            })?;

        let name = device
            .name()
            .unwrap_or_else(|_| "NVIDIA GPU (NVML)".to_owned());
        let temperature_celsius = device.temperature(TemperatureSensor::Gpu).unwrap_or(0);
        let utilization_percent = device.utilization_rates().map_or(0, |u| u.gpu.min(100));
        let (vram_used_mib, vram_total_mib) = device.memory_info().map_or((0, 0), |mem| {
            (mem.used / (1024 * 1024), mem.total / (1024 * 1024))
        });
        let graphics_clock_mhz = device.clock_info(Clock::Graphics).unwrap_or(0);
        let memory_clock_mhz = device.clock_info(Clock::Memory).unwrap_or(0);
        let power_draw_mw = device.power_usage().ok();
        let fan_speed_percent = device.fan_speed(0).ok().map(|pct| pct.min(100));

        Ok(GpuTelemetry {
            name,
            temperature_celsius,
            utilization_percent,
            vram_used_mib,
            vram_total_mib,
            graphics_clock_mhz,
            memory_clock_mhz,
            power_draw_mw,
            fan_speed_percent,
        })
    }
}

/// Auto-detecting [`GpuBackend`] that prefers live [`NvmlGpuBackend`] and safely falls back
/// to [`MockGpuBackend`] without ever panicking when `NVML` is missing.
pub struct AutoGpuBackend {
    backend: Box<dyn GpuBackend>,
    source: GpuTelemetrySource,
}

impl AutoGpuBackend {
    /// Attempts live `NVML` initialization and falls back cleanly to [`MockGpuBackend`] on error.
    pub fn detect() -> Self {
        match NvmlGpuBackend::try_init() {
            Ok(real) => Self {
                backend: Box::new(real),
                source: GpuTelemetrySource::NvmlReal,
            },
            Err(reason) => Self::simulated(reason),
        }
    }

    /// Constructs an explicitly simulated fallback backend (used by deterministic tests and CI).
    pub fn simulated(reason: impl Into<String>) -> Self {
        Self {
            backend: Box::new(MockGpuBackend::new()),
            source: GpuTelemetrySource::SimulatedFallback {
                reason: reason.into(),
            },
        }
    }

    /// Returns whether telemetry comes from live `NVML` or the simulated fallback.
    pub const fn source(&self) -> &GpuTelemetrySource {
        &self.source
    }
}

impl GpuBackend for AutoGpuBackend {
    fn backend_kind(&self) -> GpuBackendKind {
        self.backend.backend_kind()
    }

    fn read_telemetry(&self) -> CoreResult<GpuTelemetry> {
        self.backend.read_telemetry()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simulated_fallback_never_panics_and_reports_rtx_3060_metrics() {
        let gpu = AutoGpuBackend::simulated("NVML library absent in headless CI");
        assert_eq!(gpu.backend_kind(), GpuBackendKind::NvmlMock);
        assert!(!gpu.source().is_real_nvml());
        assert_eq!(gpu.source().badge_label(), "Modo Simulado");

        let first = gpu.read_telemetry().expect("mock telemetry must succeed");
        let second = gpu.read_telemetry().expect("second read must succeed");

        assert_eq!(first.vram_total_mib, 12_288);
        assert!(first.power_draw_watts().is_some_and(|w| w > 30.0));
        assert!(first.fan_speed_percent.is_some());
        assert_ne!(first.utilization_percent, second.utilization_percent);
    }

    #[test]
    fn auto_detect_never_panics_on_any_machine() {
        let gpu = AutoGpuBackend::detect();
        let snap = gpu
            .read_telemetry()
            .expect("auto-detected GPU backend must always read telemetry");
        assert_ne!(snap.name, "");
        assert!(snap.vram_total_mib > 0);
    }
}

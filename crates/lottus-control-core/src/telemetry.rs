//! Asynchronous telemetry collector and bounded circular history ring buffer for live charts.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use lottus_core::{GpuBackend, GpuTelemetry};

use crate::error::{ControlError, ControlResult};
use crate::gpu::{AutoGpuBackend, GpuTelemetrySource};
use crate::system::{CpuMemoryTelemetry, SystemProbe};

/// Default history length (`60` samples = 1 minute at 1 Hz polling).
pub const DEFAULT_HISTORY_CAPACITY: usize = 60;

/// Combined hardware snapshot returned by [`TelemetryCollector`] on every poll cycle.
#[derive(Debug, Clone)]
pub struct TelemetrySample {
    /// Live or simulated NVIDIA GPU metrics.
    pub gpu: GpuTelemetry,
    /// Indicates whether GPU data came from live `NVML` or fallback simulation.
    pub gpu_source: GpuTelemetrySource,
    /// Real host CPU and RAM metrics from `sysinfo`.
    pub system: CpuMemoryTelemetry,
    /// Monotonic sample counter.
    pub sample_seq: u64,
}

/// Bounded circular buffer storing recent telemetry series for smooth GPU sparklines.
#[derive(Debug, Clone)]
pub struct TelemetryHistory {
    capacity: usize,
    gpu_util: VecDeque<f32>,
    gpu_temp: VecDeque<f32>,
    vram_percent: VecDeque<f32>,
    gpu_power_w: VecDeque<f32>,
    cpu_usage: VecDeque<f32>,
    ram_percent: VecDeque<f32>,
}

impl Default for TelemetryHistory {
    fn default() -> Self {
        Self::with_capacity(DEFAULT_HISTORY_CAPACITY)
    }
}

impl TelemetryHistory {
    /// Creates an empty circular telemetry buffer holding up to `capacity` samples.
    pub fn with_capacity(capacity: usize) -> Self {
        let cap = capacity.max(2);
        Self {
            capacity: cap,
            gpu_util: VecDeque::with_capacity(cap),
            gpu_temp: VecDeque::with_capacity(cap),
            vram_percent: VecDeque::with_capacity(cap),
            gpu_power_w: VecDeque::with_capacity(cap),
            cpu_usage: VecDeque::with_capacity(cap),
            ram_percent: VecDeque::with_capacity(cap),
        }
    }

    /// Maximum number of samples retained in the ring buffer.
    pub const fn capacity(&self) -> usize {
        self.capacity
    }

    /// Current number of stored samples (`<= capacity()`).
    pub fn len(&self) -> usize {
        self.gpu_util.len()
    }

    /// Returns `true` when no samples have been pushed yet.
    pub fn is_empty(&self) -> bool {
        self.gpu_util.is_empty()
    }

    /// Pushes a new [`TelemetrySample`], evicting the oldest entry when full.
    pub fn push(&mut self, sample: &TelemetrySample) {
        #[allow(clippy::cast_precision_loss)]
        let gpu_util = sample.gpu.utilization_percent as f32;
        #[allow(clippy::cast_precision_loss)]
        let gpu_temp = sample.gpu.temperature_celsius as f32;
        #[allow(clippy::cast_precision_loss)]
        let vram_pct = sample.gpu.vram_usage_percent() as f32;
        let power_w = sample.gpu.power_draw_watts().unwrap_or(0.0);
        let cpu_pct = sample.system.cpu_usage_percent;
        #[allow(clippy::cast_precision_loss)]
        let ram_pct = sample.system.ram_usage_percent() as f32;

        push_bounded(&mut self.gpu_util, gpu_util, self.capacity);
        push_bounded(&mut self.gpu_temp, gpu_temp, self.capacity);
        push_bounded(&mut self.vram_percent, vram_pct, self.capacity);
        push_bounded(&mut self.gpu_power_w, power_w, self.capacity);
        push_bounded(&mut self.cpu_usage, cpu_pct, self.capacity);
        push_bounded(&mut self.ram_percent, ram_pct, self.capacity);
    }

    /// Returns GPU utilization history (`0..=100` %).
    pub fn gpu_util_series(&self) -> Vec<f32> {
        self.gpu_util.iter().copied().collect()
    }

    /// Returns GPU temperature history (°C).
    pub fn gpu_temp_series(&self) -> Vec<f32> {
        self.gpu_temp.iter().copied().collect()
    }

    /// Returns VRAM usage history (`0..=100` %).
    pub fn vram_percent_series(&self) -> Vec<f32> {
        self.vram_percent.iter().copied().collect()
    }

    /// Returns GPU board power draw history (Watts).
    pub fn gpu_power_series(&self) -> Vec<f32> {
        self.gpu_power_w.iter().copied().collect()
    }

    /// Returns aggregate CPU utilization history (`0..=100` %).
    pub fn cpu_usage_series(&self) -> Vec<f32> {
        self.cpu_usage.iter().copied().collect()
    }

    /// Returns RAM utilization history (`0..=100` %).
    pub fn ram_percent_series(&self) -> Vec<f32> {
        self.ram_percent.iter().copied().collect()
    }
}

fn push_bounded(queue: &mut VecDeque<f32>, value: f32, capacity: usize) {
    if queue.len() >= capacity {
        let _ = queue.pop_front();
    }
    queue.push_back(value);
}

struct CollectorInner {
    gpu: AutoGpuBackend,
    system: SystemProbe,
    seq: u64,
}

/// Shareable asynchronous telemetry collector executing hardware reads off the UI thread.
#[derive(Clone)]
pub struct TelemetryCollector {
    inner: Arc<Mutex<CollectorInner>>,
}

impl TelemetryCollector {
    /// Creates a collector using live `NVML` (with safe fallback) + real `sysinfo`.
    pub fn detect() -> Self {
        Self {
            inner: Arc::new(Mutex::new(CollectorInner {
                gpu: AutoGpuBackend::detect(),
                system: SystemProbe::new(),
                seq: 0,
            })),
        }
    }

    /// Creates a collector explicitly pinned to simulated GPU fallback (for deterministic tests).
    pub fn simulated(reason: impl Into<String>) -> Self {
        Self {
            inner: Arc::new(Mutex::new(CollectorInner {
                gpu: AutoGpuBackend::simulated(reason),
                system: SystemProbe::new(),
                seq: 0,
            })),
        }
    }

    /// Collects one hardware telemetry sample synchronously.
    pub fn sample_sync(&self) -> ControlResult<TelemetrySample> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| ControlError::Worker("telemetry collector lock poisoned".to_owned()))?;
        guard.seq += 1;
        let gpu = guard.gpu.read_telemetry()?;
        let gpu_source = guard.gpu.source().clone();
        let system = guard.system.sample();

        Ok(TelemetrySample {
            gpu,
            gpu_source,
            system,
            sample_seq: guard.seq,
        })
    }

    /// Collects one hardware telemetry sample asynchronously via `tokio::task::spawn_blocking`,
    /// guaranteeing zero blocking on the 165Hz UI thread.
    pub async fn sample_async(&self) -> ControlResult<TelemetrySample> {
        let collector = self.clone();
        tokio::task::spawn_blocking(move || collector.sample_sync())
            .await
            .map_err(|err| ControlError::Worker(err.to_string()))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn circular_history_caps_entries_and_async_collector_samples_off_thread() {
        let collector = TelemetryCollector::simulated("CI test fallback");
        let mut history = TelemetryHistory::with_capacity(4);

        for i in 1..=6 {
            let sample = collector
                .sample_async()
                .await
                .expect("async telemetry sample must succeed");
            assert_eq!(sample.sample_seq, i);
            assert_eq!(sample.gpu_source.badge_label(), "Modo Simulado");
            history.push(&sample);
        }

        assert_eq!(history.capacity(), 4);
        assert_eq!(history.len(), 4);
        assert_eq!(history.gpu_util_series().len(), 4);
        assert_eq!(history.cpu_usage_series().len(), 4);
        assert_eq!(history.gpu_power_series().len(), 4);
    }
}

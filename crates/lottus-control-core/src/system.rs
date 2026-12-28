//! Real CPU (`Intel Xeon`) and RAM metrics collected off the UI thread via `sysinfo`.

use serde::{Deserialize, Serialize};
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};

/// Snapshot of real host CPU and system memory telemetry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CpuMemoryTelemetry {
    /// CPU marketing brand string (e.g., `Intel(R) Xeon(R) ...`).
    pub cpu_brand: String,
    /// Number of logical CPU threads detected.
    pub logical_cores: usize,
    /// Aggregate CPU utilization percentage (`0.0..=100.0`).
    pub cpu_usage_percent: f32,
    /// Instantaneous utilization percentage per logical core/thread (`0.0..=100.0`).
    pub per_core_usage: Vec<f32>,
    /// Used physical RAM in MiB.
    pub ram_used_mib: u64,
    /// Total installed physical RAM in MiB.
    pub ram_total_mib: u64,
}

impl CpuMemoryTelemetry {
    /// Computes integer RAM utilization percentage (`0..=100`).
    pub fn ram_usage_percent(&self) -> u32 {
        if self.ram_total_mib == 0 {
            return 0;
        }
        let pct = self
            .ram_used_mib
            .saturating_mul(100)
            .checked_div(self.ram_total_mib)
            .unwrap_or(0)
            .min(100);
        u32::try_from(pct).unwrap_or(100)
    }
}

/// Persistent `sysinfo::System` probe computing accurate delta CPU usage across polls.
pub struct SystemProbe {
    sys: System,
    cached_brand: String,
}

impl Default for SystemProbe {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemProbe {
    /// Initializes a lightweight `sysinfo` probe covering only CPU and RAM (zero disk/net bloat).
    pub fn new() -> Self {
        let refresh = RefreshKind::nothing()
            .with_cpu(CpuRefreshKind::everything())
            .with_memory(MemoryRefreshKind::everything());
        let sys = System::new_with_specifics(refresh);
        let cached_brand = sys
            .cpus()
            .first()
            .map(|c| c.brand().trim().to_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "CPU Host".to_owned());

        Self { sys, cached_brand }
    }

    /// Refreshes CPU and RAM metrics synchronously (invoke inside `tokio::task::spawn_blocking`).
    pub fn sample(&mut self) -> CpuMemoryTelemetry {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();

        let per_core_usage: Vec<f32> = self
            .sys
            .cpus()
            .iter()
            .map(|cpu| cpu.cpu_usage().clamp(0.0, 100.0))
            .collect();
        let cpu_usage_percent = self.sys.global_cpu_usage().clamp(0.0, 100.0);
        let ram_total_mib = self.sys.total_memory() / (1024 * 1024);
        let ram_used_mib = self.sys.used_memory() / (1024 * 1024);

        CpuMemoryTelemetry {
            cpu_brand: self.cached_brand.clone(),
            logical_cores: per_core_usage.len(),
            cpu_usage_percent,
            per_core_usage,
            ram_used_mib,
            ram_total_mib,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sysinfo_probe_reads_real_host_cpu_cores_and_ram() {
        let mut probe = SystemProbe::new();
        let sample = probe.sample();

        assert_ne!(sample.cpu_brand, "");
        assert!(sample.logical_cores >= 1);
        assert_eq!(sample.per_core_usage.len(), sample.logical_cores);
        assert!(sample.ram_total_mib > 0);
        assert!(sample.ram_usage_percent() <= 100);
    }
}

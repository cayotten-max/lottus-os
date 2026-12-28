//! Top Bar and Quick Settings state models for **`lottus-shell`** (Big Sur Purple aesthetic).

use lottus_control_core::TelemetrySample;
use lottus_core::ThemeMode;
use serde::{Deserialize, Serialize};

/// Mutually exclusive floating shell overlay active above the desktop workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShellOverlay {
    /// No overlay open — desktop workspace focused.
    #[default]
    None,
    /// Centered translucent Spotlight app & command search modal.
    Spotlight,
    /// Top-right Quick Settings control center drawer.
    QuickSettings,
}

/// Compact `MPRIS2`-compatible media controls state shown in the Top Bar & Quick Settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaQuickState {
    /// Currently playing or queued track title.
    pub track_title: String,
    /// Track artist label.
    pub artist: String,
    /// Playback state (`true` = playing, `false` = paused).
    pub playing: bool,
    /// Canonical Linux `MPRIS2` bus name (`org.mpris.MediaPlayer2.lottus_music`).
    pub mpris_bus_name: String,
}

impl Default for MediaQuickState {
    fn default() -> Self {
        Self {
            track_title: "Obsidian Lotus (165Hz Mix)".to_owned(),
            artist: "Lottus Music".to_owned(),
            playing: false,
            mpris_bus_name: "org.mpris.MediaPlayer2.lottus_music".to_owned(),
        }
    }
}

impl MediaQuickState {
    /// Toggles playback state cleanly.
    pub const fn toggle_play_pause(&mut self) -> bool {
        self.playing = !self.playing;
        self.playing
    }
}

/// Compact live hardware telemetry pill rendered inside the Top Bar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TelemetryPill {
    /// GPU model name (e.g., `NVIDIA GeForce RTX 3060`).
    pub gpu_name: String,
    /// GPU source badge (`NVML Real` vs `Modo Simulado`).
    pub gpu_source: String,
    /// GPU core temperature in °C.
    pub gpu_temp_c: u32,
    /// GPU core utilization (`0..=100`).
    pub gpu_util_percent: u32,
    /// Used GPU VRAM in MiB.
    pub vram_used_mib: u64,
    /// Total GPU VRAM in MiB.
    pub vram_total_mib: u64,
    /// Aggregate host CPU utilization (`0.0..=100.0`).
    pub cpu_usage_percent: f32,
    /// Used host RAM in MiB.
    pub ram_used_mib: u64,
    /// Total host RAM in MiB.
    pub ram_total_mib: u64,
}

impl Default for TelemetryPill {
    fn default() -> Self {
        Self {
            gpu_name: "RTX 3060".to_owned(),
            gpu_source: "Aguardando".to_owned(),
            gpu_temp_c: 44,
            gpu_util_percent: 8,
            vram_used_mib: 1_240,
            vram_total_mib: 12_288,
            cpu_usage_percent: 6.0,
            ram_used_mib: 6_400,
            ram_total_mib: 32_768,
        }
    }
}

impl TelemetryPill {
    /// Populates the pill cleanly from a real off-thread `lottus-control-core` [`TelemetrySample`].
    pub fn from_sample(sample: &TelemetrySample) -> Self {
        Self {
            gpu_name: sample.gpu.name.clone(),
            gpu_source: sample.gpu_source.badge_label().to_owned(),
            gpu_temp_c: sample.gpu.temperature_celsius,
            gpu_util_percent: sample.gpu.utilization_percent,
            vram_used_mib: sample.gpu.vram_used_mib,
            vram_total_mib: sample.gpu.vram_total_mib,
            cpu_usage_percent: sample.system.cpu_usage_percent,
            ram_used_mib: sample.system.ram_used_mib,
            ram_total_mib: sample.system.ram_total_mib,
        }
    }

    /// Concise Top Bar string (`GPU 48°C 18% • VRAM 2.1/12GB • CPU 12%`).
    pub fn compact_label(&self) -> String {
        #[allow(clippy::cast_precision_loss)]
        let vram_gb = self.vram_used_mib as f32 / 1024.0;
        #[allow(clippy::cast_precision_loss)]
        let vram_total_gb = (self.vram_total_mib as f32 / 1024.0).max(1.0);
        format!(
            "GPU {}°C {}% • VRAM {vram_gb:.1}/{vram_total_gb:.0}G • CPU {:.0}%",
            self.gpu_temp_c, self.gpu_util_percent, self.cpu_usage_percent
        )
    }
}

/// Complete Top Bar & Quick Settings state synchronized with **`lottus-shell`**.
#[derive(Debug, Clone)]
pub struct TopBarState {
    /// Currently open floating shell overlay (`None`, `Spotlight`, or `QuickSettings`).
    pub active_overlay: ShellOverlay,
    /// Active dynamic theme (`Dark` = Purple Obsidian, `Light` = Lotus Mist).
    pub theme_mode: ThemeMode,
    /// Active CPU scheduler label (`scx_lavd`, `scx_rusty`, `BORE`).
    pub scheduler_label: String,
    /// Whether local `lottusd` daemon responded to the last status check.
    pub daemon_online: bool,
    /// Compact hardware telemetry pill.
    pub telemetry: TelemetryPill,
    /// Compact `MPRIS2`-compatible media strip state.
    pub media: MediaQuickState,
    /// Formatted Top Bar clock string (`HH:MM`).
    pub clock_label: String,
}

impl Default for TopBarState {
    fn default() -> Self {
        Self {
            active_overlay: ShellOverlay::None,
            theme_mode: ThemeMode::Dark,
            scheduler_label: "scx_lavd".to_owned(),
            daemon_online: false,
            telemetry: TelemetryPill::default(),
            media: MediaQuickState::default(),
            clock_label: "16:50".to_owned(),
        }
    }
}

impl TopBarState {
    /// Toggles `target` overlay open/closed (closing any other open overlay cleanly).
    pub const fn toggle_overlay(&mut self, target: ShellOverlay) {
        if self.active_overlay as u8 == target as u8 {
            self.active_overlay = ShellOverlay::None;
        } else {
            self.active_overlay = target;
        }
    }

    /// Closes any active overlay (`Esc`).
    pub const fn close_overlay(&mut self) {
        self.active_overlay = ShellOverlay::None;
    }
}

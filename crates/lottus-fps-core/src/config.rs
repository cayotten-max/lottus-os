//! Overlay HUD layout presets, visual themes, screen corner anchors, and metric toggles.

use serde::{Deserialize, Serialize};

use crate::error::{FpsError, FpsResult};

/// Minimum allowed HUD background opacity (`35%` to keep legibility guaranteed).
pub const MIN_OVERLAY_OPACITY: f32 = 0.35;

/// Maximum allowed HUD background opacity (`100%`).
pub const MAX_OVERLAY_OPACITY: f32 = 1.0;

/// Minimum allowed HUD UI scale (`75%`).
pub const MIN_OVERLAY_SCALE: f32 = 0.75;

/// Maximum allowed HUD UI scale (`150%`).
pub const MAX_OVERLAY_SCALE: f32 = 1.50;

/// Four built-in `LottusFPS` HUD layout presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum OverlayLayout {
    /// Minimalist capsule displaying only FPS and current frametime.
    CompactPill,
    /// Single-row minimalist strip along the top/bottom edge.
    HorizontalBar,
    /// Balanced HUD with FPS, frametime, GPU/VRAM, and CPU/RAM.
    #[default]
    Standard,
    /// Complete telemetry HUD with live frametime graph, 1%/0.1% Low, GPU clocks, temp, and watts.
    FullTelemetry,
}

impl OverlayLayout {
    /// All 4 layouts in canonical UI order.
    pub const ALL: [Self; 4] = [
        Self::CompactPill,
        Self::HorizontalBar,
        Self::Standard,
        Self::FullTelemetry,
    ];

    /// Human-readable display label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::CompactPill => "Compact Pill",
            Self::HorizontalBar => "Horizontal Bar",
            Self::Standard => "Standard",
            Self::FullTelemetry => "Full Telemetry",
        }
    }

    /// Short description shown in the configuration sidebar.
    pub const fn subtitle(self) -> &'static str {
        match self {
            Self::CompactPill => "Só FPS + frametime em cápsula discreta",
            Self::HorizontalBar => "Linha horizontal minimalista no topo",
            Self::Standard => "FPS, frametime, GPU/VRAM e CPU/RAM",
            Self::FullTelemetry => "Gráfico frametime, 1% Low, clocks, temp e watts",
        }
    }

    /// Machine-readable identifier exported to `LOTTUS_FPS_PRESET`.
    pub const fn env_key(self) -> &'static str {
        match self {
            Self::CompactPill => "compact",
            Self::HorizontalBar => "bar",
            Self::Standard => "standard",
            Self::FullTelemetry => "full",
        }
    }
}

/// Visual surface style for the `LottusFPS` overlay container.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum OverlayThemeStyle {
    /// Pure `#000000` AMOLED black glass with crisp hairline border and maximum contrast.
    #[default]
    AmoledBlackGlass,
    /// Official `LottusOS` **Purple Obsidian** frosted glass (`#0F0B1A` / `#9D4EDD` / `#C77DFF`).
    PurpleObsidianGlass,
}

impl OverlayThemeStyle {
    /// Both supported HUD visual styles.
    pub const ALL: [Self; 2] = [Self::AmoledBlackGlass, Self::PurpleObsidianGlass];

    /// Display label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::AmoledBlackGlass => "AMOLED Black Glass",
            Self::PurpleObsidianGlass => "Purple Obsidian Glass",
        }
    }

    /// Machine-readable identifier exported to `LOTTUS_FPS_STYLE`.
    pub const fn env_key(self) -> &'static str {
        match self {
            Self::AmoledBlackGlass => "amoled",
            Self::PurpleObsidianGlass => "obsidian",
        }
    }

    /// Returns the opposite style.
    #[must_use]
    pub const fn toggle(self) -> Self {
        match self {
            Self::AmoledBlackGlass => Self::PurpleObsidianGlass,
            Self::PurpleObsidianGlass => Self::AmoledBlackGlass,
        }
    }
}

/// Screen anchor corner where the overlay HUD is pinned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum OverlayCorner {
    /// Top-left corner.
    #[default]
    TopLeft,
    /// Top-right corner.
    TopRight,
    /// Bottom-left corner.
    BottomLeft,
    /// Bottom-right corner.
    BottomRight,
}

impl OverlayCorner {
    /// All four screen corners in clockwise / grid order.
    pub const ALL: [Self; 4] = [
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
    ];

    /// Portuguese display label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::TopLeft => "Superior Esquerdo",
            Self::TopRight => "Superior Direito",
            Self::BottomLeft => "Inferior Esquerdo",
            Self::BottomRight => "Inferior Direito",
        }
    }

    /// Short compact corner code for 2×2 picker buttons.
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::TopLeft => "↖ Sup. Esq.",
            Self::TopRight => "↗ Sup. Dir.",
            Self::BottomLeft => "↙ Inf. Esq.",
            Self::BottomRight => "↘ Inf. Dir.",
        }
    }

    /// Machine-readable identifier exported to `LOTTUS_FPS_CORNER`.
    pub const fn env_key(self) -> &'static str {
        match self {
            Self::TopLeft => "top-left",
            Self::TopRight => "top-right",
            Self::BottomLeft => "bottom-left",
            Self::BottomRight => "bottom-right",
        }
    }

    /// Returns `true` for top corners (`TopLeft` / `TopRight`).
    pub const fn is_top(self) -> bool {
        matches!(self, Self::TopLeft | Self::TopRight)
    }

    /// Returns `true` for left corners (`TopLeft` / `BottomLeft`).
    pub const fn is_left(self) -> bool {
        matches!(self, Self::TopLeft | Self::BottomLeft)
    }
}

/// Visibility flags for frame timing metrics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameMetricFlags {
    /// Current / average FPS & current frametime in ms.
    pub fps: bool,
    /// 1% Low and 0.1% Low FPS metrics.
    pub lows: bool,
    /// Real-time GPU frametime graph (120-sample ring buffer).
    pub frametime_graph: bool,
}

/// Visibility flags for NVIDIA GPU (`RTX 3060`) telemetry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GpuMetricFlags {
    /// GPU core utilization percentage.
    pub usage: bool,
    /// GPU temperature (°C), graphics/memory clocks (MHz), and board power (W).
    pub temp_and_clocks: bool,
    /// Dedicated VRAM used / total (MiB or GiB).
    pub vram: bool,
}

/// Visibility flags for host CPU (`Intel Xeon`) and RAM telemetry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemMetricFlags {
    /// Aggregate host CPU utilization percentage.
    pub cpu: bool,
    /// Host RAM used / total.
    pub ram: bool,
}

/// Individual toggles controlling every metric group rendered inside the `LottusFPS` HUD.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetricVisibility {
    /// FPS, 1%/0.1% Low, and real-time frametime chart toggles.
    pub frame: FrameMetricFlags,
    /// GPU %, Temp/Clocks/Power, and VRAM toggles.
    pub gpu: GpuMetricFlags,
    /// CPU % and RAM toggles.
    pub system: SystemMetricFlags,
}

/// Identifier for toggling a single individual HUD metric cleanly from the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MetricToggle {
    /// FPS + Frametime (ms).
    Fps,
    /// 1% Low & 0.1% Low FPS.
    Lows,
    /// Real-time GPU frametime graph.
    FrametimeGraph,
    /// GPU utilization (%).
    GpuUsage,
    /// GPU temperature, clocks & power draw.
    GpuTempClocks,
    /// Dedicated GPU VRAM usage.
    GpuVram,
    /// Host CPU utilization (%).
    CpuUsage,
    /// Host RAM usage.
    RamUsage,
}

impl MetricVisibility {
    /// Returns the curated default metric set for a given [`OverlayLayout`] preset.
    pub const fn for_preset(layout: OverlayLayout) -> Self {
        match layout {
            OverlayLayout::CompactPill => Self {
                frame: FrameMetricFlags {
                    fps: true,
                    lows: false,
                    frametime_graph: false,
                },
                gpu: GpuMetricFlags {
                    usage: false,
                    temp_and_clocks: false,
                    vram: false,
                },
                system: SystemMetricFlags {
                    cpu: false,
                    ram: false,
                },
            },
            OverlayLayout::HorizontalBar => Self {
                frame: FrameMetricFlags {
                    fps: true,
                    lows: true,
                    frametime_graph: false,
                },
                gpu: GpuMetricFlags {
                    usage: true,
                    temp_and_clocks: true,
                    vram: true,
                },
                system: SystemMetricFlags {
                    cpu: true,
                    ram: false,
                },
            },
            OverlayLayout::Standard => Self {
                frame: FrameMetricFlags {
                    fps: true,
                    lows: true,
                    frametime_graph: false,
                },
                gpu: GpuMetricFlags {
                    usage: true,
                    temp_and_clocks: false,
                    vram: true,
                },
                system: SystemMetricFlags {
                    cpu: true,
                    ram: true,
                },
            },
            OverlayLayout::FullTelemetry => Self {
                frame: FrameMetricFlags {
                    fps: true,
                    lows: true,
                    frametime_graph: true,
                },
                gpu: GpuMetricFlags {
                    usage: true,
                    temp_and_clocks: true,
                    vram: true,
                },
                system: SystemMetricFlags {
                    cpu: true,
                    ram: true,
                },
            },
        }
    }

    /// Returns `true` when at least one metric toggle is enabled.
    pub const fn any_enabled(self) -> bool {
        self.frame.fps
            || self.frame.lows
            || self.frame.frametime_graph
            || self.gpu.usage
            || self.gpu.temp_and_clocks
            || self.gpu.vram
            || self.system.cpu
            || self.system.ram
    }

    /// Returns `true` if any GPU-related metric is enabled.
    pub const fn any_gpu(self) -> bool {
        self.gpu.usage || self.gpu.temp_and_clocks || self.gpu.vram
    }

    /// Returns `true` if any CPU/RAM system metric is enabled.
    pub const fn any_system(self) -> bool {
        self.system.cpu || self.system.ram
    }

    /// Returns the enabled state of a specific [`MetricToggle`].
    pub const fn is_enabled(self, metric: MetricToggle) -> bool {
        match metric {
            MetricToggle::Fps => self.frame.fps,
            MetricToggle::Lows => self.frame.lows,
            MetricToggle::FrametimeGraph => self.frame.frametime_graph,
            MetricToggle::GpuUsage => self.gpu.usage,
            MetricToggle::GpuTempClocks => self.gpu.temp_and_clocks,
            MetricToggle::GpuVram => self.gpu.vram,
            MetricToggle::CpuUsage => self.system.cpu,
            MetricToggle::RamUsage => self.system.ram,
        }
    }

    /// Sets one individual [`MetricToggle`].
    pub fn set(&mut self, metric: MetricToggle, enabled: bool) {
        match metric {
            MetricToggle::Fps => self.frame.fps = enabled,
            MetricToggle::Lows => self.frame.lows = enabled,
            MetricToggle::FrametimeGraph => self.frame.frametime_graph = enabled,
            MetricToggle::GpuUsage => self.gpu.usage = enabled,
            MetricToggle::GpuTempClocks => self.gpu.temp_and_clocks = enabled,
            MetricToggle::GpuVram => self.gpu.vram = enabled,
            MetricToggle::CpuUsage => self.system.cpu = enabled,
            MetricToggle::RamUsage => self.system.ram = enabled,
        }
    }

    /// Exports enabled metrics as a deterministic comma-separated list for `LOTTUS_FPS_METRICS`.
    pub fn to_env_list(self) -> String {
        let mut items = Vec::with_capacity(8);
        if self.frame.fps {
            items.push("fps");
        }
        if self.frame.lows {
            items.push("lows");
        }
        if self.frame.frametime_graph {
            items.push("graph");
        }
        if self.gpu.usage {
            items.push("gpu_util");
        }
        if self.gpu.temp_and_clocks {
            items.push("gpu_temp_clocks");
        }
        if self.gpu.vram {
            items.push("vram");
        }
        if self.system.cpu {
            items.push("cpu");
        }
        if self.system.ram {
            items.push("ram");
        }
        items.join(",")
    }
}

/// Complete serializable configuration for the **`LottusFPS`** overlay HUD.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OverlayConfig {
    /// Active layout preset.
    pub layout: OverlayLayout,
    /// Visual style (`AMOLED Black Glass` vs `Purple Obsidian Glass`).
    pub style: OverlayThemeStyle,
    /// Screen anchor corner.
    pub corner: OverlayCorner,
    /// Surface opacity (`0.35..=1.0`).
    pub opacity: f32,
    /// HUD typography & padding scale (`0.75..=1.50`).
    pub scale: f32,
    /// Fine-grained individual metric visibility toggles.
    pub metrics: MetricVisibility,
}

impl Default for OverlayConfig {
    fn default() -> Self {
        Self::from_preset(OverlayLayout::Standard)
    }
}

impl OverlayConfig {
    /// Creates a new [`OverlayConfig`] initialized with a given [`OverlayLayout`] preset.
    pub const fn from_preset(layout: OverlayLayout) -> Self {
        Self {
            layout,
            style: OverlayThemeStyle::AmoledBlackGlass,
            corner: OverlayCorner::TopLeft,
            opacity: 0.88,
            scale: 1.0,
            metrics: MetricVisibility::for_preset(layout),
        }
    }

    /// Applies a new preset layout and its curated metric set while keeping style, corner,
    /// opacity, and scale intact.
    pub fn apply_preset(&mut self, layout: OverlayLayout) {
        self.layout = layout;
        self.metrics = MetricVisibility::for_preset(layout);
    }

    /// Clamps `opacity` and `scale` into safe bounds and ensures at least `FPS` stays enabled.
    #[must_use]
    pub fn sanitized(&self) -> Self {
        let mut copy = self.clone();
        copy.opacity = if copy.opacity.is_finite() {
            copy.opacity.clamp(MIN_OVERLAY_OPACITY, MAX_OVERLAY_OPACITY)
        } else {
            0.88
        };
        copy.scale = if copy.scale.is_finite() {
            copy.scale.clamp(MIN_OVERLAY_SCALE, MAX_OVERLAY_SCALE)
        } else {
            1.0
        };
        if !copy.metrics.any_enabled() {
            copy.metrics.frame.fps = true;
        }
        copy
    }

    /// Validates all configuration bounds before persistence or Wayland/Vulkan layer export.
    pub fn validate(&self) -> FpsResult<()> {
        if !self.opacity.is_finite()
            || !(MIN_OVERLAY_OPACITY..=MAX_OVERLAY_OPACITY).contains(&self.opacity)
        {
            return Err(FpsError::InvalidConfig(format!(
                "opacity {} out of range ({MIN_OVERLAY_OPACITY}..={MAX_OVERLAY_OPACITY})",
                self.opacity
            )));
        }
        if !self.scale.is_finite() || !(MIN_OVERLAY_SCALE..=MAX_OVERLAY_SCALE).contains(&self.scale)
        {
            return Err(FpsError::InvalidConfig(format!(
                "scale {} out of range ({MIN_OVERLAY_SCALE}..={MAX_OVERLAY_SCALE})",
                self.scale
            )));
        }
        if !self.metrics.any_enabled() {
            return Err(FpsError::InvalidConfig(
                "at least one HUD metric must be enabled".to_owned(),
            ));
        }
        Ok(())
    }

    /// Serializes this configuration to formatted JSON.
    pub fn to_json_pretty(&self) -> FpsResult<String> {
        self.validate()?;
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// Parses and validates an [`OverlayConfig`] from JSON.
    pub fn from_json_str(raw: &str) -> FpsResult<Self> {
        let parsed: Self = serde_json::from_str(raw)?;
        parsed.validate()?;
        Ok(parsed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_config_presets_validate_and_roundtrip_json() {
        for layout in OverlayLayout::ALL {
            let mut cfg = OverlayConfig::from_preset(layout);
            cfg.style = OverlayThemeStyle::PurpleObsidianGlass;
            cfg.corner = OverlayCorner::BottomRight;
            cfg.opacity = 0.78;
            cfg.scale = 1.15;

            let json = cfg.to_json_pretty().expect("valid config must serialize");
            let restored = OverlayConfig::from_json_str(&json).expect("JSON must deserialize");
            assert_eq!(restored, cfg);
        }
    }

    #[test]
    fn overlay_config_validation_rejects_out_of_bounds_and_empty_metrics() {
        let mut cfg = OverlayConfig {
            opacity: 0.05,
            ..OverlayConfig::default()
        };
        assert!(cfg.validate().is_err());

        cfg.opacity = 0.85;
        cfg.scale = 2.5;
        assert!(cfg.validate().is_err());

        cfg.scale = 1.0;
        cfg.metrics = MetricVisibility {
            frame: FrameMetricFlags {
                fps: false,
                lows: false,
                frametime_graph: false,
            },
            gpu: GpuMetricFlags {
                usage: false,
                temp_and_clocks: false,
                vram: false,
            },
            system: SystemMetricFlags {
                cpu: false,
                ram: false,
            },
        };
        assert!(cfg.validate().is_err());

        // `sanitized()` recovers a valid config automatically.
        let safe = cfg.sanitized();
        assert!(safe.validate().is_ok());
        assert!(safe.metrics.frame.fps);
    }
}

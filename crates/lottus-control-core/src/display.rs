//! Multi-monitor Display & 4K HDR profile controller integrated with `lottus_core::DisplayBackend`.

use std::sync::RwLock;

use lottus_core::{
    ColorSpace, CoreResult, DisplayBackend, DisplayBackendKind, DisplayInfo, HdrStatus,
    PlatformContext, PlatformError, SyncFeatures, active_platform_boxed,
};
use serde::{Deserialize, Serialize};

use crate::error::{ControlError, ControlResult};

/// Rapid one-click multi-monitor display presets for **`Lottus Control`**.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DisplayPreset {
    /// Prioritizes 4K BT.2020 PQ HDR cinema quality with calibrated SDR white level (`280 nits`).
    FourKHdr,
    /// Prioritizes lowest latency `165Hz` + VRR + Direct Scanout + 100% scale on primary display.
    Competitive165Hz,
    /// Balanced dual-monitor desktop defaults (165Hz gaming primary + 4K HDR secondary).
    BalancedDual,
}

impl DisplayPreset {
    /// All presets in UI presentation order.
    pub const ALL: [Self; 3] = [Self::FourKHdr, Self::Competitive165Hz, Self::BalancedDual];

    /// Localized display label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::FourKHdr => "4K HDR",
            Self::Competitive165Hz => "Competitivo 165Hz",
            Self::BalancedDual => "Dual Equilibrado",
        }
    }

    /// Brief description of what this preset applies.
    pub const fn description(self) -> &'static str {
        match self {
            Self::FourKHdr => "Ativa HDR10 (BT.2020 PQ), 280 nits SDR e escala 150% no painel 4K.",
            Self::Competitive165Hz => "165Hz, VRR ON, HDR OFF e escala 100% para latência mínima.",
            Self::BalancedDual => "165Hz SDR no monitor principal e 4K HDR no monitor secundário.",
        }
    }
}

/// Manages 2-monitor layout, refresh rate, fractional scale (`100%..=200%`), VRR, HDR, and SDR nits.
pub struct DisplayController {
    platform: Option<Box<dyn PlatformContext>>,
    fallback: StatefulFallbackDisplays,
    using_platform_backend: bool,
    active_preset: Option<DisplayPreset>,
}

impl Default for DisplayController {
    fn default() -> Self {
        Self::new()
    }
}

impl DisplayController {
    /// Initializes a controller backed by `lottus_core::active_platform_boxed()` when physical
    /// or host displays are reported, falling back cleanly to the dual-monitor simulated profile
    /// when running in headless Linux containers without `/sys/class/drm` connectors.
    pub fn new() -> Self {
        let platform = active_platform_boxed().ok();
        let using_platform_backend = platform.as_ref().is_some_and(|ctx| {
            ctx.display()
                .list_displays()
                .is_ok_and(|list| !list.is_empty())
        });

        Self {
            platform,
            fallback: StatefulFallbackDisplays::default(),
            using_platform_backend,
            active_preset: Some(DisplayPreset::BalancedDual),
        }
    }

    /// Creates an isolated stateful controller for deterministic unit tests across all OSes.
    pub fn simulated() -> Self {
        Self {
            platform: None,
            fallback: StatefulFallbackDisplays::default(),
            using_platform_backend: false,
            active_preset: Some(DisplayPreset::BalancedDual),
        }
    }

    fn backend(&self) -> &dyn DisplayBackend {
        if self.using_platform_backend
            && let Some(ctx) = self.platform.as_deref()
        {
            return ctx.display();
        }
        &self.fallback
    }

    /// Returns the active [`DisplayBackendKind`].
    pub fn backend_kind(&self) -> DisplayBackendKind {
        self.backend().backend_kind()
    }

    /// Returns `true` when running on the Windows dev mock or Linux pre-Wayland simulator.
    pub fn is_simulated(&self) -> bool {
        !matches!(self.backend_kind(), DisplayBackendKind::Wayland) || !self.using_platform_backend
    }

    /// Returns the currently selected quick preset, if settings have not diverged.
    pub const fn active_preset(&self) -> Option<DisplayPreset> {
        self.active_preset
    }

    /// Lists all attached or simulated displays.
    pub fn displays(&self) -> ControlResult<Vec<DisplayInfo>> {
        Ok(self.backend().list_displays()?)
    }

    /// Enables or disables HDR output on a specific monitor.
    pub fn set_hdr_enabled(&mut self, display_id: &str, enabled: bool) -> ControlResult<()> {
        self.backend().set_hdr_enabled(display_id, enabled)?;
        self.active_preset = None;
        Ok(())
    }

    /// Toggles VRR / Adaptive Sync on a specific monitor.
    pub fn set_vrr_enabled(&mut self, display_id: &str, enabled: bool) -> ControlResult<()> {
        self.backend().set_vrr_enabled(display_id, enabled)?;
        self.active_preset = None;
        Ok(())
    }

    /// Sets fractional scaling percentage (`100..=200`, clamped cleanly).
    pub fn set_scale_percent(&mut self, display_id: &str, scale_percent: u16) -> ControlResult<()> {
        if !(100..=200).contains(&scale_percent) {
            return Err(ControlError::InvalidSetting(format!(
                "fractional scale {scale_percent}% outside 100%..=200%"
            )));
        }
        self.backend()
            .set_scale_percent(display_id, scale_percent)?;
        self.active_preset = None;
        Ok(())
    }

    /// Updates SDR content reference brightness (`80..=400` nits) used in HDR mode.
    pub fn set_sdr_brightness_nits(&mut self, display_id: &str, nits: u32) -> ControlResult<()> {
        let clamped = nits.clamp(80, 400);
        self.backend()
            .set_sdr_brightness_nits(display_id, clamped)?;
        self.active_preset = None;
        Ok(())
    }

    /// Sets the refresh rate in Hz on a specific monitor (`60`, `120`, `144`, `165`).
    pub fn set_refresh_rate(&mut self, display_id: &str, hz: u32) -> ControlResult<()> {
        if !(30..=360).contains(&hz) {
            return Err(ControlError::InvalidSetting(format!(
                "refresh rate {hz}Hz outside supported range"
            )));
        }
        self.backend().set_refresh_rate(display_id, hz)?;
        self.active_preset = None;
        Ok(())
    }

    /// Applies one of the coordinated multi-monitor [`DisplayPreset`] profiles.
    pub fn apply_preset(&mut self, preset: DisplayPreset) -> ControlResult<Vec<DisplayInfo>> {
        let list = self.displays()?;
        for disp in &list {
            let is_4k = disp.width_px >= 3840;
            match preset {
                DisplayPreset::FourKHdr => {
                    let _ = self.backend().set_hdr_enabled(&disp.id, true);
                    let _ = self.backend().set_vrr_enabled(&disp.id, true);
                    let _ = self
                        .backend()
                        .set_sdr_brightness_nits(&disp.id, if is_4k { 280 } else { 240 });
                    let _ = self
                        .backend()
                        .set_scale_percent(&disp.id, if is_4k { 150 } else { 100 });
                }
                DisplayPreset::Competitive165Hz => {
                    let _ = self.backend().set_hdr_enabled(&disp.id, false);
                    let _ = self.backend().set_vrr_enabled(&disp.id, true);
                    let _ = self.backend().set_scale_percent(&disp.id, 100);
                    if disp.is_primary {
                        let _ = self.backend().set_refresh_rate(&disp.id, 165);
                    }
                }
                DisplayPreset::BalancedDual => {
                    let _ = self.backend().set_hdr_enabled(&disp.id, is_4k);
                    let _ = self.backend().set_vrr_enabled(&disp.id, true);
                    let _ = self
                        .backend()
                        .set_sdr_brightness_nits(&disp.id, if is_4k { 260 } else { 220 });
                    let _ = self
                        .backend()
                        .set_scale_percent(&disp.id, if is_4k { 150 } else { 100 });
                    if disp.is_primary {
                        let _ = self.backend().set_refresh_rate(&disp.id, 165);
                    }
                }
            }
        }
        self.active_preset = Some(preset);
        self.displays()
    }
}

#[derive(Debug)]
struct StatefulFallbackDisplays {
    displays: RwLock<Vec<DisplayInfo>>,
}

impl Default for StatefulFallbackDisplays {
    fn default() -> Self {
        Self {
            displays: RwLock::new(vec![
                DisplayInfo {
                    id: "DP-1".to_owned(),
                    name: "Monitor Principal 165Hz (Simulado)".to_owned(),
                    width_px: 2560,
                    height_px: 1440,
                    refresh_rate_hz: 165,
                    scale_percent: 100,
                    vrr_enabled: true,
                    sdr_brightness_nits: 220,
                    position_x: 0,
                    position_y: 0,
                    color_space: ColorSpace::Srgb,
                    hdr: HdrStatus::SupportedDisabled,
                    sync: SyncFeatures {
                        explicit_sync: true,
                        direct_scanout: true,
                    },
                    is_primary: true,
                },
                DisplayInfo {
                    id: "HDMI-A-1".to_owned(),
                    name: "Monitor Secundário 4K HDR (Simulado)".to_owned(),
                    width_px: 3840,
                    height_px: 2160,
                    refresh_rate_hz: 60,
                    scale_percent: 150,
                    vrr_enabled: true,
                    sdr_brightness_nits: 260,
                    position_x: 2560,
                    position_y: 0,
                    color_space: ColorSpace::Bt2020Pq,
                    hdr: HdrStatus::Enabled {
                        max_luminance_nits: 1000,
                    },
                    sync: SyncFeatures {
                        explicit_sync: true,
                        direct_scanout: false,
                    },
                    is_primary: false,
                },
            ]),
        }
    }
}

impl DisplayBackend for StatefulFallbackDisplays {
    fn backend_kind(&self) -> DisplayBackendKind {
        DisplayBackendKind::Win32Mock
    }

    fn list_displays(&self) -> CoreResult<Vec<DisplayInfo>> {
        let guard = self.displays.read().map_err(|_| PlatformError::Backend {
            backend: "fallback-display",
            message: "display lock poisoned".to_owned(),
        })?;
        Ok(guard.clone())
    }

    fn set_hdr_enabled(&self, display_id: &str, enabled: bool) -> CoreResult<()> {
        let mut guard = self.displays.write().map_err(|_| PlatformError::Backend {
            backend: "fallback-display",
            message: "display lock poisoned".to_owned(),
        })?;
        let d = guard
            .iter_mut()
            .find(|d| d.id == display_id)
            .ok_or_else(|| PlatformError::NotFound {
                resource: "display",
                id: display_id.to_owned(),
            })?;
        if enabled {
            d.hdr = HdrStatus::Enabled {
                max_luminance_nits: 1000,
            };
            d.color_space = ColorSpace::Bt2020Pq;
        } else {
            d.hdr = HdrStatus::SupportedDisabled;
            d.color_space = ColorSpace::Srgb;
        }
        Ok(())
    }

    fn set_vrr_enabled(&self, display_id: &str, enabled: bool) -> CoreResult<()> {
        let mut guard = self.displays.write().map_err(|_| PlatformError::Backend {
            backend: "fallback-display",
            message: "display lock poisoned".to_owned(),
        })?;
        let d = guard
            .iter_mut()
            .find(|d| d.id == display_id)
            .ok_or_else(|| PlatformError::NotFound {
                resource: "display",
                id: display_id.to_owned(),
            })?;
        d.vrr_enabled = enabled;
        Ok(())
    }

    fn set_scale_percent(&self, display_id: &str, scale_percent: u16) -> CoreResult<()> {
        let mut guard = self.displays.write().map_err(|_| PlatformError::Backend {
            backend: "fallback-display",
            message: "display lock poisoned".to_owned(),
        })?;
        let d = guard
            .iter_mut()
            .find(|d| d.id == display_id)
            .ok_or_else(|| PlatformError::NotFound {
                resource: "display",
                id: display_id.to_owned(),
            })?;
        d.scale_percent = scale_percent.clamp(100, 200);
        Ok(())
    }

    fn set_sdr_brightness_nits(&self, display_id: &str, nits: u32) -> CoreResult<()> {
        let mut guard = self.displays.write().map_err(|_| PlatformError::Backend {
            backend: "fallback-display",
            message: "display lock poisoned".to_owned(),
        })?;
        let d = guard
            .iter_mut()
            .find(|d| d.id == display_id)
            .ok_or_else(|| PlatformError::NotFound {
                resource: "display",
                id: display_id.to_owned(),
            })?;
        d.sdr_brightness_nits = nits.clamp(80, 400);
        Ok(())
    }

    fn set_refresh_rate(&self, display_id: &str, refresh_rate_hz: u32) -> CoreResult<()> {
        let mut guard = self.displays.write().map_err(|_| PlatformError::Backend {
            backend: "fallback-display",
            message: "display lock poisoned".to_owned(),
        })?;
        let d = guard
            .iter_mut()
            .find(|d| d.id == display_id)
            .ok_or_else(|| PlatformError::NotFound {
                resource: "display",
                id: display_id.to_owned(),
            })?;
        d.refresh_rate_hz = refresh_rate_hz.max(30);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dual_monitor_controller_validates_scale_and_switches_4k_hdr_vs_competitive_presets() {
        let mut ctrl = DisplayController::simulated();
        let initial = ctrl.displays().expect("initial displays");
        assert_eq!(initial.len(), 2);
        assert_eq!(initial[0].refresh_rate_hz, 165);

        // Invalid fractional scale outside 100..=200 must be rejected cleanly.
        assert!(ctrl.set_scale_percent("DP-1", 75).is_err());
        assert!(ctrl.set_scale_percent("DP-1", 250).is_err());

        // Apply 4K HDR preset -> both displays activate HDR10 BT.2020 PQ.
        let hdr_state = ctrl
            .apply_preset(DisplayPreset::FourKHdr)
            .expect("apply 4K HDR");
        assert_eq!(ctrl.active_preset(), Some(DisplayPreset::FourKHdr));
        assert!(matches!(hdr_state[0].hdr, HdrStatus::Enabled { .. }));
        assert_eq!(hdr_state[1].color_space, ColorSpace::Bt2020Pq);
        assert_eq!(hdr_state[1].sdr_brightness_nits, 280);
        assert_eq!(hdr_state[1].scale_percent, 150);

        // Apply Competitive 165Hz -> HDR disabled, 100% scale, VRR ON, 165Hz on primary.
        let comp_state = ctrl
            .apply_preset(DisplayPreset::Competitive165Hz)
            .expect("apply competitive");
        assert_eq!(ctrl.active_preset(), Some(DisplayPreset::Competitive165Hz));
        assert!(matches!(comp_state[0].hdr, HdrStatus::SupportedDisabled));
        assert_eq!(comp_state[0].refresh_rate_hz, 165);
        assert_eq!(comp_state[0].scale_percent, 100);
        assert!(comp_state[0].vrr_enabled);

        // Individual SDR brightness adjustment clears preset badge cleanly.
        ctrl.set_sdr_brightness_nits("HDMI-A-1", 320)
            .expect("set sdr nits");
        assert_eq!(ctrl.active_preset(), None);
        let after = ctrl.displays().expect("displays");
        assert_eq!(after[1].sdr_brightness_nits, 320);
    }
}

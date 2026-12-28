//! Display and HDR backend trait isolating Windows dev mocks and Linux `Wayland`.

use serde::{Deserialize, Serialize};

use crate::error::CoreResult;

/// Identifies which display stack backs a [`DisplayBackend`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DisplayBackendKind {
    /// Windows development mock backend.
    Win32Mock,
    /// Linux `Wayland` compositor backend (`wp-color-management-v1`, Explicit Sync, Direct Scanout).
    Wayland,
}

/// Active display color space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColorSpace {
    /// Standard dynamic range sRGB.
    Srgb,
    /// Wide color gamut Rec. 2020 with Perceptual Quantizer (HDR10).
    Bt2020Pq,
    /// Extended linear scRGB.
    ScRgb,
}

/// High Dynamic Range capability and runtime state for a display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HdrStatus {
    /// Display or driver does not advertise HDR output support.
    Unsupported,
    /// Display supports HDR, but SDR output is currently active.
    SupportedDisabled,
    /// HDR output is currently active with the advertised peak luminance.
    Enabled {
        /// Peak luminance in nits (cd/m²).
        max_luminance_nits: u32,
    },
}

/// Frame synchronization and scanout features relevant to 165Hz rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncFeatures {
    /// Whether explicit GPU-to-compositor synchronization is enabled.
    pub explicit_sync: bool,
    /// Whether fullscreen surfaces bypass compositing via Direct Scanout.
    pub direct_scanout: bool,
}

/// Metadata describing an attached physical display.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplayInfo {
    /// Stable connector or display identifier (e.g., `DP-1`, `HDMI-A-1`).
    pub id: String,
    /// Human-readable display label.
    pub name: String,
    /// Horizontal resolution in physical pixels.
    pub width_px: u32,
    /// Vertical resolution in physical pixels.
    pub height_px: u32,
    /// Active refresh rate in Hertz.
    pub refresh_rate_hz: u32,
    /// Fractional UI scale percentage (`100..=200`).
    pub scale_percent: u16,
    /// Whether Variable Refresh Rate / Adaptive Sync is active on this display.
    pub vrr_enabled: bool,
    /// SDR content reference brightness in nits when HDR is enabled (`80..=400`).
    pub sdr_brightness_nits: u32,
    /// Horizontal desktop layout position in logical pixels.
    pub position_x: i32,
    /// Vertical desktop layout position in logical pixels.
    pub position_y: i32,
    /// Active color space.
    pub color_space: ColorSpace,
    /// HDR capability and active state.
    pub hdr: HdrStatus,
    /// Low-latency synchronization capabilities.
    pub sync: SyncFeatures,
    /// Indicates whether this display is the primary desktop output.
    pub is_primary: bool,
}

/// OS-isolated display and 4K HDR configuration contract.
pub trait DisplayBackend: Send + Sync {
    /// Returns the underlying display stack kind.
    fn backend_kind(&self) -> DisplayBackendKind;

    /// Lists all detected displays with refresh rate, HDR, and sync capabilities.
    fn list_displays(&self) -> CoreResult<Vec<DisplayInfo>>;

    /// Enables or disables HDR output on the specified display identifier.
    fn set_hdr_enabled(&self, display_id: &str, enabled: bool) -> CoreResult<()>;

    /// Enables or disables Variable Refresh Rate (`VRR` / Adaptive Sync) on a display.
    fn set_vrr_enabled(&self, display_id: &str, enabled: bool) -> CoreResult<()>;

    /// Updates fractional scaling (`100..=200` percent) on a display.
    fn set_scale_percent(&self, display_id: &str, scale_percent: u16) -> CoreResult<()>;

    /// Updates SDR content reference brightness (`nits`) in HDR mode on a display.
    fn set_sdr_brightness_nits(&self, display_id: &str, nits: u32) -> CoreResult<()>;

    /// Updates the target refresh rate in Hz on a display.
    fn set_refresh_rate(&self, display_id: &str, refresh_rate_hz: u32) -> CoreResult<()>;
}

//! Audio backend trait isolating Windows `WASAPI` (dev) and Linux `PipeWire` (production).

use serde::{Deserialize, Serialize};

use crate::error::CoreResult;

/// Identifies which operating system audio engine backs an [`AudioBackend`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioBackendKind {
    /// Windows `WASAPI` / `cpal` development backend.
    Wasapi,
    /// Linux `PipeWire` production backend.
    PipeWire,
    /// Deterministic mock backend used during early Windows development and tests.
    Mock,
}

/// Description of an audio output endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioDevice {
    /// Stable backend-specific device identifier.
    pub id: String,
    /// Human-readable device name.
    pub name: String,
    /// Nominal output sample rate in Hertz.
    pub sample_rate_hz: u32,
    /// Number of audio output channels.
    pub channels: u16,
    /// Indicates whether this endpoint is the active system default.
    pub is_default: bool,
}

/// Playback transport state shared across `Lottus Music`, `MPRIS2`, and system media controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MediaPlaybackState {
    /// No active playback or stream is stopped.
    #[default]
    Stopped,
    /// Audio stream is actively playing.
    Playing,
    /// Playback is paused at the current track position.
    Paused,
}

/// OS-isolated audio output contract used by `Lottus Music` and system audio controls.
pub trait AudioBackend: Send + Sync {
    /// Returns the underlying audio backend engine kind.
    fn backend_kind(&self) -> AudioBackendKind;

    /// Lists available audio output endpoints.
    fn list_output_devices(&self) -> CoreResult<Vec<AudioDevice>>;

    /// Returns the default audio output endpoint, if one is present.
    fn default_output_device(&self) -> CoreResult<Option<AudioDevice>>;
}

//! Linux `PipeWire` audio output sink stub (`#[cfg(target_os = "linux")]`).
//!
//! Full native `PipeWire` stream binding is scheduled for Stage 4.2. Keeping the exact
//! trait boundary here guarantees clean compilation on Arch Linux GitHub Actions.

use std::sync::Arc;

use lottus_core::{AudioBackend, AudioBackendKind, AudioDevice, CoreResult, PlatformError};
use ringbuf::HeapCons;

use crate::error::{MusicError, MusicResult};
use crate::output::{AudioOutputSink, OutputStreamHandle, StreamAtomics};

/// Linux `PipeWire` audio output stub implementing [`AudioBackend`] and [`AudioOutputSink`].
#[derive(Debug, Default)]
pub struct PipeWireOutputSink;

impl AudioBackend for PipeWireOutputSink {
    fn backend_kind(&self) -> AudioBackendKind {
        AudioBackendKind::PipeWire
    }

    fn list_output_devices(&self) -> CoreResult<Vec<AudioDevice>> {
        Err(PlatformError::NotImplemented {
            feature: "pipewire-device-enumeration",
            planned_phase: "Stage 4.2",
        })
    }

    fn default_output_device(&self) -> CoreResult<Option<AudioDevice>> {
        Err(PlatformError::NotImplemented {
            feature: "pipewire-default-device",
            planned_phase: "Stage 4.2",
        })
    }
}

impl AudioOutputSink for PipeWireOutputSink {
    fn open_stream(
        &self,
        _consumer: HeapCons<f32>,
        _atomics: Arc<StreamAtomics>,
    ) -> MusicResult<OutputStreamHandle> {
        Err(MusicError::OutputUnavailable {
            backend: "PipeWire",
            message: "native PipeWire stream output is scheduled for Stage 4.2".to_owned(),
        })
    }
}

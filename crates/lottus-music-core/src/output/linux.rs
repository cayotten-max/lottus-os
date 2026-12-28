//! Native Linux `PipeWire` / `ALSA` Bit-Perfect audio output sink (`#[cfg(target_os = "linux")]`).
//!
//! Uses `cpal 0.18` routed to Linux's default `PipeWire` (`pipewire-alsa`) or `ALSA` audio graph,
//! detects the active `$XDG_RUNTIME_DIR/pipewire-0` socket, negotiates native hardware sample
//! rates (*Bit-Perfect ready*), and degrades cleanly without panicking in headless CI containers.

use std::env;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, SupportedStreamConfig};
use lottus_core::{AudioBackend, AudioBackendKind, AudioDevice, CoreResult};
use ringbuf::HeapCons;
use ringbuf::traits::Consumer;

use crate::error::{MusicError, MusicResult};
use crate::output::{
    AudioOutputSink, OutputStreamConfig, OutputStreamHandle, StreamAtomics,
    negotiate_bit_perfect_rate,
};

/// Probes whether a live `PipeWire` session socket (`$XDG_RUNTIME_DIR/pipewire-0`) exists.
pub fn detect_pipewire_socket() -> Option<PathBuf> {
    let runtime_dir = env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty())?;
    let candidate = PathBuf::from(runtime_dir).join("pipewire-0");
    candidate.exists().then_some(candidate)
}

/// Real Linux `PipeWire` / `ALSA` audio output sink implementing [`AudioBackend`] and [`AudioOutputSink`].
#[derive(Debug, Default)]
pub struct PipeWireOutputSink {
    /// Optional preferred native track sample rate for Bit-Perfect stream negotiation.
    preferred_sample_rate_hz: Option<u32>,
}

impl PipeWireOutputSink {
    /// Creates a new `PipeWire` / `ALSA` output sink with optional Bit-Perfect rate hint.
    pub const fn with_preferred_rate(preferred_sample_rate_hz: Option<u32>) -> Self {
        Self {
            preferred_sample_rate_hz,
        }
    }

    /// Returns `true` when the active Linux desktop session exposes a live `PipeWire` socket.
    pub fn is_pipewire_socket_active() -> bool {
        detect_pipewire_socket().is_some()
    }
}

impl AudioBackend for PipeWireOutputSink {
    fn backend_kind(&self) -> AudioBackendKind {
        AudioBackendKind::PipeWire
    }

    fn list_output_devices(&self) -> CoreResult<Vec<AudioDevice>> {
        let host = cpal::default_host();
        let default_id = host
            .default_output_device()
            .and_then(|dev| dev.id().ok())
            .map(|id| id.to_string());

        let Ok(devices) = host.output_devices() else {
            // Headless container without ALSA/PipeWire cards returns empty cleanly.
            return Ok(Vec::new());
        };

        let mut list = Vec::new();
        for (idx, device) in devices.enumerate() {
            let name = device
                .description()
                .map_or_else(|_| format!("Linux Audio #{idx}"), |d| d.name().to_owned());
            let id = device
                .id()
                .map_or_else(|_| format!("linux-audio-{idx}"), |i| i.to_string());
            let is_default = default_id.as_deref() == Some(id.as_str());
            let (sample_rate_hz, channels) = device
                .default_output_config()
                .map_or((48_000, 2), |cfg| (cfg.sample_rate(), cfg.channels()));

            list.push(AudioDevice {
                id,
                name,
                sample_rate_hz,
                channels,
                is_default,
            });
        }
        Ok(list)
    }

    fn default_output_device(&self) -> CoreResult<Option<AudioDevice>> {
        let host = cpal::default_host();
        let Some(device) = host.default_output_device() else {
            return Ok(None);
        };

        let pw_tag = if Self::is_pipewire_socket_active() {
            "PipeWire"
        } else {
            "ALSA"
        };
        let name = device.description().map_or_else(
            |_| format!("Linux Default Output ({pw_tag})"),
            |d| d.name().to_owned(),
        );
        let id = device
            .id()
            .map_or_else(|_| "pipewire-default".to_owned(), |i| i.to_string());
        let (sample_rate_hz, channels) = device
            .default_output_config()
            .map_or((48_000, 2), |cfg| (cfg.sample_rate(), cfg.channels()));

        Ok(Some(AudioDevice {
            id,
            name,
            sample_rate_hz,
            channels,
            is_default: true,
        }))
    }
}

impl AudioOutputSink for PipeWireOutputSink {
    fn open_stream(
        &self,
        mut consumer: HeapCons<f32>,
        atomics: Arc<StreamAtomics>,
    ) -> MusicResult<OutputStreamHandle> {
        let host = cpal::default_host();
        let backend_name = if Self::is_pipewire_socket_active() {
            "PipeWire"
        } else {
            "ALSA"
        };

        let device = host
            .default_output_device()
            .ok_or_else(|| MusicError::OutputUnavailable {
                backend: backend_name,
                message: "nenhum dispositivo de saída de áudio encontrado (ambiente headless?)"
                    .to_owned(),
            })?;

        let device_name = device.description().map_or_else(
            |_| format!("{backend_name} Default"),
            |d| d.name().to_owned(),
        );

        let supported = select_bit_perfect_config(&device, self.preferred_sample_rate_hz)
            .ok_or_else(|| MusicError::OutputUnavailable {
                backend: backend_name,
                message: "falha ao negociar formato de saída PCM f32".to_owned(),
            })?;

        let sample_rate_hz = supported.sample_rate();
        let channels = supported.channels();
        let stream_config: cpal::StreamConfig = supported.into();
        let ch_count = u64::from(channels.max(1));

        let stream = device
            .build_output_stream(
                stream_config,
                move |output: &mut [f32], _| {
                    if atomics.flush.swap(false, Ordering::AcqRel) {
                        consumer.clear();
                    }
                    if atomics.paused.load(Ordering::Relaxed) {
                        output.fill(0.0);
                        return;
                    }
                    let is_muted = atomics.muted.load(Ordering::Relaxed);
                    let vol = if is_muted {
                        0.0
                    } else {
                        f32::from_bits(atomics.volume_bits.load(Ordering::Relaxed)).clamp(0.0, 1.5)
                    };

                    let popped = consumer.pop_slice(output);
                    if popped < output.len() {
                        output[popped..].fill(0.0);
                    }
                    if (vol - 1.0).abs() > f32::EPSILON {
                        for sample in &mut output[..popped] {
                            *sample = (*sample * vol).clamp(-1.0, 1.0);
                        }
                    }
                    if popped > 0 {
                        let frames = u64::try_from(popped).unwrap_or(0) / ch_count;
                        atomics.played_frames.fetch_add(frames, Ordering::Relaxed);
                    }
                },
                |_err| {},
                None,
            )
            .map_err(|err| MusicError::OutputUnavailable {
                backend: backend_name,
                message: err.to_string(),
            })?;

        stream.play().map_err(|err| MusicError::OutputUnavailable {
            backend: backend_name,
            message: err.to_string(),
        })?;

        Ok(OutputStreamHandle::new(
            OutputStreamConfig {
                device_name: format!("{device_name} ({backend_name})"),
                sample_rate_hz,
                channels,
            },
            Box::new(stream),
        ))
    }
}

fn select_bit_perfect_config(
    device: &cpal::Device,
    preferred_hz: Option<u32>,
) -> Option<SupportedStreamConfig> {
    if let Some(target_hz) = preferred_hz
        && let Ok(configs) = device.supported_output_configs()
    {
        let f32_stereo: Vec<_> = configs
            .filter(|c| c.sample_format() == SampleFormat::F32 && c.channels() >= 2)
            .collect();
        let ranges: Vec<(u32, u32)> = f32_stereo
            .iter()
            .map(|c| (c.min_sample_rate(), c.max_sample_rate()))
            .collect();
        if let Some(best_rate) = negotiate_bit_perfect_rate(target_hz, &ranges)
            && let Some(matched) = f32_stereo
                .into_iter()
                .find_map(|c| c.try_with_sample_rate(best_rate))
        {
            return Some(matched);
        }
    }
    device.default_output_config().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_pipewire_sink_degrades_gracefully_without_audio_hardware() {
        let sink = PipeWireOutputSink::default();
        assert_eq!(sink.backend_kind(), AudioBackendKind::PipeWire);
        let devices = sink
            .list_output_devices()
            .expect("device enumeration must never fail in headless Linux");
        let _default = sink
            .default_output_device()
            .expect("default device check must never fail in headless Linux");
        let _ = devices.len();
    }
}

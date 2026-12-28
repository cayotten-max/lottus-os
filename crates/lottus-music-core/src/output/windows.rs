//! Native Windows `WASAPI` audio output sink via `cpal 0.18` consuming a lock-free `ringbuf`.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use lottus_core::{AudioBackend, AudioBackendKind, AudioDevice, CoreResult, PlatformError};
use ringbuf::HeapCons;
use ringbuf::traits::Consumer;

use crate::error::{MusicError, MusicResult};
use crate::output::{AudioOutputSink, OutputStreamConfig, OutputStreamHandle, StreamAtomics};

/// Windows `WASAPI` (`cpal`) audio backend implementing both [`AudioBackend`] and [`AudioOutputSink`].
#[derive(Debug, Default)]
pub struct WasapiOutputSink;

impl AudioBackend for WasapiOutputSink {
    fn backend_kind(&self) -> AudioBackendKind {
        AudioBackendKind::Wasapi
    }

    fn list_output_devices(&self) -> CoreResult<Vec<AudioDevice>> {
        let host = cpal::default_host();
        let default_id = host
            .default_output_device()
            .and_then(|dev| dev.id().ok())
            .map(|id| id.to_string());

        let devices = host
            .output_devices()
            .map_err(|err| PlatformError::Backend {
                backend: "wasapi-cpal",
                message: err.to_string(),
            })?;

        let mut list = Vec::new();
        for (idx, device) in devices.enumerate() {
            let name = device
                .description()
                .map_or_else(|_| format!("WASAPI Device #{idx}"), |d| d.name().to_owned());
            let id = device
                .id()
                .map_or_else(|_| format!("wasapi-{idx}"), |i| i.to_string());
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

        let name = device.description().map_or_else(
            |_| "Windows Default Output".to_owned(),
            |d| d.name().to_owned(),
        );
        let id = device
            .id()
            .map_or_else(|_| "wasapi-default".to_owned(), |i| i.to_string());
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

impl AudioOutputSink for WasapiOutputSink {
    fn open_stream(
        &self,
        mut consumer: HeapCons<f32>,
        atomics: Arc<StreamAtomics>,
    ) -> MusicResult<OutputStreamHandle> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| MusicError::OutputUnavailable {
                backend: "WASAPI",
                message: "no default audio output device found".to_owned(),
            })?;

        let device_name = device
            .description()
            .map_or_else(|_| "WASAPI Default".to_owned(), |d| d.name().to_owned());

        let supported =
            device
                .default_output_config()
                .map_err(|err| MusicError::OutputUnavailable {
                    backend: "WASAPI",
                    message: err.to_string(),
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
                backend: "WASAPI",
                message: err.to_string(),
            })?;

        stream.play().map_err(|err| MusicError::OutputUnavailable {
            backend: "WASAPI",
            message: err.to_string(),
        })?;

        Ok(OutputStreamHandle::new(
            OutputStreamConfig {
                device_name,
                sample_rate_hz,
                channels,
            },
            Box::new(stream),
        ))
    }
}

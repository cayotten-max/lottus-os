//! OS-isolated audio output sink boundary extending `lottus_core::AudioBackend`.

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "windows")]
pub mod windows;

use std::any::Any;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

use lottus_core::{AudioBackend, AudioBackendKind, AudioDevice, CoreResult};
use ringbuf::HeapCons;
use ringbuf::traits::Consumer;

use crate::error::MusicResult;

/// Active output stream configuration reported by the hardware backend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputStreamConfig {
    /// Active output device display name.
    pub device_name: String,
    /// Hardware sample rate in Hz.
    pub sample_rate_hz: u32,
    /// Hardware channel count.
    pub channels: u16,
}

/// RAII handle keeping the OS audio stream alive until dropped.
pub struct OutputStreamHandle {
    config: OutputStreamConfig,
    _keep_alive: Box<dyn Any + Send>,
}

impl OutputStreamHandle {
    /// Creates an [`OutputStreamHandle`] owning an opaque backend stream token.
    pub fn new(config: OutputStreamConfig, keep_alive: Box<dyn Any + Send>) -> Self {
        Self {
            config,
            _keep_alive: keep_alive,
        }
    }

    /// Returns the active hardware [`OutputStreamConfig`].
    pub const fn config(&self) -> &OutputStreamConfig {
        &self.config
    }
}

/// Lock-free atomic telemetry and transport controls shared with the real-time audio callback.
#[derive(Debug)]
pub struct StreamAtomics {
    /// Linear volume encoded via `f32::to_bits`.
    pub volume_bits: AtomicU32,
    /// Muted flag.
    pub muted: AtomicBool,
    /// Paused flag.
    pub paused: AtomicBool,
    /// One-shot flag instructing the consumer callback to discard buffered stale PCM.
    pub flush: AtomicBool,
    /// Total frames consumed since the last load/seek.
    pub played_frames: AtomicU64,
}

impl Default for StreamAtomics {
    fn default() -> Self {
        Self {
            volume_bits: AtomicU32::new(0.85_f32.to_bits()),
            muted: AtomicBool::new(false),
            paused: AtomicBool::new(true),
            flush: AtomicBool::new(false),
            played_frames: AtomicU64::new(0),
        }
    }
}

/// OS-isolated real-time audio output sink built on top of [`lottus_core::AudioBackend`].
pub trait AudioOutputSink: AudioBackend + Send + Sync {
    /// Opens a real-time audio stream draining `consumer` lock-free.
    fn open_stream(
        &self,
        consumer: HeapCons<f32>,
        atomics: Arc<StreamAtomics>,
    ) -> MusicResult<OutputStreamHandle>;
}

/// Negotiates a Bit-Perfect target sample rate from hardware `(min_hz, max_hz)` ranges.
///
/// Prefers an exact match for `preferred_hz`, falling back to `48_000 Hz`, then `44_100 Hz`,
/// then the highest supported range ceiling.
pub fn negotiate_bit_perfect_rate(preferred_hz: u32, ranges: &[(u32, u32)]) -> Option<u32> {
    if ranges.is_empty() {
        return None;
    }

    for candidate in [preferred_hz, 48_000, 44_100] {
        if candidate > 0
            && ranges
                .iter()
                .any(|&(min_hz, max_hz)| min_hz <= candidate && candidate <= max_hz)
        {
            return Some(candidate);
        }
    }

    ranges.iter().map(|&(_, max_hz)| max_hz).max()
}

/// Creates the platform-native [`AudioOutputSink`] (`WASAPI` on Windows, `PipeWire`/`ALSA` on Linux).
pub fn default_output_sink() -> Box<dyn AudioOutputSink> {
    #[cfg(target_os = "windows")]
    {
        Box::new(windows::WasapiOutputSink)
    }

    #[cfg(target_os = "linux")]
    {
        Box::new(linux::PipeWireOutputSink::default())
    }
}

/// Headless virtual audio sink for deterministic unit tests and environments without speakers.
#[derive(Debug, Clone, Copy)]
pub struct NullOutputSink {
    /// Simulated output sample rate in Hz.
    pub sample_rate_hz: u32,
    /// Simulated output channels.
    pub channels: u16,
}

impl Default for NullOutputSink {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            channels: 2,
        }
    }
}

impl AudioBackend for NullOutputSink {
    fn backend_kind(&self) -> AudioBackendKind {
        AudioBackendKind::Mock
    }

    fn list_output_devices(&self) -> CoreResult<Vec<AudioDevice>> {
        Ok(vec![AudioDevice {
            id: "null-virtual".to_owned(),
            name: "Virtual Null Sink (Headless)".to_owned(),
            sample_rate_hz: self.sample_rate_hz,
            channels: self.channels,
            is_default: true,
        }])
    }

    fn default_output_device(&self) -> CoreResult<Option<AudioDevice>> {
        Ok(self.list_output_devices()?.into_iter().next())
    }
}

struct NullDrainGuard {
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl Drop for NullDrainGuard {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl AudioOutputSink for NullOutputSink {
    fn open_stream(
        &self,
        mut consumer: HeapCons<f32>,
        atomics: Arc<StreamAtomics>,
    ) -> MusicResult<OutputStreamHandle> {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let ch = usize::from(self.channels.max(1));
        let frames_per_tick = usize::try_from(self.sample_rate_hz / 100).unwrap_or(480);

        let handle = thread::Builder::new()
            .name("lottus-null-sink".to_owned())
            .spawn(move || {
                let mut scratch = vec![0.0_f32; frames_per_tick * ch];
                while !stop_flag.load(Ordering::Relaxed) {
                    if atomics.flush.swap(false, Ordering::AcqRel) {
                        consumer.clear();
                    }
                    if !atomics.paused.load(Ordering::Relaxed) {
                        let popped = consumer.pop_slice(&mut scratch);
                        if popped > 0 {
                            let frames = u64::try_from(popped / ch).unwrap_or(0);
                            atomics.played_frames.fetch_add(frames, Ordering::Relaxed);
                        }
                    }
                    thread::sleep(Duration::from_millis(10));
                }
            })
            .ok();

        Ok(OutputStreamHandle::new(
            OutputStreamConfig {
                device_name: "Virtual Null Sink (Headless)".to_owned(),
                sample_rate_hz: self.sample_rate_hz,
                channels: self.channels,
            },
            Box::new(NullDrainGuard { stop, handle }),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bit_perfect_rate_negotiation_prefers_exact_native_rate() {
        let hi_res_dac = [(44_100, 192_000)];
        assert_eq!(
            negotiate_bit_perfect_rate(96_000, &hi_res_dac),
            Some(96_000)
        );
        assert_eq!(
            negotiate_bit_perfect_rate(44_100, &hi_res_dac),
            Some(44_100)
        );

        let fixed_48k = [(48_000, 48_000)];
        assert_eq!(negotiate_bit_perfect_rate(96_000, &fixed_48k), Some(48_000));
        assert_eq!(negotiate_bit_perfect_rate(48_000, &[]), None);
    }
}

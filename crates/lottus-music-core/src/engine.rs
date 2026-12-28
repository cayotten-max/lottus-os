//! Dedicated lock-free ring-buffer audio engine (`symphonia` thread -> `ringbuf` -> OS sink).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, RwLock};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use lottus_core::{AudioBackendKind, MediaPlaybackState};
use ringbuf::HeapRb;
use ringbuf::traits::{Observer, Producer, Split};

use crate::controls::{MediaControlsBackend, default_media_controls};
use crate::decoder::{SymphoniaTrackDecoder, adapt_pcm_to_output};
use crate::output::{
    AudioOutputSink, NullOutputSink, OutputStreamConfig, OutputStreamHandle, StreamAtomics,
    default_output_sink,
};
use crate::track::{TrackMetadata, replay_gain_linear};

/// Lock-free ring buffer capacity in seconds of stereo audio (~1.2s at 48kHz).
const RING_BUFFER_SECONDS: usize = 2;

/// Source loaded into the dedicated decode thread.
#[derive(Debug, Clone)]
pub enum AudioSource {
    /// Audio file on disk.
    File(PathBuf),
    /// In-memory audio bytes (used by tests and built-in demo tone).
    Memory {
        /// Encoded file bytes (e.g., WAV/FLAC/MP3).
        bytes: Vec<u8>,
        /// Optional extension hint (e.g., `"wav"`).
        extension_hint: Option<String>,
    },
}

/// Non-blocking snapshot of live playback telemetry read by the UI thread.
#[derive(Debug, Clone)]
pub struct EngineSnapshot {
    /// Active playback transport state.
    pub state: MediaPlaybackState,
    /// Current playback position.
    pub position: Duration,
    /// Duration of the loaded track.
    pub duration: Duration,
    /// Normalized linear volume (`0.0..=1.0`).
    pub volume: f32,
    /// Whether output is muted.
    pub muted: bool,
    /// Whether `ReplayGain` loudness normalization is enabled.
    pub normalize_replay_gain: bool,
    /// Active output backend kind (`Wasapi`, `PipeWire`, `Mock`).
    pub backend_kind: AudioBackendKind,
    /// Active hardware output device display name.
    pub output_device: String,
    /// Active hardware output sample rate in Hz.
    pub output_sample_rate_hz: u32,
    /// Monotonic counter incremented every time a track reaches natural EOF.
    pub finished_seq: u64,
    /// Most recent decode or output error, if any.
    pub last_error: Option<String>,
}

enum EngineCommand {
    Load {
        source: AudioSource,
        replay_gain_db: Option<f32>,
        autoplay: bool,
    },
    Play,
    Pause,
    Stop,
    Seek(Duration),
    SetNormalize(bool),
    Shutdown,
}

#[derive(Debug)]
struct SharedEngineState {
    playback_state: RwLock<MediaPlaybackState>,
    duration_ms: AtomicU64,
    base_position_ms: AtomicU64,
    atomics: Arc<StreamAtomics>,
    normalize_replay_gain: AtomicBool,
    finished_seq: AtomicU64,
    last_error: RwLock<Option<String>>,
    output_config: OutputStreamConfig,
    backend_kind: AudioBackendKind,
}

impl SharedEngineState {
    fn snapshot(&self) -> EngineSnapshot {
        let state = self
            .playback_state
            .read()
            .map_or(MediaPlaybackState::Stopped, |g| *g);
        let sr = u64::from(self.output_config.sample_rate_hz.max(1));
        let played_ms = self
            .atomics
            .played_frames
            .load(Ordering::Relaxed)
            .saturating_mul(1_000)
            / sr;
        let base_ms = self.base_position_ms.load(Ordering::Relaxed);
        let duration_ms = self.duration_ms.load(Ordering::Relaxed);
        let pos_ms = if duration_ms > 0 {
            base_ms.saturating_add(played_ms).min(duration_ms)
        } else {
            base_ms.saturating_add(played_ms)
        };

        EngineSnapshot {
            state,
            position: Duration::from_millis(pos_ms),
            duration: Duration::from_millis(duration_ms),
            volume: f32::from_bits(self.atomics.volume_bits.load(Ordering::Relaxed)),
            muted: self.atomics.muted.load(Ordering::Relaxed),
            normalize_replay_gain: self.normalize_replay_gain.load(Ordering::Relaxed),
            backend_kind: self.backend_kind,
            output_device: self.output_config.device_name.clone(),
            output_sample_rate_hz: self.output_config.sample_rate_hz,
            finished_seq: self.finished_seq.load(Ordering::Relaxed),
            last_error: self.last_error.read().ok().and_then(|g| g.clone()),
        }
    }

    fn set_state(&self, state: MediaPlaybackState) {
        if let Ok(mut guard) = self.playback_state.write() {
            *guard = state;
        }
    }

    fn set_error(&self, err: Option<String>) {
        if let Ok(mut guard) = self.last_error.write() {
            *guard = err;
        }
    }

    fn request_ring_flush(&self) {
        self.atomics.flush.store(true, Ordering::Release);
        for _ in 0..10 {
            if !self.atomics.flush.load(Ordering::Acquire) {
                break;
            }
            thread::sleep(Duration::from_millis(3));
        }
    }
}

/// Non-blocking multi-threaded audio playback engine feeding an OS output sink via `ringbuf`.
pub struct AudioEngine {
    tx: Sender<EngineCommand>,
    shared: Arc<SharedEngineState>,
    controls: Box<dyn MediaControlsBackend>,
    _stream: OutputStreamHandle,
    worker: Option<JoinHandle<()>>,
}

impl AudioEngine {
    /// Starts the engine using the OS-native output sink (`WASAPI` on Windows, `PipeWire` on Linux),
    /// falling back gracefully to [`NullOutputSink`] if no audio device is attached.
    pub fn start_default() -> Self {
        let sink = default_output_sink();
        Self::start_with_sink(sink.as_ref())
    }

    /// Starts the engine with a headless [`NullOutputSink`] (ideal for automated tests).
    pub fn start_headless() -> Self {
        let sink = NullOutputSink::default();
        Self::start_with_sink(&sink)
    }

    /// Starts the engine connected to an explicit [`AudioOutputSink`].
    pub fn start_with_sink(sink: &dyn AudioOutputSink) -> Self {
        let atomics = Arc::new(StreamAtomics::default());

        // Pre-allocate ring buffer sized for ~2s of stereo 96kHz audio to prevent underruns.
        let rb_capacity = 96_000 * 2 * RING_BUFFER_SECONDS;
        let rb = HeapRb::<f32>::new(rb_capacity);
        let (producer, consumer) = rb.split();

        match sink.open_stream(consumer, Arc::clone(&atomics)) {
            Ok(stream) => Self::finish_start(producer, stream, sink.backend_kind(), None, atomics),
            Err(err) => {
                // Re-create ring buffer & attach headless sink so engine still runs safely.
                let fallback_rb = HeapRb::<f32>::new(rb_capacity);
                let (fb_prod, fb_cons) = fallback_rb.split();
                let null_sink = NullOutputSink::default();
                let handle = null_sink
                    .open_stream(fb_cons, Arc::clone(&atomics))
                    .expect("null audio sink must always open");
                Self::finish_start(
                    fb_prod,
                    handle,
                    AudioBackendKind::Mock,
                    Some(err.to_string()),
                    atomics,
                )
            }
        }
    }

    fn finish_start(
        producer: ringbuf::HeapProd<f32>,
        stream: OutputStreamHandle,
        backend_kind: AudioBackendKind,
        init_err: Option<String>,
        atomics: Arc<StreamAtomics>,
    ) -> Self {
        let output_config = stream.config().clone();
        let shared = Arc::new(SharedEngineState {
            playback_state: RwLock::new(MediaPlaybackState::Stopped),
            duration_ms: AtomicU64::new(0),
            base_position_ms: AtomicU64::new(0),
            atomics,
            normalize_replay_gain: AtomicBool::new(true),
            finished_seq: AtomicU64::new(0),
            last_error: RwLock::new(init_err),
            output_config: output_config.clone(),
            backend_kind,
        });

        let (tx, rx) = mpsc::channel();
        let worker_shared = Arc::clone(&shared);
        let worker = thread::Builder::new()
            .name("lottus-audio-decode".to_owned())
            .spawn(move || decode_thread_loop(&rx, producer, &worker_shared, &output_config))
            .ok();

        Self {
            tx,
            shared,
            controls: default_media_controls(),
            _stream: stream,
            worker,
        }
    }

    /// Loads a track from disk (or memory) onto the dedicated decode thread.
    pub fn load_track(&self, track: &TrackMetadata, source: AudioSource, autoplay: bool) {
        self.controls.update_track(Some(track));
        self.controls.update_playback_state(if autoplay {
            MediaPlaybackState::Playing
        } else {
            MediaPlaybackState::Paused
        });
        let _ = self.tx.send(EngineCommand::Load {
            source,
            replay_gain_db: track.replay_gain_db,
            autoplay,
        });
    }

    /// Starts or resumes playback immediately.
    pub fn play(&self) {
        self.controls
            .update_playback_state(MediaPlaybackState::Playing);
        let _ = self.tx.send(EngineCommand::Play);
    }

    /// Pauses playback immediately.
    pub fn pause(&self) {
        self.controls
            .update_playback_state(MediaPlaybackState::Paused);
        let _ = self.tx.send(EngineCommand::Pause);
    }

    /// Stops playback and clears the current decoder.
    pub fn stop(&self) {
        self.controls.update_track(None);
        self.controls
            .update_playback_state(MediaPlaybackState::Stopped);
        let _ = self.tx.send(EngineCommand::Stop);
    }

    /// Requests an accurate seek to `position`.
    pub fn seek(&self, position: Duration) {
        self.controls.update_position(position);
        let _ = self.tx.send(EngineCommand::Seek(position));
    }

    /// Sets linear output volume (`0.0..=1.0`) atomically without locking.
    pub fn set_volume(&self, volume: f32) {
        let clamped = volume.clamp(0.0, 1.0);
        self.shared
            .atomics
            .volume_bits
            .store(clamped.to_bits(), Ordering::Relaxed);
    }

    /// Sets mute state atomically without locking.
    pub fn set_muted(&self, muted: bool) {
        self.shared.atomics.muted.store(muted, Ordering::Relaxed);
    }

    /// Toggles mute state and returns the new value.
    pub fn toggle_mute(&self) -> bool {
        let next = !self.shared.atomics.muted.load(Ordering::Relaxed);
        self.shared.atomics.muted.store(next, Ordering::Relaxed);
        next
    }

    /// Enables or disables `ReplayGain` loudness normalization.
    pub fn set_normalize_replay_gain(&self, enabled: bool) {
        self.shared
            .normalize_replay_gain
            .store(enabled, Ordering::Relaxed);
        let _ = self.tx.send(EngineCommand::SetNormalize(enabled));
    }

    /// Returns an instantaneous non-blocking [`EngineSnapshot`] for the UI thread.
    pub fn snapshot(&self) -> EngineSnapshot {
        let snap = self.shared.snapshot();
        self.controls.update_position(snap.position);
        snap
    }

    /// Returns the active desktop media controls backend name.
    pub fn media_controls_backend(&self) -> &'static str {
        self.controls.backend_name()
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        let _ = self.tx.send(EngineCommand::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

struct ActiveDecodeSession {
    decoder: SymphoniaTrackDecoder,
    replay_gain_db: Option<f32>,
    pending_pcm: Vec<f32>,
    pending_offset: usize,
    eof_reached: bool,
}

fn handle_engine_command(
    cmd: EngineCommand,
    session: &mut Option<ActiveDecodeSession>,
    normalize: &mut bool,
    shared: &SharedEngineState,
) -> bool {
    match cmd {
        EngineCommand::Shutdown => return false,
        EngineCommand::Load {
            source,
            replay_gain_db,
            autoplay,
        } => {
            shared.atomics.paused.store(true, Ordering::Relaxed);
            shared.request_ring_flush();
            shared.atomics.played_frames.store(0, Ordering::Relaxed);
            shared.base_position_ms.store(0, Ordering::Relaxed);
            shared.set_error(None);

            let opened = match source {
                AudioSource::File(path) => SymphoniaTrackDecoder::open_path(&path),
                AudioSource::Memory {
                    bytes,
                    extension_hint,
                } => SymphoniaTrackDecoder::open_bytes(bytes, extension_hint.as_deref()),
            };

            match opened {
                Ok(decoder) => {
                    let dur_ms = u64::try_from(decoder.duration().as_millis()).unwrap_or(u64::MAX);
                    shared.duration_ms.store(dur_ms, Ordering::Relaxed);
                    *session = Some(ActiveDecodeSession {
                        decoder,
                        replay_gain_db,
                        pending_pcm: Vec::new(),
                        pending_offset: 0,
                        eof_reached: false,
                    });
                    if autoplay {
                        shared.atomics.paused.store(false, Ordering::Relaxed);
                        shared.set_state(MediaPlaybackState::Playing);
                    } else {
                        shared.atomics.paused.store(true, Ordering::Relaxed);
                        shared.set_state(MediaPlaybackState::Paused);
                    }
                }
                Err(err) => {
                    *session = None;
                    shared.duration_ms.store(0, Ordering::Relaxed);
                    shared.set_state(MediaPlaybackState::Stopped);
                    shared.set_error(Some(err.to_string()));
                }
            }
        }
        EngineCommand::Play => {
            if session.is_some() {
                shared.atomics.paused.store(false, Ordering::Relaxed);
                shared.set_state(MediaPlaybackState::Playing);
            }
        }
        EngineCommand::Pause => {
            shared.atomics.paused.store(true, Ordering::Relaxed);
            if session.is_some() {
                shared.set_state(MediaPlaybackState::Paused);
            }
        }
        EngineCommand::Stop => {
            shared.atomics.paused.store(true, Ordering::Relaxed);
            shared.request_ring_flush();
            shared.atomics.played_frames.store(0, Ordering::Relaxed);
            shared.base_position_ms.store(0, Ordering::Relaxed);
            shared.duration_ms.store(0, Ordering::Relaxed);
            shared.set_state(MediaPlaybackState::Stopped);
            *session = None;
        }
        EngineCommand::Seek(target) => {
            if let Some(active) = session.as_mut() {
                let was_paused = shared.atomics.paused.load(Ordering::Relaxed);
                shared.atomics.paused.store(true, Ordering::Relaxed);
                shared.request_ring_flush();
                match active.decoder.seek(target) {
                    Ok(pos) => {
                        active.pending_pcm.clear();
                        active.pending_offset = 0;
                        active.eof_reached = false;
                        let ms = u64::try_from(pos.as_millis()).unwrap_or(u64::MAX);
                        shared.base_position_ms.store(ms, Ordering::Relaxed);
                        shared.atomics.played_frames.store(0, Ordering::Relaxed);
                    }
                    Err(err) => shared.set_error(Some(err.to_string())),
                }
                shared.atomics.paused.store(was_paused, Ordering::Relaxed);
            }
        }
        EngineCommand::SetNormalize(enabled) => {
            *normalize = enabled;
        }
    }
    true
}

fn decode_thread_loop(
    rx: &mpsc::Receiver<EngineCommand>,
    mut producer: ringbuf::HeapProd<f32>,
    shared: &SharedEngineState,
    output_cfg: &OutputStreamConfig,
) {
    let mut session: Option<ActiveDecodeSession> = None;
    let mut normalize = shared.normalize_replay_gain.load(Ordering::Relaxed);
    let mut adapted_scratch = Vec::with_capacity(8192);

    loop {
        // Drain pending commands promptly (blocking only when nothing is actively playing).
        let is_playing = !shared.atomics.paused.load(Ordering::Relaxed) && session.is_some();
        let next_cmd = if is_playing {
            rx.try_recv().ok()
        } else {
            match rx.recv() {
                Ok(cmd) => Some(cmd),
                Err(_) => break,
            }
        };

        if let Some(cmd) = next_cmd {
            if !handle_engine_command(cmd, &mut session, &mut normalize, shared) {
                break;
            }
            continue;
        }

        let Some(active) = session.as_mut() else {
            continue;
        };

        if shared.atomics.paused.load(Ordering::Relaxed) {
            continue;
        }

        // Push pending decoded samples into the lock-free ring buffer.
        if active.pending_offset < active.pending_pcm.len() {
            let pushed = producer.push_slice(&active.pending_pcm[active.pending_offset..]);
            active.pending_offset += pushed;
            if active.pending_offset < active.pending_pcm.len() {
                thread::sleep(Duration::from_millis(4));
                continue;
            }
            active.pending_pcm.clear();
            active.pending_offset = 0;
        }

        if active.eof_reached {
            if producer.occupied_len() == 0 {
                shared.atomics.paused.store(true, Ordering::Relaxed);
                shared.set_state(MediaPlaybackState::Stopped);
                shared.finished_seq.fetch_add(1, Ordering::Relaxed);
                session = None;
            } else {
                thread::sleep(Duration::from_millis(8));
            }
            continue;
        }

        // Only decode ahead if ring buffer has comfortable room.
        if producer.vacant_len() < 4_096 {
            thread::sleep(Duration::from_millis(5));
            continue;
        }

        let src_channels = active.decoder.channels();
        let src_rate = active.decoder.sample_rate_hz();
        let gain = replay_gain_linear(active.replay_gain_db, normalize);

        match active.decoder.next_packet_samples() {
            Ok(Some(raw)) => {
                adapt_pcm_to_output(
                    raw,
                    src_channels,
                    src_rate,
                    output_cfg.channels,
                    output_cfg.sample_rate_hz,
                    gain,
                    &mut adapted_scratch,
                );
                let pushed = producer.push_slice(&adapted_scratch);
                if pushed < adapted_scratch.len() {
                    active.pending_pcm.clear();
                    active
                        .pending_pcm
                        .extend_from_slice(&adapted_scratch[pushed..]);
                    active.pending_offset = 0;
                }
            }
            Ok(None) => {
                active.eof_reached = true;
            }
            Err(err) => {
                shared.set_error(Some(err.to_string()));
                active.eof_reached = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decoder::generate_synthetic_wav_bytes;

    #[test]
    fn headless_engine_plays_seeks_pauses_and_finishes_synthetic_wav() {
        let engine = AudioEngine::start_headless();
        let wav = generate_synthetic_wav_bytes(48_000, 2, 440.0, 0.25);
        let track = TrackMetadata::fallback_from_path(PathBuf::from("synthetic.wav"));

        engine.load_track(
            &track,
            AudioSource::Memory {
                bytes: wav,
                extension_hint: Some("wav".to_owned()),
            },
            true,
        );

        // Wait briefly for decode thread to load and start playing.
        for _ in 0..40 {
            let snap = engine.snapshot();
            if snap.state == MediaPlaybackState::Playing && snap.duration.as_millis() >= 200 {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }

        let playing = engine.snapshot();
        assert_eq!(playing.state, MediaPlaybackState::Playing);
        assert!(playing.duration.as_millis() >= 200);

        engine.set_volume(0.6);
        assert!((engine.snapshot().volume - 0.6).abs() < 0.01);

        assert!(engine.toggle_mute());
        assert!(engine.snapshot().muted);

        engine.pause();
        for _ in 0..20 {
            if engine.snapshot().state == MediaPlaybackState::Paused {
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(engine.snapshot().state, MediaPlaybackState::Paused);

        engine.seek(Duration::from_millis(100));
        engine.play();

        for _ in 0..80 {
            if engine.snapshot().finished_seq >= 1 {
                break;
            }
            thread::sleep(Duration::from_millis(15));
        }
        assert!(engine.snapshot().finished_seq >= 1);
    }
}

//! Pure-Rust audio decoding via `symphonia 0.6` with linear resampling and precise seeking.

use std::fs::File;
use std::io::Cursor;
use std::path::Path;
use std::time::Duration;

use symphonia::core::audio::sample::Sample;
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::{Duration as SymphoniaDuration, Time};

use crate::error::{MusicError, MusicResult};

/// Opened audio stream backed by `symphonia` ready to yield interleaved `f32` packets.
pub struct SymphoniaTrackDecoder {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    sample_rate_hz: u32,
    channels: u16,
    duration: Duration,
    scratch: Vec<f32>,
}

impl SymphoniaTrackDecoder {
    /// Opens an audio file from disk using `symphonia` default format & codec registries.
    pub fn open_path(path: &Path) -> MusicResult<Self> {
        let file = File::open(path).map_err(|source| MusicError::Io {
            path: path.to_path_buf(),
            source,
        })?;

        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }

        Self::open_source(Box::new(file), &hint)
    }

    /// Opens an in-memory audio buffer (useful for unit tests and embedded demo tones).
    pub fn open_bytes(bytes: Vec<u8>, extension_hint: Option<&str>) -> MusicResult<Self> {
        let mut hint = Hint::new();
        if let Some(ext) = extension_hint {
            hint.with_extension(ext);
        }

        Self::open_source(Box::new(Cursor::new(bytes)), &hint)
    }

    fn open_source(source: Box<dyn MediaSource>, hint: &Hint) -> MusicResult<Self> {
        let mss = MediaSourceStream::new(source, MediaSourceStreamOptions::default());
        let fmt_opts = FormatOptions::default();
        let meta_opts = MetadataOptions::default();
        let dec_opts = AudioDecoderOptions::default();

        let format = symphonia::default::get_probe()
            .probe(hint, mss, fmt_opts, meta_opts)
            .map_err(|err| MusicError::Decode(err.to_string()))?;

        let track = format
            .default_track(TrackType::Audio)
            .ok_or_else(|| MusicError::Decode("no default audio track found".to_owned()))?;

        let track_id = track.id;
        let audio_params = track
            .codec_params
            .as_ref()
            .and_then(|p| p.audio())
            .ok_or_else(|| MusicError::Decode("missing audio codec parameters".to_owned()))?;

        let sample_rate_hz = audio_params.sample_rate.unwrap_or(44_100);
        let channels = audio_params
            .channels
            .as_ref()
            .map_or(2, |ch| u16::try_from(ch.count()).unwrap_or(2));

        let duration = track
            .num_frames
            .zip(track.time_base)
            .and_then(|(frames, tb)| tb.calc_duration(SymphoniaDuration::new(frames)))
            .map_or(Duration::ZERO, |time| {
                Duration::from_secs_f64(time.as_secs_f64().max(0.0))
            });

        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(audio_params, &dec_opts)
            .map_err(|err| MusicError::Decode(err.to_string()))?;

        Ok(Self {
            format,
            decoder,
            track_id,
            sample_rate_hz,
            channels: channels.max(1),
            duration,
            scratch: Vec::new(),
        })
    }

    /// Returns the source track sample rate in Hz.
    pub const fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    /// Returns the source track channel count.
    pub const fn channels(&self) -> u16 {
        self.channels
    }

    /// Returns the track duration estimated from container headers.
    pub const fn duration(&self) -> Duration {
        self.duration
    }

    /// Seeks accurately to `position` and resets decoder state.
    pub fn seek(&mut self, position: Duration) -> MusicResult<Duration> {
        let secs = i64::try_from(position.as_secs()).unwrap_or(i64::MAX);
        let time = Time::try_new(secs, position.subsec_nanos())
            .ok_or_else(|| MusicError::Decode("seek position out of range".to_owned()))?;
        let seek_to = SeekTo::Time {
            time,
            track_id: Some(self.track_id),
        };

        let _ = self
            .format
            .seek(SeekMode::Accurate, seek_to)
            .map_err(|err| MusicError::Decode(format!("seek failed: {err}")))?;
        self.decoder.reset();
        Ok(position)
    }

    /// Decodes the next audio packet into interleaved `f32` samples (`None` at clean EOF).
    pub fn next_packet_samples(&mut self) -> MusicResult<Option<&[f32]>> {
        loop {
            let Some(packet) = self
                .format
                .next_packet()
                .map_err(|err| MusicError::Decode(err.to_string()))?
            else {
                return Ok(None);
            };

            if packet.track_id != self.track_id {
                continue;
            }

            match self.decoder.decode(&packet) {
                Ok(audio_buf) => {
                    let count = audio_buf.samples_interleaved();
                    if count == 0 {
                        continue;
                    }
                    self.scratch.resize(count, f32::MID);
                    audio_buf.copy_to_slice_interleaved(&mut self.scratch);
                    return Ok(Some(&self.scratch));
                }
                Err(SymphoniaError::DecodeError(_)) => {
                    // Recover gracefully from corrupted frames in streams.
                }
                Err(err) => return Err(MusicError::Decode(err.to_string())),
            }
        }
    }
}

/// Adapts decoded interleaved PCM samples to the target output channel count and sample rate.
pub fn adapt_pcm_to_output(
    input: &[f32],
    src_channels: u16,
    src_rate_hz: u32,
    dst_channels: u16,
    dst_rate_hz: u32,
    gain: f32,
    out: &mut Vec<f32>,
) {
    out.clear();
    let src_ch = usize::from(src_channels.max(1));
    let dst_ch = usize::from(dst_channels.max(1));
    let src_frames = input.len() / src_ch;
    if src_frames == 0 {
        return;
    }

    if src_rate_hz == dst_rate_hz || src_rate_hz == 0 || dst_rate_hz == 0 {
        out.reserve(src_frames * dst_ch);
        for frame in 0..src_frames {
            push_adapted_frame(input, frame, src_ch, dst_ch, gain, out);
        }
        return;
    }

    let ratio = f64::from(src_rate_hz) / f64::from(dst_rate_hz);
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let dst_frames = ((src_frames as f64) / ratio).round().max(1.0) as usize;
    out.reserve(dst_frames * dst_ch);

    for out_idx in 0..dst_frames {
        #[allow(clippy::cast_precision_loss)]
        let src_pos = (out_idx as f64) * ratio;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let i0 = (src_pos.floor() as usize).min(src_frames - 1);
        let i1 = (i0 + 1).min(src_frames - 1);
        #[allow(clippy::cast_possible_truncation)]
        let frac = (src_pos - src_pos.floor()) as f32;

        for ch in 0..dst_ch {
            let s0 = sample_for_channel(input, i0, src_ch, ch);
            let s1 = sample_for_channel(input, i1, src_ch, ch);
            let sample = (s0 + (s1 - s0) * frac) * gain;
            out.push(sample.clamp(-1.0, 1.0));
        }
    }
}

fn push_adapted_frame(
    input: &[f32],
    frame: usize,
    src_ch: usize,
    dst_ch: usize,
    gain: f32,
    out: &mut Vec<f32>,
) {
    for ch in 0..dst_ch {
        let sample = sample_for_channel(input, frame, src_ch, ch) * gain;
        out.push(sample.clamp(-1.0, 1.0));
    }
}

fn sample_for_channel(input: &[f32], frame: usize, src_ch: usize, dst_channel: usize) -> f32 {
    let base = frame * src_ch;
    if src_ch == 1 {
        input[base]
    } else if dst_channel < src_ch {
        input[base + dst_channel]
    } else {
        input[base + (dst_channel % src_ch)]
    }
}

/// Generates a clean synthetic 16-bit PCM WAV file in memory containing a soft musical chord
/// (for zero-dependency unit tests and instant audio output testing).
pub fn generate_synthetic_wav_bytes(
    sample_rate_hz: u32,
    channels: u16,
    base_freq_hz: f32,
    duration_secs: f32,
) -> Vec<u8> {
    let sr = sample_rate_hz.max(8_000);
    let ch = channels.clamp(1, 2);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let total_frames = ((f64::from(sr) * f64::from(duration_secs.max(0.05))).round()) as u32;
    let data_bytes = total_frames * u32::from(ch) * 2;
    let riff_size = 36 + data_bytes;

    let mut buf = Vec::with_capacity(usize::try_from(44 + data_bytes).unwrap_or(1024));
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&riff_size.to_le_bytes());
    buf.extend_from_slice(b"WAVE");

    // fmt chunk
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&ch.to_le_bytes());
    buf.extend_from_slice(&sr.to_le_bytes());
    let byte_rate = sr * u32::from(ch) * 2;
    buf.extend_from_slice(&byte_rate.to_le_bytes());
    let block_align = ch * 2;
    buf.extend_from_slice(&block_align.to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());

    // data chunk
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());

    for frame in 0..total_frames {
        #[allow(clippy::cast_precision_loss)]
        let t = frame as f32 / sr as f32;
        #[allow(clippy::cast_precision_loss)]
        let progress = frame as f32 / total_frames.max(1) as f32;
        // Soft attack/release envelope so demo audio never pops.
        let env = (progress * 20.0).min(1.0) * ((1.0 - progress) * 20.0).min(1.0);
        let root = (std::f32::consts::TAU * base_freq_hz * t).sin();
        let fifth = (std::f32::consts::TAU * (base_freq_hz * 1.498) * t).sin() * 0.45;
        let sample = ((root + fifth) * 0.25 * env).clamp(-1.0, 1.0);

        #[allow(clippy::cast_possible_truncation)]
        let pcm = (sample * f32::from(i16::MAX)) as i16;
        for _ in 0..ch {
            buf.extend_from_slice(&pcm.to_le_bytes());
        }
    }

    buf
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symphonia_decodes_synthetic_wav_and_supports_accurate_seek() {
        let wav = generate_synthetic_wav_bytes(48_000, 2, 440.0, 0.5);
        let mut decoder =
            SymphoniaTrackDecoder::open_bytes(wav, Some("wav")).expect("WAV decode must open");

        assert_eq!(decoder.sample_rate_hz(), 48_000);
        assert_eq!(decoder.channels(), 2);
        assert!(decoder.duration().as_millis() >= 490);

        let mut total_samples = 0usize;
        while let Some(chunk) = decoder
            .next_packet_samples()
            .expect("packet decode must succeed")
        {
            total_samples += chunk.len();
        }
        assert_eq!(total_samples, 48_000); // 0.5s * 48000 frames * 2 channels

        // Seek back to 0.25s and verify roughly half the samples remain.
        decoder
            .seek(Duration::from_millis(250))
            .expect("seek must succeed");
        let mut after_seek = 0usize;
        while let Some(chunk) = decoder
            .next_packet_samples()
            .expect("post-seek decode must succeed")
        {
            after_seek += chunk.len();
        }
        assert!(after_seek > 20_000 && after_seek <= 28_000);
    }

    #[test]
    fn pcm_resampling_and_channel_adaptation_scale_frame_count() {
        let mono_44k = vec![0.5_f32; 4_410];
        let mut stereo_48k = Vec::new();
        adapt_pcm_to_output(&mono_44k, 1, 44_100, 2, 48_000, 1.0, &mut stereo_48k);

        assert_eq!(stereo_48k.len(), 4_800 * 2);
        assert!((stereo_48k[0] - 0.5).abs() < 0.01);
        assert!((stereo_48k[1] - 0.5).abs() < 0.01);
    }
}

//! Frame-accurate playback controller for animated GIF and WebP sequences.

use std::time::Duration;

use crate::media::{DecodedFrame, PlaybackSpeed};

/// Tracks animated frame index, exact per-frame delay accumulation, pause state, and speed.
#[derive(Debug, Clone)]
pub struct AnimationPlayer {
    delays: Vec<Duration>,
    current_frame: usize,
    elapsed_in_frame: Duration,
    playing: bool,
    speed: PlaybackSpeed,
}

impl AnimationPlayer {
    /// Initializes a player for a slice of decoded frames (auto-plays when `frames.len() > 1`).
    pub fn from_frames(frames: &[DecodedFrame]) -> Self {
        let delays: Vec<Duration> = frames.iter().map(|f| f.delay).collect();
        let is_animated = delays.len() > 1;
        Self {
            delays,
            current_frame: 0,
            elapsed_in_frame: Duration::ZERO,
            playing: is_animated,
            speed: PlaybackSpeed::Normal,
        }
    }

    /// Returns `true` when this media has more than one frame.
    pub fn is_animated(&self) -> bool {
        self.delays.len() > 1
    }

    /// Returns `true` when the animation is actively playing and needs frame ticks.
    pub fn is_playing(&self) -> bool {
        self.is_animated() && self.playing
    }

    /// Returns the zero-based active frame index.
    pub const fn current_frame(&self) -> usize {
        self.current_frame
    }

    /// Returns the total frame count.
    pub fn frame_count(&self) -> usize {
        self.delays.len()
    }

    /// Returns the active [`PlaybackSpeed`].
    pub const fn speed(&self) -> PlaybackSpeed {
        self.speed
    }

    /// Updates the playback speed multiplier (`0.25x` .. `2.0x`).
    pub const fn set_speed(&mut self, speed: PlaybackSpeed) {
        self.speed = speed;
    }

    /// Toggles pause/play for animated media.
    pub fn toggle_play(&mut self) {
        if self.is_animated() {
            self.playing = !self.playing;
        }
    }

    /// Explicitly sets playing state.
    pub fn set_playing(&mut self, playing: bool) {
        if self.is_animated() {
            self.playing = playing;
        }
    }

    /// Steps forward one frame (pausing playback automatically for frame-by-frame inspection).
    pub fn step_next_frame(&mut self) {
        if !self.is_animated() {
            return;
        }
        self.playing = false;
        self.elapsed_in_frame = Duration::ZERO;
        self.current_frame = (self.current_frame + 1) % self.delays.len();
    }

    /// Steps backward one frame (pausing playback automatically for frame-by-frame inspection).
    pub fn step_prev_frame(&mut self) {
        if !self.is_animated() {
            return;
        }
        self.playing = false;
        self.elapsed_in_frame = Duration::ZERO;
        self.current_frame = if self.current_frame == 0 {
            self.delays.len() - 1
        } else {
            self.current_frame - 1
        };
    }

    /// Advances animation playback by `dt`, returning `true` if the active frame changed.
    pub fn advance(&mut self, dt: Duration) -> bool {
        if !self.is_playing() || dt.is_zero() {
            return false;
        }

        let scaled_secs = dt.as_secs_f64() * f64::from(self.speed.factor());
        let scaled_dt = Duration::from_secs_f64(scaled_secs.max(0.0));
        self.elapsed_in_frame = self.elapsed_in_frame.saturating_add(scaled_dt);

        let initial_frame = self.current_frame;
        let mut steps = 0usize;
        while steps < self.delays.len() {
            let target_delay = self
                .delays
                .get(self.current_frame)
                .copied()
                .filter(|d| !d.is_zero())
                .unwrap_or(Duration::from_millis(100));

            if self.elapsed_in_frame >= target_delay {
                self.elapsed_in_frame = self.elapsed_in_frame.saturating_sub(target_delay);
                self.current_frame = (self.current_frame + 1) % self.delays.len();
                steps += 1;
            } else {
                break;
            }
        }

        self.current_frame != initial_frame
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    fn make_frames(delays_ms: &[u64]) -> Vec<DecodedFrame> {
        delays_ms
            .iter()
            .map(|&ms| DecodedFrame {
                width: 4,
                height: 4,
                rgba: Arc::new(vec![0u8; 64]),
                delay: Duration::from_millis(ms),
            })
            .collect()
    }

    #[test]
    fn player_respects_per_frame_delays_speed_and_manual_stepping() {
        let frames = make_frames(&[40, 80, 120]);
        let mut player = AnimationPlayer::from_frames(&frames);

        assert!(player.is_playing());
        assert_eq!(player.current_frame(), 0);

        assert!(!player.advance(Duration::from_millis(30)));
        assert_eq!(player.current_frame(), 0);

        // 30 + 20 = 50ms -> advances past 40ms frame 0 with 10ms carried into frame 1
        assert!(player.advance(Duration::from_millis(20)));
        assert_eq!(player.current_frame(), 1);

        // At 2.0x speed, 35ms real time = 70ms scaled -> 10 + 70 = 80ms -> frame 2
        player.set_speed(PlaybackSpeed::Double);
        assert!(player.advance(Duration::from_millis(35)));
        assert_eq!(player.current_frame(), 2);

        // Manual step pauses playback and wraps around cleanly
        player.step_next_frame();
        assert!(!player.is_playing());
        assert_eq!(player.current_frame(), 0);

        player.step_prev_frame();
        assert_eq!(player.current_frame(), 2);
    }
}

//! Playback queue management supporting repeat modes, shuffle, and drag/reorder operations.

use serde::{Deserialize, Serialize};

use crate::track::TrackMetadata;

/// Queue repetition behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RepeatMode {
    /// Stop at the end of the queue.
    #[default]
    Off,
    /// Loop the entire queue continuously.
    All,
    /// Repeat the active track indefinitely.
    One,
}

impl RepeatMode {
    /// Cycles `Off -> All -> One -> Off`.
    #[must_use]
    pub const fn cycle(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }

    /// Concise display label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "Repetir: Off",
            Self::All => "Repetir: Fila",
            Self::One => "Repetir: 1",
        }
    }
}

/// Ordered playback queue with shuffle permutation, repeat modes, and reordering.
#[derive(Debug, Clone, Default)]
pub struct PlayQueue {
    tracks: Vec<TrackMetadata>,
    current: Option<usize>,
    repeat: RepeatMode,
    shuffle: bool,
    shuffle_seed: u64,
    shuffle_order: Vec<usize>,
}

impl PlayQueue {
    /// Creates an empty [`PlayQueue`].
    pub const fn new() -> Self {
        Self {
            tracks: Vec::new(),
            current: None,
            repeat: RepeatMode::Off,
            shuffle: false,
            shuffle_seed: 0x9E37_79B9_7F4A_7C15,
            shuffle_order: Vec::new(),
        }
    }

    /// Returns all tracks currently in the queue.
    pub fn tracks(&self) -> &[TrackMetadata] {
        &self.tracks
    }

    /// Returns total number of tracks in the queue.
    pub fn len(&self) -> usize {
        self.tracks.len()
    }

    /// Returns `true` when the queue has zero tracks.
    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    /// Returns the active zero-based track index in [`Self::tracks`].
    pub const fn current_index(&self) -> Option<usize> {
        self.current
    }

    /// Returns the currently active [`TrackMetadata`], if any.
    pub fn current_track(&self) -> Option<&TrackMetadata> {
        self.current.and_then(|idx| self.tracks.get(idx))
    }

    /// Returns the active [`RepeatMode`].
    pub const fn repeat_mode(&self) -> RepeatMode {
        self.repeat
    }

    /// Updates [`RepeatMode`].
    pub const fn set_repeat_mode(&mut self, mode: RepeatMode) {
        self.repeat = mode;
    }

    /// Cycles [`RepeatMode`] and returns the new value.
    pub const fn cycle_repeat(&mut self) -> RepeatMode {
        self.repeat = self.repeat.cycle();
        self.repeat
    }

    /// Returns `true` when shuffle is enabled.
    pub const fn is_shuffle(&self) -> bool {
        self.shuffle
    }

    /// Enables or disables shuffle, building a clean permutation anchored at the active track.
    pub fn set_shuffle(&mut self, enabled: bool) {
        self.shuffle = enabled;
        if enabled {
            self.rebuild_shuffle_order();
        } else {
            self.shuffle_order.clear();
        }
    }

    /// Toggles shuffle mode and returns the new state.
    pub fn toggle_shuffle(&mut self) -> bool {
        let next = !self.shuffle;
        self.set_shuffle(next);
        next
    }

    /// Replaces the entire queue with `tracks` and selects `start_index` (defaults to `0`).
    pub fn replace_tracks(&mut self, tracks: Vec<TrackMetadata>, start_index: Option<usize>) {
        self.tracks = tracks;
        self.current = if self.tracks.is_empty() {
            None
        } else {
            Some(start_index.unwrap_or(0).min(self.tracks.len() - 1))
        };
        if self.shuffle {
            self.rebuild_shuffle_order();
        }
    }

    /// Appends tracks to the end of the queue, selecting the first appended track if queue was empty.
    pub fn append_tracks(&mut self, mut more: Vec<TrackMetadata>) {
        if more.is_empty() {
            return;
        }
        let was_empty = self.tracks.is_empty();
        self.tracks.append(&mut more);
        if was_empty {
            self.current = Some(0);
        }
        if self.shuffle {
            self.rebuild_shuffle_order();
        }
    }

    /// Selects a specific track index in the queue.
    pub fn select(&mut self, index: usize) -> Option<&TrackMetadata> {
        if index >= self.tracks.len() {
            return None;
        }
        self.current = Some(index);
        self.current_track()
    }

    /// Removes a track at `index`, keeping the active track index consistent.
    pub fn remove(&mut self, index: usize) -> Option<TrackMetadata> {
        if index >= self.tracks.len() {
            return None;
        }
        let removed = self.tracks.remove(index);
        self.current = match self.current {
            None => None,
            Some(_) if self.tracks.is_empty() => None,
            Some(cur) if cur == index => Some(cur.min(self.tracks.len() - 1)),
            Some(cur) if cur > index => Some(cur - 1),
            Some(cur) => Some(cur),
        };
        if self.shuffle {
            self.rebuild_shuffle_order();
        }
        Some(removed)
    }

    /// Moves a track from `from_index` to `to_index`, preserving the active track selection.
    pub fn reorder(&mut self, from_index: usize, to_index: usize) -> bool {
        if from_index >= self.tracks.len()
            || to_index >= self.tracks.len()
            || from_index == to_index
        {
            return false;
        }

        let item = self.tracks.remove(from_index);
        self.tracks.insert(to_index, item);

        if let Some(cur) = self.current {
            self.current = Some(if cur == from_index {
                to_index
            } else if from_index < cur && cur <= to_index {
                cur - 1
            } else if to_index <= cur && cur < from_index {
                cur + 1
            } else {
                cur
            });
        }

        if self.shuffle {
            self.rebuild_shuffle_order();
        }
        true
    }

    /// Advances to the next track according to `shuffle` and `repeat` settings.
    ///
    /// When `manual` is `true`, `RepeatMode::One` advances to the next track instead of replaying.
    pub fn advance_next(&mut self, manual: bool) -> Option<&TrackMetadata> {
        if self.tracks.is_empty() {
            return None;
        }
        let cur = self.current.unwrap_or(0);

        if !manual && self.repeat == RepeatMode::One {
            return self.tracks.get(cur);
        }

        let next_idx = if self.shuffle && self.shuffle_order.len() == self.tracks.len() {
            let pos = self
                .shuffle_order
                .iter()
                .position(|&idx| idx == cur)
                .unwrap_or(0);
            if pos + 1 < self.shuffle_order.len() {
                Some(self.shuffle_order[pos + 1])
            } else if self.repeat == RepeatMode::All || manual {
                Some(self.shuffle_order[0])
            } else {
                None
            }
        } else if cur + 1 < self.tracks.len() {
            Some(cur + 1)
        } else if self.repeat == RepeatMode::All || manual {
            Some(0)
        } else {
            None
        };

        if let Some(idx) = next_idx {
            self.current = Some(idx);
            self.tracks.get(idx)
        } else {
            None
        }
    }

    /// Moves to the previous track in the queue (wrapping around).
    pub fn advance_prev(&mut self) -> Option<&TrackMetadata> {
        if self.tracks.is_empty() {
            return None;
        }
        let cur = self.current.unwrap_or(0);

        let prev_idx = if self.shuffle && self.shuffle_order.len() == self.tracks.len() {
            let pos = self
                .shuffle_order
                .iter()
                .position(|&idx| idx == cur)
                .unwrap_or(0);
            if pos == 0 {
                self.shuffle_order[self.shuffle_order.len() - 1]
            } else {
                self.shuffle_order[pos - 1]
            }
        } else if cur == 0 {
            self.tracks.len() - 1
        } else {
            cur - 1
        };

        self.current = Some(prev_idx);
        self.tracks.get(prev_idx)
    }

    fn rebuild_shuffle_order(&mut self) {
        let len = self.tracks.len();
        self.shuffle_order = (0..len).collect();
        if len <= 1 {
            return;
        }

        // Fisher-Yates shuffle using a fast xorshift64* PRNG without extra crate bloat.
        for i in (1..len).rev() {
            let j = usize::try_from(self.next_random() % u64::try_from(i + 1).unwrap_or(1))
                .unwrap_or(0);
            self.shuffle_order.swap(i, j);
        }

        // Keep the active track at position 0 so enabling shuffle never jumps unexpectedly.
        if let Some(cur) = self.current
            && let Some(pos) = self.shuffle_order.iter().position(|&idx| idx == cur)
        {
            self.shuffle_order.swap(0, pos);
        }
    }

    fn next_random(&mut self) -> u64 {
        let mut x = self.shuffle_seed;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.shuffle_seed = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn sample_tracks(count: usize) -> Vec<TrackMetadata> {
        (0..count)
            .map(|i| TrackMetadata::fallback_from_path(PathBuf::from(format!("track_{i}.flac"))))
            .collect()
    }

    #[test]
    fn queue_supports_next_prev_repeat_modes_shuffle_and_reordering() {
        let mut queue = PlayQueue::new();
        queue.replace_tracks(sample_tracks(4), Some(0));
        assert_eq!(queue.len(), 4);
        assert_eq!(queue.current_index(), Some(0));

        // Repeat::One keeps same track on auto-advance, advances on manual click
        queue.set_repeat_mode(RepeatMode::One);
        assert_eq!(
            queue.advance_next(false).map(|t| t.title.as_str()),
            Some("track_0")
        );
        assert_eq!(
            queue.advance_next(true).map(|t| t.title.as_str()),
            Some("track_1")
        );

        // Reorder active track_1 from index 1 to index 3 -> current follows it!
        assert!(queue.reorder(1, 3));
        assert_eq!(queue.current_index(), Some(3));
        assert_eq!(
            queue.current_track().map(|t| t.title.as_str()),
            Some("track_1")
        );

        // Repeat::Off stops at end on auto-advance
        queue.set_repeat_mode(RepeatMode::Off);
        assert!(queue.advance_next(false).is_none());

        // Repeat::All wraps to index 0
        queue.set_repeat_mode(RepeatMode::All);
        assert!(queue.advance_next(false).is_some());
        assert_eq!(queue.current_index(), Some(0));
        assert!(queue.advance_prev().is_some());
        assert_eq!(queue.current_index(), Some(3));

        // Shuffle visits every track in permutation without duplicates
        queue.set_shuffle(true);
        assert!(queue.is_shuffle());
        let mut visited = vec![queue.current_index().expect("active")];
        for _ in 0..3 {
            queue.advance_next(true);
            visited.push(queue.current_index().expect("active"));
        }
        visited.sort_unstable();
        assert_eq!(visited, vec![0, 1, 2, 3]);
    }
}

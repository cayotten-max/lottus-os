//! Folder media discovery, natural sorting, and neighbor resolution for instant ← / → navigation.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use crate::error::{ViewError, ViewResult};
use crate::media::MediaFormat;

/// Ordered list of supported visual media extensions inside a folder.
pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "jpe", "png", "gif", "webp", "bmp", "qoi", "ppm", "pgm", "pbm", "ico", "tga",
    "tif", "tiff",
];

/// Returns `true` when `path` has a supported image or animation extension.
pub fn is_supported_media_path(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    MediaFormat::from_extension(&ext.to_ascii_lowercase()) != MediaFormat::Unknown
}

/// Navigates supported media files inside a single folder with wrap-around and neighbor lookup.
#[derive(Debug, Clone, Default)]
pub struct FolderNavigator {
    entries: Vec<PathBuf>,
    current_index: Option<usize>,
}

impl FolderNavigator {
    /// Builds a navigator directly from an explicit list of paths (naturally sorted).
    pub fn from_entries(mut entries: Vec<PathBuf>, selected: Option<&Path>) -> Self {
        entries.retain(|path| is_supported_media_path(path));
        entries.sort_by(|a, b| compare_natural_paths(a, b));

        let current_index = if entries.is_empty() {
            None
        } else if let Some(target) = selected {
            entries
                .iter()
                .position(|p| paths_match(p, target))
                .or(Some(0))
        } else {
            Some(0)
        };

        Self {
            entries,
            current_index,
        }
    }

    /// Scans the folder containing `target` (or `target` itself if it is a directory) off the UI
    /// thread using `tokio::task::spawn_blocking`.
    pub async fn scan_around_async(target: PathBuf) -> ViewResult<Self> {
        tokio::task::spawn_blocking(move || Self::scan_around_sync(&target))
            .await
            .map_err(|err| ViewError::WorkerJoin(err.to_string()))?
    }

    /// Synchronously scans the folder around `target`.
    pub fn scan_around_sync(target: &Path) -> ViewResult<Self> {
        let (dir, selected_file) = if target.is_dir() {
            (target.to_path_buf(), None)
        } else {
            let parent = target
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
            (parent, Some(target.to_path_buf()))
        };

        let read_dir = std::fs::read_dir(&dir).map_err(|source| ViewError::Io {
            path: dir.clone(),
            source,
        })?;

        let mut entries = Vec::new();
        for item in read_dir.flatten() {
            let path = item.path();
            if path.is_file() && is_supported_media_path(&path) {
                entries.push(path);
            }
        }

        Ok(Self::from_entries(entries, selected_file.as_deref()))
    }

    /// Returns all discovered media paths in natural sort order.
    pub fn entries(&self) -> &[PathBuf] {
        &self.entries
    }

    /// Returns the total count of media files in the active folder.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when no supported media files were discovered.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns the currently selected path, if any.
    pub fn current(&self) -> Option<&Path> {
        self.current_index
            .and_then(|idx| self.entries.get(idx))
            .map(PathBuf::as_path)
    }

    /// Returns the 1-based position string (e.g., `"3 / 18"`).
    pub fn position_label(&self) -> Option<String> {
        let idx = self.current_index?;
        Some(format!("{} / {}", idx + 1, self.entries.len()))
    }

    /// Advances to the next media file (wrapping around to the beginning) and returns its path.
    pub fn step_next(&mut self) -> Option<&Path> {
        if self.entries.is_empty() {
            return None;
        }
        let next = self
            .current_index
            .map_or(0, |idx| (idx + 1) % self.entries.len());
        self.current_index = Some(next);
        self.current()
    }

    /// Moves to the previous media file (wrapping around to the end) and returns its path.
    pub fn step_prev(&mut self) -> Option<&Path> {
        if self.entries.is_empty() {
            return None;
        }
        let len = self.entries.len();
        let prev = self
            .current_index
            .map_or(0, |idx| if idx == 0 { len - 1 } else { idx - 1 });
        self.current_index = Some(prev);
        self.current()
    }

    /// Returns the immediate neighbor paths (`[next, prev]`) for background pre-loading.
    pub fn neighbor_paths(&self) -> Vec<PathBuf> {
        let Some(idx) = self.current_index else {
            return Vec::new();
        };
        let len = self.entries.len();
        if len <= 1 {
            return Vec::new();
        }

        let next_idx = (idx + 1) % len;
        let prev_idx = if idx == 0 { len - 1 } else { idx - 1 };

        let mut neighbors = Vec::with_capacity(2);
        neighbors.push(self.entries[next_idx].clone());
        if prev_idx != next_idx {
            neighbors.push(self.entries[prev_idx].clone());
        }
        neighbors
    }
}

fn paths_match(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (a.file_name(), b.file_name()) {
        (Some(na), Some(nb)) => na.eq_ignore_ascii_case(nb),
        _ => false,
    }
}

fn compare_natural_paths(a: &Path, b: &Path) -> Ordering {
    let a_name = a
        .file_name()
        .map_or_else(String::new, |s| s.to_string_lossy().to_ascii_lowercase());
    let b_name = b
        .file_name()
        .map_or_else(String::new, |s| s.to_string_lossy().to_ascii_lowercase());

    compare_natural_str(&a_name, &b_name)
}

fn compare_natural_str(a: &str, b: &str) -> Ordering {
    let mut a_chars = a.chars().peekable();
    let mut b_chars = b.chars().peekable();

    loop {
        match (a_chars.peek().copied(), b_chars.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(ac), Some(bc)) if ac.is_ascii_digit() && bc.is_ascii_digit() => {
                let a_num = consume_digits(&mut a_chars);
                let b_num = consume_digits(&mut b_chars);
                let ord = a_num
                    .trim_start_matches('0')
                    .len()
                    .cmp(&b_num.trim_start_matches('0').len())
                    .then_with(|| {
                        a_num
                            .trim_start_matches('0')
                            .cmp(b_num.trim_start_matches('0'))
                    })
                    .then_with(|| a_num.len().cmp(&b_num.len()));
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (Some(ac), Some(bc)) => {
                a_chars.next();
                b_chars.next();
                let ord = ac.cmp(&bc);
                if ord != Ordering::Equal {
                    return ord;
                }
            }
        }
    }
}

fn consume_digits(iter: &mut std::iter::Peekable<std::str::Chars<'_>>) -> String {
    let mut digits = String::new();
    while let Some(c) = iter.peek().copied() {
        if c.is_ascii_digit() {
            digits.push(c);
            iter.next();
        } else {
            break;
        }
    }
    digits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigator_filters_unsupported_sorts_naturally_and_wraps() {
        let entries = vec![
            PathBuf::from("/photos/shot_10.png"),
            PathBuf::from("/photos/notes.txt"),
            PathBuf::from("/photos/shot_2.png"),
            PathBuf::from("/photos/shot_1.gif"),
        ];

        let mut nav = FolderNavigator::from_entries(entries, Some(Path::new("/photos/shot_2.png")));
        assert_eq!(nav.len(), 3);
        assert_eq!(nav.current(), Some(Path::new("/photos/shot_2.png")));
        assert_eq!(nav.position_label().as_deref(), Some("2 / 3"));

        let neighbors = nav.neighbor_paths();
        assert_eq!(
            neighbors,
            vec![
                PathBuf::from("/photos/shot_10.png"),
                PathBuf::from("/photos/shot_1.gif"),
            ]
        );

        assert_eq!(nav.step_next(), Some(Path::new("/photos/shot_10.png")));
        assert_eq!(nav.step_next(), Some(Path::new("/photos/shot_1.gif")));
        assert_eq!(nav.step_prev(), Some(Path::new("/photos/shot_10.png")));
    }
}

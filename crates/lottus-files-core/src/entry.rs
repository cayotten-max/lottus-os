//! Directory entry metadata, preview classification, natural sorting, and human formatting.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use lottus_view_core::{format_byte_size as view_format_byte_size, is_supported_media_path};
use serde::{Deserialize, Serialize};

/// Structural kind of a filesystem entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EntryKind {
    /// Directory / folder.
    Directory,
    /// Regular file.
    File,
    /// Symbolic link.
    Symlink,
}

/// Classification determining how `Lottus QuickLook` and file badges present an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PreviewKind {
    /// Directory summarizing item counts and immediate size.
    Folder,
    /// Image or animated GIF/WebP decoded via `lottus-view-core`.
    Image,
    /// UTF-8 text, source code, config, or log file rendered with bounded pagination.
    TextCode,
    /// Audio file (`FLAC`, `WAV`, `MP3`, `OGG`, `Opus`, `M4A`, etc.).
    Audio,
    /// Video container (`MP4`, `MKV`, `WebM`, `MOV`, etc.).
    Video,
    /// Compressed archive (`ZIP`, `TAR`, `ZST`, `7Z`, etc.).
    Archive,
    /// Rich document (`PDF`, `DOCX`, `XLSX`, `PPTX`).
    Document,
    /// Binary executable or unrecognized file type.
    Binary,
}

impl PreviewKind {
    /// Returns a concise Portuguese category label for lists, cards, and `QuickLook`.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Folder => "Pasta",
            Self::Image => "Imagem",
            Self::TextCode => "Texto / Código",
            Self::Audio => "Áudio",
            Self::Video => "Vídeo",
            Self::Archive => "Arquivo Compactado",
            Self::Document => "Documento",
            Self::Binary => "Arquivo",
        }
    }

    /// Returns a crisp icon glyph representing the entry category.
    pub const fn icon_glyph(self) -> &'static str {
        match self {
            Self::Folder => "📁",
            Self::Image => "🖼",
            Self::TextCode => "📄",
            Self::Audio => "🎵",
            Self::Video => "🎬",
            Self::Archive => "📦",
            Self::Document => "📑",
            Self::Binary => "⚙",
        }
    }
}

/// Primary sort column for directory listings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum SortKey {
    /// Natural case-insensitive filename ordering (`img2` before `img10`).
    #[default]
    Name,
    /// Byte size ordering.
    Size,
    /// Last modification timestamp ordering.
    Modified,
    /// Entry category / extension ordering.
    Kind,
}

impl SortKey {
    /// Returns a Portuguese label for UI controls.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Name => "Nome",
            Self::Size => "Tamanho",
            Self::Modified => "Modificado",
            Self::Kind => "Tipo",
        }
    }
}

/// Ascending or descending sort direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum SortOrder {
    /// A→Z / smallest→largest / oldest→newest.
    #[default]
    Ascending,
    /// Z→A / largest→smallest / newest→oldest.
    Descending,
}

impl SortOrder {
    /// Flips the sort direction.
    #[must_use]
    pub const fn toggle(self) -> Self {
        match self {
            Self::Ascending => Self::Descending,
            Self::Descending => Self::Ascending,
        }
    }
}

/// Single file or folder entry displayed across Grid, List, Columns, and Search views.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    /// Full filesystem path.
    pub path: PathBuf,
    /// Display basename.
    pub name: String,
    /// Structural kind (`Directory`, `File`, `Symlink`).
    pub kind: EntryKind,
    /// File size in bytes (`0` for directories).
    pub size_bytes: u64,
    /// Last modification timestamp if available from OS metadata.
    pub modified: Option<SystemTime>,
    /// Creation timestamp if available from OS metadata.
    pub created: Option<SystemTime>,
    /// Whether the entry is hidden (leading `.` or Windows `FILE_ATTRIBUTE_HIDDEN`).
    pub is_hidden: bool,
    /// Lowercase extension without leading dot, if present.
    pub extension: Option<String>,
    /// Detected `QuickLook` preview category.
    pub preview_kind: PreviewKind,
}

impl FileEntry {
    /// Returns `true` when this entry represents a directory.
    pub const fn is_dir(&self) -> bool {
        matches!(self.kind, EntryKind::Directory)
    }

    /// Returns a short uppercase format badge (e.g., `"DIR"`, `"RS"`, `"GIF"`).
    pub fn short_badge(&self) -> String {
        if self.is_dir() {
            return "DIR".to_owned();
        }
        self.extension
            .as_deref()
            .filter(|ext| !ext.is_empty())
            .map_or_else(|| "BIN".to_owned(), str::to_ascii_uppercase)
    }

    /// Builds a [`FileEntry`] from a path and `std::fs::Metadata` without blocking I/O.
    pub fn from_metadata(path: PathBuf, meta: &std::fs::Metadata) -> Self {
        let name = path.file_name().map_or_else(
            || path.to_string_lossy().into_owned(),
            |n| n.to_string_lossy().into_owned(),
        );
        let file_type = meta.file_type();
        let kind = if file_type.is_symlink() {
            if path.is_dir() {
                EntryKind::Directory
            } else {
                EntryKind::Symlink
            }
        } else if file_type.is_dir() {
            EntryKind::Directory
        } else {
            EntryKind::File
        };

        let extension = if matches!(kind, EntryKind::Directory) {
            None
        } else {
            path.extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase)
        };

        let preview_kind = detect_preview_kind(&path, kind);
        let is_hidden = is_hidden_entry(&name, meta);

        Self {
            path,
            name,
            kind,
            size_bytes: if matches!(kind, EntryKind::Directory) {
                0
            } else {
                meta.len()
            },
            modified: meta.modified().ok(),
            created: meta.created().ok(),
            is_hidden,
            extension,
            preview_kind,
        }
    }
}

/// Classifies a path into its [`PreviewKind`] for `Lottus QuickLook`.
pub fn detect_preview_kind(path: &Path, kind: EntryKind) -> PreviewKind {
    if matches!(kind, EntryKind::Directory) {
        return PreviewKind::Folder;
    }

    if is_supported_media_path(path) {
        return PreviewKind::Image;
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);

    if let Some(ext_str) = ext.as_deref() {
        if is_text_code_extension(ext_str) {
            return PreviewKind::TextCode;
        }
        if is_audio_extension(ext_str) {
            return PreviewKind::Audio;
        }
        if is_video_extension(ext_str) {
            return PreviewKind::Video;
        }
        if is_archive_extension(ext_str) {
            return PreviewKind::Archive;
        }
        if is_document_extension(ext_str) {
            return PreviewKind::Document;
        }
    }

    if let Some(file_name) = path.file_name().and_then(|n| n.to_str())
        && is_known_text_filename(file_name)
    {
        return PreviewKind::TextCode;
    }

    PreviewKind::Binary
}

fn is_text_code_extension(ext: &str) -> bool {
    matches!(
        ext,
        "rs" | "toml"
            | "md"
            | "markdown"
            | "txt"
            | "log"
            | "json"
            | "jsonc"
            | "yaml"
            | "yml"
            | "xml"
            | "csv"
            | "tsv"
            | "ini"
            | "cfg"
            | "conf"
            | "env"
            | "sh"
            | "bash"
            | "zsh"
            | "fish"
            | "ps1"
            | "bat"
            | "cmd"
            | "py"
            | "js"
            | "mjs"
            | "cjs"
            | "ts"
            | "tsx"
            | "jsx"
            | "html"
            | "htm"
            | "css"
            | "scss"
            | "svg"
            | "c"
            | "h"
            | "cpp"
            | "hpp"
            | "cc"
            | "go"
            | "java"
            | "kt"
            | "swift"
            | "zig"
            | "lua"
            | "sql"
            | "wgsl"
            | "glsl"
            | "lock"
            | "gitignore"
            | "gitattributes"
            | "editorconfig"
    )
}

fn is_known_text_filename(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "readme"
            | "license"
            | "makefile"
            | "dockerfile"
            | "justfile"
            | "changelog"
            | ".gitignore"
            | ".gitattributes"
            | ".editorconfig"
            | ".env"
    )
}

fn is_audio_extension(ext: &str) -> bool {
    matches!(
        ext,
        "flac" | "wav" | "mp3" | "ogg" | "opus" | "m4a" | "aac" | "alac" | "aiff" | "aif"
    )
}

fn is_video_extension(ext: &str) -> bool {
    matches!(ext, "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "wmv")
}

fn is_archive_extension(ext: &str) -> bool {
    matches!(
        ext,
        "zip" | "tar" | "gz" | "tgz" | "xz" | "zst" | "7z" | "rar" | "bz2"
    )
}

fn is_document_extension(ext: &str) -> bool {
    matches!(
        ext,
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "odp" | "rtf"
    )
}

fn is_hidden_entry(name: &str, meta: &std::fs::Metadata) -> bool {
    if name.starts_with('.') {
        return true;
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x0000_0002;
        const FILE_ATTRIBUTE_SYSTEM: u32 = 0x0000_0004;
        let attrs = meta.file_attributes();
        (attrs & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM)) != 0
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = meta;
        false
    }
}

/// Natural case-insensitive comparison (`file2.txt` < `file10.txt`).
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut a_bytes = a.as_bytes().iter().peekable();
    let mut b_bytes = b.as_bytes().iter().peekable();

    while let (Some(&ca), Some(&cb)) = (a_bytes.peek(), b_bytes.peek()) {
        if ca.is_ascii_digit() && cb.is_ascii_digit() {
            let mut na = 0u128;
            let mut len_a = 0usize;
            while let Some(&d) = a_bytes.peek() {
                if !d.is_ascii_digit() {
                    break;
                }
                na = na.saturating_mul(10).saturating_add(u128::from(d - b'0'));
                len_a += 1;
                a_bytes.next();
            }

            let mut nb = 0u128;
            let mut len_b = 0usize;
            while let Some(&d) = b_bytes.peek() {
                if !d.is_ascii_digit() {
                    break;
                }
                nb = nb.saturating_mul(10).saturating_add(u128::from(d - b'0'));
                len_b += 1;
                b_bytes.next();
            }

            match na.cmp(&nb) {
                Ordering::Equal => {
                    if len_a != len_b {
                        return len_a.cmp(&len_b);
                    }
                }
                non_eq => return non_eq,
            }
        } else {
            let la = ca.to_ascii_lowercase();
            let lb = cb.to_ascii_lowercase();
            match la.cmp(&lb) {
                Ordering::Equal => {
                    a_bytes.next();
                    b_bytes.next();
                }
                non_eq => return non_eq,
            }
        }
    }

    match (a_bytes.peek(), b_bytes.peek()) {
        (None, None) => a.cmp(b),
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (Some(_), Some(_)) => Ordering::Equal,
    }
}

/// Sorts directory entries in place with directories always grouped first.
pub fn sort_entries(entries: &mut [FileEntry], key: SortKey, order: SortOrder) {
    entries.sort_by(|a, b| {
        // Keep folders grouped ahead of files like macOS Finder.
        match (a.is_dir(), b.is_dir()) {
            (true, false) => return Ordering::Less,
            (false, true) => return Ordering::Greater,
            _ => {}
        }

        let primary = match key {
            SortKey::Name => natural_cmp(&a.name, &b.name),
            SortKey::Size => a
                .size_bytes
                .cmp(&b.size_bytes)
                .then_with(|| natural_cmp(&a.name, &b.name)),
            SortKey::Modified => a
                .modified
                .cmp(&b.modified)
                .then_with(|| natural_cmp(&a.name, &b.name)),
            SortKey::Kind => a
                .preview_kind
                .label()
                .cmp(b.preview_kind.label())
                .then_with(|| a.extension.cmp(&b.extension))
                .then_with(|| natural_cmp(&a.name, &b.name)),
        };

        match order {
            SortOrder::Ascending => primary,
            SortOrder::Descending => primary.reverse(),
        }
    });
}

/// Formats a byte count into a clean human-readable string (`4.2 KB`, `12.8 MB`).
pub fn format_byte_size(bytes: u64) -> String {
    view_format_byte_size(bytes)
}

/// Formats a [`SystemTime`] as `YYYY-MM-DD HH:MM UTC` without external date crate bloat.
pub fn format_system_time(time: Option<SystemTime>) -> String {
    let Some(ts) = time else {
        return "—".to_owned();
    };
    let Ok(since_epoch) = ts.duration_since(UNIX_EPOCH) else {
        return "—".to_owned();
    };

    let secs = since_epoch.as_secs();
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    let rem_secs = secs % 86_400;
    let hours = rem_secs / 3_600;
    let minutes = (rem_secs % 3_600) / 60;

    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02} {hours:02}:{minutes:02}")
}

/// Exact Gregorian calendar conversion from Unix days (`1970-01-01 = 0`).
const fn civil_from_days(days_since_unix_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_unix_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097).unsigned_abs();
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe.cast_signed() + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    #[allow(clippy::cast_possible_truncation)]
    (year, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_sorting_orders_numbers_humanly_and_groups_directories_first() {
        let mut names = vec!["foto10.png", "foto2.png", "Foto1.png", "foto20.png"];
        names.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(
            names,
            vec!["Foto1.png", "foto2.png", "foto10.png", "foto20.png"]
        );
    }

    #[test]
    fn preview_kind_detects_images_text_audio_archives_and_folders() {
        assert_eq!(
            detect_preview_kind(Path::new("folder"), EntryKind::Directory),
            PreviewKind::Folder
        );
        assert_eq!(
            detect_preview_kind(Path::new("lotus.gif"), EntryKind::File),
            PreviewKind::Image
        );
        assert_eq!(
            detect_preview_kind(Path::new("main.rs"), EntryKind::File),
            PreviewKind::TextCode
        );
        assert_eq!(
            detect_preview_kind(Path::new("track.flac"), EntryKind::File),
            PreviewKind::Audio
        );
        assert_eq!(
            detect_preview_kind(Path::new("bundle.tar.zst"), EntryKind::File),
            PreviewKind::Archive
        );
        assert_eq!(
            detect_preview_kind(Path::new("unknown.bin"), EntryKind::File),
            PreviewKind::Binary
        );
    }

    #[test]
    fn system_time_formats_unix_epoch_accurately() {
        assert_eq!(format_system_time(Some(UNIX_EPOCH)), "1970-01-01 00:00");
        assert_eq!(format_system_time(None), "—");
    }
}

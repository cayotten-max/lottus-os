//! Asynchronous `Lottus QuickLook` payload loader reusing `lottus-view-core` and bounded text pagination.

use std::io::SeekFrom;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lottus_view_core::{DecodedMedia, decode_file_async};
use tokio::fs;
use tokio::io::{AsyncReadExt, AsyncSeekExt};

use crate::entry::{EntryKind, FileEntry, PreviewKind, detect_preview_kind};
use crate::error::{FilesError, FilesResult};

/// Default byte window per page for bounded text/code/log `QuickLook` previews (32 KiB).
pub const DEFAULT_TEXT_PAGE_BYTES: usize = 32 * 1024;

/// Maximum directory entries counted during instant folder `QuickLook` inspection.
pub const MAX_FOLDER_SUMMARY_SCAN: usize = 5_000;

/// Bounded, paginated text slice loaded from disk without reading huge files into RAM.
#[derive(Debug, Clone)]
pub struct TextPreview {
    /// Source file path.
    pub path: PathBuf,
    /// Decoded UTF-8 (lossy) page contents.
    pub content: String,
    /// Zero-based page index currently displayed.
    pub page_index: usize,
    /// Total number of pages across the file (`>= 1`).
    pub total_pages: usize,
    /// Exact byte offset where this page starts.
    pub byte_offset: u64,
    /// Total file size in bytes.
    pub total_bytes: u64,
    /// First approximate 1-based line number shown on this page.
    pub first_line: usize,
    /// Number of lines in this page slice.
    pub line_count: usize,
    /// True if binary NUL bytes were detected in the sample.
    pub looks_binary: bool,
}

/// Instant folder metadata summary shown when opening `QuickLook` on a directory.
#[derive(Debug, Clone)]
pub struct FolderSummary {
    /// Entry metadata of the inspected folder.
    pub entry: FileEntry,
    /// Total immediate children inspected.
    pub total_items: usize,
    /// Count of immediate subdirectories.
    pub folder_count: usize,
    /// Count of immediate regular files.
    pub file_count: usize,
    /// Sum of immediate file sizes in bytes.
    pub immediate_bytes: u64,
    /// Whether counting stopped early at [`MAX_FOLDER_SUMMARY_SCAN`].
    pub truncated: bool,
}

/// Decoded payload presented inside the translucent `Lottus QuickLook` modal.
#[derive(Debug, Clone)]
pub enum QuickLookPayload {
    /// Static image or animated GIF/WebP decoded off-thread via `lottus-view-core`.
    Media {
        /// Base file entry metadata.
        entry: FileEntry,
        /// GPU-ready RGBA8 frame sequence and media metadata.
        media: Arc<DecodedMedia>,
    },
    /// Bounded paginated text/code/log preview.
    Text {
        /// Base file entry metadata.
        entry: FileEntry,
        /// Paginated text content.
        preview: TextPreview,
    },
    /// Folder summary with item counts and immediate size.
    Folder(FolderSummary),
    /// Clean metadata card for audio, video, archives, documents, or binary files.
    MetadataOnly(FileEntry),
}

impl QuickLookPayload {
    /// Returns the inspected [`FileEntry`].
    pub const fn entry(&self) -> &FileEntry {
        match self {
            Self::Media { entry, .. } | Self::Text { entry, .. } | Self::MetadataOnly(entry) => {
                entry
            }
            Self::Folder(summary) => &summary.entry,
        }
    }
}

/// Loads the appropriate `QuickLook` preview payload asynchronously for `path`.
pub async fn load_quicklook_async(path: PathBuf) -> FilesResult<QuickLookPayload> {
    let meta = fs::metadata(&path).await.map_err(|source| FilesError::Io {
        path: path.clone(),
        source,
    })?;
    let entry = FileEntry::from_metadata(path.clone(), &meta);

    match detect_preview_kind(&path, entry.kind) {
        PreviewKind::Folder => {
            let summary = summarize_folder_async(entry).await?;
            Ok(QuickLookPayload::Folder(summary))
        }
        PreviewKind::Image => {
            let media = decode_file_async(path).await?;
            Ok(QuickLookPayload::Media { entry, media })
        }
        PreviewKind::TextCode => {
            let preview = load_text_preview_page_async(&path, 0, DEFAULT_TEXT_PAGE_BYTES).await?;
            Ok(QuickLookPayload::Text { entry, preview })
        }
        PreviewKind::Audio
        | PreviewKind::Video
        | PreviewKind::Archive
        | PreviewKind::Document
        | PreviewKind::Binary => Ok(QuickLookPayload::MetadataOnly(entry)),
    }
}

/// Reads a single bounded page (`page_size_bytes`) from a text/code/log file asynchronously.
///
/// Guarantees constant memory usage regardless of whether the file is 2 KB or 4 GB.
pub async fn load_text_preview_page_async(
    path: &Path,
    page_index: usize,
    page_size_bytes: usize,
) -> FilesResult<TextPreview> {
    let page_bytes = page_size_bytes.max(1024);
    let meta = fs::metadata(path).await.map_err(|source| FilesError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let total_bytes = meta.len();
    let page_bytes_u64 = u64::try_from(page_bytes).unwrap_or(32_768);
    let total_pages = usize::try_from(total_bytes.div_ceil(page_bytes_u64).max(1)).unwrap_or(1);
    let clamped_page = page_index.min(total_pages.saturating_sub(1));
    let byte_offset = u64::try_from(clamped_page)
        .unwrap_or(0)
        .saturating_mul(page_bytes_u64);

    let mut file = fs::File::open(path)
        .await
        .map_err(|source| FilesError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    if byte_offset > 0 {
        file.seek(SeekFrom::Start(byte_offset))
            .await
            .map_err(|source| FilesError::Io {
                path: path.to_path_buf(),
                source,
            })?;
    }

    let mut buffer = vec![0u8; page_bytes];
    let mut total_read = 0usize;
    while total_read < page_bytes {
        let n = file
            .read(&mut buffer[total_read..])
            .await
            .map_err(|source| FilesError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        if n == 0 {
            break;
        }
        total_read += n;
    }
    buffer.truncate(total_read);

    let looks_binary = buffer.iter().take(512).any(|&b| b == 0);
    let content = if looks_binary {
        format!(
            "[Conteúdo binário detectado — {} bytes nesta página]",
            buffer.len()
        )
    } else {
        String::from_utf8_lossy(&buffer).into_owned()
    };

    let line_count = content.lines().count().max(1);
    let approx_lines_per_page = 64usize;
    let first_line = clamped_page * approx_lines_per_page + 1;

    Ok(TextPreview {
        path: path.to_path_buf(),
        content,
        page_index: clamped_page,
        total_pages,
        byte_offset,
        total_bytes,
        first_line,
        line_count,
        looks_binary,
    })
}

async fn summarize_folder_async(entry: FileEntry) -> FilesResult<FolderSummary> {
    let mut reader = fs::read_dir(&entry.path)
        .await
        .map_err(|source| FilesError::Io {
            path: entry.path.clone(),
            source,
        })?;

    let mut total_items = 0usize;
    let mut folder_count = 0usize;
    let mut file_count = 0usize;
    let mut immediate_bytes = 0u64;
    let mut truncated = false;

    while let Some(item) = reader.next_entry().await.map_err(|source| FilesError::Io {
        path: entry.path.clone(),
        source,
    })? {
        if total_items >= MAX_FOLDER_SUMMARY_SCAN {
            truncated = true;
            break;
        }
        total_items += 1;
        if let Ok(meta) = item.metadata().await {
            if meta.is_dir() {
                folder_count += 1;
            } else {
                file_count += 1;
                immediate_bytes = immediate_bytes.saturating_add(meta.len());
            }
        }
    }

    Ok(FolderSummary {
        entry,
        total_items,
        folder_count,
        file_count,
        immediate_bytes,
        truncated,
    })
}

/// Convenience helper checking whether `entry` can be opened directly in `lottus-view-core`.
pub fn is_quicklook_media(entry: &FileEntry) -> bool {
    matches!(entry.kind, EntryKind::File | EntryKind::Symlink)
        && entry.preview_kind == PreviewKind::Image
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use lottus_view_core::generate_demo_animated_gif_bytes;

    use super::*;

    #[tokio::test]
    async fn quicklook_loads_animated_gif_via_view_core_and_paginates_large_text() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("lottus_files_ql_{nanos}"));
        fs::create_dir_all(&root).await.expect("mkdir");

        // 1. Animated GIF decoded via lottus-view-core
        let gif_path = root.join("anim.gif");
        let gif_bytes = generate_demo_animated_gif_bytes().expect("demo gif");
        fs::write(&gif_path, &gif_bytes).await.expect("write gif");
        let payload = load_quicklook_async(gif_path).await.expect("ql gif");
        match payload {
            QuickLookPayload::Media { media, .. } => {
                assert!(media.is_animated());
                assert!(media.frames.len() >= 10);
            }
            other => panic!("expected Media payload, got {other:?}"),
        }

        // 2. Bounded paginated text file (~8 KiB with 2 KiB pages -> 4 pages)
        let log_path = root.join("kernel.log");
        let big_text = "LottusOS 165Hz frame log entry\n".repeat(300);
        fs::write(&log_path, big_text.as_bytes())
            .await
            .expect("write log");
        let page0 = load_text_preview_page_async(&log_path, 0, 2048)
            .await
            .expect("page 0");
        assert!(page0.total_pages >= 4);
        assert_eq!(page0.page_index, 0);
        assert!(page0.content.len() <= 2048);

        let page1 = load_text_preview_page_async(&log_path, 1, 2048)
            .await
            .expect("page 1");
        assert_eq!(page1.page_index, 1);
        assert_eq!(page1.byte_offset, 2048);

        // 3. Folder summary
        let folder_payload = load_quicklook_async(root.clone()).await.expect("ql folder");
        match folder_payload {
            QuickLookPayload::Folder(summary) => {
                assert_eq!(summary.total_items, 2);
                assert_eq!(summary.file_count, 2);
            }
            other => panic!("expected Folder payload, got {other:?}"),
        }

        let _ = fs::remove_dir_all(&root).await;
    }
}

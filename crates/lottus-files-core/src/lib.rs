//! # `lottus-files-core`
//!
//! Pure-Rust, asynchronous filesystem engine for **`Lottus Files`** (`#![forbid(unsafe_code)]`).
//!
//! - Async directory listing (`tokio::fs`) with natural alphanumeric sorting and hidden-file toggle.
//! - OS-isolated Favorites, Storage Volumes/Drives, Default App Launcher, and Trash integration
//!   via `#[cfg(target_os = "windows")]` and `#[cfg(target_os = "linux")]`.
//! - Safe file operations (create folder, rename, copy, move, trash/delete with validation).
//! - Clickable breadcrumbs and Finder-style Miller Columns calculation.
//! - Instant local filtering plus cancellable background recursive search.
//! - **`Lottus QuickLook`** loader reusing `lottus-view-core` for images & animated GIF/WebP
//!   and bounded paginated streaming for text/code/log files.

#![forbid(unsafe_code)]

pub mod columns;
pub mod entry;
pub mod error;
pub mod fs_ops;
pub mod platform;
pub mod preview;
pub mod search;
pub mod tabs;

pub use columns::{
    BreadcrumbSegment, DEFAULT_MAX_MILLER_COLUMNS, MillerColumn, breadcrumbs_for_path,
    compute_miller_paths, load_miller_columns_async,
};
pub use entry::{
    EntryKind, FileEntry, PreviewKind, SortKey, SortOrder, detect_preview_kind, format_byte_size,
    format_system_time, natural_cmp, sort_entries,
};
pub use error::{FilesError, FilesResult};
pub use fs_ops::{
    copy_entry_async, create_folder_async, delete_permanently_async, move_entry_async,
    read_directory_async, rename_entry_async, trash_entry_async, validate_entry_name,
};
pub use platform::{
    FavoriteKind, FavoritePlace, VolumeInfo, default_home_dir, detect_favorites, detect_volumes,
    move_to_os_trash, open_with_default_app,
};
pub use preview::{
    DEFAULT_TEXT_PAGE_BYTES, FolderSummary, QuickLookPayload, TextPreview, is_quicklook_media,
    load_quicklook_async, load_text_preview_page_async,
};
pub use search::{
    DEFAULT_SEARCH_LIMIT, SearchCancellation, SearchReport, filter_entries_local,
    search_recursive_async,
};
pub use tabs::{FileTab, FileViewMode, TabManager};

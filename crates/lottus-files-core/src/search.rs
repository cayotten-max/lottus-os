//! Instant local filtering and cancellable asynchronous recursive search.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tokio::fs;

use crate::entry::{FileEntry, SortKey, SortOrder, sort_entries};

/// Default maximum result cap for recursive searches to keep UI instantaneous.
pub const DEFAULT_SEARCH_LIMIT: usize = 250;

/// Cooperative cancellation token allowing the UI to cancel stale background searches instantly.
#[derive(Debug, Clone, Default)]
pub struct SearchCancellation {
    cancelled: Arc<AtomicBool>,
}

impl SearchCancellation {
    /// Creates an active (non-cancelled) search token.
    pub fn new() -> Self {
        Self {
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Signals any running search using this token to terminate immediately.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    /// Returns `true` if cancellation was requested.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }
}

/// Completed or cancelled recursive search result bundle.
#[derive(Debug, Clone)]
pub struct SearchReport {
    /// Query string that produced this report.
    pub query: String,
    /// Root directory searched.
    pub root: PathBuf,
    /// Matched entries sorted naturally.
    pub matches: Vec<FileEntry>,
    /// Total entries inspected during traversal.
    pub scanned_entries: usize,
    /// Whether the search was truncated by `max_results`.
    pub truncated: bool,
    /// Whether the search terminated early because cancellation was requested.
    pub cancelled: bool,
}

/// Instant in-memory case-insensitive filter over the active directory's entries.
pub fn filter_entries_local<'a>(entries: &'a [FileEntry], query: &str) -> Vec<&'a FileEntry> {
    let needle = query.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return entries.iter().collect();
    }
    entries
        .iter()
        .filter(|entry| entry.name.to_ascii_lowercase().contains(&needle))
        .collect()
}

/// Performs a breadth-first cancellable recursive async search via `tokio::fs` without blocking UI.
pub async fn search_recursive_async(
    root: PathBuf,
    query: String,
    include_hidden: bool,
    max_results: usize,
    cancel: SearchCancellation,
) -> SearchReport {
    let needle = query.trim().to_ascii_lowercase();
    let cap = max_results.max(1);
    let mut matches = Vec::new();
    let mut scanned_entries = 0usize;
    let mut truncated = false;

    if needle.is_empty() {
        return SearchReport {
            query,
            root,
            matches,
            scanned_entries,
            truncated,
            cancelled: false,
        };
    }

    let mut queue = VecDeque::new();
    queue.push_back(root.clone());

    while let Some(dir) = queue.pop_front() {
        if cancel.is_cancelled() {
            return SearchReport {
                query,
                root,
                matches,
                scanned_entries,
                truncated,
                cancelled: true,
            };
        }

        let Ok(mut reader) = fs::read_dir(&dir).await else {
            continue;
        };

        while let Ok(Some(item)) = reader.next_entry().await {
            if cancel.is_cancelled() {
                return SearchReport {
                    query,
                    root,
                    matches,
                    scanned_entries,
                    truncated,
                    cancelled: true,
                };
            }

            scanned_entries += 1;
            if scanned_entries.is_multiple_of(64) {
                tokio::task::yield_now().await;
            }

            let path = item.path();
            let Ok(meta) = item.metadata().await else {
                continue;
            };
            let entry = FileEntry::from_metadata(path.clone(), &meta);
            if !include_hidden && entry.is_hidden {
                continue;
            }

            if entry.name.to_ascii_lowercase().contains(&needle) {
                matches.push(entry.clone());
                if matches.len() >= cap {
                    truncated = true;
                    break;
                }
            }

            if entry.is_dir() && !is_skipped_heavy_dir(&path) {
                queue.push_back(path);
            }
        }

        if truncated {
            break;
        }
    }

    sort_entries(&mut matches, SortKey::Name, SortOrder::Ascending);
    SearchReport {
        query,
        root,
        matches,
        scanned_entries,
        truncated,
        cancelled: false,
    }
}

/// Skips `.git` internals when hidden files are disabled or massive build caches during deep search.
fn is_skipped_heavy_dir(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|name| matches!(name, ".git" | "node_modules"))
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    #[tokio::test]
    async fn recursive_search_finds_nested_files_and_honors_cancellation() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("lottus_files_search_{nanos}"));
        let nested = root.join("sub_a").join("sub_b");
        fs::create_dir_all(&nested).await.expect("mkdir");
        fs::write(root.join("readme.md"), b"top")
            .await
            .expect("write");
        fs::write(nested.join("lotus_theme.rs"), b"fn main(){}")
            .await
            .expect("write");
        fs::write(nested.join("other.txt"), b"x")
            .await
            .expect("write");

        let token = SearchCancellation::new();
        let report =
            search_recursive_async(root.clone(), "lotus".to_owned(), false, 50, token).await;
        assert!(!report.cancelled);
        assert_eq!(report.matches.len(), 1);
        assert_eq!(report.matches[0].name, "lotus_theme.rs");

        // Pre-cancelled token exits immediately with cancelled = true.
        let cancelled = SearchCancellation::new();
        cancelled.cancel();
        let aborted =
            search_recursive_async(root.clone(), "lotus".to_owned(), false, 50, cancelled).await;
        assert!(aborted.cancelled);
        assert_eq!(aborted.matches.len(), 0);

        let _ = fs::remove_dir_all(&root).await;
    }
}

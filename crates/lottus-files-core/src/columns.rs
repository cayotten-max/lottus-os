//! Clickable path breadcrumbs and Finder-style Miller Columns computation and loading.

use std::path::{Component, Path, PathBuf};

use crate::entry::{FileEntry, SortKey, SortOrder};
use crate::error::FilesResult;
use crate::fs_ops::read_directory_async;

/// Default maximum number of Miller columns rendered side-by-side.
pub const DEFAULT_MAX_MILLER_COLUMNS: usize = 4;

/// Single clickable path segment in the Big Sur breadcrumb navigation bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BreadcrumbSegment {
    /// Human-friendly display label (`C:\`, `/`, `Projetos`, `lottus-os`).
    pub label: String,
    /// Full resolved directory path represented by this segment.
    pub path: PathBuf,
}

/// Single loaded column inside the Finder-style Miller Columns view.
#[derive(Debug, Clone)]
pub struct MillerColumn {
    /// Directory represented by this column.
    pub directory: PathBuf,
    /// Display header title for this column.
    pub title: String,
    /// Sorted entries inside `directory`.
    pub entries: Vec<FileEntry>,
    /// Child path highlighted inside this column (leading to the next column or selection).
    pub active_child: Option<PathBuf>,
}

/// Builds clickable [`BreadcrumbSegment`] entries from filesystem root down to `path`.
pub fn breadcrumbs_for_path(path: &Path) -> Vec<BreadcrumbSegment> {
    let mut segments = Vec::new();
    let mut accumulated = PathBuf::new();

    for component in path.components() {
        match component {
            Component::Prefix(prefix) => {
                accumulated.push(prefix.as_os_str());
            }
            Component::RootDir => {
                accumulated.push(component.as_os_str());
                let label = accumulated.to_string_lossy().into_owned();
                segments.push(BreadcrumbSegment {
                    label,
                    path: accumulated.clone(),
                });
            }
            Component::Normal(part) => {
                accumulated.push(part);
                segments.push(BreadcrumbSegment {
                    label: part.to_string_lossy().into_owned(),
                    path: accumulated.clone(),
                });
            }
            Component::CurDir | Component::ParentDir => {}
        }
    }

    if segments.is_empty() && !path.as_os_str().is_empty() {
        segments.push(BreadcrumbSegment {
            label: path.to_string_lossy().into_owned(),
            path: path.to_path_buf(),
        });
    }

    segments
}

/// Computes the ordered chain of directory paths for Miller Columns ending at `active_dir`.
///
/// Always includes up to `max_columns` trailing ancestors so deep paths stay readable.
pub fn compute_miller_paths(active_dir: &Path, max_columns: usize) -> Vec<PathBuf> {
    let cap = max_columns.max(1);
    let mut chain: Vec<PathBuf> = breadcrumbs_for_path(active_dir)
        .into_iter()
        .map(|seg| seg.path)
        .collect();

    if chain.is_empty() {
        chain.push(active_dir.to_path_buf());
    }

    if chain.len() > cap {
        let start = chain.len() - cap;
        chain.drain(..start);
    }

    chain
}

/// Loads all directories in the active Miller Columns chain asynchronously without blocking UI.
pub async fn load_miller_columns_async(
    active_dir: PathBuf,
    selected_entry: Option<PathBuf>,
    include_hidden: bool,
    sort_key: SortKey,
    sort_order: SortOrder,
    max_columns: usize,
) -> FilesResult<Vec<MillerColumn>> {
    let column_paths = compute_miller_paths(&active_dir, max_columns);
    let mut columns = Vec::with_capacity(column_paths.len());

    for (idx, dir) in column_paths.iter().enumerate() {
        let entries = read_directory_async(dir.clone(), include_hidden, sort_key, sort_order)
            .await
            .unwrap_or_default();

        let active_child = if let Some(next_dir) = column_paths.get(idx + 1) {
            Some(next_dir.clone())
        } else {
            selected_entry.clone()
        };

        let title = dir.file_name().map_or_else(
            || dir.to_string_lossy().into_owned(),
            |n| n.to_string_lossy().into_owned(),
        );

        columns.push(MillerColumn {
            directory: dir.clone(),
            title,
            entries,
            active_child,
        });
    }

    Ok(columns)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breadcrumbs_and_miller_columns_cap_deep_paths_cleanly() {
        let deep = Path::new("alpha")
            .join("beta")
            .join("gamma")
            .join("delta")
            .join("epsilon");
        let crumbs = breadcrumbs_for_path(&deep);
        assert_eq!(crumbs.len(), 5);
        assert_eq!(crumbs[0].label, "alpha");
        assert_eq!(crumbs[4].label, "epsilon");

        let cols = compute_miller_paths(&deep, 3);
        assert_eq!(cols.len(), 3);
        assert_eq!(cols[0].file_name().and_then(|n| n.to_str()), Some("gamma"));
        assert_eq!(
            cols[2].file_name().and_then(|n| n.to_str()),
            Some("epsilon")
        );
    }
}

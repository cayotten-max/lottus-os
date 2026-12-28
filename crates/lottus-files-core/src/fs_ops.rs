//! Asynchronous directory listing (`tokio::fs`) and safe file/folder operations.

use std::path::{Path, PathBuf};

use tokio::fs;

use crate::entry::{FileEntry, SortKey, SortOrder, sort_entries};
use crate::error::{FilesError, FilesResult};
use crate::platform::move_to_os_trash;

/// Validates a single filename or folder name before creating or renaming on disk.
pub fn validate_entry_name(name: &str) -> FilesResult<&str> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(FilesError::InvalidName {
            name: name.to_owned(),
            reason: "name cannot be empty",
        });
    }
    if trimmed == "." || trimmed == ".." {
        return Err(FilesError::InvalidName {
            name: name.to_owned(),
            reason: "reserved relative directory name",
        });
    }
    if trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains('\0') {
        return Err(FilesError::InvalidName {
            name: name.to_owned(),
            reason: "name cannot contain path separators",
        });
    }
    if trimmed
        .chars()
        .any(|c| matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*'))
    {
        return Err(FilesError::InvalidName {
            name: name.to_owned(),
            reason: "name contains characters forbidden on Windows/cross-platform filesystems",
        });
    }
    Ok(trimmed)
}

/// Reads a directory asynchronously via `tokio::fs`, filters hidden entries optionally,
/// and sorts naturally with folders first.
pub async fn read_directory_async(
    dir: PathBuf,
    include_hidden: bool,
    sort_key: SortKey,
    sort_order: SortOrder,
) -> FilesResult<Vec<FileEntry>> {
    let meta = fs::metadata(&dir).await.map_err(|source| FilesError::Io {
        path: dir.clone(),
        source,
    })?;
    if !meta.is_dir() {
        return Err(FilesError::NotADirectory(dir));
    }

    let mut reader = fs::read_dir(&dir).await.map_err(|source| FilesError::Io {
        path: dir.clone(),
        source,
    })?;

    let mut entries = Vec::new();
    while let Some(item) = reader.next_entry().await.map_err(|source| FilesError::Io {
        path: dir.clone(),
        source,
    })? {
        let path = item.path();
        let Ok(entry_meta) = item.metadata().await else {
            continue;
        };
        let entry = FileEntry::from_metadata(path, &entry_meta);
        if !include_hidden && entry.is_hidden {
            continue;
        }
        entries.push(entry);
    }

    sort_entries(&mut entries, sort_key, sort_order);
    Ok(entries)
}

/// Creates a new subdirectory safely inside `parent_dir`, refusing to overwrite existing entries.
pub async fn create_folder_async(parent_dir: &Path, name: &str) -> FilesResult<PathBuf> {
    let clean_name = validate_entry_name(name)?;
    let target = parent_dir.join(clean_name);
    if fs::try_exists(&target).await.unwrap_or(false) {
        return Err(FilesError::AlreadyExists(target));
    }
    fs::create_dir(&target)
        .await
        .map_err(|source| FilesError::Io {
            path: target.clone(),
            source,
        })?;
    Ok(target)
}

/// Renames a file or folder safely within its parent directory without silent clobbering.
pub async fn rename_entry_async(source: &Path, new_name: &str) -> FilesResult<PathBuf> {
    let clean_name = validate_entry_name(new_name)?;
    let parent = source.parent().ok_or_else(|| FilesError::InvalidName {
        name: source.to_string_lossy().into_owned(),
        reason: "cannot rename a filesystem root",
    })?;
    let destination = parent.join(clean_name);
    if destination == source {
        return Ok(destination);
    }
    if fs::try_exists(&destination).await.unwrap_or(false) {
        return Err(FilesError::AlreadyExists(destination));
    }
    fs::rename(source, &destination)
        .await
        .map_err(|err| FilesError::Io {
            path: destination.clone(),
            source: err,
        })?;
    Ok(destination)
}

/// Copies a file or directory recursively into `target_dir`, auto-deduplicating colliding names.
pub async fn copy_entry_async(source: &Path, target_dir: &Path) -> FilesResult<PathBuf> {
    let file_name =
        source
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| FilesError::InvalidName {
                name: source.to_string_lossy().into_owned(),
                reason: "source has no valid file name",
            })?;

    let destination = resolve_non_colliding_path(target_dir, file_name).await;
    let src_meta = fs::metadata(source).await.map_err(|err| FilesError::Io {
        path: source.to_path_buf(),
        source: err,
    })?;

    if src_meta.is_file() {
        fs::copy(source, &destination)
            .await
            .map_err(|err| FilesError::Io {
                path: destination.clone(),
                source: err,
            })?;
        return Ok(destination);
    }

    if src_meta.is_dir() {
        copy_dir_iterative(source, &destination).await?;
        return Ok(destination);
    }

    Err(FilesError::InvalidName {
        name: file_name.to_owned(),
        reason: "unsupported special filesystem entry",
    })
}

/// Moves a file or folder into `target_dir` (uses atomic rename, falling back to copy + remove across volumes).
pub async fn move_entry_async(source: &Path, target_dir: &Path) -> FilesResult<PathBuf> {
    let file_name =
        source
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| FilesError::InvalidName {
                name: source.to_string_lossy().into_owned(),
                reason: "source has no valid file name",
            })?;

    let destination = target_dir.join(file_name);
    if destination == source {
        return Ok(destination);
    }
    if fs::try_exists(&destination).await.unwrap_or(false) {
        return Err(FilesError::AlreadyExists(destination));
    }

    if fs::rename(source, &destination).await.is_ok() {
        return Ok(destination);
    }

    // Cross-volume fallback: copy then delete original.
    let copied = copy_entry_async(source, target_dir).await?;
    delete_permanently_async(source).await?;
    Ok(copied)
}

/// Sends a file or folder to the operating system Trash / Recycle Bin off the UI thread.
pub async fn trash_entry_async(path: PathBuf) -> FilesResult<()> {
    tokio::task::spawn_blocking(move || move_to_os_trash(&path))
        .await
        .map_err(|err| FilesError::TrashFailed {
            path: PathBuf::new(),
            message: err.to_string(),
        })?
}

/// Permanently deletes a file or directory tree (only call after explicit user confirmation).
pub async fn delete_permanently_async(path: &Path) -> FilesResult<()> {
    let meta = fs::symlink_metadata(path)
        .await
        .map_err(|source| FilesError::Io {
            path: path.to_path_buf(),
            source,
        })?;

    if meta.is_dir() {
        fs::remove_dir_all(path)
            .await
            .map_err(|source| FilesError::Io {
                path: path.to_path_buf(),
                source,
            })?;
    } else {
        fs::remove_file(path)
            .await
            .map_err(|source| FilesError::Io {
                path: path.to_path_buf(),
                source,
            })?;
    }
    Ok(())
}

async fn resolve_non_colliding_path(target_dir: &Path, original_name: &str) -> PathBuf {
    let direct = target_dir.join(original_name);
    if !fs::try_exists(&direct).await.unwrap_or(false) {
        return direct;
    }

    let orig_path = Path::new(original_name);
    let stem = orig_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(original_name);
    let ext = orig_path.extension().and_then(|e| e.to_str());

    for n in 1u32..=999 {
        let candidate_name = match (n, ext) {
            (1, Some(e)) => format!("{stem} (cópia).{e}"),
            (1, None) => format!("{stem} (cópia)"),
            (idx, Some(e)) => format!("{stem} (cópia {idx}).{e}"),
            (idx, None) => format!("{stem} (cópia {idx})"),
        };
        let candidate = target_dir.join(candidate_name);
        if !fs::try_exists(&candidate).await.unwrap_or(false) {
            return candidate;
        }
    }

    target_dir.join(format!("{original_name}.copy"))
}

async fn copy_dir_iterative(src_root: &Path, dst_root: &Path) -> FilesResult<()> {
    let mut stack = vec![(src_root.to_path_buf(), dst_root.to_path_buf())];
    while let Some((src_dir, dst_dir)) = stack.pop() {
        fs::create_dir_all(&dst_dir)
            .await
            .map_err(|source| FilesError::Io {
                path: dst_dir.clone(),
                source,
            })?;

        let mut reader = fs::read_dir(&src_dir)
            .await
            .map_err(|source| FilesError::Io {
                path: src_dir.clone(),
                source,
            })?;

        while let Some(entry) = reader.next_entry().await.map_err(|source| FilesError::Io {
            path: src_dir.clone(),
            source,
        })? {
            let entry_src = entry.path();
            let entry_dst = dst_dir.join(entry.file_name());
            let Ok(ft) = entry.file_type().await else {
                continue;
            };
            if ft.is_dir() {
                stack.push((entry_src, entry_dst));
            } else if ft.is_file() {
                fs::copy(&entry_src, &entry_dst)
                    .await
                    .map_err(|source| FilesError::Io {
                        path: entry_dst,
                        source,
                    })?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    fn make_temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock after epoch")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("lottus_files_{tag}_{nanos}"));
        std::fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[tokio::test]
    async fn directory_listing_sorts_naturally_and_respects_hidden_toggle() {
        let root = make_temp_dir("list");
        fs::create_dir(root.join("alpha_dir")).await.expect("mkdir");
        fs::write(root.join("file10.txt"), b"ten")
            .await
            .expect("write");
        fs::write(root.join("file2.txt"), b"two")
            .await
            .expect("write");
        fs::write(root.join(".secret"), b"hid")
            .await
            .expect("write");

        let visible =
            read_directory_async(root.clone(), false, SortKey::Name, SortOrder::Ascending)
                .await
                .expect("list visible");
        let names: Vec<&str> = visible.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["alpha_dir", "file2.txt", "file10.txt"]);

        let with_hidden =
            read_directory_async(root.clone(), true, SortKey::Name, SortOrder::Ascending)
                .await
                .expect("list hidden");
        assert_eq!(with_hidden.len(), 4);

        let _ = fs::remove_dir_all(&root).await;
    }

    #[tokio::test]
    async fn safe_folder_create_rename_copy_move_and_delete_work_end_to_end() {
        let root = make_temp_dir("ops");

        let created = create_folder_async(&root, "Projetos")
            .await
            .expect("create");
        assert!(created.is_dir());
        assert!(create_folder_async(&root, "Projetos").await.is_err());
        assert!(create_folder_async(&root, "bad/name").await.is_err());

        let renamed = rename_entry_async(&created, "Workspace")
            .await
            .expect("rename");
        assert!(renamed.is_dir());
        assert!(!created.exists());

        let note = renamed.join("nota.md");
        fs::write(&note, b"# LottusOS").await.expect("write note");

        let copied = copy_entry_async(&note, &renamed).await.expect("copy");
        assert_eq!(
            copied.file_name().and_then(|n| n.to_str()),
            Some("nota (cópia).md")
        );

        let dest = create_folder_async(&root, "Destino").await.expect("mkdir");
        let moved = move_entry_async(&copied, &dest).await.expect("move");
        assert!(moved.is_file());
        assert!(!copied.exists());

        delete_permanently_async(&moved).await.expect("delete");
        assert!(!moved.exists());

        let _ = fs::remove_dir_all(&root).await;
    }
}

//! Native Linux favorites (`HOME`/XDG), root & `/mnt` + `/run/media` mount points, and `xdg-open`.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::{FilesError, FilesResult};
use crate::platform::{FavoriteKind, FavoritePlace, VolumeInfo};

/// Resolves the Linux user home directory (`HOME`).
pub fn default_home_dir() -> PathBuf {
    env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("/"))
}

/// Detects standard Linux user directories under `$HOME`.
pub fn detect_favorites() -> Vec<FavoritePlace> {
    let home = default_home_dir();
    let mut places = vec![FavoritePlace {
        kind: FavoriteKind::Home,
        label: "Início".to_owned(),
        path: home.clone(),
    }];

    let candidates: [(FavoriteKind, &str, &[&str]); 6] = [
        (
            FavoriteKind::Desktop,
            "Área de Trabalho",
            &["Desktop", "Área de Trabalho"],
        ),
        (FavoriteKind::Downloads, "Downloads", &["Downloads"]),
        (
            FavoriteKind::Documents,
            "Documentos",
            &["Documents", "Documentos"],
        ),
        (FavoriteKind::Pictures, "Imagens", &["Pictures", "Imagens"]),
        (FavoriteKind::Music, "Músicas", &["Music", "Músicas"]),
        (
            FavoriteKind::Projects,
            "Projetos",
            &["Projects", "Projetos", "projects"],
        ),
    ];

    for (kind, label, names) in candidates {
        if let Some(found) = names.iter().map(|n| home.join(n)).find(|p| p.is_dir()) {
            places.push(FavoritePlace {
                kind,
                label: label.to_owned(),
                path: found,
            });
        }
    }

    places
}

/// Detects root (`/`) and active mount directories under `/mnt`, `/media`, and `/run/media/$USER`.
pub fn detect_volumes() -> Vec<VolumeInfo> {
    let mut volumes = vec![VolumeInfo {
        label: "Raiz (/)".to_owned(),
        mount_path: PathBuf::from("/"),
        is_system: true,
    }];

    let mut scan_roots = vec![PathBuf::from("/mnt"), PathBuf::from("/media")];
    if let Ok(user) = env::var("USER")
        && !user.is_empty()
    {
        scan_roots.push(PathBuf::from("/run/media").join(&user));
        scan_roots.push(PathBuf::from("/media").join(&user));
    }

    for root in scan_roots {
        let Ok(read_dir) = fs::read_dir(&root) else {
            continue;
        };
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.is_dir() && !volumes.iter().any(|v| v.mount_path == path) {
                let name = entry.file_name().to_string_lossy().into_owned();
                volumes.push(VolumeInfo {
                    label: name,
                    mount_path: path,
                    is_system: false,
                });
            }
        }
    }

    volumes
}

/// Opens `path` using `FreeDesktop` `xdg-open`.
pub fn open_with_default_app(path: &Path) -> FilesResult<()> {
    Command::new("xdg-open")
        .arg(path)
        .spawn()
        .map_err(|err| FilesError::OpenFailed {
            path: path.to_path_buf(),
            message: err.to_string(),
        })?;
    Ok(())
}

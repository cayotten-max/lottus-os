//! Native Windows favorites, drive letter enumeration, and default app launching.

use std::env;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::{FilesError, FilesResult};
use crate::platform::{FavoriteKind, FavoritePlace, VolumeInfo};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Resolves the Windows user profile directory (`USERPROFILE`).
pub fn default_home_dir() -> PathBuf {
    env::var_os("USERPROFILE")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from(r"C:\"))
}

/// Detects standard Windows user folders (`Home`, `Desktop`, `Downloads`, `Documentos`,
/// `Imagens`, `Músicas`, and `Projetos` if present).
pub fn detect_favorites() -> Vec<FavoritePlace> {
    let home = default_home_dir();
    let mut places = vec![FavoritePlace {
        kind: FavoriteKind::Home,
        label: "Início".to_owned(),
        path: home.clone(),
    }];

    let candidates: [(FavoriteKind, &str, &[&str]); 5] = [
        (FavoriteKind::Desktop, "Área de Trabalho", &["Desktop"]),
        (FavoriteKind::Downloads, "Downloads", &["Downloads"]),
        (
            FavoriteKind::Documents,
            "Documentos",
            &["Documents", "Documentos"],
        ),
        (FavoriteKind::Pictures, "Imagens", &["Pictures", "Imagens"]),
        (FavoriteKind::Music, "Músicas", &["Music", "Músicas"]),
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

    // Prefer C:\Projetos if present (LottusOS dev convention), otherwise ~/Projects or ~/Projetos.
    let project_candidates = [
        PathBuf::from(r"C:\Projetos"),
        home.join("Projetos"),
        home.join("Projects"),
    ];
    if let Some(proj) = project_candidates.into_iter().find(|p| p.is_dir()) {
        places.push(FavoritePlace {
            kind: FavoriteKind::Projects,
            label: "Projetos".to_owned(),
            path: proj,
        });
    }

    places
}

/// Probes mounted Windows drive letters (`A:\` ..= `Z:\`) cleanly without `unsafe`.
pub fn detect_volumes() -> Vec<VolumeInfo> {
    let sys_drive = env::var("SystemDrive")
        .unwrap_or_else(|_| "C:".to_owned())
        .to_ascii_uppercase();

    let mut volumes = Vec::new();
    for letter in b'A'..=b'Z' {
        let ch = char::from(letter);
        let root_str = format!("{ch}:\\");
        let root = PathBuf::from(&root_str);
        if root.exists() {
            let prefix = format!("{ch}:");
            let is_system = prefix == sys_drive;
            let label = if is_system {
                format!("Sistema ({prefix})")
            } else {
                format!("Unidade ({prefix})")
            };
            volumes.push(VolumeInfo {
                label,
                mount_path: root,
                is_system,
            });
        }
    }

    volumes
}

/// Opens `path` using Windows shell association without flashing a console window.
pub fn open_with_default_app(path: &Path) -> FilesResult<()> {
    Command::new("cmd")
        .args(["/C", "start", ""])
        .arg(path)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|err| FilesError::OpenFailed {
            path: path.to_path_buf(),
            message: err.to_string(),
        })?;
    Ok(())
}

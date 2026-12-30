//! Curated Lottus Store catalog loader, strict input validators, and critical package guardrails
//! (`#![forbid(unsafe_code)]`).

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{StoreError, StoreResult};

/// Default installed path of the curated Lottus Store catalog on `LottusOS` Linux.
pub const DEFAULT_CATALOG_PATH: &str = "/usr/share/lottus/store/catalog.json";

/// Compile-time embedded copy of the validated curated catalog (offline & dev fallback).
pub const EMBEDDED_CATALOG_JSON: &str = include_str!("../../../packaging/store/catalog.json");

/// Localized Portuguese-BR category descriptor matching the 9 Categories tab sections.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct StoreCategoryInfo {
    /// Stable category key (`games`, `emulation`, `media`, etc.).
    pub key: &'static str,
    /// Localized Portuguese-BR label.
    pub label: &'static str,
    /// Freedesktop / `WhiteSur` icon name.
    pub icon: &'static str,
}

/// Official 9 categories exposed in Lottus Store.
pub const STORE_CATEGORIES: &[StoreCategoryInfo] = &[
    StoreCategoryInfo {
        key: "games",
        label: "Jogos",
        icon: "applications-games",
    },
    StoreCategoryInfo {
        key: "emulation",
        label: "Emulação",
        icon: "input-gaming",
    },
    StoreCategoryInfo {
        key: "media",
        label: "Mídia & Codecs",
        icon: "applications-multimedia",
    },
    StoreCategoryInfo {
        key: "audio",
        label: "Áudio",
        icon: "multimedia-audio-player",
    },
    StoreCategoryInfo {
        key: "creative",
        label: "Criação 3D/Arte",
        icon: "applications-graphics",
    },
    StoreCategoryInfo {
        key: "browsers",
        label: "Navegadores",
        icon: "internet-web-browser",
    },
    StoreCategoryInfo {
        key: "communication",
        label: "Comunicação",
        icon: "internet-chat",
    },
    StoreCategoryInfo {
        key: "dev_ai",
        label: "Dev & IA",
        icon: "applications-development",
    },
    StoreCategoryInfo {
        key: "utilities",
        label: "Utilitários",
        icon: "preferences-system",
    },
];

/// Exact critical system packages blocked from accidental removal by both Rust and Polkit helper.
pub const PROTECTED_CRITICAL_PACKAGES: &[&str] = &[
    "base",
    "base-devel",
    "glibc",
    "gcc-libs",
    "linux",
    "linux-lts",
    "linux-lts-headers",
    "linux-cachyos",
    "linux-cachyos-headers",
    "linux-lottus",
    "linux-lottus-headers",
    "linux-firmware",
    "mkinitcpio",
    "mkinitcpio-archiso",
    "systemd",
    "systemd-libs",
    "systemd-sysvcompat",
    "pacman",
    "archlinux-keyring",
    "cachyos-keyring",
    "cachyos-mirrorlist",
    "grub",
    "grub-btrfs",
    "efibootmgr",
    "btrfs-progs",
    "snapper",
    "snap-pac",
    "plasma-desktop",
    "plasma-workspace",
    "kwin",
    "sddm",
    "wayland",
    "xorg-xwayland",
    "pipewire",
    "wireplumber",
    "networkmanager",
    "ufw",
    "sudo",
    "polkit",
    "dbus",
    "dbus-broker",
    "nvidia",
    "nvidia-open",
    "nvidia-open-dkms",
    "nvidia-dkms",
    "nvidia-utils",
    "lib32-nvidia-utils",
    "egl-wayland",
    "egl-gbm",
    "lottus-store",
    "lottusd",
];

/// Root structure of `/usr/share/lottus/store/catalog.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CuratedCatalog {
    /// Catalog JSON schema version.
    pub schema_version: u32,
    /// Store display name.
    pub store_name: String,
    /// OS edition label.
    pub edition: String,
    /// Official Flathub `.flatpakrepo` URL.
    pub flathub_repo_url: String,
    /// Status of `[lottus-repo]` (`"coming_soon"` or `"active"`).
    pub lottus_repo_status: String,
    /// Validated curated applications list.
    pub apps: Vec<CuratedApp>,
}

/// Curated application record supporting Flatpak and/or Arch/CachyOS sources.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CuratedApp {
    /// Stable unique slug identifier.
    pub id: String,
    /// Human-readable application title.
    pub name: String,
    /// Concise Portuguese-BR description.
    pub summary: String,
    /// Category key matching [`STORE_CATEGORIES`].
    pub category: String,
    /// Discover shelves (`essentials`, `gaming`, `media`, `dev_ai`, `utilities`).
    #[serde(default)]
    pub shelves: Vec<String>,
    /// Preferred install source (`"flatpak"` or `"pacman"`).
    pub primary_source: String,
    /// Validated Flathub application ID, if available on Flathub.
    pub flatpak_id: Option<String>,
    /// Validated Arch/CachyOS package name, if available in `pacman`.
    pub pacman_pkg: Option<String>,
    /// Origin repository badge (`"extra"`, `"cachyos"`, `"multilib"`, `"lottus"`).
    pub pacman_repo: Option<String>,
    /// Freedesktop / `WhiteSur` icon name.
    pub icon: String,
    /// Developer or upstream project name.
    pub developer: String,
    /// Highlighted on the Discover hero/featured row.
    #[serde(default)]
    pub featured: bool,
}

/// Returns `true` when `pkg` is a protected critical system package that must NEVER be removed
/// via Lottus Store.
pub fn is_protected_critical_package(pkg: &str) -> bool {
    let trimmed = pkg.trim();
    if PROTECTED_CRITICAL_PACKAGES.contains(&trimmed) {
        return true;
    }
    trimmed.starts_with("linux-cachyos-")
        || trimmed.starts_with("linux-lts-")
        || trimmed.starts_with("nvidia-")
        || trimmed.starts_with("lib32-nvidia-")
}

/// Strictly validates a Flatpak application ID (e.g. `com.heroicgameslauncher.hgl`).
///
/// Requires at least 3 dot-separated ASCII identifier segments and rejects shell metacharacters,
/// leading dashes, whitespace, and path traversal sequences.
pub fn validate_flatpak_id(id: &str) -> StoreResult<&str> {
    let clean = id.trim();
    if clean.is_empty() || clean.len() > 192 || clean.starts_with('-') || clean.contains("..") {
        return Err(StoreError::Backend(format!("ID Flatpak inválido: '{id}'")));
    }
    let segments: Vec<&str> = clean.split('.').collect();
    if segments.len() < 3 {
        return Err(StoreError::Backend(format!(
            "ID Flatpak deve ter pelo menos 3 segmentos (ex.: org.app.Nome): '{id}'"
        )));
    }
    for seg in segments {
        if seg.is_empty()
            || !seg
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return Err(StoreError::Backend(format!(
                "Segmento inválido no ID Flatpak: '{id}'"
            )));
        }
    }
    Ok(clean)
}

/// Strictly validates an Arch/CachyOS `pacman` package identifier (`^[a-z0-9][a-z0-9@._+-]{0,127}$`).
pub fn validate_pacman_package(pkg: &str) -> StoreResult<&str> {
    let clean = pkg.trim();
    if clean.is_empty() || clean.len() > 128 || clean.contains("..") {
        return Err(StoreError::Backend(format!(
            "Nome de pacote pacman inválido: '{pkg}'"
        )));
    }
    let mut bytes = clean.bytes();
    let Some(first) = bytes.next() else {
        return Err(StoreError::Backend("Nome de pacote vazio".to_owned()));
    };
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return Err(StoreError::Backend(format!(
            "Pacote pacman deve iniciar com letra minúscula ou dígito: '{pkg}'"
        )));
    }
    if !bytes.all(|b| {
        b.is_ascii_lowercase()
            || b.is_ascii_digit()
            || matches!(b, b'@' | b'.' | b'_' | b'+' | b'-')
    }) {
        return Err(StoreError::Backend(format!(
            "Caractere proibido no nome de pacote pacman: '{pkg}'"
        )));
    }
    Ok(clean)
}

/// Strictly validates an upstream GitHub release tag (e.g., `GE-Proton11-20` or
/// `cachyos-11.0-20261204-slr`).
pub fn validate_release_tag(tag: &str) -> StoreResult<&str> {
    let clean = tag.trim();
    if clean.is_empty()
        || clean.len() > 96
        || clean.contains("..")
        || clean.contains('/')
        || clean.contains('\\')
    {
        return Err(StoreError::Backend(format!(
            "Tag de release inválida: '{tag}'"
        )));
    }
    let mut bytes = clean.bytes();
    let Some(first) = bytes.next() else {
        return Err(StoreError::Backend("Tag vazia".to_owned()));
    };
    if !first.is_ascii_alphanumeric() {
        return Err(StoreError::Backend(format!(
            "Tag de release deve começar com letra/número: '{tag}'"
        )));
    }
    if !bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'+' | b'-')) {
        return Err(StoreError::Backend(format!(
            "Caractere proibido na tag de release: '{tag}'"
        )));
    }
    Ok(clean)
}

/// Validates every invariant of a [`CuratedCatalog`] (no duplicates, valid IDs, no protected packages).
pub fn validate_curated_catalog(catalog: &CuratedCatalog) -> StoreResult<()> {
    if catalog.apps.is_empty() {
        return Err(StoreError::Backend(
            "Catálogo curado não pode estar vazio".to_owned(),
        ));
    }
    let valid_cats: HashSet<&str> = STORE_CATEGORIES.iter().map(|c| c.key).collect();
    let mut seen_ids = HashSet::new();
    let mut seen_flatpak = HashSet::new();
    let mut seen_pacman = HashSet::new();

    for app in &catalog.apps {
        if app.id.trim().is_empty() || app.name.trim().is_empty() || app.summary.trim().is_empty() {
            return Err(StoreError::Backend(format!(
                "App curado com campos obrigatórios vazios: '{}'",
                app.id
            )));
        }
        if !seen_ids.insert(app.id.clone()) {
            return Err(StoreError::Backend(format!(
                "ID duplicado no catalog.json: '{}'",
                app.id
            )));
        }
        if !valid_cats.contains(app.category.as_str()) {
            return Err(StoreError::Backend(format!(
                "Categoria desconhecida '{}' no app '{}'",
                app.category, app.id
            )));
        }
        if app.flatpak_id.is_none() && app.pacman_pkg.is_none() {
            return Err(StoreError::Backend(format!(
                "App '{}' precisa de flatpak_id ou pacman_pkg",
                app.id
            )));
        }
        if let Some(fp) = app.flatpak_id.as_deref() {
            let valid = validate_flatpak_id(fp)?;
            if !seen_flatpak.insert(valid.to_owned()) {
                return Err(StoreError::Backend(format!(
                    "flatpak_id duplicado no catalog.json: '{valid}'"
                )));
            }
        }
        if let Some(pkg) = app.pacman_pkg.as_deref() {
            let valid = validate_pacman_package(pkg)?;
            if is_protected_critical_package(valid) {
                return Err(StoreError::Backend(format!(
                    "Pacote crítico protegido '{valid}' não pode aparecer como removível no catalog.json"
                )));
            }
            if !seen_pacman.insert(valid.to_owned()) {
                return Err(StoreError::Backend(format!(
                    "pacman_pkg duplicado no catalog.json: '{valid}'"
                )));
            }
        }
    }
    Ok(())
}

/// Loads and validates the curated catalog from `path` (or [`DEFAULT_CATALOG_PATH`]), falling back
/// cleanly to [`EMBEDDED_CATALOG_JSON`] when running outside an installed ISO.
pub fn load_curated_catalog(path: Option<&Path>) -> StoreResult<CuratedCatalog> {
    let target = path.unwrap_or_else(|| Path::new(DEFAULT_CATALOG_PATH));
    let raw = if target.is_file() {
        fs::read_to_string(target).map_err(|err| {
            StoreError::Backend(format!("Falha ao ler {}: {err}", target.display()))
        })?
    } else {
        EMBEDDED_CATALOG_JSON.to_owned()
    };

    let catalog: CuratedCatalog = serde_json::from_str(&raw).map_err(|err| StoreError::Parse {
        source_name: "catalog.json",
        message: err.to_string(),
    })?;
    validate_curated_catalog(&catalog)?;
    Ok(catalog)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_curated_catalog_passes_strict_validation_and_has_no_protected_packages() {
        let catalog = load_curated_catalog(Some(Path::new("/nonexistent/fallback.json")))
            .expect("embedded catalog must parse and validate");
        assert!(catalog.apps.len() >= 25);
        assert_eq!(
            catalog.flathub_repo_url,
            "https://dl.flathub.org/repo/flathub.flatpakrepo"
        );
        for app in &catalog.apps {
            if let Some(pkg) = app.pacman_pkg.as_deref() {
                assert!(
                    !is_protected_critical_package(pkg),
                    "critical pkg leaked: {pkg}"
                );
            }
        }
    }

    #[test]
    fn validators_reject_shell_injection_flags_and_path_traversal() {
        assert!(validate_flatpak_id("com.heroicgameslauncher.hgl").is_ok());
        assert!(validate_flatpak_id("app.zen_browser.zen").is_ok());
        assert!(validate_flatpak_id("invalid").is_err());
        assert!(validate_flatpak_id("--user").is_err());
        assert!(validate_flatpak_id("com.evil..pkg").is_err());
        assert!(validate_flatpak_id("com.evil.pkg;rm").is_err());

        assert!(validate_pacman_package("heroic-games-launcher").is_ok());
        assert!(validate_pacman_package("ollama-cuda").is_ok());
        assert!(validate_pacman_package("-Syu").is_err());
        assert!(validate_pacman_package("obs-studio;whoami").is_err());
        assert!(validate_pacman_package("UPPERCASE").is_err());

        assert!(validate_release_tag("GE-Proton11-20").is_ok());
        assert!(validate_release_tag("cachyos-11.0-20261204-slr").is_ok());
        assert!(validate_release_tag("../escape").is_err());
        assert!(validate_release_tag("tag with space").is_err());
    }

    #[test]
    fn critical_package_guardrail_blocks_kernels_drivers_and_core_desktop() {
        for critical in [
            "linux-cachyos",
            "linux-cachyos-headers",
            "linux-lts",
            "linux-lts-headers",
            "nvidia-open-dkms",
            "nvidia-utils",
            "lib32-nvidia-utils",
            "plasma-desktop",
            "glibc",
            "systemd",
            "pacman",
            "snapper",
            "btrfs-progs",
            "lottus-store",
        ] {
            assert!(
                is_protected_critical_package(critical),
                "must protect {critical}"
            );
        }
        assert!(!is_protected_critical_package("vlc"));
        assert!(!is_protected_critical_package("obs-studio"));
        assert!(!is_protected_critical_package("heroic-games-launcher"));
    }
}

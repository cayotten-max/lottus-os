//! Gaming & Compatibility Runner Engine (GE-Proton, Proton-CachyOS, Wine & DXVK)
//! (`#![forbid(unsafe_code)]`).
//!
//! Inspired by `DavidoTek/ProtonUp-Qt` and `Vysp3r/ProtonPlus`, consuming the official
//! `GloriousEggroll/proton-ge-custom` and `CachyOS/proton-cachyos` GitHub Releases feeds with:
//! - Automatic detection of Steam, Lutris, Heroic, and Bottles runner directories;
//! - Pure-Rust SHA-512 / SHA-256 verification (`sha2`) when checksums are published;
//! - Strict archive path-traversal & symlink-escape defense before extracting tarballs.

use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256, Sha512};

use crate::curated::validate_release_tag;
use crate::error::{StoreError, StoreResult};

/// Official GitHub Releases API endpoint for GE-Proton.
pub const GE_PROTON_RELEASES_API: &str =
    "https://api.github.com/repos/GloriousEggroll/proton-ge-custom/releases?per_page=8";

/// Official GitHub Releases API endpoint for Proton-CachyOS.
pub const PROTON_CACHYOS_RELEASES_API: &str =
    "https://api.github.com/repos/CachyOS/proton-cachyos/releases?per_page=8";

/// Supported game launcher runner targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LauncherKind {
    /// Steam (`~/.local/share/Steam/compatibilitytools.d` or `~/.steam/root/compatibilitytools.d`).
    Steam,
    /// Lutris (`~/.local/share/lutris/runners/wine`).
    Lutris,
    /// Heroic Games Launcher (`~/.config/heroic/tools/proton`).
    Heroic,
    /// Bottles (`~/.local/share/bottles/runners`).
    Bottles,
}

impl LauncherKind {
    /// Human-readable label for the UI.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Steam => "Steam",
            Self::Lutris => "Lutris",
            Self::Heroic => "Heroic Games Launcher",
            Self::Bottles => "Bottles",
        }
    }

    /// Parses CLI identifier (`steam`, `lutris`, `heroic`, `bottles`).
    pub fn from_slug(slug: &str) -> StoreResult<Self> {
        match slug.trim().to_ascii_lowercase().as_str() {
            "steam" => Ok(Self::Steam),
            "lutris" => Ok(Self::Lutris),
            "heroic" => Ok(Self::Heroic),
            "bottles" => Ok(Self::Bottles),
            other => Err(StoreError::Backend(format!(
                "Launcher desconhecido: '{other}'"
            ))),
        }
    }
}

/// Compatibility runner upstream family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RunnerFamily {
    /// Official `GloriousEggroll` GE-Proton (`.tar.gz` + `.sha512sum`).
    GeProton,
    /// Official `CachyOS` Proton-CachyOS SLR (`.tar.xz` + `.sha512sum`).
    ProtonCachyos,
    /// System-wide packaged Proton (e.g., `proton-cachyos-slr` in `/usr/share/steam/compatibilitytools.d`).
    SystemProton,
    /// System or Lutris/Bottles Wine runner (`wine-cachyos-opt`, `wine-staging`, etc.).
    Wine,
}

impl RunnerFamily {
    /// Human-readable display label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::GeProton => "GE-Proton",
            Self::ProtonCachyos => "Proton-CachyOS",
            Self::SystemProton => "Proton do Sistema",
            Self::Wine => "Wine / DXVK",
        }
    }

    /// Parses CLI identifier (`ge-proton`, `proton-cachyos`).
    pub fn from_slug(slug: &str) -> StoreResult<Self> {
        match slug.trim().to_ascii_lowercase().as_str() {
            "ge-proton" | "ge_proton" => Ok(Self::GeProton),
            "proton-cachyos" | "proton_cachyos" => Ok(Self::ProtonCachyos),
            other => Err(StoreError::Backend(format!(
                "Família de runner desconhecida: '{other}'"
            ))),
        }
    }
}

/// Supported checksum digest algorithms for release verification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChecksumAlgo {
    /// SHA-512 (`.sha512sum`, used by GE-Proton and Proton-CachyOS).
    Sha512,
    /// SHA-256 (`.sha256sum`).
    Sha256,
}

/// Locally installed compatibility runner detected on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledRunner {
    /// Directory / runner name (e.g. `GE-Proton11-20` or `proton-cachyos-slr`).
    pub name: String,
    /// Classified runner family.
    pub family: RunnerFamily,
    /// Full path to runner folder.
    pub path: String,
    /// Launcher owning this runner.
    pub launcher: LauncherKind,
    /// `true` for user-space folders removable by Lottus Store; `false` for `/usr/share/...`.
    pub removable: bool,
}

/// Detected launcher directory status and installed runners.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LauncherTarget {
    /// Launcher kind.
    pub kind: LauncherKind,
    /// Display name.
    pub label: String,
    /// Primary writable user runner directory for installs.
    pub install_dir: String,
    /// `true` when the launcher base directory already exists on the user's machine.
    pub detected: bool,
    /// Installed runners discovered for this launcher (including read-only system tools for Steam).
    pub installed_runners: Vec<InstalledRunner>,
}

/// Upstream runner release ready to download, verify, and extract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteRunnerRelease {
    /// Runner family (`ge-proton` or `proton-cachyos`).
    pub family: RunnerFamily,
    /// Validated GitHub release tag.
    pub tag: String,
    /// Display title.
    pub title: String,
    /// ISO-8601 release publication timestamp.
    pub published_at: String,
    /// Exact archive asset filename (`.tar.gz` or `.tar.xz`).
    pub asset_name: String,
    /// Direct HTTPS download URL for the archive.
    pub download_url: String,
    /// Direct HTTPS download URL for the `.sha512sum`/`.sha256sum` file, when published.
    pub checksum_url: Option<String>,
    /// Checksum algorithm matching `checksum_url`.
    pub checksum_algo: Option<ChecksumAlgo>,
    /// Archive size in bytes.
    pub size_bytes: u64,
}

/// Readiness indicators for the system's Gaming & Media runtime stack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct GamingStackStatus {
    /// Vulkan ICD loader / NVIDIA ICD present.
    pub vulkan_ready: bool,
    /// `gamemoderun` available.
    pub gamemode_ready: bool,
    /// `mangohud` available.
    pub mangohud_ready: bool,
    /// `gamescope` available.
    pub gamescope_ready: bool,
    /// `umu-run` available.
    pub umu_ready: bool,
    /// `winetricks` available.
    pub winetricks_ready: bool,
    /// `protontricks` available.
    pub protontricks_ready: bool,
    /// Packaged `proton-cachyos-slr` detected in `/usr/share/steam/compatibilitytools.d`.
    pub proton_cachyos_slr_installed: bool,
    /// Packaged `wine-cachyos-opt` or `wine` binary detected.
    pub wine_ready: bool,
    /// Detected `x86-64-v3` support (used to prefer `_v3` Proton-CachyOS builds when safe).
    pub cpu_x86_64_v3: bool,
}

/// Combined payload returned by `lottus-store-backend gaming-status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GamingHubSnapshot {
    /// System gaming runtime readiness badges.
    pub stack: GamingStackStatus,
    /// Detected launchers (Steam, Lutris, Heroic, Bottles) and their installed runners.
    pub launchers: Vec<LauncherTarget>,
    /// Latest upstream GE-Proton releases (empty if offline).
    pub ge_proton_releases: Vec<RemoteRunnerRelease>,
    /// Latest upstream Proton-CachyOS releases (empty if offline).
    pub proton_cachyos_releases: Vec<RemoteRunnerRelease>,
    /// `true` when GitHub releases were successfully queried online.
    pub online: bool,
    /// Human-readable status or offline notice in Portuguese-BR.
    pub notice: String,
}

fn classify_runner_name(name: &str, is_system: bool) -> RunnerFamily {
    let lower = name.to_ascii_lowercase();
    if lower.starts_with("ge-proton") || lower.contains("proton-ge") {
        RunnerFamily::GeProton
    } else if lower.contains("proton-cachyos") || lower.contains("cachyos-") {
        if is_system {
            RunnerFamily::SystemProton
        } else {
            RunnerFamily::ProtonCachyos
        }
    } else if lower.contains("proton") {
        RunnerFamily::SystemProton
    } else {
        RunnerFamily::Wine
    }
}

fn scan_runner_dir(dir: &Path, launcher: LauncherKind, removable: bool) -> Vec<InstalledRunner> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        out.push(InstalledRunner {
            name: name.to_owned(),
            family: classify_runner_name(name, !removable),
            path: path.to_string_lossy().into_owned(),
            launcher,
            removable,
        });
    }
    out.sort_by(|a, b| b.name.cmp(&a.name));
    out
}

/// Detects Steam, Lutris, Heroic, and Bottles runner directories deterministically from an
/// injectable `home` and `system_steam_compat_dir` (ideal for unit tests and live Linux hosts).
pub fn detect_launchers_from_paths(
    home: &Path,
    system_steam_compat_dir: &Path,
) -> Vec<LauncherTarget> {
    // 1. Steam: prefer ~/.local/share/Steam/compatibilitytools.d (or ~/.steam/root/compatibilitytools.d)
    let steam_primary_base = home.join(".local/share/Steam");
    let steam_alt_base = home.join(".steam/root");
    let steam_detected =
        steam_primary_base.is_dir() || steam_alt_base.is_dir() || system_steam_compat_dir.is_dir();
    let steam_install_dir = if steam_primary_base.is_dir() || !steam_alt_base.is_dir() {
        steam_primary_base.join("compatibilitytools.d")
    } else {
        steam_alt_base.join("compatibilitytools.d")
    };
    let mut steam_runners = scan_runner_dir(&steam_install_dir, LauncherKind::Steam, true);
    if steam_alt_base.is_dir() && steam_alt_base != steam_primary_base {
        let alt_dir = steam_alt_base.join("compatibilitytools.d");
        for r in scan_runner_dir(&alt_dir, LauncherKind::Steam, true) {
            if !steam_runners.iter().any(|x| x.name == r.name) {
                steam_runners.push(r);
            }
        }
    }
    for sys_r in scan_runner_dir(system_steam_compat_dir, LauncherKind::Steam, false) {
        if !steam_runners.iter().any(|x| x.name == sys_r.name) {
            steam_runners.push(sys_r);
        }
    }

    // 2. Heroic Games Launcher (native or Flatpak)
    let heroic_native = home.join(".config/heroic");
    let heroic_flatpak = home.join(".var/app/com.heroicgameslauncher.hgl/config/heroic");
    let heroic_base = if heroic_flatpak.is_dir() && !heroic_native.is_dir() {
        heroic_flatpak
    } else {
        heroic_native
    };
    let heroic_install_dir = heroic_base.join("tools/proton");
    let mut heroic_runners = scan_runner_dir(&heroic_install_dir, LauncherKind::Heroic, true);
    heroic_runners.extend(scan_runner_dir(
        &heroic_base.join("tools/wine"),
        LauncherKind::Heroic,
        true,
    ));

    // 3. Lutris (native or Flatpak)
    let lutris_native = home.join(".local/share/lutris");
    let lutris_flatpak = home.join(".var/app/net.lutris.Lutris/data/lutris");
    let lutris_base = if lutris_flatpak.is_dir() && !lutris_native.is_dir() {
        lutris_flatpak
    } else {
        lutris_native
    };
    let lutris_install_dir = lutris_base.join("runners/wine");
    let lutris_runners = scan_runner_dir(&lutris_install_dir, LauncherKind::Lutris, true);

    // 4. Bottles (native or Flatpak)
    let bottles_native = home.join(".local/share/bottles");
    let bottles_flatpak = home.join(".var/app/com.usebottles.bottles/data/bottles");
    let bottles_base = if bottles_flatpak.is_dir() && !bottles_native.is_dir() {
        bottles_flatpak
    } else {
        bottles_native
    };
    let bottles_install_dir = bottles_base.join("runners");
    let bottles_runners = scan_runner_dir(&bottles_install_dir, LauncherKind::Bottles, true);

    vec![
        LauncherTarget {
            kind: LauncherKind::Steam,
            label: LauncherKind::Steam.label().to_owned(),
            install_dir: steam_install_dir.to_string_lossy().into_owned(),
            detected: steam_detected,
            installed_runners: steam_runners,
        },
        LauncherTarget {
            kind: LauncherKind::Heroic,
            label: LauncherKind::Heroic.label().to_owned(),
            install_dir: heroic_install_dir.to_string_lossy().into_owned(),
            detected: heroic_base.is_dir(),
            installed_runners: heroic_runners,
        },
        LauncherTarget {
            kind: LauncherKind::Lutris,
            label: LauncherKind::Lutris.label().to_owned(),
            install_dir: lutris_install_dir.to_string_lossy().into_owned(),
            detected: lutris_base.is_dir(),
            installed_runners: lutris_runners,
        },
        LauncherTarget {
            kind: LauncherKind::Bottles,
            label: LauncherKind::Bottles.label().to_owned(),
            install_dir: bottles_install_dir.to_string_lossy().into_owned(),
            detected: bottles_base.is_dir(),
            installed_runners: bottles_runners,
        },
    ]
}

#[derive(Debug, Deserialize)]
struct GithubReleaseDto {
    #[serde(default)]
    tag_name: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    published_at: String,
    #[serde(default)]
    assets: Vec<GithubAssetDto>,
}

#[derive(Debug, Deserialize)]
struct GithubAssetDto {
    #[serde(default)]
    name: String,
    #[serde(default)]
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

fn pick_ge_proton_asset(assets: &[GithubAssetDto]) -> Option<&GithubAssetDto> {
    // Modern GE-Proton (11-20+) ships *-x86_64.tar.gz alongside *-aarch64.tar.gz;
    // older releases ship GE-Proton*.tar.gz without architecture suffix.
    assets
        .iter()
        .find(|a| a.name.ends_with("-x86_64.tar.gz"))
        .or_else(|| {
            assets.iter().find(|a| {
                a.name.ends_with(".tar.gz")
                    && !a.name.contains("aarch64")
                    && !a.name.contains("arm64")
            })
        })
}

fn pick_proton_cachyos_asset(
    assets: &[GithubAssetDto],
    prefer_v3: bool,
) -> Option<&GithubAssetDto> {
    if prefer_v3
        && let Some(v3) = assets
            .iter()
            .find(|a| a.name.ends_with("-x86_64_v3.tar.xz"))
    {
        return Some(v3);
    }
    assets
        .iter()
        .find(|a| a.name.ends_with("-x86_64.tar.xz"))
        .or_else(|| {
            assets.iter().find(|a| {
                (a.name.ends_with(".tar.xz") || a.name.ends_with(".tar.gz"))
                    && !a.name.contains("arm64")
                    && !a.name.contains("aarch64")
                    && !a.name.contains("llvm")
            })
        })
}

fn find_matching_checksum(
    assets: &[GithubAssetDto],
    archive_name: &str,
) -> (Option<String>, Option<ChecksumAlgo>) {
    let base = archive_name
        .strip_suffix(".tar.gz")
        .or_else(|| archive_name.strip_suffix(".tar.xz"))
        .unwrap_or(archive_name);

    for (suffix, algo) in [
        (".sha512sum", ChecksumAlgo::Sha512),
        (".sha512", ChecksumAlgo::Sha512),
        (".sha256sum", ChecksumAlgo::Sha256),
        (".sha256", ChecksumAlgo::Sha256),
    ] {
        let exact = format!("{base}{suffix}");
        let exact_full = format!("{archive_name}{suffix}");
        if let Some(hit) = assets
            .iter()
            .find(|a| a.name == exact || a.name == exact_full)
        {
            return (Some(hit.browser_download_url.clone()), Some(algo));
        }
    }
    (None, None)
}

/// Parses a GitHub Releases API JSON array for GE-Proton or Proton-CachyOS cleanly.
pub fn parse_github_releases_json(
    family: RunnerFamily,
    json_body: &str,
    prefer_v3: bool,
) -> StoreResult<Vec<RemoteRunnerRelease>> {
    let dtos: Vec<GithubReleaseDto> =
        serde_json::from_str(json_body).map_err(|err| StoreError::Parse {
            source_name: "GitHub Releases",
            message: err.to_string(),
        })?;

    let mut releases = Vec::new();
    for dto in dtos {
        if dto.draft || dto.prerelease {
            continue;
        }
        let Ok(tag) = validate_release_tag(&dto.tag_name) else {
            continue;
        };
        let asset = match family {
            RunnerFamily::GeProton => pick_ge_proton_asset(&dto.assets),
            RunnerFamily::ProtonCachyos => pick_proton_cachyos_asset(&dto.assets, prefer_v3),
            RunnerFamily::SystemProton | RunnerFamily::Wine => None,
        };
        let Some(asset) = asset else {
            continue;
        };
        if !asset.browser_download_url.starts_with("https://") {
            continue;
        }
        let (checksum_url, checksum_algo) = find_matching_checksum(&dto.assets, &asset.name);
        let title = if dto.name.trim().is_empty() {
            tag.to_owned()
        } else {
            dto.name.trim().to_owned()
        };
        releases.push(RemoteRunnerRelease {
            family,
            tag: tag.to_owned(),
            title,
            published_at: dto.published_at,
            asset_name: asset.name.clone(),
            download_url: asset.browser_download_url.clone(),
            checksum_url,
            checksum_algo,
            size_bytes: asset.size,
        });
    }
    Ok(releases)
}

/// Extracts the expected lowercase hex digest from a `.sha512sum` or `.sha256sum` text file.
pub fn parse_checksum_file(content: &str, expected_filename: &str) -> StoreResult<String> {
    let mut fallback: Option<String> = None;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        if !(hash.len() == 64 || hash.len() == 128) || !hash.bytes().all(|b| b.is_ascii_hexdigit())
        {
            continue;
        }
        let file_col = parts.next().map(|s| s.trim_start_matches('*'));
        if file_col.is_some_and(|f| f == expected_filename || f.ends_with(expected_filename)) {
            return Ok(hash.to_ascii_lowercase());
        }
        if fallback.is_none() {
            fallback = Some(hash.to_ascii_lowercase());
        }
    }
    fallback.ok_or_else(|| {
        StoreError::Backend(format!(
            "Checksum válido não encontrado para '{expected_filename}'"
        ))
    })
}

/// Verifies `data` against an expected lowercase hex SHA-512 or SHA-256 digest in pure Rust.
pub fn verify_bytes_checksum(
    data: &[u8],
    expected_hex: &str,
    algo: ChecksumAlgo,
) -> StoreResult<()> {
    let computed = match algo {
        ChecksumAlgo::Sha512 => hex_lower(&Sha512::digest(data)),
        ChecksumAlgo::Sha256 => hex_lower(&Sha256::digest(data)),
    };
    let expected = expected_hex.trim().to_ascii_lowercase();
    if computed != expected {
        return Err(StoreError::Backend(format!(
            "Checksum inválido! Esperado {expected}, obtido {computed}"
        )));
    }
    Ok(())
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Strictly validates a single archive member path against path traversal (`..`), absolute paths,
/// Windows prefixes, and null bytes.
pub fn validate_archive_entry_path(raw_path: &str) -> StoreResult<PathBuf> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty()
        || trimmed.contains('\0')
        || trimmed.starts_with('/')
        || trimmed.starts_with('\\')
        || trimmed.contains('\\')
    {
        return Err(StoreError::Backend(format!(
            "Caminho de arquivo inseguro bloqueado no tarball: '{raw_path}'"
        )));
    }
    let path = Path::new(trimmed);
    let mut normalized = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Normal(seg) => normalized.push(seg),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(StoreError::Backend(format!(
                    "Tentativa de path traversal bloqueada no tarball: '{raw_path}'"
                )));
            }
        }
    }
    if normalized.as_os_str().is_empty() {
        return Err(StoreError::Backend(format!(
            "Entrada vazia bloqueada no tarball: '{raw_path}'"
        )));
    }
    Ok(normalized)
}

/// Validates a full `tar -tvf` listing, rejecting both unsafe member paths AND symlinks/hardlinks
/// that escape the extraction directory (e.g. `foo -> /etc/passwd` or `a/b -> ../../../outside`).
pub fn validate_tar_tvf_listing(tvf_output: &str) -> StoreResult<usize> {
    let mut count = 0usize;
    for line in tvf_output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // GNU tar -tvf format: perms owner/group size YYYY-MM-DD HH:MM path [-> link_target | link to target]
        let parts: Vec<&str> = trimmed.splitn(6, char::is_whitespace).collect();
        let entry_tail = if parts.len() >= 6 {
            parts[5].trim()
        } else {
            trimmed
        };
        if let Some((member, target)) = entry_tail.split_once(" -> ") {
            let member_norm = validate_archive_entry_path(member)?;
            validate_symlink_target(&member_norm, target)?;
        } else if let Some((member, target)) = entry_tail.split_once(" link to ") {
            let _ = validate_archive_entry_path(member)?;
            let _ = validate_archive_entry_path(target)?;
        } else {
            let _ = validate_archive_entry_path(entry_tail)?;
        }
        count += 1;
    }
    if count == 0 {
        return Err(StoreError::Backend(
            "Arquivo tarball vazio ou ilegível".to_owned(),
        ));
    }
    Ok(count)
}

fn validate_symlink_target(member_rel: &Path, target: &str) -> StoreResult<()> {
    let clean_target = target.trim();
    if clean_target.is_empty()
        || clean_target.starts_with('/')
        || clean_target.starts_with('\\')
        || clean_target.contains('\0')
    {
        return Err(StoreError::Backend(format!(
            "Symlink absoluto bloqueado no tarball: '{}' -> '{clean_target}'",
            member_rel.display()
        )));
    }
    // Resolve relative symlink depth from member's parent directory; depth must never go negative.
    let mut depth: isize = member_rel
        .parent()
        .map_or(0, |p| isize::try_from(p.components().count()).unwrap_or(0));
    for comp in Path::new(clean_target).components() {
        match comp {
            Component::CurDir => {}
            Component::Normal(_) => depth += 1,
            Component::ParentDir => {
                depth -= 1;
                if depth < 0 {
                    return Err(StoreError::Backend(format!(
                        "Symlink escapando do diretório alvo bloqueado: '{}' -> '{clean_target}'",
                        member_rel.display()
                    )));
                }
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err(StoreError::Backend(format!(
                    "Symlink inseguro bloqueado: '{clean_target}'"
                )));
            }
        }
    }
    Ok(())
}

/// Validates a runner directory name and removes it ONLY if it resides directly inside `launcher_dir`.
pub fn remove_runner_safely(launcher_dir: &Path, runner_name: &str) -> StoreResult<PathBuf> {
    let clean = validate_release_tag(runner_name)?;
    let candidate = launcher_dir.join(clean);
    if !candidate.is_dir() {
        return Err(StoreError::Backend(format!(
            "Runner '{clean}' não encontrado em {}",
            launcher_dir.display()
        )));
    }
    let canon_parent = fs::canonicalize(launcher_dir)
        .map_err(|err| StoreError::Backend(format!("Diretório de launcher inválido: {err}")))?;
    let canon_target = fs::canonicalize(&candidate)
        .map_err(|err| StoreError::Backend(format!("Runner inválido: {err}")))?;
    if canon_target.parent() != Some(canon_parent.as_path()) {
        return Err(StoreError::Backend(format!(
            "Remoção bloqueada: '{clean}' escapa do diretório do launcher"
        )));
    }
    fs::remove_dir_all(&canon_target)
        .map_err(|err| StoreError::Backend(format!("Falha ao remover runner '{clean}': {err}")))?;
    Ok(canon_target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_real_ge_proton_and_proton_cachyos_github_release_payloads() {
        let ge_json = r#"[{
            "tag_name": "GE-Proton11-20",
            "name": "GE-Proton11-20 Released",
            "draft": false,
            "prerelease": false,
            "published_at": "2026-12-26T02:56:17Z",
            "assets": [
                {"name": "GE-Proton11-20-aarch64.tar.gz", "browser_download_url": "https://github.com/GloriousEggroll/proton-ge-custom/releases/download/GE-Proton11-20/GE-Proton11-20-aarch64.tar.gz", "size": 683076966},
                {"name": "GE-Proton11-20-x86_64.sha512sum", "browser_download_url": "https://github.com/GloriousEggroll/proton-ge-custom/releases/download/GE-Proton11-20/GE-Proton11-20-x86_64.sha512sum", "size": 159},
                {"name": "GE-Proton11-20-x86_64.tar.gz", "browser_download_url": "https://github.com/GloriousEggroll/proton-ge-custom/releases/download/GE-Proton11-20/GE-Proton11-20-x86_64.tar.gz", "size": 599302131}
            ]
        }]"#;
        let ge = parse_github_releases_json(RunnerFamily::GeProton, ge_json, false)
            .expect("parse GE-Proton");
        assert_eq!(ge.len(), 1);
        assert_eq!(ge[0].tag, "GE-Proton11-20");
        assert_eq!(ge[0].asset_name, "GE-Proton11-20-x86_64.tar.gz");
        assert_eq!(ge[0].checksum_algo, Some(ChecksumAlgo::Sha512));
        assert!(
            ge[0]
                .checksum_url
                .as_deref()
                .unwrap_or("")
                .ends_with(".sha512sum")
        );

        let cachy_json = r#"[{
            "tag_name": "cachyos-11.0-20261204-slr",
            "name": "Proton-CachyOS 11.0 SLR",
            "draft": false,
            "prerelease": false,
            "published_at": "2026-12-16T21:10:30Z",
            "assets": [
                {"name": "proton-cachyos-11.0-20261204-slr-arm64.tar.xz", "browser_download_url": "https://github.com/CachyOS/proton-cachyos/releases/download/cachyos-11.0-20261204-slr/proton-cachyos-11.0-20261204-slr-arm64.tar.xz", "size": 373074092},
                {"name": "proton-cachyos-11.0-20261204-slr-x86_64.sha512sum", "browser_download_url": "https://github.com/CachyOS/proton-cachyos/releases/download/cachyos-11.0-20261204-slr/proton-cachyos-11.0-20261204-slr-x86_64.sha512sum", "size": 177},
                {"name": "proton-cachyos-11.0-20261204-slr-x86_64.tar.xz", "browser_download_url": "https://github.com/CachyOS/proton-cachyos/releases/download/cachyos-11.0-20261204-slr/proton-cachyos-11.0-20261204-slr-x86_64.tar.xz", "size": 349527564},
                {"name": "proton-cachyos-11.0-20261204-slr-x86_64_v3.sha512sum", "browser_download_url": "https://github.com/CachyOS/proton-cachyos/releases/download/cachyos-11.0-20261204-slr/proton-cachyos-11.0-20261204-slr-x86_64_v3.sha512sum", "size": 180},
                {"name": "proton-cachyos-11.0-20261204-slr-x86_64_v3.tar.xz", "browser_download_url": "https://github.com/CachyOS/proton-cachyos/releases/download/cachyos-11.0-20261204-slr/proton-cachyos-11.0-20261204-slr-x86_64_v3.tar.xz", "size": 349338724}
            ]
        }]"#;
        let generic = parse_github_releases_json(RunnerFamily::ProtonCachyos, cachy_json, false)
            .expect("parse generic x86_64");
        assert_eq!(
            generic[0].asset_name,
            "proton-cachyos-11.0-20261204-slr-x86_64.tar.xz"
        );
        assert_eq!(generic[0].checksum_algo, Some(ChecksumAlgo::Sha512));

        let v3 = parse_github_releases_json(RunnerFamily::ProtonCachyos, cachy_json, true)
            .expect("parse x86_64_v3");
        assert_eq!(
            v3[0].asset_name,
            "proton-cachyos-11.0-20261204-slr-x86_64_v3.tar.xz"
        );
    }

    #[test]
    fn checksum_verification_detects_valid_and_tampered_payloads() {
        let payload = b"lottusos-proton-ge-test-archive";
        let expected_512 = hex_lower(&Sha512::digest(payload));
        let sum_file = format!("{expected_512}  GE-Proton11-20-x86_64.tar.gz\n");
        let parsed = parse_checksum_file(&sum_file, "GE-Proton11-20-x86_64.tar.gz")
            .expect("parse sha512sum");
        assert_eq!(parsed, expected_512);
        verify_bytes_checksum(payload, &parsed, ChecksumAlgo::Sha512).expect("valid sha512");
        assert!(verify_bytes_checksum(b"tampered", &parsed, ChecksumAlgo::Sha512).is_err());

        let expected_256 = hex_lower(&Sha256::digest(payload));
        verify_bytes_checksum(payload, &expected_256, ChecksumAlgo::Sha256).expect("valid sha256");
    }

    #[test]
    fn tarball_path_traversal_and_symlink_escape_defense_blocks_attacks() {
        let safe_listing = "\
drwxr-xr-x user/user 0 2026-12-26 02:56 GE-Proton11-20/
-rw-r--r-- user/user 120 2026-12-26 02:56 GE-Proton11-20/compatibilitytool.vdf
lrwxrwxrwx user/user 0 2026-12-26 02:56 GE-Proton11-20/files/lib/libfoo.so -> libfoo.so.1
lrwxrwxrwx user/user 0 2026-12-26 02:56 GE-Proton11-20/files/bin/wine -> ../lib/wine
";
        assert_eq!(validate_tar_tvf_listing(safe_listing).expect("safe tar"), 4);

        for attack in [
            "-rw-r--r-- root/root 10 2026-12-26 00:00 ../evil.sh\n",
            "-rw-r--r-- root/root 10 2026-12-26 00:00 /etc/cron.d/pwn\n",
            "-rw-r--r-- root/root 10 2026-12-26 00:00 GE-Proton/../../escape\n",
            "lrwxrwxrwx root/root 0 2026-12-26 00:00 GE-Proton/pwn -> /etc/shadow\n",
            "lrwxrwxrwx root/root 0 2026-12-26 00:00 GE-Proton/pwn -> ../../outside\n",
        ] {
            assert!(
                validate_tar_tvf_listing(attack).is_err(),
                "attack not blocked: {attack}"
            );
        }
    }

    #[test]
    fn detects_launchers_and_removes_user_runner_safely_in_temp_home() {
        let base = std::env::temp_dir().join(format!("lottus_runners_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let home = base.join("home");
        let sys_steam = base.join("usr/share/steam/compatibilitytools.d");
        let user_compat = home.join(".local/share/Steam/compatibilitytools.d");
        fs::create_dir_all(user_compat.join("GE-Proton11-20")).expect("create user ge");
        fs::create_dir_all(sys_steam.join("proton-cachyos-slr")).expect("create sys cachy");

        let targets = detect_launchers_from_paths(&home, &sys_steam);
        let steam = targets
            .iter()
            .find(|t| t.kind == LauncherKind::Steam)
            .expect("steam");
        assert!(steam.detected);
        assert_eq!(steam.installed_runners.len(), 2);
        assert!(
            steam
                .installed_runners
                .iter()
                .any(|r| r.name == "GE-Proton11-20" && r.removable)
        );
        assert!(
            steam
                .installed_runners
                .iter()
                .any(|r| r.name == "proton-cachyos-slr" && !r.removable)
        );

        remove_runner_safely(&user_compat, "GE-Proton11-20").expect("safe remove");
        assert!(!user_compat.join("GE-Proton11-20").exists());
        assert!(remove_runner_safely(&user_compat, "../Steam").is_err());

        let _ = fs::remove_dir_all(&base);
    }
}

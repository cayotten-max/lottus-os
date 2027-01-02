//! **Lottus `AppBox` (Stage 5.1)** — Safe, rootless, daemon-free `AppImage` installer and manager
//! (`#![forbid(unsafe_code)]`).
//!
//! Architecture (inspired by Gear Lever, 100% native Safe Rust):
//! - **NEVER** requires `root`/`sudo`, background daemons, or `binfmt_misc`.
//! - **NEVER** executes untrusted `.AppImage` binaries during inspection: parses the ELF header in
//!   pure Rust to locate the Type 2 `SquashFS` offset and extracts only the root `.desktop` file
//!   and primary icon via `unsquashfs` inside an isolated temporary directory.
//! - Operates strictly in user space (`~/Applications/`, `~/.local/share/applications/`,
//!   `~/.local/share/icons/lottus-appbox/`, `~/.local/share/lottus/appbox/registry.json`).
//! - Integrates natively with **Lottus App Harmonizer** (`lottus-appbox-<slug>`): updates preserve
//!   existing per-app compatibility profiles and clean removal strips all `AppBox` + Harmonizer
//!   artifacts without leaving orphan files.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::app_harmonizer::{
    HARMONIZER_MANAGED_MARKER, HarmonizerPaths, apply_app_profile, get_app_status,
    reset_app_profile,
};
use crate::error::{CoreResult, PlatformError};

/// Header comment tagging `.desktop` entries created and owned by **Lottus `AppBox`**.
pub const APPBOX_MANAGED_MARKER: &str = "# Managed by Lottus AppBox";

/// Desktop ID prefix ensuring zero collisions with system packages and clean Harmonizer lookup.
pub const APPBOX_DESKTOP_PREFIX: &str = "lottus-appbox-";

const ELF_MAGIC: [u8; 4] = [0x7F, b'E', b'L', b'F'];
const APPIMAGE_TYPE2_MAGIC: [u8; 3] = [0x41, 0x49, 0x02];
const APPIMAGE_TYPE1_MAGIC: [u8; 3] = [0x41, 0x49, 0x01];
const SQUASHFS_MAGIC_LE: [u8; 4] = *b"hsqs";
const MAX_SQUASHFS_SCAN_BYTES: u64 = 4 * 1024 * 1024;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

/// Detected binary container format of an `.AppImage` file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppImageFormat {
    /// Modern Type 2 `AppImage` (`ELF` runtime + `SquashFS` payload).
    Type2SquashFs,
    /// Legacy Type 1 `AppImage` (`ELF` runtime + `ISO9660` payload).
    Type1Iso9660,
    /// Standard `ELF` executable without explicit `AI` magic bytes (handled with safe fallback).
    UnknownElf,
}

impl AppImageFormat {
    /// Canonical machine-readable slug.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Type2SquashFs => "type2_squashfs",
            Self::Type1Iso9660 => "type1_iso9660",
            Self::UnknownElf => "unknown_elf",
        }
    }

    /// Concise Portuguese label for UI and CLI.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Type2SquashFs => "AppImage Type 2 (SquashFS)",
            Self::Type1Iso9660 => "AppImage Type 1 (Legado ISO9660)",
            Self::UnknownElf => "Executável ELF / AppImage Genérico",
        }
    }
}

/// Safe metadata snapshot returned by inspecting an `.AppImage` without executing it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppImageInspection {
    /// Canonical source path of the `.AppImage`.
    pub source_path: String,
    /// File size in bytes.
    pub size_bytes: u64,
    /// Full lowercase hexadecimal `SHA-256` digest.
    pub sha256: String,
    /// Short 12-character `SHA-256` fingerprint.
    pub sha256_short: String,
    /// Detected `AppImage` format.
    pub format: AppImageFormat,
    /// Localized format label.
    pub format_label: String,
    /// Byte offset where the embedded `SquashFS` filesystem starts, if Type 2.
    pub squashfs_offset: Option<u64>,
    /// Safe sanitized slug (`[a-z0-9-]+`).
    pub slug: String,
    /// Associated desktop ID (`lottus-appbox-<slug>`), also used by **Lottus App Harmonizer**.
    pub desktop_id: String,
    /// Human-readable application name (from embedded `.desktop` or cleaned filename).
    pub name: String,
    /// Optional detected version string.
    pub version: Option<String>,
    /// Short application description.
    pub comment: String,
    /// Categories parsed from embedded `.desktop` (or `"Utility;"`).
    pub categories: String,
    /// Optional preview icon file extracted safely into user cache.
    pub preview_icon_path: Option<String>,
    /// `true` when an entry with this slug is already installed (install will perform clean update).
    pub already_installed: bool,
    /// `true` when host `FUSE` support (`/dev/fuse`) is available.
    pub fuse_available: bool,
    /// Recommended `--appimage-extract-and-run` fallback flag (true when `/dev/fuse` is absent).
    pub recommend_extract_and_run: bool,
    /// Embedded `.desktop` raw content if extracted safely.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extracted_desktop_content: Option<String>,
}

/// Persisted entry inside `~/.local/share/lottus/appbox/registry.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppBoxEntry {
    /// Stable unique slug (`[a-z0-9-]+`).
    pub id: String,
    /// Managed desktop file stem (`lottus-appbox-<id>`) for **Lottus App Harmonizer** integration.
    pub desktop_id: String,
    /// Display name.
    pub name: String,
    /// Optional detected version string.
    pub version: Option<String>,
    /// Short description.
    pub comment: String,
    /// Installed executable path inside `~/Applications/`.
    pub installed_path: String,
    /// Original file path at install time.
    pub original_source_path: String,
    /// Managed `.desktop` path in `~/.local/share/applications/`.
    pub desktop_path: String,
    /// Managed icon path in `~/.local/share/icons/lottus-appbox/` (if extracted).
    pub icon_path: Option<String>,
    /// Short 12-char `SHA-256` fingerprint.
    pub sha256_short: String,
    /// File size in bytes.
    pub size_bytes: u64,
    /// Detected `AppImage` format slug.
    pub format: AppImageFormat,
    /// Whether `APPIMAGE_EXTRACT_AND_RUN=1` / `--appimage-extract-and-run` is enabled for launch.
    pub extract_and_run: bool,
    /// Unix epoch seconds of install/last update.
    pub installed_at_epoch: u64,
    /// `true` when a **Lottus App Harmonizer** profile is currently active on `desktop_id`.
    #[serde(default)]
    pub harmonized: bool,
    /// Compact summary of the active Harmonizer profile, if any.
    #[serde(default)]
    pub harmonizer_summary: String,
}

/// Options controlling how an `.AppImage` is installed by **Lottus `AppBox`**.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AppBoxInstallOptions {
    /// Move the source `.AppImage` into `~/Applications/` instead of copying.
    pub move_file: bool,
    /// Force `--appimage-extract-and-run` (`APPIMAGE_EXTRACT_AND_RUN=1`) for FUSE-less compatibility.
    pub extract_and_run: bool,
    /// Optional custom display name overriding metadata.
    pub custom_name: Option<String>,
}

/// Structured result returned after installing, updating, or removing an `AppImage`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppBoxMutationReport {
    /// Operation performed (`"install"`, `"update"`, or `"remove"`).
    pub action: String,
    /// Entry affected (post-install state or removed entry metadata).
    pub entry: AppBoxEntry,
    /// `true` when a prior **Lottus App Harmonizer** profile was preserved during an update.
    pub harmonizer_preserved: bool,
    /// Clear Portuguese feedback message.
    pub message: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct AppBoxRegistryFile {
    schema_version: u32,
    apps: Vec<AppBoxEntry>,
}

/// Injectable filesystem layout for deterministic offline tests and clean host operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppBoxPaths {
    /// User `AppImage` storage directory (`~/Applications`).
    pub applications_dir: PathBuf,
    /// User `.desktop` entries directory (`~/.local/share/applications`).
    pub desktop_dir: PathBuf,
    /// Extracted icon storage directory (`~/.local/share/icons/lottus-appbox`).
    pub icons_dir: PathBuf,
    /// Registry file path (`~/.local/share/lottus/appbox/registry.json`).
    pub registry_path: PathBuf,
    /// Preview icon cache directory (`~/.cache/lottus-appbox`).
    pub preview_cache_dir: PathBuf,
    /// Associated **Lottus App Harmonizer** paths for seamless profile preservation & cleanup.
    pub harmonizer_paths: HarmonizerPaths,
    /// When `true`, invokes `update-desktop-database` and `kbuildsycoca6` after mutations.
    pub refresh_desktop_cache: bool,
}

impl AppBoxPaths {
    /// Resolves standard rootless XDG/Linux user-space paths for the running user.
    #[must_use]
    pub fn host() -> Self {
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map_or_else(|| PathBuf::from("/tmp"), PathBuf::from);
        let xdg_data_home = std::env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map_or_else(|| home.join(".local/share"), PathBuf::from);
        let xdg_cache_home = std::env::var_os("XDG_CACHE_HOME")
            .filter(|v| !v.is_empty())
            .map_or_else(|| home.join(".cache"), PathBuf::from);

        Self {
            applications_dir: home.join("Applications"),
            desktop_dir: xdg_data_home.join("applications"),
            icons_dir: xdg_data_home.join("icons/lottus-appbox"),
            registry_path: xdg_data_home.join("lottus/appbox/registry.json"),
            preview_cache_dir: xdg_cache_home.join("lottus-appbox"),
            harmonizer_paths: HarmonizerPaths::host(),
            refresh_desktop_cache: true,
        }
    }
}

fn appbox_err(message: impl Into<String>) -> PlatformError {
    PlatformError::Backend {
        backend: "appbox",
        message: message.into(),
    }
}

fn io_err(path: &Path, err: &std::io::Error) -> PlatformError {
    appbox_err(format!("{}: {err}", path.display()))
}

/// Sanitizes an arbitrary filename or app title into a safe lowercase slug (`[a-z0-9-]+`)
/// immune to path traversal (`../`, `/`, `\`) and shell metacharacters.
#[must_use]
pub fn sanitize_appimage_slug(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or(raw).trim();

    let without_ext = strip_case_insensitive_suffix(base, ".appimage");
    let stripped = strip_arch_and_version_tail(without_ext);

    let mut slug = String::new();
    let mut prev_dash = false;
    for ch in stripped.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
    }
    let trimmed = slug.trim_matches('-');
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        "appimage".to_owned()
    } else {
        trimmed.chars().take(64).collect()
    }
}

fn strip_case_insensitive_suffix<'a>(s: &'a str, suffix: &str) -> &'a str {
    if s.len() >= suffix.len() {
        let split = s.len() - suffix.len();
        if s.is_char_boundary(split) && s[split..].eq_ignore_ascii_case(suffix) {
            return &s[..split];
        }
    }
    s
}

fn strip_arch_and_version_tail(raw: &str) -> &str {
    let mut cur = raw.trim();
    for suffix in [
        "-x86_64", "_x86_64", ".x86_64", "-x86-64", "-amd64", "_amd64", "-linux", "_linux",
        "-linux64", "-64bit",
    ] {
        cur = strip_case_insensitive_suffix(cur, suffix);
    }
    // Strip trailing `-v1.2.3` or `_1.2.3` version segments so updates map to the same slug
    if let Some(pos) = cur.rfind(['-', '_']) {
        let tail = &cur[pos + 1..];
        let trimmed_v = tail
            .strip_prefix('v')
            .or_else(|| tail.strip_prefix('V'))
            .unwrap_or(tail);
        if !trimmed_v.is_empty()
            && trimmed_v.chars().next().is_some_and(|c| c.is_ascii_digit())
            && trimmed_v
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '~'))
            && trimmed_v.contains('.')
            && pos > 0
        {
            return &cur[..pos];
        }
    }
    cur
}

fn extract_version_from_filename(filename: &str) -> Option<String> {
    let base = strip_case_insensitive_suffix(filename, ".appimage");
    for token in base.split(['-', '_']) {
        let cleaned = token
            .strip_prefix('v')
            .or_else(|| token.strip_prefix('V'))
            .unwrap_or(token);
        if cleaned.chars().next().is_some_and(|c| c.is_ascii_digit())
            && cleaned.contains('.')
            && cleaned
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '~'))
        {
            return Some(cleaned.to_owned());
        }
    }
    None
}

fn human_name_from_filename(filename: &str) -> String {
    let base = strip_case_insensitive_suffix(filename, ".appimage");
    let clean = strip_arch_and_version_tail(base).replace(['_', '-'], " ");
    let trimmed = clean.trim();
    if trimmed.is_empty() {
        "Aplicativo AppImage".to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// Parses an `ELF` binary header in pure Safe Rust to validate `AppImage` magic bytes and compute
/// the exact embedded `SquashFS` payload offset (for Type 2 `AppImage`s) without executing anything.
pub fn probe_elf_appimage(path: &Path) -> CoreResult<(AppImageFormat, Option<u64>)> {
    let mut file = File::open(path).map_err(|e| io_err(path, &e))?;
    let file_len = file.metadata().map_err(|e| io_err(path, &e))?.len();
    if file_len < 64 {
        return Err(appbox_err(format!(
            "arquivo '{}' é pequeno demais ({file_len} bytes) para ser um AppImage válido",
            path.display()
        )));
    }

    let mut hdr = [0u8; 64];
    file.read_exact(&mut hdr).map_err(|e| io_err(path, &e))?;
    if hdr[0..4] != ELF_MAGIC {
        return Err(appbox_err(format!(
            "arquivo '{}' não possui cabeçalho ELF válido (não é um AppImage executável)",
            path.display()
        )));
    }

    let magic = [hdr[8], hdr[9], hdr[10]];
    if magic == APPIMAGE_TYPE1_MAGIC {
        return Ok((AppImageFormat::Type1Iso9660, None));
    }

    let candidate_offset = compute_elf_end_offset(&hdr);
    if let Some(off) = candidate_offset
        && off >= 64
        && off + 4 <= file_len
        && has_squashfs_magic_at(&mut file, off)?
    {
        return Ok((AppImageFormat::Type2SquashFs, Some(off)));
    }

    // Bounded fallback scan for `hsqs` magic when ELF section headers were stripped or padded
    if magic == APPIMAGE_TYPE2_MAGIC {
        if let Some(off) = scan_for_squashfs_magic(&mut file, file_len)? {
            return Ok((AppImageFormat::Type2SquashFs, Some(off)));
        }
        return Ok((AppImageFormat::Type2SquashFs, candidate_offset));
    }

    if let Some(off) = scan_for_squashfs_magic(&mut file, file_len)? {
        return Ok((AppImageFormat::Type2SquashFs, Some(off)));
    }

    Ok((AppImageFormat::UnknownElf, None))
}

fn compute_elf_end_offset(hdr: &[u8; 64]) -> Option<u64> {
    let ei_class = hdr[4];
    let ei_data = hdr[5];
    let little = match ei_data {
        1 => true,
        2 => false,
        _ => return None,
    };

    match ei_class {
        // ELF64: e_shoff @ 40..48, e_shentsize @ 58..60, e_shnum @ 60..62
        2 => {
            let shoff = if little {
                u64::from_le_bytes(hdr[40..48].try_into().ok()?)
            } else {
                u64::from_be_bytes(hdr[40..48].try_into().ok()?)
            };
            let shentsize = if little {
                u16::from_le_bytes(hdr[58..60].try_into().ok()?)
            } else {
                u16::from_be_bytes(hdr[58..60].try_into().ok()?)
            };
            let shnum = if little {
                u16::from_le_bytes(hdr[60..62].try_into().ok()?)
            } else {
                u16::from_be_bytes(hdr[60..62].try_into().ok()?)
            };
            if shoff == 0 || shentsize == 0 || shnum == 0 {
                return None;
            }
            shoff.checked_add(u64::from(shentsize).checked_mul(u64::from(shnum))?)
        }
        // ELF32: e_shoff @ 32..36, e_shentsize @ 46..48, e_shnum @ 48..50
        1 => {
            let shoff = if little {
                u32::from_le_bytes(hdr[32..36].try_into().ok()?)
            } else {
                u32::from_be_bytes(hdr[32..36].try_into().ok()?)
            };
            let shentsize = if little {
                u16::from_le_bytes(hdr[46..48].try_into().ok()?)
            } else {
                u16::from_be_bytes(hdr[46..48].try_into().ok()?)
            };
            let shnum = if little {
                u16::from_le_bytes(hdr[48..50].try_into().ok()?)
            } else {
                u16::from_be_bytes(hdr[48..50].try_into().ok()?)
            };
            if shoff == 0 || shentsize == 0 || shnum == 0 {
                return None;
            }
            u64::from(shoff).checked_add(u64::from(shentsize).checked_mul(u64::from(shnum))?)
        }
        _ => None,
    }
}

fn has_squashfs_magic_at(file: &mut File, offset: u64) -> CoreResult<bool> {
    file.seek(SeekFrom::Start(offset))
        .map_err(|e| appbox_err(format!("seek falhou no offset {offset}: {e}")))?;
    let mut buf = [0u8; 4];
    if file.read_exact(&mut buf).is_err() {
        return Ok(false);
    }
    Ok(buf == SQUASHFS_MAGIC_LE)
}

fn scan_for_squashfs_magic(file: &mut File, file_len: u64) -> CoreResult<Option<u64>> {
    let limit = usize::try_from(file_len.min(MAX_SQUASHFS_SCAN_BYTES)).unwrap_or(0);
    if limit < 68 {
        return Ok(None);
    }
    file.seek(SeekFrom::Start(64))
        .map_err(|e| appbox_err(format!("seek falhou: {e}")))?;
    let mut buf = vec![0u8; limit - 64];
    let n = file
        .read(&mut buf)
        .map_err(|e| appbox_err(format!("leitura falhou: {e}")))?;
    let slice = &buf[..n];
    for pos in 0..slice.len().saturating_sub(4) {
        if slice[pos..pos + 4] == SQUASHFS_MAGIC_LE {
            return Ok(Some(64 + pos as u64));
        }
    }
    Ok(None)
}

fn sha256_file(path: &Path) -> CoreResult<(String, u64)> {
    let mut file = File::open(path).map_err(|e| io_err(path, &e))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 65_536];
    let mut total: u64 = 0;
    loop {
        let read = file.read(&mut buf).map_err(|e| io_err(path, &e))?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
        total = total.saturating_add(read as u64);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(hex, "{b:02x}");
    }
    Ok((hex, total))
}

#[derive(Debug, Default)]
struct ExtractedPayload {
    desktop_content: Option<String>,
    icon_bytes: Option<(Vec<u8>, String)>,
}

#[allow(clippy::too_many_lines)]
fn extract_squashfs_metadata_safe(path: &Path, offset: u64) -> ExtractedPayload {
    let mut result = ExtractedPayload::default();

    let Ok(list_out) = Command::new("unsquashfs")
        .arg("-o")
        .arg(offset.to_string())
        .arg("-lc")
        .arg("-d")
        .arg("")
        .arg(path)
        .output()
    else {
        return result;
    };
    if !list_out.status.success() {
        return result;
    }

    let listing = String::from_utf8_lossy(&list_out.stdout);
    let mut root_desktop: Option<String> = None;
    let mut candidates: Vec<String> = Vec::new();
    let mut all_files: Vec<String> = Vec::new();

    for raw_line in listing.lines() {
        let clean = raw_line.trim().trim_start_matches('/');
        if clean.is_empty() || !is_safe_archive_relpath(clean) {
            continue;
        }
        all_files.push(clean.to_owned());
        if !clean.contains('/') && clean.ends_with(".desktop") && root_desktop.is_none() {
            root_desktop = Some(clean.to_owned());
        }
        if clean == ".DirIcon"
            || (!clean.contains('/')
                && Path::new(clean).extension().is_some_and(|e| {
                    e.eq_ignore_ascii_case("svg") || e.eq_ignore_ascii_case("png")
                }))
        {
            candidates.push(clean.to_owned());
        }
    }

    if root_desktop.is_none() {
        root_desktop = all_files
            .iter()
            .find(|p| p.ends_with(".desktop") && p.starts_with("usr/share/applications/"))
            .cloned();
    }

    let temp_dir = std::env::temp_dir().join(format!(
        "lottus-appbox-inspect-{}-{}",
        std::process::id(),
        TEMP_SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&temp_dir);

    let mut extract_targets: Vec<String> = Vec::new();
    if let Some(ref d) = root_desktop {
        extract_targets.push(d.clone());
    }
    for c in candidates.iter().take(6) {
        if !extract_targets.contains(c) {
            extract_targets.push(c.clone());
        }
    }

    if extract_targets.is_empty() {
        return result;
    }

    let mut cmd = Command::new("unsquashfs");
    cmd.arg("-o")
        .arg(offset.to_string())
        .arg("-f")
        .arg("-no-xattrs")
        .arg("-d")
        .arg(&temp_dir)
        .arg(path);
    for t in &extract_targets {
        cmd.arg(t);
    }
    let _ = cmd.output();

    if let Some(ref rel_desktop) = root_desktop
        && let Some(content) = read_file_inside_root(&temp_dir, rel_desktop)
    {
        // If the .desktop references an icon inside usr/share/icons, extract it too if not already found
        let icon_name = parse_desktop_kv(&content, "Icon");
        result.desktop_content = Some(content);
        if let Some(icon_key) = icon_name
            && !icon_key.is_empty()
        {
            let icon_match = all_files.iter().find(|f| {
                let fname = Path::new(f)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("");
                fname == format!("{icon_key}.svg")
                    || fname == format!("{icon_key}.png")
                    || fname == icon_key
            });
            if let Some(rel_icon) = icon_match
                && !extract_targets.contains(rel_icon)
            {
                let _ = Command::new("unsquashfs")
                    .arg("-o")
                    .arg(offset.to_string())
                    .arg("-f")
                    .arg("-no-xattrs")
                    .arg("-d")
                    .arg(&temp_dir)
                    .arg(path)
                    .arg(rel_icon)
                    .output();
                candidates.insert(0, rel_icon.clone());
            }
        }
    }

    // Resolve the best valid PNG or SVG icon strictly inside `temp_dir`
    for cand in &candidates {
        if let Some((bytes, ext)) = read_icon_inside_root(&temp_dir, cand) {
            result.icon_bytes = Some((bytes, ext));
            break;
        }
    }

    let _ = fs::remove_dir_all(&temp_dir);
    result
}

fn is_safe_archive_relpath(rel: &str) -> bool {
    let p = Path::new(rel);
    !p.is_absolute() && p.components().all(|c| matches!(c, Component::Normal(_)))
}

fn read_file_inside_root(root: &Path, rel: &str) -> Option<String> {
    let canonical_root = fs::canonicalize(root).ok()?;
    let target = fs::canonicalize(root.join(rel)).ok()?;
    if !target.starts_with(&canonical_root) || !target.is_file() {
        return None;
    }
    fs::read_to_string(target).ok()
}

fn read_icon_inside_root(root: &Path, rel: &str) -> Option<(Vec<u8>, String)> {
    let canonical_root = fs::canonicalize(root).ok()?;
    let target = fs::canonicalize(root.join(rel)).ok()?;
    if !target.starts_with(&canonical_root) || !target.is_file() {
        return None;
    }
    let meta = fs::metadata(&target).ok()?;
    if meta.len() == 0 || meta.len() > 8 * 1024 * 1024 {
        return None;
    }
    let bytes = fs::read(&target).ok()?;
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some((bytes, "png".to_owned()));
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]).to_ascii_lowercase();
    if head.contains("<svg") {
        return Some((bytes, "svg".to_owned()));
    }
    None
}

fn parse_desktop_kv(content: &str, key: &str) -> Option<String> {
    let mut in_entry = false;
    let pt_key = format!("{key}[pt_BR]");
    let mut fallback: Option<String> = None;
    for raw in content.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let k = k.trim();
            let v = v.trim();
            if k == pt_key && !v.is_empty() {
                return Some(v.to_owned());
            }
            if k == key && !v.is_empty() {
                fallback = Some(v.to_owned());
            }
        }
    }
    fallback
}

/// Safely inspects an `.AppImage` file without executing it, extracting metadata and preview icon.
pub fn inspect_appimage(paths: &AppBoxPaths, file_path: &Path) -> CoreResult<AppImageInspection> {
    if !file_path.is_file() {
        return Err(PlatformError::NotFound {
            resource: "appimage",
            id: file_path.display().to_string(),
        });
    }

    let (format, squashfs_offset) = probe_elf_appimage(file_path)?;
    let (sha256, size_bytes) = sha256_file(file_path)?;
    let sha256_short = sha256.chars().take(12).collect::<String>();

    let filename = file_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("app.AppImage");

    let extracted = match (format, squashfs_offset) {
        (AppImageFormat::Type2SquashFs, Some(off)) => {
            extract_squashfs_metadata_safe(file_path, off)
        }
        _ => ExtractedPayload::default(),
    };

    let desktop_name = extracted
        .desktop_content
        .as_deref()
        .and_then(|c| parse_desktop_kv(c, "Name"));
    let desktop_comment = extracted.desktop_content.as_deref().and_then(|c| {
        parse_desktop_kv(c, "Comment").or_else(|| parse_desktop_kv(c, "GenericName"))
    });
    let desktop_version = extracted
        .desktop_content
        .as_deref()
        .and_then(|c| parse_desktop_kv(c, "X-AppImage-Version"));
    let desktop_categories = extracted
        .desktop_content
        .as_deref()
        .and_then(|c| parse_desktop_kv(c, "Categories"))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Utility;".to_owned());

    let name = desktop_name.unwrap_or_else(|| human_name_from_filename(filename));
    let slug = sanitize_appimage_slug(&name);
    let desktop_id = format!("{APPBOX_DESKTOP_PREFIX}{slug}");
    let version = desktop_version.or_else(|| extract_version_from_filename(filename));
    let comment = desktop_comment
        .unwrap_or_else(|| format!("Aplicativo AppImage gerenciado pelo Lottus AppBox ({slug})"));

    let preview_icon_path = if let Some((ref bytes, ref ext)) = extracted.icon_bytes {
        let _ = fs::create_dir_all(&paths.preview_cache_dir);
        let p = paths
            .preview_cache_dir
            .join(format!("preview-{sha256_short}.{ext}"));
        if fs::write(&p, bytes).is_ok() {
            Some(p.to_string_lossy().into_owned())
        } else {
            None
        }
    } else {
        None
    };

    let registry = load_registry(paths);
    let already_installed = registry.apps.iter().any(|a| a.id == slug);
    let fuse_available = Path::new("/dev/fuse").exists();

    Ok(AppImageInspection {
        source_path: fs::canonicalize(file_path)
            .unwrap_or_else(|_| file_path.to_path_buf())
            .to_string_lossy()
            .into_owned(),
        size_bytes,
        sha256,
        sha256_short,
        format,
        format_label: format.label().to_owned(),
        squashfs_offset,
        slug,
        desktop_id,
        name,
        version,
        comment,
        categories: desktop_categories,
        preview_icon_path,
        already_installed,
        fuse_available,
        recommend_extract_and_run: !fuse_available,
        extracted_desktop_content: extracted.desktop_content,
    })
}

/// Convenience host wrapper for [`inspect_appimage`].
pub fn inspect_host_appimage(file_path: &Path) -> CoreResult<AppImageInspection> {
    inspect_appimage(&AppBoxPaths::host(), file_path)
}

/// Lists all `AppImage`s currently installed and tracked by **Lottus `AppBox`**, enriched with
/// live **Lottus App Harmonizer** profile status.
#[must_use]
pub fn list_installed_appimages(paths: &AppBoxPaths) -> Vec<AppBoxEntry> {
    let mut entries = load_registry(paths).apps;
    for entry in &mut entries {
        if let Some(harm) = get_app_status(&paths.harmonizer_paths, &entry.desktop_id) {
            entry.harmonized = harm.managed_by_lottus;
            entry.harmonizer_summary = harm.summary;
        } else {
            entry.harmonized = false;
            "Padrão do sistema".clone_into(&mut entry.harmonizer_summary);
        }
    }
    entries.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    entries
}

/// Convenience host wrapper for [`list_installed_appimages`].
#[must_use]
pub fn list_host_installed_appimages() -> Vec<AppBoxEntry> {
    list_installed_appimages(&AppBoxPaths::host())
}

/// Installs (or cleanly updates) an `.AppImage` into user space without root privileges.
///
/// If updating an already installed `AppImage`, any active **Lottus App Harmonizer** profile on
/// `lottus-appbox-<slug>` is preserved automatically.
#[allow(clippy::too_many_lines)]
pub fn install_appimage(
    paths: &AppBoxPaths,
    source_path: &Path,
    options: &AppBoxInstallOptions,
) -> CoreResult<AppBoxMutationReport> {
    let inspection = inspect_appimage(paths, source_path)?;
    let display_name = options
        .custom_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map_or_else(|| inspection.name.clone(), ToOwned::to_owned);
    let slug = sanitize_appimage_slug(&display_name);
    let desktop_id = format!("{APPBOX_DESKTOP_PREFIX}{slug}");

    // Check if an active Lottus App Harmonizer profile exists before rewriting .desktop
    let prior_harmonizer = get_app_status(&paths.harmonizer_paths, &desktop_id)
        .filter(|entry| entry.managed_by_lottus)
        .map(|entry| entry.active_profile);

    fs::create_dir_all(&paths.applications_dir).map_err(|e| io_err(&paths.applications_dir, &e))?;
    fs::create_dir_all(&paths.desktop_dir).map_err(|e| io_err(&paths.desktop_dir, &e))?;
    fs::create_dir_all(&paths.icons_dir).map_err(|e| io_err(&paths.icons_dir, &e))?;

    let target_appimage = paths.applications_dir.join(format!("{slug}.AppImage"));
    let src_canon = fs::canonicalize(source_path).unwrap_or_else(|_| source_path.to_path_buf());
    let dst_canon = fs::canonicalize(&target_appimage).unwrap_or_else(|_| target_appimage.clone());

    if src_canon != dst_canon {
        if options.move_file {
            if fs::rename(source_path, &target_appimage).is_err() {
                fs::copy(source_path, &target_appimage)
                    .map_err(|e| io_err(&target_appimage, &e))?;
                let _ = fs::remove_file(source_path);
            }
        } else {
            fs::copy(source_path, &target_appimage).map_err(|e| io_err(&target_appimage, &e))?;
        }
    }
    set_executable_permissions(&target_appimage)?;

    // Persist extracted icon (removing stale icon extensions for this slug)
    let icon_path = persist_appbox_icon(paths, &slug, inspection.preview_icon_path.as_deref())?;

    // If Harmonizer previously backed up this user-only desktop file, clean the stale backup so
    // re-applying Harmonizer captures the freshly updated AppBox .desktop as the new clean base.
    let harm_backup = paths
        .harmonizer_paths
        .backup_dir
        .join("desktop")
        .join(format!("{desktop_id}.desktop"));
    let _ = fs::remove_file(&harm_backup);

    let desktop_path = paths.desktop_dir.join(format!("{desktop_id}.desktop"));
    let desktop_content = build_appbox_desktop_entry(
        &display_name,
        &inspection.comment,
        &inspection.categories,
        &target_appimage,
        icon_path.as_deref(),
        inspection.extracted_desktop_content.as_deref(),
        options.extract_and_run,
    );
    fs::write(&desktop_path, desktop_content).map_err(|e| io_err(&desktop_path, &e))?;

    // Re-apply prior Lottus App Harmonizer profile automatically on update
    let mut harmonizer_preserved = false;
    if let Some(prof) = prior_harmonizer
        && apply_app_profile(&paths.harmonizer_paths, &desktop_id, prof).is_ok()
    {
        harmonizer_preserved = true;
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());

    let mut reg = load_registry(paths);
    let was_update = reg.apps.iter().any(|a| a.id == slug);
    reg.apps.retain(|a| a.id != slug);

    let entry = AppBoxEntry {
        id: slug,
        desktop_id: desktop_id.clone(),
        name: display_name,
        version: inspection.version,
        comment: inspection.comment,
        installed_path: target_appimage.to_string_lossy().into_owned(),
        original_source_path: inspection.source_path,
        desktop_path: desktop_path.to_string_lossy().into_owned(),
        icon_path: icon_path.map(|p| p.to_string_lossy().into_owned()),
        sha256_short: inspection.sha256_short,
        size_bytes: inspection.size_bytes,
        format: inspection.format,
        extract_and_run: options.extract_and_run,
        installed_at_epoch: now,
        harmonized: harmonizer_preserved,
        harmonizer_summary: if harmonizer_preserved {
            "Perfil do App Harmonizer preservado".to_owned()
        } else {
            "Padrão do sistema".to_owned()
        },
    };
    reg.apps.push(entry.clone());
    save_registry(paths, &reg)?;

    if paths.refresh_desktop_cache {
        refresh_desktop_caches(&paths.desktop_dir);
    }

    let action = if was_update { "update" } else { "install" };
    let message = if was_update {
        if harmonizer_preserved {
            format!(
                "'{}' atualizado em ~/Applications/ (perfil do App Harmonizer preservado).",
                entry.name
            )
        } else {
            format!(
                "'{}' atualizado com sucesso em ~/Applications/.",
                entry.name
            )
        }
    } else {
        format!(
            "'{}' instalado e integrado ao menu do KDE Plasma sem root.",
            entry.name
        )
    };

    Ok(AppBoxMutationReport {
        action: action.to_owned(),
        entry,
        harmonizer_preserved,
        message,
    })
}

/// Convenience host wrapper for [`install_appimage`].
pub fn install_host_appimage(
    source_path: &Path,
    options: &AppBoxInstallOptions,
) -> CoreResult<AppBoxMutationReport> {
    install_appimage(&AppBoxPaths::host(), source_path, options)
}

/// Completely uninstalls an `AppImage` managed by **Lottus `AppBox`**, cleaning `~/Applications/`,
/// `~/.local/share/icons/lottus-appbox/`, `~/.local/share/applications/`, `registry.json`, and
/// any corresponding **Lottus App Harmonizer** override/backup.
pub fn remove_appimage(paths: &AppBoxPaths, id_query: &str) -> CoreResult<AppBoxMutationReport> {
    let clean_query = validate_appbox_id(id_query)?;
    let mut reg = load_registry(paths);
    let idx = reg
        .apps
        .iter()
        .position(|a| {
            a.id.eq_ignore_ascii_case(clean_query)
                || a.desktop_id.eq_ignore_ascii_case(clean_query)
                || a.name.eq_ignore_ascii_case(clean_query)
        })
        .ok_or_else(|| PlatformError::NotFound {
            resource: "appbox_app",
            id: clean_query.to_owned(),
        })?;

    let entry = reg.apps.remove(idx);

    // 1. Clean any Lottus App Harmonizer override + backup for this desktop ID first
    let _ = reset_app_profile(&paths.harmonizer_paths, &entry.desktop_id);
    let harm_backup = paths
        .harmonizer_paths
        .backup_dir
        .join("desktop")
        .join(format!("{}.desktop", entry.desktop_id));
    let _ = fs::remove_file(&harm_backup);

    // 2. Remove managed .desktop shortcut (verifying marker so we never delete foreign files)
    let desktop_file = PathBuf::from(&entry.desktop_path);
    if desktop_file.is_file()
        && let Ok(txt) = fs::read_to_string(&desktop_file)
        && (txt.contains(APPBOX_MANAGED_MARKER) || txt.contains(HARMONIZER_MANAGED_MARKER))
    {
        fs::remove_file(&desktop_file).map_err(|e| io_err(&desktop_file, &e))?;
    }

    // 3. Remove installed .AppImage strictly inside `paths.applications_dir`
    let app_file = PathBuf::from(&entry.installed_path);
    if app_file.is_file() && app_file.starts_with(&paths.applications_dir) {
        fs::remove_file(&app_file).map_err(|e| io_err(&app_file, &e))?;
    }

    // 4. Remove extracted icons inside `paths.icons_dir`
    for ext in ["svg", "png", "ico", "xpm"] {
        let icon = paths.icons_dir.join(format!("{}.{ext}", entry.id));
        if icon.is_file() {
            let _ = fs::remove_file(icon);
        }
    }
    if let Some(ref saved_icon) = entry.icon_path {
        let p = PathBuf::from(saved_icon);
        if p.is_file() && p.starts_with(&paths.icons_dir) {
            let _ = fs::remove_file(p);
        }
    }

    // 5. Persist updated registry & refresh desktop menu cache
    save_registry(paths, &reg)?;
    if paths.refresh_desktop_cache {
        refresh_desktop_caches(&paths.desktop_dir);
    }

    Ok(AppBoxMutationReport {
        action: "remove".to_owned(),
        message: format!(
            "'{}' desinstalado completamente (AppImage, ícone, atalho e overrides removidos).",
            entry.name
        ),
        entry,
        harmonizer_preserved: false,
    })
}

/// Convenience host wrapper for [`remove_appimage`].
pub fn remove_host_appimage(id_query: &str) -> CoreResult<AppBoxMutationReport> {
    remove_appimage(&AppBoxPaths::host(), id_query)
}

/// Launches an installed `AppImage` cleanly via desktop launcher (`kioclient` / `gio`) so any
/// **Lottus App Harmonizer** profile applies, falling back to direct `argv` execution.
pub fn launch_installed_appimage(paths: &AppBoxPaths, id_query: &str) -> CoreResult<AppBoxEntry> {
    let clean_query = validate_appbox_id(id_query)?;
    let apps = list_installed_appimages(paths);
    let entry = apps
        .into_iter()
        .find(|a| {
            a.id.eq_ignore_ascii_case(clean_query)
                || a.desktop_id.eq_ignore_ascii_case(clean_query)
                || a.name.eq_ignore_ascii_case(clean_query)
        })
        .ok_or_else(|| PlatformError::NotFound {
            resource: "appbox_app",
            id: clean_query.to_owned(),
        })?;

    // Prefer desktop-file launch so KDE & App Harmonizer env overrides are honored
    if Path::new(&entry.desktop_path).is_file() {
        if Command::new("gio")
            .arg("launch")
            .arg(&entry.desktop_path)
            .spawn()
            .is_ok()
        {
            return Ok(entry);
        }
        if Command::new("kioclient")
            .arg("exec")
            .arg(&entry.desktop_path)
            .spawn()
            .is_ok()
        {
            return Ok(entry);
        }
    }

    let mut cmd = Command::new(&entry.installed_path);
    if entry.extract_and_run {
        cmd.env("APPIMAGE_EXTRACT_AND_RUN", "1")
            .arg("--appimage-extract-and-run");
    }
    cmd.spawn()
        .map_err(|e| appbox_err(format!("falha ao abrir '{}': {e}", entry.installed_path)))?;
    Ok(entry)
}

/// Convenience host wrapper for [`launch_installed_appimage`].
pub fn launch_host_appimage(id_query: &str) -> CoreResult<AppBoxEntry> {
    launch_installed_appimage(&AppBoxPaths::host(), id_query)
}

/// Builds a clean, properly quoted `.desktop` file for an installed `AppImage`, preserving
/// `%U`/`%F` field codes, MIME types, and `StartupWMClass` from embedded metadata.
#[must_use]
pub fn build_appbox_desktop_entry(
    name: &str,
    comment: &str,
    categories: &str,
    installed_appimage: &Path,
    icon_path: Option<&Path>,
    embedded_desktop: Option<&str>,
    extract_and_run: bool,
) -> String {
    let field_code = embedded_desktop
        .and_then(|c| parse_desktop_kv(c, "Exec"))
        .and_then(|exec| {
            exec.split_whitespace()
                .find(|tok| matches!(*tok, "%U" | "%u" | "%F" | "%f"))
                .map(ToOwned::to_owned)
        })
        .unwrap_or_else(|| "%U".to_owned());

    let mime_type = embedded_desktop.and_then(|c| parse_desktop_kv(c, "MimeType"));
    let wm_class = embedded_desktop.and_then(|c| parse_desktop_kv(c, "StartupWMClass"));

    let quoted_path = quote_desktop_path(installed_appimage);
    let exec_line = if extract_and_run {
        format!(
            "env APPIMAGE_EXTRACT_AND_RUN=1 {quoted_path} --appimage-extract-and-run {field_code}"
        )
    } else {
        format!("{quoted_path} {field_code}")
    };

    let icon_val = icon_path.map_or_else(
        || "lottus-appbox".to_owned(),
        |p| p.to_string_lossy().into_owned(),
    );

    let mut lines = vec![
        APPBOX_MANAGED_MARKER.to_owned(),
        "[Desktop Entry]".to_owned(),
        "Type=Application".to_owned(),
        format!("Name={}", sanitize_desktop_value(name)),
        format!("Comment={}", sanitize_desktop_value(comment)),
        format!("Exec={exec_line}"),
        format!("TryExec={}", installed_appimage.to_string_lossy()),
        format!("Icon={icon_val}"),
        "Terminal=false".to_owned(),
        format!("Categories={}", sanitize_desktop_value(categories)),
        "StartupNotify=true".to_owned(),
    ];
    if let Some(wm) = wm_class {
        lines.push(format!("StartupWMClass={}", sanitize_desktop_value(&wm)));
    }
    if let Some(mime) = mime_type {
        lines.push(format!("MimeType={}", sanitize_desktop_value(&mime)));
    }

    let mut out = lines.join("\n");
    out.push('\n');
    out
}

fn quote_desktop_path(path: &Path) -> String {
    let s = path.to_string_lossy();
    let escaped = s.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

fn sanitize_desktop_value(raw: &str) -> String {
    raw.replace(['\r', '\n'], " ").trim().to_owned()
}

fn validate_appbox_id(raw: &str) -> CoreResult<&str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(appbox_err("informe o ID do AppImage"));
    }
    if trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains("..") {
        return Err(appbox_err(format!(
            "identificador AppBox inválido: '{trimmed}'"
        )));
    }
    Ok(trimmed)
}

fn persist_appbox_icon(
    paths: &AppBoxPaths,
    slug: &str,
    preview_icon: Option<&str>,
) -> CoreResult<Option<PathBuf>> {
    for ext in ["svg", "png", "ico", "xpm"] {
        let stale = paths.icons_dir.join(format!("{slug}.{ext}"));
        if stale.is_file() {
            let _ = fs::remove_file(stale);
        }
    }
    let Some(preview) = preview_icon else {
        return Ok(None);
    };
    let src = Path::new(preview);
    if !src.is_file() {
        return Ok(None);
    }
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| matches!(*e, "svg" | "png"))
        .unwrap_or("png");
    let dst = paths.icons_dir.join(format!("{slug}.{ext}"));
    fs::copy(src, &dst).map_err(|e| io_err(&dst, &e))?;
    Ok(Some(dst))
}

#[cfg(unix)]
fn set_executable_permissions(path: &Path) -> CoreResult<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).map_err(|e| io_err(path, &e))
}

#[cfg(not(unix))]
fn set_executable_permissions(_path: &Path) -> CoreResult<()> {
    Ok(())
}

fn load_registry(paths: &AppBoxPaths) -> AppBoxRegistryFile {
    let Ok(raw) = fs::read_to_string(&paths.registry_path) else {
        return AppBoxRegistryFile {
            schema_version: 1,
            apps: Vec::new(),
        };
    };
    serde_json::from_str(&raw).unwrap_or(AppBoxRegistryFile {
        schema_version: 1,
        apps: Vec::new(),
    })
}

fn save_registry(paths: &AppBoxPaths, reg: &AppBoxRegistryFile) -> CoreResult<()> {
    if let Some(parent) = paths.registry_path.parent() {
        fs::create_dir_all(parent).map_err(|e| io_err(parent, &e))?;
    }
    let json = serde_json::to_string_pretty(reg)
        .map_err(|e| appbox_err(format!("falha ao serializar registry.json: {e}")))?;
    fs::write(&paths.registry_path, format!("{json}\n"))
        .map_err(|e| io_err(&paths.registry_path, &e))
}

fn refresh_desktop_caches(desktop_dir: &Path) {
    let _ = Command::new("update-desktop-database")
        .arg(desktop_dir)
        .output();
    let _ = Command::new("kbuildsycoca6")
        .arg("--noincremental")
        .output();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_harmonizer::{
        AppAppearanceMode, AppScaleFactor, HarmonizerProfile, RenderBackend,
    };

    static TEST_SEQ: AtomicU64 = AtomicU64::new(1);

    fn temp_appbox_paths(label: &str) -> (PathBuf, AppBoxPaths) {
        let id = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("lottus-appbox-{label}-{}-{id}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let apps_dir = root.join("home/Applications");
        let desktop_dir = root.join("home/.local/share/applications");
        let icons_dir = root.join("home/.local/share/icons/lottus-appbox");
        let reg_path = root.join("home/.local/share/lottus/appbox/registry.json");
        let preview_dir = root.join("home/.cache/lottus-appbox");
        let harmonizer_paths = HarmonizerPaths {
            system_desktop_dirs: vec![root.join("sys/applications")],
            user_desktop_dir: desktop_dir.clone(),
            flatpak_desktop_dirs: vec![root.join("fp/applications")],
            flatpak_user_overrides_dir: root.join("home/.local/share/flatpak/overrides"),
            backup_dir: root.join("home/.local/share/lottus/harmonizer-backups"),
        };
        (
            root,
            AppBoxPaths {
                applications_dir: apps_dir,
                desktop_dir,
                icons_dir,
                registry_path: reg_path,
                preview_cache_dir: preview_dir,
                harmonizer_paths,
                refresh_desktop_cache: false,
            },
        )
    }

    /// Synthesizes a minimal valid `ELF64` Type 2 `AppImage` binary with embedded `hsqs` `SquashFS` magic
    /// at exact offset `e_shoff + e_shentsize * e_shnum` (`128` bytes).
    fn write_synthetic_type2_appimage(path: &Path, payload_tag: &[u8]) {
        let mut buf = vec![0u8; 192];
        // ELF64 header
        buf[0..4].copy_from_slice(&ELF_MAGIC);
        buf[4] = 2; // ELF64
        buf[5] = 1; // Little endian
        buf[8..11].copy_from_slice(&APPIMAGE_TYPE2_MAGIC);
        // e_shoff = 64, e_shentsize = 64, e_shnum = 1 => ELF ends at 128
        buf[40..48].copy_from_slice(&64u64.to_le_bytes());
        buf[58..60].copy_from_slice(&64u16.to_le_bytes());
        buf[60..62].copy_from_slice(&1u16.to_le_bytes());
        // SquashFS magic at offset 128
        buf[128..132].copy_from_slice(&SQUASHFS_MAGIC_LE);
        buf.extend_from_slice(payload_tag);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent");
        }
        fs::write(path, buf).expect("write synthetic appimage");
    }

    #[test]
    fn elf_probe_detects_type2_squashfs_offset_and_rejects_non_elf() {
        let (root, _paths) = temp_appbox_paths("elf-probe");
        let valid_file = root.join("CoolTool-1.4.2-x86_64.AppImage");
        write_synthetic_type2_appimage(&valid_file, b"payload-v1");

        let (fmt, offset) = probe_elf_appimage(&valid_file).expect("probe type2");
        assert_eq!(fmt, AppImageFormat::Type2SquashFs);
        assert_eq!(offset, Some(128));

        let fake_file = root.join("not-an-appimage.AppImage");
        fs::write(&fake_file, b"#!/bin/sh\necho nope\n".repeat(10)).expect("write fake");
        assert!(probe_elf_appimage(&fake_file).is_err());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn slug_sanitization_blocks_path_traversal_and_normalizes_versions() {
        assert_eq!(
            sanitize_appimage_slug("../../evil/My App-2.3.1-x86_64.AppImage"),
            "my-app"
        );
        assert_eq!(
            sanitize_appimage_slug("Obsidian-1.7.4.AppImage"),
            "obsidian"
        );
        assert_eq!(sanitize_appimage_slug("../../../.."), "appimage");
        assert_eq!(
            sanitize_appimage_slug("C:\\Downloads\\Krita_5.2.6_amd64.AppImage"),
            "krita"
        );
    }

    #[test]
    fn desktop_builder_quotes_paths_with_spaces_preserves_field_codes_and_extract_flag() {
        let app_path = Path::new("/home/user/Applications/my tool.AppImage");
        let embedded = "\
[Desktop Entry]
Type=Application
Name=My Tool
Exec=mytool --open %F
StartupWMClass=MyToolClass
MimeType=application/x-mytool;
";
        let normal = build_appbox_desktop_entry(
            "My Tool",
            "Ferramenta",
            "Development;",
            app_path,
            Some(Path::new(
                "/home/user/.local/share/icons/lottus-appbox/my-tool.png",
            )),
            Some(embedded),
            false,
        );
        assert!(normal.starts_with(APPBOX_MANAGED_MARKER));
        assert!(normal.contains("Exec=\"/home/user/Applications/my tool.AppImage\" %F"));
        assert!(normal.contains("TryExec=/home/user/Applications/my tool.AppImage"));
        assert!(normal.contains("StartupWMClass=MyToolClass"));
        assert!(normal.contains("MimeType=application/x-mytool;"));

        let no_fuse = build_appbox_desktop_entry(
            "My Tool",
            "Ferramenta",
            "Development;",
            app_path,
            None,
            Some(embedded),
            true,
        );
        assert!(no_fuse.contains(
            "Exec=env APPIMAGE_EXTRACT_AND_RUN=1 \"/home/user/Applications/my tool.AppImage\" --appimage-extract-and-run %F"
        ));
        assert!(no_fuse.contains("Icon=lottus-appbox"));
    }

    #[test]
    fn install_update_harmonizer_preservation_and_clean_remove_leave_zero_orphans() {
        let (root, paths) = temp_appbox_paths("full-lifecycle");
        let download_v1 = root.join("Downloads/DemoNote-1.0.0-x86_64.AppImage");
        let download_v2 = root.join("Downloads/DemoNote-2.0.0-x86_64.AppImage");
        write_synthetic_type2_appimage(&download_v1, b"demo-v1");
        write_synthetic_type2_appimage(&download_v2, b"demo-v2");

        // 1. Inspect before install
        let insp = inspect_appimage(&paths, &download_v1).expect("inspect v1");
        assert_eq!(insp.slug, "demonote");
        assert_eq!(insp.desktop_id, "lottus-appbox-demonote");
        assert_eq!(insp.version.as_deref(), Some("1.0.0"));
        assert!(!insp.already_installed);

        // 2. Install v1
        let installed = install_appimage(&paths, &download_v1, &AppBoxInstallOptions::default())
            .expect("install v1");
        assert_eq!(installed.action, "install");
        assert_eq!(installed.entry.desktop_id, "lottus-appbox-demonote");
        assert!(Path::new(&installed.entry.installed_path).is_file());
        assert!(Path::new(&installed.entry.desktop_path).is_file());
        assert!(paths.registry_path.is_file());

        // 3. Apply a Lottus App Harmonizer profile directly on the AppBox desktop_id
        let harm_profile = HarmonizerProfile {
            backend: RenderBackend::X11,
            scale: AppScaleFactor::Scale125,
            appearance: AppAppearanceMode::PurpleObsidian,
        };
        let harm_res = apply_app_profile(
            &paths.harmonizer_paths,
            &installed.entry.desktop_id,
            harm_profile,
        )
        .expect("apply harmonizer on appbox app");
        assert!(harm_res.app.managed_by_lottus);

        // 4. Update to v2 — must update binary, bump version, AND preserve Harmonizer profile!
        let updated = install_appimage(
            &paths,
            &download_v2,
            &AppBoxInstallOptions {
                move_file: true,
                extract_and_run: true,
                custom_name: None,
            },
        )
        .expect("update to v2");
        assert_eq!(updated.action, "update");
        assert!(updated.harmonizer_preserved);
        assert_eq!(updated.entry.version.as_deref(), Some("2.0.0"));
        assert!(!download_v2.exists(), "--move must remove source file");
        assert_ne!(updated.entry.sha256_short, installed.entry.sha256_short);

        let listed = list_installed_appimages(&paths);
        assert_eq!(listed.len(), 1);
        assert!(listed[0].harmonized);

        // 5. Clean removal — zero files left in Applications, desktop_dir, icons, or Harmonizer!
        let removed = remove_appimage(&paths, "demonote").expect("remove appimage");
        assert_eq!(removed.action, "remove");
        assert!(!Path::new(&removed.entry.installed_path).exists());
        assert!(!Path::new(&removed.entry.desktop_path).exists());
        assert_eq!(list_installed_appimages(&paths).len(), 0);
        assert!(get_app_status(&paths.harmonizer_paths, "lottus-appbox-demonote").is_none());

        let _ = fs::remove_dir_all(&root);
    }
}

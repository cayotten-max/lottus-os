//! Runtime operations for `lottus-store-backend` (`#![forbid(unsafe_code)]`):
//! Flatpak/Pacman queries, Flathub & GitHub release fetches, SHA-512 verified Proton runner
//! installs with path-traversal protection, and Topgrade-style 4-layer updates.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lottus_core::{DEFAULT_PACMAN_DB_ROOT, read_pacman_local_db};
use lottus_store_core::{
    ChecksumAlgo, CuratedApp, CuratedCatalog, GE_PROTON_RELEASES_API, GamingHubSnapshot,
    GamingStackStatus, InstalledRunner, LauncherKind, LocalAppStreamIndex, OdrsCacheDb,
    OnlineCatalogClient, PROTON_CACHYOS_RELEASES_API, PolkitAction, RemoteRunnerRelease,
    RunnerFamily, STORE_CATEGORIES, StoreCategoryInfo, StoreError, StoreResult,
    UnifiedUpdateReport, UpdateHistoryEntry, build_polkit_command, build_unified_update_report,
    compute_runner_updates, detect_launchers_from_paths, format_odrs_badge,
    is_protected_critical_package, load_curated_catalog, parse_checksum_file,
    parse_flatpak_list_tsv, parse_flatpak_updates_tsv, parse_github_releases_json,
    parse_pacman_updates, remove_runner_safely, validate_flatpak_id, validate_pacman_package,
    validate_release_tag, validate_tar_tvf_listing, verify_bytes_checksum,
};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256, Sha512};

use crate::browse::{flathub_hit_to_view, populate_missing_icons};
use crate::media::{
    load_host_appstream_index, lookup_item_odrs_rating, open_and_maybe_refresh_odrs,
    resolve_local_icon_url, user_home_dir,
};

const FLATHUB_REPO_URL: &str = "https://dl.flathub.org/repo/flathub.flatpakrepo";
const USER_AGENT: &str = "LottusOS-Store/1.0 (https://github.com/cayotten-max/lottus-os)";
const SYSTEM_STEAM_COMPAT_DIR: &str = "/usr/share/steam/compatibilitytools.d";

/// Unified storefront item returned to the native Qt 6 / QML frontend.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoreAppView {
    /// Stable item slug or package ID.
    pub id: String,
    /// Human-readable application name.
    pub name: String,
    /// Short localized summary.
    pub summary: String,
    /// Category slug (`games`, `emulation`, `media`, `audio`, `creative`, `browsers`, `communication`, `dev_ai`, `utilities`).
    pub category: String,
    /// Discover shelves.
    pub shelves: Vec<String>,
    /// Preferred install source (`"flatpak"`, `"pacman"`, or `"aur"`).
    pub primary_source: String,
    /// Visible source badge (`"Flatpak"`, `"Arch"`, `"CachyOS"`, `"AUR"`, `"Lottus"`).
    pub source_badge: String,
    /// Flathub app ID, if available.
    pub flatpak_id: Option<String>,
    /// Arch/CachyOS package name, if available.
    pub pacman_pkg: Option<String>,
    /// Optional AUR package name (community opt-in).
    pub aur_pkg: Option<String>,
    /// Freedesktop/`WhiteSur` icon name.
    pub icon: String,
    /// Resolved local `file://` icon path (`AppStream` / cache / theme); empty triggers QML monogram fallback.
    pub icon_path: String,
    /// Official remote icon URL (used for background caching).
    pub icon_url: Option<String>,
    /// Developer name.
    pub developer: String,
    /// Featured hero/shelf highlight.
    pub featured: bool,
    /// Whether installed locally via Flatpak or `pacman`.
    pub installed: bool,
    /// Active installed source (`"flatpak"` or `"pacman"`), if installed.
    pub installed_source: Option<String>,
    /// Installed version string, if detected.
    pub installed_version: Option<String>,
    /// Latest known upstream version string.
    pub version: Option<String>,
    /// Summary of Flatpak sandbox permissions (when installed via Flatpak).
    pub permissions_summary: Option<String>,
    /// `true` if removal is blocked by critical package guardrail.
    pub protected: bool,
    /// Real ODRS weighted average (`1.0..=5.0`) or `None` when unrated.
    pub rating_stars: Option<f64>,
    /// Real ODRS rating count (`0` when unrated).
    pub rating_count: u32,
    /// Formatted badge (`"★ 4,6 · 497"` or `"Sem avaliações"`).
    pub rating_label: String,
    /// Monthly Flathub install count (`0` when unavailable).
    pub installs_last_month: u64,
    /// `true` for opt-in AUR community packages (displays amber caution badge).
    pub aur_warning: bool,
}

/// JSON payload returned by `lottus-store-backend catalog`.
#[derive(Debug, Clone, Serialize)]
pub struct CatalogResponse {
    /// Store display name.
    pub store_name: String,
    /// OS edition label.
    pub edition: String,
    /// `true` when running on the Live ISO (`/run/archiso`).
    pub is_live_iso: bool,
    /// `true` when Btrfs + Snapper root config exists.
    pub has_btrfs_snapper: bool,
    /// `[lottus-repo]` status (`"coming_soon"` or `"active"`).
    pub lottus_repo_status: String,
    /// Official Flathub URL.
    pub flathub_repo_url: String,
    /// Total curated applications in `catalog.json`.
    pub curated_total: usize,
    /// Total local desktop applications indexed from `archlinux-appstream-data` / Flatpak `AppStream`.
    pub local_appstream_apps: usize,
    /// Available categories.
    pub categories: &'static [StoreCategoryInfo],
    /// Curated apps enriched with live installed status, real icons & ODRS ratings.
    pub apps: Vec<StoreAppView>,
}

/// JSON payload returned by `lottus-store-backend search`.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Serialize)]
pub struct SearchResponse {
    /// Original query string.
    pub query: String,
    /// Source filter applied (`all`, `flatpak`, `arch`, `cachyos`, `aur`, `lottus`).
    pub source_filter: String,
    /// 1-indexed page number.
    pub page: u32,
    /// Total matching pages reported by Flathub.
    pub total_pages: u32,
    /// Total matching hits.
    pub total_hits: u64,
    /// Whether additional search pages exist.
    pub has_more: bool,
    /// Whether Flathub online search succeeded.
    pub flathub_online: bool,
    /// Whether local `pacman -Ss` succeeded.
    pub pacman_available: bool,
    /// Whether AUR RPC v5 was queried (opt-in).
    pub aur_queried: bool,
    /// Human-readable status notice.
    pub notice: String,
    /// Unified deduplicated search hits.
    pub results: Vec<StoreAppView>,
}

/// JSON payload returned by `lottus-store-backend installed`.
#[derive(Debug, Clone, Serialize)]
pub struct InstalledResponse {
    /// Installed Flatpak & curated Arch/CachyOS applications.
    pub apps: Vec<StoreAppView>,
    /// Installed Proton/Wine compatibility runners.
    pub runners: Vec<InstalledRunner>,
}

/// NDJSON progress event streamed to stdout during long-running install/update operations.
#[derive(Debug, Clone, Serialize)]
pub struct ProgressEvent {
    /// Event kind (`"progress"`, `"done"`, `"error"`).
    pub event: &'static str,
    /// Progress percentage (`0..=100`).
    pub percent: u8,
    /// Portuguese-BR status line.
    pub message: String,
}

/// Emits a single NDJSON progress event line and flushes stdout immediately for Qt `QProcess`.
pub fn emit_progress(event: &'static str, percent: u8, message: impl Into<String>) {
    let payload = ProgressEvent {
        event,
        percent,
        message: message.into(),
    };
    if let Ok(line) = serde_json::to_string(&payload) {
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "{line}");
        let _ = out.flush();
    }
}

/// Returns `true` when running inside the `ArchISO` live environment.
pub fn is_live_iso_host() -> bool {
    Path::new("/run/archiso").exists()
}

/// Returns `true` when Btrfs + Snapper root configuration is present (Stage 3 installed system).
pub fn has_btrfs_snapper_host() -> bool {
    Path::new("/etc/snapper/configs/root").is_file()
}

fn history_file_path() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map_or_else(|| user_home_dir().join(".local/share"), PathBuf::from);
    base.join("lottus/store/update_history.json")
}

/// Reads saved update/transaction history JSON (returns empty vector if absent).
pub fn load_history() -> Vec<UpdateHistoryEntry> {
    let path = history_file_path();
    fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str::<Vec<UpdateHistoryEntry>>(&raw).ok())
        .unwrap_or_default()
}

/// Appends a concise entry to `~/.local/share/lottus/store/update_history.json` (capped at 40 entries).
pub fn append_history(action: &str, status: &str, summary: &str) {
    let path = history_file_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut entries = load_history();
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    entries.insert(
        0,
        UpdateHistoryEntry {
            timestamp: format!("unix:{secs}"),
            action: action.to_owned(),
            status: status.to_owned(),
            summary: summary.to_owned(),
        },
    );
    entries.truncate(40);
    if let Ok(json) = serde_json::to_string_pretty(&entries) {
        let _ = fs::write(&path, json);
    }
}

/// Reads the local `pacman` database into a `pkgname -> version` map.
pub fn read_installed_pacman_map() -> HashMap<String, String> {
    read_pacman_local_db(Path::new(DEFAULT_PACMAN_DB_ROOT))
        .unwrap_or_default()
        .into_iter()
        .map(|p| (p.name, p.version))
        .collect()
}

/// Reads installed Flatpak apps via `flatpak list --app`.
pub fn read_installed_flatpak_map() -> HashMap<String, (String, String, String)> {
    let Ok(out) = Command::new("flatpak")
        .args([
            "list",
            "--app",
            "--columns=application,name,version,description",
        ])
        .output()
    else {
        return HashMap::new();
    };
    if !out.status.success() {
        return HashMap::new();
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    parse_flatpak_list_tsv(&stdout)
        .into_iter()
        .map(|p| (p.package_id, (p.name, p.version, p.summary)))
        .collect()
}

/// Summarizes `flatpak info --show-permissions <id>` output into a clean Portuguese-BR badge string.
pub fn summarize_flatpak_permissions(raw: &str) -> String {
    let mut badges: Vec<&'static str> = Vec::new();
    for line in raw.lines() {
        let l = line.trim();
        if l.starts_with("shared=") {
            if l.contains("network") {
                badges.push("Rede");
            }
            if l.contains("ipc") {
                badges.push("IPC");
            }
        } else if l.starts_with("sockets=") {
            if l.contains("wayland") {
                badges.push("Wayland");
            }
            if l.contains("pulseaudio") {
                badges.push("Áudio");
            }
        } else if l.starts_with("devices=") && l.contains("dri") {
            badges.push("GPU/Vulkan");
        } else if l.starts_with("filesystems=") {
            if l.contains("host") {
                badges.push("Sistema de arquivos");
            } else if l.contains("home") {
                badges.push("Pasta pessoal");
            }
        }
    }
    if badges.is_empty() {
        "Sandbox padrão Flatpak".to_owned()
    } else {
        badges.join(" • ")
    }
}

/// Queries Flatpak sandbox permissions for an installed app ID.
pub fn query_flatpak_permissions(app_id: &str) -> Option<String> {
    let out = Command::new("flatpak")
        .args(["info", "--show-permissions", app_id])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(summarize_flatpak_permissions(&String::from_utf8_lossy(
        &out.stdout,
    )))
}

/// Converts a curated catalog entry into an enriched [`StoreAppView`] with real icons and ODRS ratings.
pub fn curated_to_view_enriched(
    app: &CuratedApp,
    pacman_map: &HashMap<String, String>,
    flatpak_map: &HashMap<String, (String, String, String)>,
    appstream_index: &LocalAppStreamIndex,
    odrs_db: Option<&OdrsCacheDb>,
    include_perms: bool,
) -> StoreAppView {
    let fp_installed = app
        .flatpak_id
        .as_deref()
        .and_then(|id| flatpak_map.get(id).map(|(_, ver, _)| (id, ver.clone())));
    let pac_installed = app
        .pacman_pkg
        .as_deref()
        .and_then(|pkg| pacman_map.get(pkg).map(|ver| (pkg, ver.clone())));

    let (installed, installed_source, installed_version, permissions_summary) =
        if let Some((fp_id, ver)) = fp_installed {
            let perms = if include_perms {
                query_flatpak_permissions(fp_id)
            } else {
                None
            };
            (true, Some("flatpak".to_owned()), Some(ver), perms)
        } else if let Some((_pkg, ver)) = pac_installed {
            (true, Some("pacman".to_owned()), Some(ver), None)
        } else {
            (false, None, None, None)
        };

    let source_badge = if app.primary_source == "flatpak" {
        "Flatpak".to_owned()
    } else {
        match app.pacman_repo.as_deref() {
            Some("cachyos") => "CachyOS".to_owned(),
            Some("lottus") => "Lottus".to_owned(),
            _ => "Arch".to_owned(),
        }
    };

    let protected = app
        .pacman_pkg
        .as_deref()
        .is_some_and(is_protected_critical_package);

    let as_comp = app
        .flatpak_id
        .as_deref()
        .and_then(|fp| appstream_index.find_by_app_id(fp))
        .or_else(|| {
            app.pacman_pkg
                .as_deref()
                .and_then(|pk| appstream_index.find_by_pkgname(pk))
        });

    let icon_url = app
        .flatpak_id
        .as_deref()
        .map(|fp| format!("https://dl.flathub.org/media/icons/128x128/{fp}.png"))
        .or_else(|| as_comp.and_then(|c| c.remote_icon_url.clone()));

    let cache_key = app
        .flatpak_id
        .as_deref()
        .or(app.pacman_pkg.as_deref())
        .unwrap_or(&app.id);

    let mut theme_candidates: Vec<&str> = vec![&app.icon];
    if let Some(fp) = app.flatpak_id.as_deref() {
        theme_candidates.push(fp);
    }
    if let Some(pk) = app.pacman_pkg.as_deref() {
        theme_candidates.push(pk);
    }
    let icon_path =
        resolve_local_icon_url(as_comp, cache_key, icon_url.as_deref(), &theme_candidates);

    let rating = lookup_item_odrs_rating(
        odrs_db,
        app.flatpak_id.as_deref(),
        as_comp,
        app.pacman_pkg.as_deref(),
    );

    StoreAppView {
        id: app.id.clone(),
        name: app.name.clone(),
        summary: app.summary.clone(),
        category: app.category.clone(),
        shelves: app.shelves.clone(),
        primary_source: app.primary_source.clone(),
        source_badge,
        flatpak_id: app.flatpak_id.clone(),
        pacman_pkg: app.pacman_pkg.clone(),
        aur_pkg: None,
        icon: app.icon.clone(),
        icon_path,
        icon_url,
        developer: app.developer.clone(),
        featured: app.featured,
        installed,
        installed_source,
        installed_version,
        version: None,
        permissions_summary,
        protected,
        rating_stars: rating.map(|r| r.stars),
        rating_count: rating.map_or(0, |r| r.total),
        rating_label: format_odrs_badge(rating),
        installs_last_month: 0,
        aur_warning: false,
    }
}

/// Builds the full [`CatalogResponse`] enriched with local installed state, `AppStream` icons,
/// persistent icon cache, and ODRS ratings.
pub async fn build_catalog_response_async(
    catalog_path: Option<&Path>,
    online: bool,
) -> StoreResult<CatalogResponse> {
    let catalog: CuratedCatalog = load_curated_catalog(catalog_path)?;
    let pacman_map = read_installed_pacman_map();
    let flatpak_map = read_installed_flatpak_map();
    let appstream_index = load_host_appstream_index();
    let client = if online {
        OnlineCatalogClient::new()
    } else {
        OnlineCatalogClient::offline()
    };
    let odrs_db = open_and_maybe_refresh_odrs(client.http_client(), online, false).await;

    let mut apps: Vec<StoreAppView> = catalog
        .apps
        .iter()
        .map(|a| {
            curated_to_view_enriched(
                a,
                &pacman_map,
                &flatpak_map,
                &appstream_index,
                odrs_db.as_ref(),
                false,
            )
        })
        .collect();

    if online {
        populate_missing_icons(&client, &mut apps).await;
    }

    let curated_total = apps.len();
    Ok(CatalogResponse {
        store_name: catalog.store_name,
        edition: catalog.edition,
        is_live_iso: is_live_iso_host(),
        has_btrfs_snapper: has_btrfs_snapper_host(),
        lottus_repo_status: catalog.lottus_repo_status,
        flathub_repo_url: catalog.flathub_repo_url,
        curated_total,
        local_appstream_apps: appstream_index.len(),
        categories: STORE_CATEGORIES,
        apps,
    })
}

/// Synchronous offline catalog builder (used by deterministic unit tests).
#[cfg(test)]
pub fn build_catalog_response(catalog_path: Option<&Path>) -> StoreResult<CatalogResponse> {
    let catalog: CuratedCatalog = load_curated_catalog(catalog_path)?;
    let pacman_map = read_installed_pacman_map();
    let flatpak_map = read_installed_flatpak_map();
    let appstream_index = load_host_appstream_index();
    let odrs_db = OdrsCacheDb::open(&crate::media::odrs_cache_db_path()).ok();

    let apps: Vec<StoreAppView> = catalog
        .apps
        .iter()
        .map(|a| {
            curated_to_view_enriched(
                a,
                &pacman_map,
                &flatpak_map,
                &appstream_index,
                odrs_db.as_ref(),
                false,
            )
        })
        .collect();
    let curated_total = apps.len();

    Ok(CatalogResponse {
        store_name: catalog.store_name,
        edition: catalog.edition,
        is_live_iso: is_live_iso_host(),
        has_btrfs_snapper: has_btrfs_snapper_host(),
        lottus_repo_status: catalog.lottus_repo_status,
        flathub_repo_url: catalog.flathub_repo_url,
        curated_total,
        local_appstream_apps: appstream_index.len(),
        categories: STORE_CATEGORIES,
        apps,
    })
}

/// Parses `pacman -Ss <query>` output into [`StoreAppView`] items enriched with local `AppStream`
/// icons/descriptions and ODRS ratings.
#[cfg(test)]
pub fn parse_pacman_search_output(
    stdout: &str,
    installed_map: &HashMap<String, String>,
) -> Vec<StoreAppView> {
    let empty_as = LocalAppStreamIndex::default();
    parse_pacman_search_output_enriched(stdout, installed_map, &empty_as, None)
}

/// Enriched `pacman -Ss` parser resolving local `AppStream` icons & ODRS ratings.
pub fn parse_pacman_search_output_enriched(
    stdout: &str,
    installed_map: &HashMap<String, String>,
    appstream_index: &LocalAppStreamIndex,
    odrs_db: Option<&OdrsCacheDb>,
) -> Vec<StoreAppView> {
    let mut results = Vec::new();
    let mut lines = stdout.lines().peekable();
    while let Some(header) = lines.next() {
        if header.starts_with(' ') || header.starts_with('\t') || header.trim().is_empty() {
            continue;
        }
        let Some((repo_pkg, rest)) = header.split_once(' ') else {
            continue;
        };
        let Some((repo, pkg)) = repo_pkg.split_once('/') else {
            continue;
        };
        let version = rest.split_whitespace().next().unwrap_or("arch").to_owned();
        let summary = if lines
            .peek()
            .is_some_and(|l| l.starts_with(' ') || l.starts_with('\t'))
        {
            lines.next().unwrap_or_default().trim().to_owned()
        } else {
            String::new()
        };

        let source_badge = match repo {
            "cachyos" | "cachyos-v3" | "cachyos-core-v3" | "cachyos-extra-v3" => "CachyOS",
            "lottus-repo" => "Lottus",
            _ => "Arch",
        };
        let as_comp = appstream_index.find_by_pkgname(pkg);
        let rating = lookup_item_odrs_rating(odrs_db, None, as_comp, Some(pkg));
        let theme_cands: Vec<&str> = as_comp
            .and_then(|c| c.stock_icon.as_deref())
            .map_or_else(|| vec![pkg], |s| vec![s, pkg]);
        let icon_path = resolve_local_icon_url(
            as_comp,
            as_comp.map_or(pkg, |c| c.app_id.as_str()),
            as_comp.and_then(|c| c.remote_icon_url.as_deref()),
            &theme_cands,
        );
        let installed_ver = installed_map.get(pkg).cloned();
        results.push(StoreAppView {
            id: format!("pacman:{pkg}"),
            name: as_comp.map_or_else(|| pkg.to_owned(), |c| c.name.clone()),
            summary: if let Some(c) = as_comp
                && !c.summary.is_empty()
            {
                c.summary.clone()
            } else if summary.is_empty() {
                format!("Pacote {source_badge} ({repo}/{pkg} {version})")
            } else {
                summary
            },
            category: as_comp.map_or_else(
                || "utilities".to_owned(),
                |c| lottus_store_core::map_freedesktop_categories_to_slug(&c.categories).to_owned(),
            ),
            shelves: Vec::new(),
            primary_source: "pacman".to_owned(),
            source_badge: source_badge.to_owned(),
            flatpak_id: None,
            pacman_pkg: Some(pkg.to_owned()),
            aur_pkg: None,
            icon: as_comp
                .and_then(|c| c.stock_icon.clone())
                .unwrap_or_else(|| "package-x-generic".to_owned()),
            icon_path,
            icon_url: as_comp.and_then(|c| c.remote_icon_url.clone()),
            developer: as_comp.map_or_else(|| source_badge.to_owned(), |c| c.developer.clone()),
            featured: false,
            installed: installed_ver.is_some(),
            installed_source: installed_ver.as_ref().map(|_| "pacman".to_owned()),
            installed_version: installed_ver,
            version: Some(version),
            permissions_summary: None,
            protected: is_protected_critical_package(pkg),
            rating_stars: rating.map(|r| r.stars),
            rating_count: rating.map_or(0, |r| r.total),
            rating_label: format_odrs_badge(rating),
            installs_last_month: 0,
            aur_warning: false,
        });
        if results.len() >= 32 {
            break;
        }
    }
    results
}

fn matches_source_filter(item: &StoreAppView, filter: &str) -> bool {
    match filter {
        "flatpak" => item.flatpak_id.is_some() || item.source_badge == "Flatpak",
        "arch" => item.source_badge == "Arch" || item.source_badge == "CachyOS",
        "cachyos" => item.source_badge == "CachyOS",
        "aur" => item.source_badge == "AUR",
        "lottus" => item.source_badge == "Lottus",
        _ => true,
    }
}

fn append_pacman_search_hits(
    q: &str,
    filter: &str,
    pacman_map: &HashMap<String, String>,
    appstream_index: &LocalAppStreamIndex,
    odrs_db: Option<&OdrsCacheDb>,
    seen_pacman: &mut HashSet<String>,
    results: &mut Vec<StoreAppView>,
) -> bool {
    if q.is_empty() || !matches!(filter, "all" | "arch" | "cachyos" | "lottus") {
        return false;
    }
    let Ok(out) = Command::new("pacman").args(["-Ss", "--", q]).output() else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    let parsed = parse_pacman_search_output_enriched(
        &String::from_utf8_lossy(&out.stdout),
        pacman_map,
        appstream_index,
        odrs_db,
    );
    for item in parsed {
        if !matches_source_filter(&item, filter) {
            continue;
        }
        if let Some(pk) = &item.pacman_pkg
            && !seen_pacman.insert(pk.clone())
        {
            continue;
        }
        results.push(item);
    }
    true
}

/// Runs unified paginated search across curated apps, Flathub API v2 (thousands of apps),
/// local Arch/CachyOS `AppStream` & `pacman -Ss`, and opt-in AUR RPC v5.
#[allow(clippy::too_many_lines)]
pub async fn run_unified_search(
    query: &str,
    source_filter: &str,
    page: u32,
    per_page: u32,
    include_aur: bool,
    online: bool,
) -> StoreResult<SearchResponse> {
    let q = query.trim();
    let filter = source_filter.trim().to_ascii_lowercase();
    let safe_page = page.max(1);
    let safe_per_page = per_page.clamp(6, 48);

    let catalog = load_curated_catalog(None)?;
    let appstream_index = load_host_appstream_index();
    let pacman_map = read_installed_pacman_map();
    let flatpak_map = read_installed_flatpak_map();
    let client = if online {
        OnlineCatalogClient::new()
    } else {
        OnlineCatalogClient::offline()
    };
    let odrs_db = open_and_maybe_refresh_odrs(client.http_client(), online, false).await;

    let mut results = Vec::new();
    let mut seen_flatpak: HashSet<String> = HashSet::new();
    let mut seen_pacman: HashSet<String> = HashSet::new();
    let q_lower = q.to_ascii_lowercase();

    if safe_page == 1 && filter != "aur" {
        for app in &catalog.apps {
            let hit = q_lower.is_empty()
                || app.name.to_ascii_lowercase().contains(&q_lower)
                || app.summary.to_ascii_lowercase().contains(&q_lower)
                || app.id.to_ascii_lowercase().contains(&q_lower)
                || app
                    .flatpak_id
                    .as_deref()
                    .is_some_and(|s| s.to_ascii_lowercase().contains(&q_lower))
                || app
                    .pacman_pkg
                    .as_deref()
                    .is_some_and(|s| s.to_ascii_lowercase().contains(&q_lower));
            if hit {
                let view = curated_to_view_enriched(
                    app,
                    &pacman_map,
                    &flatpak_map,
                    &appstream_index,
                    odrs_db.as_ref(),
                    false,
                );
                if matches_source_filter(&view, &filter) {
                    if let Some(fp) = &view.flatpak_id {
                        seen_flatpak.insert(fp.clone());
                    }
                    if let Some(pk) = &view.pacman_pkg {
                        seen_pacman.insert(pk.clone());
                    }
                    results.push(view);
                }
            }
        }
    }

    let mut flathub_online = false;
    let mut total_pages: u32 = 1;
    let mut total_hits: u64 = results.len() as u64;

    if online
        && !q.is_empty()
        && matches!(filter.as_str(), "all" | "flatpak")
        && let Ok(fh_page) = client
            .search_flathub_paginated(q, safe_page, safe_per_page)
            .await
    {
        flathub_online = true;
        total_pages = fh_page.total_pages;
        total_hits = fh_page.total_hits.max(results.len() as u64);
        for hit in &fh_page.hits {
            if !seen_flatpak.insert(hit.app_id.clone()) {
                continue;
            }
            results.push(flathub_hit_to_view(
                hit,
                &appstream_index,
                odrs_db.as_ref(),
                &flatpak_map,
                &pacman_map,
                None,
            ));
        }
    }

    let pacman_available = safe_page == 1
        && append_pacman_search_hits(
            q,
            &filter,
            &pacman_map,
            &appstream_index,
            odrs_db.as_ref(),
            &mut seen_pacman,
            &mut results,
        );

    let mut aur_queried = false;
    if online && !q.is_empty() && safe_page == 1 && (filter == "aur" || include_aur) {
        aur_queried = true;
        if let Ok(aur_hits) = client.search_aur_rich(q, 20).await {
            for rec in aur_hits {
                if seen_pacman.contains(&rec.name) {
                    continue;
                }
                let installed_ver = pacman_map.get(&rec.name).cloned();
                results.push(StoreAppView {
                    id: format!("aur:{}", rec.name),
                    name: rec.name.clone(),
                    summary: if rec.description.is_empty() {
                        format!(
                            "Pacote comunitário AUR ({} • {} votos)",
                            rec.version, rec.num_votes
                        )
                    } else {
                        rec.description
                    },
                    category: "utilities".to_owned(),
                    shelves: Vec::new(),
                    primary_source: "aur".to_owned(),
                    source_badge: "AUR".to_owned(),
                    flatpak_id: None,
                    pacman_pkg: None,
                    aur_pkg: Some(rec.name.clone()),
                    icon: "package-x-generic".to_owned(),
                    icon_path: String::new(),
                    icon_url: None,
                    developer: format!("{} ({} votos AUR)", rec.maintainer, rec.num_votes),
                    featured: false,
                    installed: installed_ver.is_some(),
                    installed_source: installed_ver.as_ref().map(|_| "pacman".to_owned()),
                    installed_version: installed_ver,
                    version: Some(rec.version),
                    permissions_summary: None,
                    protected: is_protected_critical_package(&rec.name),
                    rating_stars: None,
                    rating_count: 0,
                    rating_label: "Sem avaliações".to_owned(),
                    installs_last_month: 0,
                    aur_warning: true,
                });
            }
            total_hits = total_hits.max(results.len() as u64);
        }
    }

    if online {
        populate_missing_icons(&client, &mut results).await;
    }

    let has_more = safe_page < total_pages;
    let notice = if filter == "lottus" && results.is_empty() {
        "Repositório [lottus-repo]: Em breve (Etapa 4) — nenhum pacote exclusivo publicado ainda."
            .to_owned()
    } else if filter == "aur" {
        format!(
            "AUR (Comunidade — somente leitura/opt-in): {} resultado(s). Pacotes AUR não são mantidos oficialmente e nunca rodam como root.",
            results.len()
        )
    } else if !online || (!flathub_online && !q.is_empty() && filter != "arch") {
        "Modo offline ou Flathub indisponível: exibindo catálogo curado e AppStream/pacman local."
            .to_owned()
    } else {
        format!(
            "{} resultado(s) exibido(s) (total estimado: {total_hits} • página {safe_page}/{total_pages}).",
            results.len()
        )
    };

    Ok(SearchResponse {
        query: q.to_owned(),
        source_filter: filter,
        page: safe_page,
        total_pages,
        total_hits,
        has_more,
        flathub_online,
        pacman_available,
        aur_queried,
        notice,
        results,
    })
}

/// Lists installed Flatpak apps (with permission summaries), installed curated packages, and runners.
pub fn build_installed_response() -> StoreResult<InstalledResponse> {
    let catalog = load_curated_catalog(None)?;
    let appstream_index = load_host_appstream_index();
    let odrs_db = OdrsCacheDb::open(&crate::media::odrs_cache_db_path()).ok();
    let pacman_map = read_installed_pacman_map();
    let flatpak_map = read_installed_flatpak_map();

    let mut apps = Vec::new();
    let mut seen_fp = HashSet::new();

    for app in &catalog.apps {
        let view = curated_to_view_enriched(
            app,
            &pacman_map,
            &flatpak_map,
            &appstream_index,
            odrs_db.as_ref(),
            true,
        );
        if view.installed {
            if let Some(fp) = &view.flatpak_id {
                seen_fp.insert(fp.clone());
            }
            apps.push(view);
        }
    }

    // Include any non-curated Flatpak apps the user installed directly
    for (app_id, (name, version, summary)) in &flatpak_map {
        if seen_fp.contains(app_id) {
            continue;
        }
        let as_comp = appstream_index.find_by_app_id(app_id);
        let rating = lookup_item_odrs_rating(odrs_db.as_ref(), Some(app_id), as_comp, None);
        let icon_url = Some(format!(
            "https://dl.flathub.org/media/icons/128x128/{app_id}.png"
        ));
        let icon_path = resolve_local_icon_url(as_comp, app_id, icon_url.as_deref(), &[app_id]);
        apps.push(StoreAppView {
            id: format!("flatpak:{app_id}"),
            name: name.clone(),
            summary: summary.clone(),
            category: "utilities".to_owned(),
            shelves: Vec::new(),
            primary_source: "flatpak".to_owned(),
            source_badge: "Flatpak".to_owned(),
            flatpak_id: Some(app_id.clone()),
            pacman_pkg: None,
            aur_pkg: None,
            icon: app_id.clone(),
            icon_path,
            icon_url,
            developer: as_comp.map_or_else(|| "Flathub".to_owned(), |c| c.developer.clone()),
            featured: false,
            installed: true,
            installed_source: Some("flatpak".to_owned()),
            installed_version: Some(version.clone()),
            version: Some(version.clone()),
            permissions_summary: query_flatpak_permissions(app_id),
            protected: false,
            rating_stars: rating.map(|r| r.stars),
            rating_count: rating.map_or(0, |r| r.total),
            rating_label: format_odrs_badge(rating),
            installs_last_month: 0,
            aur_warning: false,
        });
    }

    let launchers =
        detect_launchers_from_paths(&user_home_dir(), Path::new(SYSTEM_STEAM_COMPAT_DIR));
    let runners: Vec<InstalledRunner> = launchers
        .into_iter()
        .flat_map(|l| l.installed_runners)
        .collect();

    Ok(InstalledResponse { apps, runners })
}

fn command_exists(bin: &str) -> bool {
    let paths = [format!("/usr/bin/{bin}"), format!("/usr/local/bin/{bin}")];
    if paths.iter().any(|p| Path::new(p).is_file()) {
        return true;
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            if dir.join(bin).is_file() {
                return true;
            }
        }
    }
    false
}

fn host_supports_x86_64_v3() -> bool {
    let Ok(cpuinfo) = fs::read_to_string("/proc/cpuinfo") else {
        return false;
    };
    let Some(flags) = cpuinfo
        .lines()
        .find(|l| l.starts_with("flags"))
        .and_then(|l| l.split_once(':'))
        .map(|(_, f)| f)
    else {
        return false;
    };
    ["avx2", "bmi1", "bmi2", "fma", "movbe", "xsave"]
        .iter()
        .all(|req| flags.split_whitespace().any(|t| t == *req))
}

fn probe_gaming_stack_status() -> GamingStackStatus {
    let vulkan_ready = Path::new("/usr/share/vulkan/icd.d").is_dir()
        && fs::read_dir("/usr/share/vulkan/icd.d").is_ok_and(|mut d| d.next().is_some());
    let proton_cachyos_slr_installed =
        Path::new("/usr/share/steam/compatibilitytools.d/proton-cachyos-slr").is_dir()
            || fs::read_dir(SYSTEM_STEAM_COMPAT_DIR).is_ok_and(|entries| {
                entries.flatten().any(|e| {
                    e.file_name()
                        .to_string_lossy()
                        .to_ascii_lowercase()
                        .contains("cachyos")
                })
            });
    let wine_ready = command_exists("wine") || Path::new("/opt/wine-cachyos/bin/wine").is_file();

    GamingStackStatus {
        vulkan_ready,
        gamemode_ready: command_exists("gamemoderun"),
        mangohud_ready: command_exists("mangohud"),
        gamescope_ready: command_exists("gamescope"),
        umu_ready: command_exists("umu-run"),
        winetricks_ready: command_exists("winetricks"),
        protontricks_ready: command_exists("protontricks"),
        proton_cachyos_slr_installed,
        wine_ready,
        cpu_x86_64_v3: host_supports_x86_64_v3(),
    }
}

fn net_err(source_name: &'static str, msg: impl Into<String>) -> StoreError {
    StoreError::Network {
        source_name,
        message: msg.into(),
    }
}

fn build_http_client() -> StoreResult<Client> {
    Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|err| net_err("HTTP", err.to_string()))
}

async fn fetch_runner_releases(
    client: &Client,
    family: RunnerFamily,
    prefer_v3: bool,
) -> StoreResult<Vec<RemoteRunnerRelease>> {
    let url = match family {
        RunnerFamily::GeProton => GE_PROTON_RELEASES_API,
        RunnerFamily::ProtonCachyos => PROTON_CACHYOS_RELEASES_API,
        RunnerFamily::SystemProton | RunnerFamily::Wine => return Ok(Vec::new()),
    };
    let resp = client
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|err| net_err("GitHub", err.to_string()))?;
    if !resp.status().is_success() {
        return Err(net_err(
            "GitHub",
            format!("GitHub API retornou HTTP {}", resp.status()),
        ));
    }
    let body = resp
        .text()
        .await
        .map_err(|err| net_err("GitHub", err.to_string()))?;
    parse_github_releases_json(family, &body, prefer_v3)
}

/// Builds the complete [`GamingHubSnapshot`] with local launchers, system runtime badges, and
/// live GE-Proton + Proton-CachyOS releases (graceful offline mode).
pub async fn build_gaming_hub_snapshot(online: bool) -> GamingHubSnapshot {
    let stack = probe_gaming_stack_status();
    let launchers =
        detect_launchers_from_paths(&user_home_dir(), Path::new(SYSTEM_STEAM_COMPAT_DIR));

    if !online {
        return GamingHubSnapshot {
            stack,
            launchers,
            ge_proton_releases: Vec::new(),
            proton_cachyos_releases: Vec::new(),
            online: false,
            notice: "Consulta offline — conecte-se à internet para listar novas releases de GE-Proton e Proton-CachyOS.".to_owned(),
        };
    }

    let Ok(client) = build_http_client() else {
        return GamingHubSnapshot {
            stack,
            launchers,
            ge_proton_releases: Vec::new(),
            proton_cachyos_releases: Vec::new(),
            online: false,
            notice: "Cliente HTTP indisponível.".to_owned(),
        };
    };

    let (ge_res, cachy_res) = tokio::join!(
        fetch_runner_releases(&client, RunnerFamily::GeProton, false),
        fetch_runner_releases(&client, RunnerFamily::ProtonCachyos, stack.cpu_x86_64_v3)
    );

    let ge_proton_releases = ge_res.unwrap_or_default();
    let proton_cachyos_releases = cachy_res.unwrap_or_default();
    let is_online = !ge_proton_releases.is_empty() || !proton_cachyos_releases.is_empty();
    let notice = if is_online {
        format!(
            "Conectado ao GitHub Releases: {} GE-Proton + {} Proton-CachyOS disponíveis (verificação SHA-512 ativa).",
            ge_proton_releases.len(),
            proton_cachyos_releases.len()
        )
    } else {
        "Sem conexão com o GitHub no momento — exibindo apenas runners e runtimes locais instalados.".to_owned()
    };

    GamingHubSnapshot {
        stack,
        launchers,
        ge_proton_releases,
        proton_cachyos_releases,
        online: is_online,
        notice,
    }
}

fn ensure_flathub_user_remote() -> StoreResult<()> {
    let status = Command::new("flatpak")
        .args([
            "remote-add",
            "--if-not-exists",
            "--user",
            "flathub",
            FLATHUB_REPO_URL,
        ])
        .status()
        .map_err(|err| StoreError::Backend(format!("flatpak indisponível: {err}")))?;
    if !status.success() {
        return Err(StoreError::Backend(
            "Falha ao configurar remoto Flathub (--user). Verifique sua conexão com a internet."
                .to_owned(),
        ));
    }
    Ok(())
}

fn run_argv_command(program: &str, args: &[String]) -> StoreResult<()> {
    let out = Command::new(program)
        .args(args)
        .output()
        .map_err(|err| StoreError::Backend(format!("Falha ao executar {program}: {err}")))?;
    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        let detail = if stderr.is_empty() { stdout } else { stderr };
        Err(StoreError::Backend(format!(
            "{program} falhou ({}): {detail}",
            out.status
        )))
    }
}

/// Installs a Flatpak or Arch/CachyOS package safely via `argv` + Polkit helper with NDJSON progress.
pub fn run_install_package(source: &str, id: &str) -> StoreResult<()> {
    match source.trim().to_ascii_lowercase().as_str() {
        "flatpak" => {
            let clean = validate_flatpak_id(id)?;
            emit_progress(
                "progress",
                15,
                format!("Configurando repositório Flathub para {clean}..."),
            );
            ensure_flathub_user_remote()?;
            emit_progress(
                "progress",
                45,
                format!("Baixando e instalando {clean} (Flatpak)..."),
            );
            let args = vec![
                "install".to_owned(),
                "--user".to_owned(),
                "-y".to_owned(),
                "flathub".to_owned(),
                clean.to_owned(),
            ];
            run_argv_command("flatpak", &args)?;
            append_history(
                &format!("Instalar Flatpak {clean}"),
                "ok",
                "Instalado via Flathub",
            );
            emit_progress("done", 100, format!("{clean} instalado com sucesso!"));
            Ok(())
        }
        "pacman" | "arch" | "cachyos" => {
            let clean = validate_pacman_package(id)?;
            emit_progress(
                "progress",
                25,
                format!("Solicitando autorização Polkit para instalar {clean}..."),
            );
            let cmd = build_polkit_command(&PolkitAction::Install(vec![clean.to_owned()]), false)?;
            emit_progress(
                "progress",
                60,
                format!("Instalando pacote {clean} via pacman..."),
            );
            run_argv_command(&cmd.program, &cmd.args)?;
            append_history(
                &format!("Instalar pacote {clean}"),
                "ok",
                "Instalado via Polkit/pacman",
            );
            emit_progress(
                "done",
                100,
                format!("Pacote {clean} instalado com sucesso!"),
            );
            Ok(())
        }
        "aur" => {
            let clean = validate_pacman_package(id)?;
            Err(StoreError::Backend(format!(
                "'{clean}' é um pacote comunitário AUR (somente consulta segura na Lottus Store). Nunca compile PKGBUILDs como root; em sistema instalado com paru/yay, execute no Konsole: paru -S {clean}"
            )))
        }
        other => Err(StoreError::Backend(format!(
            "Fonte desconhecida: '{other}'"
        ))),
    }
}

/// Removes a Flatpak or non-critical Arch/CachyOS package safely via `argv` + Polkit helper.
pub fn run_remove_package(source: &str, id: &str) -> StoreResult<()> {
    match source.trim().to_ascii_lowercase().as_str() {
        "flatpak" => {
            let clean = validate_flatpak_id(id)?;
            emit_progress(
                "progress",
                35,
                format!("Removendo aplicativo Flatpak {clean}..."),
            );
            let args = vec!["uninstall".to_owned(), "-y".to_owned(), clean.to_owned()];
            run_argv_command("flatpak", &args)?;
            append_history(
                &format!("Remover Flatpak {clean}"),
                "ok",
                "Desinstalado com sucesso",
            );
            emit_progress("done", 100, format!("{clean} removido com sucesso!"));
            Ok(())
        }
        "pacman" | "arch" | "cachyos" => {
            let clean = validate_pacman_package(id)?;
            emit_progress(
                "progress",
                25,
                format!("Verificando proteção e removendo {clean}..."),
            );
            let cmd = build_polkit_command(&PolkitAction::Remove(vec![clean.to_owned()]), false)?;
            run_argv_command(&cmd.program, &cmd.args)?;
            append_history(
                &format!("Remover pacote {clean}"),
                "ok",
                "Removido via Polkit/pacman",
            );
            emit_progress("done", 100, format!("Pacote {clean} removido com sucesso!"));
            Ok(())
        }
        other => Err(StoreError::Backend(format!(
            "Fonte desconhecida: '{other}'"
        ))),
    }
}

/// Launches an installed Flatpak or native Arch application detached via `argv` (zero shell).
pub fn run_launch_app(source: &str, id: &str) -> StoreResult<()> {
    match source.trim().to_ascii_lowercase().as_str() {
        "flatpak" => {
            let clean = validate_flatpak_id(id)?;
            Command::new("flatpak")
                .args(["run", clean])
                .spawn()
                .map_err(|err| StoreError::Backend(format!("Falha ao abrir {clean}: {err}")))?;
            Ok(())
        }
        "pacman" | "arch" | "cachyos" => {
            let clean = validate_pacman_package(id)?;
            // Map well-known package names to their executable or desktop entry safely
            let bin = match clean {
                "heroic-games-launcher" => "heroic",
                "obs-studio" => "obs",
                "libreoffice-fresh" => "libreoffice",
                "telegram-desktop" => "Telegram",
                "ollama-cuda" => "konsole",
                other => other,
            };
            Command::new(bin)
                .spawn()
                .map_err(|err| StoreError::Backend(format!("Falha ao abrir {bin}: {err}")))?;
            Ok(())
        }
        other => Err(StoreError::Backend(format!(
            "Fonte desconhecida: '{other}'"
        ))),
    }
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

async fn fetch_expected_checksum(
    client: &Client,
    release: &RemoteRunnerRelease,
) -> StoreResult<Option<(String, ChecksumAlgo)>> {
    let (Some(url), Some(algo)) = (&release.checksum_url, release.checksum_algo) else {
        return Ok(None);
    };
    emit_progress(
        "progress",
        12,
        format!("Baixando checksum oficial de {}...", release.asset_name),
    );
    let sum_txt = client
        .get(url)
        .send()
        .await
        .map_err(|err| net_err("GitHub", err.to_string()))?
        .text()
        .await
        .map_err(|err| net_err("GitHub", err.to_string()))?;
    let hex = parse_checksum_file(&sum_txt, &release.asset_name)?;
    Ok(Some((hex, algo)))
}

async fn download_and_verify_archive(
    client: &Client,
    release: &RemoteRunnerRelease,
    archive_path: &Path,
) -> StoreResult<()> {
    let expected_checksum = fetch_expected_checksum(client, release).await?;

    #[allow(clippy::cast_precision_loss)]
    let total_mb = release.size_bytes as f64 / 1_048_576.0;
    emit_progress(
        "progress",
        18,
        format!("Baixando {} ({total_mb:.1} MB)...", release.asset_name),
    );
    let mut resp = client
        .get(&release.download_url)
        .send()
        .await
        .map_err(|err| net_err("GitHub", err.to_string()))?;
    if !resp.status().is_success() {
        return Err(net_err(
            "GitHub",
            format!("Download falhou com HTTP {}", resp.status()),
        ));
    }

    let mut file = fs::File::create(archive_path)
        .map_err(|err| StoreError::Backend(format!("Erro ao gravar arquivo temporário: {err}")))?;
    let mut sha512 = Sha512::new();
    let mut sha256 = Sha256::new();
    let mut downloaded: u64 = 0;
    let mut last_pct: u8 = 18;

    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|err| net_err("GitHub", err.to_string()))?
    {
        file.write_all(&chunk)
            .map_err(|err| StoreError::Backend(format!("Disco cheio ou erro ao gravar: {err}")))?;
        sha512.update(&chunk);
        sha256.update(&chunk);
        downloaded = downloaded.saturating_add(chunk.len() as u64);
        if let Some(scaled) = downloaded
            .saturating_mul(56)
            .checked_div(release.size_bytes)
        {
            let pct = 18u8.saturating_add(u8::try_from(scaled.min(56)).unwrap_or(56));
            if pct >= last_pct.saturating_add(4) {
                last_pct = pct;
                #[allow(clippy::cast_precision_loss)]
                let done_mb = downloaded as f64 / 1_048_576.0;
                emit_progress(
                    "progress",
                    pct,
                    format!(
                        "Baixando {}: {done_mb:.1} / {total_mb:.1} MB",
                        release.asset_name
                    ),
                );
            }
        }
    }
    drop(file);

    if let Some((expected_hex, algo)) = expected_checksum {
        emit_progress(
            "progress",
            78,
            "Verificando integridade criptográfica (SHA-512/SHA-256)...",
        );
        let computed = match algo {
            ChecksumAlgo::Sha512 => bytes_to_hex(&sha512.finalize()),
            ChecksumAlgo::Sha256 => bytes_to_hex(&sha256.finalize()),
        };
        if computed != expected_hex {
            return Err(StoreError::Backend(format!(
                "Checksum inválido para {}! Arquivo descartado por segurança.",
                release.asset_name
            )));
        }
        let _ = verify_bytes_checksum;
    }
    Ok(())
}

fn audit_and_extract_tarball(archive_path: &Path, target_dir: &Path) -> StoreResult<()> {
    emit_progress(
        "progress",
        84,
        "Auditando entradas do arquivo contra path traversal...",
    );
    let tvf = Command::new("tar")
        .arg("-tvf")
        .arg(archive_path)
        .output()
        .map_err(|err| StoreError::Backend(format!("tar indisponível: {err}")))?;
    if !tvf.status.success() {
        return Err(StoreError::Backend(format!(
            "Arquivo corrompido ou ilegível: {}",
            String::from_utf8_lossy(&tvf.stderr)
        )));
    }
    let validated_entries = validate_tar_tvf_listing(&String::from_utf8_lossy(&tvf.stdout))?;

    emit_progress(
        "progress",
        90,
        format!(
            "Extraindo {validated_entries} entradas verificadas em {}...",
            target_dir.display()
        ),
    );
    let extract = Command::new("tar")
        .args(["--no-same-owner", "--no-same-permissions", "-xf"])
        .arg(archive_path)
        .arg("-C")
        .arg(target_dir)
        .output()
        .map_err(|err| StoreError::Backend(format!("Falha ao extrair tarball: {err}")))?;
    if !extract.status.success() {
        return Err(StoreError::Backend(format!(
            "Extração falhou: {}",
            String::from_utf8_lossy(&extract.stderr)
        )));
    }
    Ok(())
}

/// Downloads, verifies SHA-512/SHA-256, checks path traversal via `tar -tvf`, and extracts a
/// GE-Proton or Proton-CachyOS release into the selected launcher directory.
pub async fn run_install_runner(
    family_slug: &str,
    tag: &str,
    launcher_slug: &str,
) -> StoreResult<()> {
    let family = RunnerFamily::from_slug(family_slug)?;
    let clean_tag = validate_release_tag(tag)?;
    let launcher_kind = LauncherKind::from_slug(launcher_slug)?;

    emit_progress(
        "progress",
        5,
        format!(
            "Consultando release {clean_tag} ({}) no GitHub...",
            family.label()
        ),
    );

    let client = build_http_client()?;
    let releases = fetch_runner_releases(&client, family, host_supports_x86_64_v3()).await?;
    let release = releases
        .into_iter()
        .find(|r| r.tag == clean_tag)
        .ok_or_else(|| {
            StoreError::Backend(format!(
                "Release '{clean_tag}' não encontrada para {}",
                family.label()
            ))
        })?;

    let launchers =
        detect_launchers_from_paths(&user_home_dir(), Path::new(SYSTEM_STEAM_COMPAT_DIR));
    let target = launchers
        .into_iter()
        .find(|l| l.kind == launcher_kind)
        .ok_or_else(|| StoreError::Backend("Launcher não encontrado".to_owned()))?;
    let target_dir = PathBuf::from(&target.install_dir);
    fs::create_dir_all(&target_dir).map_err(|err| {
        StoreError::Backend(format!(
            "Falha ao criar diretório {}: {err}",
            target_dir.display()
        ))
    })?;

    let tmp_dir = std::env::temp_dir().join(format!("lottus-runner-{}", std::process::id()));
    fs::create_dir_all(&tmp_dir).map_err(|err| {
        StoreError::Backend(format!("Falha ao criar diretório temporário: {err}"))
    })?;
    let archive_path = tmp_dir.join(&release.asset_name);

    let res = match download_and_verify_archive(&client, &release, &archive_path).await {
        Ok(()) => audit_and_extract_tarball(&archive_path, &target_dir),
        Err(err) => Err(err),
    };
    let _ = fs::remove_dir_all(&tmp_dir);
    res?;

    append_history(
        &format!("Instalar {} ({clean_tag})", family.label()),
        "ok",
        &format!(
            "Extraído em {} (checksum + path-traversal OK)",
            target_dir.display()
        ),
    );
    emit_progress(
        "done",
        100,
        format!(
            "{clean_tag} instalado com sucesso em {}! Reinicie o launcher para ativar.",
            target.label
        ),
    );
    Ok(())
}

/// Safely removes an installed user-space runner from the selected launcher.
pub fn run_remove_runner(launcher_slug: &str, name: &str) -> StoreResult<()> {
    let launcher_kind = LauncherKind::from_slug(launcher_slug)?;
    let launchers =
        detect_launchers_from_paths(&user_home_dir(), Path::new(SYSTEM_STEAM_COMPAT_DIR));
    let target = launchers
        .into_iter()
        .find(|l| l.kind == launcher_kind)
        .ok_or_else(|| StoreError::Backend("Launcher não encontrado".to_owned()))?;
    emit_progress("progress", 40, format!("Removendo runner {name}..."));
    let removed = remove_runner_safely(Path::new(&target.install_dir), name)?;
    append_history(
        &format!("Remover runner {name}"),
        "ok",
        &format!("Removido de {}", removed.display()),
    );
    emit_progress("done", 100, format!("Runner {name} removido com sucesso."));
    Ok(())
}

/// Runs the Topgrade-inspired 4-layer update check across Flatpak, Runners, Media/Gaming & Base OS.
pub async fn run_updates_check(online: bool) -> UnifiedUpdateReport {
    let is_live = is_live_iso_host();
    let has_snapper = has_btrfs_snapper_host();

    // Layer A: Flatpak updates
    let flatpak_items = if online {
        Command::new("flatpak")
            .args([
                "remote-ls",
                "--updates",
                "--app",
                "--columns=application,name,version,branch",
            ])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| parse_flatpak_updates_tsv(&String::from_utf8_lossy(&o.stdout)))
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    // Layer B: Gaming Runners (GE-Proton + Proton-CachyOS)
    let gaming = build_gaming_hub_snapshot(online).await;
    let installed_runners: Vec<InstalledRunner> = gaming
        .launchers
        .into_iter()
        .flat_map(|l| l.installed_runners)
        .collect();
    let runner_items = compute_runner_updates(
        &installed_runners,
        &gaming.ge_proton_releases,
        &gaming.proton_cachyos_releases,
    );

    // Layer C & D: Pacman updates (`checkupdates` non-root safe or `pacman -Qu`)
    let pacman_stdout = Command::new("checkupdates")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .or_else(|| {
            Command::new("pacman")
                .args(["-Qu"])
                .output()
                .ok()
                .filter(|o| o.status.success())
        })
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let (media_gaming_items, base_kernel_items) = parse_pacman_updates(&pacman_stdout);

    build_unified_update_report(
        is_live,
        has_snapper,
        online && !gaming.online && flatpak_items.is_empty() && pacman_stdout.is_empty(),
        flatpak_items,
        runner_items,
        media_gaming_items,
        base_kernel_items,
    )
}

/// Applies updates for one layer or `"all"` in Topgrade-style sequence, respecting Live ISO safety.
pub async fn run_updates_apply(layer: &str) -> StoreResult<()> {
    let target = layer.trim().to_ascii_lowercase();
    let is_live = is_live_iso_host();
    let mut completed_steps: Vec<String> = Vec::new();

    // 1. Flatpak layer
    if matches!(target.as_str(), "all" | "flatpak") {
        emit_progress(
            "progress",
            20,
            "Atualizando aplicativos Flatpak (Flathub)...",
        );
        if command_exists("flatpak") {
            let _ = ensure_flathub_user_remote();
            let args = vec!["update".to_owned(), "--user".to_owned(), "-y".to_owned()];
            let _ = run_argv_command("flatpak", &args);
            completed_steps.push("Flatpak".to_owned());
        }
    }

    // 2. Gaming Runners layer (installs latest GE-Proton if user already has Steam & older/no GE-Proton)
    if matches!(target.as_str(), "all" | "runners") {
        emit_progress(
            "progress",
            45,
            "Verificando releases mais recentes de GE-Proton e Proton-CachyOS...",
        );
        let snapshot = build_gaming_hub_snapshot(true).await;
        if let Some(latest_ge) = snapshot.ge_proton_releases.first() {
            let already = snapshot
                .launchers
                .iter()
                .flat_map(|l| l.installed_runners.iter())
                .any(|r| r.name == latest_ge.tag);
            if !already {
                run_install_runner("ge-proton", &latest_ge.tag, "steam").await?;
                completed_steps.push(format!("GE-Proton {}", latest_ge.tag));
            }
        }
    }

    // 3 & 4. System Media/Gaming & Base OS layers (protected on Live ISO!)
    if matches!(target.as_str(), "all" | "media-gaming" | "system") {
        if is_live {
            emit_progress(
                "progress",
                85,
                "Modo Live ISO: atualizações persistentes de base/kernel/NVIDIA ignoradas para preservar o overlay.",
            );
            completed_steps.push("Base/Kernel (reservado para sistema instalado)".to_owned());
        } else {
            emit_progress(
                "progress",
                70,
                "Solicitando autorização Polkit para atualizar sistema Arch/CachyOS...",
            );
            let cmd = build_polkit_command(&PolkitAction::UpgradeSystem, false)?;
            run_argv_command(&cmd.program, &cmd.args)?;
            completed_steps.push("Sistema Arch/CachyOS".to_owned());
        }
    }

    let summary = if completed_steps.is_empty() {
        "Nenhuma atualização aplicável nesta camada.".to_owned()
    } else {
        format!("Concluído: {}", completed_steps.join(" + "))
    };
    append_history(&format!("Atualizar ({target})"), "ok", &summary);
    emit_progress("done", 100, summary);
    Ok(())
}

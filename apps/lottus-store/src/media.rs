//! Persistent icon/screenshot disk cache (`~/.cache/lottus-store/`), local `AppStream`
//! (`archlinux-appstream-data` + Flatpak) loader, and bundled SQLite ODRS cache manager
//! (`#![forbid(unsafe_code)]`).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use lottus_store_core::{
    ARCH_SWCATALOG_ROOT, AppStreamComponent, LocalAppStreamIndex, MAX_ICON_CACHE_BYTES,
    MAX_SCREENSHOT_CACHE_BYTES, OdrsCacheDb, OdrsRatingSummary, OdrsReview,
    cache_file_path_for_url, fetch_odrs_ratings_online, fetch_odrs_reviews_online,
    load_local_appstream_index, path_to_file_url, resolve_prioritized_local_icon,
    validate_cached_image_response,
};
use reqwest::Client;
use tokio::sync::Semaphore;

const MAX_CONCURRENT_IMAGE_FETCHES: usize = 8;

/// Returns the user's home directory (`$HOME` / `%USERPROFILE%`).
pub fn user_home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map_or_else(|| PathBuf::from("/home/lottus"), PathBuf::from)
}

/// Base persistent cache directory (`~/.cache/lottus-store`).
pub fn store_cache_root() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map_or_else(|| user_home_dir().join(".cache"), PathBuf::from);
    base.join("lottus-store")
}

/// Persistent icon cache directory (`~/.cache/lottus-store/icons`).
pub fn icon_cache_dir() -> PathBuf {
    store_cache_root().join("icons")
}

/// Persistent screenshot cache directory (`~/.cache/lottus-store/screenshots`).
pub fn screenshot_cache_dir() -> PathBuf {
    store_cache_root().join("screenshots")
}

/// Persistent ODRS SQLite cache database (`~/.cache/lottus-store/odrs_cache.sqlite`).
pub fn odrs_cache_db_path() -> PathBuf {
    store_cache_root().join("odrs_cache.sqlite")
}

/// Default Linux icon search roots (`WhiteSur-purple-dark`, `hicolor`, `pixmaps`, user icons).
pub fn system_icon_roots() -> Vec<PathBuf> {
    vec![
        user_home_dir().join(".local/share/icons"),
        PathBuf::from("/usr/share/icons"),
        PathBuf::from("/usr/share/pixmaps"),
    ]
}

/// Loads local `AppStream` metadata from `archlinux-appstream-data` and system/user Flatpak roots.
pub fn load_host_appstream_index() -> LocalAppStreamIndex {
    let flatpak_roots = vec![
        PathBuf::from("/var/lib/flatpak"),
        user_home_dir().join(".local/share/flatpak"),
    ];
    load_local_appstream_index(Path::new(ARCH_SWCATALOG_ROOT), &flatpak_roots)
}

/// Opens the persistent ODRS cache database, refreshing aggregate ratings from `odrs.gnome.org`
/// when `online` is `true` and the 24-hour cache is absent/stale (or when `force_refresh` is set).
pub async fn open_and_maybe_refresh_odrs(
    client: &Client,
    online: bool,
    force_refresh: bool,
) -> Option<OdrsCacheDb> {
    let mut db = OdrsCacheDb::open(&odrs_cache_db_path()).ok()?;
    if online
        && (force_refresh || !db.ratings_are_fresh())
        && let Ok(fresh_map) = fetch_odrs_ratings_online(client).await
    {
        let _ = db.save_ratings(&fresh_map);
    }
    Some(db)
}

/// Looks up a real ODRS rating for an item using its Flatpak ID, `AppStream` ID, or `pacman` name.
/// Strictly returns `None` when no real ratings exist (zero fake ratings).
pub fn lookup_item_odrs_rating(
    db: Option<&OdrsCacheDb>,
    flatpak_id: Option<&str>,
    appstream: Option<&AppStreamComponent>,
    fallback_id: Option<&str>,
) -> Option<OdrsRatingSummary> {
    let cache = db?;
    if let Some(fp) = flatpak_id
        && let Some(r) = cache.lookup_rating(fp)
    {
        return Some(r);
    }
    if let Some(comp) = appstream
        && let Some(r) = cache.lookup_rating(&comp.app_id)
    {
        return Some(r);
    }
    if let Some(fb) = fallback_id
        && let Some(r) = cache.lookup_rating(fb)
    {
        return Some(r);
    }
    None
}

/// Fetches recent ODRS reviews (up to `limit`) with SQLite cache fallback.
pub async fn load_or_fetch_odrs_reviews(
    client: &Client,
    db: Option<&OdrsCacheDb>,
    app_id: &str,
    version: &str,
    limit: usize,
    online: bool,
) -> Vec<OdrsReview> {
    if let Some(cache) = db
        && let Some(cached) = cache.lookup_reviews(app_id, online)
    {
        return cached;
    }
    if online && let Ok(fresh) = fetch_odrs_reviews_online(client, app_id, version, limit).await {
        if let Some(cache) = db {
            let _ = cache.save_reviews(app_id, &fresh);
        }
        return fresh;
    }
    db.and_then(|c| c.lookup_reviews(app_id, false))
        .unwrap_or_default()
}

/// Downloads a single image URL safely into `cache_dir` (validating `Content-Type` and max size),
/// returning the resulting `file://` URL on success.
pub async fn fetch_and_cache_image(
    client: &Client,
    cache_dir: &Path,
    cache_key: &str,
    url: &str,
    max_bytes: usize,
) -> Option<String> {
    if !url.starts_with("https://") {
        return None;
    }
    let dest = cache_file_path_for_url(cache_dir, cache_key, url);
    if dest.is_file() {
        return Some(path_to_file_url(&dest));
    }
    let _ = fs::create_dir_all(cache_dir);

    let resp = client
        .get(url)
        .timeout(Duration::from_secs(5))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let bytes = resp.bytes().await.ok()?;
    validate_cached_image_response(content_type.as_deref(), &bytes, max_bytes).ok()?;

    let tmp_path = dest.with_extension("tmp");
    fs::write(&tmp_path, &bytes).ok()?;
    if fs::rename(&tmp_path, &dest).is_err() {
        let _ = fs::remove_file(&tmp_path);
        return None;
    }
    Some(path_to_file_url(&dest))
}

/// Resolves an item's local icon synchronously using priority:
/// 1. Local `AppStream` cached icon (`swcatalog` / Flatpak `AppStream`)
/// 2. Persistent `~/.cache/lottus-store/icons/` file
/// 3. Installed system icon theme (`WhiteSur-purple-dark` / `hicolor` / `pixmaps`)
pub fn resolve_local_icon_url(
    appstream: Option<&AppStreamComponent>,
    cache_key: &str,
    remote_url: Option<&str>,
    theme_candidates: &[&str],
) -> String {
    let cache_dir = icon_cache_dir();
    let roots = system_icon_roots();
    resolve_prioritized_local_icon(
        appstream,
        &cache_dir,
        cache_key,
        remote_url,
        theme_candidates,
        &roots,
    )
    .map(|p| path_to_file_url(&p))
    .unwrap_or_default()
}

/// Downloads missing remote icons for a batch of `(index, cache_key, url)` items concurrently
/// (bounded to 8 parallel fetches) into `~/.cache/lottus-store/icons/`.
pub async fn cache_missing_icons_batch(
    client: &Client,
    jobs: Vec<(usize, String, String)>,
) -> Vec<(usize, String)> {
    if jobs.is_empty() {
        return Vec::new();
    }
    let cache_dir = icon_cache_dir();
    let _ = fs::create_dir_all(&cache_dir);
    let sem = Arc::new(Semaphore::new(MAX_CONCURRENT_IMAGE_FETCHES));
    let mut handles = Vec::with_capacity(jobs.len());

    for (idx, key, url) in jobs {
        let permit_sem = Arc::clone(&sem);
        let http = client.clone();
        let dir = cache_dir.clone();
        handles.push(tokio::spawn(async move {
            let Ok(_permit) = permit_sem.acquire_owned().await else {
                return None;
            };
            let file_url =
                fetch_and_cache_image(&http, &dir, &key, &url, MAX_ICON_CACHE_BYTES).await?;
            Some((idx, file_url))
        }));
    }

    let mut resolved = Vec::new();
    for handle in handles {
        if let Ok(Some(pair)) = handle.await {
            resolved.push(pair);
        }
    }
    resolved
}

/// Downloads and caches up to 4 screenshots concurrently into `~/.cache/lottus-store/screenshots/`.
pub async fn cache_screenshots_batch(
    client: &Client,
    app_key: &str,
    urls: &[String],
) -> Vec<String> {
    if urls.is_empty() {
        return Vec::new();
    }
    let cache_dir = screenshot_cache_dir();
    let _ = fs::create_dir_all(&cache_dir);
    let mut handles = Vec::new();

    for (idx, url) in urls.iter().take(4).enumerate() {
        let http = client.clone();
        let dir = cache_dir.clone();
        let key = format!("{app_key}-ss-{idx}");
        let u = url.clone();
        handles.push(tokio::spawn(async move {
            fetch_and_cache_image(&http, &dir, &key, &u, MAX_SCREENSHOT_CACHE_BYTES).await
        }));
    }

    let mut out = Vec::new();
    for handle in handles {
        if let Ok(Some(file_url)) = handle.await {
            out.push(file_url);
        }
    }
    out
}

/// Formats a byte size cleanly in Portuguese-BR (`"216,0 MB"`, `"1,2 GB"`, `"840 KB"`).
#[allow(clippy::cast_precision_loss)]
pub fn format_bytes_pt_br(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB).replace('.', ",")
    } else if b >= MB {
        format!("{:.1} MB", b / MB).replace('.', ",")
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

//! Asynchronous **`SteamGridDB` API v2** client (`reqwest` + `rustls-tls`) with disk caching.
//!
//! No API secret is ever embedded in source code — users configure their personal key in
//! **`LottusGame Center`**, or use local cover files / stylized Purple Obsidian fallbacks.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use lottus_core::LottusPaths;
use reqwest::Client;
use serde::{Deserialize, Serialize};

use crate::error::{GamesError, GamesResult};

/// Base URL for the official `SteamGridDB` API v2.
pub const STEAMGRIDDB_API_BASE: &str = "https://www.steamgriddb.com/api/v2";

const HTTP_TIMEOUT: Duration = Duration::from_secs(7);

/// Single game match returned by `GET /search/autocomplete/{term}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SgdbGameMatch {
    /// Numeric `SteamGridDB` game ID.
    pub id: u64,
    /// Matched game title.
    pub name: String,
    /// Whether the game entry is verified on `SteamGridDB`.
    #[serde(default)]
    pub verified: bool,
}

/// Single artwork URL returned by `grids`, `heroes`, or `logos` endpoints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SgdbArtworkAsset {
    /// Numeric artwork ID.
    pub id: u64,
    /// Full-resolution image URL.
    pub url: String,
    /// Thumbnail preview URL.
    #[serde(default)]
    pub thumb: String,
    /// Pixel width.
    #[serde(default)]
    pub width: u32,
    /// Pixel height.
    #[serde(default)]
    pub height: u32,
    /// MIME type (`image/png`, `image/jpeg`, `image/webp`).
    #[serde(default)]
    pub mime: String,
    /// Community upvotes score.
    #[serde(default)]
    pub score: i32,
}

/// Locally cached artwork file paths downloaded for a game.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CachedGameArtwork {
    /// Vertical cover (`600x900`) path on disk.
    pub cover_path: Option<PathBuf>,
    /// Wide hero banner path on disk.
    pub hero_path: Option<PathBuf>,
    /// Transparent logo path on disk.
    pub logo_path: Option<PathBuf>,
}

#[derive(Debug, Deserialize)]
struct SgdbEnvelope<T> {
    #[serde(default)]
    success: bool,
    #[serde(default)]
    data: T,
}

/// Parses raw JSON from `GET /api/v2/search/autocomplete/{term}` deterministically offline.
pub fn parse_sgdb_search_json(json_body: &str) -> GamesResult<Vec<SgdbGameMatch>> {
    let parsed: SgdbEnvelope<Vec<SgdbGameMatch>> = serde_json::from_str(json_body)?;
    if !parsed.success {
        return Ok(Vec::new());
    }
    Ok(parsed.data)
}

/// Parses raw JSON from `grids`, `heroes`, or `logos` endpoints deterministically offline.
pub fn parse_sgdb_assets_json(json_body: &str) -> GamesResult<Vec<SgdbArtworkAsset>> {
    let parsed: SgdbEnvelope<Vec<SgdbArtworkAsset>> = serde_json::from_str(json_body)?;
    if !parsed.success {
        return Ok(Vec::new());
    }
    let mut assets = parsed.data;
    assets.sort_by_key(|a| std::cmp::Reverse(a.score));
    Ok(assets)
}

/// Percent-encodes a search query segment cleanly without extra crates.
pub fn encode_sgdb_term(term: &str) -> String {
    let mut out = String::with_capacity(term.len() * 2);
    for &byte in term.as_bytes() {
        let safe = byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~');
        if safe {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// Async client for `SteamGridDB` API v2 supporting user-configured keys and disk caching.
#[derive(Clone)]
pub struct SteamGridDbClient {
    http: Client,
}

impl Default for SteamGridDbClient {
    fn default() -> Self {
        Self::new()
    }
}

impl SteamGridDbClient {
    /// Initializes a `rustls-tls` HTTP client with a safe timeout.
    pub fn new() -> Self {
        let http = Client::builder()
            .user_agent("LottusGameCenter/0.1 (LottusOS Obsidian Lotus)")
            .timeout(HTTP_TIMEOUT)
            .connect_timeout(Duration::from_secs(4))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self { http }
    }

    /// Searches `SteamGridDB` by game title using the user's Bearer API key.
    pub async fn search_game(&self, api_key: &str, title: &str) -> GamesResult<Vec<SgdbGameMatch>> {
        let key = api_key.trim();
        if key.is_empty() {
            return Err(GamesError::MissingApiKey);
        }
        let encoded = encode_sgdb_term(title.trim());
        let url = format!("{STEAMGRIDDB_API_BASE}/search/autocomplete/{encoded}");
        let body = self.get_authed_text(key, &url).await?;
        parse_sgdb_search_json(&body)
    }

    /// Fetches vertical 600x900 cover grids for `sgdb_game_id`.
    pub async fn fetch_grids(
        &self,
        api_key: &str,
        sgdb_game_id: u64,
    ) -> GamesResult<Vec<SgdbArtworkAsset>> {
        let key = api_key.trim();
        if key.is_empty() {
            return Err(GamesError::MissingApiKey);
        }
        let url = format!("{STEAMGRIDDB_API_BASE}/grids/game/{sgdb_game_id}?dimensions=600x900");
        let body = self.get_authed_text(key, &url).await?;
        parse_sgdb_assets_json(&body)
    }

    /// Fetches wide hero banners for `sgdb_game_id`.
    pub async fn fetch_heroes(
        &self,
        api_key: &str,
        sgdb_game_id: u64,
    ) -> GamesResult<Vec<SgdbArtworkAsset>> {
        let key = api_key.trim();
        if key.is_empty() {
            return Err(GamesError::MissingApiKey);
        }
        let url = format!("{STEAMGRIDDB_API_BASE}/heroes/game/{sgdb_game_id}");
        let body = self.get_authed_text(key, &url).await?;
        parse_sgdb_assets_json(&body)
    }

    /// Fetches transparent game logos for `sgdb_game_id`.
    pub async fn fetch_logos(
        &self,
        api_key: &str,
        sgdb_game_id: u64,
    ) -> GamesResult<Vec<SgdbArtworkAsset>> {
        let key = api_key.trim();
        if key.is_empty() {
            return Err(GamesError::MissingApiKey);
        }
        let url = format!("{STEAMGRIDDB_API_BASE}/logos/game/{sgdb_game_id}");
        let body = self.get_authed_text(key, &url).await?;
        parse_sgdb_assets_json(&body)
    }

    /// Searches and downloads best grid, hero, and logo into the local `LottusOS` artwork cache.
    pub async fn download_artwork_for_game(
        &self,
        api_key: &str,
        game_slug: &str,
        title: &str,
    ) -> GamesResult<CachedGameArtwork> {
        let matches = self.search_game(api_key, title).await?;
        let first = matches.first().ok_or_else(|| {
            GamesError::Network(format!(
                "nenhum jogo encontrado no SteamGridDB para '{title}'"
            ))
        })?;

        let (grids_res, heroes_res, logos_res) = tokio::join!(
            self.fetch_grids(api_key, first.id),
            self.fetch_heroes(api_key, first.id),
            self.fetch_logos(api_key, first.id),
        );

        let cache_dir = artwork_cache_dir(game_slug);
        tokio::fs::create_dir_all(&cache_dir)
            .await
            .map_err(|source| GamesError::Io {
                path: cache_dir.clone(),
                source,
            })?;

        let mut cached = CachedGameArtwork::default();
        if let Ok(grids) = grids_res
            && let Some(asset) = grids.first()
        {
            cached.cover_path = self
                .download_asset_to_dir(asset, &cache_dir, "grid")
                .await
                .ok();
        }
        if let Ok(heroes) = heroes_res
            && let Some(asset) = heroes.first()
        {
            cached.hero_path = self
                .download_asset_to_dir(asset, &cache_dir, "hero")
                .await
                .ok();
        }
        if let Ok(logos) = logos_res
            && let Some(asset) = logos.first()
        {
            cached.logo_path = self
                .download_asset_to_dir(asset, &cache_dir, "logo")
                .await
                .ok();
        }

        Ok(cached)
    }

    async fn get_authed_text(&self, api_key: &str, url: &str) -> GamesResult<String> {
        let resp = self
            .http
            .get(url)
            .bearer_auth(api_key)
            .send()
            .await
            .map_err(|err| GamesError::Network(err.to_string()))?;

        if !resp.status().is_success() {
            return Err(GamesError::Network(format!("HTTP {}", resp.status())));
        }

        resp.text()
            .await
            .map_err(|err| GamesError::Network(err.to_string()))
    }

    async fn download_asset_to_dir(
        &self,
        asset: &SgdbArtworkAsset,
        dir: &Path,
        stem: &str,
    ) -> GamesResult<PathBuf> {
        let resp = self
            .http
            .get(&asset.url)
            .send()
            .await
            .map_err(|err| GamesError::Network(err.to_string()))?;
        if !resp.status().is_success() {
            return Err(GamesError::Network(format!("HTTP {}", resp.status())));
        }
        let bytes = resp
            .bytes()
            .await
            .map_err(|err| GamesError::Network(err.to_string()))?;

        let ext = extension_from_mime_or_url(&asset.mime, &asset.url);
        let dest = dir.join(format!("{stem}.{ext}"));
        tokio::fs::write(&dest, &bytes)
            .await
            .map_err(|source| GamesError::Io {
                path: dest.clone(),
                source,
            })?;
        Ok(dest)
    }
}

/// Resolves the per-game artwork cache directory inside `LottusPaths::cache_dir`.
pub fn artwork_cache_dir(game_slug: &str) -> PathBuf {
    let base = LottusPaths::detect().map_or_else(
        |_| std::env::temp_dir().join("lottus-cache"),
        |p| p.cache_dir,
    );
    base.join("games").join(game_slug)
}

fn extension_from_mime_or_url(mime: &str, url: &str) -> &'static str {
    let ext = Path::new(url).extension();
    if mime.contains("jpeg")
        || mime.contains("jpg")
        || ext.is_some_and(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg"))
    {
        "jpg"
    } else if mime.contains("webp") || ext.is_some_and(|e| e.eq_ignore_ascii_case("webp")) {
        "webp"
    } else {
        "png"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steamgriddb_v2_search_and_artwork_fixtures_parse_cleanly_offline() {
        let search_json = r#"{
            "success": true,
            "data": [
                { "id": 5255029, "name": "Cyberpunk 2077", "verified": true },
                { "id": 5299100, "name": "Cyberpunk 2077: Phantom Liberty", "verified": true }
            ]
        }"#;
        let matches = parse_sgdb_search_json(search_json).expect("parse search");
        assert_eq!(matches.len(), 2);
        assert_eq!(matches[0].id, 5_255_029);
        assert_eq!(matches[0].name, "Cyberpunk 2077");

        let grids_json = r#"{
            "success": true,
            "data": [
                {
                    "id": 101,
                    "url": "https://cdn2.steamgriddb.com/grid/low.png",
                    "thumb": "https://cdn2.steamgriddb.com/thumb/low.png",
                    "width": 600,
                    "height": 900,
                    "mime": "image/png",
                    "score": 5
                },
                {
                    "id": 102,
                    "url": "https://cdn2.steamgriddb.com/grid/best.webp",
                    "thumb": "https://cdn2.steamgriddb.com/thumb/best.webp",
                    "width": 600,
                    "height": 900,
                    "mime": "image/webp",
                    "score": 42
                }
            ]
        }"#;
        let grids = parse_sgdb_assets_json(grids_json).expect("parse grids");
        assert_eq!(grids.len(), 2);
        // Sorted by highest community score first.
        assert_eq!(grids[0].id, 102);
        assert_eq!(grids[0].width, 600);
        assert_eq!(grids[0].height, 900);
    }

    #[tokio::test]
    async fn missing_api_key_returns_clean_error_without_network_call() {
        let client = SteamGridDbClient::new();
        let err = client
            .search_game("", "Elden Ring")
            .await
            .expect_err("empty key must fail cleanly");
        assert!(matches!(err, GamesError::MissingApiKey));
    }
}

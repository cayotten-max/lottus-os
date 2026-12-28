//! Live online clients for **Flathub API v2** and **AUR RPC v5** (`reqwest` + `rustls-tls`).
//!
//! Pure JSON parsers are exposed publicly so unit tests validate real-world API fixtures
//! 100% deterministically without network access.

use std::fmt::Write as _;
use std::time::Duration;

use lottus_core::PackageSource;
use reqwest::Client;
use serde::{Deserialize, Serialize};

use crate::dedup::canonical_app_key;
use crate::error::{StoreError, StoreResult};
use crate::model::{AppCategory, InstallState, SourcePackage};

/// Official Flathub API v2 search endpoint.
pub const FLATHUB_SEARCH_URL: &str = "https://flathub.org/api/v2/search";

/// Official Arch User Repository RPC v5 search prefix.
pub const AUR_RPC_V5_SEARCH_PREFIX: &str = "https://aur.archlinux.org/rpc/v5/search/";

const HTTP_TIMEOUT: Duration = Duration::from_secs(6);
const MAX_ONLINE_RESULTS: usize = 24;

#[derive(Debug, Serialize)]
struct FlathubSearchRequest<'a> {
    query: &'a str,
    filters: Vec<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct FlathubSearchResponse {
    #[serde(default)]
    hits: Vec<FlathubHit>,
}

#[derive(Debug, Deserialize)]
struct FlathubHit {
    #[serde(default)]
    app_id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    main_categories: Vec<String>,
    #[serde(default)]
    developer_name: String,
    #[serde(default)]
    verification_verified: bool,
}

#[derive(Debug, Deserialize)]
struct AurRpcResponse {
    #[serde(default)]
    results: Vec<AurPackageRecord>,
}

#[derive(Debug, Deserialize)]
struct AurPackageRecord {
    #[serde(rename = "Name", default)]
    name: String,
    #[serde(rename = "Version", default)]
    version: String,
    #[serde(rename = "Description", default)]
    description: Option<String>,
    #[serde(rename = "Maintainer", default)]
    maintainer: Option<String>,
    #[serde(rename = "Popularity", default)]
    popularity: f64,
}

/// Parses a raw **Flathub API v2** `/api/v2/search` JSON payload into normalized [`SourcePackage`] entries.
pub fn parse_flathub_search_json(json_body: &str) -> StoreResult<Vec<SourcePackage>> {
    let parsed: FlathubSearchResponse =
        serde_json::from_str(json_body).map_err(|err| StoreError::Parse {
            source_name: "Flathub",
            message: err.to_string(),
        })?;

    Ok(parsed
        .hits
        .into_iter()
        .filter(|h| !h.app_id.trim().is_empty())
        .take(MAX_ONLINE_RESULTS)
        .map(|hit| {
            let name = if hit.name.trim().is_empty() {
                hit.app_id.clone()
            } else {
                hit.name
            };
            let mut raw_cats = hit.main_categories;
            raw_cats.extend(hit.categories);
            let category = AppCategory::infer(&raw_cats, &name, &hit.summary);
            let developer = if hit.developer_name.trim().is_empty() {
                "Flathub".to_owned()
            } else {
                hit.developer_name
            };

            SourcePackage {
                canonical_key: canonical_app_key(&hit.app_id, &name),
                package_id: hit.app_id,
                source: PackageSource::Flatpak,
                name,
                summary: hit.summary,
                category,
                version: "Flathub latest".to_owned(),
                installed_version: None,
                developer,
                verified: hit.verification_verified,
                featured: false,
                install_state: InstallState::Available,
            }
        })
        .collect())
}

/// Parses a raw **AUR RPC v5** `/rpc/v5/search/...` JSON payload into normalized [`SourcePackage`] entries.
pub fn parse_aur_rpc_v5_json(json_body: &str) -> StoreResult<Vec<SourcePackage>> {
    let mut parsed: AurRpcResponse =
        serde_json::from_str(json_body).map_err(|err| StoreError::Parse {
            source_name: "AUR RPC v5",
            message: err.to_string(),
        })?;

    // Surface highest-popularity AUR packages first so noise is filtered cleanly.
    parsed.results.sort_by(|a, b| {
        b.popularity
            .partial_cmp(&a.popularity)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    Ok(parsed
        .results
        .into_iter()
        .filter(|r| !r.name.trim().is_empty())
        .take(MAX_ONLINE_RESULTS)
        .map(|rec| {
            let summary = rec.description.unwrap_or_default();
            let category = AppCategory::infer(&[], &rec.name, &summary);
            let developer = rec
                .maintainer
                .filter(|m| !m.trim().is_empty())
                .unwrap_or_else(|| "Comunidade AUR".to_owned());
            let version = if rec.version.trim().is_empty() {
                "aur-git".to_owned()
            } else {
                rec.version
            };

            SourcePackage {
                canonical_key: canonical_app_key(&rec.name, &rec.name),
                package_id: rec.name.clone(),
                source: PackageSource::Aur,
                name: rec.name,
                summary,
                category,
                version,
                installed_version: None,
                developer,
                verified: false,
                featured: false,
                install_state: InstallState::Available,
            }
        })
        .collect())
}

/// Safe RFC 3986 percent-encoder for URL path segments without extra crate dependencies.
pub fn percent_encode_path_segment(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for &byte in input.as_bytes() {
        let is_unreserved =
            byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~');
        if is_unreserved {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// Async HTTP client querying live Flathub API v2 & AUR RPC v5 with pure-Rust `rustls-tls`.
#[derive(Clone)]
pub struct OnlineCatalogClient {
    http: Client,
    online_enabled: bool,
}

impl OnlineCatalogClient {
    /// Creates an online client configured with `rustls-tls`, gzip, and a safe 6-second timeout.
    pub fn new() -> Self {
        let http = Client::builder()
            .user_agent("LottusStore/0.1 (LottusOS Obsidian Lotus)")
            .timeout(HTTP_TIMEOUT)
            .connect_timeout(Duration::from_secs(4))
            .build()
            .unwrap_or_else(|_| Client::new());

        Self {
            http,
            online_enabled: true,
        }
    }

    /// Creates a strictly offline client (for deterministic unit tests and offline mode).
    pub fn offline() -> Self {
        Self {
            http: Client::new(),
            online_enabled: false,
        }
    }

    /// Queries Flathub API v2 search endpoint asynchronously.
    pub async fn search_flathub(&self, query: &str) -> StoreResult<Vec<SourcePackage>> {
        if !self.online_enabled {
            return Err(StoreError::Network {
                source_name: "Flathub",
                message: "offline mode enabled".to_owned(),
            });
        }
        let trimmed = query.trim();
        if trimmed.len() < 2 {
            return Ok(Vec::new());
        }

        let payload = FlathubSearchRequest {
            query: trimmed,
            filters: Vec::new(),
        };

        let resp = self
            .http
            .post(FLATHUB_SEARCH_URL)
            .json(&payload)
            .send()
            .await
            .map_err(|err| StoreError::Network {
                source_name: "Flathub",
                message: err.to_string(),
            })?;

        if !resp.status().is_success() {
            return Err(StoreError::Network {
                source_name: "Flathub",
                message: format!("HTTP {}", resp.status()),
            });
        }

        let body = resp.text().await.map_err(|err| StoreError::Network {
            source_name: "Flathub",
            message: err.to_string(),
        })?;

        parse_flathub_search_json(&body)
    }

    /// Queries the official Arch User Repository RPC v5 search endpoint asynchronously.
    pub async fn search_aur(&self, query: &str) -> StoreResult<Vec<SourcePackage>> {
        if !self.online_enabled {
            return Err(StoreError::Network {
                source_name: "AUR RPC v5",
                message: "offline mode enabled".to_owned(),
            });
        }
        let trimmed = query.trim();
        if trimmed.len() < 2 {
            return Ok(Vec::new());
        }

        let encoded = percent_encode_path_segment(trimmed);
        let url = format!("{AUR_RPC_V5_SEARCH_PREFIX}{encoded}?by=name-desc");

        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|err| StoreError::Network {
                source_name: "AUR RPC v5",
                message: err.to_string(),
            })?;

        if !resp.status().is_success() {
            return Err(StoreError::Network {
                source_name: "AUR RPC v5",
                message: format!("HTTP {}", resp.status()),
            });
        }

        let body = resp.text().await.map_err(|err| StoreError::Network {
            source_name: "AUR RPC v5",
            message: err.to_string(),
        })?;

        parse_aur_rpc_v5_json(&body)
    }
}

impl Default for OnlineCatalogClient {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flathub_v2_json_fixture_parses_verified_apps_and_categories() {
        let fixture = r#"{
            "hits": [
                {
                    "app_id": "com.obsproject.Studio",
                    "name": "OBS Studio",
                    "summary": "Live streaming and video recording software",
                    "main_categories": ["AudioVideo"],
                    "categories": ["Recorder", "Video"],
                    "developer_name": "OBS Project",
                    "verification_verified": true
                },
                {
                    "app_id": "org.blender.Blender",
                    "name": "Blender",
                    "summary": "Free and open source 3D creation suite",
                    "main_categories": ["Graphics"],
                    "developer_name": "Blender Foundation",
                    "verification_verified": true
                }
            ],
            "estimatedTotalHits": 2
        }"#;

        let parsed = parse_flathub_search_json(fixture).expect("Flathub JSON must parse");
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].package_id, "com.obsproject.Studio");
        assert_eq!(parsed[0].canonical_key, "obs-studio");
        assert_eq!(parsed[0].source, PackageSource::Flatpak);
        assert!(parsed[0].verified);
        assert_eq!(parsed[1].category, AppCategory::Creativity);
    }

    #[test]
    fn aur_rpc_v5_json_fixture_parses_and_orders_by_popularity() {
        let fixture = r#"{
            "version": 5,
            "type": "search",
            "resultcount": 2,
            "results": [
                {
                    "ID": 1001,
                    "Name": "obs-studio-git",
                    "Version": "31.0.2.r12-1",
                    "Description": "OBS Studio bleeding edge build",
                    "Maintainer": "archuser",
                    "Popularity": 2.4
                },
                {
                    "ID": 1002,
                    "Name": "heroic-games-launcher-bin",
                    "Version": "2.16.1-1",
                    "Description": "Native GOG, Epic, and Amazon Games Launcher",
                    "Maintainer": "heroic_maint",
                    "Popularity": 19.8
                }
            ]
        }"#;

        let parsed = parse_aur_rpc_v5_json(fixture).expect("AUR RPC v5 JSON must parse");
        assert_eq!(parsed.len(), 2);
        // Sorted by highest popularity first.
        assert_eq!(parsed[0].package_id, "heroic-games-launcher-bin");
        assert_eq!(parsed[0].canonical_key, "heroic-games-launcher");
        assert_eq!(parsed[0].category, AppCategory::Gaming);
        assert_eq!(parsed[0].source, PackageSource::Aur);
        assert_eq!(parsed[1].canonical_key, "obs-studio");
    }

    #[test]
    fn percent_encoding_escapes_spaces_and_special_chars() {
        assert_eq!(percent_encode_path_segment("obs studio"), "obs%20studio");
        assert_eq!(percent_encode_path_segment("c++"), "c%2B%2B");
    }
}

//! Live online clients for **Flathub API v2** (collections, categories, paginated search,
//! full `AppStream` metadata & summary sizes/permissions) and **AUR RPC v5** (`search` & `info`)
//! using pure-Rust `reqwest` + `rustls-tls` (`#![forbid(unsafe_code)]`).
//!
//! Pure JSON parsers are exposed publicly so unit tests validate real-world API fixtures
//! 100% deterministically without network access.

use std::fmt::Write as _;
use std::time::Duration;

use lottus_core::PackageSource;
use reqwest::Client;
use serde::{Deserialize, Serialize};

use crate::appstream::sanitize_appstream_html;
use crate::dedup::canonical_app_key;
use crate::error::{StoreError, StoreResult};
use crate::model::{AppCategory, InstallState, SourcePackage};

/// Official Flathub API v2 search endpoint.
pub const FLATHUB_SEARCH_URL: &str = "https://flathub.org/api/v2/search";

/// Official Flathub API v2 base prefix.
pub const FLATHUB_API_V2_BASE: &str = "https://flathub.org/api/v2";

/// Official Arch User Repository RPC v5 search prefix.
pub const AUR_RPC_V5_SEARCH_PREFIX: &str = "https://aur.archlinux.org/rpc/v5/search/";

/// Official Arch User Repository RPC v5 package info endpoint.
pub const AUR_RPC_V5_INFO_URL: &str = "https://aur.archlinux.org/rpc/v5/info";

const HTTP_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_ONLINE_RESULTS: usize = 24;

#[derive(Debug, Serialize)]
struct FlathubSearchRequest<'a> {
    query: &'a str,
    hits_per_page: u32,
    page: u32,
    filters: Vec<serde_json::Value>,
}

/// Normalized hit returned by Flathub API v2 collections, categories, and paginated search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlathubCatalogHit {
    /// Flathub application ID (e.g. `com.obsproject.Studio`).
    pub app_id: String,
    /// Human-readable application name.
    pub name: String,
    /// Short one-line summary.
    pub summary: String,
    /// Official 128x128 Flathub icon URL, if present.
    pub icon_url: Option<String>,
    /// Developer / vendor name.
    pub developer_name: String,
    /// SPDX project license, if present.
    pub project_license: Option<String>,
    /// Flathub main categories (normalized to a vector whether Flathub sends a string or array).
    pub main_categories: Vec<String>,
    /// Sub-categories / tags.
    pub sub_categories: Vec<String>,
    /// Monthly installs count (used for popularity sorting and detail display).
    pub installs_last_month: u64,
    /// Whether verified on Flathub.
    pub verified: bool,
}

/// Paginated Flathub API v2 catalog / search response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlathubCatalogPage {
    /// Total matching applications across Flathub.
    pub total_hits: u64,
    /// Total available pages.
    pub total_pages: u32,
    /// 1-indexed current page.
    pub page: u32,
    /// Normalized hits on this page.
    pub hits: Vec<FlathubCatalogHit>,
}

/// Detailed Flathub application metadata combining `/api/v2/appstream/{id}` and `/api/v2/summary/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlathubAppDetail {
    /// Flathub application ID.
    pub app_id: String,
    /// Display name.
    pub name: String,
    /// Short summary.
    pub summary: String,
    /// Clean HTML-sanitized full description.
    pub description: String,
    /// Developer name.
    pub developer: String,
    /// Latest release version string, if advertised.
    pub version: Option<String>,
    /// SPDX project license, if advertised.
    pub license: Option<String>,
    /// Official icon URL.
    pub icon_url: Option<String>,
    /// Estimated download size in bytes (from `/summary`).
    pub download_size_bytes: Option<u64>,
    /// Estimated installed size in bytes (from `/summary`).
    pub installed_size_bytes: Option<u64>,
    /// Human-readable Portuguese-BR Flatpak sandbox permission summary.
    pub permissions_summary: Option<String>,
    /// Best-resolution screenshot URLs (capped at 6).
    pub screenshots: Vec<String>,
}

/// Rich AUR RPC v5 package record (including vote count, popularity, and upstream URL).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AurPackageInfo {
    /// AUR package name.
    pub name: String,
    /// Package version string.
    pub version: String,
    /// Package description.
    pub description: String,
    /// Maintainer name (or `"Órfão / Comunidade AUR"`).
    pub maintainer: String,
    /// Upstream homepage URL, if available.
    pub url: Option<String>,
    /// License list joined as a single string, if available.
    pub license: Option<String>,
    /// AUR community vote count.
    pub num_votes: u32,
    /// AUR popularity score.
    pub popularity: f64,
}

#[derive(Debug, Deserialize)]
struct RawFlathubPage {
    #[serde(default)]
    hits: Vec<RawFlathubHit>,
    #[serde(default, alias = "estimatedTotalHits", alias = "totalHits")]
    total_hits: u64,
    #[serde(default, alias = "totalPages")]
    total_pages: u32,
    #[serde(default)]
    page: u32,
}

#[derive(Debug, Deserialize)]
struct RawFlathubHit {
    #[serde(default)]
    app_id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    icon: Option<String>,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    main_categories: Option<serde_json::Value>,
    #[serde(default)]
    sub_categories: Vec<String>,
    #[serde(default)]
    developer_name: String,
    #[serde(default)]
    project_license: Option<String>,
    #[serde(default)]
    installs_last_month: u64,
    #[serde(default)]
    verification_verified: bool,
}

#[derive(Debug, Deserialize)]
struct RawFlathubAppstream {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    developer_name: Option<String>,
    #[serde(default)]
    project_license: Option<String>,
    #[serde(default)]
    icon: Option<String>,
    #[serde(default)]
    releases: Vec<RawFlathubRelease>,
    #[serde(default)]
    screenshots: Vec<RawFlathubScreenshot>,
}

#[derive(Debug, Deserialize)]
struct RawFlathubRelease {
    #[serde(default)]
    version: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawFlathubScreenshot {
    #[serde(default)]
    sizes: Vec<RawFlathubScreenshotSize>,
}

#[derive(Debug, Deserialize)]
struct RawFlathubScreenshotSize {
    #[serde(default)]
    width: Option<String>,
    #[serde(default)]
    src: String,
}

#[derive(Debug, Deserialize)]
struct RawFlathubSummary {
    #[serde(default)]
    download_size: Option<u64>,
    #[serde(default)]
    installed_size: Option<u64>,
    #[serde(default)]
    metadata: Option<RawFlathubSummaryMetadata>,
}

#[derive(Debug, Deserialize)]
struct RawFlathubSummaryMetadata {
    #[serde(default)]
    permissions: Option<RawFlathubPermissions>,
}

#[derive(Debug, Deserialize)]
struct RawFlathubPermissions {
    #[serde(default)]
    shared: Vec<String>,
    #[serde(default)]
    sockets: Vec<String>,
    #[serde(default)]
    devices: Vec<String>,
    #[serde(default)]
    filesystems: Vec<String>,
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
    #[serde(rename = "URL", default)]
    url: Option<String>,
    #[serde(rename = "License", default)]
    license: Vec<String>,
    #[serde(rename = "NumVotes", default)]
    num_votes: u32,
    #[serde(rename = "Popularity", default)]
    popularity: f64,
}

fn extract_main_categories(val: Option<serde_json::Value>) -> Vec<String> {
    match val {
        Some(serde_json::Value::String(s)) if !s.trim().is_empty() => vec![s],
        Some(serde_json::Value::Array(arr)) => arr
            .into_iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .filter(|s| !s.trim().is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

/// Parses a paginated **Flathub API v2** collection, category, or search JSON payload preserving
/// icons, monthly installs, licenses, and total hit counts.
pub fn parse_flathub_catalog_page_json(json_body: &str) -> StoreResult<FlathubCatalogPage> {
    let parsed: RawFlathubPage =
        serde_json::from_str(json_body).map_err(|err| StoreError::Parse {
            source_name: "Flathub v2",
            message: err.to_string(),
        })?;

    let hits: Vec<FlathubCatalogHit> = parsed
        .hits
        .into_iter()
        .filter(|h| !h.app_id.trim().is_empty())
        .map(|hit| {
            let name = if hit.name.trim().is_empty() {
                hit.app_id.clone()
            } else {
                hit.name
            };
            let developer_name = if hit.developer_name.trim().is_empty() {
                "Flathub".to_owned()
            } else {
                hit.developer_name
            };
            let mut main_categories = extract_main_categories(hit.main_categories);
            if main_categories.is_empty() {
                main_categories = hit.categories;
            }
            let icon_url = hit
                .icon
                .map(|s| s.trim().to_owned())
                .filter(|s| s.starts_with("https://"));

            FlathubCatalogHit {
                app_id: hit.app_id,
                name,
                summary: hit.summary.trim().to_owned(),
                icon_url,
                developer_name,
                project_license: hit
                    .project_license
                    .map(|s| s.trim().to_owned())
                    .filter(|s| !s.is_empty()),
                main_categories,
                sub_categories: hit.sub_categories,
                installs_last_month: hit.installs_last_month,
                verified: hit.verification_verified,
            }
        })
        .collect();

    let total_hits = if parsed.total_hits == 0 {
        hits.len() as u64
    } else {
        parsed.total_hits
    };
    let page = if parsed.page == 0 { 1 } else { parsed.page };
    let total_pages = if parsed.total_pages == 0 {
        1
    } else {
        parsed.total_pages
    };

    Ok(FlathubCatalogPage {
        total_hits,
        total_pages,
        page,
        hits,
    })
}

/// Parses a **Flathub API v2** `/api/v2/appstream/{id}` JSON payload (plus optional `/summary/{id}`
/// JSON) into a clean [`FlathubAppDetail`] with HTML-sanitized description and screenshots.
pub fn parse_flathub_detail_json(
    appstream_json: &str,
    summary_json: Option<&str>,
) -> StoreResult<FlathubAppDetail> {
    let raw: RawFlathubAppstream =
        serde_json::from_str(appstream_json).map_err(|err| StoreError::Parse {
            source_name: "Flathub appstream",
            message: err.to_string(),
        })?;

    let summary_parsed: Option<RawFlathubSummary> =
        summary_json.and_then(|s| serde_json::from_str(s).ok());

    let version = raw
        .releases
        .into_iter()
        .find_map(|r| r.version.filter(|v| !v.trim().is_empty()));

    let mut screenshots = Vec::new();
    for ss in raw.screenshots {
        // Prefer ~752px or 624px crisp preview PNG, falling back to first HTTPS size.
        let picked = ss
            .sizes
            .iter()
            .find(|sz| {
                sz.src.starts_with("https://")
                    && sz
                        .width
                        .as_deref()
                        .and_then(|w| w.parse::<u32>().ok())
                        .is_some_and(|w| (600..=1100).contains(&w))
            })
            .or_else(|| ss.sizes.iter().find(|sz| sz.src.starts_with("https://")));
        if let Some(sz) = picked {
            screenshots.push(sz.src.clone());
        }
        if screenshots.len() >= 6 {
            break;
        }
    }

    let permissions_summary = summary_parsed
        .as_ref()
        .and_then(|s| s.metadata.as_ref())
        .and_then(|m| m.permissions.as_ref())
        .map(format_flathub_permissions);

    let description = sanitize_appstream_html(&raw.description);
    let developer = raw
        .developer_name
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Flathub".to_owned());

    Ok(FlathubAppDetail {
        app_id: raw.id,
        name: raw.name,
        summary: raw.summary.trim().to_owned(),
        description,
        developer,
        version,
        license: raw
            .project_license
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty()),
        icon_url: raw
            .icon
            .map(|s| s.trim().to_owned())
            .filter(|s| s.starts_with("https://")),
        download_size_bytes: summary_parsed.as_ref().and_then(|s| s.download_size),
        installed_size_bytes: summary_parsed.as_ref().and_then(|s| s.installed_size),
        permissions_summary,
        screenshots,
    })
}

fn format_flathub_permissions(perms: &RawFlathubPermissions) -> String {
    let mut badges: Vec<&'static str> = Vec::new();
    if perms.shared.iter().any(|s| s == "network") {
        badges.push("Rede");
    }
    if perms.sockets.iter().any(|s| s == "wayland") {
        badges.push("Wayland");
    }
    if perms.sockets.iter().any(|s| s.contains("pulseaudio")) {
        badges.push("Áudio");
    }
    if perms.devices.iter().any(|d| d == "dri" || d == "all") {
        badges.push("GPU/Vulkan");
    }
    if perms.filesystems.iter().any(|f| f.starts_with("host")) {
        badges.push("Sistema de arquivos");
    } else if perms.filesystems.iter().any(|f| f.starts_with("home")) {
        badges.push("Pasta pessoal");
    }
    if badges.is_empty() {
        "Sandbox padrão Flatpak".to_owned()
    } else {
        badges.join(" • ")
    }
}

/// Maps one of our 9 Lottus Store category slugs to its official Flathub API v2 lowercase
/// category identifier.
pub fn lottus_category_to_flathub_slug(category_slug: &str) -> &'static str {
    match category_slug.trim().to_ascii_lowercase().as_str() {
        "games" | "emulation" => "game",
        "media" | "audio" => "audiovideo",
        "creative" => "graphics",
        "browsers" | "communication" => "network",
        "dev_ai" => "development",
        _ => "utility",
    }
}

/// Parses a raw **Flathub API v2** `/api/v2/search` JSON payload into normalized [`SourcePackage`] entries.
pub fn parse_flathub_search_json(json_body: &str) -> StoreResult<Vec<SourcePackage>> {
    let page = parse_flathub_catalog_page_json(json_body)?;
    Ok(page
        .hits
        .into_iter()
        .take(MAX_ONLINE_RESULTS)
        .map(|hit| {
            let mut raw_cats = hit.main_categories;
            raw_cats.extend(hit.sub_categories);
            let category = AppCategory::infer(&raw_cats, &hit.name, &hit.summary);

            SourcePackage {
                canonical_key: canonical_app_key(&hit.app_id, &hit.name),
                package_id: hit.app_id,
                source: PackageSource::Flatpak,
                name: hit.name,
                summary: hit.summary,
                category,
                version: "Flathub latest".to_owned(),
                installed_version: None,
                developer: hit.developer_name,
                verified: hit.verified,
                featured: false,
                install_state: InstallState::Available,
            }
        })
        .collect())
}

/// Parses a raw **AUR RPC v5** `/search` or `/info` JSON payload into rich [`AurPackageInfo`] entries
/// sorted by community popularity.
pub fn parse_aur_rpc_v5_rich_json(
    json_body: &str,
    limit: usize,
) -> StoreResult<Vec<AurPackageInfo>> {
    let mut parsed: AurRpcResponse =
        serde_json::from_str(json_body).map_err(|err| StoreError::Parse {
            source_name: "AUR RPC v5",
            message: err.to_string(),
        })?;

    parsed.results.sort_by(|a, b| {
        b.popularity
            .partial_cmp(&a.popularity)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    Ok(parsed
        .results
        .into_iter()
        .filter(|r| !r.name.trim().is_empty())
        .take(limit)
        .map(|rec| {
            let license = (!rec.license.is_empty()).then(|| rec.license.join(", "));
            AurPackageInfo {
                name: rec.name,
                version: if rec.version.trim().is_empty() {
                    "aur".to_owned()
                } else {
                    rec.version
                },
                description: rec.description.unwrap_or_default().trim().to_owned(),
                maintainer: rec
                    .maintainer
                    .filter(|m| !m.trim().is_empty())
                    .unwrap_or_else(|| "Comunidade AUR".to_owned()),
                url: rec.url.filter(|u| !u.trim().is_empty()),
                license,
                num_votes: rec.num_votes,
                popularity: rec.popularity,
            }
        })
        .collect())
}

/// Parses a raw **AUR RPC v5** `/rpc/v5/search/...` JSON payload into normalized [`SourcePackage`] entries.
pub fn parse_aur_rpc_v5_json(json_body: &str) -> StoreResult<Vec<SourcePackage>> {
    let rich = parse_aur_rpc_v5_rich_json(json_body, MAX_ONLINE_RESULTS)?;
    Ok(rich
        .into_iter()
        .map(|rec| {
            let category = AppCategory::infer(&[], &rec.name, &rec.description);
            SourcePackage {
                canonical_key: canonical_app_key(&rec.name, &rec.name),
                package_id: rec.name.clone(),
                source: PackageSource::Aur,
                name: rec.name,
                summary: rec.description,
                category,
                version: rec.version,
                installed_version: None,
                developer: rec.maintainer,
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
    /// Creates an online client configured with `rustls-tls`, gzip, and a safe 10-second timeout.
    pub fn new() -> Self {
        let http = Client::builder()
            .user_agent("LottusStore/1.0 (+https://github.com/cayotten-max/lottus-os)")
            .timeout(HTTP_TIMEOUT)
            .connect_timeout(Duration::from_secs(5))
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

    /// Returns a reference to the underlying `reqwest::Client`.
    pub fn http_client(&self) -> &Client {
        &self.http
    }

    /// Fetches a paginated Flathub API v2 collection (`"popular"`, `"trending"`, `"recently-updated"`).
    pub async fn fetch_flathub_collection(
        &self,
        collection: &str,
        page: u32,
        per_page: u32,
    ) -> StoreResult<FlathubCatalogPage> {
        if !self.online_enabled {
            return Err(StoreError::Network {
                source_name: "Flathub",
                message: "offline mode enabled".to_owned(),
            });
        }
        let kind = match collection {
            "trending" => "trending",
            "recently-updated" => "recently-updated",
            _ => "popular",
        };
        let safe_page = page.max(1);
        let safe_per_page = per_page.clamp(1, 48);
        let url = format!(
            "{FLATHUB_API_V2_BASE}/collection/{kind}?page={safe_page}&per_page={safe_per_page}"
        );
        let resp = self
            .http
            .get(&url)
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
        parse_flathub_catalog_page_json(&body)
    }

    /// Fetches a paginated Flathub API v2 category (`game`, `audiovideo`, `graphics`, `network`,
    /// `development`, `office`, `utility`, `system`, `education`, `science`).
    pub async fn fetch_flathub_category(
        &self,
        flathub_category: &str,
        page: u32,
        per_page: u32,
    ) -> StoreResult<FlathubCatalogPage> {
        if !self.online_enabled {
            return Err(StoreError::Network {
                source_name: "Flathub",
                message: "offline mode enabled".to_owned(),
            });
        }
        let safe_page = page.max(1);
        let safe_per_page = per_page.clamp(1, 48);
        let encoded = percent_encode_path_segment(&flathub_category.to_ascii_lowercase());
        let url = format!(
            "{FLATHUB_API_V2_BASE}/collection/category/{encoded}?page={safe_page}&per_page={safe_per_page}"
        );
        let resp = self
            .http
            .get(&url)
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
        parse_flathub_catalog_page_json(&body)
    }

    /// Runs a paginated Flathub API v2 search preserving icons, installs, and total hit count.
    pub async fn search_flathub_paginated(
        &self,
        query: &str,
        page: u32,
        per_page: u32,
    ) -> StoreResult<FlathubCatalogPage> {
        if !self.online_enabled {
            return Err(StoreError::Network {
                source_name: "Flathub",
                message: "offline mode enabled".to_owned(),
            });
        }
        let trimmed = query.trim();
        if trimmed.len() < 2 {
            return Ok(FlathubCatalogPage {
                total_hits: 0,
                total_pages: 1,
                page: 1,
                hits: Vec::new(),
            });
        }
        let payload = FlathubSearchRequest {
            query: trimmed,
            hits_per_page: per_page.clamp(1, 48),
            page: page.max(1),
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
        parse_flathub_catalog_page_json(&body)
    }

    /// Fetches complete Flathub detail (`/api/v2/appstream/{id}` + `/api/v2/summary/{id}`).
    pub async fn fetch_flathub_detail(&self, app_id: &str) -> StoreResult<FlathubAppDetail> {
        if !self.online_enabled {
            return Err(StoreError::Network {
                source_name: "Flathub",
                message: "offline mode enabled".to_owned(),
            });
        }
        let encoded = percent_encode_path_segment(app_id.trim());
        let appstream_url = format!("{FLATHUB_API_V2_BASE}/appstream/{encoded}");
        let summary_url = format!("{FLATHUB_API_V2_BASE}/summary/{encoded}");

        let (as_res, sum_res) = tokio::join!(
            self.http.get(&appstream_url).send(),
            self.http.get(&summary_url).send()
        );

        let as_resp = as_res.map_err(|err| StoreError::Network {
            source_name: "Flathub",
            message: err.to_string(),
        })?;
        if !as_resp.status().is_success() {
            return Err(StoreError::Network {
                source_name: "Flathub",
                message: format!("HTTP {}", as_resp.status()),
            });
        }
        let as_body = as_resp.text().await.map_err(|err| StoreError::Network {
            source_name: "Flathub",
            message: err.to_string(),
        })?;

        let sum_body = match sum_res {
            Ok(r) if r.status().is_success() => r.text().await.ok(),
            _ => None,
        };

        parse_flathub_detail_json(&as_body, sum_body.as_deref())
    }

    /// Queries Flathub API v2 search endpoint asynchronously (legacy `SourcePackage` adapter).
    pub async fn search_flathub(&self, query: &str) -> StoreResult<Vec<SourcePackage>> {
        let page = self.search_flathub_paginated(query, 1, 24).await?;
        Ok(page
            .hits
            .into_iter()
            .take(MAX_ONLINE_RESULTS)
            .map(|hit| {
                let mut raw_cats = hit.main_categories;
                raw_cats.extend(hit.sub_categories);
                let category = AppCategory::infer(&raw_cats, &hit.name, &hit.summary);
                SourcePackage {
                    canonical_key: canonical_app_key(&hit.app_id, &hit.name),
                    package_id: hit.app_id,
                    source: PackageSource::Flatpak,
                    name: hit.name,
                    summary: hit.summary,
                    category,
                    version: "Flathub latest".to_owned(),
                    installed_version: None,
                    developer: hit.developer_name,
                    verified: hit.verified,
                    featured: false,
                    install_state: InstallState::Available,
                }
            })
            .collect())
    }

    /// Queries the official AUR RPC v5 search endpoint asynchronously returning rich info.
    pub async fn search_aur_rich(
        &self,
        query: &str,
        limit: usize,
    ) -> StoreResult<Vec<AurPackageInfo>> {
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
        parse_aur_rpc_v5_rich_json(&body, limit)
    }

    /// Queries AUR RPC v5 `/info` for a single package name (read-only metadata).
    pub async fn fetch_aur_info(&self, pkg_name: &str) -> StoreResult<Option<AurPackageInfo>> {
        if !self.online_enabled {
            return Err(StoreError::Network {
                source_name: "AUR RPC v5",
                message: "offline mode enabled".to_owned(),
            });
        }
        let encoded = percent_encode_path_segment(pkg_name.trim());
        let url = format!("{AUR_RPC_V5_INFO_URL}?arg[]={encoded}");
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
        Ok(parse_aur_rpc_v5_rich_json(&body, 1)?.into_iter().next())
    }

    /// Queries the official Arch User Repository RPC v5 search endpoint asynchronously.
    pub async fn search_aur(&self, query: &str) -> StoreResult<Vec<SourcePackage>> {
        let rich = self.search_aur_rich(query, MAX_ONLINE_RESULTS).await?;
        Ok(rich
            .into_iter()
            .map(|rec| {
                let category = AppCategory::infer(&[], &rec.name, &rec.description);
                SourcePackage {
                    canonical_key: canonical_app_key(&rec.name, &rec.name),
                    package_id: rec.name.clone(),
                    source: PackageSource::Aur,
                    name: rec.name,
                    summary: rec.description,
                    category,
                    version: rec.version,
                    installed_version: None,
                    developer: rec.maintainer,
                    verified: false,
                    featured: false,
                    install_state: InstallState::Available,
                }
            })
            .collect())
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
    fn flathub_v2_json_fixture_parses_verified_apps_icons_and_categories() {
        let fixture = r#"{
            "hits": [
                {
                    "app_id": "com.obsproject.Studio",
                    "name": "OBS Studio",
                    "summary": "Live streaming and video recording software",
                    "icon": "https://dl.flathub.org/media/icons/128x128/com.obsproject.Studio.png",
                    "main_categories": "audiovideo",
                    "sub_categories": ["Recorder", "Video"],
                    "developer_name": "OBS Project",
                    "installs_last_month": 81226,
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
            "totalHits": 3443,
            "totalPages": 144,
            "page": 1
        }"#;

        let page = parse_flathub_catalog_page_json(fixture).expect("Flathub v2 page must parse");
        assert_eq!(page.total_hits, 3443);
        assert_eq!(page.total_pages, 144);
        assert_eq!(page.hits.len(), 2);
        assert_eq!(
            page.hits[0].icon_url.as_deref(),
            Some("https://dl.flathub.org/media/icons/128x128/com.obsproject.Studio.png")
        );
        assert_eq!(page.hits[0].installs_last_month, 81_226);

        let parsed = parse_flathub_search_json(fixture).expect("Flathub JSON must parse");
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].package_id, "com.obsproject.Studio");
        assert_eq!(parsed[0].canonical_key, "obs-studio");
        assert_eq!(parsed[0].source, PackageSource::Flatpak);
        assert!(parsed[0].verified);
        assert_eq!(parsed[1].category, AppCategory::Creativity);
    }

    #[test]
    fn flathub_detail_parser_sanitizes_html_and_extracts_screenshots_and_sizes() {
        let appstream = r#"{
            "id": "com.obsproject.Studio",
            "name": "OBS Studio",
            "summary": "Live stream and record videos",
            "description": "<p>Free &amp; open source.</p><ul><li>NVENC support</li></ul>",
            "developer_name": "OBS Project",
            "project_license": "GPL-2.0-or-later",
            "icon": "https://dl.flathub.org/media/icons/128x128/com.obsproject.Studio.png",
            "releases": [{"version": "31.0.2"}],
            "screenshots": [{
                "sizes": [
                    {"width": "752", "src": "https://dl.flathub.org/media/obs_752.png"},
                    {"width": "224", "src": "https://dl.flathub.org/media/obs_224.png"}
                ]
            }]
        }"#;
        let summary = r#"{
            "download_size": 226533798,
            "installed_size": 593452032,
            "metadata": {
                "permissions": {
                    "shared": ["network"],
                    "sockets": ["wayland", "pulseaudio"],
                    "devices": ["dri"],
                    "filesystems": ["home"]
                }
            }
        }"#;

        let detail = parse_flathub_detail_json(appstream, Some(summary)).expect("parse detail");
        assert_eq!(detail.version.as_deref(), Some("31.0.2"));
        assert_eq!(detail.license.as_deref(), Some("GPL-2.0-or-later"));
        assert_eq!(detail.download_size_bytes, Some(226_533_798));
        assert!(!detail.description.contains("<p>"));
        assert!(detail.description.contains("• NVENC support"));
        assert_eq!(
            detail.screenshots,
            vec!["https://dl.flathub.org/media/obs_752.png"]
        );
        let perms = detail.permissions_summary.expect("permissions summary");
        assert!(
            perms.contains("Rede") && perms.contains("Wayland") && perms.contains("GPU/Vulkan")
        );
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
                    "NumVotes": 42,
                    "Popularity": 2.4
                },
                {
                    "ID": 1002,
                    "Name": "heroic-games-launcher-bin",
                    "Version": "2.16.1-1",
                    "Description": "Native GOG, Epic, and Amazon Games Launcher",
                    "Maintainer": "heroic_maint",
                    "NumVotes": 510,
                    "Popularity": 19.8
                }
            ]
        }"#;

        let rich = parse_aur_rpc_v5_rich_json(fixture, 10).expect("AUR rich must parse");
        assert_eq!(rich.len(), 2);
        assert_eq!(rich[0].name, "heroic-games-launcher-bin");
        assert_eq!(rich[0].num_votes, 510);

        let parsed = parse_aur_rpc_v5_json(fixture).expect("AUR RPC v5 JSON must parse");
        assert_eq!(parsed.len(), 2);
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

//! Real **Open Desktop Ratings Service (ODRS)** client, parser, and bundled SQLite cache
//! (`#![forbid(unsafe_code)]`).
//!
//! Uses the same public ODRS backend as KDE Discover, GNOME Software, and Bazaar
//! (`https://odrs.gnome.org/1.0/reviews/api/ratings` and `/fetch`).
//!
//! Zero-fabrication rule: when an application has no ratings in ODRS or the user is offline
//! without cached data, lookups strictly return `None` so the UI displays *"Sem avaliações"*
//! rather than inventing fake stars.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::Client;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::error::{StoreError, StoreResult};

/// Public ODRS aggregate ratings endpoint (returns star histograms per `app_id`).
pub const ODRS_RATINGS_URL: &str = "https://odrs.gnome.org/1.0/reviews/api/ratings";

/// Public ODRS per-app recent reviews endpoint.
pub const ODRS_FETCH_URL: &str = "https://odrs.gnome.org/1.0/reviews/api/fetch";

/// Cache TTL for aggregate ratings snapshot (24 hours).
const RATINGS_TTL_SECS: u64 = 24 * 60 * 60;

/// Cache TTL for per-app review list (6 hours).
const REVIEWS_TTL_SECS: u64 = 6 * 60 * 60;

/// Aggregated ODRS rating summary for an application.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OdrsRatingSummary {
    /// Weighted star average in `1.0..=5.0` (rounded to 1 decimal place for UI display).
    pub stars: f64,
    /// Real number of user ratings recorded in ODRS.
    pub total: u32,
}

/// Individual read-only user review returned by ODRS `/fetch`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OdrsReview {
    /// Star score `1..=5`.
    pub stars: u8,
    /// Short review title.
    pub summary: String,
    /// Clean review text.
    pub description: String,
    /// Reviewer display name.
    pub user_display: String,
    /// Unix epoch seconds when the review was created.
    pub date_created: i64,
    /// Application version reviewed.
    pub version: String,
}

#[derive(Debug, Deserialize)]
struct RawOdrsHistogram {
    #[serde(default)]
    star1: u32,
    #[serde(default)]
    star2: u32,
    #[serde(default)]
    star3: u32,
    #[serde(default)]
    star4: u32,
    #[serde(default)]
    star5: u32,
    #[serde(default)]
    total: u32,
}

#[derive(Debug, Deserialize)]
struct RawOdrsReview {
    #[serde(default)]
    rating: f64,
    #[serde(default)]
    summary: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    user_display: Option<String>,
    #[serde(default)]
    date_created: Option<f64>,
    #[serde(default)]
    version: Option<String>,
}

#[derive(Debug, Serialize)]
struct OdrsFetchRequest<'a> {
    app_id: &'a str,
    distro: &'a str,
    locale: &'a str,
    user_hash: &'a str,
    version: &'a str,
    limit: usize,
    compat_ids: Vec<String>,
}

/// Computes the exact real average rating (`1.0..=5.0`) from ODRS star counts.
/// Returns `None` when there are zero valid star votes (never invents ratings).
pub fn compute_odrs_summary(
    star1: u32,
    star2: u32,
    star3: u32,
    star4: u32,
    star5: u32,
) -> Option<OdrsRatingSummary> {
    let valid_total = star1
        .saturating_add(star2)
        .saturating_add(star3)
        .saturating_add(star4)
        .saturating_add(star5);
    if valid_total == 0 {
        return None;
    }
    let weighted = f64::from(star1)
        + f64::from(star2) * 2.0
        + f64::from(star3) * 3.0
        + f64::from(star4) * 4.0
        + f64::from(star5) * 5.0;
    let avg = (weighted / f64::from(valid_total) * 10.0).round() / 10.0;
    Some(OdrsRatingSummary {
        stars: avg.clamp(1.0, 5.0),
        total: valid_total,
    })
}

/// Parses the raw JSON dictionary returned by ODRS `/1.0/reviews/api/ratings`.
pub fn parse_odrs_ratings_json(raw_json: &str) -> StoreResult<HashMap<String, OdrsRatingSummary>> {
    let raw_map: HashMap<String, RawOdrsHistogram> =
        serde_json::from_str(raw_json).map_err(|err| StoreError::Parse {
            source_name: "ODRS ratings",
            message: err.to_string(),
        })?;

    let mut out: HashMap<String, OdrsRatingSummary> = HashMap::with_capacity(raw_map.len());
    for (app_id, hist) in raw_map {
        if hist.total == 0 {
            continue;
        }
        let Some(summary) =
            compute_odrs_summary(hist.star1, hist.star2, hist.star3, hist.star4, hist.star5)
        else {
            continue;
        };
        let norm = app_id.trim().to_ascii_lowercase();
        let stripped = norm.strip_suffix(".desktop").unwrap_or(&norm).to_owned();
        out.entry(stripped)
            .and_modify(|existing| {
                if summary.total > existing.total {
                    *existing = summary;
                }
            })
            .or_insert(summary);
    }
    Ok(out)
}

/// Parses the raw JSON review array returned by ODRS `/1.0/reviews/api/fetch`.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn parse_odrs_reviews_json(raw_json: &str, limit: usize) -> StoreResult<Vec<OdrsReview>> {
    let raw: Vec<RawOdrsReview> =
        serde_json::from_str(raw_json).map_err(|err| StoreError::Parse {
            source_name: "ODRS reviews",
            message: err.to_string(),
        })?;

    let mut reviews = Vec::new();
    for item in raw {
        let summary = item.summary.unwrap_or_default().trim().to_owned();
        let description = item.description.unwrap_or_default().trim().to_owned();
        if summary.is_empty() && description.is_empty() {
            continue;
        }
        // ODRS ratings are 0..=100 (20 = 1 star, 100 = 5 stars).
        let raw_stars = (item.rating / 20.0).round();
        let stars = if raw_stars < 1.0 {
            1u8
        } else if raw_stars > 5.0 {
            5u8
        } else {
            raw_stars as u8
        };
        let user_display = item
            .user_display
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Usuário Linux".to_owned());
        let date_created = item.date_created.map_or(0, |v| v as i64);
        let version = item
            .version
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "—".to_owned());

        reviews.push(OdrsReview {
            stars,
            summary,
            description,
            user_display,
            date_created,
            version,
        });
        if reviews.len() >= limit {
            break;
        }
    }
    Ok(reviews)
}

/// Formats an ODRS rating cleanly in Portuguese-BR (`★ 4,6 · 497`) or returns `Sem avaliações`.
pub fn format_odrs_badge(summary: Option<OdrsRatingSummary>) -> String {
    match summary {
        Some(r) if r.total > 0 => {
            let formatted = format!("{:.1}", r.stars).replace('.', ",");
            format!("★ {formatted} · {}", r.total)
        }
        _ => "Sem avaliações".to_owned(),
    }
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Persistent SQLite cache for ODRS aggregate ratings and per-app recent reviews.
pub struct OdrsCacheDb {
    conn: Connection,
}

impl OdrsCacheDb {
    /// Opens or creates the ODRS SQLite cache at `db_path`.
    pub fn open(db_path: &Path) -> StoreResult<Self> {
        if let Some(parent) = db_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let conn = Connection::open(db_path)?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    /// Creates an in-memory ODRS cache database (for deterministic unit tests).
    pub fn open_in_memory() -> StoreResult<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> StoreResult<()> {
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS odrs_meta (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS odrs_ratings (
                    app_id TEXT PRIMARY KEY,
                    stars REAL NOT NULL,
                    total INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS odrs_reviews (
                    app_id TEXT PRIMARY KEY,
                    fetched_at INTEGER NOT NULL,
                    reviews_json TEXT NOT NULL
                );",
        )?;
        Ok(())
    }

    /// Returns `true` when the cached ratings snapshot is fresher than 24 hours.
    pub fn ratings_are_fresh(&self) -> bool {
        let fetched_at: Option<u64> = self
            .conn
            .query_row(
                "SELECT value FROM odrs_meta WHERE key = 'ratings_fetched_at'",
                [],
                |row| row.get::<_, String>(0),
            )
            .ok()
            .and_then(|s| s.parse::<u64>().ok());
        fetched_at.is_some_and(|ts| now_unix_secs().saturating_sub(ts) < RATINGS_TTL_SECS)
    }

    /// Replaces the cached ratings table inside a single SQLite transaction.
    pub fn save_ratings(&mut self, map: &HashMap<String, OdrsRatingSummary>) -> StoreResult<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM odrs_ratings", [])?;
        {
            let mut stmt =
                tx.prepare("INSERT INTO odrs_ratings (app_id, stars, total) VALUES (?1, ?2, ?3)")?;
            for (app_id, summary) in map {
                stmt.execute(params![app_id, summary.stars, i64::from(summary.total)])?;
            }
        }
        tx.execute(
            "INSERT OR REPLACE INTO odrs_meta (key, value) VALUES ('ratings_fetched_at', ?1)",
            params![now_unix_secs().to_string()],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Looks up a cached ODRS rating by `app_id` (case-insensitive, strips optional `.desktop`).
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn lookup_rating(&self, app_id: &str) -> Option<OdrsRatingSummary> {
        let norm = app_id.trim().to_ascii_lowercase();
        let key = norm.strip_suffix(".desktop").unwrap_or(&norm);
        self.conn
            .query_row(
                "SELECT stars, total FROM odrs_ratings WHERE app_id = ?1",
                params![key],
                |row| {
                    let stars: f64 = row.get(0)?;
                    let total: i64 = row.get(1)?;
                    Ok(OdrsRatingSummary {
                        stars,
                        total: total.max(0) as u32,
                    })
                },
            )
            .ok()
    }

    /// Loads cached reviews for `app_id` if present (and optionally checks 6h TTL).
    pub fn lookup_reviews(&self, app_id: &str, require_fresh: bool) -> Option<Vec<OdrsReview>> {
        let norm = app_id.trim().to_ascii_lowercase();
        let key = norm.strip_suffix(".desktop").unwrap_or(&norm);
        let row: (i64, String) = self
            .conn
            .query_row(
                "SELECT fetched_at, reviews_json FROM odrs_reviews WHERE app_id = ?1",
                params![key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok()?;
        let age = now_unix_secs().saturating_sub(u64::try_from(row.0).unwrap_or(0));
        if require_fresh && age >= REVIEWS_TTL_SECS {
            return None;
        }
        serde_json::from_str::<Vec<OdrsReview>>(&row.1).ok()
    }

    /// Stores per-app ODRS reviews in the local SQLite cache.
    pub fn save_reviews(&self, app_id: &str, reviews: &[OdrsReview]) -> StoreResult<()> {
        let norm = app_id.trim().to_ascii_lowercase();
        let key = norm.strip_suffix(".desktop").unwrap_or(&norm);
        let json =
            serde_json::to_string(reviews).map_err(|err| StoreError::Backend(err.to_string()))?;
        self.conn.execute(
            "INSERT OR REPLACE INTO odrs_reviews (app_id, fetched_at, reviews_json) VALUES (?1, ?2, ?3)",
            params![key, i64::try_from(now_unix_secs()).unwrap_or(0), json],
        )?;
        Ok(())
    }
}

/// Fetches the live ODRS ratings dictionary with strict timeout (never blocks UI).
pub async fn fetch_odrs_ratings_online(
    client: &Client,
) -> StoreResult<HashMap<String, OdrsRatingSummary>> {
    let resp = client
        .get(ODRS_RATINGS_URL)
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .map_err(|err| StoreError::Network {
            source_name: "ODRS",
            message: err.to_string(),
        })?;
    if !resp.status().is_success() {
        return Err(StoreError::Network {
            source_name: "ODRS",
            message: format!("HTTP {}", resp.status()),
        });
    }
    let body = resp.text().await.map_err(|err| StoreError::Network {
        source_name: "ODRS",
        message: err.to_string(),
    })?;
    parse_odrs_ratings_json(&body)
}

/// Fetches up to `limit` recent read-only reviews for `app_id` from ODRS `/fetch`.
pub async fn fetch_odrs_reviews_online(
    client: &Client,
    app_id: &str,
    version: &str,
    limit: usize,
) -> StoreResult<Vec<OdrsReview>> {
    let clean_id = app_id.trim().trim_end_matches(".desktop");
    let req_body = OdrsFetchRequest {
        app_id: clean_id,
        distro: "LottusOS",
        locale: "pt_BR",
        user_hash: "0000000000000000000000000000000000000000",
        version: if version.trim().is_empty() {
            "latest"
        } else {
            version
        },
        limit,
        compat_ids: vec![format!("{clean_id}.desktop")],
    };

    let resp = client
        .post(ODRS_FETCH_URL)
        .timeout(Duration::from_secs(8))
        .json(&req_body)
        .send()
        .await
        .map_err(|err| StoreError::Network {
            source_name: "ODRS",
            message: err.to_string(),
        })?;
    if !resp.status().is_success() {
        return Err(StoreError::Network {
            source_name: "ODRS",
            message: format!("HTTP {}", resp.status()),
        });
    }
    let body = resp.text().await.map_err(|err| StoreError::Network {
        source_name: "ODRS",
        message: err.to_string(),
    })?;
    parse_odrs_reviews_json(&body, limit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn odrs_ratings_parser_computes_real_average_and_returns_none_for_zero_votes() {
        let fixture = r#"{
            "com.obsproject.Studio.desktop": {
                "star0": 0, "star1": 10, "star2": 5, "star3": 15, "star4": 20, "star5": 150, "total": 200
            },
            "org.empty.App": {
                "star0": 0, "star1": 0, "star2": 0, "star3": 0, "star4": 0, "star5": 0, "total": 0
            }
        }"#;
        let map = parse_odrs_ratings_json(fixture).expect("parse ODRS ratings");
        let obs = map
            .get("com.obsproject.studio")
            .expect("OBS found without .desktop");
        assert_eq!(obs.total, 200);
        // (10 + 10 + 45 + 80 + 750) / 200 = 895 / 200 = 4.475 -> 4.5
        assert!((obs.stars - 4.5).abs() < 0.01);
        assert!(!map.contains_key("org.empty.app"));
        assert_eq!(format_odrs_badge(Some(*obs)), "★ 4,5 · 200");
        assert_eq!(format_odrs_badge(None), "Sem avaliações");
    }

    #[test]
    fn odrs_reviews_parser_and_sqlite_cache_roundtrip_work_offline() {
        let raw = r#"[
            {
                "rating": 100,
                "summary": "Excelente app para streaming!",
                "description": "Funciona liso em Wayland com NVENC.",
                "user_display": "Lottus User",
                "date_created": 1793841397.0,
                "version": "31.0.2"
            },
            {
                "rating": 60,
                "summary": "",
                "description": "",
                "user_display": "Ignored Empty"
            }
        ]"#;
        let revs = parse_odrs_reviews_json(raw, 5).expect("parse reviews");
        assert_eq!(revs.len(), 1);
        assert_eq!(revs[0].stars, 5);
        assert_eq!(revs[0].summary, "Excelente app para streaming!");

        let mut db = OdrsCacheDb::open_in_memory().expect("in-memory sqlite");
        let mut ratings = HashMap::new();
        ratings.insert(
            "com.obsproject.studio".to_owned(),
            OdrsRatingSummary {
                stars: 4.5,
                total: 200,
            },
        );
        db.save_ratings(&ratings).expect("save ratings");
        assert!(db.ratings_are_fresh());
        let found = db
            .lookup_rating("com.obsproject.Studio.desktop")
            .expect("lookup rating");
        assert_eq!(found.total, 200);

        db.save_reviews("com.obsproject.Studio", &revs)
            .expect("save reviews");
        let cached_revs = db
            .lookup_reviews("com.obsproject.Studio.desktop", true)
            .expect("lookup reviews");
        assert_eq!(cached_revs.len(), 1);
        assert_eq!(cached_revs[0].version, "31.0.2");
    }
}

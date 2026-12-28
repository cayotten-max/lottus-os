//! Local bundled SQLite index (`rusqlite` `bundled`) running exclusively off the UI thread.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use lottus_core::{LottusPaths, PackageSource};
use rusqlite::{Connection, params};

use crate::catalog::curated_seed_packages;
use crate::error::{StoreError, StoreResult};
use crate::model::{AppCategory, InstallState, SourcePackage};

/// Thread-safe handle to the bundled SQLite catalog, installed state, and search history.
#[derive(Clone)]
pub struct StoreDatabase {
    conn: Arc<Mutex<Connection>>,
}

impl StoreDatabase {
    /// Opens the persistent `LottusStore` SQLite database inside `LottusPaths::data_dir`,
    /// falling back safely to `:memory:` if OS data paths cannot be created.
    pub fn open_default() -> StoreResult<Self> {
        if let Ok(paths) = LottusPaths::detect() {
            let db_path = paths.data_dir.join("lottus-store.db");
            if let Some(parent) = db_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Ok(db) = Self::open_file(&db_path) {
                return Ok(db);
            }
        }
        Self::open_in_memory()
    }

    /// Opens or creates a persistent SQLite database at `path` and seeds initial curated apps.
    pub fn open_file(path: &Path) -> StoreResult<Self> {
        let conn = Connection::open(path)?;
        Self::initialize(conn)
    }

    /// Opens an isolated in-memory SQLite database (`:memory:`) for deterministic unit tests.
    pub fn open_in_memory() -> StoreResult<Self> {
        let conn = Connection::open_in_memory()?;
        Self::initialize(conn)
    }

    fn initialize(conn: Connection) -> StoreResult<Self> {
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;

            CREATE TABLE IF NOT EXISTS packages (
                package_id TEXT NOT NULL,
                source TEXT NOT NULL,
                canonical_key TEXT NOT NULL,
                name TEXT NOT NULL,
                summary TEXT NOT NULL,
                category TEXT NOT NULL,
                version TEXT NOT NULL,
                installed_version TEXT,
                developer TEXT NOT NULL,
                verified INTEGER NOT NULL DEFAULT 0,
                featured INTEGER NOT NULL DEFAULT 0,
                installed INTEGER NOT NULL DEFAULT 0,
                update_available INTEGER NOT NULL DEFAULT 0,
                updated_at INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (package_id, source)
            );

            CREATE INDEX IF NOT EXISTS idx_packages_canonical ON packages(canonical_key);
            CREATE INDEX IF NOT EXISTS idx_packages_name ON packages(name);

            CREATE TABLE IF NOT EXISTS search_history (
                query TEXT PRIMARY KEY,
                searched_at INTEGER NOT NULL
            );
            ",
        )?;

        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.seed_curated_sync()?;
        Ok(db)
    }

    fn seed_curated_sync(&self) -> StoreResult<()> {
        let now = unix_now_secs();
        let guard = self
            .conn
            .lock()
            .map_err(|_| StoreError::Worker("SQLite lock poisoned".to_owned()))?;

        let mut stmt = guard.prepare(
            "INSERT OR IGNORE INTO packages (
                package_id, source, canonical_key, name, summary, category, version,
                installed_version, developer, verified, featured, installed, update_available, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        )?;

        for pkg in curated_seed_packages() {
            stmt.execute(params![
                pkg.package_id,
                pkg.source.storage_key(),
                pkg.canonical_key,
                pkg.name,
                pkg.summary,
                pkg.category.storage_key(),
                pkg.version,
                pkg.installed_version,
                pkg.developer,
                i64::from(pkg.verified),
                i64::from(pkg.featured),
                i64::from(pkg.is_installed()),
                i64::from(pkg.has_update()),
                now,
            ])?;
        }
        Ok(())
    }

    /// Upserts online search results into the SQLite cache without clobbering local install state.
    pub fn upsert_remote_packages_sync(&self, packages: &[SourcePackage]) -> StoreResult<()> {
        let now = unix_now_secs();
        let guard = self
            .conn
            .lock()
            .map_err(|_| StoreError::Worker("SQLite lock poisoned".to_owned()))?;

        let mut stmt = guard.prepare(
            "INSERT INTO packages (
                package_id, source, canonical_key, name, summary, category, version,
                installed_version, developer, verified, featured, installed, update_available, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
            ON CONFLICT(package_id, source) DO UPDATE SET
                canonical_key = excluded.canonical_key,
                name = CASE WHEN length(excluded.name) > 0 THEN excluded.name ELSE packages.name END,
                summary = CASE WHEN length(excluded.summary) > length(packages.summary) THEN excluded.summary ELSE packages.summary END,
                version = CASE WHEN excluded.version != 'Flathub latest' THEN excluded.version ELSE packages.version END,
                developer = CASE WHEN length(excluded.developer) > 0 THEN excluded.developer ELSE packages.developer END,
                verified = MAX(packages.verified, excluded.verified),
                updated_at = excluded.updated_at",
        )?;

        for pkg in packages {
            stmt.execute(params![
                pkg.package_id,
                pkg.source.storage_key(),
                pkg.canonical_key,
                pkg.name,
                pkg.summary,
                pkg.category.storage_key(),
                pkg.version,
                pkg.installed_version,
                pkg.developer,
                i64::from(pkg.verified),
                i64::from(pkg.featured),
                i64::from(pkg.is_installed()),
                i64::from(pkg.has_update()),
                now,
            ])?;
        }
        Ok(())
    }

    /// Loads every cached/curated package row synchronously.
    pub fn load_all_packages_sync(&self) -> StoreResult<Vec<SourcePackage>> {
        let guard = self
            .conn
            .lock()
            .map_err(|_| StoreError::Worker("SQLite lock poisoned".to_owned()))?;
        let mut stmt = guard.prepare(
            "SELECT package_id, source, canonical_key, name, summary, category, version,
                    installed_version, developer, verified, featured, installed, update_available
             FROM packages",
        )?;
        let rows = stmt.query_map([], map_package_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Searches local SQLite cache by name, id, canonical key, or summary synchronously.
    pub fn search_local_sync(&self, query: &str) -> StoreResult<Vec<SourcePackage>> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return self.load_all_packages_sync();
        }
        let pattern = format!("%{}%", trimmed.to_ascii_lowercase());
        let guard = self
            .conn
            .lock()
            .map_err(|_| StoreError::Worker("SQLite lock poisoned".to_owned()))?;
        let mut stmt = guard.prepare(
            "SELECT package_id, source, canonical_key, name, summary, category, version,
                    installed_version, developer, verified, featured, installed, update_available
             FROM packages
             WHERE lower(name) LIKE ?1
                OR lower(package_id) LIKE ?1
                OR lower(canonical_key) LIKE ?1
                OR lower(summary) LIKE ?1",
        )?;
        let rows = stmt.query_map(params![pattern], map_package_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Updates local installed/update status for `(package_id, source)` inside SQLite.
    pub fn set_installed_state_sync(
        &self,
        package_id: &str,
        source: PackageSource,
        installed: bool,
        version: Option<&str>,
    ) -> StoreResult<()> {
        let now = unix_now_secs();
        let guard = self
            .conn
            .lock()
            .map_err(|_| StoreError::Worker("SQLite lock poisoned".to_owned()))?;

        let installed_version = if installed { version } else { None };
        guard.execute(
            "UPDATE packages
             SET installed = ?1,
                 installed_version = ?2,
                 update_available = 0,
                 updated_at = ?3
             WHERE package_id = ?4 AND source = ?5",
            params![
                i64::from(installed),
                installed_version,
                now,
                package_id,
                source.storage_key(),
            ],
        )?;
        Ok(())
    }

    /// Records a user search term in SQLite history.
    pub fn record_search_sync(&self, query: &str) -> StoreResult<()> {
        let trimmed = query.trim();
        if trimmed.len() < 2 {
            return Ok(());
        }
        let now = unix_now_secs();
        let guard = self
            .conn
            .lock()
            .map_err(|_| StoreError::Worker("SQLite lock poisoned".to_owned()))?;
        guard.execute(
            "INSERT INTO search_history (query, searched_at) VALUES (?1, ?2)
             ON CONFLICT(query) DO UPDATE SET searched_at = excluded.searched_at",
            params![trimmed, now],
        )?;
        Ok(())
    }

    /// Fetches the most recent search queries stored in SQLite.
    pub fn recent_searches_sync(&self, limit: usize) -> StoreResult<Vec<String>> {
        let guard = self
            .conn
            .lock()
            .map_err(|_| StoreError::Worker("SQLite lock poisoned".to_owned()))?;
        let mut stmt =
            guard.prepare("SELECT query FROM search_history ORDER BY searched_at DESC LIMIT ?1")?;
        let cap = i64::try_from(limit.max(1)).unwrap_or(10);
        let rows = stmt.query_map(params![cap], |row| row.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Async off-thread wrapper for [`Self::load_all_packages_sync`].
    pub async fn load_all_packages_async(&self) -> StoreResult<Vec<SourcePackage>> {
        let db = self.clone();
        tokio::task::spawn_blocking(move || db.load_all_packages_sync())
            .await
            .map_err(|err| StoreError::Worker(err.to_string()))?
    }

    /// Async off-thread wrapper for [`Self::search_local_sync`].
    pub async fn search_local_async(&self, query: String) -> StoreResult<Vec<SourcePackage>> {
        let db = self.clone();
        tokio::task::spawn_blocking(move || db.search_local_sync(&query))
            .await
            .map_err(|err| StoreError::Worker(err.to_string()))?
    }

    /// Async off-thread wrapper for [`Self::upsert_remote_packages_sync`].
    pub async fn upsert_remote_packages_async(
        &self,
        packages: Vec<SourcePackage>,
    ) -> StoreResult<()> {
        let db = self.clone();
        tokio::task::spawn_blocking(move || db.upsert_remote_packages_sync(&packages))
            .await
            .map_err(|err| StoreError::Worker(err.to_string()))?
    }

    /// Async off-thread wrapper for [`Self::record_search_sync`].
    pub async fn record_search_async(&self, query: String) -> StoreResult<()> {
        let db = self.clone();
        tokio::task::spawn_blocking(move || db.record_search_sync(&query))
            .await
            .map_err(|err| StoreError::Worker(err.to_string()))?
    }

    /// Async off-thread wrapper for [`Self::recent_searches_sync`].
    pub async fn recent_searches_async(&self, limit: usize) -> StoreResult<Vec<String>> {
        let db = self.clone();
        tokio::task::spawn_blocking(move || db.recent_searches_sync(limit))
            .await
            .map_err(|err| StoreError::Worker(err.to_string()))?
    }
}

fn map_package_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SourcePackage> {
    let source_key: String = row.get(1)?;
    let category_key: String = row.get(5)?;
    let source =
        PackageSource::from_storage_key(&source_key).unwrap_or(PackageSource::PacmanOfficial);

    Ok(SourcePackage {
        package_id: row.get(0)?,
        source,
        canonical_key: row.get(2)?,
        name: row.get(3)?,
        summary: row.get(4)?,
        category: AppCategory::from_storage_key(&category_key),
        version: row.get(6)?,
        installed_version: row.get(7)?,
        developer: row.get(8)?,
        verified: row.get::<_, i64>(9)? != 0,
        featured: row.get::<_, i64>(10)? != 0,
        install_state: InstallState::from_flags(
            row.get::<_, i64>(11)? != 0,
            row.get::<_, i64>(12)? != 0,
        ),
    })
}

fn unix_now_secs() -> i64 {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    i64::try_from(secs).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn in_memory_sqlite_seeds_searches_updates_state_and_tracks_history() {
        let db = StoreDatabase::open_in_memory().expect("in-memory sqlite must open");
        let all = db.load_all_packages_async().await.expect("load all");
        assert!(all.len() >= 15);

        let hits = db
            .search_local_async("obs".to_owned())
            .await
            .expect("search obs");
        assert!(hits.len() >= 2);

        // Install Blender and verify state persists in SQLite.
        db.set_installed_state_sync(
            "blender",
            PackageSource::PacmanOfficial,
            true,
            Some("4.3.2-2"),
        )
        .expect("mark blender installed");
        let blender_rows = db
            .search_local_async("blender".to_owned())
            .await
            .expect("search blender");
        assert!(
            blender_rows
                .iter()
                .any(|p| p.package_id == "blender" && p.is_installed())
        );

        // Search history records and orders recent queries.
        db.record_search_async("firefox".to_owned())
            .await
            .expect("record search");
        let history = db.recent_searches_async(5).await.expect("recent searches");
        assert_eq!(history.first().map(String::as_str), Some("firefox"));
    }
}

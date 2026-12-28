//! Bundled SQLite library persistence (`rusqlite` `bundled`) running off the UI thread.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use lottus_core::LottusPaths;
use rusqlite::{Connection, OptionalExtension, params};

use crate::error::{GamesError, GamesResult};
use crate::model::{GameEntry, GamePlatform, GameProfile};
use crate::seed::demo_showcase_games;
use crate::steamgriddb::CachedGameArtwork;

const SETTING_SGDB_API_KEY: &str = "steamgriddb_api_key";

const FALLBACK_ACCENTS: &[[u8; 3]] = &[
    [0x9D, 0x4E, 0xDD],
    [0xC7, 0x7D, 0xFF],
    [0x6E, 0x8E, 0xFB],
    [0x5A, 0xD8, 0xA6],
    [0xE0, 0x5A, 0x7A],
    [0xD4, 0xA8, 0x4F],
];

/// Thread-safe handle to the unified SQLite game library and per-game profile store.
#[derive(Clone)]
pub struct GamesDatabase {
    conn: Arc<Mutex<Connection>>,
}

impl GamesDatabase {
    /// Opens the persistent database in `LottusPaths::data_dir/lottus-games.db`
    /// (falling back cleanly to `:memory:`), seeding demo entries only if empty.
    pub fn open_default() -> GamesResult<Self> {
        if let Ok(paths) = LottusPaths::detect() {
            let db_path = paths.data_dir.join("lottus-games.db");
            if let Some(parent) = db_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Ok(db) = Self::open_file(&db_path, true) {
                return Ok(db);
            }
        }
        Self::open_in_memory(true)
    }

    /// Opens or creates a persistent SQLite library file at `path`.
    pub fn open_file(path: &Path, seed_if_empty: bool) -> GamesResult<Self> {
        let conn = Connection::open(path)?;
        Self::initialize(conn, seed_if_empty)
    }

    /// Opens an isolated `:memory:` SQLite library for deterministic offline unit tests.
    pub fn open_in_memory(seed_if_empty: bool) -> GamesResult<Self> {
        let conn = Connection::open_in_memory()?;
        Self::initialize(conn, seed_if_empty)
    }

    fn initialize(conn: Connection, seed_if_empty: bool) -> GamesResult<Self> {
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;

            CREATE TABLE IF NOT EXISTS games (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                platform TEXT NOT NULL,
                executable_path TEXT NOT NULL,
                wine_prefix TEXT,
                steam_app_id INTEGER,
                favorite INTEGER NOT NULL DEFAULT 0,
                tags_json TEXT NOT NULL DEFAULT '[]',
                playtime_minutes INTEGER NOT NULL DEFAULT 0,
                last_played_epoch INTEGER,
                cover_path TEXT,
                hero_path TEXT,
                logo_path TEXT,
                accent_r INTEGER NOT NULL DEFAULT 157,
                accent_g INTEGER NOT NULL DEFAULT 78,
                accent_b INTEGER NOT NULL DEFAULT 221,
                profile_json TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            ",
        )?;

        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };

        if seed_if_empty && db.count_games_sync()? == 0 {
            db.seed_demo_games_sync()?;
        }

        Ok(db)
    }

    fn count_games_sync(&self) -> GamesResult<usize> {
        let guard = self
            .conn
            .lock()
            .map_err(|_| GamesError::Worker("SQLite lock poisoned".to_owned()))?;
        let count: i64 = guard.query_row("SELECT COUNT(*) FROM games", [], |r| r.get(0))?;
        Ok(usize::try_from(count.max(0)).unwrap_or(0))
    }

    /// Inserts optional demonstration showcase games (`INSERT OR IGNORE`, never overwriting user edits).
    pub fn seed_demo_games_sync(&self) -> GamesResult<usize> {
        let demos = demo_showcase_games();
        let mut added = 0usize;
        for game in demos {
            if self.insert_if_absent_sync(&game)? {
                added += 1;
            }
        }
        Ok(added)
    }

    fn insert_if_absent_sync(&self, game: &GameEntry) -> GamesResult<bool> {
        let mut clean = game.clone();
        clean.profile.enforce_safety();
        let tags_json = serde_json::to_string(&clean.tags)?;
        let profile_json = serde_json::to_string(&clean.profile)?;

        let guard = self
            .conn
            .lock()
            .map_err(|_| GamesError::Worker("SQLite lock poisoned".to_owned()))?;
        let changed = guard.execute(
            "INSERT OR IGNORE INTO games (
                id, title, platform, executable_path, wine_prefix, steam_app_id,
                favorite, tags_json, playtime_minutes, last_played_epoch,
                cover_path, hero_path, logo_path, accent_r, accent_g, accent_b, profile_json
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
            params![
                clean.id,
                clean.title,
                clean.platform.storage_key(),
                clean.executable_path.to_string_lossy().as_ref(),
                clean
                    .wine_prefix
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned()),
                clean.steam_app_id.map(i64::from),
                i64::from(clean.favorite),
                tags_json,
                i64::from(clean.playtime_minutes),
                clean.last_played_epoch,
                clean
                    .cover_path
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned()),
                clean
                    .hero_path
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned()),
                clean
                    .logo_path
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned()),
                i64::from(clean.accent_rgb[0]),
                i64::from(clean.accent_rgb[1]),
                i64::from(clean.accent_rgb[2]),
                profile_json,
            ],
        )?;
        Ok(changed > 0)
    }

    /// Inserts or updates a [`GameEntry`] and its [`GameProfile`] (enforcing Online Safe Mode).
    pub fn upsert_game_sync(&self, game: &GameEntry) -> GamesResult<()> {
        let mut clean = game.clone();
        clean.profile.enforce_safety();
        let tags_json = serde_json::to_string(&clean.tags)?;
        let profile_json = serde_json::to_string(&clean.profile)?;

        let guard = self
            .conn
            .lock()
            .map_err(|_| GamesError::Worker("SQLite lock poisoned".to_owned()))?;
        guard.execute(
            "INSERT INTO games (
                id, title, platform, executable_path, wine_prefix, steam_app_id,
                favorite, tags_json, playtime_minutes, last_played_epoch,
                cover_path, hero_path, logo_path, accent_r, accent_g, accent_b, profile_json
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
            ON CONFLICT(id) DO UPDATE SET
                title = excluded.title,
                platform = excluded.platform,
                executable_path = excluded.executable_path,
                wine_prefix = excluded.wine_prefix,
                steam_app_id = excluded.steam_app_id,
                favorite = excluded.favorite,
                tags_json = excluded.tags_json,
                playtime_minutes = excluded.playtime_minutes,
                last_played_epoch = excluded.last_played_epoch,
                cover_path = excluded.cover_path,
                hero_path = excluded.hero_path,
                logo_path = excluded.logo_path,
                accent_r = excluded.accent_r,
                accent_g = excluded.accent_g,
                accent_b = excluded.accent_b,
                profile_json = excluded.profile_json",
            params![
                clean.id,
                clean.title,
                clean.platform.storage_key(),
                clean.executable_path.to_string_lossy().as_ref(),
                clean
                    .wine_prefix
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned()),
                clean.steam_app_id.map(i64::from),
                i64::from(clean.favorite),
                tags_json,
                i64::from(clean.playtime_minutes),
                clean.last_played_epoch,
                clean
                    .cover_path
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned()),
                clean
                    .hero_path
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned()),
                clean
                    .logo_path
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned()),
                i64::from(clean.accent_rgb[0]),
                i64::from(clean.accent_rgb[1]),
                i64::from(clean.accent_rgb[2]),
                profile_json,
            ],
        )?;
        Ok(())
    }

    /// Loads every game from SQLite ordered by Favorites, then Recent, then Title.
    pub fn list_games_sync(&self) -> GamesResult<Vec<GameEntry>> {
        let guard = self
            .conn
            .lock()
            .map_err(|_| GamesError::Worker("SQLite lock poisoned".to_owned()))?;
        let mut stmt = guard.prepare(
            "SELECT id, title, platform, executable_path, wine_prefix, steam_app_id,
                    favorite, tags_json, playtime_minutes, last_played_epoch,
                    cover_path, hero_path, logo_path, accent_r, accent_g, accent_b, profile_json
             FROM games
             ORDER BY favorite DESC, COALESCE(last_played_epoch, 0) DESC, lower(title) ASC",
        )?;
        let rows = stmt.query_map([], map_game_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Imports a local `.exe` file into the library with sensible defaults and saves to SQLite.
    pub fn import_custom_exe_sync(&self, exe_path: PathBuf) -> GamesResult<GameEntry> {
        let raw_stem = extract_exe_stem(&exe_path);
        let title = prettify_exe_title(&raw_stem);
        let base_slug = slugify_title(&title);

        let existing = self.list_games_sync()?;
        let mut id = base_slug.clone();
        let mut suffix = 2u32;
        while existing.iter().any(|g| g.id == id) {
            id = format!("{base_slug}-{suffix}");
            suffix += 1;
        }

        let accent = FALLBACK_ACCENTS[existing.len() % FALLBACK_ACCENTS.len()];
        let prefix = PathBuf::from(format!("/home/lotus/Games/prefixes/{id}"));
        let entry = GameEntry {
            id,
            title,
            platform: GamePlatform::CustomExe,
            executable_path: exe_path,
            wine_prefix: Some(prefix),
            steam_app_id: None,
            favorite: false,
            tags: vec![".exe".to_owned(), "Personalizado".to_owned()],
            playtime_minutes: 0,
            last_played_epoch: Some(unix_now_secs()),
            cover_path: None,
            hero_path: None,
            logo_path: None,
            accent_rgb: accent,
            profile: GameProfile::default(),
        };

        self.upsert_game_sync(&entry)?;
        Ok(entry)
    }

    /// Removes a game entry from the SQLite library.
    pub fn delete_game_sync(&self, game_id: &str) -> GamesResult<()> {
        let guard = self
            .conn
            .lock()
            .map_err(|_| GamesError::Worker("SQLite lock poisoned".to_owned()))?;
        guard.execute("DELETE FROM games WHERE id = ?1", params![game_id])?;
        Ok(())
    }

    /// Updates artwork paths (`cover`, `hero`, `logo`) for `game_id`.
    pub fn update_artwork_sync(
        &self,
        game_id: &str,
        artwork: &CachedGameArtwork,
    ) -> GamesResult<()> {
        let guard = self
            .conn
            .lock()
            .map_err(|_| GamesError::Worker("SQLite lock poisoned".to_owned()))?;
        guard.execute(
            "UPDATE games
             SET cover_path = COALESCE(?1, cover_path),
                 hero_path = COALESCE(?2, hero_path),
                 logo_path = COALESCE(?3, logo_path)
             WHERE id = ?4",
            params![
                artwork
                    .cover_path
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned()),
                artwork
                    .hero_path
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned()),
                artwork
                    .logo_path
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned()),
                game_id,
            ],
        )?;
        Ok(())
    }

    /// Marks `game_id` as recently launched and increments playtime metadata cleanly.
    pub fn record_launch_sync(&self, game_id: &str) -> GamesResult<()> {
        let now = unix_now_secs();
        let guard = self
            .conn
            .lock()
            .map_err(|_| GamesError::Worker("SQLite lock poisoned".to_owned()))?;
        guard.execute(
            "UPDATE games
             SET last_played_epoch = ?1,
                 playtime_minutes = playtime_minutes + 1
             WHERE id = ?2",
            params![now, game_id],
        )?;
        Ok(())
    }

    /// Reads the user-configured `SteamGridDB` API key (empty string if not configured).
    pub fn get_steamgriddb_key_sync(&self) -> GamesResult<String> {
        let guard = self
            .conn
            .lock()
            .map_err(|_| GamesError::Worker("SQLite lock poisoned".to_owned()))?;
        let val: Option<String> = guard
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![SETTING_SGDB_API_KEY],
                |r| r.get(0),
            )
            .optional()?;
        Ok(val.unwrap_or_default())
    }

    /// Persists the user's personal `SteamGridDB` API key locally in SQLite.
    pub fn set_steamgriddb_key_sync(&self, api_key: &str) -> GamesResult<()> {
        let guard = self
            .conn
            .lock()
            .map_err(|_| GamesError::Worker("SQLite lock poisoned".to_owned()))?;
        guard.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![SETTING_SGDB_API_KEY, api_key.trim()],
        )?;
        Ok(())
    }

    /// Async wrapper for [`Self::list_games_sync`].
    pub async fn list_games_async(&self) -> GamesResult<Vec<GameEntry>> {
        let db = self.clone();
        tokio::task::spawn_blocking(move || db.list_games_sync())
            .await
            .map_err(|e| GamesError::Worker(e.to_string()))?
    }

    /// Async wrapper for [`Self::upsert_game_sync`].
    pub async fn upsert_game_async(&self, game: GameEntry) -> GamesResult<()> {
        let db = self.clone();
        tokio::task::spawn_blocking(move || db.upsert_game_sync(&game))
            .await
            .map_err(|e| GamesError::Worker(e.to_string()))?
    }

    /// Async wrapper for [`Self::import_custom_exe_sync`].
    pub async fn import_custom_exe_async(&self, exe_path: PathBuf) -> GamesResult<GameEntry> {
        let db = self.clone();
        tokio::task::spawn_blocking(move || db.import_custom_exe_sync(exe_path))
            .await
            .map_err(|e| GamesError::Worker(e.to_string()))?
    }

    /// Async wrapper for [`Self::seed_demo_games_sync`].
    pub async fn seed_demo_games_async(&self) -> GamesResult<usize> {
        let db = self.clone();
        tokio::task::spawn_blocking(move || db.seed_demo_games_sync())
            .await
            .map_err(|e| GamesError::Worker(e.to_string()))?
    }

    /// Async wrapper for [`Self::delete_game_sync`].
    pub async fn delete_game_async(&self, game_id: String) -> GamesResult<()> {
        let db = self.clone();
        tokio::task::spawn_blocking(move || db.delete_game_sync(&game_id))
            .await
            .map_err(|e| GamesError::Worker(e.to_string()))?
    }

    /// Async wrapper for [`Self::update_artwork_sync`].
    pub async fn update_artwork_async(
        &self,
        game_id: String,
        artwork: CachedGameArtwork,
    ) -> GamesResult<()> {
        let db = self.clone();
        tokio::task::spawn_blocking(move || db.update_artwork_sync(&game_id, &artwork))
            .await
            .map_err(|e| GamesError::Worker(e.to_string()))?
    }

    /// Async wrapper for [`Self::record_launch_sync`].
    pub async fn record_launch_async(&self, game_id: String) -> GamesResult<()> {
        let db = self.clone();
        tokio::task::spawn_blocking(move || db.record_launch_sync(&game_id))
            .await
            .map_err(|e| GamesError::Worker(e.to_string()))?
    }

    /// Async wrapper for [`Self::get_steamgriddb_key_sync`].
    pub async fn get_steamgriddb_key_async(&self) -> GamesResult<String> {
        let db = self.clone();
        tokio::task::spawn_blocking(move || db.get_steamgriddb_key_sync())
            .await
            .map_err(|e| GamesError::Worker(e.to_string()))?
    }

    /// Async wrapper for [`Self::set_steamgriddb_key_sync`].
    pub async fn set_steamgriddb_key_async(&self, key: String) -> GamesResult<()> {
        let db = self.clone();
        tokio::task::spawn_blocking(move || db.set_steamgriddb_key_sync(&key))
            .await
            .map_err(|e| GamesError::Worker(e.to_string()))?
    }
}

fn map_game_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<GameEntry> {
    let platform_key: String = row.get(2)?;
    let exe_str: String = row.get(3)?;
    let prefix_str: Option<String> = row.get(4)?;
    let app_id: Option<i64> = row.get(5)?;
    let tags_json: String = row.get(7)?;
    let playtime: i64 = row.get(8)?;
    let cover: Option<String> = row.get(10)?;
    let hero: Option<String> = row.get(11)?;
    let logo: Option<String> = row.get(12)?;
    let ar: i64 = row.get(13)?;
    let ag: i64 = row.get(14)?;
    let ab: i64 = row.get(15)?;
    let profile_json: String = row.get(16)?;

    let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();
    let mut profile: GameProfile = serde_json::from_str(&profile_json).unwrap_or_default();
    profile.enforce_safety();

    Ok(GameEntry {
        id: row.get(0)?,
        title: row.get(1)?,
        platform: GamePlatform::from_storage_key(&platform_key),
        executable_path: PathBuf::from(exe_str),
        wine_prefix: prefix_str.map(PathBuf::from),
        steam_app_id: app_id.and_then(|v| u32::try_from(v).ok()),
        favorite: row.get::<_, i64>(6)? != 0,
        tags,
        playtime_minutes: u32::try_from(playtime.max(0)).unwrap_or(0),
        last_played_epoch: row.get(9)?,
        cover_path: cover.map(PathBuf::from),
        hero_path: hero.map(PathBuf::from),
        logo_path: logo.map(PathBuf::from),
        accent_rgb: [
            u8::try_from(ar.clamp(0, 255)).unwrap_or(0x9D),
            u8::try_from(ag.clamp(0, 255)).unwrap_or(0x4E),
            u8::try_from(ab.clamp(0, 255)).unwrap_or(0xDD),
        ],
        profile,
    })
}

/// Extracts the executable filename stem handling both POSIX (`/`) and Windows (`\`) paths
/// identically on Linux and Windows hosts.
fn extract_exe_stem(exe_path: &Path) -> String {
    let lossy = exe_path.to_string_lossy();
    let file_name = lossy
        .rsplit(['/', '\\'])
        .find(|seg| !seg.trim().is_empty())
        .unwrap_or("Jogo Personalizado");

    Path::new(file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Jogo Personalizado")
        .to_owned()
}

fn prettify_exe_title(raw: &str) -> String {
    let cleaned = raw.replace(['_', '-'], " ");
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "Jogo Personalizado".to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn slugify_title(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    let mut prev_dash = true;
    for ch in title.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "custom-game".to_owned()
    } else {
        out
    }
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
    async fn sqlite_library_imports_exe_persists_profiles_and_enforces_online_safe_mode() {
        let db = GamesDatabase::open_in_memory(false).expect("empty in-memory db");
        assert_eq!(db.list_games_async().await.expect("list").len(), 0);

        // Import custom .exe games cleanly from both Windows and POSIX path styles.
        let imported = db
            .import_custom_exe_async(PathBuf::from(r"C:\Games\Hollow_Knight\hollow_knight.exe"))
            .await
            .expect("import windows exe");
        assert_eq!(imported.title, "hollow knight");
        assert_eq!(imported.platform, GamePlatform::CustomExe);
        assert!(imported.wine_prefix.is_some());
        assert_eq!(
            extract_exe_stem(Path::new("/mnt/games/Hades_II/Hades2.exe")),
            "Hades2"
        );

        // Turn on OptiScaler + lsfg-vk, then enable Online Safe Mode and persist.
        let mut edited = imported.clone();
        edited.profile.enhancers.optiscaler = true;
        edited.profile.enhancers.lsfg_vk = true;
        edited.profile.set_online_safe_mode(true);
        db.upsert_game_async(edited).await.expect("save profile");

        let reloaded = db.list_games_async().await.expect("reload");
        assert_eq!(reloaded.len(), 1);
        assert!(reloaded[0].profile.online_safe_mode);
        assert!(!reloaded[0].profile.enhancers.optiscaler);
        assert!(!reloaded[0].profile.enhancers.lsfg_vk);

        // Seed demo showcase games without overwriting user's imported .exe game.
        let seeded = db.seed_demo_games_async().await.expect("seed demos");
        assert_eq!(seeded, 6);
        assert_eq!(db.list_games_async().await.expect("list all").len(), 7);

        // SteamGridDB API key persists safely in settings table.
        db.set_steamgriddb_key_async("user-key-demo".to_owned())
            .await
            .expect("save key");
        assert_eq!(
            db.get_steamgriddb_key_async().await.expect("read key"),
            "user-key-demo"
        );
    }
}

use rusqlite::Connection;
use std::collections::HashSet;
use std::path::Path;

use crate::db::current_epoch_millis;
use crate::errors::{AppError, AppResult};

pub const LATEST_SCHEMA_VERSION: i64 = 4;

const CREATE_SCHEMA_MIGRATIONS_SQL: &str = "
CREATE TABLE IF NOT EXISTS schema_migrations (
  version INTEGER PRIMARY KEY,
  applied_at INTEGER NOT NULL
);
";

const MIGRATION_V1_SQL: &str = "
CREATE TABLE IF NOT EXISTS media (
  id TEXT PRIMARY KEY,
  file_path TEXT UNIQUE NOT NULL,
  file_name TEXT NOT NULL,
  duration REAL,
  file_size INTEGER,
  last_modified INTEGER,
  first_added INTEGER NOT NULL,
  last_opened INTEGER NOT NULL,
  last_position REAL,
  video_width INTEGER,
  video_height INTEGER
);
CREATE INDEX IF NOT EXISTS idx_media_last_opened ON media(last_opened DESC);
CREATE INDEX IF NOT EXISTS idx_media_first_added ON media(first_added DESC);
CREATE INDEX IF NOT EXISTS idx_media_file_name ON media(file_name);
CREATE INDEX IF NOT EXISTS idx_media_file_path ON media(file_path);
";

const MIGRATION_V2_TABLES_SQL: &str = "
CREATE TABLE IF NOT EXISTS playlists (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_playlists_updated ON playlists(updated_at DESC);

CREATE TABLE IF NOT EXISTS playlist_items (
  id TEXT PRIMARY KEY,
  playlist_id TEXT NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
  media_id TEXT NOT NULL REFERENCES media(id) ON DELETE CASCADE,
  sort_order INTEGER NOT NULL,
  added_at INTEGER NOT NULL,
  UNIQUE(playlist_id, media_id)
);
CREATE INDEX IF NOT EXISTS idx_playlist_items_order ON playlist_items(playlist_id, sort_order ASC);
";

const MIGRATION_V3_SQL: &str = "
CREATE TABLE IF NOT EXISTS app_settings (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL,
  updated_at INTEGER NOT NULL
);
";

const MIGRATION_V4_SQL: &str = "
CREATE TABLE IF NOT EXISTS library_folders (
  id TEXT PRIMARY KEY,
  path TEXT UNIQUE NOT NULL,
  label TEXT NOT NULL,
  added_at INTEGER NOT NULL,
  enabled INTEGER NOT NULL DEFAULT 1
);
CREATE INDEX IF NOT EXISTS idx_library_folders_added ON library_folders(added_at ASC);

CREATE TABLE IF NOT EXISTS video_cache (
  path TEXT PRIMARY KEY,
  file_size INTEGER NOT NULL,
  modified_at INTEGER NOT NULL,
  duration REAL,
  width INTEGER,
  height INTEGER,
  video_codec TEXT,
  audio_codec TEXT,
  fps REAL,
  thumbnail_key TEXT,
  thumbnail_path TEXT,
  updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS watch_history (
  path TEXT PRIMARY KEY,
  file_name TEXT NOT NULL,
  position REAL NOT NULL DEFAULT 0,
  duration REAL,
  last_played_at INTEGER NOT NULL,
  watch_count INTEGER NOT NULL DEFAULT 1,
  is_watched INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_watch_history_last_played ON watch_history(last_played_at DESC);
";

const REQUIRED_TABLES: [&str; 8] = [
    "schema_migrations",
    "media",
    "playlists",
    "playlist_items",
    "app_settings",
    "library_folders",
    "video_cache",
    "watch_history",
];

fn map_sqlite_err(context: &str, err: rusqlite::Error) -> AppError {
    AppError::Internal(format!("SQLite error during {context}: {err}"))
}

pub fn get_current_migration_version(conn: &Connection) -> AppResult<i64> {
    let version: Option<i64> = conn
        .query_row("SELECT MAX(version) FROM schema_migrations;", [], |row| {
            row.get(0)
        })
        .map_err(|err| map_sqlite_err("reading schema_migrations version", err))?;
    Ok(version.unwrap_or(0))
}

fn table_exists(conn: &Connection, table_name: &str) -> AppResult<bool> {
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1;",
            [table_name],
            |row| row.get(0),
        )
        .map_err(|err| map_sqlite_err("probing table existence", err))?;
    Ok(count > 0)
}

fn existing_columns(conn: &Connection, table_name: &str) -> AppResult<HashSet<String>> {
    let pragma = format!("PRAGMA table_info({table_name});");
    let mut stmt = conn
        .prepare(&pragma)
        .map_err(|err| map_sqlite_err("inspecting table columns", err))?;
    let cols = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|err| map_sqlite_err("reading column names", err))?
        .collect::<Result<HashSet<String>, _>>()
        .map_err(|err| map_sqlite_err("collecting column names", err))?;
    Ok(cols)
}

/// Verifies database integrity via `PRAGMA quick_check` and confirms core schema tables exist.
pub fn verify_schema_and_integrity(conn: &Connection) -> AppResult<bool> {
    let check: String = conn
        .query_row("PRAGMA quick_check(1);", [], |row| row.get(0))
        .map_err(|err| map_sqlite_err("integrity quick_check", err))?;
    if !check.eq_ignore_ascii_case("ok") {
        return Err(AppError::ValidationFailed(format!(
            "Database integrity check failed: {check}"
        )));
    }
    for table in REQUIRED_TABLES {
        if !table_exists(conn, table)? {
            return Err(AppError::ValidationFailed(format!(
                "Database missing required table: {table}"
            )));
        }
    }
    Ok(true)
}

/// Checks whether migrations are pending and applies V1..V3 inside explicit transactions.
/// Existing V3 databases are never recreated, altered, or reset.
pub fn run_migrations_with_backup<F>(
    conn: &mut Connection,
    has_existing_data: bool,
    mut on_pre_migration_backup: F,
) -> AppResult<i64>
where
    F: FnMut(&Connection, i64) -> AppResult<()>,
{
    conn.execute_batch(CREATE_SCHEMA_MIGRATIONS_SQL)
        .map_err(|err| map_sqlite_err("creating schema_migrations", err))?;

    let current_version = get_current_migration_version(conn)?;
    if current_version >= LATEST_SCHEMA_VERSION {
        // Verify schema integrity without mutating existing records, IDs, or migration history.
        verify_schema_and_integrity(conn)?;
        return Ok(current_version);
    }

    if has_existing_data {
        on_pre_migration_backup(conn, current_version)?;
    }

    if current_version < 1 {
        let tx = conn
            .transaction()
            .map_err(|err| map_sqlite_err("starting V1 migration transaction", err))?;
        tx.execute_batch(MIGRATION_V1_SQL)
            .map_err(|err| map_sqlite_err("applying V1 schema", err))?;
        tx.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2);",
            rusqlite::params![1i64, current_epoch_millis()],
        )
        .map_err(|err| map_sqlite_err("recording migration V1", err))?;
        tx.commit()
            .map_err(|err| map_sqlite_err("committing V1 migration", err))?;
    }

    if current_version < 2 {
        let cols = existing_columns(conn, "media")?;
        let tx = conn
            .transaction()
            .map_err(|err| map_sqlite_err("starting V2 migration transaction", err))?;
        for (col, ddl) in [
            (
                "video_codec",
                "ALTER TABLE media ADD COLUMN video_codec TEXT;",
            ),
            (
                "audio_codec",
                "ALTER TABLE media ADD COLUMN audio_codec TEXT;",
            ),
            ("fps", "ALTER TABLE media ADD COLUMN fps REAL;"),
            (
                "thumbnail_key",
                "ALTER TABLE media ADD COLUMN thumbnail_key TEXT;",
            ),
        ] {
            if !cols.contains(col) {
                tx.execute_batch(ddl)
                    .map_err(|err| map_sqlite_err("altering media table for V2", err))?;
            }
        }
        tx.execute_batch(MIGRATION_V2_TABLES_SQL)
            .map_err(|err| map_sqlite_err("applying V2 playlists tables", err))?;
        tx.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2);",
            rusqlite::params![2i64, current_epoch_millis()],
        )
        .map_err(|err| map_sqlite_err("recording migration V2", err))?;
        tx.commit()
            .map_err(|err| map_sqlite_err("committing V2 migration", err))?;
    }

    if current_version < 3 {
        let tx = conn
            .transaction()
            .map_err(|err| map_sqlite_err("starting V3 migration transaction", err))?;
        tx.execute_batch(MIGRATION_V3_SQL)
            .map_err(|err| map_sqlite_err("applying V3 app_settings schema", err))?;
        tx.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2);",
            rusqlite::params![3i64, current_epoch_millis()],
        )
        .map_err(|err| map_sqlite_err("recording migration V3", err))?;
        tx.commit()
            .map_err(|err| map_sqlite_err("committing V3 migration", err))?;
    }

    if current_version < 4 {
        let tx = conn
            .transaction()
            .map_err(|err| map_sqlite_err("starting V4 migration transaction", err))?;
        tx.execute_batch(MIGRATION_V4_SQL)
            .map_err(|err| map_sqlite_err("applying V4 live library schema", err))?;
        tx.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2);",
            rusqlite::params![4i64, current_epoch_millis()],
        )
        .map_err(|err| map_sqlite_err("recording migration V4", err))?;
        tx.commit()
            .map_err(|err| map_sqlite_err("committing V4 migration", err))?;
    }

    verify_schema_and_integrity(conn)?;
    get_current_migration_version(conn)
}

/// Opens a backup or target DB file read-only/safely to verify SQLite header and table completeness.
pub fn validate_sqlite_file(path: &Path) -> AppResult<i64> {
    if !path.exists() || !path.is_file() {
        return Err(AppError::ValidationFailed(format!(
            "SQLite file does not exist: {}",
            path.display()
        )));
    }
    let meta = std::fs::metadata(path)
        .map_err(|err| AppError::Internal(format!("Failed to stat SQLite file: {err}")))?;
    if meta.len() < 100 {
        return Err(AppError::ValidationFailed(
            "SQLite file is empty or truncated".to_string(),
        ));
    }

    let conn = Connection::open(path)
        .map_err(|err| AppError::ValidationFailed(format!("Failed to open SQLite file: {err}")))?;
    verify_schema_and_integrity(&conn)?;
    get_current_migration_version(&conn)
}

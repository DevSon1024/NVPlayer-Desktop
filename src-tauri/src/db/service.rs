use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, UNIX_EPOCH};
use uuid::Uuid;

use crate::app::paths::{is_network_url, validate_non_empty_arg};
use crate::db::schema::{
    get_current_migration_version, run_migrations_with_backup, validate_sqlite_file,
    verify_schema_and_integrity, LATEST_SCHEMA_VERSION,
};
use crate::db::{
    current_epoch_millis, normalize_media_path, resolve_default_db_path, AddFilesToPlaylistResult,
    AddOrUpdateMediaMetadata, DatabaseBackupInfo, DatabaseStatusSnapshot, LibraryFolderRecord,
    MediaRecord, PlaylistItemRecord, PlaylistRecord, PlaylistWithItems, PruneReport,
    UpdateMediaMetadataInput, VideoCacheEntry, WatchHistoryEntry,
};
use crate::errors::{AppError, AppResult};
use crate::services::ManagedService;

const MEDIA_SELECT_COLUMNS: &str = "id, file_path, file_name, duration, file_size, last_modified,
       first_added, last_opened, last_position, video_width, video_height,
       video_codec, audio_codec, fps, thumbnail_key";

struct DbInner {
    conn: Option<Connection>,
    db_path: Option<PathBuf>,
    is_memory: bool,
    schema_version: i64,
    foreign_keys_enabled: bool,
}

impl DbInner {
    fn new(db_path: Option<PathBuf>, is_memory: bool) -> Self {
        Self {
            conn: None,
            db_path,
            is_memory,
            schema_version: 0,
            foreign_keys_enabled: false,
        }
    }
}

/// Authoritative SQLite database service backed by `rusqlite` with single-connection serialization.
pub struct MediaDatabaseService {
    active: AtomicBool,
    inner: Mutex<DbInner>,
}

impl MediaDatabaseService {
    pub fn new() -> Self {
        Self {
            active: AtomicBool::new(false),
            inner: Mutex::new(DbInner::new(None, false)),
        }
    }

    pub fn new_with_path(db_path: PathBuf) -> Self {
        Self {
            active: AtomicBool::new(false),
            inner: Mutex::new(DbInner::new(Some(db_path), false)),
        }
    }

    pub fn new_in_memory() -> Self {
        Self {
            active: AtomicBool::new(false),
            inner: Mutex::new(DbInner::new(None, true)),
        }
    }

    fn map_err(context: &str, err: rusqlite::Error) -> AppError {
        match &err {
            rusqlite::Error::SqliteFailure(ffi_err, _) => match ffi_err.code {
                rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked => {
                    AppError::Internal(format!("SQLite database is locked during {context}: {err}"))
                }
                rusqlite::ErrorCode::DatabaseCorrupt | rusqlite::ErrorCode::NotADatabase => {
                    AppError::ValidationFailed(format!(
                        "SQLite database corruption detected during {context}: {err}"
                    ))
                }
                rusqlite::ErrorCode::ConstraintViolation => AppError::ValidationFailed(format!(
                    "SQLite constraint failed during {context}: {err}"
                )),
                _ => AppError::Internal(format!("SQLite error during {context}: {err}")),
            },
            _ => AppError::Internal(format!("SQLite error during {context}: {err}")),
        }
    }

    fn ensure_active(&self) -> AppResult<()> {
        if !self.active.load(Ordering::SeqCst) {
            return Err(AppError::NotInitialized(
                "MediaDatabaseService is not initialized".to_string(),
            ));
        }
        Ok(())
    }

    fn configure_connection(conn: &Connection) -> AppResult<bool> {
        conn.busy_timeout(Duration::from_millis(5000))
            .map_err(|err| Self::map_err("setting busy_timeout", err))?;
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA cache_size = -8000;
             PRAGMA temp_store = MEMORY;
             PRAGMA mmap_size = 33554432;",
        )
        .map_err(|err| Self::map_err("enabling performance pragmas", err))?;
        let fk: i64 = conn
            .query_row("PRAGMA foreign_keys;", [], |row| row.get(0))
            .map_err(|err| Self::map_err("querying foreign_keys pragma", err))?;
        Ok(fk == 1)
    }

    fn check_existing_sqlite_header(path: &Path) -> AppResult<bool> {
        if !path.exists() {
            return Ok(false);
        }
        let meta = std::fs::metadata(path)
            .map_err(|err| AppError::Internal(format!("Failed to stat DB file: {err}")))?;
        if meta.len() == 0 {
            return Ok(false);
        }
        if meta.len() < 16 {
            return Err(AppError::ValidationFailed(format!(
                "Corrupted SQLite database file (truncated): {}",
                path.display()
            )));
        }
        let mut header = [0u8; 16];
        let mut file = std::fs::File::open(path)
            .map_err(|err| AppError::Internal(format!("Failed to inspect DB header: {err}")))?;
        use std::io::Read;
        file.read_exact(&mut header)
            .map_err(|err| AppError::Internal(format!("Failed to read DB header: {err}")))?;
        if &header != b"SQLite format 3\0" {
            return Err(AppError::ValidationFailed(format!(
                "Corrupted or non-SQLite database file: {}",
                path.display()
            )));
        }
        Ok(true)
    }

    fn run_online_backup(src: &Connection, dest_path: &Path) -> AppResult<u64> {
        if let Some(parent) = dest_path.parent() {
            std::fs::create_dir_all(parent).map_err(|err| {
                AppError::Internal(format!("Failed to create backup directory: {err}"))
            })?;
        }
        let mut dest = Connection::open(dest_path)
            .map_err(|err| Self::map_err("opening backup destination", err))?;
        {
            let backup = rusqlite::backup::Backup::new(src, &mut dest)
                .map_err(|err| Self::map_err("creating online backup handle", err))?;
            backup
                .run_to_completion(64, Duration::from_millis(5), None)
                .map_err(|err| Self::map_err("running online SQLite backup", err))?;
        }
        drop(dest);
        let size = std::fs::metadata(dest_path).map(|m| m.len()).unwrap_or(0);
        Ok(size)
    }

    fn open_internal(&self) -> AppResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("MediaDatabaseService mutex poisoned".to_string()))?;

        if guard.conn.is_some() {
            return Ok(());
        }

        let (mut conn, resolved_path, has_existing_data) = if guard.is_memory {
            let conn = Connection::open_in_memory()
                .map_err(|err| Self::map_err("opening in-memory SQLite", err))?;
            (conn, None, false)
        } else {
            let path = match &guard.db_path {
                Some(p) => p.clone(),
                None => resolve_default_db_path()?,
            };
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|err| {
                    AppError::Internal(format!("Failed to create database directory: {err}"))
                })?;
            }
            let has_data = Self::check_existing_sqlite_header(&path)?;
            let conn = Connection::open(&path)
                .map_err(|err| Self::map_err("opening SQLite database", err))?;
            (conn, Some(path), has_data)
        };

        let fk_enabled = Self::configure_connection(&conn)?;

        if has_existing_data {
            let check: String = conn
                .query_row("PRAGMA quick_check(1);", [], |row| row.get(0))
                .map_err(|err| Self::map_err("pre-migration quick_check", err))?;
            if !check.eq_ignore_ascii_case("ok") {
                return Err(AppError::ValidationFailed(format!(
                    "Existing database failed integrity quick_check: {check}"
                )));
            }
        }

        let backup_source_path = resolved_path.clone();
        let version =
            run_migrations_with_backup(&mut conn, has_existing_data, |conn_ref, old_ver| {
                if let Some(ref db_file) = backup_source_path {
                    if old_ver < LATEST_SCHEMA_VERSION {
                        let backup_dir = db_file
                            .parent()
                            .unwrap_or_else(|| Path::new("."))
                            .join("backups");
                        let backup_name = format!(
                            "nosved_media_pre_v{}_{}.bak.db",
                            old_ver,
                            current_epoch_millis()
                        );
                        let _ = Self::run_online_backup(conn_ref, &backup_dir.join(backup_name))?;
                    }
                }
                Ok(())
            })?;

        guard.db_path = resolved_path;
        guard.schema_version = version;
        guard.foreign_keys_enabled = fk_enabled;
        guard.conn = Some(conn);
        Ok(())
    }

    fn with_conn<T, F>(&self, op: F) -> AppResult<T>
    where
        F: FnOnce(&mut Connection, &Option<PathBuf>) -> AppResult<T>,
    {
        self.ensure_active()?;
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("MediaDatabaseService mutex poisoned".to_string()))?;
        let path_snapshot = guard.db_path.clone();
        let conn = guard.conn.as_mut().ok_or_else(|| {
            AppError::NotInitialized("SQLite connection is closed or uninitialized".to_string())
        })?;
        op(conn, &path_snapshot)
    }

    fn row_to_media_raw(row: &Row<'_>, offset: usize) -> rusqlite::Result<MediaRecord> {
        Ok(MediaRecord {
            id: row.get::<_, Option<String>>(offset)?.unwrap_or_default(),
            file_path: row
                .get::<_, Option<String>>(offset + 1)?
                .unwrap_or_default(),
            file_name: row
                .get::<_, Option<String>>(offset + 2)?
                .unwrap_or_default(),
            duration: row.get(offset + 3)?,
            file_size: row.get(offset + 4)?,
            last_modified: row.get(offset + 5)?,
            first_added: row.get(offset + 6)?,
            last_opened: row.get(offset + 7)?,
            last_position: row.get(offset + 8)?,
            video_width: row.get(offset + 9)?,
            video_height: row.get(offset + 10)?,
            is_missing: false,
            video_codec: row.get(offset + 11)?,
            audio_codec: row.get(offset + 12)?,
            fps: row.get(offset + 13)?,
            thumbnail_key: row.get(offset + 14)?,
        })
    }

    fn populate_missing_flag(record: &mut MediaRecord) {
        if crate::app::paths::is_network_url(&record.file_path) {
            record.is_missing = false;
            return;
        }
        record.is_missing = !Path::new(&record.file_path).is_file();
    }

    fn populate_missing_flags(records: &mut [MediaRecord]) {
        for rec in records {
            Self::populate_missing_flag(rec);
        }
    }

    fn stat_file_best_effort(path: &Path) -> (Option<i64>, Option<i64>) {
        if crate::app::paths::is_network_url(&path.to_string_lossy()) {
            return (None, None);
        }
        let Ok(meta) = std::fs::metadata(path) else {
            return (None, None);
        };
        let size = i64::try_from(meta.len()).ok();
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64);
        (size, modified)
    }

    fn query_media_by_path_raw(
        conn: &Connection,
        normalized_path: &str,
    ) -> AppResult<Option<MediaRecord>> {
        let sql = format!("SELECT {MEDIA_SELECT_COLUMNS} FROM media WHERE file_path = ?1;");
        let mut stmt = conn
            .prepare_cached(&sql)
            .map_err(|err| Self::map_err("preparing get_media_by_path", err))?;
        stmt.query_row([normalized_path], |row| Self::row_to_media_raw(row, 0))
            .optional()
            .map_err(|err| Self::map_err("querying media by path", err))
    }

    fn query_media_by_id_raw(conn: &Connection, id: &str) -> AppResult<Option<MediaRecord>> {
        let sql = format!("SELECT {MEDIA_SELECT_COLUMNS} FROM media WHERE id = ?1;");
        let mut stmt = conn
            .prepare_cached(&sql)
            .map_err(|err| Self::map_err("preparing get_media_by_id", err))?;
        stmt.query_row([id], |row| Self::row_to_media_raw(row, 0))
            .optional()
            .map_err(|err| Self::map_err("querying media by id", err))
    }

    pub fn db_path_string(&self) -> AppResult<String> {
        self.with_conn(|_, path_opt| {
            Ok(path_opt
                .as_ref()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| ":memory:".to_string()))
        })
    }

    pub fn get_status(&self) -> AppResult<DatabaseStatusSnapshot> {
        self.with_conn(|conn, path_opt| {
            let schema_version = get_current_migration_version(conn)?;
            let media_count: i64 = conn
                .query_row("SELECT COUNT(*) FROM media;", [], |r| r.get(0))
                .map_err(|err| Self::map_err("counting media", err))?;
            let playlist_count: i64 = conn
                .query_row("SELECT COUNT(*) FROM playlists;", [], |r| r.get(0))
                .map_err(|err| Self::map_err("counting playlists", err))?;
            let settings_count: i64 = conn
                .query_row("SELECT COUNT(*) FROM app_settings;", [], |r| r.get(0))
                .map_err(|err| Self::map_err("counting app_settings", err))?;
            let integrity_ok = verify_schema_and_integrity(conn).is_ok();
            let fk: i64 = conn
                .query_row("PRAGMA foreign_keys;", [], |r| r.get(0))
                .map_err(|err| Self::map_err("reading foreign_keys pragma", err))?;

            Ok(DatabaseStatusSnapshot {
                initialized: true,
                db_path: path_opt
                    .as_ref()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_else(|| ":memory:".to_string()),
                schema_version,
                media_count,
                playlist_count,
                settings_count,
                integrity_ok,
                foreign_keys_enabled: fk == 1,
            })
        })
    }

    pub fn check_integrity(&self) -> AppResult<bool> {
        self.with_conn(|conn, _| verify_schema_and_integrity(conn))
    }

    // --- Media Operations ---

    pub fn add_or_update_media(
        &self,
        file_path: &str,
        metadata: Option<AddOrUpdateMediaMetadata>,
    ) -> AppResult<MediaRecord> {
        let normalized = normalize_media_path(file_path)?;
        let normalized_str = normalized.to_string_lossy().to_string();
        let file_name = normalized
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| normalized_str.clone());
        let (file_size, last_modified) = Self::stat_file_best_effort(&normalized);
        let now = current_epoch_millis();
        let meta = metadata.unwrap_or_default();

        if let Some(d) = meta.duration {
            if !d.is_finite() || d < 0.0 {
                return Err(AppError::ValidationFailed(
                    "duration must be a non-negative finite number".to_string(),
                ));
            }
        }

        let mut rec = self.with_conn(|conn, _| {
            let tx = conn
                .transaction()
                .map_err(|err| Self::map_err("starting add_or_update_media tx", err))?;

            if let Some(existing) = Self::query_media_by_path_raw(&tx, &normalized_str)? {
                let mut stmt = tx
                    .prepare_cached(
                        "UPDATE media
                         SET file_name = ?1,
                             last_opened = ?2,
                             duration = COALESCE(?3, duration),
                             file_size = COALESCE(?4, file_size),
                             last_modified = COALESCE(?5, last_modified),
                             video_width = COALESCE(?6, video_width),
                             video_height = COALESCE(?7, video_height)
                         WHERE id = ?8;",
                    )
                    .map_err(|err| Self::map_err("preparing update media", err))?;
                stmt.execute(params![
                    file_name,
                    now,
                    meta.duration,
                    file_size,
                    last_modified,
                    meta.video_width,
                    meta.video_height,
                    existing.id
                ])
                .map_err(|err| Self::map_err("executing update media", err))?;
            } else {
                let new_id = Uuid::new_v4().to_string();
                let mut stmt = tx
                    .prepare_cached(
                        "INSERT INTO media (
                            id, file_path, file_name, duration, file_size, last_modified,
                            first_added, last_opened, last_position, video_width, video_height
                         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL, ?9, ?10);",
                    )
                    .map_err(|err| Self::map_err("preparing insert media", err))?;
                stmt.execute(params![
                    new_id,
                    normalized_str,
                    file_name,
                    meta.duration,
                    file_size,
                    last_modified,
                    now,
                    now,
                    meta.video_width,
                    meta.video_height
                ])
                .map_err(|err| Self::map_err("executing insert media", err))?;
            }

            let saved = Self::query_media_by_path_raw(&tx, &normalized_str)?.ok_or_else(|| {
                AppError::Internal(
                    "Inserted/updated media record not found after query".to_string(),
                )
            })?;
            tx.commit()
                .map_err(|err| Self::map_err("committing add_or_update_media tx", err))?;
            Ok(saved)
        })?;

        Self::populate_missing_flag(&mut rec);
        Ok(rec)
    }

    pub fn get_media_by_path(&self, file_path: &str) -> AppResult<Option<MediaRecord>> {
        let normalized = normalize_media_path(file_path)?;
        let normalized_str = normalized.to_string_lossy().to_string();
        let mut rec =
            self.with_conn(|conn, _| Self::query_media_by_path_raw(conn, &normalized_str))?;
        if let Some(ref mut r) = rec {
            Self::populate_missing_flag(r);
        }
        Ok(rec)
    }

    pub fn get_media_by_id(&self, id: &str) -> AppResult<Option<MediaRecord>> {
        let clean_id = validate_non_empty_arg(id, "id")?.to_string();
        let mut rec = self.with_conn(|conn, _| Self::query_media_by_id_raw(conn, &clean_id))?;
        if let Some(ref mut r) = rec {
            Self::populate_missing_flag(r);
        }
        Ok(rec)
    }

    pub fn get_all_media(&self) -> AppResult<Vec<MediaRecord>> {
        let mut list = self.with_conn(|conn, _| {
            let sql = format!(
                "SELECT {MEDIA_SELECT_COLUMNS} FROM media ORDER BY first_added DESC, rowid DESC;"
            );
            let mut stmt = conn
                .prepare_cached(&sql)
                .map_err(|err| Self::map_err("preparing get_all_media", err))?;
            let rows = stmt
                .query_map([], |row| Self::row_to_media_raw(row, 0))
                .map_err(|err| Self::map_err("executing get_all_media", err))?
                .collect::<Result<Vec<MediaRecord>, _>>()
                .map_err(|err| Self::map_err("reading media rows", err))?;
            Ok(rows)
        })?;
        Self::populate_missing_flags(&mut list);
        Ok(list)
    }

    pub fn get_recent_media(&self, limit: usize) -> AppResult<Vec<MediaRecord>> {
        let clamped_limit = limit.clamp(1, 500) as i64;
        let mut list = self.with_conn(|conn, _| {
            let sql = format!(
                "SELECT {MEDIA_SELECT_COLUMNS}
                 FROM media
                 WHERE last_opened > 0
                 ORDER BY last_opened DESC, first_added DESC, rowid DESC
                 LIMIT ?1;"
            );
            let mut stmt = conn
                .prepare_cached(&sql)
                .map_err(|err| Self::map_err("preparing get_recent_media", err))?;
            let rows = stmt
                .query_map([clamped_limit], |row| Self::row_to_media_raw(row, 0))
                .map_err(|err| Self::map_err("executing get_recent_media", err))?
                .collect::<Result<Vec<MediaRecord>, _>>()
                .map_err(|err| Self::map_err("reading recent media rows", err))?;
            Ok(rows)
        })?;
        Self::populate_missing_flags(&mut list);
        Ok(list)
    }

    pub fn search_media(&self, query: &str) -> AppResult<Vec<MediaRecord>> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return self.get_all_media();
        }
        let escaped = trimmed
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        let pattern = format!("%{escaped}%");

        let mut list = self.with_conn(|conn, _| {
            let sql = format!(
                "SELECT {MEDIA_SELECT_COLUMNS}
                 FROM media
                 WHERE file_name LIKE ?1 ESCAPE '\\' OR file_path LIKE ?1 ESCAPE '\\'
                 ORDER BY last_opened DESC, first_added DESC, rowid DESC;"
            );
            let mut stmt = conn
                .prepare_cached(&sql)
                .map_err(|err| Self::map_err("preparing search_media", err))?;
            let rows = stmt
                .query_map([&pattern], |row| Self::row_to_media_raw(row, 0))
                .map_err(|err| Self::map_err("executing search_media", err))?
                .collect::<Result<Vec<MediaRecord>, _>>()
                .map_err(|err| Self::map_err("reading search media rows", err))?;
            Ok(rows)
        })?;
        Self::populate_missing_flags(&mut list);
        Ok(list)
    }

    pub fn update_media_metadata(
        &self,
        id: &str,
        metadata: UpdateMediaMetadataInput,
    ) -> AppResult<bool> {
        let clean_id = validate_non_empty_arg(id, "id")?.to_string();
        if let Some(d) = metadata.duration {
            if !d.is_finite() || d < 0.0 {
                return Err(AppError::ValidationFailed(
                    "duration must be a non-negative finite number".to_string(),
                ));
            }
        }
        if let Some(fps) = metadata.fps {
            if !fps.is_finite() || fps < 0.0 {
                return Err(AppError::ValidationFailed(
                    "fps must be a non-negative finite number".to_string(),
                ));
            }
        }

        self.with_conn(|conn, _| {
            let mut stmt = conn
                .prepare_cached(
                    "UPDATE media
                     SET duration = COALESCE(?1, duration),
                         video_width = COALESCE(?2, video_width),
                         video_height = COALESCE(?3, video_height),
                         video_codec = COALESCE(?4, video_codec),
                         audio_codec = COALESCE(?5, audio_codec),
                         fps = COALESCE(?6, fps),
                         thumbnail_key = COALESCE(?7, thumbnail_key)
                     WHERE id = ?8;",
                )
                .map_err(|err| Self::map_err("preparing update_media_metadata", err))?;
            let updated = stmt
                .execute(params![
                    metadata.duration,
                    metadata.video_width,
                    metadata.video_height,
                    metadata.video_codec,
                    metadata.audio_codec,
                    metadata.fps,
                    metadata.thumbnail_key,
                    clean_id
                ])
                .map_err(|err| Self::map_err("executing update_media_metadata", err))?;
            Ok(updated > 0)
        })
    }

    pub fn update_thumbnail_key(&self, file_path: &str, thumbnail_key: &str) -> AppResult<bool> {
        let normalized = normalize_media_path(file_path)?;
        let normalized_str = normalized.to_string_lossy().to_string();
        let clean_key = validate_non_empty_arg(thumbnail_key, "thumbnailKey")?.to_string();
        self.with_conn(|conn, _| {
            let mut stmt = conn
                .prepare_cached("UPDATE media SET thumbnail_key = ?1 WHERE file_path = ?2;")
                .map_err(|err| Self::map_err("preparing update_thumbnail_key", err))?;
            let updated = stmt
                .execute(params![clean_key, normalized_str])
                .map_err(|err| Self::map_err("executing update_thumbnail_key", err))?;
            Ok(updated > 0)
        })
    }

    pub fn clear_all_thumbnail_keys(&self) -> AppResult<usize> {
        self.with_conn(|conn, _| {
            let updated = conn
                .execute("UPDATE media SET thumbnail_key = NULL;", [])
                .map_err(|err| Self::map_err("clearing thumbnail keys", err))?;
            Ok(updated)
        })
    }

    pub fn update_playback_position(
        &self,
        file_path: &str,
        position: f64,
        duration: Option<f64>,
    ) -> AppResult<bool> {
        if !position.is_finite() || position < 0.0 {
            return Err(AppError::ValidationFailed(
                "position must be a non-negative finite number".to_string(),
            ));
        }
        if let Some(d) = duration {
            if !d.is_finite() || d < 0.0 {
                return Err(AppError::ValidationFailed(
                    "duration must be a non-negative finite number".to_string(),
                ));
            }
        }
        let normalized = normalize_media_path(file_path)?;
        let normalized_str = normalized.to_string_lossy().to_string();
        let file_name = normalized
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(file_path)
            .to_string();
        let now = current_epoch_millis();
        let is_watched = duration
            .map(|d| d > 0.0 && position >= d * 0.92)
            .unwrap_or(false);

        self.with_conn(|conn, _| {
            let mut stmt = conn
                .prepare_cached(
                    "UPDATE media
                     SET last_position = ?1,
                         duration = COALESCE(?2, duration)
                     WHERE file_path = ?3;",
                )
                .map_err(|err| Self::map_err("preparing update_playback_position", err))?;
            let updated = stmt
                .execute(params![position, duration, normalized_str])
                .map_err(|err| Self::map_err("executing update_playback_position", err))?;

            let mut wh_stmt = conn
                .prepare_cached(
                    "INSERT INTO watch_history (path, file_name, position, duration, last_played_at, watch_count, is_watched)
                     VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6)
                     ON CONFLICT(path) DO UPDATE SET
                       position = excluded.position,
                       duration = COALESCE(excluded.duration, watch_history.duration),
                       last_played_at = excluded.last_played_at,
                       is_watched = CASE WHEN excluded.is_watched = 1 THEN 1 ELSE watch_history.is_watched END;",
                )
                .map_err(|err| Self::map_err("preparing watch_history upsert", err))?;
            wh_stmt
                .execute(params![
                    normalized_str,
                    file_name,
                    position,
                    duration,
                    now,
                    if is_watched { 1i64 } else { 0i64 }
                ])
                .map_err(|err| Self::map_err("executing watch_history upsert", err))?;

            Ok(updated > 0)
        })
    }

    pub fn remove_media(&self, id: &str) -> AppResult<bool> {
        let clean_id = validate_non_empty_arg(id, "id")?.to_string();
        self.with_conn(|conn, _| {
            let tx = conn
                .transaction()
                .map_err(|err| Self::map_err("starting remove_media tx", err))?;
            tx.execute(
                "DELETE FROM playlist_items WHERE media_id = ?1;",
                [&clean_id],
            )
            .map_err(|err| Self::map_err("removing playlist_items for media", err))?;
            let deleted = tx
                .execute("DELETE FROM media WHERE id = ?1;", [&clean_id])
                .map_err(|err| Self::map_err("removing media row", err))?;
            tx.commit()
                .map_err(|err| Self::map_err("committing remove_media tx", err))?;
            Ok(deleted > 0)
        })
    }

    // --- Live Library Folders, Ephemeral Cache & Self-Healing Prune ---

    pub fn get_library_folders(&self) -> AppResult<Vec<LibraryFolderRecord>> {
        self.with_conn(|conn, _| {
            let mut stmt = conn
                .prepare_cached(
                    "SELECT id, path, label, added_at, enabled
                     FROM library_folders
                     ORDER BY added_at ASC;",
                )
                .map_err(|err| Self::map_err("preparing get_library_folders", err))?;
            let rows = stmt
                .query_map([], |row| {
                    Ok(LibraryFolderRecord {
                        id: row.get(0)?,
                        path: row.get(1)?,
                        label: row.get(2)?,
                        added_at: row.get(3)?,
                        enabled: row.get::<_, i64>(4)? != 0,
                    })
                })
                .map_err(|err| Self::map_err("querying library_folders", err))?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|err| Self::map_err("collecting library_folders", err))
        })
    }

    pub fn add_library_folder(
        &self,
        raw_path: &str,
        label_override: Option<&str>,
    ) -> AppResult<LibraryFolderRecord> {
        let normalized = normalize_media_path(raw_path)?;
        let path_str = normalized.to_string_lossy().to_string();
        let path_lower = path_str.to_lowercase();
        let label = label_override
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| {
                normalized
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(str::to_string)
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| path_str.clone())
            });

        self.with_conn(|conn, _| {
            let mut stmt = conn
                .prepare_cached("SELECT id, path, label, added_at, enabled FROM library_folders;")
                .map_err(|err| Self::map_err("checking existing library_folders", err))?;
            let existing: Vec<LibraryFolderRecord> = stmt
                .query_map([], |row| {
                    Ok(LibraryFolderRecord {
                        id: row.get(0)?,
                        path: row.get(1)?,
                        label: row.get(2)?,
                        added_at: row.get(3)?,
                        enabled: row.get::<_, i64>(4)? != 0,
                    })
                })
                .map_err(|err| Self::map_err("iterating library_folders", err))?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|err| Self::map_err("collecting library_folders", err))?;

            for folder in &existing {
                let existing_lower = folder.path.to_lowercase();
                if existing_lower == path_lower {
                    return Ok(folder.clone());
                }
                let prefix = if existing_lower.ends_with('\\') || existing_lower.ends_with('/') {
                    existing_lower.clone()
                } else {
                    format!("{existing_lower}\\")
                };
                if path_lower.starts_with(&prefix) {
                    return Err(AppError::ValidationFailed(format!(
                        "Folder is already covered by root library folder: {}",
                        folder.path
                    )));
                }
            }

            let id = Uuid::new_v4().to_string();
            let now = current_epoch_millis();
            conn.execute(
                "INSERT INTO library_folders (id, path, label, added_at, enabled)
                 VALUES (?1, ?2, ?3, ?4, 1);",
                params![id, path_str, label, now],
            )
            .map_err(|err| Self::map_err("inserting library_folder", err))?;

            Ok(LibraryFolderRecord {
                id,
                path: path_str,
                label,
                added_at: now,
                enabled: true,
            })
        })
    }

    pub fn remove_library_folder(&self, raw_path: &str) -> AppResult<bool> {
        let normalized = normalize_media_path(raw_path)?;
        let path_str = normalized.to_string_lossy().to_string();
        self.with_conn(|conn, _| {
            let deleted = conn
                .execute(
                    "DELETE FROM library_folders WHERE LOWER(path) = LOWER(?1);",
                    [&path_str],
                )
                .map_err(|err| Self::map_err("removing library_folder", err))?;
            Ok(deleted > 0)
        })
    }

    pub fn get_video_cache_map(&self) -> AppResult<HashMap<String, VideoCacheEntry>> {
        self.with_conn(|conn, _| {
            let mut stmt = conn
                .prepare_cached(
                    "SELECT path, file_size, modified_at, duration, width, height,
                            video_codec, audio_codec, fps, thumbnail_key, thumbnail_path, updated_at
                     FROM video_cache;",
                )
                .map_err(|err| Self::map_err("preparing get_video_cache_map", err))?;
            let rows = stmt
                .query_map([], |row| {
                    Ok(VideoCacheEntry {
                        path: row.get(0)?,
                        file_size: row.get(1)?,
                        modified_at: row.get(2)?,
                        duration: row.get(3)?,
                        width: row.get(4)?,
                        height: row.get(5)?,
                        video_codec: row.get(6)?,
                        audio_codec: row.get(7)?,
                        fps: row.get(8)?,
                        thumbnail_key: row.get(9)?,
                        thumbnail_path: row.get(10)?,
                        updated_at: row.get(11)?,
                    })
                })
                .map_err(|err| Self::map_err("querying video_cache", err))?;

            let mut map = HashMap::new();
            for row in rows {
                let entry = row.map_err(|err| Self::map_err("reading video_cache row", err))?;
                map.insert(entry.path.to_lowercase(), entry);
            }
            Ok(map)
        })
    }

    pub fn upsert_video_cache(&self, entry: &VideoCacheEntry) -> AppResult<()> {
        let normalized = normalize_media_path(&entry.path)?;
        let norm_str = normalized.to_string_lossy().to_string();
        self.with_conn(|conn, _| {
            let mut stmt = conn
                .prepare_cached(
                    "INSERT INTO video_cache (
                       path, file_size, modified_at, duration, width, height,
                       video_codec, audio_codec, fps, thumbnail_key, thumbnail_path, updated_at
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                     ON CONFLICT(path) DO UPDATE SET
                       file_size = excluded.file_size,
                       modified_at = excluded.modified_at,
                       duration = COALESCE(excluded.duration, video_cache.duration),
                       width = COALESCE(excluded.width, video_cache.width),
                       height = COALESCE(excluded.height, video_cache.height),
                       video_codec = COALESCE(excluded.video_codec, video_cache.video_codec),
                       audio_codec = COALESCE(excluded.audio_codec, video_cache.audio_codec),
                       fps = COALESCE(excluded.fps, video_cache.fps),
                       thumbnail_key = COALESCE(excluded.thumbnail_key, video_cache.thumbnail_key),
                       thumbnail_path = COALESCE(excluded.thumbnail_path, video_cache.thumbnail_path),
                       updated_at = excluded.updated_at;",
                )
                .map_err(|err| Self::map_err("preparing upsert_video_cache", err))?;
            stmt.execute(params![
                norm_str,
                entry.file_size,
                entry.modified_at,
                entry.duration,
                entry.width,
                entry.height,
                entry.video_codec,
                entry.audio_codec,
                entry.fps,
                entry.thumbnail_key,
                entry.thumbnail_path,
                entry.updated_at,
            ])
            .map_err(|err| Self::map_err("executing upsert_video_cache", err))?;
            Ok(())
        })
    }

    pub fn remove_watch_history(&self, path: &str) -> AppResult<()> {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        self.with_conn(|conn, _| {
            conn.execute("DELETE FROM watch_history WHERE path = ?1;", [trimmed])
                .map_err(|err| Self::map_err("deleting watch_history row", err))?;
            conn.execute(
                "UPDATE media SET last_opened = 0, last_position = 0 WHERE file_path = ?1;",
                [trimmed],
            )
            .map_err(|err| Self::map_err("clearing media last_opened", err))?;
            Ok(())
        })
    }

    pub fn clear_watch_history(&self) -> AppResult<()> {
        self.with_conn(|conn, _| {
            conn.execute("DELETE FROM watch_history;", [])
                .map_err(|err| Self::map_err("clearing watch_history", err))?;
            conn.execute("UPDATE media SET last_opened = 0, last_position = 0;", [])
                .map_err(|err| Self::map_err("clearing media last_opened all", err))?;
            Ok(())
        })
    }

    pub fn get_watch_history_map(&self) -> AppResult<HashMap<String, WatchHistoryEntry>> {
        self.with_conn(|conn, _| {
            let mut stmt = conn
                .prepare_cached(
                    "SELECT path, file_name, position, duration, last_played_at, watch_count, is_watched
                     FROM watch_history;",
                )
                .map_err(|err| Self::map_err("preparing get_watch_history_map", err))?;
            let rows = stmt
                .query_map([], |row| {
                    Ok(WatchHistoryEntry {
                        path: row.get(0)?,
                        file_name: row.get(1)?,
                        position: row.get(2)?,
                        duration: row.get(3)?,
                        last_played_at: row.get(4)?,
                        watch_count: row.get(5)?,
                        is_watched: row.get::<_, i64>(6)? != 0,
                    })
                })
                .map_err(|err| Self::map_err("querying watch_history", err))?;

            let mut map = HashMap::new();
            for row in rows {
                let entry = row.map_err(|err| Self::map_err("reading watch_history row", err))?;
                map.insert(entry.path.to_lowercase(), entry);
            }
            Ok(map)
        })
    }

    pub fn prune_missing_files(
        &self,
        existing_paths: Option<&HashSet<String>>,
        thumbnails_dir: &Path,
    ) -> AppResult<PruneReport> {
        let canonical_thumb_dir = std::fs::canonicalize(thumbnails_dir).ok();

        let (cache_rows, history_rows, media_rows, active_roots): (
            Vec<(String, Option<String>, Option<String>)>,
            Vec<String>,
            Vec<(String, String, Option<String>)>,
            Vec<String>,
        ) = self.with_conn(|conn, _| {
            let cache_rows = {
                let mut stmt = conn
                    .prepare_cached("SELECT path, thumbnail_key, thumbnail_path FROM video_cache;")
                    .map_err(|err| Self::map_err("querying video_cache for prune", err))?;
                let rows = stmt
                    .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                    .map_err(|err| Self::map_err("mapping video_cache for prune", err))?;
                rows.collect::<Result<Vec<_>, _>>()
                    .map_err(|err| Self::map_err("collecting video_cache for prune", err))?
            };

            let history_rows = {
                let mut stmt = conn
                    .prepare_cached("SELECT path FROM watch_history;")
                    .map_err(|err| Self::map_err("querying watch_history for prune", err))?;
                let rows = stmt
                    .query_map([], |r| r.get(0))
                    .map_err(|err| Self::map_err("mapping watch_history for prune", err))?;
                rows.collect::<Result<Vec<_>, _>>()
                    .map_err(|err| Self::map_err("collecting watch_history for prune", err))?
            };

            let media_rows = {
                let mut stmt = conn
                    .prepare_cached(
                        "SELECT m.id, m.file_path, m.thumbnail_key
                         FROM media m
                         LEFT JOIN playlist_items pi ON pi.media_id = m.id
                         WHERE pi.id IS NULL;",
                    )
                    .map_err(|err| Self::map_err("querying unreferenced media for prune", err))?;
                let rows = stmt
                    .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                    .map_err(|err| Self::map_err("mapping unreferenced media for prune", err))?;
                rows.collect::<Result<Vec<_>, _>>()
                    .map_err(|err| Self::map_err("collecting unreferenced media for prune", err))?
            };

            let active_roots = {
                let mut stmt = conn
                    .prepare_cached("SELECT path FROM library_folders WHERE enabled = 1;")
                    .map_err(|err| Self::map_err("querying active roots for prune", err))?;
                let rows = stmt
                    .query_map([], |r| r.get::<_, String>(0))
                    .map_err(|err| Self::map_err("mapping active roots for prune", err))?;
                rows.collect::<Result<Vec<_>, _>>()
                    .map_err(|err| Self::map_err("collecting active roots for prune", err))?
            };

            Ok((cache_rows, history_rows, media_rows, active_roots))
        })?;

        let is_under_active_root = |path_lower: &str| -> bool {
            if active_roots.is_empty() {
                return false;
            }
            active_roots.iter().any(|root| {
                let r = root.to_lowercase();
                let prefix = if r.ends_with('\\') || r.ends_with('/') {
                    r
                } else {
                    format!("{r}\\")
                };
                path_lower.starts_with(&prefix)
            })
        };

        let should_prune_cache_path = |raw_path: &str| -> bool {
            if is_network_url(raw_path) {
                return false;
            }
            let lower = raw_path.to_lowercase();
            if let Some(existing) = existing_paths {
                if !existing.contains(&lower) {
                    return true;
                }
            } else if !is_under_active_root(&lower) {
                return true;
            }
            !Path::new(raw_path).exists()
        };

        let should_prune_history_path = |raw_path: &str| -> bool {
            if is_network_url(raw_path) {
                return false;
            }
            !Path::new(raw_path).exists()
        };

        let mut cache_to_delete: Vec<String> = Vec::new();
        let mut thumbs_to_delete: Vec<PathBuf> = Vec::new();

        for (path, thumb_key, thumb_path) in cache_rows {
            if should_prune_cache_path(&path) {
                cache_to_delete.push(path);
                if let Some(tp) = thumb_path {
                    thumbs_to_delete.push(PathBuf::from(tp));
                }
                if let Some(tk) = thumb_key {
                    if crate::metadata::is_valid_thumbnail_key(&tk) {
                        thumbs_to_delete.push(thumbnails_dir.join(format!("{}.jpg", tk.to_ascii_lowercase())));
                    }
                }
            }
        }

        let history_to_delete: Vec<String> = history_rows
            .into_iter()
            .filter(|p| should_prune_history_path(p))
            .collect();

        let mut media_to_delete: Vec<String> = Vec::new();
        for (id, file_path, thumb_key) in media_rows {
            if should_prune_history_path(&file_path) {
                media_to_delete.push(id);
                if let Some(tk) = thumb_key {
                    if crate::metadata::is_valid_thumbnail_key(&tk) {
                        thumbs_to_delete.push(thumbnails_dir.join(format!("{}.jpg", tk.to_ascii_lowercase())));
                    }
                }
            }
        }

        let mut pruned_thumbnails = 0usize;
        if let Some(ref canon_dir) = canonical_thumb_dir {
            let mut seen = HashSet::new();
            for candidate in thumbs_to_delete {
                if !seen.insert(candidate.clone()) {
                    continue;
                }
                if let Ok(canon_file) = std::fs::canonicalize(&candidate) {
                    if canon_file.starts_with(canon_dir) && canon_file.is_file() {
                        if std::fs::remove_file(&canon_file).is_ok() {
                            pruned_thumbnails += 1;
                        }
                    }
                }
            }
        }

        let pruned_cache = cache_to_delete.len();
        let pruned_history = history_to_delete.len() + media_to_delete.len();

        if !cache_to_delete.is_empty() || !history_to_delete.is_empty() || !media_to_delete.is_empty() {
            self.with_conn(|conn, _| {
                let tx = conn
                    .transaction()
                    .map_err(|err| Self::map_err("starting prune tx", err))?;
                for p in &cache_to_delete {
                    tx.execute("DELETE FROM video_cache WHERE path = ?1;", [p])
                        .map_err(|err| Self::map_err("deleting pruned video_cache", err))?;
                }
                for p in &history_to_delete {
                    tx.execute("DELETE FROM watch_history WHERE path = ?1;", [p])
                        .map_err(|err| Self::map_err("deleting pruned watch_history", err))?;
                }
                for id in &media_to_delete {
                    tx.execute("DELETE FROM media WHERE id = ?1;", [id])
                        .map_err(|err| Self::map_err("deleting pruned media", err))?;
                }
                tx.commit()
                    .map_err(|err| Self::map_err("committing prune tx", err))?;
                Ok(())
            })?;
        }

        Ok(PruneReport {
            pruned_cache,
            pruned_thumbnails,
            pruned_history,
        })
    }

    // --- Playlist Operations ---

    pub fn create_playlist(&self, name: &str) -> AppResult<PlaylistRecord> {
        let clean_name = validate_non_empty_arg(name, "name")?.to_string();
        let id = Uuid::new_v4().to_string();
        let now = current_epoch_millis();

        self.with_conn(|conn, _| {
            let mut stmt = conn
                .prepare_cached(
                    "INSERT INTO playlists (id, name, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4);",
                )
                .map_err(|err| Self::map_err("preparing create_playlist", err))?;
            stmt.execute(params![id, clean_name, now, now])
                .map_err(|err| Self::map_err("executing create_playlist", err))?;

            Ok(PlaylistRecord {
                id,
                name: clean_name,
                created_at: now,
                updated_at: now,
                item_count: 0,
            })
        })
    }

    fn query_playlist_by_id_raw(conn: &Connection, id: &str) -> AppResult<Option<PlaylistRecord>> {
        let sql = "SELECT p.id, p.name, p.created_at, p.updated_at,
                          (SELECT COUNT(*) FROM playlist_items WHERE playlist_id = p.id) AS item_count
                   FROM playlists p
                   WHERE p.id = ?1;";
        let mut stmt = conn
            .prepare_cached(sql)
            .map_err(|err| Self::map_err("preparing get_playlist_by_id", err))?;
        stmt.query_row([id], |row| {
            Ok(PlaylistRecord {
                id: row.get::<_, Option<String>>(0)?.unwrap_or_default(),
                name: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
                created_at: row.get(2)?,
                updated_at: row.get(3)?,
                item_count: row.get(4)?,
            })
        })
        .optional()
        .map_err(|err| Self::map_err("executing get_playlist_by_id", err))
    }

    pub fn rename_playlist(&self, id: &str, name: &str) -> AppResult<Option<PlaylistRecord>> {
        let clean_id = validate_non_empty_arg(id, "id")?.to_string();
        let clean_name = validate_non_empty_arg(name, "name")?.to_string();
        let now = current_epoch_millis();

        self.with_conn(|conn, _| {
            let mut stmt = conn
                .prepare_cached("UPDATE playlists SET name = ?1, updated_at = ?2 WHERE id = ?3;")
                .map_err(|err| Self::map_err("preparing rename_playlist", err))?;
            let updated = stmt
                .execute(params![clean_name, now, clean_id])
                .map_err(|err| Self::map_err("executing rename_playlist", err))?;
            if updated == 0 {
                return Ok(None);
            }
            Self::query_playlist_by_id_raw(conn, &clean_id)
        })
    }

    pub fn delete_playlist(&self, id: &str) -> AppResult<bool> {
        let clean_id = validate_non_empty_arg(id, "id")?.to_string();
        self.with_conn(|conn, _| {
            let tx = conn
                .transaction()
                .map_err(|err| Self::map_err("starting delete_playlist tx", err))?;
            tx.execute(
                "DELETE FROM playlist_items WHERE playlist_id = ?1;",
                [&clean_id],
            )
            .map_err(|err| Self::map_err("removing playlist_items", err))?;
            let deleted = tx
                .execute("DELETE FROM playlists WHERE id = ?1;", [&clean_id])
                .map_err(|err| Self::map_err("removing playlist", err))?;
            tx.commit()
                .map_err(|err| Self::map_err("committing delete_playlist tx", err))?;
            Ok(deleted > 0)
        })
    }

    pub fn get_playlist_by_id(&self, id: &str) -> AppResult<Option<PlaylistRecord>> {
        let clean_id = validate_non_empty_arg(id, "id")?.to_string();
        self.with_conn(|conn, _| Self::query_playlist_by_id_raw(conn, &clean_id))
    }

    pub fn get_playlists(&self) -> AppResult<Vec<PlaylistRecord>> {
        self.with_conn(|conn, _| {
            let sql = "SELECT p.id, p.name, p.created_at, p.updated_at,
                              (SELECT COUNT(*) FROM playlist_items WHERE playlist_id = p.id) AS item_count
                       FROM playlists p
                       ORDER BY p.updated_at DESC, p.created_at DESC;";
            let mut stmt = conn
                .prepare_cached(sql)
                .map_err(|err| Self::map_err("preparing get_playlists", err))?;
            let rows = stmt
                .query_map([], |row| {
                    Ok(PlaylistRecord {
                        id: row.get::<_, Option<String>>(0)?.unwrap_or_default(),
                        name: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
                        created_at: row.get(2)?,
                        updated_at: row.get(3)?,
                        item_count: row.get(4)?,
                    })
                })
                .map_err(|err| Self::map_err("executing get_playlists", err))?
                .collect::<Result<Vec<PlaylistRecord>, _>>()
                .map_err(|err| Self::map_err("reading playlist rows", err))?;
            Ok(rows)
        })
    }

    pub fn get_playlist_with_items(&self, id: &str) -> AppResult<Option<PlaylistWithItems>> {
        let clean_id = validate_non_empty_arg(id, "id")?.to_string();
        let mut details = self.with_conn(|conn, _| {
            let Some(mut playlist) = Self::query_playlist_by_id_raw(conn, &clean_id)? else {
                return Ok(None);
            };
            let sql = "SELECT pi.id, pi.playlist_id, pi.media_id, pi.sort_order, pi.added_at,
                        m.id, m.file_path, m.file_name, m.duration, m.file_size, m.last_modified,
                        m.first_added, m.last_opened, m.last_position, m.video_width, m.video_height,
                        m.video_codec, m.audio_codec, m.fps, m.thumbnail_key
                 FROM playlist_items pi
                 JOIN media m ON pi.media_id = m.id
                 WHERE pi.playlist_id = ?1
                 ORDER BY pi.sort_order ASC, pi.added_at ASC;";
            let mut stmt = conn
                .prepare_cached(sql)
                .map_err(|err| Self::map_err("preparing get_playlist_with_items", err))?;
            let items = stmt
                .query_map([&clean_id], |row| {
                    Ok(PlaylistItemRecord {
                        id: row.get::<_, Option<String>>(0)?.unwrap_or_default(),
                        playlist_id: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
                        media_id: row.get::<_, Option<String>>(2)?.unwrap_or_default(),
                        sort_order: row.get(3)?,
                        added_at: row.get(4)?,
                        media: Self::row_to_media_raw(row, 5)?,
                    })
                })
                .map_err(|err| Self::map_err("executing get_playlist_with_items", err))?
                .collect::<Result<Vec<PlaylistItemRecord>, _>>()
                .map_err(|err| Self::map_err("reading playlist items", err))?;

            playlist.item_count = items.len() as i64;
            Ok(Some(PlaylistWithItems { playlist, items }))
        })?;

        if let Some(ref mut d) = details {
            for item in &mut d.items {
                Self::populate_missing_flag(&mut item.media);
            }
        }
        Ok(details)
    }

    pub fn add_items_to_playlist(
        &self,
        playlist_id: &str,
        media_ids: &[String],
    ) -> AppResult<usize> {
        let clean_playlist = validate_non_empty_arg(playlist_id, "playlistId")?.to_string();
        if media_ids.is_empty() {
            return Err(AppError::InvalidInput(
                "mediaIds cannot be empty".to_string(),
            ));
        }
        let now = current_epoch_millis();

        self.with_conn(|conn, _| {
            let tx = conn
                .transaction()
                .map_err(|err| Self::map_err("starting add_items_to_playlist tx", err))?;

            if Self::query_playlist_by_id_raw(&tx, &clean_playlist)?.is_none() {
                return Err(AppError::ValidationFailed(format!(
                    "Playlist does not exist: {clean_playlist}"
                )));
            }

            let max_sort: Option<i64> = tx
                .query_row(
                    "SELECT MAX(sort_order) FROM playlist_items WHERE playlist_id = ?1;",
                    [&clean_playlist],
                    |row| row.get(0),
                )
                .map_err(|err| Self::map_err("querying max sort_order", err))?;
            let mut next_sort = max_sort.unwrap_or(-1);
            let mut inserted = 0usize;

            {
                let mut stmt = tx
                    .prepare_cached(
                        "INSERT OR IGNORE INTO playlist_items (id, playlist_id, media_id, sort_order, added_at)
                         VALUES (?1, ?2, ?3, ?4, ?5);",
                    )
                    .map_err(|err| Self::map_err("preparing insert playlist_item", err))?;

                for raw_media_id in media_ids {
                    let clean_media_id = validate_non_empty_arg(raw_media_id, "mediaId")?.to_string();
                    next_sort += 1;
                    let item_id = Uuid::new_v4().to_string();
                    let changed = stmt
                        .execute(params![
                            item_id,
                            clean_playlist,
                            clean_media_id,
                            next_sort,
                            now
                        ])
                        .map_err(|err| Self::map_err("inserting playlist_item", err))?;
                    inserted += changed;
                }
            }

            tx.execute(
                "UPDATE playlists SET updated_at = ?1 WHERE id = ?2;",
                params![now, clean_playlist],
            )
            .map_err(|err| Self::map_err("touching playlist updated_at", err))?;

            tx.commit()
                .map_err(|err| Self::map_err("committing add_items_to_playlist tx", err))?;
            Ok(inserted)
        })
    }

    pub fn add_files_to_playlist(
        &self,
        playlist_id: &str,
        file_paths: &[String],
    ) -> AppResult<AddFilesToPlaylistResult> {
        let clean_playlist = validate_non_empty_arg(playlist_id, "playlistId")?.to_string();
        if file_paths.is_empty() {
            return Ok(AddFilesToPlaylistResult {
                added_count: 0,
                media_records: Vec::new(),
            });
        }

        let mut media_records = Vec::new();
        let mut media_ids = Vec::new();

        for raw in file_paths {
            let Ok(normalized) = normalize_media_path(raw) else {
                continue;
            };
            if !normalized.is_file() {
                continue;
            }
            let rec = self.add_or_update_media(&normalized.to_string_lossy(), None)?;
            media_ids.push(rec.id.clone());
            media_records.push(rec);
        }

        if media_ids.is_empty() {
            return Ok(AddFilesToPlaylistResult {
                added_count: 0,
                media_records: Vec::new(),
            });
        }

        let added = self.add_items_to_playlist(&clean_playlist, &media_ids)?;
        Ok(AddFilesToPlaylistResult {
            added_count: added,
            media_records,
        })
    }

    pub fn remove_item_from_playlist(&self, playlist_id: &str, media_id: &str) -> AppResult<bool> {
        let clean_playlist = validate_non_empty_arg(playlist_id, "playlistId")?.to_string();
        let clean_media = validate_non_empty_arg(media_id, "mediaId")?.to_string();
        let now = current_epoch_millis();

        self.with_conn(|conn, _| {
            let tx = conn
                .transaction()
                .map_err(|err| Self::map_err("starting remove_item_from_playlist tx", err))?;
            let deleted = tx
                .execute(
                    "DELETE FROM playlist_items WHERE playlist_id = ?1 AND media_id = ?2;",
                    params![clean_playlist, clean_media],
                )
                .map_err(|err| Self::map_err("deleting playlist item", err))?;
            tx.execute(
                "UPDATE playlists SET updated_at = ?1 WHERE id = ?2;",
                params![now, clean_playlist],
            )
            .map_err(|err| Self::map_err("updating playlist timestamp", err))?;
            tx.commit()
                .map_err(|err| Self::map_err("committing remove_item_from_playlist tx", err))?;
            Ok(deleted > 0)
        })
    }

    pub fn reorder_playlist_items(
        &self,
        playlist_id: &str,
        media_ids: &[String],
    ) -> AppResult<bool> {
        let clean_playlist = validate_non_empty_arg(playlist_id, "playlistId")?.to_string();
        let now = current_epoch_millis();

        self.with_conn(|conn, _| {
            let tx = conn
                .transaction()
                .map_err(|err| Self::map_err("starting reorder_playlist_items tx", err))?;

            if Self::query_playlist_by_id_raw(&tx, &clean_playlist)?.is_none() {
                return Err(AppError::ValidationFailed(format!(
                    "Playlist does not exist: {clean_playlist}"
                )));
            }

            {
                let mut stmt = tx
                    .prepare_cached(
                        "UPDATE playlist_items SET sort_order = ?1 WHERE playlist_id = ?2 AND media_id = ?3;",
                    )
                    .map_err(|err| Self::map_err("preparing reorder stmt", err))?;
                for (idx, raw_media_id) in media_ids.iter().enumerate() {
                    let clean_media_id = validate_non_empty_arg(raw_media_id, "mediaId")?.to_string();
                    stmt.execute(params![idx as i64, clean_playlist, clean_media_id])
                        .map_err(|err| Self::map_err("executing reorder stmt", err))?;
                }
            }

            tx.execute(
                "UPDATE playlists SET updated_at = ?1 WHERE id = ?2;",
                params![now, clean_playlist],
            )
            .map_err(|err| Self::map_err("updating playlist timestamp after reorder", err))?;

            tx.commit()
                .map_err(|err| Self::map_err("committing reorder_playlist_items tx", err))?;
            Ok(true)
        })
    }

    // --- Settings Operations ---

    pub fn get_setting(&self, key: &str) -> AppResult<Option<String>> {
        let clean_key = validate_non_empty_arg(key, "key")?.to_string();
        self.with_conn(|conn, _| {
            let mut stmt = conn
                .prepare_cached("SELECT value FROM app_settings WHERE key = ?1;")
                .map_err(|err| Self::map_err("preparing get_setting", err))?;
            stmt.query_row([&clean_key], |row| row.get::<_, String>(0))
                .optional()
                .map_err(|err| Self::map_err("executing get_setting", err))
        })
    }

    fn upsert_setting_tx(tx: &Transaction<'_>, key: &str, value: &str, now: i64) -> AppResult<()> {
        let mut stmt = tx
            .prepare_cached(
                "INSERT INTO app_settings (key, value, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at;",
            )
            .map_err(|err| Self::map_err("preparing set_setting", err))?;
        stmt.execute(params![key, value, now])
            .map_err(|err| Self::map_err("executing set_setting", err))?;
        Ok(())
    }

    pub fn set_setting(&self, key: &str, value: &str) -> AppResult<bool> {
        let clean_key = validate_non_empty_arg(key, "key")?.to_string();
        let now = current_epoch_millis();
        self.with_conn(|conn, _| {
            let tx = conn
                .transaction()
                .map_err(|err| Self::map_err("starting set_setting tx", err))?;
            Self::upsert_setting_tx(&tx, &clean_key, value, now)?;
            tx.commit()
                .map_err(|err| Self::map_err("committing set_setting tx", err))?;
            Ok(true)
        })
    }

    pub fn get_all_settings(&self) -> AppResult<BTreeMap<String, String>> {
        self.with_conn(|conn, _| {
            let mut stmt = conn
                .prepare_cached("SELECT key, value FROM app_settings ORDER BY key ASC;")
                .map_err(|err| Self::map_err("preparing get_all_settings", err))?;
            let rows = stmt
                .query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(|err| Self::map_err("executing get_all_settings", err))?;
            let mut map = BTreeMap::new();
            for pair in rows {
                let (k, v) = pair.map_err(|err| Self::map_err("reading setting pair", err))?;
                map.insert(k, v);
            }
            Ok(map)
        })
    }

    pub fn set_all_settings(&self, settings: &BTreeMap<String, String>) -> AppResult<usize> {
        let now = current_epoch_millis();
        for key in settings.keys() {
            validate_non_empty_arg(key, "setting key")?;
        }
        self.with_conn(|conn, _| {
            let tx = conn
                .transaction()
                .map_err(|err| Self::map_err("starting set_all_settings tx", err))?;
            for (k, v) in settings {
                Self::upsert_setting_tx(&tx, k, v, now)?;
            }
            tx.commit()
                .map_err(|err| Self::map_err("committing set_all_settings tx", err))?;
            Ok(settings.len())
        })
    }

    pub fn reset_settings(&self) -> AppResult<usize> {
        self.with_conn(|conn, _| {
            let tx = conn
                .transaction()
                .map_err(|err| Self::map_err("starting reset_settings tx", err))?;
            let deleted = tx
                .execute("DELETE FROM app_settings;", [])
                .map_err(|err| Self::map_err("executing reset_settings", err))?;
            tx.commit()
                .map_err(|err| Self::map_err("committing reset_settings tx", err))?;
            Ok(deleted)
        })
    }

    pub fn export_settings_json(&self, app_version: &str) -> AppResult<String> {
        let raw_settings = self.get_all_settings()?;
        let mut settings_obj = Map::new();
        for (k, v) in raw_settings {
            settings_obj.insert(k, Value::String(v));
        }
        let payload = serde_json::json!({
            "app": "Nosved Player Desktop",
            "version": app_version,
            "exportedAt": current_epoch_millis(),
            "settings": settings_obj,
        });
        serde_json::to_string_pretty(&payload)
            .map_err(|err| AppError::Internal(format!("Failed to serialize settings JSON: {err}")))
    }

    pub fn import_settings_json(&self, raw_json: &str) -> AppResult<BTreeMap<String, String>> {
        let parsed: Value = serde_json::from_str(raw_json)
            .map_err(|err| AppError::InvalidInput(format!("Invalid settings JSON: {err}")))?;
        let obj = parsed
            .as_object()
            .ok_or_else(|| AppError::InvalidInput("Settings JSON must be an object".to_string()))?;

        let source_map = if let Some(inner) = obj.get("settings") {
            inner.as_object().ok_or_else(|| {
                AppError::InvalidInput("settings field must be a JSON object".to_string())
            })?
        } else {
            obj
        };

        let mut clean: BTreeMap<String, String> = BTreeMap::new();
        for (k, v) in source_map {
            let key = validate_non_empty_arg(k, "setting key")?.to_string();
            let serialized = match v {
                Value::String(s) => s.clone(),
                Value::Bool(b) => b.to_string(),
                Value::Number(n) => n.to_string(),
                Value::Null => continue,
                Value::Array(_) | Value::Object(_) => {
                    return Err(AppError::InvalidInput(format!(
                        "Unsupported non-scalar value for setting '{key}'"
                    )));
                }
            };
            clean.insert(key, serialized);
        }

        self.set_all_settings(&clean)?;
        self.get_all_settings()
    }

    // --- Backup & Recovery ---

    pub fn create_backup(&self, dest_path: Option<&Path>) -> AppResult<DatabaseBackupInfo> {
        self.with_conn(|conn, db_path_opt| {
            let source_path = db_path_opt.as_ref().ok_or_else(|| {
                AppError::InvalidInput(
                    "Cannot create automatic disk backup for in-memory database without destination path"
                        .to_string(),
                )
            });

            let target = match dest_path {
                Some(p) => p.to_path_buf(),
                None => {
                    let src = source_path.as_ref().map_err(|e| (*e).clone())?;
                    let backup_dir = src
                        .parent()
                        .unwrap_or_else(|| Path::new("."))
                        .join("backups");
                    backup_dir.join(format!("nosved_media_{}.bak.db", current_epoch_millis()))
                }
            };

            let version = get_current_migration_version(conn)?;
            let size_bytes = Self::run_online_backup(conn, &target)?;
            Ok(DatabaseBackupInfo {
                backup_path: target.to_string_lossy().to_string(),
                source_path: db_path_opt
                    .as_ref()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_else(|| ":memory:".to_string()),
                size_bytes,
                schema_version: version,
                created_at_ms: current_epoch_millis(),
            })
        })
    }

    pub fn restore_from_backup(&self, backup_path: &Path) -> AppResult<DatabaseStatusSnapshot> {
        self.ensure_active()?;
        let _backup_ver = validate_sqlite_file(backup_path)?;

        let target_path = {
            let mut guard = self.inner.lock().map_err(|_| {
                AppError::Internal("MediaDatabaseService mutex poisoned".to_string())
            })?;

            if guard.is_memory {
                let src_conn = Connection::open(backup_path)
                    .map_err(|err| Self::map_err("opening backup for in-memory restore", err))?;
                let mut mem_conn = Connection::open_in_memory()
                    .map_err(|err| Self::map_err("recreating in-memory connection", err))?;
                {
                    let backup = rusqlite::backup::Backup::new(&src_conn, &mut mem_conn)
                        .map_err(|err| Self::map_err("preparing in-memory restore", err))?;
                    backup
                        .run_to_completion(64, Duration::from_millis(5), None)
                        .map_err(|err| Self::map_err("restoring in-memory database", err))?;
                }
                let _ = src_conn.close();
                let fk = Self::configure_connection(&mem_conn)?;
                let ver = get_current_migration_version(&mem_conn)?;
                guard.conn = Some(mem_conn);
                guard.schema_version = ver;
                guard.foreign_keys_enabled = fk;
                return self.get_status_from_locked(&guard);
            }

            let target = match &guard.db_path {
                Some(p) => p.clone(),
                None => resolve_default_db_path()?,
            };

            if let Some(conn) = guard.conn.take() {
                conn.close().map_err(|(_, err)| {
                    Self::map_err("closing connection prior to restore", err)
                })?;
            }

            if target.exists() {
                let archive_dir = target
                    .parent()
                    .unwrap_or_else(|| Path::new("."))
                    .join("backups");
                std::fs::create_dir_all(&archive_dir).map_err(|err| {
                    AppError::Internal(format!("Failed to create pre-restore backup dir: {err}"))
                })?;
                let archive_path = archive_dir.join(format!(
                    "nosved_media_pre_restore_{}.bak.db",
                    current_epoch_millis()
                ));
                let _ = std::fs::copy(&target, &archive_path);
            }

            std::fs::copy(backup_path, &target).map_err(|err| {
                AppError::Internal(format!("Failed to copy backup into database path: {err}"))
            })?;
            target
        };

        // Re-open with standard integrity + migration verification.
        {
            let mut guard = self.inner.lock().map_err(|_| {
                AppError::Internal("MediaDatabaseService mutex poisoned".to_string())
            })?;
            guard.db_path = Some(target_path);
        }
        self.open_internal()?;
        self.get_status()
    }

    fn get_status_from_locked(&self, guard: &DbInner) -> AppResult<DatabaseStatusSnapshot> {
        let conn = guard
            .conn
            .as_ref()
            .ok_or_else(|| AppError::NotInitialized("SQLite connection is closed".to_string()))?;
        let schema_version = get_current_migration_version(conn)?;
        let media_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM media;", [], |r| r.get(0))
            .map_err(|err| Self::map_err("counting media", err))?;
        let playlist_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM playlists;", [], |r| r.get(0))
            .map_err(|err| Self::map_err("counting playlists", err))?;
        let settings_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM app_settings;", [], |r| r.get(0))
            .map_err(|err| Self::map_err("counting app_settings", err))?;
        Ok(DatabaseStatusSnapshot {
            initialized: true,
            db_path: guard
                .db_path
                .as_ref()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| ":memory:".to_string()),
            schema_version,
            media_count,
            playlist_count,
            settings_count,
            integrity_ok: verify_schema_and_integrity(conn).is_ok(),
            foreign_keys_enabled: guard.foreign_keys_enabled,
        })
    }
}

impl Default for MediaDatabaseService {
    fn default() -> Self {
        Self::new()
    }
}

impl ManagedService for MediaDatabaseService {
    fn name(&self) -> &'static str {
        "database"
    }

    fn initialize(&self) -> AppResult<()> {
        if self.active.swap(true, Ordering::SeqCst) {
            return Err(AppError::AlreadyInitialized(
                "MediaDatabaseService is already initialized".to_string(),
            ));
        }
        if let Err(err) = self.open_internal() {
            self.active.store(false, Ordering::SeqCst);
            return Err(err);
        }
        Ok(())
    }

    fn shutdown(&self) -> AppResult<()> {
        self.active.store(false, Ordering::SeqCst);
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("MediaDatabaseService mutex poisoned".to_string()))?;
        if let Some(conn) = guard.conn.take() {
            conn.close()
                .map_err(|(_, err)| Self::map_err("closing SQLite database on shutdown", err))?;
        }
        Ok(())
    }

    fn is_active(&self) -> bool {
        if self.active.load(Ordering::SeqCst) {
            return true;
        }
        self.inner
            .lock()
            .map(|guard| guard.conn.is_some())
            .unwrap_or(false)
    }
}

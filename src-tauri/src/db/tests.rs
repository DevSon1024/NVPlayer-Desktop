use rusqlite::{params, Connection};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::db::service::MediaDatabaseService;
use crate::db::{resolve_default_db_path, AddOrUpdateMediaMetadata, UpdateMediaMetadataInput};
use crate::errors::AppError;
use crate::services::ManagedService;

fn make_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "nosved_p5_{label}_{}_{}",
        std::process::id(),
        nanos
    ));
    fs::create_dir_all(&dir).expect("temp dir should be created");
    dir
}

/// Builds a faithful Electron V3 schema fixture matching `electron/database/media-db.ts` byte-for-byte.
fn seed_electron_v3_fixture(db_path: &PathBuf, real_media_file: &PathBuf) {
    let conn = Connection::open(db_path).expect("seed fixture open");
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS schema_migrations (
          version INTEGER PRIMARY KEY,
          applied_at INTEGER NOT NULL
        );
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
          video_height INTEGER,
          video_codec TEXT,
          audio_codec TEXT,
          fps REAL,
          thumbnail_key TEXT
        );
        CREATE INDEX IF NOT EXISTS idx_media_last_opened ON media(last_opened DESC);
        CREATE INDEX IF NOT EXISTS idx_media_file_path ON media(file_path);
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
        CREATE TABLE IF NOT EXISTS app_settings (
          key TEXT PRIMARY KEY,
          value TEXT NOT NULL,
          updated_at INTEGER NOT NULL
        );
        ",
    )
    .expect("seed DDL");

    // Preserve exact Electron migration timestamps
    conn.execute(
        "INSERT INTO schema_migrations (version, applied_at) VALUES (1, 1791744711922), (2, 1791781802661), (3, 1791793703157);",
        [],
    )
    .expect("seed migrations");

    let real_path_str = real_media_file.to_string_lossy().to_string();
    conn.execute(
        "INSERT INTO media (id, file_path, file_name, duration, file_size, last_modified, first_added, last_opened, last_position, video_width, video_height, video_codec, audio_codec, fps, thumbnail_key)
         VALUES (?1, ?2, ?3, 125.5, 4096, 1791744700000, 1791744710000, 1791744900000, 42.25, 1920, 1080, 'h264', 'aac', 60.0, 'thumb_abc123');",
        params!["electron-media-1", real_path_str, "sample_movie.mp4"],
    )
    .expect("seed real media");

    conn.execute(
        "INSERT INTO media (id, file_path, file_name, duration, file_size, last_modified, first_added, last_opened, last_position, video_width, video_height, video_codec, audio_codec, fps, thumbnail_key)
         VALUES (?1, ?2, ?3, 60.0, 2048, 1791744700000, 1791744710000, 1791744800000, 10.0, 1280, 720, 'hevc', 'opus', 30.0, 'thumb_missing');",
        params!["electron-media-missing", r"C:\does_not_exist\deleted_clip.mkv", "deleted_clip.mkv"],
    )
    .expect("seed missing media");

    conn.execute(
        "INSERT INTO playlists (id, name, created_at, updated_at) VALUES ('pl-1', 'Favorites', 1791781803000, 1791781900000);",
        [],
    )
    .expect("seed playlist");

    conn.execute(
        "INSERT INTO playlist_items (id, playlist_id, media_id, sort_order, added_at)
         VALUES ('pi-1', 'pl-1', 'electron-media-1', 0, 1791781804000),
                ('pi-2', 'pl-1', 'electron-media-missing', 1, 1791781805000);",
        [],
    )
    .expect("seed playlist_items");

    conn.execute(
        "INSERT INTO app_settings (key, value, updated_at)
         VALUES ('themeMode', 'dark', 1791793704000), ('isAmoledTheme', 'true', 1791793704000);",
        [],
    )
    .expect("seed settings");
}

#[test]
fn empty_database_initializes_v3_and_shuts_down_cleanly() {
    let dir = make_temp_dir("empty_init");
    let db_path = dir.join("nosved_media.db");

    let db = MediaDatabaseService::new_with_path(db_path.clone());
    db.initialize().expect("init empty DB");
    let status = db.get_status().expect("status succeeds");
    assert_eq!(status.schema_version, 3);
    assert!(status.integrity_ok);
    assert!(status.foreign_keys_enabled);
    assert_eq!(status.media_count, 0);

    db.shutdown().expect("clean shutdown succeeds");
    assert!(!db.is_active());
    assert!(matches!(db.get_status(), Err(AppError::NotInitialized(_))));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn opens_existing_electron_fixture_preserving_ids_paths_migrations_and_missing_flags() {
    let dir = make_temp_dir("electron_fixture");
    let db_path = dir.join("nosved_media.db");
    let existing_video = dir.join("sample_movie.mp4");
    fs::write(&existing_video, b"dummy video content").expect("write dummy video");

    seed_electron_v3_fixture(&db_path, &existing_video);

    let db = MediaDatabaseService::new_with_path(db_path.clone());
    db.initialize().expect("open Electron fixture succeeds");

    let status = db.get_status().expect("status succeeds");
    assert_eq!(status.schema_version, 3);
    assert_eq!(status.media_count, 2);
    assert_eq!(status.playlist_count, 1);
    assert_eq!(status.settings_count, 2);

    let all = db.get_all_media().expect("get_all_media succeeds");
    assert_eq!(all.len(), 2);

    let present = db
        .get_media_by_id("electron-media-1")
        .expect("lookup present")
        .expect("present exists");
    assert!(!present.is_missing);
    assert_eq!(present.last_position, Some(42.25));
    assert_eq!(present.thumbnail_key.as_deref(), Some("thumb_abc123"));

    let missing = db
        .get_media_by_id("electron-media-missing")
        .expect("lookup missing")
        .expect("missing exists");
    assert!(missing.is_missing);

    assert_eq!(
        db.get_setting("themeMode").unwrap().as_deref(),
        Some("dark")
    );
    assert_eq!(
        db.get_setting("isAmoledTheme").unwrap().as_deref(),
        Some("true")
    );

    let pl_details = db
        .get_playlist_with_items("pl-1")
        .unwrap()
        .expect("playlist details exist");
    assert_eq!(pl_details.playlist.name, "Favorites");
    assert_eq!(pl_details.items.len(), 2);
    assert_eq!(pl_details.items[0].media.id, "electron-media-1");
    assert!(pl_details.items[1].media.is_missing);

    db.shutdown().expect("shutdown succeeds");

    // Verify original Electron migration timestamps were untouched
    let raw = Connection::open(&db_path).expect("reopen raw");
    let applied_v1: i64 = raw
        .query_row(
            "SELECT applied_at FROM schema_migrations WHERE version = 1;",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(applied_v1, 1791744711922);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn migrates_v1_database_with_pre_migration_backup_without_losing_rows() {
    let dir = make_temp_dir("v1_upgrade");
    let db_path = dir.join("nosved_media.db");

    {
        let conn = Connection::open(&db_path).expect("create v1 DB");
        conn.execute_batch(
            "
            CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, applied_at INTEGER NOT NULL);
            CREATE TABLE media (
              id TEXT PRIMARY KEY, file_path TEXT UNIQUE NOT NULL, file_name TEXT NOT NULL,
              duration REAL, file_size INTEGER, last_modified INTEGER,
              first_added INTEGER NOT NULL, last_opened INTEGER NOT NULL, last_position REAL,
              video_width INTEGER, video_height INTEGER
            );
            INSERT INTO schema_migrations (version, applied_at) VALUES (1, 1700000000000);
            INSERT INTO media (id, file_path, file_name, duration, first_added, last_opened, last_position)
            VALUES ('legacy-1', 'C:\\videos\\legacy.mp4', 'legacy.mp4', 90.0, 1700000001000, 1700000002000, 15.0);
            ",
        )
        .expect("seed v1");
    }

    let db = MediaDatabaseService::new_with_path(db_path.clone());
    db.initialize().expect("v1 -> v3 upgrade succeeds");

    let status = db.get_status().unwrap();
    assert_eq!(status.schema_version, 3);
    let legacy = db
        .get_media_by_id("legacy-1")
        .unwrap()
        .expect("legacy record preserved");
    assert_eq!(legacy.last_position, Some(15.0));

    // Verify automatic pre-migration backup was created
    let backups: Vec<_> = fs::read_dir(dir.join("backups"))
        .expect("backups dir created")
        .filter_map(|e| e.ok())
        .collect();
    assert!(!backups.is_empty(), "pre-migration backup must exist");

    db.shutdown().unwrap();
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn duplicate_media_search_metadata_positions_and_persistence_across_reopen() {
    let dir = make_temp_dir("media_ops");
    let db_path = dir.join("nosved_media.db");
    let video_a = dir.join("Alpha_Clip.mp4");
    let video_b = dir.join("Beta_Trailer.mkv");
    fs::write(&video_a, b"aaaa").unwrap();
    fs::write(&video_b, b"bbbbbbbb").unwrap();

    {
        let db = MediaDatabaseService::new_with_path(db_path.clone());
        db.initialize().unwrap();

        let a1 = db
            .add_or_update_media(
                &video_a.to_string_lossy(),
                Some(AddOrUpdateMediaMetadata {
                    duration: Some(120.0),
                    video_width: Some(1920),
                    video_height: Some(1080),
                }),
            )
            .unwrap();

        // Duplicate normalized path (forward slashes + dot segment) must preserve ID and COALESCE fields
        let unnormalized = format!(
            "{}/./Alpha_Clip.mp4",
            dir.to_string_lossy().replace('\\', "/")
        );
        let a2 = db
            .add_or_update_media(
                &unnormalized,
                Some(AddOrUpdateMediaMetadata {
                    duration: None,
                    video_width: None,
                    video_height: None,
                }),
            )
            .unwrap();
        assert_eq!(a1.id, a2.id);
        assert_eq!(a2.duration, Some(120.0));
        assert_eq!(a2.video_width, Some(1920));

        let _b1 = db
            .add_or_update_media(&video_b.to_string_lossy(), None)
            .unwrap();

        assert!(db
            .update_media_metadata(
                &a1.id,
                UpdateMediaMetadataInput {
                    video_codec: Some("h264".to_string()),
                    audio_codec: Some("aac".to_string()),
                    fps: Some(24.0),
                    thumbnail_key: Some("sha_alpha".to_string()),
                    ..Default::default()
                }
            )
            .unwrap());

        assert!(db
            .update_playback_position(&video_a.to_string_lossy(), 67.5, Some(121.0))
            .unwrap());

        let hits = db.search_media("Alpha").unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, a1.id);

        let cleared = db.clear_all_thumbnail_keys().unwrap();
        assert_eq!(cleared, 2);

        db.shutdown().unwrap();
    }

    // Reopen and verify playback position persisted cleanly
    let db2 = MediaDatabaseService::new_with_path(db_path.clone());
    db2.initialize().unwrap();
    let reloaded = db2
        .get_media_by_path(&video_a.to_string_lossy())
        .unwrap()
        .expect("reloaded exists");
    assert_eq!(reloaded.last_position, Some(67.5));
    assert_eq!(reloaded.duration, Some(121.0));
    assert_eq!(reloaded.thumbnail_key, None);
    assert_eq!(reloaded.video_codec.as_deref(), Some("h264"));
    db2.shutdown().unwrap();

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn playlist_crud_reordering_foreign_keys_and_transaction_rollback() {
    let dir = make_temp_dir("playlist_tx");
    let db_path = dir.join("nosved_media.db");
    let v1 = dir.join("one.mp4");
    let v2 = dir.join("two.mp4");
    fs::write(&v1, b"1").unwrap();
    fs::write(&v2, b"2").unwrap();

    let db = MediaDatabaseService::new_with_path(db_path.clone());
    db.initialize().unwrap();

    let m1 = db.add_or_update_media(&v1.to_string_lossy(), None).unwrap();
    let m2 = db.add_or_update_media(&v2.to_string_lossy(), None).unwrap();

    let pl = db.create_playlist("Watch Later").unwrap();
    assert_eq!(pl.item_count, 0);

    let renamed = db
        .rename_playlist(&pl.id, "Weekend Queue")
        .unwrap()
        .unwrap();
    assert_eq!(renamed.name, "Weekend Queue");

    // Transaction rollback check: valid m1 + nonexistent FK media ID must roll back BOTH
    let rollback_res =
        db.add_items_to_playlist(&pl.id, &[m1.id.clone(), "nonexistent-media-id".to_string()]);
    assert!(matches!(rollback_res, Err(AppError::ValidationFailed(_))));
    let details_after_rollback = db.get_playlist_with_items(&pl.id).unwrap().unwrap();
    assert_eq!(
        details_after_rollback.items.len(),
        0,
        "failed foreign-key batch must roll back completely"
    );

    assert_eq!(
        db.add_items_to_playlist(&pl.id, &[m1.id.clone(), m2.id.clone()])
            .unwrap(),
        2
    );
    assert!(db
        .reorder_playlist_items(&pl.id, &[m2.id.clone(), m1.id.clone()])
        .unwrap());
    let reordered = db.get_playlist_with_items(&pl.id).unwrap().unwrap();
    assert_eq!(reordered.items[0].media_id, m2.id);
    assert_eq!(reordered.items[1].media_id, m1.id);

    assert!(db.remove_item_from_playlist(&pl.id, &m2.id).unwrap());
    assert_eq!(
        db.get_playlist_by_id(&pl.id).unwrap().unwrap().item_count,
        1
    );

    // Deleting media cascades cleanly
    assert!(db.remove_media(&m1.id).unwrap());
    assert_eq!(
        db.get_playlist_by_id(&pl.id).unwrap().unwrap().item_count,
        0
    );

    assert!(db.delete_playlist(&pl.id).unwrap());
    assert!(db.get_playlist_by_id(&pl.id).unwrap().is_none());

    db.shutdown().unwrap();
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn settings_import_export_reset_and_atomic_rollback() {
    let db = MediaDatabaseService::new_in_memory();
    db.initialize().unwrap();

    db.set_setting("themeMode", "dark").unwrap();
    let mut bulk = BTreeMap::new();
    bulk.insert("volume".to_string(), "85".to_string());
    bulk.insert("isAmoledTheme".to_string(), "true".to_string());
    assert_eq!(db.set_all_settings(&bulk).unwrap(), 2);

    let exported = db.export_settings_json("0.1.0").unwrap();
    assert!(exported.contains("\"themeMode\": \"dark\""));

    // Invalid empty key in set_all_settings rejects before partial writes
    let mut bad = BTreeMap::new();
    bad.insert("validKey".to_string(), "1".to_string());
    bad.insert("   ".to_string(), "oops".to_string());
    assert!(db.set_all_settings(&bad).is_err());
    assert_eq!(db.get_setting("validKey").unwrap(), None);

    assert_eq!(db.reset_settings().unwrap(), 3);
    assert!(db.get_all_settings().unwrap().is_empty());

    let imported = db.import_settings_json(&exported).unwrap();
    assert_eq!(imported.get("themeMode").map(String::as_str), Some("dark"));
    assert_eq!(imported.get("volume").map(String::as_str), Some("85"));

    db.shutdown().unwrap();
}

#[test]
fn backup_and_restore_recover_deleted_data_and_reject_corrupt_db() {
    let dir = make_temp_dir("backup_corrupt");
    let db_path = dir.join("nosved_media.db");
    let media_file = dir.join("important.mp4");
    fs::write(&media_file, b"important").unwrap();

    let db = MediaDatabaseService::new_with_path(db_path.clone());
    db.initialize().unwrap();
    let rec = db
        .add_or_update_media(&media_file.to_string_lossy(), None)
        .unwrap();
    db.set_setting("themeMode", "light").unwrap();

    let backup_info = db
        .create_backup(None)
        .expect("create online backup succeeds");
    assert!(backup_info.size_bytes > 0);
    let backup_path = PathBuf::from(&backup_info.backup_path);
    assert!(backup_path.exists());

    // Simulate accidental deletion
    db.remove_media(&rec.id).unwrap();
    db.reset_settings().unwrap();
    assert_eq!(db.get_status().unwrap().media_count, 0);

    // Restore from verified backup
    let restored_status = db.restore_from_backup(&backup_path).unwrap();
    assert_eq!(restored_status.media_count, 1);
    assert_eq!(restored_status.settings_count, 1);
    assert_eq!(
        db.get_setting("themeMode").unwrap().as_deref(),
        Some("light")
    );

    db.shutdown().unwrap();

    // Corrupted DB file rejection
    let corrupt_path = dir.join("corrupt.db");
    fs::write(&corrupt_path, b"NOT A SQLITE FILE AT ALL").unwrap();
    let corrupt_db = MediaDatabaseService::new_with_path(corrupt_path);
    let err = corrupt_db
        .initialize()
        .expect_err("corrupted database must fail safely");
    assert!(matches!(err, AppError::ValidationFailed(_)));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn handles_sqlite_file_locking_without_panicking() {
    let dir = make_temp_dir("locking");
    let db_path = dir.join("nosved_media.db");

    let db = MediaDatabaseService::new_with_path(db_path.clone());
    db.initialize().unwrap();

    // Hold an external exclusive SQLite transaction briefly while busy_timeout is lower on external conn
    let external = Connection::open(&db_path).expect("external open");
    external
        .busy_timeout(Duration::from_millis(50))
        .expect("set short timeout");
    external
        .execute_batch("BEGIN EXCLUSIVE;")
        .expect("acquire exclusive lock");

    let write_res = std::thread::scope(|s| {
        let h = s.spawn(|| db.set_setting("lockTest", "ok"));
        std::thread::sleep(Duration::from_millis(120));
        external.execute_batch("COMMIT;").expect("release lock");
        h.join().expect("thread join")
    });
    assert!(
        write_res.is_ok(),
        "busy_timeout should allow write to succeed after lock clears"
    );

    assert_eq!(db.get_setting("lockTest").unwrap().as_deref(), Some("ok"));
    db.shutdown().unwrap();
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn resolves_electron_compatible_default_db_path() {
    let path = resolve_default_db_path().expect("default DB path resolves");
    assert_eq!(
        path.file_name().and_then(|s| s.to_str()),
        Some("nosved_media.db")
    );
    assert_eq!(
        path.parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str()),
        Some("nosved-player-desktop")
    );
}

#[test]
fn verifies_temp_clone_of_existing_appdata_database_when_present() {
    let Ok(real_db) = resolve_default_db_path() else {
        return;
    };
    if !real_db.is_file() {
        return;
    }

    let dir = make_temp_dir("real_clone");
    let clone_path = dir.join("nosved_media_clone.db");
    fs::copy(&real_db, &clone_path).expect("copy existing AppData DB to temp dir");

    let db = MediaDatabaseService::new_with_path(clone_path);
    db.initialize().expect("open cloned real AppData DB");
    let status = db.get_status().expect("status on cloned real DB");
    assert_eq!(status.schema_version, 3);
    assert!(status.integrity_ok);

    let all_media = db.get_all_media().expect("read media from real clone");
    assert_eq!(all_media.len() as i64, status.media_count);
    let playlists = db.get_playlists().expect("read playlists from real clone");
    assert_eq!(playlists.len() as i64, status.playlist_count);
    let settings = db
        .get_all_settings()
        .expect("read settings from real clone");
    assert_eq!(settings.len() as i64, status.settings_count);

    db.shutdown().expect("shutdown real clone");
    let _ = fs::remove_dir_all(&dir);
}

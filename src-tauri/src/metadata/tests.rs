use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

fn make_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "nosved_p6_{label}_{}_{}",
        std::process::id(),
        nanos
    ));
    fs::create_dir_all(&dir).expect("temp dir should be created");
    dir
}

use super::jpeg::inspect_jpeg_bytes;
use super::service::MetadataService;
use super::{
    compute_media_thumbnail_key, is_valid_thumbnail_key, normalize_path_for_key, ThumbnailMode,
    ThumbnailStrategy,
};
use crate::db::service::MediaDatabaseService;
use crate::db::AddOrUpdateMediaMetadata;
use crate::services::ManagedService;

#[test]
fn extracts_thumbnail_key_from_various_uri_shapes() {
    let raw_key = "a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f90";

    // Electron style: nosved-thumb://<key>
    let uri1 = format!("nosved-thumb://{raw_key}");
    assert_eq!(
        super::extract_thumbnail_key_from_uri(&uri1),
        Some(raw_key.to_string())
    );

    // With query param: nosved-thumb://<key>?v=3
    let uri2 = format!("nosved-thumb://{raw_key}?v=3");
    assert_eq!(
        super::extract_thumbnail_key_from_uri(&uri2),
        Some(raw_key.to_string())
    );

    // Tauri/Wry localhost style: http://nosved-thumb.localhost/<key>
    let uri3 = format!("http://nosved-thumb.localhost/{raw_key}");
    assert_eq!(
        super::extract_thumbnail_key_from_uri(&uri3),
        Some(raw_key.to_string())
    );

    // Invalid/short
    let invalid = "nosved-thumb://short_key";
    assert_eq!(super::extract_thumbnail_key_from_uri(invalid), None);
}

#[test]
fn normalizes_windows_paths_to_match_node_resolve_lowercase() {
    let raw = "C:/Users/Videos//Movie.mp4";
    let normalized = normalize_path_for_key(raw);
    assert_eq!(normalized, r"c:\users\videos\movie.mp4");

    let raw_backslashes = r"D:\Media\\Anime\Show.mkv\";
    let normalized_backslashes = normalize_path_for_key(raw_backslashes);
    assert_eq!(normalized_backslashes, r"d:\media\anime\show.mkv");
}

#[test]
fn thumbnail_cache_key_matches_sha256_specification() {
    let strat_smart = ThumbnailStrategy {
        mode: ThumbnailMode::Smart,
        position: 5.0,
    };
    let key1 = compute_media_thumbnail_key(
        r"C:\Videos\demo.mp4",
        Some(1024),
        Some(1700000000),
        &strat_smart,
    );
    assert_eq!(key1.len(), 64);
    assert!(is_valid_thumbnail_key(&key1));

    // Verify deterministic parity: same input gives identical hash
    let key2 = compute_media_thumbnail_key(
        "C:/Videos/demo.mp4",
        Some(1024),
        Some(1700000000),
        &strat_smart,
    );
    assert_eq!(key1, key2);

    // Frame position strategy includes frame_pos_<pos>
    let strat_pos = ThumbnailStrategy {
        mode: ThumbnailMode::FramePosition,
        position: 42.4,
    };
    let key_pos = compute_media_thumbnail_key(
        r"C:\Videos\demo.mp4",
        Some(1024),
        Some(1700000000),
        &strat_pos,
    );
    assert_ne!(key1, key_pos);
    assert!(is_valid_thumbnail_key(&key_pos));
}

#[test]
fn inspects_valid_and_invalid_jpeg_headers() {
    // 1. Invalid bytes
    let invalid = vec![0x00, 0x01, 0x02, 0x03];
    let res_invalid = inspect_jpeg_bytes(&invalid);
    assert!(!res_invalid.valid);

    // 2. Minimal valid synthetic JPEG with SOF0 marker (width 1920, height 1080)
    // SOI: 0xFF, 0xD8
    // APP0: 0xFF, 0xE0, length (0x00, 0x10), 14 bytes padding
    // SOF0: 0xFF, 0xC0, length (0x00, 0x0B), precision (8), height (1080 -> 0x04, 0x38), width (1920 -> 0x07, 0x80), components (3)
    // EOI: 0xFF, 0xD9
    let mut valid_jpeg = vec![
        0xff, 0xd8, // SOI
        0xff, 0xe0, 0x00, 0x10, // APP0
        0x4a, 0x46, 0x49, 0x46, 0x00, 0x01, 0x01, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0xff,
        0xc0, 0x00, 0x0b, // SOF0
        0x08, // precision
        0x04, 0x38, // height = 1080
        0x07, 0x80, // width = 1920
        0x03, 0x01, 0x11, 0x00, // components
        0xff, 0xd9, // EOI
    ];

    // Expand buffer beyond 20KB so length heuristic does not flag it as black
    valid_jpeg.resize(25000, 0xAA);

    let res_valid = inspect_jpeg_bytes(&valid_jpeg);
    assert!(res_valid.valid);
    assert_eq!(res_valid.width, 1920);
    assert_eq!(res_valid.height, 1080);
    assert!(!res_valid.is_black);

    // 3. Black frame heuristic (small file size < 18KB with HD dimensions)
    let mut small_hd_jpeg = valid_jpeg.clone();
    small_hd_jpeg.truncate(8000);
    let res_black = inspect_jpeg_bytes(&small_hd_jpeg);
    assert!(res_black.valid);
    assert_eq!(res_black.width, 1920);
    assert_eq!(res_black.height, 1080);
    assert!(res_black.is_black);
}

#[test]
fn metadata_service_manages_queue_deduplication_and_cleanup() {
    let temp_dir_path = make_temp_dir("metadata_service");
    let db_path = temp_dir_path.join("test_meta.db");
    let thumb_dir = temp_dir_path.join("thumbnails");

    let db = Arc::new(MediaDatabaseService::new_with_path(db_path));
    db.initialize().expect("db service init");
    let service = MetadataService::new(
        None, // headless mock without native mpv dll
        Arc::clone(&db),
        Some(thumb_dir.clone()),
        1,
    )
    .expect("metadata service");

    // Create a real dummy video file
    let video_file = temp_dir_path.join("sample.mp4");
    {
        let mut f = File::create(&video_file).expect("create file");
        f.write_all(b"dummy mp4 container bytes")
            .expect("write bytes");
    }

    let added = db
        .add_or_update_media(
            &video_file.to_string_lossy(),
            Some(AddOrUpdateMediaMetadata {
                duration: Some(120.0),
                video_width: Some(1920),
                video_height: Some(1080),
            }),
        )
        .expect("add media");

    // Write a dummy cached thumbnail for the media
    let strat = service.get_thumbnail_strategy();
    let meta = std::fs::metadata(&video_file).unwrap();
    let key = compute_media_thumbnail_key(
        &video_file.to_string_lossy(),
        Some(meta.len()),
        meta.modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64),
        &strat,
    );

    let active_thumb = thumb_dir.join(format!("{key}.jpg"));
    {
        // 25KB valid synthetic jpeg
        let mut valid_jpeg = vec![
            0xff, 0xd8, 0xff, 0xc0, 0x00, 0x0b, 0x08, 0x02, 0xd0, 0x05, 0x00, 0x03, 0x01, 0x11,
            0x00, 0xff, 0xd9,
        ];
        valid_jpeg.resize(25000, 0x55);
        let mut f = File::create(&active_thumb).unwrap();
        f.write_all(&valid_jpeg).unwrap();
    }

    // Write an orphaned thumbnail
    let orphan_thumb =
        thumb_dir.join("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef.jpg");
    {
        let mut f = File::create(&orphan_thumb).unwrap();
        f.write_all(b"orphan").unwrap();
    }

    // Attach active key to db record
    db.update_media_metadata(
        &added.id,
        crate::db::UpdateMediaMetadataInput {
            duration: Some(120.0),
            video_width: Some(1280),
            video_height: Some(720),
            video_codec: Some("h264".to_string()),
            audio_codec: Some("aac".to_string()),
            fps: Some(30.0),
            thumbnail_key: Some(key.clone()),
        },
    )
    .expect("update metadata");

    // Test resolve thumbnail path
    let resolved = service.get_thumbnail_path(&key);
    assert!(resolved.is_some());
    assert_eq!(resolved.unwrap(), active_thumb);

    // Test cleanup orphaned thumbnails
    let cleaned = service.cleanup_orphaned_thumbnails().expect("cleanup");
    assert_eq!(cleaned, 1);
    assert!(active_thumb.is_file());
    assert!(!orphan_thumb.exists());

    // Test fast-path cache hit for media
    let extracted = service
        .extract_for_media(&added.id, false, 1)
        .expect("extract cache hit");
    assert!(extracted.is_some());
    let unwrapped = extracted.unwrap();
    assert_eq!(unwrapped.thumbnail_key.as_deref(), Some(key.as_str()));

    // Test clear all thumbnails
    let cleared = service.clear_all_thumbnails().expect("clear thumbnails");
    assert_eq!(cleared, 1);
    assert!(!active_thumb.exists());

    // Test shutdown
    service.shutdown();
    let status = service.get_status();
    assert_eq!(status.pending_count, 0);
    assert!(!status.is_generating);
}

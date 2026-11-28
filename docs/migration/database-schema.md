# SQLite Database Schema & Migration Audit

## 1. Engine & Storage Location (`electron/database/media-db.ts`)

- **SQLite Engine:** Windows system `winsqlite3.dll` bound dynamically via `koffi`.
- **Database File Path (Production):** `%APPDATA%\nosved-player-desktop\nosved_media.db` (`path.join(app.getPath('userData'), 'nosved_media.db')`).
- **Thumbnail Cache Path (Companion):** `%APPDATA%\nosved-player-desktop\thumbnails\<sha256>.jpg`.
- **Audit Note on Pragmas:** `MediaDatabase` does **not** currently execute `PRAGMA foreign_keys = ON;` or `PRAGMA journal_mode = WAL;`. Referential cleanup during deletes (`removeMedia`, `deletePlaylist`) is performed explicitly in application SQL (`DELETE FROM playlist_items WHERE ...`).

## 2. Migration Versions (`schema_migrations`)

All migrations run sequentially inside `MediaDatabase.runMigrations()` based on `SELECT MAX(version) FROM schema_migrations;`.

### Tracking Table
```sql
CREATE TABLE IF NOT EXISTS schema_migrations (
  version INTEGER PRIMARY KEY,
  applied_at INTEGER NOT NULL
);
```

### Migration V1 (`currentVersion < 1`)
Creates core `media` table and lookup indexes:
```sql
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
CREATE INDEX IF NOT EXISTS idx_media_file_path ON media(file_path);
```

### Migration V2 (`currentVersion < 2`)
Extends `media` with codec/FPS/thumbnail columns and adds playlists:
```sql
ALTER TABLE media ADD COLUMN video_codec TEXT;
ALTER TABLE media ADD COLUMN audio_codec TEXT;
ALTER TABLE media ADD COLUMN fps REAL;
ALTER TABLE media ADD COLUMN thumbnail_key TEXT;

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
```

### Migration V3 (`currentVersion < 3`)
Adds persistent key/value settings storage:
```sql
CREATE TABLE IF NOT EXISTS app_settings (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL,
  updated_at INTEGER NOT NULL
);
```

## 3. Data Conventions & Operations

- **IDs:** UUID v4 (`crypto.randomUUID()`).
- **Timestamps:** Unix epoch milliseconds (`Date.now()`).
- **Path Normalization:** `path.resolve(filePath)` stored in `media.file_path`. Every `rowToMediaRecord()` checks `fs.existsSync(filePath)` synchronously to compute transient `isMissing: boolean`.
- **Thumbnail Key (`computeMediaThumbnailKey`):** Lowercase SHA-256 hex of `${path.resolve(filePath).toLowerCase()}:${fileSize ?? 0}:${lastModified ?? 0}:${stratKey}` where `stratKey` is `smart_5` or `frame_pos_<round(position)>`.
- **Media Operations:** `addOrUpdateMedia` (COALESCE-preserving update on `file_path` match), `getMediaByPath`, `getMediaById`, `getAllMedia` (`ORDER BY first_added DESC`), `getRecentMedia(limit)` (`ORDER BY last_opened DESC LIMIT ?`), `updateMediaMetadata`, `updateThumbnailKey`, `clearAllThumbnailKeys`, `updatePlaybackPosition` (also updates `last_opened`), `removeMedia`.
- **Playlist Operations:** `createPlaylist`, `renamePlaylist`, `deletePlaylist`, `getPlaylistById`, `getPlaylists` (with `COUNT(pi.id)`), `getPlaylistWithItems` (`ORDER BY pi.sort_order ASC`), `addItemsToPlaylist` (`INSERT OR IGNORE` preserving sort order), `addFilesToPlaylist`, `removeItemFromPlaylist`, `reorderPlaylistItems`.
- **Settings Operations:** `getSetting`, `setSetting` (`ON CONFLICT(key) DO UPDATE`), `getAllSettings`, `setAllSettings` (transactional `BEGIN`/`COMMIT`/`ROLLBACK`), `resetSettings` (`DELETE FROM app_settings;`).

## 4. Tauri / Rust Preservation Requirements

1. **Exact Path Compatibility:** Tauri `tauri.conf.json` identifier/data dir resolution must either target `%APPDATA%\nosved-player-desktop\nosved_media.db` explicitly or migrate/open the existing Electron directory so zero user library, playlist, history, thumbnail, or setting records are lost.
2. **Schema & Migration Parity:** Rust `rusqlite` must honor `schema_migrations` (`version = 1, 2, 3`) identically without altering existing columns or re-running `ALTER TABLE` on V2/V3 databases.
3. **Non-Blocking Reads:** Replace synchronous `fs.existsSync` inside `rowToMediaRecord` and all SQLite calls off the UI/async main thread via `tokio::task::spawn_blocking` or dedicated DB actor thread; avoid locking UI while iterating missing-file checks.
4. **Single Database Ownership:** Keep one SQLite implementation in Rust (`rusqlite` with `libsqlite3` bundled or `winsqlite3`), never a duplicate JS/browser database.


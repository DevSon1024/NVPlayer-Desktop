use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::app::paths::validate_local_path_syntax;
use crate::db::{
    clean_path_lexically, current_epoch_millis, LibraryFolderRecord, VideoCacheEntry,
    WatchHistoryEntry,
};
use crate::errors::{AppError, AppResult};
use crate::library::{
    is_supported_video_path, AllFolderEntry, ExplorerBreadcrumb, ExplorerDirectoryListing,
    ExplorerSubfolderEntry, FolderPreviewVideo, LibraryRootFolder, LibrarySnapshot, LiveVideoEntry,
};

fn is_ignored_dir_name(name: &str) -> bool {
    if name.starts_with('.') {
        return true;
    }
    let upper = name.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "$RECYCLE.BIN" | "SYSTEM VOLUME INFORMATION" | "RECYCLER" | "NODE_MODULES"
    )
}

fn path_prefix_with_sep(lower_path: &str) -> String {
    if lower_path.ends_with('\\') || lower_path.ends_with('/') {
        lower_path.to_string()
    } else {
        format!("{lower_path}\\")
    }
}

fn is_same_or_descendant(candidate_lower: &str, root_lower: &str) -> bool {
    if candidate_lower == root_lower {
        return true;
    }
    candidate_lower.starts_with(&path_prefix_with_sep(root_lower))
}

fn compute_relative_dir(dir: &Path, root: &Path) -> String {
    match dir.strip_prefix(root) {
        Ok(rel) => {
            let s = rel.to_string_lossy().replace('/', "\\");
            if s.is_empty() {
                ".".to_string()
            } else {
                s
            }
        }
        Err(_) => ".".to_string(),
    }
}

fn read_file_stat(meta: &fs::Metadata) -> (u64, i64) {
    let size = meta.len();
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    (size, modified)
}

fn build_live_video_entry(
    file_path: &Path,
    root_path: &Path,
    file_size: u64,
    modified_at: i64,
    cache: &HashMap<String, VideoCacheEntry>,
    watch: &HashMap<String, WatchHistoryEntry>,
) -> LiveVideoEntry {
    let clean_path = clean_path_lexically(file_path);
    let path_str = clean_path.to_string_lossy().to_string();
    let path_lower = path_str.to_lowercase();

    let name = clean_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&path_str)
        .to_string();
    let extension = clean_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let parent_dir_path = clean_path.parent().unwrap_or(root_path);
    let parent_dir = parent_dir_path.to_string_lossy().to_string();
    let root_dir = root_path.to_string_lossy().to_string();
    let relative_dir = compute_relative_dir(parent_dir_path, root_path);

    let cached = cache.get(&path_lower).filter(|c| {
        let is_stale_image_codec = c
            .video_codec
            .as_deref()
            .map(crate::metadata::is_image_codec_name)
            .unwrap_or(false);
        !is_stale_image_codec && c.file_size == file_size as i64 && c.modified_at == modified_at
    });

    let watch_entry = watch.get(&path_lower);

    let metadata_ready = cached.is_some();
    let thumb_path = cached.and_then(|c| {
        c.thumbnail_path
            .as_ref()
            .filter(|p| Path::new(p).is_file())
            .cloned()
    });

    LiveVideoEntry {
        path: path_str,
        name,
        extension,
        parent_dir,
        root_dir,
        relative_dir,
        file_size,
        modified_at,
        metadata_ready,
        duration: cached.and_then(|c| c.duration),
        width: cached.and_then(|c| c.width),
        height: cached.and_then(|c| c.height),
        video_codec: cached.and_then(|c| c.video_codec.clone()),
        audio_codec: cached.and_then(|c| c.audio_codec.clone()),
        fps: cached.and_then(|c| c.fps),
        thumbnail_key: cached.and_then(|c| c.thumbnail_key.clone()),
        thumbnail_path: thumb_path,
        position: watch_entry.map(|w| w.position),
        last_played_at: watch_entry.map(|w| w.last_played_at),
        is_watched: watch_entry.map(|w| w.is_watched).unwrap_or(false),
    }
}

fn walk_root_videos(
    root_path: &Path,
    cache: &HashMap<String, VideoCacheEntry>,
    watch: &HashMap<String, WatchHistoryEntry>,
    out_videos: &mut Vec<LiveVideoEntry>,
) -> (usize, u64) {
    if !root_path.is_dir() {
        return (0, 0);
    }

    let mut stack: Vec<PathBuf> = vec![root_path.to_path_buf()];
    let mut count = 0usize;
    let mut total_size = 0u64;

    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };

        for entry_res in entries {
            let Ok(entry) = entry_res else {
                continue;
            };
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() {
                continue;
            }
            let entry_path = entry.path();
            if ft.is_dir() {
                if let Some(name) = entry_path.file_name().and_then(|n| n.to_str()) {
                    if !is_ignored_dir_name(name) {
                        stack.push(entry_path);
                    }
                }
            } else if ft.is_file() && is_supported_video_path(&entry_path) {
                if let Ok(meta) = entry.metadata() {
                    let (file_size, modified_at) = read_file_stat(&meta);
                    count += 1;
                    total_size += file_size;
                    out_videos.push(build_live_video_entry(
                        &entry_path,
                        root_path,
                        file_size,
                        modified_at,
                        cache,
                        watch,
                    ));
                }
            }
        }
    }

    (count, total_size)
}

pub fn scan_library_roots(
    roots: &[LibraryFolderRecord],
    cache: &HashMap<String, VideoCacheEntry>,
    watch: &HashMap<String, WatchHistoryEntry>,
) -> LibrarySnapshot {
    let mut root_summaries = Vec::with_capacity(roots.len());
    let mut videos = Vec::new();

    for root in roots {
        let clean_root = clean_path_lexically(Path::new(&root.path));
        let exists_on_disk = clean_root.is_dir();
        let (video_count, total_size) = if root.enabled && exists_on_disk {
            walk_root_videos(&clean_root, cache, watch, &mut videos)
        } else {
            (0, 0)
        };

        root_summaries.push(LibraryRootFolder {
            id: root.id.clone(),
            path: clean_root.to_string_lossy().to_string(),
            label: root.label.clone(),
            added_at: root.added_at,
            enabled: root.enabled,
            exists_on_disk,
            video_count,
            total_size,
        });
    }

    videos.sort_by(|a, b| {
        b.modified_at
            .cmp(&a.modified_at)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    // Group into All Folders (every folder containing >= 1 direct video)
    let mut folder_groups: BTreeMap<String, Vec<&LiveVideoEntry>> = BTreeMap::new();
    for video in &videos {
        folder_groups
            .entry(video.parent_dir.to_lowercase())
            .or_default()
            .push(video);
    }

    let mut all_folders = Vec::with_capacity(folder_groups.len());
    for (_key, group) in folder_groups {
        let Some(first) = group.first() else {
            continue;
        };
        let folder_path = Path::new(&first.parent_dir);
        let folder_name = folder_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&first.parent_dir)
            .to_string();
        let parent_path = folder_path
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| first.root_dir.clone());

        let total_size = group.iter().map(|v| v.file_size).sum();
        let total_duration = group.iter().filter_map(|v| v.duration).sum();
        let latest_modified_at = group.iter().map(|v| v.modified_at).max().unwrap_or(0);
        let preview_videos = group
            .iter()
            .take(4)
            .map(|v| FolderPreviewVideo {
                path: v.path.clone(),
                thumbnail_key: v.thumbnail_key.clone(),
                thumbnail_path: v.thumbnail_path.clone(),
            })
            .collect();

        all_folders.push(AllFolderEntry {
            path: first.parent_dir.clone(),
            name: folder_name,
            parent_path,
            root_path: first.root_dir.clone(),
            relative_path: first.relative_dir.clone(),
            video_count: group.len(),
            total_size,
            total_duration,
            latest_modified_at,
            preview_videos,
        });
    }

    all_folders.sort_by(|a, b| {
        b.latest_modified_at
            .cmp(&a.latest_modified_at)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    LibrarySnapshot {
        roots: root_summaries,
        videos,
        all_folders,
        scanned_at: current_epoch_millis(),
    }
}

fn summarize_subtree_folder(
    dir: &Path,
    root_path: &Path,
    cache: &HashMap<String, VideoCacheEntry>,
    watch: &HashMap<String, WatchHistoryEntry>,
) -> Option<ExplorerSubfolderEntry> {
    if !dir.is_dir() {
        return None;
    }
    let mut stack = vec![dir.to_path_buf()];
    let mut video_count = 0usize;
    let mut subfolder_count = 0usize;
    let mut total_size = 0u64;
    let mut latest_modified_at = 0i64;
    let mut preview_thumbnail_key: Option<String> = None;
    let mut preview_thumbnail_path: Option<String> = None;

    while let Some(curr) = stack.pop() {
        let Ok(entries) = fs::read_dir(&curr) else {
            continue;
        };
        for entry_res in entries {
            let Ok(entry) = entry_res else {
                continue;
            };
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_symlink() {
                continue;
            }
            let p = entry.path();
            if ft.is_dir() {
                if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                    if !is_ignored_dir_name(name) {
                        subfolder_count += 1;
                        stack.push(p);
                    }
                }
            } else if ft.is_file() && is_supported_video_path(&p) {
                if let Ok(meta) = entry.metadata() {
                    let (sz, mtime) = read_file_stat(&meta);
                    video_count += 1;
                    total_size += sz;
                    if mtime > latest_modified_at {
                        latest_modified_at = mtime;
                    }
                    if preview_thumbnail_key.is_none() {
                        let clean = clean_path_lexically(&p);
                        let p_lower = clean.to_string_lossy().to_lowercase();
                        if let Some(c) = cache
                            .get(&p_lower)
                            .filter(|c| c.file_size == sz as i64 && c.modified_at == mtime)
                        {
                            preview_thumbnail_key = c.thumbnail_key.clone();
                            preview_thumbnail_path = c
                                .thumbnail_path
                                .as_ref()
                                .filter(|tp| Path::new(tp).is_file())
                                .cloned();
                        }
                    }
                }
            }
        }
    }

    let _ = watch;
    if video_count == 0 {
        return None;
    }

    let clean_dir = clean_path_lexically(dir);
    let name = clean_dir
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::to_string)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| clean_dir.to_string_lossy().to_string());

    Some(ExplorerSubfolderEntry {
        path: clean_dir.to_string_lossy().to_string(),
        name,
        root_path: clean_path_lexically(root_path).to_string_lossy().to_string(),
        video_count,
        subfolder_count,
        total_size,
        latest_modified_at,
        preview_thumbnail_key,
        preview_thumbnail_path,
    })
}

pub fn list_explorer_directory(
    dir_path: Option<&str>,
    roots: &[LibraryFolderRecord],
    cache: &HashMap<String, VideoCacheEntry>,
    watch: &HashMap<String, WatchHistoryEntry>,
) -> AppResult<ExplorerDirectoryListing> {
    let enabled_roots: Vec<&LibraryFolderRecord> = roots.iter().filter(|r| r.enabled).collect();

    let Some(raw_dir) = dir_path.map(str::trim).filter(|s| !s.is_empty()) else {
        let mut subfolders = Vec::new();
        for root in &enabled_roots {
            let root_pb = clean_path_lexically(Path::new(&root.path));
            if let Some(mut summary) = summarize_subtree_folder(&root_pb, &root_pb, cache, watch) {
                summary.name = root.label.clone();
                subfolders.push(summary);
            } else if root_pb.is_dir() {
                subfolders.push(ExplorerSubfolderEntry {
                    path: root_pb.to_string_lossy().to_string(),
                    name: root.label.clone(),
                    root_path: root_pb.to_string_lossy().to_string(),
                    video_count: 0,
                    subfolder_count: 0,
                    total_size: 0,
                    latest_modified_at: 0,
                    preview_thumbnail_key: None,
                    preview_thumbnail_path: None,
                });
            }
        }
        return Ok(ExplorerDirectoryListing {
            current_path: None,
            breadcrumbs: vec![ExplorerBreadcrumb {
                label: "Library".to_string(),
                path: None,
            }],
            subfolders,
            direct_videos: Vec::new(),
        });
    };

    let validated = validate_local_path_syntax(raw_dir, "dirPath")?;
    let clean_target = clean_path_lexically(&validated);
    let target_lower = clean_target.to_string_lossy().to_lowercase();

    let matched_root = enabled_roots
        .iter()
        .find(|root| is_same_or_descendant(&target_lower, &root.path.to_lowercase()))
        .copied()
        .ok_or_else(|| {
            AppError::ValidationFailed(
                "Directory path is outside configured library folders".to_string(),
            )
        })?;

    let root_pb = clean_path_lexically(Path::new(&matched_root.path));

    // Build breadcrumbs from Library -> matched_root -> ... -> clean_target
    let mut breadcrumbs = vec![
        ExplorerBreadcrumb {
            label: "Library".to_string(),
            path: None,
        },
        ExplorerBreadcrumb {
            label: matched_root.label.clone(),
            path: Some(root_pb.to_string_lossy().to_string()),
        },
    ];
    if let Ok(rel) = clean_target.strip_prefix(&root_pb) {
        let mut accum = root_pb.clone();
        for comp in rel.components() {
            accum.push(comp.as_os_str());
            breadcrumbs.push(ExplorerBreadcrumb {
                label: comp.as_os_str().to_string_lossy().to_string(),
                path: Some(accum.to_string_lossy().to_string()),
            });
        }
    }

    let mut subfolders = Vec::new();
    let mut direct_videos = Vec::new();

    if clean_target.is_dir() {
        if let Ok(entries) = fs::read_dir(&clean_target) {
            for entry_res in entries {
                let Ok(entry) = entry_res else {
                    continue;
                };
                let Ok(ft) = entry.file_type() else {
                    continue;
                };
                if ft.is_symlink() {
                    continue;
                }
                let p = entry.path();
                if ft.is_dir() {
                    if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                        if !is_ignored_dir_name(name) {
                            if let Some(sub) = summarize_subtree_folder(&p, &root_pb, cache, watch)
                            {
                                subfolders.push(sub);
                            }
                        }
                    }
                } else if ft.is_file() && is_supported_video_path(&p) {
                    if let Ok(meta) = entry.metadata() {
                        let (sz, mtime) = read_file_stat(&meta);
                        direct_videos.push(build_live_video_entry(
                            &p, &root_pb, sz, mtime, cache, watch,
                        ));
                    }
                }
            }
        }
    }

    subfolders.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    direct_videos.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

    Ok(ExplorerDirectoryListing {
        current_path: Some(clean_target.to_string_lossy().to_string()),
        breadcrumbs,
        subfolders,
        direct_videos,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::service::MediaDatabaseService;
    use crate::services::ManagedService;
    use std::collections::HashSet;
    use uuid::Uuid;

    fn make_temp_dir(prefix: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("{prefix}_{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn scans_nested_folders_skips_hidden_and_computes_all_folders() {
        let root = make_temp_dir("nv_scan_test");
        let sub_a = root.join("Anime");
        let sub_a_nested = sub_a.join("Season 1");
        let empty_sub = root.join("EmptyFolder");
        let hidden_sub = root.join(".git");

        fs::create_dir_all(&sub_a_nested).unwrap();
        fs::create_dir_all(&empty_sub).unwrap();
        fs::create_dir_all(&hidden_sub).unwrap();

        fs::write(root.join("root_clip.mp4"), b"12345").unwrap();
        fs::write(sub_a_nested.join("ep1.mkv"), b"123456789").unwrap();
        fs::write(sub_a_nested.join("notes.txt"), b"ignored").unwrap();
        fs::write(hidden_sub.join("hidden.mp4"), b"ignored").unwrap();

        let roots = vec![LibraryFolderRecord {
            id: "r1".to_string(),
            path: root.to_string_lossy().to_string(),
            label: "Videos".to_string(),
            added_at: 1,
            enabled: true,
        }];

        let snapshot = scan_library_roots(&roots, &HashMap::new(), &HashMap::new());
        assert_eq!(snapshot.roots.len(), 1);
        assert_eq!(snapshot.roots[0].video_count, 2);
        assert_eq!(snapshot.videos.len(), 2);
        assert_eq!(snapshot.all_folders.len(), 2);

        // Explorer at root returns Anime subfolder (with recursive count 1) and root_clip.mp4
        let listing = list_explorer_directory(
            Some(&root.to_string_lossy()),
            &roots,
            &HashMap::new(),
            &HashMap::new(),
        )
        .unwrap();
        assert_eq!(listing.subfolders.len(), 1);
        assert_eq!(listing.subfolders[0].name, "Anime");
        assert_eq!(listing.subfolders[0].video_count, 1);
        assert_eq!(listing.direct_videos.len(), 1);
        assert_eq!(listing.direct_videos[0].name, "root_clip.mp4");

        // Rejects directory traversal outside configured roots
        assert!(list_explorer_directory(
            Some(r"C:\Windows\System32"),
            &roots,
            &HashMap::new(),
            &HashMap::new()
        )
        .is_err());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn prunes_deleted_video_cache_and_thumbnail_files() {
        let root = make_temp_dir("nv_prune_test");
        let thumbs = root.join("thumbs");
        fs::create_dir_all(&thumbs).unwrap();

        let existing_video = root.join("keep.mp4");
        let deleted_video = root.join("gone.mp4");
        fs::write(&existing_video, b"keep").unwrap();

        let keep_key = "a".repeat(64);
        let gone_key = "b".repeat(64);
        let keep_thumb = thumbs.join(format!("{keep_key}.jpg"));
        let gone_thumb = thumbs.join(format!("{gone_key}.jpg"));
        fs::write(&keep_thumb, b"jpg").unwrap();
        fs::write(&gone_thumb, b"jpg").unwrap();

        let db = MediaDatabaseService::new_in_memory();
        db.initialize().unwrap();
        db.add_library_folder(&root.to_string_lossy(), Some("Root"))
            .unwrap();

        db.upsert_video_cache(&VideoCacheEntry {
            path: existing_video.to_string_lossy().to_string(),
            file_size: 4,
            modified_at: 100,
            duration: Some(12.0),
            width: Some(1280),
            height: Some(720),
            video_codec: Some("h264".to_string()),
            audio_codec: Some("aac".to_string()),
            fps: Some(30.0),
            thumbnail_key: Some(keep_key.clone()),
            thumbnail_path: Some(keep_thumb.to_string_lossy().to_string()),
            updated_at: 100,
        })
        .unwrap();

        db.upsert_video_cache(&VideoCacheEntry {
            path: deleted_video.to_string_lossy().to_string(),
            file_size: 4,
            modified_at: 100,
            duration: Some(10.0),
            width: None,
            height: None,
            video_codec: None,
            audio_codec: None,
            fps: None,
            thumbnail_key: Some(gone_key.clone()),
            thumbnail_path: Some(gone_thumb.to_string_lossy().to_string()),
            updated_at: 100,
        })
        .unwrap();

        let mut existing_set = HashSet::new();
        existing_set.insert(existing_video.to_string_lossy().to_lowercase());

        let report = db.prune_missing_files(Some(&existing_set), &thumbs).unwrap();
        assert_eq!(report.pruned_cache, 1);
        assert_eq!(report.pruned_thumbnails, 1);
        assert!(keep_thumb.exists());
        assert!(!gone_thumb.exists());

        let cache_map = db.get_video_cache_map().unwrap();
        assert_eq!(cache_map.len(), 1);

        db.shutdown().unwrap();
        let _ = fs::remove_dir_all(&root);
    }
}

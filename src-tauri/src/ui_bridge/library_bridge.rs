use crate::library::{AllFolderEntry, LiveVideoEntry};
use slint::{Rgba8Pixel, SharedPixelBuffer};
use std::collections::{HashMap, VecDeque};

pub const DEFAULT_THUMB_CACHE_CAPACITY: usize = 256;

/// Bounded LRU cache of decoded RGBA thumbnail pixel buffers keyed by thumbnail path.
/// `SharedPixelBuffer<Rgba8Pixel>` is `Send + Sync`, so background worker threads can
/// decode and insert into the cache while the Slint UI thread constructs `slint::Image`.
pub struct LruThumbnailCache {
    capacity: usize,
    map: HashMap<String, SharedPixelBuffer<Rgba8Pixel>>,
    order: VecDeque<String>,
}

impl LruThumbnailCache {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(16),
            map: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    pub fn get(&mut self, key: &str) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
        if let Some(buf) = self.map.get(key).cloned() {
            if let Some(pos) = self.order.iter().position(|k| k == key) {
                self.order.remove(pos);
            }
            self.order.push_back(key.to_string());
            Some(buf)
        } else {
            None
        }
    }

    pub fn insert(&mut self, key: String, buf: SharedPixelBuffer<Rgba8Pixel>) {
        if self.map.contains_key(&key) {
            if let Some(pos) = self.order.iter().position(|k| k == &key) {
                self.order.remove(pos);
            }
        } else if self.map.len() >= self.capacity {
            if let Some(evicted) = self.order.pop_front() {
                self.map.remove(&evicted);
            }
        }
        self.order.push_back(key.clone());
        self.map.insert(key, buf);
    }

    pub fn clear(&mut self) {
        self.map.clear();
        self.order.clear();
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

pub fn sort_live_videos(videos: &mut [LiveVideoEntry], sort_by: &str, sort_order: &str) {
    let desc = sort_order.eq_ignore_ascii_case("desc");
    videos.sort_by(|a, b| {
        let ord = match sort_by {
            "name" => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            "duration" => a
                .duration
                .unwrap_or(0.0)
                .partial_cmp(&b.duration.unwrap_or(0.0))
                .unwrap_or(std::cmp::Ordering::Equal),
            "size" => a.file_size.cmp(&b.file_size),
            _ => a.modified_at.cmp(&b.modified_at),
        };
        if desc {
            ord.reverse()
        } else {
            ord
        }
    });
}

pub fn sort_all_folders(folders: &mut [AllFolderEntry], sort_by: &str, sort_order: &str) {
    let desc = sort_order.eq_ignore_ascii_case("desc");
    folders.sort_by(|a, b| {
        let ord = match sort_by {
            "name" => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            "duration" => a
                .total_duration
                .partial_cmp(&b.total_duration)
                .unwrap_or(std::cmp::Ordering::Equal),
            "size" => a.total_size.cmp(&b.total_size),
            _ => a.latest_modified_at.cmp(&b.latest_modified_at),
        };
        if desc {
            ord.reverse()
        } else {
            ord
        }
    });
}

pub fn filter_live_videos<'a>(
    videos: &'a [LiveVideoEntry],
    query: &str,
) -> Vec<&'a LiveVideoEntry> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return videos.iter().collect();
    }
    videos
        .iter()
        .filter(|v| {
            v.name.to_lowercase().contains(&q)
                || v.relative_dir.to_lowercase().contains(&q)
                || v.path.to_lowercase().contains(&q)
        })
        .collect()
}

pub fn filter_all_folders<'a>(
    folders: &'a [AllFolderEntry],
    query: &str,
) -> Vec<&'a AllFolderEntry> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return folders.iter().collect();
    }
    folders
        .iter()
        .filter(|f| {
            f.name.to_lowercase().contains(&q)
                || f.relative_path.to_lowercase().contains(&q)
                || f.path.to_lowercase().contains(&q)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_video(name: &str, size: u64, modified: i64, dur: f64) -> LiveVideoEntry {
        LiveVideoEntry {
            path: format!("D:\\Videos\\{name}"),
            name: name.to_string(),
            extension: "mp4".to_string(),
            parent_dir: "D:\\Videos".to_string(),
            root_dir: "D:\\Videos".to_string(),
            relative_dir: "Videos".to_string(),
            file_size: size,
            modified_at: modified,
            metadata_ready: true,
            duration: Some(dur),
            width: Some(1920),
            height: Some(1080),
            video_codec: Some("h264".to_string()),
            audio_codec: Some("aac".to_string()),
            fps: Some(30.0),
            thumbnail_key: None,
            thumbnail_path: None,
            position: None,
            last_played_at: None,
            is_watched: false,
        }
    }

    #[test]
    fn lru_cache_evicts_oldest_when_full() {
        let mut cache = LruThumbnailCache::new(16);
        for i in 0..18 {
            let buf = SharedPixelBuffer::<Rgba8Pixel>::new(2, 2);
            cache.insert(format!("k{i}"), buf);
        }
        assert_eq!(cache.len(), 16);
        assert!(cache.get("k0").is_none());
        assert!(cache.get("k1").is_none());
        assert!(cache.get("k2").is_some());
    }

    #[test]
    fn sort_and_filter_live_videos() {
        let mut vids = vec![
            make_video("beta.mp4", 100, 10, 50.0),
            make_video("alpha.mp4", 300, 30, 20.0),
        ];
        sort_live_videos(&mut vids, "name", "asc");
        assert_eq!(vids[0].name, "alpha.mp4");
        sort_live_videos(&mut vids, "size", "desc");
        assert_eq!(vids[0].name, "alpha.mp4");
        sort_live_videos(&mut vids, "duration", "asc");
        assert_eq!(vids[0].name, "alpha.mp4");
        let filtered = filter_live_videos(&vids, "BETA");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].name, "beta.mp4");
    }
}

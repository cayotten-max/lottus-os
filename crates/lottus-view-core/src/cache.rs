//! Bounded LRU RGBA frame cache and background neighbor prefetcher for instant navigation.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::decoder::decode_file_async;
use crate::error::ViewResult;
use crate::media::DecodedMedia;

/// Default maximum number of decoded media assets retained in RAM.
pub const DEFAULT_CACHE_MAX_ENTRIES: usize = 16;

/// Default maximum uncompressed RGBA8 byte budget (`256 MiB`).
pub const DEFAULT_CACHE_MAX_BYTES: usize = 256 * 1024 * 1024;

#[derive(Debug)]
struct CacheInner {
    max_entries: usize,
    max_bytes: usize,
    current_bytes: usize,
    order: VecDeque<PathBuf>,
    entries: HashMap<PathBuf, Arc<DecodedMedia>>,
}

impl CacheInner {
    fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            max_entries: max_entries.max(1),
            max_bytes: max_bytes.max(1024),
            current_bytes: 0,
            order: VecDeque::new(),
            entries: HashMap::new(),
        }
    }

    fn get(&mut self, key: &Path) -> Option<Arc<DecodedMedia>> {
        let value = self.entries.get(key).cloned()?;
        self.touch(key);
        Some(value)
    }

    fn insert(&mut self, key: PathBuf, media: Arc<DecodedMedia>) {
        let item_bytes = media.total_rgba_bytes();

        if let Some(old) = self.entries.remove(&key) {
            self.current_bytes = self.current_bytes.saturating_sub(old.total_rgba_bytes());
            self.order.retain(|p| p != &key);
        }

        // Evict oldest entries until both count and byte budgets allow insertion.
        while !self.order.is_empty()
            && (self.entries.len() >= self.max_entries
                || self.current_bytes.saturating_add(item_bytes) > self.max_bytes)
        {
            if let Some(evicted_key) = self.order.pop_front()
                && let Some(evicted) = self.entries.remove(&evicted_key)
            {
                self.current_bytes = self
                    .current_bytes
                    .saturating_sub(evicted.total_rgba_bytes());
            }
        }

        self.order.push_back(key.clone());
        self.entries.insert(key, media);
        self.current_bytes = self.current_bytes.saturating_add(item_bytes);
    }

    fn touch(&mut self, key: &Path) {
        if let Some(pos) = self.order.iter().position(|p| p.as_path() == key)
            && let Some(item) = self.order.remove(pos)
        {
            self.order.push_back(item);
        }
    }
}

/// Thread-safe bounded LRU cache of decoded GPU-ready [`DecodedMedia`] assets.
#[derive(Debug, Clone)]
pub struct MediaCache {
    inner: Arc<Mutex<CacheInner>>,
}

impl MediaCache {
    /// Creates a [`MediaCache`] with explicit entry-count and RGBA byte limits.
    pub fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            inner: Arc::new(Mutex::new(CacheInner::new(max_entries, max_bytes))),
        }
    }

    /// Creates a [`MediaCache`] using the default `16` entries / `256 MiB` limits.
    pub fn with_defaults() -> Self {
        Self::new(DEFAULT_CACHE_MAX_ENTRIES, DEFAULT_CACHE_MAX_BYTES)
    }

    /// Looks up a cached [`DecodedMedia`] by path and refreshes its LRU recency.
    pub fn get(&self, path: &Path) -> Option<Arc<DecodedMedia>> {
        self.inner.lock().ok().and_then(|mut guard| guard.get(path))
    }

    /// Returns `true` if `path` is already present in the cache.
    pub fn contains(&self, path: &Path) -> bool {
        self.inner
            .lock()
            .is_ok_and(|guard| guard.entries.contains_key(path))
    }

    /// Inserts a decoded media asset into the cache, evicting stale items if needed.
    pub fn insert(&self, path: PathBuf, media: Arc<DecodedMedia>) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.insert(path, media);
        }
    }

    /// Returns the number of cached media items.
    pub fn len(&self) -> usize {
        self.inner.lock().map_or(0, |guard| guard.entries.len())
    }

    /// Returns `true` when the cache holds zero entries.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns total uncompressed RGBA8 bytes currently retained in the cache.
    pub fn total_bytes(&self) -> usize {
        self.inner.lock().map_or(0, |guard| guard.current_bytes)
    }
}

impl Default for MediaCache {
    fn default() -> Self {
        Self::with_defaults()
    }
}

/// Asynchronous media loader coordinating [`MediaCache`] and background neighbor prefetching.
///
/// Designed to be shared directly by both `Lottus View` and `Lottus Files` `QuickLook`.
#[derive(Debug, Clone, Default)]
pub struct MediaLoader {
    cache: MediaCache,
    in_flight: Arc<Mutex<HashSet<PathBuf>>>,
}

impl MediaLoader {
    /// Creates a loader backed by a custom [`MediaCache`].
    pub fn new(cache: MediaCache) -> Self {
        Self {
            cache,
            in_flight: Arc::new(Mutex::new(HashSet::new())),
        }
    }

    /// Returns a reference to the underlying [`MediaCache`].
    pub const fn cache(&self) -> &MediaCache {
        &self.cache
    }

    /// Loads `path`, serving immediately from cache on hit or decoding via `spawn_blocking`.
    pub async fn load(&self, path: PathBuf) -> ViewResult<Arc<DecodedMedia>> {
        if let Some(cached) = self.cache.get(&path) {
            return Ok(cached);
        }

        let decoded = decode_file_async(path.clone()).await?;
        self.cache.insert(path, Arc::clone(&decoded));
        Ok(decoded)
    }

    /// Spawns deduplicated background `tokio` tasks to pre-decode `paths` into the cache.
    pub fn prefetch_neighbors(&self, paths: Vec<PathBuf>) {
        for path in paths {
            if self.cache.contains(&path) {
                continue;
            }

            let acquired = self
                .in_flight
                .lock()
                .is_ok_and(|mut set| set.insert(path.clone()));
            if !acquired {
                continue;
            }

            let cache = self.cache.clone();
            let in_flight = Arc::clone(&self.in_flight);
            tokio::spawn(async move {
                if let Ok(decoded) = decode_file_async(path.clone()).await {
                    cache.insert(path.clone(), decoded);
                }
                if let Ok(mut set) = in_flight.lock() {
                    set.remove(&path);
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::media::{DecodedFrame, MediaFormat, MediaMetadata};

    fn fake_media(name: &str, bytes_len: usize) -> Arc<DecodedMedia> {
        Arc::new(DecodedMedia {
            metadata: MediaMetadata {
                path: Some(PathBuf::from(name)),
                file_name: name.to_owned(),
                format: MediaFormat::Png,
                decoder_backend: "test".to_owned(),
                width: 16,
                height: 16,
                file_size_bytes: u64::try_from(bytes_len).unwrap_or(0),
                color_profile: "RGBA8".to_owned(),
                frame_count: 1,
                is_animated: false,
                total_duration: Duration::ZERO,
                nominal_fps: None,
                decode_time: Duration::ZERO,
            },
            frames: vec![DecodedFrame {
                width: 16,
                height: 16,
                rgba: Arc::new(vec![0u8; bytes_len]),
                delay: Duration::ZERO,
            }],
        })
    }

    #[test]
    fn lru_cache_evicts_least_recently_used_under_entry_and_byte_limits() {
        let cache = MediaCache::new(2, 4096);
        let p1 = PathBuf::from("a.png");
        let p2 = PathBuf::from("b.png");
        let p3 = PathBuf::from("c.png");

        cache.insert(p1.clone(), fake_media("a.png", 1024));
        cache.insert(p2.clone(), fake_media("b.png", 1024));
        assert_eq!(cache.len(), 2);

        // Touch p1 so p2 becomes least recently used.
        assert!(cache.get(&p1).is_some());

        cache.insert(p3.clone(), fake_media("c.png", 1024));
        assert_eq!(cache.len(), 2);
        assert!(cache.contains(&p1));
        assert!(!cache.contains(&p2));
        assert!(cache.contains(&p3));

        // Insert a large item exceeding byte budget alongside p1/p3.
        let p4 = PathBuf::from("big.png");
        cache.insert(p4.clone(), fake_media("big.png", 3500));
        assert!(cache.contains(&p4));
        assert_eq!(cache.len(), 1);
    }
}

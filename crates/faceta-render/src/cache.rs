//! Bounded caches for retained raster work.
//!
//! A cache entry is valid while its key is unchanged. Keys encode everything
//! that affects the rasterized result, so a hit needs no re-rasterization and
//! an evicted entry falls back to the reference path.

use std::collections::BTreeMap;

/// What one cache owns at the moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CacheStats {
    /// Entries currently retained.
    pub entries: usize,
    /// Lookups served from the cache.
    pub hits: u64,
    /// Lookups that had to be recomputed.
    pub misses: u64,
    /// Entries dropped to stay within capacity.
    pub evictions: u64,
}

/// A bounded least-recently-used cache keyed by a comparable value.
#[derive(Clone, Debug)]
pub struct Cache<K, V> {
    entries: BTreeMap<K, (V, u64)>,
    capacity: usize,
    tick: u64,
    stats: CacheStats,
}

impl<K: Ord + Clone, V> Cache<K, V> {
    /// Creates a cache that keeps at most `capacity` entries.
    pub fn new(capacity: usize) -> Self {
        Self {
            entries: BTreeMap::new(),
            capacity: capacity.max(1),
            tick: 0,
            stats: CacheStats::default(),
        }
    }

    /// Returns an entry and marks it as recently used.
    pub fn get(&mut self, key: &K) -> Option<&V> {
        self.tick = self.tick.saturating_add(1);
        let tick = self.tick;
        let entry = self.entries.get_mut(key)?;
        entry.1 = tick;
        self.stats.hits = self.stats.hits.saturating_add(1);
        Some(&entry.0)
    }

    /// Stores an entry, evicting the least recently used one when full.
    pub fn insert(&mut self, key: K, value: V) {
        self.tick = self.tick.saturating_add(1);
        if !self.entries.contains_key(&key) && self.entries.len() >= self.capacity {
            let victim = self
                .entries
                .iter()
                .min_by_key(|(_, (_, used))| *used)
                .map(|(key, _)| key.clone());
            if let Some(victim) = victim {
                self.entries.remove(&victim);
                self.stats.evictions = self.stats.evictions.saturating_add(1);
            }
        }
        self.entries.insert(key, (value, self.tick));
        self.stats.entries = self.entries.len();
    }

    /// Counts a miss for a key that must be recomputed.
    pub fn miss(&mut self) {
        self.stats.misses = self.stats.misses.saturating_add(1);
    }

    /// Drops every entry, for example after a device loss.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.stats.entries = 0;
    }

    /// Returns a snapshot of the counters.
    pub fn stats(&self) -> CacheStats {
        self.stats
    }

    /// Returns the configured capacity.
    pub fn capacity(&self) -> usize {
        self.capacity
    }
}

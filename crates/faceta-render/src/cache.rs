//! A bounded LRU keyed by a comparable value and charged by a cost.
//!
//! The cache is a cache, never an authority: a missing entry means the caller
//! recomputes, so eviction can only cost time, never correctness. Every entry
//! carries a cost (bytes for GPU resources, one for the default) and the cache
//! enforces both an entry budget and a total-cost budget, which an entry-count
//! limit alone cannot express when entry sizes vary widely.

use std::collections::BTreeMap;

/// What one cache owns at the moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CacheStats {
    /// Entries currently retained.
    pub entries: usize,
    /// Total cost of the retained entries.
    pub cost: usize,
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
    entries: BTreeMap<K, (V, usize, u64)>,
    capacity: usize,
    budget: usize,
    cost: usize,
    tick: u64,
    stats: CacheStats,
}

impl<K: Ord + Clone, V> Cache<K, V> {
    /// Creates a cache that keeps at most `capacity` entries.
    ///
    /// Each entry is charged one unit of cost, so the capacity is also the
    /// total cost budget.
    pub fn new(capacity: usize) -> Self {
        Self::with_budget(capacity, capacity)
    }

    /// Creates a cache with an entry capacity and a total-cost budget.
    ///
    /// `capacity` bounds the number of entries and `budget` bounds the sum of
    /// their costs, so a handful of large GPU textures cannot occupy the same
    /// memory as thousands of small ones.
    pub fn with_budget(capacity: usize, budget: usize) -> Self {
        Self {
            entries: BTreeMap::new(),
            capacity: capacity.max(1),
            budget: budget.max(1),
            cost: 0,
            tick: 0,
            stats: CacheStats::default(),
        }
    }

    /// Returns an entry and marks it as recently used.
    pub fn get(&mut self, key: &K) -> Option<&V> {
        self.tick = self.tick.saturating_add(1);
        let tick = self.tick;
        let entry = self.entries.get_mut(key)?;
        entry.2 = tick;
        self.stats.hits = self.stats.hits.saturating_add(1);
        Some(&entry.0)
    }

    /// Stores an entry worth one unit of cost.
    pub fn insert(&mut self, key: K, value: V) {
        self.insert_with(key, value, 1);
    }

    /// Stores an entry that costs `cost` units, evicting until it fits.
    ///
    /// An entry whose cost alone exceeds the budget is not stored: retaining
    /// it would break the bound the cache promises.
    pub fn insert_with(&mut self, key: K, value: V, cost: usize) {
        self.tick = self.tick.saturating_add(1);
        if let Some((_, previous, _)) = self.entries.remove(&key) {
            self.cost = self.cost.saturating_sub(previous);
        }
        if cost > self.budget {
            self.stats.evictions = self.stats.evictions.saturating_add(1);
            self.stats.entries = self.entries.len();
            self.stats.cost = self.cost;
            return;
        }
        while !self.entries.is_empty()
            && (self.entries.len() >= self.capacity || self.cost.saturating_add(cost) > self.budget)
        {
            let victim = self
                .entries
                .iter()
                .min_by_key(|(_, (_, _, used))| *used)
                .map(|(key, _)| key.clone());
            let Some(victim) = victim else {
                break;
            };
            if let Some((_, evicted, _)) = self.entries.remove(&victim) {
                self.cost = self.cost.saturating_sub(evicted);
                self.stats.evictions = self.stats.evictions.saturating_add(1);
            }
        }
        self.cost = self.cost.saturating_add(cost);
        self.entries.insert(key, (value, cost, self.tick));
        self.stats.entries = self.entries.len();
        self.stats.cost = self.cost;
    }

    /// Counts a miss for a key that must be recomputed.
    pub fn miss(&mut self) {
        self.stats.misses = self.stats.misses.saturating_add(1);
    }

    /// Drops every entry, for example after a device loss.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.cost = 0;
        self.stats.entries = 0;
        self.stats.cost = 0;
    }

    /// Drops one entry if present, reporting whether it was retained.
    pub fn remove(&mut self, key: &K) -> bool {
        let Some((_, cost, _)) = self.entries.remove(key) else {
            return false;
        };
        self.cost = self.cost.saturating_sub(cost);
        self.stats.entries = self.entries.len();
        self.stats.cost = self.cost;
        true
    }

    /// Returns a snapshot of the counters.
    pub fn stats(&self) -> CacheStats {
        self.stats
    }

    /// Returns the configured entry capacity.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Returns the configured total-cost budget.
    pub fn budget(&self) -> usize {
        self.budget
    }

    /// Returns the total cost currently retained.
    pub fn cost(&self) -> usize {
        self.cost
    }
}

//! Scroll intent and virtualized collection materialization.
//!
//! Both are portable: a presenter supplies the viewport extents and the sizes
//! of items, and Faceta decides what is visible and which items exist.

use std::collections::BTreeSet;

/// A scroll offset in logical units with explicit bounds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scroll {
    offset: f32,
    max: f32,
}

/// A scroll command addressed to one container.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum ScrollCommand {
    /// Move by a delta in logical units.
    By(f32),
    /// Move to an absolute offset.
    To(f32),
    /// Bring the given range fully into view.
    IntoView {
        /// Start of the range in content units.
        start: f32,
        /// End of the range in content units.
        end: f32,
    },
    /// Return to the origin.
    Home,
}

impl Scroll {
    /// Creates a scroll state with the given content and viewport extents.
    pub fn new(content: f32, viewport: f32) -> Self {
        Self {
            offset: 0.0,
            max: (content - viewport).max(0.0),
        }
    }

    /// Returns the current offset.
    pub fn offset(self) -> f32 {
        self.offset
    }

    /// Returns the largest reachable offset.
    pub fn max(self) -> f32 {
        self.max
    }

    /// Applies a command, clamping to the reachable range.
    ///
    /// Returns the offset after the command.
    pub fn apply(&mut self, command: ScrollCommand, viewport: f32) -> f32 {
        let target = match command {
            ScrollCommand::By(delta) => self.offset + delta,
            ScrollCommand::To(offset) => offset,
            ScrollCommand::IntoView { start, end } => {
                if start < self.offset {
                    start
                } else if end > self.offset + viewport {
                    end - viewport
                } else {
                    self.offset
                }
            }
            ScrollCommand::Home => 0.0,
        };
        self.offset = target.clamp(0.0, self.max);
        self.offset
    }
}

/// A virtualized collection with stable keys and a bounded materialization.
#[derive(Clone, Debug)]
pub struct VirtualList<K> {
    keys: Vec<K>,
    sizes: Vec<f32>,
    offset: f32,
    viewport: f32,
    overscan: usize,
    budget: usize,
    anchor: Option<K>,
}

impl<K: Clone + PartialEq> VirtualList<K> {
    /// Creates a list whose items have the supplied sizes.
    pub fn new(keys: Vec<K>, sizes: Vec<f32>, viewport: f32) -> Self {
        let anchor = keys.first().cloned();
        Self {
            keys,
            sizes,
            offset: 0.0,
            viewport,
            overscan: 1,
            budget: 64,
            anchor,
        }
    }

    /// Sets how many items beyond the viewport stay materialized.
    pub fn with_overscan(mut self, overscan: usize) -> Self {
        self.overscan = overscan;
        self
    }

    /// Caps how many items may be materialized at once.
    pub fn with_budget(mut self, budget: usize) -> Self {
        self.budget = budget.max(1);
        self
    }

    /// Scrolls to an offset, keeping the topmost visible item anchored.
    pub fn scroll_to(&mut self, offset: f32) {
        self.offset = offset.max(0.0);
        if let Some(first) = self.visible().first().copied() {
            self.anchor = self.keys.get(first).cloned();
        }
    }

    /// Inserts an item, keeping the anchored item in place.
    pub fn insert(&mut self, index: usize, key: K, size: f32) {
        let index = index.min(self.keys.len());
        self.keys.insert(index, key);
        self.sizes.insert(index.min(self.sizes.len()), size);
        self.restore_anchor();
    }

    /// Corrects an item's size, keeping the anchored item in place.
    pub fn resize(&mut self, index: usize, size: f32) {
        if let Some(current) = self.sizes.get_mut(index) {
            *current = size;
        }
        self.restore_anchor();
    }

    /// Returns the total content size.
    pub fn content(&self) -> f32 {
        self.sizes.iter().sum()
    }

    /// Returns the indices currently materialized, within the budget.
    pub fn visible(&self) -> Vec<usize> {
        let mut indices = Vec::new();
        let mut position = 0.0;
        for (index, size) in self.sizes.iter().enumerate() {
            let start = position;
            let end = position + size;
            position = end;
            let before = end < self.offset;
            let after = start > self.offset + self.viewport;
            if before || after {
                continue;
            }
            indices.push(index);
        }
        let first = indices.first().copied().unwrap_or(0);
        let last = indices.last().copied().unwrap_or(0);
        let start = first.saturating_sub(self.overscan);
        let end = (last + self.overscan + 1).min(self.keys.len());
        let start = end.saturating_sub(self.budget).max(start.min(end));
        (start..end).collect()
    }

    /// Returns the keys currently materialized.
    pub fn visible_keys(&self) -> BTreeSet<&K>
    where
        K: Ord,
    {
        self.visible()
            .into_iter()
            .filter_map(|index| self.keys.get(index))
            .collect()
    }

    /// Puts the anchored item back at the top of the viewport after a
    /// structural or size change above it.
    fn restore_anchor(&mut self) {
        let Some(anchor) = self.anchor.clone() else {
            return;
        };
        let Some(index) = self.keys.iter().position(|key| *key == anchor) else {
            return;
        };
        self.offset = self.sizes.iter().take(index).sum();
    }
}

//! Bounded undo and redo over confirmed document revisions.

use std::collections::VecDeque;

use super::Document;

/// The default number of confirmed revisions kept for undo.
pub const CAPACITY: usize = 128;

/// A bounded history of accepted document states.
#[derive(Clone, Debug)]
pub struct History {
    past: VecDeque<Document>,
    future: Vec<Document>,
    capacity: usize,
}

impl History {
    /// Starts a history from the current confirmed document.
    pub fn new(current: Document) -> Self {
        Self::with_capacity(current, CAPACITY)
    }

    /// Starts a history that keeps at most `capacity` earlier states.
    pub fn with_capacity(current: Document, capacity: usize) -> Self {
        let mut past = VecDeque::new();
        past.push_back(current);
        Self {
            past,
            future: Vec::new(),
            capacity: capacity.max(1),
        }
    }

    /// Records a new confirmed state and drops the redo stack.
    pub fn record(&mut self, document: Document) {
        if self.past.back() == Some(&document) {
            return;
        }
        self.past.push_back(document);
        while self.past.len() > self.capacity {
            self.past.pop_front();
        }
        self.future.clear();
    }

    /// Returns the previous state, if any.
    pub fn undo(&mut self) -> Option<Document> {
        if self.past.len() <= 1 {
            return None;
        }
        let current = self.past.pop_back()?;
        self.future.push(current);
        self.past.back().cloned()
    }

    /// Returns the next state, if any.
    pub fn redo(&mut self) -> Option<Document> {
        let next = self.future.pop()?;
        self.past.push_back(next.clone());
        Some(next)
    }
}

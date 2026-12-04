//! Bounded subscriptions that never slow the runtime.
//!
//! A subscriber owns its own queue. When it falls behind, older events are
//! dropped and the subscriber is told it has a gap, so it can resynchronize
//! from a snapshot instead of blocking the publisher.

use std::collections::VecDeque;

use faceta_core::runtime::{Revision, Snapshot};

use super::cursor::{Cursor, Resume, resume};

/// One published revision delivered to a subscriber.
#[derive(Clone, Debug)]
pub struct Event {
    /// Revision the event describes.
    pub revision: Revision,
    /// Snapshot available for resynchronization.
    pub snapshot: std::sync::Arc<Snapshot>,
}

/// A bounded stream of revisions with explicit gap reporting.
#[derive(Debug)]
pub struct Subscription {
    cursor: Cursor,
    pending: VecDeque<Event>,
    capacity: usize,
    lagging: bool,
}

impl Subscription {
    /// Opens a subscription at a known revision.
    pub fn new(revision: Revision, capacity: usize) -> Self {
        Self {
            cursor: Cursor::at(revision),
            pending: VecDeque::new(),
            capacity: capacity.max(1),
            lagging: false,
        }
    }

    /// Returns the last revision the subscriber consumed.
    pub fn cursor(&self) -> Cursor {
        self.cursor
    }

    /// Reports whether events were dropped since the last read.
    pub fn is_lagging(&self) -> bool {
        self.lagging
    }

    /// Offers a published revision without blocking the publisher.
    ///
    /// When the queue is full the oldest event is dropped and the subscriber
    /// is marked as lagging.
    pub fn offer(&mut self, event: Event) {
        if self.pending.len() == self.capacity {
            self.pending.pop_front();
            self.lagging = true;
        }
        self.pending.push_back(event);
    }

    /// Takes the next event the subscriber can apply without a gap.
    ///
    /// After a gap this returns `None` until [`Subscription::resync`].
    pub fn next_event(&mut self) -> Option<Event> {
        if self.lagging {
            return None;
        }
        let event = self.pending.front()?;
        if !matches!(
            resume(self.cursor, event.revision),
            Resume::Next(_) | Resume::Current
        ) {
            self.lagging = true;
            return None;
        }
        let event = self.pending.pop_front()?;
        self.cursor = Cursor::at(event.revision);
        Some(event)
    }

    /// Drops the backlog and resumes at a snapshot revision.
    pub fn resync(&mut self, snapshot: std::sync::Arc<Snapshot>) {
        self.pending.clear();
        self.lagging = false;
        self.cursor = Cursor::at(snapshot.revision());
        self.pending.push_back(Event {
            revision: snapshot.revision(),
            snapshot,
        });
    }
}

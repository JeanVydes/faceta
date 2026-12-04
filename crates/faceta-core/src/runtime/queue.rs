//! FIFO admission and capacity shared by host commands and deferred work.

use std::{collections::VecDeque, num::NonZeroUsize};

use crate::identity::RuntimeId;

use super::{CommandId, SubmitError};

pub(super) struct Queue<C> {
    runtime: RuntimeId,
    commands: VecDeque<Queued<C>>,
    capacity: NonZeroUsize,
    last_sequence: u64,
}

pub(super) struct Queued<C> {
    pub(super) id: CommandId,
    pub(super) command: C,
}

/// A queued message with the deadline at which it becomes runnable.
pub(super) type Scheduled<C> = (std::time::Duration, Queued<C>);

impl<C> Queue<C> {
    pub(super) fn new(runtime: RuntimeId, capacity: NonZeroUsize) -> Self {
        Self {
            runtime,
            commands: VecDeque::new(),
            capacity,
            last_sequence: 0,
        }
    }

    pub(super) fn reserve(&mut self, command: C, staged: usize) -> Result<Queued<C>, SubmitError> {
        if staged >= self.capacity.get().saturating_sub(self.commands.len()) {
            return Err(SubmitError::Full);
        }
        let sequence = self
            .last_sequence
            .checked_add(1)
            .ok_or(SubmitError::SequenceExhausted)?;
        self.last_sequence = sequence;
        Ok(Queued {
            id: CommandId {
                runtime: self.runtime,
                sequence,
            },
            command,
        })
    }

    pub(super) fn push(&mut self, queued: Queued<C>) {
        self.commands.push_back(queued);
    }

    pub(super) fn pop(&mut self) -> Option<Queued<C>> {
        self.commands.pop_front()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    pub(super) fn capacity(&self) -> usize {
        self.capacity.get()
    }
}

//! Retained slot storage with explicit generation retirement.

use super::{NodeId, RuntimeId};

pub(crate) struct Arena<T> {
    runtime: RuntimeId,
    slots: Vec<Slot<T>>,
    free: Vec<usize>,
}

enum Slot<T> {
    Occupied { generation: u64, value: T },
    Vacant { generation: u64 },
    Retired,
}

impl<T> Arena<T> {
    pub(crate) fn new(runtime: RuntimeId) -> Self {
        Self {
            runtime,
            slots: Vec::new(),
            free: Vec::new(),
        }
    }

    pub(crate) fn insert(&mut self, value: T) -> Option<NodeId> {
        let (slot, generation) = match self.free.pop() {
            Some(slot) => {
                let entry = self.slots.get_mut(slot)?;
                let Slot::Vacant { generation } = *entry else {
                    return None;
                };
                *entry = Slot::Occupied { generation, value };
                (slot, generation)
            }
            None => {
                let slot = self.slots.len();
                let generation = 0;
                self.slots.push(Slot::Occupied { generation, value });
                (slot, generation)
            }
        };

        Some(NodeId {
            runtime: self.runtime,
            slot,
            generation,
        })
    }

    pub(crate) fn get(&self, id: NodeId) -> Option<&T> {
        if id.runtime != self.runtime {
            return None;
        }
        match self.slots.get(id.slot)? {
            Slot::Occupied { generation, value } if *generation == id.generation => Some(value),
            Slot::Occupied { .. } | Slot::Vacant { .. } | Slot::Retired => None,
        }
    }

    pub(crate) fn get_mut(&mut self, id: NodeId) -> Option<&mut T> {
        if id.runtime != self.runtime {
            return None;
        }
        match self.slots.get_mut(id.slot)? {
            Slot::Occupied { generation, value } if *generation == id.generation => Some(value),
            Slot::Occupied { .. } | Slot::Vacant { .. } | Slot::Retired => None,
        }
    }

    pub(crate) fn remove(&mut self, id: NodeId) -> Option<()> {
        if id.runtime != self.runtime {
            return None;
        }
        let slot = self.slots.get_mut(id.slot)?;
        let Slot::Occupied { generation, .. } = *slot else {
            return None;
        };
        if generation != id.generation {
            return None;
        }

        *slot = match generation.checked_add(1) {
            Some(generation) => {
                self.free.push(id.slot);
                Slot::Vacant { generation }
            }
            None => Slot::Retired,
        };
        Some(())
    }
}

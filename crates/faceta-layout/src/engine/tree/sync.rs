//! Bringing the retained tree in line with a projection.

use std::{collections::HashMap, hash::Hash};

use taffy::prelude::NodeId;

use super::{Entry, LayoutTree, Synced};
use crate::{
    LayoutError, LayoutItem,
    engine::{MAX_DEPTH, style},
};

impl<K: Copy + Eq + Hash> LayoutTree<K> {
    /// Makes the retained tree match a projection.
    ///
    /// The items must be in parent-before-child order, as the reference path
    /// requires. A retained node keeps its solver identity, an absent node is
    /// removed, children are reordered to the declared order, and a style is
    /// written only when it differs from the one the solver holds.
    ///
    /// Layout styles that differ are written even when they only affect paint
    /// ordering, but a caller that never passes a changed [`LayoutStyle`] pays
    /// nothing: an identical style is not written, so nothing is dirtied.
    ///
    /// [`LayoutStyle`]: crate::LayoutStyle
    ///
    /// # Errors
    ///
    /// Rejects duplicate identities, a parent that is absent or declared after
    /// its child, nesting beyond the limit, and solver failures.
    pub fn sync<'a>(
        &mut self,
        items: impl IntoIterator<Item = LayoutItem<'a, K>>,
    ) -> Result<Synced, LayoutError<std::convert::Infallible>> {
        let items: Vec<LayoutItem<'a, K>> = items.into_iter().collect();
        self.ensure_root()?;
        let next = self.mount(&items)?;
        let synced = self.apply(&items, &next)?;
        self.index = next
            .iter()
            .enumerate()
            .map(|(at, entry)| (entry.id, at))
            .collect();
        self.entries = next;
        Ok(synced)
    }

    /// Mounts the solver root the first time the tree is used.
    fn ensure_root(&mut self) -> Result<(), LayoutError<std::convert::Infallible>> {
        if self.root.is_some() {
            return Ok(());
        }
        let root = self
            .tree
            .new_leaf(style::convert(&crate::LayoutStyle::default()))?;
        self.root = Some(root);
        Ok(())
    }

    /// Validates the projection and resolves one entry per item.
    fn mount<'a>(
        &mut self,
        items: &[LayoutItem<'a, K>],
    ) -> Result<Vec<Entry<K>>, LayoutError<std::convert::Infallible>> {
        let mut seen = std::collections::HashSet::with_capacity(items.len());
        let mut next: Vec<Entry<K>> = Vec::with_capacity(items.len());
        let mut position: HashMap<K, usize> = HashMap::with_capacity(items.len());
        for item in items {
            if !seen.insert(item.id) {
                return Err(LayoutError::DuplicateNode);
            }
            let (parent, depth) = match item.parent {
                None => (None, 1),
                Some(parent) => {
                    let at = position.get(&parent).ok_or(LayoutError::MissingParent)?;
                    let entry = next.get(*at).ok_or(LayoutError::MissingParent)?;
                    (Some(parent), entry.depth.saturating_add(1))
                }
            };
            if depth > MAX_DEPTH {
                return Err(LayoutError::TooDeep);
            }
            let solver = match self
                .index
                .get(&item.id)
                .and_then(|at| self.entries.get(*at))
            {
                Some(entry) => entry.solver,
                None => self
                    .tree
                    .new_leaf_with_context(style::convert(item.style), item.id)?,
            };
            position.insert(item.id, next.len());
            next.push(Entry {
                id: item.id,
                parent,
                solver,
                depth,
                style: item.style.clone(),
            });
        }
        Ok(next)
    }

    /// Writes styles, detaches removed nodes and restores child order.
    fn apply<'a>(
        &mut self,
        items: &[LayoutItem<'a, K>],
        next: &[Entry<K>],
    ) -> Result<Synced, LayoutError<std::convert::Infallible>> {
        let previous_position =
            sibling_positions(self.entries.iter().map(|entry| (entry.id, entry.parent)));
        let next_position = sibling_positions(next.iter().map(|entry| (entry.id, entry.parent)));

        let mut synced = Synced::default();
        for (item, entry) in items.iter().zip(next) {
            let previous = self
                .index
                .get(&entry.id)
                .and_then(|at| self.entries.get(*at));
            // Converting compares cheap fields first and borrows track lists,
            // so the portable comparison rejects an unchanged style before any
            // solver style is built.
            let restyled = previous.is_none_or(|previous| previous.style != *item.style);
            if restyled {
                self.tree
                    .set_style(entry.solver, style::convert(item.style))?;
            }
            let moved = previous.is_some_and(|previous| {
                previous.parent != entry.parent
                    || previous_position.get(&entry.id) != next_position.get(&entry.id)
            });
            match previous {
                None => synced.inserted = synced.inserted.saturating_add(1),
                Some(_) if restyled || moved => synced.updated = synced.updated.saturating_add(1),
                Some(_) => synced.unchanged = synced.unchanged.saturating_add(1),
            }
        }

        let kept: std::collections::HashSet<K> = next.iter().map(|entry| entry.id).collect();
        let removed: Vec<NodeId> = self
            .entries
            .iter()
            .filter(|entry| !kept.contains(&entry.id))
            .map(|entry| entry.solver)
            .collect();
        // Entries are parent-before-child, so a parent is detached before its
        // children and each removal leaves the rest of the tree consistent.
        for solver in removed {
            self.tree.remove(solver)?;
            synced.removed = synced.removed.saturating_add(1);
        }

        let mut groups: HashMap<Option<K>, Vec<NodeId>> = HashMap::new();
        for entry in next {
            groups.entry(entry.parent).or_default().push(entry.solver);
        }
        let root_children = groups.remove(&None).unwrap_or_default();
        let root = self.root.ok_or(LayoutError::MissingParent)?;
        self.replace_children(root, &root_children)?;
        for entry in next {
            let children = groups.remove(&Some(entry.id)).unwrap_or_default();
            self.replace_children(entry.solver, &children)?;
        }
        Ok(synced)
    }

    fn replace_children(
        &mut self,
        parent: NodeId,
        children: &[NodeId],
    ) -> Result<(), LayoutError<std::convert::Infallible>> {
        if self.tree.children(parent)? == children {
            return Ok(());
        }
        self.tree.set_children(parent, children)?;
        Ok(())
    }
}

/// Maps each node to its index among its siblings, in tree order.
fn sibling_positions<K: Copy + Eq + Hash>(
    entries: impl Iterator<Item = (K, Option<K>)>,
) -> HashMap<K, usize> {
    let mut next: HashMap<Option<K>, usize> = HashMap::new();
    let mut positions = HashMap::new();
    for (id, parent) in entries {
        let slot = next.entry(parent).or_default();
        positions.insert(id, *slot);
        *slot = slot.saturating_add(1);
    }
    positions
}

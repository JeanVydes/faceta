//! Retains compatible nodes and publishes their ordered structural projection.
//!
//! Identity is scoped to the siblings under one parent. A node keeps its
//! handle across revisions when its semantic path, parent, and component kind
//! still match. A reorder preserves every compatible instance and only marks
//! the moved ones dirty.

use std::collections::{BTreeMap, BTreeSet};

use crate::{
    identity::{Arena, NodeId, RuntimeId, SemanticPath},
    view::{Dirty, Node, NodeKind, NodeSnapshot, Properties},
};

use super::{ActionRequest, Fault, Rejection};

/// What one reconciliation did to the retained instances.
///
/// These are structural counts of the registry itself: a node is `inserted`
/// when it mounts a new retained instance, `updated` when its identity is
/// kept, `removed` when it is retired, and `unchanged` when a kept instance
/// reports no dirty phase. A kept instance that changed is counted in
/// `updated` only, so `inserted + updated + removed` matches the projection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reconciled {
    /// Paths that mounted a new retained instance.
    pub inserted: usize,
    /// Paths that kept their instance.
    pub updated: usize,
    /// Instances retired because their path disappeared or changed kind.
    pub removed: usize,
    /// Kept instances whose dirty phases are all clear.
    pub unchanged: usize,
}

pub(super) struct Registry<M> {
    instances: Arena<Retained<M>>,
    paths: BTreeMap<SemanticPath, NodeId>,
    /// The published child order of each parent, including roots under `None`.
    order: BTreeMap<Option<SemanticPath>, Vec<SemanticPath>>,
}

struct Retained<M> {
    parent: Option<NodeId>,
    kind: NodeKind,
    properties: Properties<M>,
}

struct Prepared<M> {
    path: SemanticPath,
    parent: Option<SemanticPath>,
    kind: NodeKind,
    properties: Properties<M>,
}

impl<M> Registry<M> {
    pub(super) fn new(runtime: RuntimeId) -> Self {
        Self {
            instances: Arena::new(runtime),
            paths: BTreeMap::new(),
            order: BTreeMap::new(),
        }
    }

    /// Reports whether a handle still names a live retained node.
    pub(super) fn is_live(&self, id: NodeId) -> bool {
        self.instances.get(id).is_some()
    }

    pub(super) fn message(&self, request: ActionRequest) -> Result<M, Rejection> {
        let instance = self
            .instances
            .get(request.target)
            .ok_or(Rejection::StaleTarget)?;
        Ok(instance
            .properties
            .message(request.action, &request.payload)?)
    }

    pub(super) fn reconcile(
        &mut self,
        roots: Vec<Node<M>>,
    ) -> Result<(Vec<NodeSnapshot>, Reconciled), Fault> {
        let mut counts = Reconciled::default();
        let (entries, paths) = prepare(roots)?;
        self.remove_absent(&paths, &entries, &mut counts)?;

        let mut siblings: BTreeMap<Option<SemanticPath>, Vec<SemanticPath>> = BTreeMap::new();
        for entry in &entries {
            siblings
                .entry(entry.parent.clone())
                .or_default()
                .push(entry.path.clone());
        }

        let mut projection = Vec::with_capacity(entries.len());
        for entry in entries {
            let parent = entry
                .parent
                .clone()
                .map(|path| {
                    self.paths
                        .get(&path)
                        .copied()
                        .ok_or(Fault::InvalidParent(path))
                })
                .transpose()?;
            let position = siblings
                .get(&entry.parent)
                .and_then(|order| order.iter().position(|path| *path == entry.path))
                .ok_or_else(|| Fault::InvalidOrder(entry.path.clone()))?;
            let moved = self.moved(entry.parent.as_ref(), position, &entry.path);
            let id = self.paths.get(&entry.path).copied();
            let fresh = match id {
                None => true,
                Some(id) => self.instances.get(id).is_none_or(|retained| {
                    retained.kind != entry.kind || retained.parent != parent
                }),
            };
            let node = self.retain(
                entry.path,
                Retained {
                    parent,
                    kind: entry.kind,
                    properties: entry.properties,
                },
                moved,
                fresh,
            )?;
            if fresh {
                counts.inserted = counts.inserted.saturating_add(1);
            } else {
                counts.updated = counts.updated.saturating_add(1);
                if !node.dirty().any() {
                    counts.unchanged = counts.unchanged.saturating_add(1);
                }
            }
            projection.push(node);
        }

        self.order = siblings;
        Ok((projection, counts))
    }

    /// Reports whether a path changed its index among the siblings of a parent.
    fn moved(&self, parent: Option<&SemanticPath>, position: usize, path: &SemanticPath) -> bool {
        self.order
            .get(&parent.cloned())
            .and_then(|previous| previous.get(position))
            .is_some_and(|previous| previous != path)
    }

    fn remove_absent(
        &mut self,
        paths: &BTreeSet<SemanticPath>,
        entries: &[Prepared<M>],
        counts: &mut Reconciled,
    ) -> Result<(), Fault> {
        let mut failure = None;
        let mut retired = 0;
        self.paths.retain(|path, id| {
            if paths.contains(path) {
                return true;
            }
            if self.instances.remove(*id).is_none() {
                failure.get_or_insert(Fault::InvalidSlot(*id));
            } else {
                retired += 1;
            }
            false
        });
        if failure.is_none() {
            // A path kept its identity only if the kind and parent still match.
            for entry in entries {
                let Some(id) = self.paths.get(&entry.path).copied() else {
                    continue;
                };
                let Some(retained) = self.instances.get(id) else {
                    failure.get_or_insert(Fault::InvalidSlot(id));
                    continue;
                };
                if retained.kind != entry.kind {
                    if self.instances.remove(id).is_none() {
                        failure.get_or_insert(Fault::InvalidSlot(id));
                    } else {
                        retired += 1;
                    }
                    self.paths.remove(&entry.path);
                }
            }
        }
        counts.removed = counts.removed.saturating_add(retired);
        failure.map_or(Ok(()), Err)
    }

    fn retain(
        &mut self,
        path: SemanticPath,
        next: Retained<M>,
        moved: bool,
        fresh: bool,
    ) -> Result<NodeSnapshot, Fault> {
        if let Some(id) = self.paths.get(&path).copied()
            && !fresh
        {
            let previous = self.instances.get(id).ok_or(Fault::InvalidSlot(id))?;
            let dirty = Self::dirty(&previous.properties, &next.properties, moved);
            let node = next
                .properties
                .snapshot(id, next.parent, path.clone(), dirty);
            let current = self.instances.get_mut(id).ok_or(Fault::InvalidSlot(id))?;
            *current = next;
            return Ok(node);
        }

        if let Some(id) = self.paths.get(&path).copied() {
            self.instances.remove(id).ok_or(Fault::InvalidSlot(id))?;
            self.paths.remove(&path);
        }
        let id = self.instances.insert(next).ok_or(Fault::InvalidFreeSlot)?;
        let current = self.instances.get(id).ok_or(Fault::InvalidSlot(id))?;
        self.paths.insert(path.clone(), id);
        Ok(current
            .properties
            .snapshot(id, current.parent, path, Dirty::all()))
    }

    fn dirty(previous: &Properties<M>, next: &Properties<M>, moved: bool) -> Dirty {
        Dirty {
            semantics: previous.semantic_snapshot() != next.semantic_snapshot(),
            layout: previous.layout != next.layout || previous.content != next.content,
            style: previous.style != next.style || previous.caret != next.caret,
            moved,
        }
    }
}

fn prepare<M>(roots: Vec<Node<M>>) -> Result<(Vec<Prepared<M>>, BTreeSet<SemanticPath>), Fault> {
    let mut pending: Vec<_> = roots.into_iter().rev().map(|node| (None, node)).collect();
    let mut entries = Vec::new();
    let mut paths = BTreeSet::new();
    while let Some((
        parent,
        Node {
            key,
            kind,
            properties,
            children,
        },
    )) = pending.pop()
    {
        let path = SemanticPath::for_child(parent.as_ref(), &key);
        if !paths.insert(path.clone()) {
            return Err(Fault::DuplicatePath(path));
        }
        pending.extend(
            children
                .into_iter()
                .rev()
                .map(|child| (Some(path.clone()), child)),
        );
        entries.push(Prepared {
            path,
            parent,
            kind,
            properties,
        });
    }
    Ok((entries, paths))
}

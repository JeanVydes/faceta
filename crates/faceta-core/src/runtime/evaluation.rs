//! Dependency-aware evaluation of view bodies: watches and memoized subtrees.
//!
//! A view runs through a [`ViewContext`]. The context records the state
//! projections a body watches, keyed by a [`DependencyKey`] the application
//! chooses, and it retains the nodes a memoized body produced. A memo is
//! reused only when every projection it recorded was watched earlier in the
//! same pass and still fingerprints the same.
//!
//! The store is a cache, never an authority: it holds no application state, and
//! a missing entry only means a body runs again. [`MemoStore`] is owned by the
//! runtime and kept across turns. A pass drops the entries it did not visit when
//! it finishes, so removed components release their registrations; a context
//! that is dropped without finishing keeps the store as it was.

mod fingerprint;

use std::collections::{BTreeMap, BTreeSet};

use crate::view::Node;

pub use fingerprint::{Fingerprint, Fingerprinted, Fnv, Hashed, fingerprint};

/// Names one app-declared state projection a view body depends on.
///
/// The key is a free-form name owned by the application, such as
/// `"document.title"`. Two `watch` calls with the same key describe the same
/// projection, so one key must never stand for two different values.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DependencyKey(String);

impl DependencyKey {
    /// Creates a key from any string-like name.
    pub fn new(name: impl Into<String>) -> Self {
        Self(name.into())
    }

    /// Returns the projection name.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for DependencyKey {
    fn from(name: &str) -> Self {
        Self(name.to_owned())
    }
}

impl From<String> for DependencyKey {
    fn from(name: String) -> Self {
        Self(name)
    }
}

impl From<&String> for DependencyKey {
    fn from(name: &String) -> Self {
        Self(name.clone())
    }
}

impl std::fmt::Display for DependencyKey {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        output.write_str(&self.0)
    }
}

/// What one full evaluation pass did, counted at the body boundary.
///
/// These are actual executions, not dirty flags: `evaluated` counts memo
/// bodies that ran, `skipped` counts memos answered from the store, `watched`
/// counts projections fingerprinted (once per distinct key per pass), and
/// `nodes` counts the roots the application's view produced.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewWork {
    /// Memo bodies that executed.
    pub evaluated: usize,
    /// Memos reused without executing their body.
    pub skipped: usize,
    /// Watched projections fingerprinted, once per distinct key per pass.
    pub watched: usize,
    /// Roots produced by the application's composed view.
    pub nodes: usize,
}

/// One retained memo: the projections its last run watched and its nodes.
struct Entry<M> {
    /// Transitive dependencies: what the body watched directly, plus what the
    /// memos it called recorded. Reuse is valid only if all of them match.
    watched: BTreeMap<DependencyKey, Fingerprinted>,
    node: Node<M>,
}

/// Retained memo bodies keyed by the application's memo key.
///
/// The runtime owns one store per application and keeps it across turns. An
/// entry is used only when every dependency it recorded was watched in the
/// same pass with the same fingerprint; otherwise the body runs again.
/// After each complete pass, entries not visited are dropped.
pub struct MemoStore<M> {
    entries: BTreeMap<DependencyKey, Entry<M>>,
}

impl<M> MemoStore<M> {
    /// Creates an empty store.
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    /// Returns how many memo entries are retained.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Reports whether no memo entry is retained.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns the keys of the retained entries, in sorted order.
    pub fn keys(&self) -> impl ExactSizeIterator<Item = &DependencyKey> {
        self.entries.keys()
    }

    /// Drops every retained entry.
    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

impl<M> Default for MemoStore<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M> std::fmt::Debug for MemoStore<M> {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        output
            .debug_struct("MemoStore")
            .field("entries", &self.entries.len())
            .finish()
    }
}

/// The bookkeeping of one pass.
#[derive(Default)]
struct Pass {
    work: ViewWork,
    /// Memo keys consulted this pass; unvisited entries are dropped at the end.
    visited: BTreeSet<DependencyKey>,
    /// Memo keys currently evaluating, innermost last, for cycle detection.
    evaluating: Vec<DependencyKey>,
    /// Fingerprint of every projection watched so far in this pass.
    observed: BTreeMap<DependencyKey, Fingerprinted>,
    /// One dependency set per evaluating memo, innermost last.
    scopes: Vec<BTreeMap<DependencyKey, Fingerprinted>>,
}

/// The evaluation context handed to one view body.
///
/// The context records watches and memo decisions for a single pass. A body
/// receives it by mutable reference, so a nested body runs through the same
/// context and contributes to the same counts.
pub struct ViewContext<'a, M> {
    store: &'a mut MemoStore<M>,
    pass: Pass,
}

impl<'a, M> ViewContext<'a, M> {
    /// Creates a context that evaluates against `store`.
    pub fn new(store: &mut MemoStore<M>) -> ViewContext<'_, M> {
        ViewContext {
            store,
            pass: Pass::default(),
        }
    }

    /// Declares that the current body depends on one state projection.
    ///
    /// The value is fingerprinted once per pass: a later `watch` of the same
    /// key reuses the first fingerprint instead of hashing the value again,
    /// and the projection is recorded as a dependency of every enclosing memo.
    pub fn watch(&mut self, key: impl Into<DependencyKey>, value: impl Fingerprint) {
        let key = key.into();
        let observed = match self.pass.observed.get(&key) {
            Some(known) => *known,
            None => {
                let computed = fingerprint(&value);
                self.pass.work.watched = self.pass.work.watched.saturating_add(1);
                self.pass.observed.insert(key.clone(), computed);
                computed
            }
        };
        if let Some(scope) = self.pass.scopes.last_mut() {
            scope.insert(key, observed);
        }
    }

    /// Evaluates `body` once per dependency state and reuses its nodes after.
    ///
    /// On the first pass, or when any projection recorded for `key` changed,
    /// the body runs and its result is stored with the projections it watched.
    /// Otherwise the stored nodes are returned without running the body.
    ///
    /// A recorded projection that has not been watched yet in this pass is
    /// treated as changed, because a fingerprint can only be computed from a
    /// value the application supplies. Applications that want reuse therefore
    /// watch a projection before consulting the memos that depend on it.
    ///
    /// A memo whose key is already evaluating higher in the same pass does not
    /// recurse into the store: it runs the body without memoizing it, so the
    /// pass terminates deterministically instead of growing the stack until a
    /// cycle is discovered. Mutually recursive memo keys are thus evaluated
    /// eagerly, and termination is the application's responsibility.
    pub fn memo(
        &mut self,
        key: impl Into<DependencyKey>,
        body: impl FnOnce(&mut Self) -> Node<M>,
    ) -> Node<M> {
        let key = key.into();
        self.pass.visited.insert(key.clone());

        if self.pass.evaluating.contains(&key) {
            return self.call(&key, body, false);
        }
        if let Some(entry) = self.store.entries.get(&key)
            && self.matches(&entry.watched)
        {
            let recorded = entry.watched.clone();
            let node = entry.node.clone();
            self.pass.work.skipped = self.pass.work.skipped.saturating_add(1);
            self.merge(&recorded);
            return node;
        }
        self.call(&key, body, true)
    }

    /// Runs one body in its own dependency scope and records its work.
    fn call(
        &mut self,
        key: &DependencyKey,
        body: impl FnOnce(&mut Self) -> Node<M>,
        memoized: bool,
    ) -> Node<M> {
        self.pass.scopes.push(BTreeMap::new());
        self.pass.evaluating.push(key.clone());
        let node = body(self);
        self.pass.evaluating.pop();
        let watched = self.pass.scopes.pop().unwrap_or_default();
        self.pass.work.evaluated = self.pass.work.evaluated.saturating_add(1);
        if memoized {
            self.store.entries.insert(
                key.clone(),
                Entry {
                    watched: watched.clone(),
                    node: node.clone(),
                },
            );
        }
        self.merge(&watched);
        node
    }

    /// Reports whether every recorded projection was watched and unchanged.
    fn matches(&self, recorded: &BTreeMap<DependencyKey, Fingerprinted>) -> bool {
        recorded
            .iter()
            .all(|(key, expected)| self.pass.observed.get(key) == Some(expected))
    }

    /// Adds a finished memo's dependencies to the enclosing memo, if any.
    ///
    /// The enclosing entry must record them too: a parent that reuses a child
    /// depends on everything the child depended on, even when the parent body
    /// never watched those projections itself.
    fn merge(&mut self, watched: &BTreeMap<DependencyKey, Fingerprinted>) {
        if let Some(scope) = self.pass.scopes.last_mut() {
            for (key, value) in watched {
                scope.entry(key.clone()).or_insert(*value);
            }
        }
    }

    /// Returns the work counted so far in this pass.
    pub fn work(&self) -> ViewWork {
        self.pass.work
    }

    /// Declares how many roots the application's view produced.
    ///
    /// Nodes inside a reused memo were not evaluated, so they are not counted.
    pub fn count_nodes(&mut self, nodes: usize) {
        self.pass.work.nodes = self.pass.work.nodes.saturating_add(nodes);
    }

    /// Returns the memo keys consulted during this pass, sorted.
    pub fn visited(&self) -> impl ExactSizeIterator<Item = &DependencyKey> {
        self.pass.visited.iter()
    }

    /// Ends the pass, dropping memo entries it did not visit.
    ///
    /// Returns the work of the pass.
    pub fn finish(self) -> ViewWork {
        let visited = self.pass.visited;
        self.store.entries.retain(|key, _| visited.contains(key));
        self.pass.work
    }
}

impl<M> std::fmt::Debug for ViewContext<'_, M> {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        output
            .debug_struct("ViewContext")
            .field("work", &self.pass.work)
            .field("evaluating", &self.pass.evaluating)
            .finish()
    }
}

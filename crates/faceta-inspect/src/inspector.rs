//! A text inspector for a live projection.
//!
//! The inspector renders a snapshot as an indented tree with each node's
//! handle, role, name, available actions, and dirty phases. It is the same
//! information the RPC tree query exposes, in a form a developer reads in a
//! terminal or a log.

use std::fmt::Write as _;

use faceta_core::runtime::Snapshot;

/// Options for one inspection dump.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// Include semantic roles and names.
    pub semantics: bool,
    /// Include the actions each node advertises.
    pub actions: bool,
    /// Include the phases that changed in this revision.
    pub dirty: bool,
    /// Include the semantic path on every line.
    pub paths: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            semantics: true,
            actions: true,
            dirty: false,
            paths: true,
        }
    }
}

/// Renders a snapshot as an indented tree.
///
/// Nodes appear in projection order, which is parent before child, so the
/// depth is derived from the parent handles already seen.
pub fn tree(snapshot: &Snapshot, options: Options) -> String {
    let mut output = String::new();
    let _ = writeln!(
        output,
        "revision {} ({} nodes)",
        snapshot.revision().sequence(),
        snapshot.nodes().len()
    );

    let mut depths: std::collections::BTreeMap<_, usize> = std::collections::BTreeMap::new();
    for node in snapshot.nodes() {
        let depth = node
            .parent()
            .and_then(|parent| depths.get(&parent).copied())
            .map_or(0, |depth| depth + 1);
        depths.insert(node.id(), depth);
        let indent = "  ".repeat(depth);

        let mut line = format!("{indent}- {:?}", node.id().accesskit_id());
        if options.paths {
            let _ = write!(line, " {}", node.path());
        }
        if options.semantics
            && let Some(semantics) = node.semantics()
        {
            let _ = write!(
                line,
                " [{}] {:?}",
                semantics.role().name(),
                semantics.name()
            );
            if semantics.is_sensitive() {
                line.push_str(" (sensitive)");
            }
            if options.actions && !semantics.actions().is_empty() {
                let names: Vec<_> = semantics
                    .actions()
                    .iter()
                    .map(|action| action.name())
                    .collect();
                let _ = write!(line, " actions={}", names.join(","));
            }
        }
        if options.dirty {
            let dirty = node.dirty();
            if dirty.any() {
                let _ = write!(
                    line,
                    " dirty(semantics={} layout={} style={} moved={})",
                    dirty.semantics, dirty.layout, dirty.style, dirty.moved
                );
            }
        }
        let _ = writeln!(output, "{line}");
    }
    output
}

/// Renders a one-line summary of a snapshot.
pub fn summary(snapshot: &Snapshot) -> String {
    let actionable = snapshot
        .nodes()
        .iter()
        .filter(|node| {
            node.semantics()
                .is_some_and(|semantics| !semantics.actions().is_empty())
        })
        .count();
    format!(
        "revision {}: {} nodes, {} actionable",
        snapshot.revision().sequence(),
        snapshot.nodes().len(),
        actionable
    )
}

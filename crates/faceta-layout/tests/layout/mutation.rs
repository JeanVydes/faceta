//! A seeded, mutating projection used by the incremental tests.
//!
//! The sequence is deterministic, so a mismatch between the incremental tree
//! and the reference solve is reproducible from the seed alone.

use faceta_layout::{
    Available, Axis, Dimension, Grid, LayoutItem, LayoutStyle, Length, Measure, Size, Track,
};
use faceta_style::Insets;

use super::fixtures::{fixed, inset};

/// One node of the mutated projection.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Node {
    pub(super) id: u16,
    pub(super) parent: Option<u16>,
    pub(super) style: LayoutStyle,
    /// Intrinsic text width, measured through the measurement closure.
    pub(super) text: u16,
}

impl Node {
    fn new(id: u16, parent: Option<u16>, style: LayoutStyle) -> Self {
        Self {
            id,
            parent,
            style,
            text: 0,
        }
    }

    fn text(mut self, width: u16) -> Self {
        self.text = width;
        self
    }
}

/// Deterministic pseudo-random sequence.
pub(super) struct Rng(pub(super) u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }

    pub(super) fn below(&mut self, bound: usize) -> usize {
        if bound == 0 {
            return 0;
        }
        (self.next() as usize) % bound
    }

    pub(super) fn chance(&mut self, percent: u64) -> bool {
        self.next() % 100 < percent
    }
}

/// Measures a leaf: text wraps to the width it is offered.
pub(super) fn measure(
    node: u16,
    text: &std::collections::HashMap<u16, u16>,
    constraints: Measure,
) -> Size<Length> {
    let natural = text.get(&node).copied().unwrap_or(0);
    let offered = match constraints.available.width {
        Available::Definite(value) => value.max(1.0),
        Available::MinContent | Available::MaxContent => 10_000.0,
    };
    let width = f32::from(natural).min(offered);
    Size::new(
        constraints
            .known
            .width
            .and_then(|value| Length::new(value).ok())
            .unwrap_or_else(|| Length::new(width).unwrap_or(Length::ZERO)),
        constraints
            .known
            .height
            .and_then(|value| Length::new(value).ok())
            .unwrap_or_else(|| Length::units(10)),
    )
}

fn container(rng: &mut Rng) -> LayoutStyle {
    match rng.below(3) {
        0 => LayoutStyle::flex(Axis::Vertical)
            .gap(Length::units(u16::try_from(rng.below(6)).unwrap_or(0))),
        1 => LayoutStyle::flex(Axis::Horizontal)
            .padding(Length::units(u16::try_from(rng.below(5)).unwrap_or(0)))
            .grow(u16::try_from(rng.below(2)).unwrap_or(0)),
        _ => LayoutStyle::grid(Grid {
            columns: vec![Track::Fraction(std::num::NonZeroU16::MIN), Track::Auto],
            rows: vec![Track::Auto],
        }),
    }
}

fn leaf(rng: &mut Rng) -> LayoutStyle {
    match rng.below(4) {
        0 => fixed(
            u16::try_from(rng.below(40)).unwrap_or(0),
            u16::try_from(rng.below(20)).unwrap_or(0),
        ),
        1 => LayoutStyle {
            size: Size::new(Dimension::Fill, Dimension::Auto),
            ..LayoutStyle::default()
        },
        2 => LayoutStyle {
            inset: inset(
                u16::try_from(rng.below(10)).unwrap_or(0),
                u16::try_from(rng.below(10)).unwrap_or(0),
            ),
            ..fixed(20, 10)
        }
        .absolute(inset(
            u16::try_from(rng.below(10)).unwrap_or(0),
            u16::try_from(rng.below(10)).unwrap_or(0),
        )),
        _ => LayoutStyle {
            padding: Insets::all(Length::units(2)),
            grow: 1,
            ..LayoutStyle::default()
        },
    }
}

/// Builds a nested projection: a column of containers, each holding leaves and
/// one nested container, plus a scrolling container taller than its box.
pub(super) fn projection(rng: &mut Rng) -> Vec<Node> {
    let mut nodes = vec![Node::new(
        1,
        None,
        LayoutStyle::flex(Axis::Vertical).size(Size::new(Dimension::Fill, Dimension::Fill)),
    )];
    let mut next = 2_u16;
    let mut parent = 1_u16;
    for _ in 0..3 {
        nodes.push(Node::new(next, Some(parent), container(rng)));
        let container_id = next;
        parent = container_id;
        next = next.saturating_add(1);
        for _ in 0..3 {
            let style = leaf(rng);
            let text = if matches!(style.size.width, Dimension::Auto) {
                u16::try_from(rng.below(30)).unwrap_or(0)
            } else {
                0
            };
            nodes.push(Node::new(next, Some(container_id), style).text(text));
            next = next.saturating_add(1);
        }
    }
    let scroller = next;
    nodes.push(Node::new(
        scroller,
        Some(1),
        LayoutStyle::flex(Axis::Vertical)
            .size(Size::new(
                Dimension::Length(Length::units(30)),
                Dimension::Length(Length::units(20)),
            ))
            .scrolling(Size::new(0.0, 5.0)),
    ));
    for row in 0..3_u16 {
        nodes.push(Node::new(
            scroller.saturating_add(1).saturating_add(row),
            Some(scroller),
            fixed(30, 20),
        ));
    }
    nodes
}

/// Applies one random mutation, returning the new viewport height choice.
pub(super) fn mutate(rng: &mut Rng, nodes: &mut Vec<Node>, generation: &mut u16) {
    match rng.below(6) {
        // Insert a leaf under a random node.
        0 => {
            let at = rng.below(nodes.len());
            let Some(parent) = nodes.get(at).map(|node| node.id) else {
                return;
            };
            let id = nodes
                .iter()
                .map(|node| node.id)
                .max()
                .unwrap_or(0)
                .saturating_add(1);
            let style = leaf(rng);
            let text = u16::try_from(rng.below(20)).unwrap_or(0);
            nodes.push(Node::new(id, Some(parent), style).text(text));
        }
        // Remove a random non-root node and its subtree.
        1 if nodes.len() > 3 => {
            let at = 1 + rng.below(nodes.len() - 1);
            let Some(victim) = nodes.get(at).map(|node| node.id) else {
                return;
            };
            let mut removed = vec![victim];
            loop {
                let children: Vec<u16> = nodes
                    .iter()
                    .filter(|node| node.parent.is_some_and(|parent| removed.contains(&parent)))
                    .map(|node| node.id)
                    .filter(|id| !removed.contains(id))
                    .collect();
                if children.is_empty() {
                    break;
                }
                removed.extend(children);
            }
            nodes.retain(|node| !removed.contains(&node.id));
        }
        // Reorder two siblings.
        2 => {
            let siblings: Vec<usize> = nodes
                .windows(2)
                .enumerate()
                .filter(|(_, pair)| match pair {
                    [first, second, ..] => first.parent == second.parent,
                    _ => false,
                })
                .map(|(at, _)| at)
                .collect();
            if let Some(at) = siblings.get(rng.below(siblings.len())).copied() {
                nodes.swap(at, at + 1);
            }
        }
        // Change a layout style.
        3 => {
            let at = rng.below(nodes.len());
            let leaf_style =
                nodes.get(at).is_some_and(|node| node.parent.is_some()) && rng.chance(50);
            let style = if leaf_style {
                leaf(rng)
            } else {
                container(rng)
            };
            if let Some(node) = nodes.get_mut(at) {
                node.style = style;
            }
        }
        // Change measured text, as a content edit does.
        4 => {
            let at = rng.below(nodes.len());
            if let Some(node) = nodes.get_mut(at) {
                node.text = u16::try_from(rng.below(40)).unwrap_or(0);
            }
        }
        // Change the font generation: every measured leaf depends on it.
        _ => {
            *generation = generation.wrapping_add(1);
            for node in nodes.iter_mut().filter(|node| node.text > 0) {
                node.text = node.text.saturating_add(1);
            }
        }
    }
}

pub(super) fn items(nodes: &[Node]) -> Vec<LayoutItem<'_, u16>> {
    nodes
        .iter()
        .map(|node| LayoutItem {
            id: node.id,
            parent: node.parent,
            style: &node.style,
        })
        .collect()
}

pub(super) fn text_map(nodes: &[Node]) -> std::collections::HashMap<u16, u16> {
    nodes.iter().map(|node| (node.id, node.text)).collect()
}

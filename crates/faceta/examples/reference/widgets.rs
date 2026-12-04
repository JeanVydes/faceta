//! Author-defined widgets composed from primitives.
//!
//! This module is part of the reference application, not the framework: it
//! shows how an application builds its own pieces. A progress ring is an
//! icon path (an arc) plus a label, with no built-in widget behind it.

use faceta::{
    core::{
        identity::NodeKey,
        view::{Node, NodeKind, SemanticRole, Semantics},
    },
    layout::{Axis, LayoutStyle, Length},
    style::{Color, Style, TextStyle},
};

/// A circular progress indicator from 0 to 100 percent.
pub struct Progress {
    /// Stable key for the ring node.
    pub key: NodeKey,
    /// Completed fraction in `0.0..=1.0`.
    pub value: f32,
    /// Ring diameter in logical units.
    pub diameter: Length,
    /// Color of the completed arc.
    pub color: Color,
    /// Accessible name, such as `"Upload"`.
    pub label: String,
}

impl Progress {
    /// Builds the ring as a node with a semantic role and a value label.
    pub fn view(&self) -> Node<()> {
        let percent = (self.value.clamp(0.0, 1.0) * 100.0).round() as u32;
        // The arc is an icon path: a geometry description, not a widget.
        let sweep = std::f32::consts::TAU * self.value.clamp(0.0, 1.0);
        let radius = self.diameter.get() / 2.0;
        let arc = faceta_icon::Path::arc(
            (radius, radius),
            radius - 2.0,
            -std::f32::consts::FRAC_PI_2,
            -std::f32::consts::FRAC_PI_2 + sweep,
        );
        let segments = arc.commands().len();
        // The ring is drawn as a filled disc with the arc color, so the
        // progress is visible as a proportion of the diameter.
        let filled = (self.diameter.get() * self.value.clamp(0.0, 1.0)).max(1.0);
        Node::new(self.key.clone())
            .kind(NodeKind::new("progress"))
            .layout(
                LayoutStyle::flex(Axis::Vertical)
                    .size(faceta::layout::Size::new(
                        faceta::layout::Dimension::Length(self.diameter),
                        faceta::layout::Dimension::Length(self.diameter),
                    ))
                    .padding(Length::units(2)),
            )
            .style(
                Style::new()
                    .rounded(Length::new(radius).unwrap_or(Length::ZERO))
                    .text(TextStyle::new().size(Length::units(12)).color(self.color)),
            )
            .semantics(
                Semantics::new(
                    SemanticRole::new("reference", "progress"),
                    format!("{} {percent}%", self.label),
                )
                // A ring is read, not pressed, so it advertises no action.
                .bind(faceta::core::view::Action::Change, || ()),
            )
            .child(
                Node::new(NodeKey::from_static("arc"))
                    .kind(NodeKind::new("icon"))
                    .layout(
                        LayoutStyle::flex(Axis::Horizontal).size(faceta::layout::Size::new(
                            faceta::layout::Dimension::Length(
                                Length::new(filled).unwrap_or(Length::ZERO),
                            ),
                            faceta::layout::Dimension::Length(Length::units(4)),
                        )),
                    )
                    .style(
                        Style::new()
                            .background(self.color)
                            .rounded(Length::units(2)),
                    )
                    .semantics(Semantics::new(
                        SemanticRole::new("reference", "arc"),
                        format!("{segments} segments"),
                    )),
            )
    }
}

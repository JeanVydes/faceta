//! Translates an editable node's projected caret to a native paint box.

use faceta_core::{identity::NodeId, runtime::Snapshot};
use faceta_layout::{Bounds, Flow, LayoutResult, Length, Size};
use faceta_render::Painted;
use faceta_style::{Align, Color, TextStyle};

/// Builds the caret for a focused editable node, using its displayed text and layout.
pub fn paint_caret(
    snapshot: &Snapshot,
    solved: &LayoutResult<NodeId>,
    focused: NodeId,
) -> Option<Painted> {
    let field = snapshot.nodes().iter().find(|node| node.id() == focused)?;
    let offset = field.text_caret()?;
    let bounds = solved.bounds(focused)?;
    let style = field.style().text.unwrap_or_else(TextStyle::new);
    let padding = field.layout().padding;
    let width =
        Length::new(bounds.size.width.get() - padding.left.get() - padding.right.get()).ok()?;
    let rich = field.content().map(faceta_core::view::RichText::plain);
    let text = rich.as_deref().unwrap_or_else(|| field.text());
    if !text.is_char_boundary(offset) || width == Length::ZERO {
        return None;
    }
    let rect = super::caret(text, &style, width, offset).ok()?;
    let (text_width, text_height) = super::shape(text, &style, width).ok()?.size();
    let x = match style.align {
        Align::Center => (width.get() - text_width).max(0.0) / 2.0,
        Align::End => (width.get() - text_width).max(0.0),
        _ => 0.0,
    };
    let centered = matches!(&field.layout().flow, Flow::Flex(flex) if flex.align == Align::Center);
    let y = if centered {
        (bounds.size.height.get() - text_height.max(rect.height)).max(0.0) / 2.0
    } else {
        padding.top.get()
    };
    Some(Painted {
        node: focused,
        bounds: Bounds {
            x: bounds.x + padding.left.get() + x + rect.x,
            y: bounds.y + y + rect.y,
            size: Size::new(
                Length::new(rect.width.max(1.0)).ok()?,
                Length::new(rect.height).ok()?,
            ),
        },
        background: Some(style.color.unwrap_or(Color::BLACK)),
        border: None,
        radius: Default::default(),
        opacity: 1.0,
        shadows: Vec::new(),
        gradient: None,
        clips: false,
    })
}

use faceta_layout::{Axis, Dimension, LayoutItem, LayoutStyle, Length, Size};
use faceta_style::Insets;

pub(super) fn zero() -> Size<Length> {
    Size::new(Length::ZERO, Length::ZERO)
}

pub(super) fn fixed(width: u16, height: u16) -> LayoutStyle {
    LayoutStyle {
        size: Size::new(
            Dimension::Length(Length::units(width)),
            Dimension::Length(Length::units(height)),
        ),
        ..LayoutStyle::default()
    }
}

pub(super) fn viewport(width: u16, height: u16) -> Size<Length> {
    Size::new(Length::units(width), Length::units(height))
}

pub(super) fn column() -> LayoutStyle {
    LayoutStyle::flex(Axis::Vertical)
}

pub(super) fn row() -> LayoutStyle {
    LayoutStyle::flex(Axis::Horizontal)
}

pub(super) fn inset(left: u16, top: u16) -> Insets<Option<Length>> {
    Insets {
        left: Some(Length::units(left)),
        right: None,
        top: Some(Length::units(top)),
        bottom: None,
    }
}

pub(super) fn item(id: u8, parent: Option<u8>, style: &LayoutStyle) -> LayoutItem<'_, u8> {
    LayoutItem { id, parent, style }
}

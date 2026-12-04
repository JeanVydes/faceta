//! Conversion to Taffy's solver styles.

use taffy::prelude::*;

use crate::{Align, Axis, Distribution, Flex, Flow, Insets, LayoutStyle, Length, Track};

pub(super) fn convert(style: &LayoutStyle) -> Style {
    let mut result = Style {
        size: dimensions(style.size),
        min_size: dimensions(style.min_size),
        max_size: dimensions(style.max_size),
        padding: insets(style.padding),
        margin: insets(style.margin),
        gap: Size {
            width: length(style.gap.width.get()),
            height: length(style.gap.height.get()),
        },
        flex_grow: f32::from(style.grow),
        flex_shrink: f32::from(style.shrink),
        ..Style::default()
    };

    if let Some(align) = style.align_self {
        result.align_self = Some(match align {
            Align::Start => AlignSelf::START,
            Align::Center => AlignSelf::CENTER,
            Align::End => AlignSelf::END,
            Align::Stretch => AlignSelf::STRETCH,
        });
    }

    if style.position == crate::Position::Absolute {
        result.position = Position::Absolute;
        result.inset = Rect {
            left: optional(style.inset.left),
            right: optional(style.inset.right),
            top: optional(style.inset.top),
            bottom: optional(style.inset.bottom),
        };
    }

    match &style.flow {
        Flow::Flex(flex) => apply_flex(&mut result, *flex),
        Flow::Grid(grid) => {
            result.display = Display::Grid;
            // An automatic column sized itself to its longest child, which
            // lets text overflow a fixed-width container. CSS solves this with
            // `minmax(0, 1fr)`; an implicit track does the same.
            if grid.columns.is_empty() {
                result.grid_auto_columns = vec![minmax(
                    MinTrackSizingFunction::length(0.0),
                    MaxTrackSizingFunction::fr(1.0),
                )];
            }
            result.grid_template_columns = grid.columns.iter().copied().map(track).collect();
            result.grid_template_rows = grid.rows.iter().copied().map(track).collect();
        }
    }
    result
}

fn apply_flex(style: &mut Style, flex: Flex) {
    style.display = Display::Flex;
    style.flex_direction = match flex.axis {
        Axis::Horizontal => FlexDirection::Row,
        Axis::Vertical => FlexDirection::Column,
    };
    style.flex_wrap = if flex.wrap {
        FlexWrap::Wrap
    } else {
        FlexWrap::NoWrap
    };
    style.align_items = match flex.align {
        Align::Start => AlignItems::START,
        Align::Center => AlignItems::CENTER,
        Align::End => AlignItems::END,
        Align::Stretch => AlignItems::STRETCH,
    };
    style.justify_content = match flex.distribute {
        Distribution::Start => JustifyContent::START,
        Distribution::Center => JustifyContent::CENTER,
        Distribution::End => JustifyContent::END,
        Distribution::SpaceBetween => JustifyContent::SPACE_BETWEEN,
    };
}

fn dimensions<T: TaffyAuto + FromLength + FromPercent>(
    size: crate::Size<crate::Dimension>,
) -> Size<T> {
    Size {
        width: dimension(size.width),
        height: dimension(size.height),
    }
}

fn dimension<T: TaffyAuto + FromLength + FromPercent>(value: crate::Dimension) -> T {
    match value {
        crate::Dimension::Auto => auto(),
        crate::Dimension::Length(value) => length(value.get()),
        crate::Dimension::Fill => percent(1.0),
    }
}

fn insets<T: FromLength>(value: Insets<Length>) -> Rect<T> {
    Rect {
        left: length(value.left.get()),
        right: length(value.right.get()),
        top: length(value.top.get()),
        bottom: length(value.bottom.get()),
    }
}

fn optional<T: TaffyAuto + FromLength>(value: Option<Length>) -> T {
    match value {
        Some(value) => length(value.get()),
        None => auto(),
    }
}

fn track(track: Track) -> GridTemplateComponent<String> {
    match track {
        Track::Auto => auto(),
        Track::Length(value) => length(value.get()),
        Track::Fraction(weight) => fr(f32::from(weight.get())),
    }
}

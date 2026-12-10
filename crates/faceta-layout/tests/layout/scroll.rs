//! Scroll translation and clipping of a solved result.

use std::{convert::Infallible, error::Error};

use faceta_layout::{
    Axis, Dimension, LayoutItem, LayoutStyle, Length, ScrollNode, Size, apply_scroll, solve,
};
use faceta_style::Insets;

use super::fixtures::{fixed, viewport};

#[test]
fn a_scrolled_container_shifts_and_clips_its_children() -> Result<(), Box<dyn Error>> {
    let root = LayoutStyle::flex(Axis::Vertical);
    let scroller = LayoutStyle::flex(Axis::Vertical)
        .size(Size::new(
            Dimension::Length(Length::units(100)),
            Dimension::Length(Length::units(40)),
        ))
        .scrolling(Size::new(0.0, 20.0));
    // Rows must not shrink, or their positions would depend on the fit.
    let row = LayoutStyle {
        shrink: 0,
        ..fixed(100, 20)
    };
    let solved = solve(
        [
            LayoutItem {
                id: 1,
                parent: None,
                style: &root,
            },
            LayoutItem {
                id: 2,
                parent: Some(1),
                style: &scroller,
            },
            LayoutItem {
                id: 3,
                parent: Some(2),
                style: &row,
            },
            LayoutItem {
                id: 4,
                parent: Some(2),
                style: &row,
            },
            LayoutItem {
                id: 5,
                parent: Some(2),
                style: &row,
            },
        ],
        viewport(200, 100),
        |_, _| Ok::<_, Infallible>(Size::new(Length::ZERO, Length::ZERO)),
    )?;
    let nodes = [
        ScrollNode::new(1, None),
        ScrollNode::new(2, Some(1))
            .scrolled(Size::new(0.0, 20.0))
            .padded(Insets::all(Length::units(2)))
            .clipping(),
        ScrollNode::new(3, Some(2)),
        ScrollNode::new(4, Some(2)),
        ScrollNode::new(5, Some(2)),
    ];
    let scrolled = apply_scroll(&solved, &nodes);

    // The second row moved up by the offset and starts at the container top.
    let second = scrolled.bounds(4).ok_or("missing second row")?;
    let unscrolled = solved.bounds(4).ok_or("missing second row")?;
    assert_eq!(second.y, (unscrolled.y - 20.0).max(2.0));
    // The first row is fully scrolled out and collapses at the clip origin.
    let first = scrolled.bounds(3).ok_or("missing first row")?;
    assert_eq!(first.size.height.get(), 0.0);
    // The last row is clipped at the container's padding box, not its border.
    let last = scrolled.bounds(5).ok_or("missing last row")?;
    assert!(last.y + last.size.height.get() <= 2.0 + 40.0);
    Ok(())
}

#[test]
fn nodes_outside_a_scroller_keep_their_box() -> Result<(), Box<dyn Error>> {
    let root = LayoutStyle::flex(Axis::Vertical);
    let plain = fixed(10, 10);
    let solved = solve(
        [
            LayoutItem {
                id: 1,
                parent: None,
                style: &root,
            },
            LayoutItem {
                id: 2,
                parent: Some(1),
                style: &plain,
            },
        ],
        viewport(50, 50),
        |_, _| Ok::<_, Infallible>(Size::new(Length::ZERO, Length::ZERO)),
    )?;
    let nodes = [ScrollNode::new(1, None), ScrollNode::new(2, Some(1))];
    let unchanged = apply_scroll(&solved, &nodes);
    assert_eq!(unchanged.bounds(2), solved.bounds(2));
    Ok(())
}

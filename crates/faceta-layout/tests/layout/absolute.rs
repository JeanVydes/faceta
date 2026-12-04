use std::{convert::Infallible, error::Error, io};

use faceta_layout::{Dimension, LayoutStyle, Length, Size, solve};

use super::fixtures::{fixed, inset, item, viewport, zero};

#[test]
fn absolute_children_leave_the_flow_and_use_insets() -> Result<(), Box<dyn Error>> {
    let root = LayoutStyle {
        size: Size::new(
            Dimension::Length(Length::units(200)),
            Dimension::Length(Length::units(100)),
        ),
        ..LayoutStyle::default()
    };
    let in_flow = fixed(10, 10);
    let floating = fixed(20, 20).absolute(inset(10, 5));
    let boxes = solve(
        [
            item(1, None, &root),
            item(2, Some(1), &in_flow),
            item(3, Some(1), &floating),
        ],
        viewport(400, 400),
        |_, _| Ok::<_, Infallible>(zero()),
    )?;

    let Some(flowed) = boxes.bounds(2) else {
        return Err(io::Error::other("missing in-flow child").into());
    };
    let Some(positioned) = boxes.bounds(3) else {
        return Err(io::Error::other("missing absolute child").into());
    };
    assert_eq!((flowed.x, flowed.y), (0.0, 0.0));
    assert_eq!((positioned.x, positioned.y), (10.0, 5.0));
    Ok(())
}

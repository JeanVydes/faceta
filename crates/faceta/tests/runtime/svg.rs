//! The supported SVG subset: real icon markup, and honest rejection.

use faceta::svg::{Svg, SvgError};

#[test]
fn parses_the_icon_markup_the_reference_uses() -> Result<(), Box<dyn std::error::Error>> {
    // Icons taken from Chat.html, including nested groups and strokes.
    let markup = r#"<svg viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="16" rx="3"/><path d="M9 4v16"/></svg>"#;
    let svg = Svg::parse(markup)?;
    assert_eq!((svg.width, svg.height), (24.0, 24.0));
    assert_eq!(svg.paths.len(), 2);
    assert!(!svg.filled, "fill=none means stroked");

    let circle = r#"<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2"/></svg>"#;
    let svg = Svg::parse(circle)?;
    assert_eq!(svg.paths.len(), 2);
    let bounds = svg.paths.first().ok_or("missing circle")?.bounds();
    assert!((bounds.width - 8.0).abs() < 0.1, "{bounds:?}");
    Ok(())
}

#[test]
fn parses_the_path_commands_icons_use() -> Result<(), Box<dyn std::error::Error>> {
    let markup = r#"<svg><path d="M12 19V5M5 12l7-7 7 7"/></svg>"#;
    let svg = Svg::parse(markup)?;
    let path = svg.paths.first().ok_or("missing path")?;
    // Move, line, move, line, line.
    assert_eq!(path.commands().len(), 5);
    let bounds = path.bounds();
    assert_eq!((bounds.x, bounds.y), (5.0, 5.0));
    assert_eq!((bounds.width, bounds.height), (14.0, 14.0));
    Ok(())
}

#[test]
fn parses_curves_ellipses_and_polygons() -> Result<(), Box<dyn std::error::Error>> {
    let markup = r#"<svg>
        <path d="M4 12a8 8 0 1116 0"/>
        <ellipse cx="4" cy="4" rx="3" ry="2"/>
        <polygon points="1,1 5,1 3,4"/>
        <line x1="0" y1="0" x2="5" y2="5"/>
    </svg>"#;
    let svg = Svg::parse(markup)?;
    assert_eq!(svg.paths.len(), 4);
    Ok(())
}

#[test]
fn rejects_elements_outside_the_subset() {
    let unsupported = Svg::parse("<svg><image href=\"x\"/></svg>");
    assert_eq!(
        unsupported.err(),
        Some(SvgError::Unsupported("image".to_owned()))
    );
    let malformed = Svg::parse("<svg><path d=\"M1\"></svg>");
    assert!(malformed.is_err());
    let missing = Svg::parse("<svg><path/></svg>");
    assert!(matches!(
        missing.err(),
        Some(SvgError::MissingAttribute { attribute: "d", .. })
    ));
}

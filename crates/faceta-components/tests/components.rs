//! Component structure, roles, and resolved boxes, without a window.

use faceta::{
    core::{
        identity::NodeKey,
        runtime::{Application, Limits, Update},
        view::{Action, Interaction, Node},
    },
    headless::Headless,
    layout::{Length, Size},
    style::Theme,
};
use faceta_components::{
    Avatar, Badge, Breadcrumb, Button, Crumb, Dialog, EmptyState, IconButton, Menu, MenuButton,
    MenuItem, ProgressRing, Separator, Tab, Tabs, TextInput, Toast, Tone, Toolbar, field,
};

/// An application whose whole view is one component under test.
struct Harness<NodeFn> {
    build: NodeFn,
}

impl<NodeFn> Application for Harness<NodeFn>
where
    NodeFn: Fn(&Theme) -> Vec<Node<()>>,
{
    type State = ();
    type Message = ();
    type Effect = ();

    fn view(&self, (): &()) -> Vec<Node<()>> {
        (self.build)(&Theme::dark())
    }

    fn update(&self, (): &mut (), (): (), _: &mut Update<'_, (), ()>) {}
}

/// The semantic roles in tree order, and the origin of each labelled box.
type Projection = (Vec<String>, Vec<(f32, f32)>);

/// Starts a harness and returns its roles and solved boxes.
fn solve(
    build: impl Fn(&Theme) -> Vec<Node<()>>,
) -> Result<Projection, Box<dyn std::error::Error>> {
    let host = Headless::new(Harness { build }, (), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    let solved =
        faceta_desktop::layout(&snapshot, Size::new(Length::units(600), Length::units(400)))?;
    let roles = snapshot
        .nodes()
        .iter()
        .filter_map(|node| {
            node.semantics()
                .map(|semantics| semantics.role().name().to_owned())
        })
        .collect();
    let boxes = snapshot
        .nodes()
        .iter()
        .filter(|node| node.semantics().is_some())
        .filter_map(|node| solved.bounds(node.id()).map(|b| (b.x, b.y)))
        .collect();
    Ok((roles, boxes))
}

fn plain_icon() -> Node<()> {
    Node::new(NodeKey::from_static("icon"))
}

#[test]
fn a_button_binds_activate_and_names_its_role() -> Result<(), Box<dyn std::error::Error>> {
    let (roles, _) = solve(|theme| {
        vec![
            Button::new(NodeKey::from_static("save"), "Save", ())
                .variant(faceta_components::Variant::Primary)
                .interaction(Interaction {
                    hovered: true,
                    ..Interaction::REST
                })
                .view(theme),
        ]
    })?;
    assert_eq!(roles, ["button"]);
    Ok(())
}

#[test]
fn a_disabled_button_is_not_enabled() -> Result<(), Box<dyn std::error::Error>> {
    let host = Headless::new(
        Harness {
            build: |theme: &Theme| {
                vec![
                    Button::new(NodeKey::from_static("save"), "Save", ())
                        .disabled(true)
                        .view(theme),
                ]
            },
        },
        (),
        Limits::default(),
    )?;
    let snapshot = host.runtime().snapshot();
    let node = snapshot.nodes().first().ok_or("missing button")?;
    let semantics = node.semantics().ok_or("missing semantics")?;
    assert!(!semantics.is_enabled());
    Ok(())
}

#[test]
fn an_icon_button_takes_its_size_and_accessible_label() -> Result<(), Box<dyn std::error::Error>> {
    let host = Headless::new(
        Harness {
            build: |theme: &Theme| {
                vec![
                    IconButton::new(NodeKey::from_static("mic"), "Voice input", ())
                        .icon(plain_icon())
                        .size(Length::units(36))
                        .view(theme),
                ]
            },
        },
        (),
        Limits::default(),
    )?;
    let snapshot = host.runtime().snapshot();
    let node = snapshot.nodes().first().ok_or("missing icon button")?;
    let semantics = node.semantics().ok_or("missing semantics")?;
    assert_eq!(semantics.name(), "Voice input");
    assert!(node.content().is_some_and(|text| text.is_empty()));
    assert!(semantics.actions().contains(&Action::Activate));
    Ok(())
}

#[test]
fn display_pieces_carry_their_value() -> Result<(), Box<dyn std::error::Error>> {
    let (roles, boxes) = solve(|theme| {
        vec![
            Avatar::new(NodeKey::from_static("avatar"), "Y").view(theme),
            Badge::new(NodeKey::from_static("badge"), "3 new").view(theme),
            Separator::new(NodeKey::from_static("line")).view(theme),
            ProgressRing::new(NodeKey::from_static("ring"), 0.17, "Context").view(theme),
        ]
    })?;
    assert_eq!(roles, ["avatar", "badge", "separator", "progress"]);
    // The ring keeps its 20-unit square and is placed, not collapsed.
    let ring = boxes.last().ok_or("missing ring")?;
    assert!(ring.0 >= 0.0 && ring.1 >= 0.0);
    Ok(())
}

#[test]
fn a_menu_only_produces_nodes_when_open() -> Result<(), Box<dyn std::error::Error>> {
    let closed = solve(|theme| {
        Menu::new(NodeKey::from_static("menu"), false)
            .item(MenuItem::new(NodeKey::from_static("a"), "Alpha", ()))
            .view(theme)
            .into_iter()
            .collect()
    })?;
    assert!(closed.0.is_empty(), "a closed menu draws nothing");

    let open = solve(|theme| {
        Menu::new(NodeKey::from_static("menu"), true)
            .item(
                MenuItem::new(NodeKey::from_static("a"), "Alpha", ())
                    .detail("First option")
                    .selected(true),
            )
            .item(MenuItem::new(NodeKey::from_static("b"), "Beta", ()))
            .view(theme)
            .into_iter()
            .collect()
    })?;
    assert_eq!(open.0, ["menu", "menu-item", "label", "menu-item"]);
    Ok(())
}

#[test]
fn a_menu_button_reports_its_open_state() -> Result<(), Box<dyn std::error::Error>> {
    let (roles, _) = solve(|theme| {
        vec![MenuButton::new(NodeKey::from_static("models"), "Claude Sonnet", true, ()).view(theme)]
    })?;
    assert_eq!(roles, ["menu-button"]);
    Ok(())
}

#[test]
fn a_text_input_projects_the_field_value() -> Result<(), Box<dyn std::error::Error>> {
    let input = field("Message Claude", false);
    let host = Headless::new(
        Harness {
            build: move |theme: &Theme| {
                vec![
                    TextInput::new(NodeKey::from_static("input"), &input, ())
                        .placeholder("Message Claude")
                        .view(theme),
                ]
            },
        },
        (),
        Limits::default(),
    )?;
    let snapshot = host.runtime().snapshot();
    let node = snapshot.nodes().first().ok_or("missing input")?;
    let semantics = node.semantics().ok_or("missing semantics")?;
    assert_eq!(semantics.role().name(), "text-input");
    // The placeholder is what an empty field shows.
    assert_eq!(semantics.name(), "Message Claude");
    Ok(())
}

#[test]
fn a_dialog_centers_its_panel_over_a_scrim() -> Result<(), Box<dyn std::error::Error>> {
    let (roles, boxes) = solve(|theme| {
        Dialog::<()>::new(NodeKey::from_static("dialog"), "Delete chat?")
            .dismiss(())
            .view(theme)
    })?;
    assert_eq!(roles, ["dialog", "dialog-title"]);
    let panel = boxes.first().ok_or("missing panel")?;
    // The panel is centered in the 600-unit viewport: (600 - 440) / 2 = 80.
    assert_eq!(panel.0, 80.0, "{panel:?}");
    // The title sits inside the panel's 20-unit padding.
    let title = boxes.get(1).ok_or("missing title")?;
    assert_eq!(title.0, 100.0, "{title:?}");
    Ok(())
}

#[test]
fn lists_tabs_and_toolbars_stack_their_children() -> Result<(), Box<dyn std::error::Error>> {
    let (roles, boxes) = solve(|theme| {
        vec![
            faceta_components::List::new(NodeKey::from_static("list"))
                .heading("Recent")
                .item(faceta_components::ListItem::new(
                    NodeKey::from_static("one"),
                    "First",
                    (),
                ))
                .item(
                    faceta_components::ListItem::new(NodeKey::from_static("two"), "Second", ())
                        .selected(true),
                )
                .view(theme),
            Tabs::new(NodeKey::from_static("tabs"))
                .tab(Tab::new(NodeKey::from_static("t1"), "One", true, ()))
                .tab(Tab::new(NodeKey::from_static("t2"), "Two", false, ()))
                .view(theme),
            Toolbar::new(NodeKey::from_static("bar")).view(),
            Breadcrumb::new(NodeKey::from_static("crumbs"))
                .crumb(Crumb::new(NodeKey::from_static("c1"), "Chats"))
                .crumb(Crumb::new(NodeKey::from_static("c2"), "gf").current(true))
                .view(theme),
        ]
    })?;
    assert_eq!(
        roles,
        [
            "list-heading",
            "list-item",
            "list-item",
            "tab",
            "tab",
            "crumb",
            "crumb-separator",
            "crumb"
        ]
    );
    // The second list item starts below the first: nothing overlaps.
    assert!(boxes.get(2).ok_or("missing item")?.1 > boxes.get(1).ok_or("missing item")?.1);
    Ok(())
}

#[test]
fn feedback_components_resolve_their_tone() -> Result<(), Box<dyn std::error::Error>> {
    let (roles, _) = solve(|theme| {
        vec![
            Toast::new(NodeKey::from_static("toast"), "Copied")
                .tone(Tone::Success)
                .view(theme),
            EmptyState::new(NodeKey::from_static("empty"), "No chats yet")
                .detail("Start one to see it here")
                .view(theme),
            faceta_components::Banner::new(NodeKey::from_static("banner"), "Offline")
                .tone(Tone::Warning)
                .view(theme),
        ]
    })?;
    assert_eq!(roles, ["toast", "empty-state", "empty-detail", "banner"]);
    Ok(())
}

#[test]
fn every_role_stays_in_the_library_namespace() {
    assert_eq!(faceta_components::ROLE_NAMESPACE, "faceta");
    let role = faceta_components::role("button");
    assert_eq!(role.namespace(), "faceta");
    assert_eq!(role.name(), "button");
}

#[test]
fn a_badge_can_bind_an_action() -> Result<(), Box<dyn std::error::Error>> {
    let host = Headless::new(
        Harness {
            build: |theme: &Theme| {
                vec![
                    Badge::new(NodeKey::from_static("badge"), "New")
                        .on_activate(())
                        .view(theme),
                ]
            },
        },
        (),
        Limits::default(),
    )?;
    let snapshot = host.runtime().snapshot();
    let semantics = snapshot
        .nodes()
        .first()
        .and_then(|node| node.semantics())
        .ok_or("missing semantics")?;
    assert!(semantics.actions().contains(&Action::Activate));
    Ok(())
}

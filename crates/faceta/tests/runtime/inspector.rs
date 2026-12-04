//! Renders a live projection as a readable tree.

use faceta::{
    core::{
        identity::NodeKey,
        runtime::{Application, Limits, Update},
        view::{Action, Node, NodeKind, SemanticRole, Semantics},
    },
    headless::Headless,
    inspect::{Options, summary, tree},
};

struct App;

impl Application for App {
    type State = ();
    type Message = ();
    type Effect = ();

    fn view(&self, (): &()) -> Vec<Node<()>> {
        let button = Node::new(NodeKey::from_static("save"))
            .kind(NodeKind::new("button"))
            .semantics(
                Semantics::new(SemanticRole::new("app", "button"), "Save")
                    .bind(Action::Activate, || ())
                    .bind(Action::Focus, || ()),
            );
        let secret = Node::new(NodeKey::from_static("secret"))
            .kind(NodeKind::new("field"))
            .semantics(
                Semantics::new(SemanticRole::new("app", "field"), "hunter2").sensitive(true),
            );
        vec![
            Node::new(NodeKey::from_static("panel"))
                .kind(NodeKind::new("panel"))
                .children([button, secret]),
        ]
    }

    fn update(&self, (): &mut (), (): (), _: &mut Update<'_, (), ()>) {}
}

#[test]
fn the_tree_shows_structure_roles_and_actions() -> Result<(), Box<dyn std::error::Error>> {
    let host = Headless::new(App, (), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    let rendered = tree(&snapshot, Options::default());
    assert!(rendered.starts_with("revision 0 (3 nodes)"), "{rendered}");
    assert!(rendered.contains("/panel/save"));
    assert!(rendered.contains("[button] \"Save\""));
    assert!(rendered.contains("actions=activate,focus"));
    // A sensitive name never leaks into the inspector.
    assert!(rendered.contains("[redacted]"));
    assert!(!rendered.contains("hunter2"));
    assert!(rendered.contains("(sensitive)"));
    // Children are indented one level under their parent.
    let panel = rendered
        .lines()
        .find(|line| line.ends_with("/panel"))
        .ok_or("missing panel")?;
    let save = rendered
        .lines()
        .find(|line| line.contains("/panel/save"))
        .ok_or("missing save")?;
    let depth = |line: &str| line.len() - line.trim_start().len();
    assert_eq!(depth(panel), 0);
    assert_eq!(depth(save), 2, "expected depth 1: {save:?}");
    Ok(())
}

#[test]
fn options_can_narrow_the_dump() -> Result<(), Box<dyn std::error::Error>> {
    let host = Headless::new(App, (), Limits::default())?;
    let snapshot = host.runtime().snapshot();
    let paths_only = tree(
        &snapshot,
        Options {
            semantics: false,
            actions: false,
            dirty: false,
            paths: true,
        },
    );
    assert!(!paths_only.contains("[button]"));
    assert!(paths_only.contains("/panel/save"));

    let without_paths = tree(
        &snapshot,
        Options {
            semantics: true,
            actions: true,
            dirty: false,
            paths: false,
        },
    );
    assert!(!without_paths.contains("/panel/save"));
    assert!(without_paths.contains("[button]"));
    Ok(())
}

#[test]
fn the_summary_counts_actionable_nodes() -> Result<(), Box<dyn std::error::Error>> {
    let host = Headless::new(App, (), Limits::default())?;
    let rendered = summary(&host.runtime().snapshot());
    assert_eq!(rendered, "revision 0: 3 nodes, 1 actionable");
    Ok(())
}

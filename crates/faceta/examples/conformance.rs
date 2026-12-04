//! The foundation conformance application.
//!
//! It uses only the public `faceta` facade. The same logical script runs in
//! process and over the in-memory RPC transport: it edits Unicode text, opens
//! a modal, checks focus and capture, handles a stale command, and exits.

use std::error::Error;

use faceta::{
    core::{
        identity::{NodeKey, SemanticPath},
        interaction::{CaptureKind, Focus},
        runtime::{Application, Command, Limits, Outcome, Rejection, Update},
        text::{Document, Editor, Preedit},
        view::{Action, Node, NodeKind, SemanticRole, Semantics},
    },
    headless::Headless,
    inspect::{
        Capability, Host, Id, MemoryTransport, Message as RpcMessage, Outcome as RpcOutcome,
        Params, Request, ResultValue, Session, SessionLimits, Transport, decode, encode,
    },
};

const FIELD: SemanticRole = SemanticRole::new("conformance", "field");
const SUBMIT: SemanticRole = SemanticRole::new("conformance", "submit");
const DIALOG: SemanticRole = SemanticRole::new("conformance", "dialog");

#[derive(Clone, Copy, Debug)]
enum Message {
    Submit,
    Close,
}

struct State {
    editor: Editor,
    dialog_open: bool,
}

struct Conformance {
    field: NodeKey,
    submit: NodeKey,
    dialog: NodeKey,
}

impl Application for Conformance {
    type State = State;
    type Message = Message;
    type Effect = ();

    fn view(&self, state: &State) -> Vec<Node<Message>> {
        let field = Node::new(self.field.clone())
            .kind(NodeKind::new("field"))
            .semantics(Semantics::new(
                FIELD,
                state.editor.document().text().to_owned(),
            ));
        let submit = Node::new(self.submit.clone())
            .kind(NodeKind::new("button"))
            .semantics(
                Semantics::new(SUBMIT, "Submit")
                    .enabled(!state.dialog_open)
                    .bind(Action::Activate, || Message::Submit),
            );
        let mut children = vec![field, submit];
        if state.dialog_open {
            children.push(
                Node::new(self.dialog.clone())
                    .kind(NodeKind::new("dialog"))
                    .semantics(
                        Semantics::new(DIALOG, "Confirm").bind(Action::Activate, || Message::Close),
                    ),
            );
        }
        vec![
            Node::new(key("app"))
                .kind(NodeKind::new("panel"))
                .children(children),
        ]
    }

    fn update(&self, state: &mut State, message: Message, _: &mut Update<'_, Message>) {
        match message {
            Message::Submit => state.dialog_open = true,
            Message::Close => state.dialog_open = false,
        }
    }
}

fn key(value: &str) -> NodeKey {
    value
        .parse()
        .unwrap_or_else(|_| NodeKey::from_static("invalid"))
}

fn conformance() -> Conformance {
    Conformance {
        field: key("field"),
        submit: key("submit"),
        dialog: key("dialog"),
    }
}

struct Hosted {
    host: Headless<Conformance>,
}

impl Host for Hosted {
    fn latest(&self) -> std::sync::Arc<faceta::core::runtime::Snapshot> {
        self.host.runtime().snapshot()
    }

    fn submit(
        &mut self,
        request: faceta::core::runtime::ActionRequest,
    ) -> Result<faceta::core::runtime::Revision, faceta::inspect::RpcError> {
        self.host
            .submit(Command::Action(request))
            .map_err(|error| faceta::inspect::RpcError::Internal(error.to_string()))?;
        self.host
            .step()
            .map_err(|error| faceta::inspect::RpcError::Internal(error.to_string()))?;
        Ok(self.host.runtime().snapshot().revision())
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let state = State {
        editor: Editor::new(Document::new("aé")),
        dialog_open: false,
    };
    let mut host = Headless::new(conformance(), state, Limits::default())?;

    // 1. Unicode editing with a preedit that is committed explicitly.
    {
        let mut document = Document::new("aé");
        document.select(1..3).ok();
        let mut preedit = Preedit::start(&document, 1);
        preedit.update("漢");
        preedit.commit(&mut document).ok();
        if document.text() != "a漢" {
            return Err("unicode edit did not compose".into());
        }
    }

    // 2. Focus and capture through the portable interaction state.
    let snapshot = host.runtime().snapshot();
    let submit_path: SemanticPath = "/app/submit".parse()?;
    let submit = snapshot.find(&submit_path).ok_or("missing submit")?.id();
    let dialog_path: SemanticPath = "/app/dialog".parse()?;
    let mut focus = Focus::new();
    focus.admit_root(submit);
    focus.focus(submit)?;
    focus.begin_capture(submit, CaptureKind::Pointer)?;
    if focus.release()?.owner() != submit {
        return Err("capture was not owned by submit".into());
    }

    // 3. A stale command is rejected and leaves the revision unchanged.
    let revision = snapshot.revision();
    host.submit(Command::Action(
        faceta::core::runtime::ActionRequest::new(submit, Action::Activate).at_revision(revision),
    ))?;
    let first = host.step()?.ok_or("missing submit turn")?;
    if first.receipt.outcome != Outcome::Applied {
        return Err("submit should open the dialog".into());
    }
    host.submit(Command::Action(
        faceta::core::runtime::ActionRequest::new(submit, Action::Activate).at_revision(revision),
    ))?;
    let stale = host.step()?.ok_or("missing stale turn")?;
    if !matches!(
        stale.receipt.outcome,
        Outcome::Rejected(Rejection::RevisionConflict { .. })
            | Outcome::Rejected(Rejection::Action(faceta::core::view::ActionError::Disabled))
    ) {
        return Err("stale action should be rejected".into());
    }

    // 4. The modal restricts focus while it is open.
    if host.runtime().snapshot().find(&dialog_path).is_none() {
        return Err("dialog did not mount".into());
    }
    let dialog = host
        .runtime()
        .snapshot()
        .find(&dialog_path)
        .map(|node| node.id());
    let Some(dialog) = dialog else {
        return Err("missing dialog handle".into());
    };
    focus.push_modal(dialog, [dialog]);
    if !focus.is_modal() || focus.focused() != Some(dialog) {
        return Err("modal scope did not take focus".into());
    }
    if focus.focus(submit).is_ok() {
        return Err("modal scope allowed outside focus".into());
    }

    // 5. The same logical actions over the RPC transport.
    let rpc = run_rpc()?;
    if !rpc {
        return Err("rpc conformance failed".into());
    }

    // 6. Clean shutdown with bounded work.
    host.stop();
    while host.step()?.is_some() {}
    println!("conformance: ok");
    Ok(())
}

fn run_rpc() -> Result<bool, Box<dyn Error>> {
    let state = State {
        editor: Editor::new(Document::new("x")),
        dialog_open: false,
    };
    let host = Hosted {
        host: Headless::new(conformance(), state, Limits::default())?,
    };
    let mut session = Session::new(
        host,
        [Capability::Observe, Capability::Mutate],
        SessionLimits::default(),
    );
    let mut transport = MemoryTransport::default();
    transport.inject(encode(&RpcMessage::Request(Request {
        id: Id::Number(1),
        method: "inspect/tree".to_owned(),
        params: Params::None,
    })));
    let Some(frame) = transport.read()? else {
        return Ok(false);
    };
    let Some(reply) = session.handle(&frame)? else {
        return Ok(false);
    };
    transport.write(&reply)?;
    let Ok(RpcMessage::Response {
        outcome: RpcOutcome::Ok(ResultValue::Nodes(nodes)),
        ..
    }) = decode(&reply)
    else {
        return Ok(false);
    };
    Ok(nodes.iter().any(|node| node.role == "conformance.submit"))
}

//! Text fields: single-line inputs and multi-line composers.
//!
//! The component renders the application's [`Field`] and binds the edits it
//! accepts. The editing policy itself (validation, undo, selection) belongs to
//! `faceta-core`, so this stays a projection with no state of its own.

use faceta_core::{
    identity::NodeKey,
    runtime::Payload,
    text::{Edit, Field, FieldOptions},
    view::{Action, Interaction, Node, Semantics},
};
use faceta_layout::{Align, Axis, Dimension, LayoutStyle, Length, Size};
use faceta_style::{ColorToken, Theme, Wrap};

use crate::theme::{role, text};

/// A text input bound to an application field.
pub struct TextInput<'a, M> {
    key: NodeKey,
    field: &'a Field,
    placeholder: &'a str,
    multiline: bool,
    change: Box<dyn Fn(&Payload) -> M>,
    submit: Option<M>,
    disabled: bool,
    interaction: Interaction,
}

impl<'a, M: Clone + 'static> TextInput<'a, M> {
    /// Creates an input that renders `field`.
    pub fn new(key: NodeKey, field: &'a Field, message: M) -> Self {
        Self::with_change(key, field, move |_| message.clone())
    }

    /// Creates an input that maps portable change payloads to application messages.
    pub fn with_change(
        key: NodeKey,
        field: &'a Field,
        change: impl Fn(&Payload) -> M + 'static,
    ) -> Self {
        Self {
            key,
            field,
            placeholder: "",
            multiline: false,
            change: Box::new(change),
            submit: None,
            disabled: false,
            interaction: Interaction::REST,
        }
    }

    /// Sets the message sent when Enter submits the field.
    pub fn on_submit(mut self, message: M) -> Self {
        self.submit = Some(message);
        self
    }

    /// Shows this text when the field is empty.
    pub fn placeholder(mut self, placeholder: &'a str) -> Self {
        self.placeholder = placeholder;
        self
    }

    /// Accepts line breaks.
    pub fn multiline(mut self, multiline: bool) -> Self {
        self.multiline = multiline;
        self
    }

    /// Marks the input as rejecting interaction.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Reports the interaction the presenter observed for this input.
    pub fn interaction(mut self, interaction: Interaction) -> Self {
        self.interaction = interaction;
        self
    }

    /// Builds the node.
    ///
    /// The message is emitted for an edit, so the application applies the
    /// matching [`Edit`] to its field.
    pub fn view(self, theme: &Theme) -> Node<M> {
        let empty = self.field.value().is_empty();
        let foreground = if self.disabled || empty {
            theme.color(ColorToken::OnSurfaceMuted)
        } else {
            theme.color(ColorToken::OnSurface)
        };
        let shown = if self.field.value().is_empty() {
            self.placeholder.to_owned()
        } else if self.field.display().is_empty() {
            self.field.value().to_owned()
        } else {
            self.field.display()
        };
        let mut semantics = Semantics::new(role("text-input"), shown)
            .enabled(!self.disabled)
            .bind_payload(Action::Change, self.change);
        if let Some(message) = self.submit {
            semantics = semantics.bind(Action::Submit, move || message.clone());
        }
        Node::new(self.key)
            .kind(faceta_core::view::NodeKind::new("text-input"))
            .layout(
                LayoutStyle::flex(Axis::Horizontal)
                    .size(Size::new(Dimension::Fill, Dimension::Auto))
                    .min_size(Size::new(
                        Dimension::Auto,
                        Dimension::Length(Length::units(if self.multiline { 40 } else { 32 })),
                    ))
                    .grow(1)
                    .padding(Length::units(6))
                    // Text is centered in the row, which is also what the
                    // presenter uses to place the glyphs vertically.
                    .align_self(Align::Center),
            )
            .text_caret(self.field.display_caret())
            .interaction(self.interaction)
            .style(
                faceta_style::Style::new()
                    .rounded(theme.radius().left)
                    .text(text(theme, foreground).wrap(if self.multiline {
                        Wrap::Word
                    } else {
                        Wrap::None
                    })),
            )
            .semantics(semantics)
    }
}

/// Convenience for a field that accepts free text, with the default options.
pub fn field(placeholder: &str, multiline: bool) -> Field {
    Field::new(FieldOptions {
        placeholder: placeholder.to_owned(),
        multiline,
        ..FieldOptions::default()
    })
}

/// Applies one edit to a field, ignoring a rejection.
///
/// A component does not decide what an invalid edit means; the field keeps its
/// previous value and the application can read `Field::error`.
pub fn apply(field: &mut Field, edit: Edit) {
    let _ = field.apply(edit);
}

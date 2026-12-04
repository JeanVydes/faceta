//! Markdown-to-nodes for the reference application.
//!
//! This lives in the app, not the framework: Faceta provides rich text spans
//! and structural nodes, and parsing markdown is an application concern. The
//! parser is deliberately small: headings, paragraphs, lists, inline bold and
//! code, and fenced code blocks.

use faceta::{
    core::{
        identity::NodeKey,
        view::{Node, NodeKind, RichText, SemanticRole, Semantics},
    },
    layout::{Axis, LayoutStyle, Length},
    style::{Color, Style, TextStyle, Weight},
};

use crate::palette::{CODE, MUTE, TEXT};

/// One parsed block of a markdown document.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// A `###` heading.
    Heading(String),
    /// A paragraph with inline spans.
    Paragraph(Vec<Inline>),
    /// A bulleted or numbered item.
    Item {
        /// Marker shown before the text, such as `•` or `1.`.
        marker: String,
        /// Inline content of the item.
        content: Vec<Inline>,
    },
    /// A fenced code block with an optional language.
    Code {
        /// Language tag, or empty.
        language: String,
        /// Raw code lines.
        lines: Vec<String>,
    },
}

/// An inline span of a paragraph.
#[derive(Clone, Debug, PartialEq)]
pub enum Inline {
    /// Ordinary text.
    Plain(String),
    /// `**strong**`.
    Strong(String),
    /// `` `code` ``.
    Code(String),
}

/// Parses a markdown document into blocks.
pub fn parse(markdown: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut lines = markdown.lines().peekable();
    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("```") {
            let language = rest.trim().to_owned();
            let mut code = Vec::new();
            for line in lines.by_ref() {
                if line.trim() == "```" {
                    break;
                }
                code.push(line.to_owned());
            }
            blocks.push(Block::Code {
                language,
                lines: code,
            });
        } else if let Some(heading) = trimmed.strip_prefix("### ") {
            blocks.push(Block::Heading(heading.to_owned()));
        } else if let Some(item) = trimmed.strip_prefix("- ") {
            blocks.push(Block::Item {
                marker: "•".to_owned(),
                content: inline(item),
            });
        } else if is_numbered(trimmed) {
            let (marker, rest) = trimmed.split_once(' ').unwrap_or((trimmed, ""));
            blocks.push(Block::Item {
                marker: marker.to_owned(),
                content: inline(rest),
            });
        } else if !trimmed.is_empty() {
            blocks.push(Block::Paragraph(inline(trimmed)));
        }
    }
    blocks
}

fn is_numbered(line: &str) -> bool {
    match line.split_once(". ") {
        Some((number, _)) => number.chars().all(|ch| ch.is_ascii_digit()) && !number.is_empty(),
        None => false,
    }
}

/// Splits a line into inline spans.
pub fn inline(text: &str) -> Vec<Inline> {
    let mut spans = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        if let Some((before, after)) = rest.split_once("**")
            && let Some((strong, tail)) = after.split_once("**")
        {
            if !before.is_empty() {
                spans.push(Inline::Plain(before.to_owned()));
            }
            spans.push(Inline::Strong(strong.to_owned()));
            rest = tail;
            continue;
        }
        if let Some((before, after)) = rest.split_once('`')
            && let Some((code, tail)) = after.split_once('`')
        {
            if !before.is_empty() {
                spans.push(Inline::Plain(before.to_owned()));
            }
            spans.push(Inline::Code(code.to_owned()));
            rest = tail;
            continue;
        }
        spans.push(Inline::Plain(rest.to_owned()));
        break;
    }
    spans
}

/// The base body style for markdown text.
fn body() -> TextStyle {
    TextStyle::new().size(Length::units(13)).color(TEXT)
}

/// Turns the inline spans of a block into rich text.
pub fn rich(spans: &[Inline]) -> RichText {
    let mut text = RichText::new();
    for span in spans {
        text = match span {
            Inline::Plain(value) => text.text(value.clone(), body()),
            Inline::Strong(value) => text.text(value.clone(), body().weight(Weight::Bold)),
            Inline::Code(value) => text.text(
                value.clone(),
                body()
                    .size(Length::units(12))
                    .color(Color::rgb(255, 170, 120))
                    .family("monospace"),
            ),
        };
    }
    text
}

/// Renders parsed blocks as nodes, keyed by their position.
pub fn render(blocks: &[Block]) -> Vec<Node<()>> {
    blocks
        .iter()
        .enumerate()
        .map(|(index, block)| {
            let node_key = NodeKey::from_static(match index {
                0 => "md-0",
                1 => "md-1",
                2 => "md-2",
                3 => "md-3",
                4 => "md-4",
                5 => "md-5",
                6 => "md-6",
                7 => "md-7",
                _ => "md-more",
            });
            match block {
                Block::Heading(text) => Node::new(node_key)
                    .kind(NodeKind::new("heading"))
                    .layout(LayoutStyle::flex(Axis::Horizontal).padding(Length::units(2)))
                    .style(
                        Style::new().text(
                            TextStyle::new()
                                .size(Length::units(16))
                                .weight(Weight::Bold)
                                .color(TEXT),
                        ),
                    )
                    .semantics(Semantics::new(
                        SemanticRole::new("reference", "heading"),
                        text.clone(),
                    )),
                Block::Paragraph(spans) => Node::new(node_key)
                    .kind(NodeKind::new("paragraph"))
                    .layout(LayoutStyle::flex(Axis::Horizontal).padding(Length::units(2)))
                    .style(Style::new().text(body()))
                    .text(rich(spans))
                    .semantics(Semantics::new(
                        SemanticRole::new("reference", "paragraph"),
                        " ".to_owned(),
                    )),
                Block::Item { marker, content } => Node::new(node_key)
                    .kind(NodeKind::new("item"))
                    .layout(
                        LayoutStyle::flex(Axis::Horizontal)
                            .padding(Length::units(2))
                            .gap(Length::units(4)),
                    )
                    .style(Style::new().text(body()))
                    .child(
                        Node::new(NodeKey::from_static("marker"))
                            .kind(NodeKind::new("marker"))
                            .style(Style::new().text(body().color(MUTE)))
                            .semantics(Semantics::new(
                                SemanticRole::new("reference", "marker"),
                                marker.clone(),
                            )),
                    )
                    .child(
                        Node::new(NodeKey::from_static("item-text"))
                            .kind(NodeKind::new("text"))
                            .style(Style::new().text(body()))
                            .text(rich(content))
                            .semantics(Semantics::new(
                                SemanticRole::new("reference", "item"),
                                " ".to_owned(),
                            )),
                    ),
                Block::Code { language, lines } => {
                    let _ = language;
                    let mut code = Node::new(node_key)
                        .kind(NodeKind::new("code"))
                        .layout(
                            LayoutStyle::flex(Axis::Vertical)
                                .padding(Length::units(6))
                                .gap(Length::units(2)),
                        )
                        .style(
                            Style::new()
                                .background(CODE)
                                .rounded(Length::units(8))
                                .text(
                                    TextStyle::new()
                                        .size(Length::units(12))
                                        .color(TEXT)
                                        .family("monospace"),
                                ),
                        );
                    for (index, line) in lines.iter().enumerate() {
                        code = code.child(
                            Node::new(match index {
                                0 => NodeKey::from_static("ln-0"),
                                1 => NodeKey::from_static("ln-1"),
                                2 => NodeKey::from_static("ln-2"),
                                3 => NodeKey::from_static("ln-3"),
                                4 => NodeKey::from_static("ln-4"),
                                5 => NodeKey::from_static("ln-5"),
                                _ => NodeKey::from_static("ln-more"),
                            })
                            .kind(NodeKind::new("line"))
                            .style(
                                Style::new().text(
                                    TextStyle::new()
                                        .size(Length::units(12))
                                        .color(highlight_color(line))
                                        .family("monospace"),
                                ),
                            )
                            .semantics(Semantics::new(
                                SemanticRole::new("reference", "line"),
                                line.clone(),
                            )),
                        );
                    }
                    code
                }
            }
        })
        .collect()
}

/// A trivial highlight: comments are muted, numbers are warm.
fn highlight_color(line: &str) -> Color {
    if line.trim_start().starts_with("//") || line.trim_start().starts_with('#') {
        return MUTE;
    }
    if line.chars().any(|ch| ch.is_ascii_digit()) {
        return Color::rgb(255, 170, 120);
    }
    TEXT
}

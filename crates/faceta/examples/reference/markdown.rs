//! Markdown-to-nodes for the reference application.
//!
//! This lives in the app, not the framework: Faceta provides rich text spans
//! and structural nodes, and parsing markdown is an application concern. The
//! parser is deliberately small: headings, paragraphs, lists, inline bold and
//! code, and fenced code blocks with a header row.

use std::str::FromStr;

use faceta::{
    core::{
        identity::NodeKey,
        view::{Node, NodeKind, RichText, SemanticRole, Semantics},
    },
    layout::{Axis, Dimension, LayoutStyle, Length, Size},
    style::{Color, Style, TextStyle, Weight},
};

use crate::palette::{CODE_HEADER, CODE_TEXT, MUTE, TEXT, USER};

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

/// A key from a prefix and an index, so long documents keep unique keys.
fn indexed(prefix: &str, index: usize) -> NodeKey {
    NodeKey::from_str(&format!("{prefix}-{index}")).unwrap_or_else(|_| NodeKey::from_static("more"))
}

/// The base body style for markdown text.
fn body() -> TextStyle {
    TextStyle::new()
        .size(Length::units(16))
        .line_height(Length::new(26.4).unwrap_or(Length::units(26)))
        .color(TEXT)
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
pub fn render(blocks: &[Block]) -> Vec<Node<crate::Message>> {
    blocks
        .iter()
        .enumerate()
        .map(|(index, block)| {
            let node_key = indexed("md", index);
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
                    .layout(LayoutStyle {
                        margin: faceta::style::Insets::new(
                            Length::ZERO,
                            Length::ZERO,
                            Length::units(12),
                            Length::ZERO,
                        ),
                        ..LayoutStyle::flex(Axis::Horizontal)
                    })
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
                    // `pre`: a dark card whose header names the language and
                    // offers a copy action, and whose body holds the lines.
                    let header = Node::new(NodeKey::from_static("code-header"))
                        .kind(NodeKind::new("code-header"))
                        .layout(
                            LayoutStyle::flex(Axis::Horizontal)
                                .size(Size::new(Dimension::Fill, Dimension::Auto))
                                .min_size(Size::new(
                                    Dimension::Auto,
                                    Dimension::Length(Length::units(41)),
                                ))
                                .padding_sides(faceta::style::Insets::new(
                                    Length::units(6),
                                    Length::units(8),
                                    Length::units(6),
                                    Length::units(16),
                                ))
                                .gap(Length::units(6)),
                        )
                        .style(
                            Style::new().background(CODE_HEADER).text(
                                TextStyle::new()
                                    .size(Length::units(12))
                                    .color(Color::rgb(180, 184, 194)),
                            ),
                        )
                        .child(
                            Node::new(NodeKey::from_static("language"))
                                .kind(NodeKind::new("language"))
                                .layout(
                                    LayoutStyle::flex(Axis::Horizontal)
                                        .size(Size::new(Dimension::Fill, Dimension::Auto))
                                        .grow(1),
                                )
                                .style(
                                    Style::new().text(
                                        TextStyle::new()
                                            .size(Length::units(12))
                                            .color(Color::rgb(180, 184, 194)),
                                    ),
                                )
                                .semantics(Semantics::new(
                                    SemanticRole::new("reference", "language"),
                                    if language.is_empty() {
                                        "code".to_owned()
                                    } else {
                                        language.clone()
                                    },
                                )),
                        )
                        .child(
                            Node::new(NodeKey::from_static("copy"))
                                .kind(NodeKind::new("copy"))
                                // `.ph button`: a 8-unit pill with a 14-unit
                                // icon before the label.
                                .layout(
                                    LayoutStyle::flex(Axis::Horizontal)
                                        // Left padding leaves room for the
                                        // leading 14-unit icon and its gap.
                                        .padding_sides(faceta::style::Insets::new(
                                            Length::units(4),
                                            Length::units(8),
                                            Length::units(4),
                                            Length::units(28),
                                        )),
                                )
                                .style(
                                    Style::new().text(
                                        TextStyle::new()
                                            .size(Length::units(12))
                                            .color(Color::rgb(180, 184, 194)),
                                    ),
                                )
                                .semantics(
                                    Semantics::new(SemanticRole::new("reference", "copy"), "Copy")
                                        .bind(faceta::core::view::Action::Activate, {
                                            let code = lines.join("\n");
                                            move || crate::Message::Copy(code.clone())
                                        }),
                                ),
                        );
                    let code = Node::new(node_key)
                        .kind(NodeKind::new("code"))
                        .layout(LayoutStyle {
                            margin: faceta::style::Insets::new(
                                Length::ZERO,
                                Length::ZERO,
                                Length::units(14),
                                Length::ZERO,
                            ),
                            ..LayoutStyle::flex(Axis::Vertical)
                                .size(Size::new(Dimension::Fill, Dimension::Auto))
                        })
                        .style(
                            Style::new()
                                .background(USER)
                                .border(faceta::style::Border::all(
                                    Length::units(1),
                                    crate::palette::LINE,
                                ))
                                .rounded(Length::units(14))
                                .overflow_hidden(),
                        )
                        .child(header);
                    // `pre code`: one padded block around every line, so the
                    // first and last line sit 14 units from the card edge.
                    let mut body = Node::new(NodeKey::from_static("code-body"))
                        .kind(NodeKind::new("code-body"))
                        .layout(
                            LayoutStyle::flex(Axis::Vertical)
                                .size(Size::new(Dimension::Fill, Dimension::Auto))
                                .padding_sides(faceta::style::Insets::new(
                                    Length::units(14),
                                    Length::units(16),
                                    Length::units(14),
                                    Length::units(16),
                                )),
                        );
                    for (index, line) in lines.iter().enumerate() {
                        body = body.child(
                            Node::new(indexed("ln", index))
                                .kind(NodeKind::new("line"))
                                .layout(
                                    LayoutStyle::flex(Axis::Horizontal)
                                        .size(Size::new(Dimension::Fill, Dimension::Auto)),
                                )
                                .style(
                                    Style::new().text(
                                        TextStyle::new()
                                            .size(Length::new(13.5).unwrap_or(Length::units(13)))
                                            .line_height(
                                                Length::new(16.7).unwrap_or(Length::units(17)),
                                            )
                                            .color(highlight_color(line))
                                            .wrap(faceta::style::Wrap::Pre)
                                            .family("monospace"),
                                    ),
                                )
                                .semantics(Semantics::new(
                                    SemanticRole::new("reference", "line"),
                                    if line.is_empty() {
                                        " ".to_owned()
                                    } else {
                                        line.clone()
                                    },
                                )),
                        );
                    }
                    code.child(body)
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
        return Color::rgb(247, 140, 108);
    }
    CODE_TEXT
}

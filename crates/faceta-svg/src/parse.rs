//! The parser for the supported SVG subset.
//!
//! Elements are matched by name and attributes by key. There is no XML
//! general-purpose parsing: no DTDs, entities, namespaces, or external
//! references, so malformed or hostile input fails with a typed error.

use faceta_icon::{Path, PathBuilder, Rect};

use super::Svg;

/// A document could not be parsed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SvgError {
    /// An element is outside the supported subset.
    #[error("unsupported SVG element <{0}>")]
    Unsupported(String),
    /// A required attribute is missing.
    #[error("<{element}> is missing the {attribute} attribute")]
    MissingAttribute {
        /// Element name.
        element: String,
        /// Attribute name.
        attribute: &'static str,
    },
    /// A numeric attribute could not be parsed.
    #[error("invalid number {value:?} for {attribute}")]
    InvalidNumber {
        /// Attribute name.
        attribute: String,
        /// Offending value.
        value: String,
    },
    /// A path command is not supported.
    #[error("unsupported path command {0:?}")]
    UnsupportedCommand(char),
    /// The markup is not well formed enough to scan.
    #[error("malformed SVG markup")]
    Malformed,
}

/// Parses an SVG document into its drawable paths.
pub fn parse(markup: &str) -> Result<Svg, SvgError> {
    let mut svg = Svg {
        width: 24.0,
        height: 24.0,
        paths: Vec::new(),
        filled: false,
    };
    let mut filled = false;
    for (name, attributes, closing) in elements(markup)? {
        if closing {
            continue;
        }
        match name.as_str() {
            "svg" => {
                if let Some(view_box) = attribute(&attributes, "viewBox") {
                    let parts = numbers(view_box)?;
                    if parts.len() == 4 {
                        svg.width = parts.get(2).copied().unwrap_or(24.0);
                        svg.height = parts.get(3).copied().unwrap_or(24.0);
                    }
                }
                if let Some(fill) = attribute(&attributes, "fill") {
                    filled = fill != "none";
                }
            }
            "g" => {
                if let Some(fill) = attribute(&attributes, "fill") {
                    filled = fill != "none";
                }
            }
            "path" => {
                let data =
                    attribute(&attributes, "d").ok_or_else(|| SvgError::MissingAttribute {
                        element: name.clone(),
                        attribute: "d",
                    })?;
                svg.paths.push(parse_d(data)?);
            }
            "rect" => {
                let x = number(&attributes, "x", 0.0)?;
                let y = number(&attributes, "y", 0.0)?;
                let width = number(&attributes, "width", 0.0)?;
                let height = number(&attributes, "height", 0.0)?;
                svg.paths.push(Rect::new(x, y, width, height).to_path());
            }
            "circle" => {
                let cx = number(&attributes, "cx", 0.0)?;
                let cy = number(&attributes, "cy", 0.0)?;
                let r = number(&attributes, "r", 0.0)?;
                svg.paths.push(circle(cx, cy, r));
            }
            "ellipse" => {
                let cx = number(&attributes, "cx", 0.0)?;
                let cy = number(&attributes, "cy", 0.0)?;
                let rx = number(&attributes, "rx", 0.0)?;
                let ry = number(&attributes, "ry", 0.0)?;
                svg.paths.push(ellipse(cx, cy, rx, ry));
            }
            "line" => {
                let x1 = number(&attributes, "x1", 0.0)?;
                let y1 = number(&attributes, "y1", 0.0)?;
                let x2 = number(&attributes, "x2", 0.0)?;
                let y2 = number(&attributes, "y2", 0.0)?;
                svg.paths
                    .push(PathBuilder::new().move_to(x1, y1).line_to(x2, y2).build());
            }
            "polyline" | "polygon" => {
                let points = attribute(&attributes, "points").unwrap_or("");
                let values = numbers(points)?;
                let mut builder = PathBuilder::new();
                for pair in values.chunks(2) {
                    match *pair {
                        [x, y] if builder_is_empty(&builder) => builder = builder.move_to(x, y),
                        [x, y] => builder = builder.line_to(x, y),
                        _ => {}
                    }
                }
                if name == "polygon" {
                    builder = builder.close();
                }
                svg.paths.push(builder.build());
            }
            // Non-drawing structural elements are skipped on purpose.
            "title" | "desc" => {}
            other => return Err(SvgError::Unsupported(other.to_owned())),
        }
    }
    svg.filled = filled;
    Ok(svg)
}

fn builder_is_empty(builder: &PathBuilder) -> bool {
    // A fresh builder has no commands; the first point starts the subpath.
    builder.clone().build().commands().is_empty()
}

/// Parses a `d` attribute into a path.
fn parse_d(data: &str) -> Result<Path, SvgError> {
    let mut builder = PathBuilder::new();
    let mut tokens = DataTokens::new(data);
    // The current point, which relative commands offset from.
    let mut current = (0.0_f32, 0.0_f32);
    let mut start = (0.0_f32, 0.0_f32);
    let mut command: Option<char> = None;
    loop {
        // A command letter starts a new command; otherwise the next numbers
        // repeat the previous one, as the SVG grammar allows.
        let current_command = match tokens.peek_command()? {
            Some(next) => {
                tokens.consume_command();
                command = Some(next);
                next
            }
            None if tokens.has_number() => command.ok_or(SvgError::Malformed)?,
            None => break,
        };
        match current_command {
            'M' | 'm' => {
                let (raw_x, raw_y) = tokens.point()?;
                let (x, y) = if current_command == 'm' {
                    (current.0 + raw_x, current.1 + raw_y)
                } else {
                    (raw_x, raw_y)
                };
                builder = builder.move_to(x, y);
                current = (x, y);
                start = (x, y);
                // Further coordinate pairs after a moveto are implicit linetos.
                command = Some(if current_command == 'm' { 'l' } else { 'L' });
            }
            'L' | 'l' => {
                let (raw_x, raw_y) = tokens.point()?;
                let point = if current_command == 'l' {
                    (current.0 + raw_x, current.1 + raw_y)
                } else {
                    (raw_x, raw_y)
                };
                builder = builder.line_to(point.0, point.1);
                current = point;
            }
            'H' | 'h' => {
                let raw = tokens.number()?;
                let x = if current_command == 'h' {
                    current.0 + raw
                } else {
                    raw
                };
                builder = builder.line_to(x, current.1);
                current = (x, current.1);
            }
            'V' | 'v' => {
                let raw = tokens.number()?;
                let y = if current_command == 'v' {
                    current.1 + raw
                } else {
                    raw
                };
                builder = builder.line_to(current.0, y);
                current = (current.0, y);
            }
            'C' | 'c' => {
                let (x1, y1) = tokens.point()?;
                let (x2, y2) = tokens.point()?;
                let (x, y) = tokens.point()?;
                let offset = |x: f32, y: f32| {
                    if current_command == 'c' {
                        (current.0 + x, current.1 + y)
                    } else {
                        (x, y)
                    }
                };
                let (x1, y1) = offset(x1, y1);
                let (x2, y2) = offset(x2, y2);
                let (x, y) = offset(x, y);
                builder = builder.curve_to(x1, y1, x2, y2, x, y);
                current = (x, y);
            }
            'Q' | 'q' => {
                let (qx, qy) = tokens.point()?;
                let (x, y) = tokens.point()?;
                let offset = |x: f32, y: f32| {
                    if current_command == 'q' {
                        (current.0 + x, current.1 + y)
                    } else {
                        (x, y)
                    }
                };
                let (qx, qy) = offset(qx, qy);
                let (x, y) = offset(x, y);
                // Elevate the quadratic to an exact cubic.
                let c1 = (qx, qy);
                let c2 = (x + (qx - x) / 3.0, y + (qy - y) / 3.0);
                builder = builder.curve_to(c1.0, c1.1, c2.0, c2.1, x, y);
                current = (x, y);
            }
            'A' | 'a' => {
                // An arc has rx, ry, rotation, two single-digit flags, then
                // the endpoint. The flags may be packed with the endpoint
                // ("1116" is flag, flag, 16), so each is read as one digit.
                let _ = tokens.number()?;
                let _ = tokens.number()?;
                let _ = tokens.number()?;
                let _ = tokens.flag()?;
                let _ = tokens.flag()?;
                let (raw_x, raw_y) = tokens.point()?;
                let point = if current_command == 'a' {
                    (current.0 + raw_x, current.1 + raw_y)
                } else {
                    (raw_x, raw_y)
                };
                builder = builder.line_to(point.0, point.1);
                current = point;
            }
            'Z' | 'z' => {
                builder = builder.close();
                current = start;
            }
            other => return Err(SvgError::UnsupportedCommand(other)),
        }
    }
    Ok(builder.build())
}

/// Splits a `d` attribute into commands and numbers.
struct DataTokens<'a> {
    value: &'a str,
    position: usize,
}

impl<'a> DataTokens<'a> {
    fn new(value: &'a str) -> Self {
        Self { value, position: 0 }
    }

    fn peek_command(&mut self) -> Result<Option<char>, SvgError> {
        self.skip();
        let rest = self.value.get(self.position..).unwrap_or("");
        match rest.chars().next() {
            Some(ch) if ch.is_ascii_alphabetic() => {
                if matches!(
                    ch,
                    'M' | 'm'
                        | 'L'
                        | 'l'
                        | 'H'
                        | 'h'
                        | 'V'
                        | 'v'
                        | 'C'
                        | 'c'
                        | 'Q'
                        | 'q'
                        | 'A'
                        | 'a'
                        | 'Z'
                        | 'z'
                ) {
                    Ok(Some(ch))
                } else {
                    Err(SvgError::UnsupportedCommand(ch))
                }
            }
            _ => Ok(None),
        }
    }

    fn consume_command(&mut self) {
        self.position += 1;
    }

    /// Reports whether the next token is a number rather than a command.
    fn has_number(&mut self) -> bool {
        self.skip();
        self.value
            .get(self.position..)
            .and_then(|rest| rest.chars().next())
            .is_some_and(|ch| ch.is_ascii_digit() || matches!(ch, '-' | '+' | '.'))
    }

    fn number(&mut self) -> Result<f32, SvgError> {
        self.skip();
        let start = self.position;
        let rest = self.value.get(start..).unwrap_or("");
        let mut end = 0;
        for (index, ch) in rest.char_indices() {
            // A sign only starts a number; inside one it separates values
            // ("7-7" is two numbers), and a second dot or exponent is invalid.
            let seen = rest.get(..index).unwrap_or("");
            let allowed = ch.is_ascii_digit()
                || (matches!(ch, '-' | '+') && index == 0)
                || (ch == '.' && !seen.contains('.'))
                || (matches!(ch, 'e' | 'E') && !seen.contains(['e', 'E']));
            if !allowed {
                break;
            }
            end = index + ch.len_utf8();
        }
        if end == 0 {
            return Err(SvgError::InvalidNumber {
                attribute: "d".to_owned(),
                value: rest.to_owned(),
            });
        }
        let slice = rest.get(..end).unwrap_or("");
        self.position = start + end;
        slice.parse().map_err(|_| SvgError::InvalidNumber {
            attribute: "d".to_owned(),
            value: slice.to_owned(),
        })
    }

    /// Reads exactly one digit, as an arc flag requires.
    fn flag(&mut self) -> Result<f32, SvgError> {
        self.skip();
        let rest = self.value.get(self.position..).unwrap_or("");
        let Some(ch) = rest.chars().next().filter(char::is_ascii_digit) else {
            return Err(SvgError::InvalidNumber {
                attribute: "d".to_owned(),
                value: rest.to_owned(),
            });
        };
        self.position += ch.len_utf8();
        ch.to_digit(10)
            .map(|digit| digit as f32)
            .ok_or_else(|| SvgError::InvalidNumber {
                attribute: "d".to_owned(),
                value: rest.to_owned(),
            })
    }

    fn point(&mut self) -> Result<(f32, f32), SvgError> {
        Ok((self.number()?, self.number()?))
    }

    fn skip(&mut self) {
        while let Some(ch) = self
            .value
            .get(self.position..)
            .and_then(|rest| rest.chars().next())
        {
            if !matches!(ch, ' ' | ',' | '\n' | '\t' | '\r') {
                break;
            }
            self.position += ch.len_utf8();
        }
    }
}

/// Iterates over tags in the markup as (name, attributes, closing).
/// One tag: its name, quoted attributes, and whether it is a closing tag.
type Tag = (String, Vec<(String, String)>, bool);

fn elements(markup: &str) -> Result<Vec<Tag>, SvgError> {
    let mut result = Vec::new();
    let mut rest = markup;
    while let Some(start) = rest.find('<') {
        rest = rest.get(start..).unwrap_or("");
        // Skip comments and declarations.
        if rest.starts_with("<!") {
            let end = rest.find('>').ok_or(SvgError::Malformed)?;
            rest = rest.get(end + 1..).unwrap_or("");
            continue;
        }
        let end = rest.find('>').ok_or(SvgError::Malformed)?;
        let inner = rest.get(1..end).unwrap_or("");
        rest = rest.get(end + 1..).unwrap_or("");
        let closing = inner.starts_with('/');
        let inner = inner.trim_start_matches('/').trim_end_matches('/').trim();
        let (name, attributes) = split_tag(inner);
        result.push((name, attributes, closing));
    }
    Ok(result)
}

fn attribute<'a>(attributes: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attributes
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

fn number(attributes: &[(String, String)], name: &str, fallback: f32) -> Result<f32, SvgError> {
    match attribute(attributes, name) {
        Some(value) => value.parse().map_err(|_| SvgError::InvalidNumber {
            attribute: name.to_owned(),
            value: value.to_owned(),
        }),
        None => Ok(fallback),
    }
}

fn numbers(value: &str) -> Result<Vec<f32>, SvgError> {
    value
        .split([' ', ',', '\n', '\t'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            part.parse().map_err(|_| SvgError::InvalidNumber {
                attribute: "numbers".to_owned(),
                value: part.to_owned(),
            })
        })
        .collect()
}

/// A circle approximated by four cubic segments.
fn circle(cx: f32, cy: f32, r: f32) -> Path {
    ellipse(cx, cy, r, r)
}

/// An ellipse approximated by four cubic segments.
fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32) -> Path {
    // The standard circular-arc constant.
    const K: f32 = 0.552_284_8;
    let (kx, ky) = (rx * K, ry * K);
    PathBuilder::new()
        .move_to(cx, cy - ry)
        .curve_to(cx + kx, cy - ry, cx + rx, cy - ky, cx + rx, cy)
        .curve_to(cx + rx, cy + ky, cx + kx, cy + ry, cx, cy + ry)
        .curve_to(cx - kx, cy + ry, cx - rx, cy + ky, cx - rx, cy)
        .curve_to(cx - rx, cy - ky, cx - kx, cy - ry, cx, cy - ry)
        .close()
        .build()
}

/// Splits a tag body into its name and quoted attribute pairs.
///
/// Attribute values may contain spaces, as path data does, so the value is
/// scanned up to its closing quote rather than split on whitespace.
fn split_tag(inner: &str) -> (String, Vec<(String, String)>) {
    let mut chars = inner.char_indices().peekable();
    let mut name_end = inner.len();
    for (index, ch) in chars.by_ref() {
        if ch.is_whitespace() {
            name_end = index;
            break;
        }
    }
    let name = inner.get(..name_end).unwrap_or("").to_owned();
    let mut attributes = Vec::new();
    let mut rest = inner.get(name_end..).unwrap_or("");
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            break;
        }
        let Some((key, after)) = rest.split_once('=') else {
            break;
        };
        let key = key.trim().to_owned();
        let after = after.trim_start();
        let mut value_end = after.len();
        if let Some(quote) = after.chars().next().filter(|ch| *ch == '"' || *ch == '\'') {
            let body = after.get(quote.len_utf8()..).unwrap_or("");
            value_end = body
                .find(quote)
                .map_or(after.len(), |index| index + 1 + quote.len_utf8());
        } else if let Some(index) = after.find(char::is_whitespace) {
            value_end = index;
        }
        let raw = after.get(..value_end).unwrap_or("");
        attributes.push((key, raw.trim_matches('"').trim_matches('\'').to_owned()));
        rest = after.get(value_end..).unwrap_or("");
    }
    (name, attributes)
}

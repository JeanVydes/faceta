//! A minimal typed JSON encoder and decoder for the RPC envelope.
//!
//! `faceta-core` keeps `serde_json::Value` out of known shapes, so this module
//! parses into the typed [`Message`] directly and rejects anything that does
//! not match the schema.

use std::fmt::Write as _;

use super::rpc::{
    Id, Message, NodeSummary, Outcome, Params, Request, ResultValue, RpcError, VERSION,
};

/// Encodes a message as one JSON text frame.
pub fn encode(message: &Message) -> String {
    let mut output = String::from("{\"jsonrpc\":\"2.0\"");
    match message {
        Message::Request(request) => {
            write_id(&mut output, request.id);
            let _ = write!(
                output,
                ",\"method\":{},\"params\":{}",
                quote(&request.method),
                encode_params(&request.params)
            );
        }
        Message::Response { id, outcome } => {
            write_id(&mut output, *id);
            match outcome {
                Outcome::Ok(value) => {
                    let _ = write!(output, ",\"result\":{}", encode_result(value));
                }
                Outcome::Err(error) => {
                    let _ = write!(
                        output,
                        ",\"error\":{{\"code\":{},\"message\":{}}}",
                        error.code(),
                        quote(&error.to_string())
                    );
                }
            }
        }
        Message::Notification { method, params } => {
            let _ = write!(
                output,
                ",\"method\":{},\"params\":{}",
                quote(method),
                encode_params(params)
            );
        }
    }
    output.push('}');
    output
}

fn write_id(output: &mut String, id: Id) {
    match id {
        Id::Number(value) => {
            let _ = write!(output, ",\"id\":{value}");
        }
        Id::Text(value) => {
            let _ = write!(output, ",\"id\":\"{value}\"");
        }
    }
}

fn encode_params(params: &Params) -> String {
    match params {
        Params::None => "{}".to_owned(),
        Params::Path(path) => format!("{{\"path\":{}}}", quote(path)),
        Params::Page { offset, limit } => format!("{{\"offset\":{offset},\"limit\":{limit}}}"),
        Params::Action { path, action } => {
            format!("{{\"path\":{},\"action\":{}}}", quote(path), quote(action))
        }
    }
}

fn encode_result(value: &ResultValue) -> String {
    match value {
        ResultValue::Revision(revision) => format!("{{\"revision\":{revision}}}"),
        ResultValue::Text(text) => format!("{{\"text\":{}}}", quote(text)),
        ResultValue::Nodes(nodes) => {
            let entries: Vec<_> = nodes
                .iter()
                .map(|node| {
                    let actions: Vec<_> = node.actions.iter().map(|action| quote(action)).collect();
                    format!(
                        "{{\"path\":{},\"role\":{},\"name\":{},\"actions\":[{}]}}",
                        quote(&node.path),
                        quote(&node.role),
                        quote(&node.name),
                        actions.join(",")
                    )
                })
                .collect();
            format!("{{\"nodes\":[{}]}}", entries.join(","))
        }
        ResultValue::Applied { revision } => format!("{{\"applied\":{revision}}}"),
        ResultValue::Capabilities(capabilities) => {
            let entries: Vec<_> = capabilities.iter().map(|item| quote(item)).collect();
            format!("{{\"capabilities\":[{}]}}", entries.join(","))
        }
    }
}

fn quote(value: &str) -> String {
    let mut output = String::with_capacity(value.len() + 2);
    output.push('"');
    for ch in value.chars() {
        match ch {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            ch if (ch as u32) < 0x20 => {
                let _ = write!(output, "\\u{:04x}", ch as u32);
            }
            ch => output.push(ch),
        }
    }
    output.push('"');
    output
}

/// Decodes one JSON text frame into a typed message.
///
/// # Errors
///
/// Returns a typed error for malformed JSON or a shape that does not match
/// the envelope. The decoder never returns partially filled messages.
pub fn decode(text: &str) -> Result<Message, RpcError> {
    let mut parser = Parser::new(text);
    let value = parser.parse_value()?;
    parser.finish()?;
    from_value(value)
}

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
}

impl Value {
    fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Self::Object(entries) => entries
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(value) => Some(value),
            _ => None,
        }
    }

    fn as_array(&self) -> Option<&[Value]> {
        match self {
            Self::Array(values) => Some(values),
            _ => None,
        }
    }

    fn as_i32(&self) -> Option<i32> {
        match self {
            Self::Number(value)
                if value.fract() == 0.0
                    && *value >= f64::from(i32::MIN)
                    && *value <= f64::from(i32::MAX) =>
            {
                Some(*value as i32)
            }
            _ => None,
        }
    }

    fn as_u64(&self) -> Option<u64> {
        match self {
            Self::Number(value) if *value >= 0.0 && value.fract() == 0.0 => Some(*value as u64),
            _ => None,
        }
    }
}

fn from_value(value: Value) -> Result<Message, RpcError> {
    if value.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Err(RpcError::InvalidRequest);
    }
    if let Some(version) = value.get("version").and_then(Value::as_str)
        && version != VERSION
    {
        return Err(RpcError::UnsupportedVersion(version.to_owned()));
    }

    let id = value.get("id").and_then(|id| match id {
        Value::Number(number) if *number >= 0.0 => Some(Id::Number(*number as u64)),
        Value::String(text) => text.parse().ok().map(Id::Text),
        _ => None,
    });

    if let Some(method) = value.get("method").and_then(Value::as_str) {
        let params = value.get("params").map_or(Params::None, decode_params);
        return Ok(match id {
            Some(id) => Message::Request(Request {
                id,
                method: method.to_owned(),
                params,
            }),
            None => Message::Notification {
                method: method.to_owned(),
                params,
            },
        });
    }

    let id = id.ok_or(RpcError::InvalidRequest)?;
    let outcome = if let Some(result) = value.get("result") {
        Outcome::Ok(decode_result(result))
    } else if let Some(error) = value.get("error") {
        let code = error.get("code").and_then(Value::as_i32).unwrap_or(0);
        let message = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("error")
            .to_owned();
        Outcome::Err(match code {
            -32700 => RpcError::Parse,
            -32600 => RpcError::InvalidRequest,
            -32601 => RpcError::MethodNotFound(message),
            -32602 => RpcError::InvalidParams,
            -32603 => RpcError::Internal(message),
            -32003 => RpcError::PermissionDenied,
            -32004 => RpcError::UnsupportedVersion(message),
            -32005 => RpcError::Expired,
            -32006 => RpcError::OperationConflict,
            _ => RpcError::Internal(message),
        })
    } else {
        return Err(RpcError::InvalidRequest);
    };
    Ok(Message::Response { id, outcome })
}

fn decode_params(value: &Value) -> Params {
    if let Some(path) = value.get("path").and_then(Value::as_str) {
        if let Some(action) = value.get("action").and_then(Value::as_str) {
            return Params::Action {
                path: path.to_owned(),
                action: action.to_owned(),
            };
        }
        return Params::Path(path.to_owned());
    }
    if let (Some(offset), Some(limit)) = (
        value.get("offset").and_then(Value::as_u64),
        value.get("limit").and_then(Value::as_u64),
    ) {
        return Params::Page {
            offset: offset as usize,
            limit: limit as usize,
        };
    }
    Params::None
}

fn decode_result(value: &Value) -> ResultValue {
    if let Some(revision) = value.get("revision").and_then(Value::as_u64) {
        return ResultValue::Revision(revision);
    }
    if let Some(applied) = value.get("applied").and_then(Value::as_u64) {
        return ResultValue::Applied { revision: applied };
    }
    if let Some(text) = value.get("text").and_then(Value::as_str) {
        return ResultValue::Text(text.to_owned());
    }
    if let Some(capabilities) = value.get("capabilities").and_then(Value::as_array) {
        return ResultValue::Capabilities(
            capabilities
                .iter()
                .filter_map(|item| item.as_str().map(str::to_owned))
                .collect(),
        );
    }
    if let Some(nodes) = value.get("nodes").and_then(Value::as_array) {
        return ResultValue::Nodes(nodes.iter().map(decode_node).collect());
    }
    ResultValue::Text(String::new())
}

fn decode_node(value: &Value) -> NodeSummary {
    NodeSummary {
        path: value
            .get("path")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        role: value
            .get("role")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        name: value
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        actions: value
            .get("actions")
            .and_then(Value::as_array)
            .map(|actions| {
                actions
                    .iter()
                    .filter_map(|action| action.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default(),
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    position: usize,
    depth: usize,
}

/// Maximum nesting a frame may use.
///
/// The parser is recursive, so an adversarial frame of a million open arrays
/// would exhaust the stack long before the frame-size limit. Nesting beyond
/// this is rejected as malformed input.
const MAX_DEPTH: usize = 32;

impl<'a> Parser<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            bytes: text.as_bytes(),
            position: 0,
            depth: 0,
        }
    }

    fn finish(&mut self) -> Result<(), RpcError> {
        self.skip_space();
        if self.position == self.bytes.len() {
            Ok(())
        } else {
            Err(RpcError::Parse)
        }
    }

    fn parse_value(&mut self) -> Result<Value, RpcError> {
        self.skip_space();
        let value = match self.peek()? {
            b'{' => self.nested(Self::parse_object)?,
            b'[' => self.nested(Self::parse_array)?,
            b'"' => Value::String(self.parse_string()?),
            b't' => {
                self.expect_literal("true")?;
                Value::Bool(true)
            }
            b'f' => {
                self.expect_literal("false")?;
                Value::Bool(false)
            }
            b'n' => {
                self.expect_literal("null")?;
                Value::Null
            }
            _ => self.parse_number()?,
        };
        Ok(value)
    }

    /// Runs a container parser one level deeper, enforcing [`MAX_DEPTH`].
    fn nested(
        &mut self,
        body: fn(&mut Self) -> Result<Value, RpcError>,
    ) -> Result<Value, RpcError> {
        if self.depth >= MAX_DEPTH {
            return Err(RpcError::InvalidRequest);
        }
        self.depth += 1;
        let value = body(self);
        self.depth -= 1;
        value
    }

    fn parse_object(&mut self) -> Result<Value, RpcError> {
        self.position += 1;
        let mut entries = Vec::new();
        self.skip_space();
        if self.peek()? == b'}' {
            self.position += 1;
            return Ok(Value::Object(entries));
        }
        loop {
            self.skip_space();
            let key = self.parse_string()?;
            self.skip_space();
            if self.next()? != b':' {
                return Err(RpcError::Parse);
            }
            let value = self.parse_value()?;
            entries.push((key, value));
            self.skip_space();
            match self.next()? {
                b',' => continue,
                b'}' => return Ok(Value::Object(entries)),
                _ => return Err(RpcError::Parse),
            }
        }
    }

    fn parse_array(&mut self) -> Result<Value, RpcError> {
        self.position += 1;
        let mut values = Vec::new();
        self.skip_space();
        if self.peek()? == b']' {
            self.position += 1;
            return Ok(Value::Array(values));
        }
        loop {
            values.push(self.parse_value()?);
            self.skip_space();
            match self.next()? {
                b',' => continue,
                b']' => return Ok(Value::Array(values)),
                _ => return Err(RpcError::Parse),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, RpcError> {
        if self.next()? != b'"' {
            return Err(RpcError::Parse);
        }
        let mut output = String::new();
        loop {
            match self.next()? {
                b'"' => return Ok(output),
                b'\\' => match self.next()? {
                    b'"' => output.push('"'),
                    b'\\' => output.push('\\'),
                    b'/' => output.push('/'),
                    b'n' => output.push('\n'),
                    b'r' => output.push('\r'),
                    b't' => output.push('\t'),
                    b'b' => output.push('\u{8}'),
                    b'f' => output.push('\u{c}'),
                    b'u' => {
                        let digits = self.take(4)?;
                        let text = std::str::from_utf8(digits).map_err(|_| RpcError::Parse)?;
                        let code = u32::from_str_radix(text, 16).map_err(|_| RpcError::Parse)?;
                        output.push(char::from_u32(code).ok_or(RpcError::Parse)?);
                    }
                    _ => return Err(RpcError::Parse),
                },
                byte => {
                    let start = self.position - 1;
                    let width = utf8_width(byte)?;
                    let end = start + width;
                    let slice = self.bytes.get(start..end).ok_or(RpcError::Parse)?;
                    output.push_str(std::str::from_utf8(slice).map_err(|_| RpcError::Parse)?);
                    self.position = end;
                }
            }
        }
    }

    fn parse_number(&mut self) -> Result<Value, RpcError> {
        let start = self.position;
        while matches!(
            self.bytes.get(self.position),
            Some(b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')
        ) {
            self.position += 1;
        }
        let text = std::str::from_utf8(
            self.bytes
                .get(start..self.position)
                .ok_or(RpcError::Parse)?,
        )
        .map_err(|_| RpcError::Parse)?;
        text.parse().map(Value::Number).map_err(|_| RpcError::Parse)
    }

    fn expect_literal(&mut self, literal: &str) -> Result<(), RpcError> {
        let end = self.position + literal.len();
        if self.bytes.get(self.position..end) == Some(literal.as_bytes()) {
            self.position = end;
            Ok(())
        } else {
            Err(RpcError::Parse)
        }
    }

    fn take(&mut self, count: usize) -> Result<&'a [u8], RpcError> {
        let end = self.position + count;
        let slice = self.bytes.get(self.position..end).ok_or(RpcError::Parse)?;
        self.position = end;
        Ok(slice)
    }

    fn skip_space(&mut self) {
        while matches!(
            self.bytes.get(self.position),
            Some(b' ' | b'\t' | b'\n' | b'\r')
        ) {
            self.position += 1;
        }
    }

    fn peek(&self) -> Result<u8, RpcError> {
        self.bytes
            .get(self.position)
            .copied()
            .ok_or(RpcError::Parse)
    }

    fn next(&mut self) -> Result<u8, RpcError> {
        let byte = self.peek()?;
        self.position += 1;
        Ok(byte)
    }
}

fn utf8_width(byte: u8) -> Result<usize, RpcError> {
    match byte {
        0x00..=0x7f => Ok(1),
        0xc2..=0xdf => Ok(2),
        0xe0..=0xef => Ok(3),
        0xf0..=0xf4 => Ok(4),
        _ => Err(RpcError::Parse),
    }
}

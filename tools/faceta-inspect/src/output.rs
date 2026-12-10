//! JSON output, one line per operation for automated consumers.

use std::error::Error;

use faceta_inspect::{Message, Outcome, decode};

/// Prints one reply as JSON, reusing the protocol's own encoder.
///
/// # Errors
///
/// Returns a typed error when the reply cannot be decoded or stdout fails.
pub fn reply(frame: &str) -> Result<(), Box<dyn Error>> {
    let message = decode(frame)?;
    let text = match message {
        Message::Response { outcome, .. } => match outcome {
            Outcome::Ok(value) => format!("{{\"ok\":{}}}", encode_value(&value)),
            Outcome::Err(error) => {
                format!(
                    "{{\"error\":{},\"code\":{}}}",
                    quote(&error.to_string()),
                    error.code()
                )
            }
        },
        other => faceta_inspect::encode(&other),
    };
    println!("{text}");
    Ok(())
}

/// Reports a failure on stderr.
///
/// # Errors
///
/// Returns the io error when stderr is unavailable.
pub fn report(error: &(dyn Error + 'static)) -> std::io::Result<()> {
    eprintln!("faceta-inspect: {error}");
    Ok(())
}

fn encode_value(value: &faceta_inspect::ResultValue) -> String {
    let frame = faceta_inspect::encode(&Message::Response {
        id: faceta_inspect::Id::Number(0),
        outcome: Outcome::Ok(value.clone()),
    });
    // Re-encode just the result payload of the frame the protocol produced.
    frame
        .split_once("\"result\":")
        .map(|(_, rest)| rest.trim_end_matches('}').to_owned())
        .unwrap_or_else(|| "null".to_owned())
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
            ch if (ch as u32) < 0x20 => output.push(' '),
            ch => output.push(ch),
        }
    }
    output.push('"');
    output
}

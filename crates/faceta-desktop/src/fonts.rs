//! Font loading without a system font service.
//!
//! The host registers fonts it can find on disk into a Parley
//! [`FontContext`]. This keeps shaping deterministic: the same font files
//! produce the same advances on every machine, and no fontconfig is needed.

use std::sync::OnceLock;

use parley::{FontContext, FontFamily};

use super::text::TextError;

/// Candidate font directories, in preference order.
const DIRECTORIES: [&str; 3] = [
    "/usr/share/fonts/truetype/dejavu",
    "/usr/share/fonts/truetype/liberation",
    "/usr/share/fonts/TTF",
];

/// Candidate font files, in preference order.
const FILES: [&str; 4] = [
    "DejaVuSans.ttf",
    "DejaVuSans-Bold.ttf",
    "LiberationSans-Regular.ttf",
    "LiberationSans-Bold.ttf",
];

static FAMILY: OnceLock<String> = OnceLock::new();

/// Returns a font context with the first available font family registered.
///
/// # Errors
///
/// Returns [`TextError::NoFont`] when no known font file exists.
pub fn context() -> Result<FontContext, TextError> {
    let mut fonts = FontContext::new();
    let mut name = None;
    for directory in DIRECTORIES {
        for file in FILES {
            let path = std::path::Path::new(directory).join(file);
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            let registered = fonts.collection.register_fonts(bytes.into(), None);
            if name.is_none()
                && let Some((family, _)) = registered.first()
            {
                let id = *family;
                if let Some(family_name) = fonts.collection.family_name(id) {
                    let family_name = family_name.to_owned();
                    name = Some(family_name);
                }
            }
        }
        if name.is_some() {
            break;
        }
    }
    let Some(name) = name else {
        return Err(TextError::NoFont);
    };
    let _ = FAMILY.set(name);
    Ok(fonts)
}

/// Returns the family a caller should request from the shaper.
pub fn family() -> FontFamily<'static> {
    FontFamily::named(FAMILY.get().map_or("sans-serif", String::as_str))
}

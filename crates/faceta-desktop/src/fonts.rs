//! Font loading without a system font service.
//!
//! The host registers fonts it can find on disk into a Parley
//! [`FontContext`]. This keeps shaping deterministic: the same font files
//! produce the same advances on every machine, and no fontconfig is needed.

use std::{borrow::Cow, cell::RefCell, sync::OnceLock};

use parley::{FontContext, FontFamily, FontFamilyName, LayoutContext, fontique::GenericFamily};

use super::text::TextError;

/// Candidate font directories, in preference order.
const DIRECTORIES: [&str; 3] = [
    "/usr/share/fonts/truetype/dejavu",
    "/usr/share/fonts/truetype/liberation",
    "/usr/share/fonts/TTF",
];

/// Candidate font files, in preference order.
///
/// Monospace files are registered too, so a span that asks for `monospace`
/// shapes with a real fixed-width face instead of an unresolved family.
const FILES: [&str; 6] = [
    "DejaVuSans.ttf",
    "DejaVuSans-Bold.ttf",
    "DejaVuSansMono.ttf",
    "LiberationSans-Regular.ttf",
    "LiberationSans-Bold.ttf",
    "LiberationMono-Regular.ttf",
];

static FAMILY: OnceLock<String> = OnceLock::new();

/// Returns a font context with the available font families registered.
///
/// The generic families are mapped onto the registered files as well: without
/// a system font service `sans-serif` and `monospace` resolve to nothing, and a
/// span asking for one would shape to an empty run.
///
/// # Errors
///
/// Returns [`TextError::NoFont`] when no known font file exists.
pub fn context() -> Result<FontContext, TextError> {
    let mut fonts = FontContext::new();
    let mut name = None;
    let mut families: Vec<(String, parley::fontique::FamilyId)> = Vec::new();
    for directory in DIRECTORIES {
        for file in FILES {
            let path = std::path::Path::new(directory).join(file);
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            for (family, _) in fonts.collection.register_fonts(bytes.into(), None) {
                if let Some(family_name) = fonts.collection.family_name(family) {
                    families.push((family_name.to_owned(), family));
                }
            }
            if name.is_none()
                && let Some((_, family)) = families.first()
                && let Some(family_name) = fonts.collection.family_name(*family)
            {
                name = Some(family_name.to_owned());
            }
        }
        if name.is_some() {
            break;
        }
    }
    let Some(name) = name else {
        return Err(TextError::NoFont);
    };
    // One family may be reported once per registered file, so duplicates are
    // dropped before they reach the generic family lists.
    let mut seen = Vec::new();
    families.retain(|(_, id)| {
        let fresh = !seen.contains(id);
        seen.push(*id);
        fresh
    });
    let is_mono = |family: &str| family.to_ascii_lowercase().contains("mono");
    let mono: Vec<_> = families
        .iter()
        .filter(|(family, _)| is_mono(family))
        .map(|(_, id)| *id)
        .collect();
    let sans: Vec<_> = families
        .iter()
        .filter(|(family, _)| !is_mono(family))
        .map(|(_, id)| *id)
        .collect();
    for generic in [GenericFamily::Monospace, GenericFamily::UiMonospace] {
        // Without a fixed-width file the default face is still better than an
        // empty run: the text keeps its real advances.
        let list = if mono.is_empty() { &sans } else { &mono };
        fonts
            .collection
            .set_generic_families(generic, list.iter().copied());
    }
    for generic in [GenericFamily::SansSerif, GenericFamily::UiSansSerif] {
        fonts
            .collection
            .set_generic_families(generic, sans.iter().copied());
    }
    let _ = FAMILY.set(name);
    Ok(fonts)
}

/// Returns the default family the shaper falls back to.
pub fn default_family() -> &'static str {
    FAMILY.get().map_or("sans-serif", String::as_str)
}

/// Resolves a requested family name into a shaper family list.
///
/// CSS generic names such as `monospace` map to the matching generic family,
/// and every list ends with the default family, so an unknown name still
/// shapes with the registered font instead of producing an empty run.
pub fn family(requested: Option<&str>) -> FontFamily<'static> {
    let fallback = FontFamilyName::Named(Cow::Borrowed(default_family()));
    let Some(requested) = requested else {
        return FontFamily::Single(fallback);
    };
    let primary = match requested.to_ascii_lowercase().as_str() {
        "monospace" => FontFamilyName::Generic(GenericFamily::Monospace),
        "sans-serif" => FontFamilyName::Generic(GenericFamily::SansSerif),
        "serif" => FontFamilyName::Generic(GenericFamily::Serif),
        "system-ui" => FontFamilyName::Generic(GenericFamily::SystemUi),
        "cursive" => FontFamilyName::Generic(GenericFamily::Cursive),
        "fantasy" => FontFamilyName::Generic(GenericFamily::Fantasy),
        _ => FontFamilyName::Named(Cow::Owned(requested.to_owned())),
    };
    FontFamily::List(Cow::Owned(vec![primary, fallback]))
}

thread_local! {
    /// Font discovery reads and parses files, so it is done once per thread
    /// and reused by every shaping call on that thread.
    static SHAPING: RefCell<Option<(FontContext, LayoutContext<[u8; 4]>)>> = const { RefCell::new(None) };
}

/// Runs `body` with a thread-local font and layout context.
///
/// Loading happens on the first call per thread. Reusing the contexts avoids
/// reparsing fonts and reallocating scratch buffers on every shape.
///
/// # Errors
///
/// Returns [`TextError::NoFont`] when no known font file exists, and any error
/// from `body`.
pub fn with_context<R>(
    body: impl FnOnce(&mut FontContext, &mut LayoutContext<[u8; 4]>) -> R,
) -> Result<R, TextError> {
    SHAPING.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            *slot = Some((context()?, LayoutContext::new()));
        }
        let Some((fonts, layouts)) = slot.as_mut() else {
            return Err(TextError::NoFont);
        };
        Ok(body(fonts, layouts))
    })
}

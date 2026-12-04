//! Release tag validation against the facade manifest.

use cargo_metadata::semver::Version;

pub(super) fn verify_tag(tag: &str, version: &Version) -> Result<(), TagError> {
    if *version == Version::new(0, 0, 0) {
        return Err(TagError::ScaffoldVersion);
    }

    let expected = format!("v{version}");
    if tag != expected {
        return Err(TagError::Mismatch {
            expected,
            received: tag.to_owned(),
        });
    }

    Ok(())
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub(super) enum TagError {
    #[error("0.0.0 is reserved for the project scaffold")]
    ScaffoldVersion,
    #[error("release tag must be {expected}, got {received}")]
    Mismatch { expected: String, received: String },
}

#[cfg(test)]
#[path = "../tests/release/tag.rs"]
mod tests;

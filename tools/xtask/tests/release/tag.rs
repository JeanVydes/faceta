use super::{TagError, Version, verify_tag};

#[test]
fn rejects_publication_of_the_scaffold_version() {
    assert_eq!(
        verify_tag("v0.0.0", &Version::new(0, 0, 0)),
        Err(TagError::ScaffoldVersion)
    );
}

#[test]
fn matches_the_tag_to_the_manifest_version() {
    let version = Version::new(0, 1, 0);
    assert_eq!(verify_tag("v0.1.0", &version), Ok(()));
    assert_eq!(
        verify_tag("v0.1.1", &version),
        Err(TagError::Mismatch {
            expected: "v0.1.0".into(),
            received: "v0.1.1".into(),
        })
    );
}

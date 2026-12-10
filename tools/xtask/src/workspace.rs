//! Coordinates validation of the workspace and its publication policy.

mod dependencies;
mod error;
mod features;
mod publication;
mod source;

use cargo_metadata::{MetadataCommand, semver::Version};

pub(super) use error::WorkspaceError;

pub(super) fn verify() -> Result<Version, WorkspaceError> {
    let metadata = MetadataCommand::new()
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .no_deps()
        .other_options(["--locked".into()])
        .exec()?;
    let packages = metadata.workspace_packages();
    let facade = dependencies::RuntimeCrate::Facade.find_in(&packages)?;
    publication::verify(&metadata.workspace_root, &packages, facade)?;
    dependencies::verify(&packages)?;
    source::verify(&metadata.workspace_root)?;
    features::verify(&packages)?;
    Ok(facade.version.clone())
}

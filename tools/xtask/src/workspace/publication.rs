//! Registry targeting and license checks for shipped packages.

use std::fs;

use cargo_metadata::{Package, camino::Utf8Path};

use super::WorkspaceError;

const LICENSES: [&str; 2] = ["LICENSE-MIT", "LICENSE-APACHE"];

pub(super) fn verify(
    root: &Utf8Path,
    packages: &[&Package],
    facade: &Package,
) -> Result<(), WorkspaceError> {
    if !matches!(facade.publish.as_deref(), Some([registry]) if registry == "crates-io") {
        return Err(WorkspaceError::FacadePublication);
    }
    for package in packages {
        if package.id != facade.id && !matches!(package.publish.as_deref(), Some([])) {
            return Err(WorkspaceError::PrivatePublication(package.name.clone()));
        }
    }

    let package_root = facade
        .manifest_path
        .parent()
        .ok_or_else(|| WorkspaceError::FacadeDirectory(facade.manifest_path.clone()))?;
    for license in LICENSES {
        if read_license(root, license)? != read_license(package_root, license)? {
            return Err(WorkspaceError::LicenseMismatch(license));
        }
    }
    Ok(())
}

fn read_license(directory: &Utf8Path, name: &str) -> Result<Vec<u8>, WorkspaceError> {
    let path = directory.join(name);
    fs::read(&path).map_err(|source| WorkspaceError::ReadLicense { path, source })
}

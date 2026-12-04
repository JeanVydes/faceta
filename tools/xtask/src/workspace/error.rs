//! Errors raised by workspace verification.

use std::io;

use cargo_metadata::{PackageName, camino::Utf8PathBuf};

use super::dependencies::RuntimeCrate;

#[derive(Debug, thiserror::Error)]
pub(crate) enum WorkspaceError {
    #[error("could not read Cargo workspace metadata")]
    Metadata(#[from] cargo_metadata::Error),
    #[error("{0} is missing from the workspace")]
    MissingRuntimeCrate(RuntimeCrate),
    #[error("{package} may not depend on {dependency}")]
    ForbiddenDependency {
        package: RuntimeCrate,
        dependency: String,
    },
    #[error("faceta must target only crates.io")]
    FacadePublication,
    #[error("private workspace package {0} must set publish = false")]
    PrivatePublication(PackageName),
    #[error("faceta has no package directory for manifest {0}")]
    FacadeDirectory(Utf8PathBuf),
    #[error("could not read license at {path}")]
    ReadLicense {
        path: Utf8PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the packaged {0} must match its copy at the workspace root")]
    LicenseMismatch(&'static str),
}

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
    #[error("could not read {path}")]
    Source {
        path: Utf8PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{path} is {lines} lines, over its recorded budget of {limit}")]
    SourceGrowth {
        path: String,
        lines: usize,
        limit: usize,
    },
    #[error(
        "{path} is {lines} lines, over the {threshold}-line review threshold and has no recorded budget"
    )]
    UnbudgetedSource {
        path: String,
        lines: usize,
        threshold: usize,
    },
    #[error("cargo metadata returned no resolved graph")]
    NoResolve,
    #[error("facade features [{features}] did not resolve {package}")]
    FeatureMissing { features: String, package: String },
    #[error("facade features [{features}] resolved {package}, which they must not pull in")]
    FeatureLeak { features: String, package: String },
}

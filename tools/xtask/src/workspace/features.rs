//! Feature isolation: each facade feature resolves to its own crate and
//! no unrelated presenter.
//!
//! A successful all-features build proves nothing about isolation, so each
//! supported combination is resolved through Cargo metadata and the resulting
//! dependency names are checked against what the feature is allowed to pull in.

use cargo_metadata::Package;

use super::WorkspaceError;

/// One facade feature selection and the optional crates it may resolve to.
///
/// Non-optional dependencies of the facade are always present, so only
/// feature-gated crates are listed: a feature must enable its own crate and
/// none of the unrelated presenters.
struct Case {
    /// Feature list passed to Cargo, empty for the bare facade.
    features: &'static [&'static str],
    /// Optional workspace crates that must be enabled.
    required: &'static [&'static str],
    /// Optional workspace crates that must not be enabled.
    forbidden: &'static [&'static str],
}

/// Every supported selection, including the ones that must stay isolated.
const CASES: &[Case] = &[
    Case {
        features: &[],
        required: &[],
        forbidden: &[
            "faceta-desktop",
            "faceta-terminal",
            "faceta-headless",
            "faceta-inspect",
            "faceta-components",
            "faceta-render",
        ],
    },
    Case {
        features: &["headless"],
        required: &["faceta-headless"],
        forbidden: &["faceta-desktop", "faceta-terminal", "faceta-render"],
    },
    Case {
        features: &["inspect"],
        required: &["faceta-inspect"],
        forbidden: &["faceta-desktop", "faceta-terminal"],
    },
    Case {
        features: &["terminal"],
        required: &["faceta-terminal"],
        forbidden: &["faceta-desktop", "faceta-render"],
    },
    Case {
        features: &["desktop"],
        required: &["faceta-desktop"],
        forbidden: &["faceta-terminal"],
    },
    Case {
        features: &["components"],
        required: &["faceta-components"],
        forbidden: &["faceta-desktop", "faceta-terminal"],
    },
    Case {
        features: &["components", "headless"],
        required: &["faceta-components", "faceta-headless"],
        forbidden: &["faceta-desktop", "faceta-terminal"],
    },
    Case {
        features: &["components", "terminal"],
        required: &["faceta-components", "faceta-terminal"],
        forbidden: &["faceta-desktop", "faceta-render"],
    },
    Case {
        features: &["components", "desktop"],
        required: &["faceta-components", "faceta-desktop"],
        forbidden: &["faceta-terminal"],
    },
    Case {
        features: &["desktop", "terminal", "headless", "inspect", "components"],
        required: &[
            "faceta-desktop",
            "faceta-terminal",
            "faceta-headless",
            "faceta-inspect",
            "faceta-components",
        ],
        forbidden: &[],
    },
];

/// Expands one facade feature selection into the workspace crates it enables.
///
/// The graph is read from the facade's declared feature table rather than from
/// a resolved dependency graph: `cargo metadata` resolves optional
/// dependencies for the whole workspace (other members' development
/// dependencies enable them), so the resolved package list cannot prove
/// isolation on its own. This check verifies what each feature actually wires,
/// while CI compiles every feature separately to prove the build.
fn resolve(package: &Package, features: &[&str]) -> Vec<String> {
    let mut enabled: Vec<String> = features.iter().map(|name| (*name).to_owned()).collect();
    let mut crates = Vec::new();
    let mut index = 0;
    while index < enabled.len() {
        let Some(feature) = enabled.get(index).cloned() else {
            break;
        };
        index += 1;
        let entries = match package.features.get(&feature) {
            Some(entries) => entries.clone(),
            None => vec![feature.clone()],
        };
        for entry in entries {
            if let Some(dependency) = entry.strip_prefix("dep:") {
                crates.push(dependency.to_owned());
            } else if let Some((dependency, nested)) = entry.split_once('/') {
                crates.push(dependency.to_owned());
                if !enabled.iter().any(|seen| seen == nested) {
                    // A forwarded feature may itself enable more dependencies.
                    enabled.push(nested.to_owned());
                }
            } else if !enabled.contains(&entry) {
                enabled.push(entry);
            }
        }
    }
    crates
}

/// Checks every case in [`CASES`].
pub(crate) fn verify(packages: &[&Package]) -> Result<(), WorkspaceError> {
    let facade = packages
        .iter()
        .find(|package| package.name.as_str() == "faceta")
        .ok_or(WorkspaceError::NoResolve)?;
    for case in CASES {
        let resolved = resolve(facade, case.features);
        let has = |name: &str| resolved.iter().any(|candidate| candidate == name);
        for required in case.required {
            if !has(required) {
                return Err(WorkspaceError::FeatureMissing {
                    features: case.features.join(","),
                    package: (*required).to_owned(),
                });
            }
        }
        for forbidden in case.forbidden {
            if has(forbidden) {
                return Err(WorkspaceError::FeatureLeak {
                    features: case.features.join(","),
                    package: (*forbidden).to_owned(),
                });
            }
        }
    }
    Ok(())
}

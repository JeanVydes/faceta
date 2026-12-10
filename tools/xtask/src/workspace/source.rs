//! Source-quality ratchet: review thresholds and non-increasing limits.
//!
//! A file at or below the review threshold is ordinary. A larger file must be
//! listed in `architecture/source-budget.toml` with a reason and its current
//! limit, and the check rejects growth past that limit. This keeps oversized
//! modules visible and forces a decomposition decision instead of letting
//! them grow silently.

use std::{collections::BTreeMap, fs};

use cargo_metadata::camino::Utf8Path;

use super::WorkspaceError;

/// Physical lines above which a Rust source file needs a recorded exception.
pub(crate) const REVIEW_THRESHOLD: usize = 300;

/// Parses `path = limit` pairs, ignoring comments and blank lines.
pub(super) fn parse(text: &str) -> BTreeMap<String, usize> {
    let mut limits = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((path, limit)) = line.split_once('=')
            && let Ok(limit) = limit.trim().parse()
        {
            limits.insert(path.trim().to_owned(), limit);
        }
    }
    limits
}

/// Counts the physical lines of a file.
fn lines(path: &Utf8Path) -> Result<usize, WorkspaceError> {
    fs::read_to_string(path)
        .map(|text| text.lines().count())
        .map_err(|source| WorkspaceError::Source {
            path: path.to_owned(),
            source,
        })
}

/// Verifies every Rust source file against the recorded budget.
pub(crate) fn verify(root: &Utf8Path) -> Result<(), WorkspaceError> {
    let budget_path = root.join("architecture/source-budget.toml");
    let limits = match fs::read_to_string(&budget_path) {
        Ok(text) => parse(&text),
        Err(source) => {
            return Err(WorkspaceError::Source {
                path: budget_path,
                source,
            });
        }
    };
    for directory in ["crates", "tools"] {
        walk(root, &root.join(directory), &limits)?;
    }
    Ok(())
}

fn walk(
    root: &Utf8Path,
    directory: &Utf8Path,
    limits: &BTreeMap<String, usize>,
) -> Result<(), WorkspaceError> {
    let entries = fs::read_dir(directory).map_err(|source| WorkspaceError::Source {
        path: directory.to_owned(),
        source,
    })?;
    for entry in entries {
        let entry = entry.map_err(|source| WorkspaceError::Source {
            path: directory.to_owned(),
            source,
        })?;
        let path = directory.join(entry.file_name().to_string_lossy().as_ref());
        if path.is_dir() {
            if path.file_name() != Some("target") {
                walk(root, &path, limits)?;
            }
            continue;
        }
        if path.extension() != Some("rs") {
            continue;
        }
        let count = lines(&path)?;
        if count <= REVIEW_THRESHOLD {
            continue;
        }
        let relative = path.strip_prefix(root).unwrap_or(&path).to_string();
        match limits.get(&relative) {
            Some(limit) if count <= *limit => {}
            Some(limit) => {
                return Err(WorkspaceError::SourceGrowth {
                    path: relative,
                    lines: count,
                    limit: *limit,
                });
            }
            None => {
                return Err(WorkspaceError::UnbudgetedSource {
                    path: relative,
                    lines: count,
                    threshold: REVIEW_THRESHOLD,
                });
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/workspace/source.rs"]
mod tests;

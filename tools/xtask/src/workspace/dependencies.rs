//! Allowed dependency directions between Faceta's runtime crates.

use std::fmt;

use cargo_metadata::{DependencyKind, Package};

use super::WorkspaceError;

// Declare each crate and its edges once. Generate the enum and exhaustive lookups together.
macro_rules! runtime_crates {
    ($($variant:ident => $name:literal [$($dependency:ident),*]),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum RuntimeCrate {
            $($variant),+
        }

        impl RuntimeCrate {
            const ALL: &'static [Self] = &[$(Self::$variant),+];

            const fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $name),+
                }
            }

            const fn allowed_dependencies(self) -> &'static [Self] {
                match self {
                    $(Self::$variant => &[$(Self::$dependency),*]),+
                }
            }
        }
    };
}

runtime_crates! {
    Core => "faceta-core" [Style, Layout],
    Style => "faceta-style" [],
    Layout => "faceta-layout" [Style],
    Icon => "faceta-icon" [Style],
    Svg => "faceta-svg" [Icon],
    Render => "faceta-render" [Core, Style, Icon],
    Desktop => "faceta-desktop" [Core, Style, Layout, Render],
    Terminal => "faceta-terminal" [Core, Style, Layout],
    Headless => "faceta-headless" [Core, Style, Layout],
    Inspect => "faceta-inspect" [Core],
    Components => "faceta-components" [Core, Style, Layout],
    Facade => "faceta" [Core, Style, Layout, Icon, Svg, Desktop, Terminal, Headless, Inspect, Components],
}

impl RuntimeCrate {
    pub(super) fn find_in<'a>(
        self,
        packages: &[&'a Package],
    ) -> Result<&'a Package, WorkspaceError> {
        packages
            .iter()
            .copied()
            .find(|package| package.name.as_str() == self.name())
            .ok_or(WorkspaceError::MissingRuntimeCrate(self))
    }

    fn verify_dependency(self, name: &str, local: bool) -> Result<(), WorkspaceError> {
        let allowed = self
            .allowed_dependencies()
            .iter()
            .any(|dep| dep.name() == name);
        if (local || self == Self::Facade) && !allowed {
            return Err(WorkspaceError::ForbiddenDependency {
                package: self,
                dependency: name.to_owned(),
            });
        }
        Ok(())
    }
}

impl fmt::Display for RuntimeCrate {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(self.name())
    }
}

pub(super) fn verify(packages: &[&Package]) -> Result<(), WorkspaceError> {
    for &kind in RuntimeCrate::ALL {
        let package = kind.find_in(packages)?;
        for dependency in &package.dependencies {
            if dependency.kind == DependencyKind::Development {
                continue;
            }
            let local = dependency.path.is_some()
                || packages
                    .iter()
                    .any(|member| member.name.as_str() == dependency.name);
            kind.verify_dependency(&dependency.name, local)?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/workspace/dependencies.rs"]
mod tests;

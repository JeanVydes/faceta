use super::{RuntimeCrate, WorkspaceError};

#[test]
fn terminal_uses_core_contracts_without_linking_to_gpu_rendering() {
    assert!(
        RuntimeCrate::Terminal
            .verify_dependency(RuntimeCrate::Core.name(), true)
            .is_ok()
    );
    assert!(matches!(
        RuntimeCrate::Terminal.verify_dependency(RuntimeCrate::Render.name(), true),
        Err(WorkspaceError::ForbiddenDependency {
            package: RuntimeCrate::Terminal,
            ..
        })
    ));
}

#[test]
fn facade_limits_dependencies_to_public_entry_points() {
    assert!(
        RuntimeCrate::Facade
            .verify_dependency(RuntimeCrate::Terminal.name(), true)
            .is_ok()
    );
    assert!(matches!(
        RuntimeCrate::Facade.verify_dependency(RuntimeCrate::Render.name(), true),
        Err(WorkspaceError::ForbiddenDependency {
            package: RuntimeCrate::Facade,
            ..
        })
    ));
    assert!(
        RuntimeCrate::Facade
            .verify_dependency("serde_json", false)
            .is_err()
    );
}

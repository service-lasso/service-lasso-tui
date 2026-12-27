//! Exact OS calls for the shared reducer. Windows is test-only until its host gate.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(super) use lasso_core::{
    NativeOwnerError as Error, NativePreparedRecord as Prepared, NativePublicationEffect as Effect,
    NativeSavedRecord as Record,
};
#[cfg(all(windows, test))]
pub(super) use lasso_core::{
    WindowsOwnerError as Error, WindowsPreparedRecord as Prepared,
    WindowsPublicationEffect as Effect, WindowsSavedRecord as Record,
};
use std::path::Path;
pub(super) fn bootstrap(directory: &Path) -> Result<Record, Error> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        Record::open_config_directory(directory)
    }
    #[cfg(all(windows, test))]
    {
        // The original Windows owner already admits only creation of its final
        // directory component under the retained absolute handle walk.
        Record::open(directory)
    }
}
pub(super) fn publish(mut prepared: Prepared) -> Result<Effect, Error> {
    prepared.publish_replacement()
}
pub(super) fn clear(
    mut prepared: Prepared,
    permit: lasso_core::SavedCleanup,
) -> Result<Effect, Error> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        prepared.clear_record_with_permit(permit)
    }
    #[cfg(all(windows, test))]
    {
        prepared
            .clear_record_with_permit(permit)
            .map(|()| Effect::ClearApplied)
    }
}

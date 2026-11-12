pub mod diagnostics;

use crate::errors::AppResult;

/// Common lifecycle contract for all managed backend services.
pub trait ManagedService: Send + Sync {
    /// Stable service identifier used in lifecycle diagnostics and error reporting.
    fn name(&self) -> &'static str;

    /// Initializes the service. Implementations must be safe against partial failures.
    fn initialize(&self) -> AppResult<()>;

    /// Tears down service resources. Must be idempotent and safe when called uninitialized.
    fn shutdown(&self) -> AppResult<()>;

    /// Returns whether the service currently holds active initialized state.
    fn is_active(&self) -> bool;
}


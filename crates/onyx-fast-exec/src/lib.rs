//! Workspace lifecycle scheduler. Controllers own component-specific readiness and execution.
mod manifest;
pub mod process;
mod scheduler;
pub use manifest::{ExecutionSettings, WorkspaceManifest};
pub use scheduler::{ComponentController, ComponentError, FastExecute, TransitionReport};

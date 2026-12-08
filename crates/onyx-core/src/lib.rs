//! ONYX Core: configuration, component metadata, lifecycle validation and events.
pub mod component;
pub mod config;
pub mod error;
pub mod event;
pub mod lifecycle;
pub mod logging;

pub use component::{ComponentDefinition, ComponentRegistry, ComponentType, RestartPolicy};
pub use error::{ErrorCode, OnyxError, Result};
pub use event::{EventBus, EventEnvelope, OnyxEvent};
pub use lifecycle::ComponentState;

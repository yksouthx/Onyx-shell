use thiserror::Error;

/// Stable diagnostic categories shared by Core, Pulse, and Fast Execute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ErrorCode {
    ComponentNotFound = 1,
    ExecutionFailure = 2,
    InitializationTimeout = 3,
    CommunicationFailure = 4,
    PermissionFailure = 5,
    MissingDependency = 6,
    InvalidConfiguration = 7,
    ComponentCrashed = 8,
    ResourceFailure = 9,
    UnsupportedVersion = 10,
}

#[derive(Debug, Error)]
pub enum OnyxError {
    #[error("invalid configuration: {0}")]
    InvalidConfiguration(String),
    #[error("component '{0}' is already registered")]
    DuplicateComponent(String),
    #[error("component '{0}' was not found")]
    ComponentNotFound(String),
    #[error("invalid lifecycle transition for '{component}': {from} -> {to}")]
    InvalidTransition {
        component: String,
        from: String,
        to: String,
    },
    #[error("component '{component}' has missing dependency '{dependency}'")]
    MissingDependency {
        component: String,
        dependency: String,
    },
    #[error("dependency cycle contains '{0}'")]
    DependencyCycle(String),
    #[error("event channel is closed")]
    EventChannelClosed,
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("serialization error: {0}")]
    Serialization(String),
}

pub type Result<T, E = OnyxError> = std::result::Result<T, E>;

impl OnyxError {
    pub fn code(&self) -> ErrorCode {
        match self {
            Self::InvalidConfiguration(_) => ErrorCode::InvalidConfiguration,
            Self::DuplicateComponent(_) => ErrorCode::InvalidConfiguration,
            Self::ComponentNotFound(_) => ErrorCode::ComponentNotFound,
            Self::MissingDependency { .. } | Self::DependencyCycle(_) => {
                ErrorCode::MissingDependency
            }
            Self::InvalidTransition { .. } => ErrorCode::ExecutionFailure,
            Self::Io(_) | Self::Serialization(_) | Self::EventChannelClosed => {
                ErrorCode::CommunicationFailure
            }
        }
    }
}

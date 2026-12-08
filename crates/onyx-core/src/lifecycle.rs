use crate::{OnyxError, Result};
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ComponentState {
    Stopped,
    Starting,
    Active,
    Suspended,
    Resuming,
    Failed,
}
impl fmt::Display for ComponentState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self)
    }
}

pub fn transition(component: &str, from: ComponentState, to: ComponentState) -> Result<()> {
    use ComponentState::*;
    let valid = matches!(
        (from, to),
        (Stopped, Starting)
            | (Starting, Active)
            | (Starting, Failed)
            | (Active, Suspended)
            | (Active, Failed)
            | (Suspended, Failed)
            | (Suspended, Resuming)
            | (Resuming, Active)
            | (Resuming, Failed)
            | (Active, Stopped)
            | (Suspended, Stopped)
            | (Failed, Starting)
    );
    if !valid {
        return Err(OnyxError::InvalidTransition {
            component: component.into(),
            from: from.to_string(),
            to: to.to_string(),
        });
    }
    tracing::debug!(component, %from, %to, "component lifecycle transition");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transition_table_accepts_expected_path() {
        for (a, b) in [
            (ComponentState::Stopped, ComponentState::Starting),
            (ComponentState::Starting, ComponentState::Active),
            (ComponentState::Active, ComponentState::Suspended),
            (ComponentState::Suspended, ComponentState::Resuming),
            (ComponentState::Resuming, ComponentState::Active),
            (ComponentState::Active, ComponentState::Stopped),
            (ComponentState::Active, ComponentState::Failed),
            (ComponentState::Suspended, ComponentState::Failed),
            (ComponentState::Failed, ComponentState::Starting),
        ] {
            transition("test", a, b).unwrap();
        }
    }
    #[test]
    fn rejects_invalid_transition() {
        assert!(transition("test", ComponentState::Stopped, ComponentState::Active).is_err());
    }
}

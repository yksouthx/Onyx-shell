use crate::ComponentState;
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EventEnvelope {
    pub version: u16,
    pub event_id: Uuid,
    pub correlation_id: Option<Uuid>,
    pub timestamp_unix_ms: u128,
    pub source: String,
    pub event: OnyxEvent,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum OnyxEvent {
    WorkspaceChanged {
        previous: u32,
        current: u32,
    },
    FullscreenEntered {
        workspace_id: u32,
    },
    FullscreenExited {
        workspace_id: u32,
    },
    WindowOpened {
        workspace_id: u32,
        app_id: Option<String>,
    },
    WindowClosed {
        workspace_id: u32,
        app_id: Option<String>,
    },
    WindowFocused {
        workspace_id: u32,
        app_id: Option<String>,
    },
    ComponentStartRequested {
        component_id: String,
    },
    ComponentStarted {
        component_id: String,
    },
    ComponentSuspended {
        component_id: String,
    },
    ComponentReady {
        component_id: String,
    },
    ComponentFailed {
        component_id: String,
        error_code: u32,
    },
    RetryRequested {
        component_id: String,
    },
    WorkspaceReady {
        workspace_id: u32,
        elapsed_ms: u64,
        failed: Vec<String>,
    },
    VolumeChanged {
        percent: u8,
    },
    BrightnessChanged {
        percent: u8,
    },
    MediaStatusChanged {
        title: String,
        artist: Option<String>,
        playing: bool,
    },
    NotificationAdded {
        id: u32,
        title: String,
        body: String,
    },
    NotificationDismissed {
        id: u32,
    },
    RuntimeStateRequested,
    RuntimeStateSnapshot {
        components: Vec<ComponentRuntimeState>,
    },
    ReloadConfigRequested,
}
impl OnyxEvent {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::WorkspaceChanged { .. } => "workspace_changed",
            Self::FullscreenEntered { .. } => "fullscreen_entered",
            Self::FullscreenExited { .. } => "fullscreen_exited",
            Self::WindowOpened { .. } => "window_opened",
            Self::WindowClosed { .. } => "window_closed",
            Self::WindowFocused { .. } => "window_focused",
            Self::ComponentStartRequested { .. } => "component_start_requested",
            Self::ComponentStarted { .. } => "component_started",
            Self::ComponentSuspended { .. } => "component_suspended",
            Self::ComponentReady { .. } => "component_ready",
            Self::ComponentFailed { .. } => "component_failed",
            Self::RetryRequested { .. } => "retry_requested",
            Self::WorkspaceReady { .. } => "workspace_ready",
            Self::VolumeChanged { .. } => "volume_changed",
            Self::BrightnessChanged { .. } => "brightness_changed",
            Self::MediaStatusChanged { .. } => "media_status_changed",
            Self::NotificationAdded { .. } => "notification_added",
            Self::NotificationDismissed { .. } => "notification_dismissed",
            Self::RuntimeStateRequested => "runtime_state_requested",
            Self::RuntimeStateSnapshot { .. } => "runtime_state_snapshot",
            Self::ReloadConfigRequested => "reload_config_requested",
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ComponentRuntimeState {
    pub id: String,
    pub state: ComponentState,
}
impl EventEnvelope {
    pub fn new(source: impl Into<String>, event: OnyxEvent, correlation_id: Option<Uuid>) -> Self {
        Self {
            version: 1,
            event_id: Uuid::new_v4(),
            correlation_id,
            timestamp_unix_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis(),
            source: source.into(),
            event,
        }
    }
}

#[derive(Clone)]
pub struct EventBus {
    tx: tokio::sync::broadcast::Sender<EventEnvelope>,
}
impl EventBus {
    pub fn new(capacity: usize) -> Self {
        let (tx, _) = tokio::sync::broadcast::channel(capacity.max(1));
        Self { tx }
    }
    pub fn subscribe(&self) -> tokio::sync::broadcast::Receiver<EventEnvelope> {
        self.tx.subscribe()
    }
    pub fn publish(&self, event: EventEnvelope) -> crate::Result<usize> {
        self.tx
            .send(event)
            .map_err(|_| crate::OnyxError::EventChannelClosed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn bus_delivers_envelopes() {
        let bus = EventBus::new(8);
        let mut rx = bus.subscribe();
        let e = EventEnvelope::new(
            "test",
            OnyxEvent::WorkspaceChanged {
                previous: 1,
                current: 2,
            },
            None,
        );
        bus.publish(e.clone()).unwrap();
        assert_eq!(rx.recv().await.unwrap(), e);
    }

    #[test]
    fn integration_event_kinds_are_stable() {
        assert_eq!(
            OnyxEvent::VolumeChanged { percent: 50 }.kind(),
            "volume_changed"
        );
        assert_eq!(
            OnyxEvent::BrightnessChanged { percent: 75 }.kind(),
            "brightness_changed"
        );
        assert_eq!(
            OnyxEvent::NotificationAdded {
                id: 7,
                title: "Update".into(),
                body: "Ready".into(),
            }
            .kind(),
            "notification_added"
        );
    }
}

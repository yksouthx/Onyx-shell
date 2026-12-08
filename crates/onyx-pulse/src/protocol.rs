use onyx_core::event::EventEnvelope;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const PROTOCOL_VERSION: u16 = 1;
pub const MAX_FRAME_SIZE: usize = 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PulseFrame {
    pub version: u16,
    pub id: Uuid,
    pub correlation_id: Option<Uuid>,
    pub source: String,
    pub destination: Option<String>,
    pub timestamp_unix_ms: u128,
    pub payload: PulsePayload,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", content = "data", rename_all = "snake_case")]
pub enum PulsePayload {
    Request {
        method: String,
        data: serde_json::Value,
    },
    Response {
        ok: bool,
        data: serde_json::Value,
        error: Option<String>,
    },
    Publish {
        event: EventEnvelope,
    },
    Event {
        event: EventEnvelope,
    },
    Subscribe {
        event_kinds: Vec<String>,
    },
    Ack {
        message: String,
    },
}

impl PulseFrame {
    pub fn new(
        source: impl Into<String>,
        payload: PulsePayload,
        correlation_id: Option<Uuid>,
    ) -> Self {
        Self {
            version: PROTOCOL_VERSION,
            id: Uuid::new_v4(),
            correlation_id,
            source: source.into(),
            destination: None,
            timestamp_unix_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis(),
            payload,
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.version != PROTOCOL_VERSION {
            return Err(format!("unsupported protocol version {}", self.version));
        }
        if self.source.is_empty() || self.source.len() > 128 {
            return Err("source must contain 1 to 128 bytes".into());
        }
        if self.destination.as_ref().is_some_and(|s| s.len() > 128) {
            return Err("destination exceeds 128 bytes".into());
        }
        if let PulsePayload::Request { method, .. } = &self.payload {
            if method.is_empty() || method.len() > 128 {
                return Err("request method must contain 1 to 128 bytes".into());
            }
        }
        if let PulsePayload::Subscribe { event_kinds } = &self.payload {
            if event_kinds.len() > 128 || event_kinds.iter().any(|k| k.is_empty() || k.len() > 128)
            {
                return Err("invalid subscription list".into());
            }
        }
        Ok(())
    }
}

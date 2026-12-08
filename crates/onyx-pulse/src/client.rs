use crate::{
    frame::{read_frame, write_frame},
    protocol::{PulseFrame, PulsePayload},
};
use onyx_core::event::EventEnvelope;
use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    net::UnixStream,
    sync::{broadcast, oneshot},
};
use uuid::Uuid;

type Pending = Arc<Mutex<HashMap<Uuid, oneshot::Sender<PulseFrame>>>>;
#[derive(Clone)]
pub struct PulseClient {
    writer: Arc<tokio::sync::Mutex<tokio::net::unix::OwnedWriteHalf>>,
    pending: Pending,
    events: broadcast::Sender<EventEnvelope>,
    source: String,
}

impl PulseClient {
    pub async fn connect(
        path: impl AsRef<Path>,
        source: impl Into<String>,
    ) -> std::io::Result<Self> {
        let stream = UnixStream::connect(path).await?;
        let (mut reader, writer) = stream.into_split();
        let pending: Pending = Arc::new(Mutex::new(HashMap::new()));
        let (events_tx, _) = broadcast::channel(256);
        let rx_pending = pending.clone();
        let rx_events = events_tx.clone();
        tokio::spawn(async move {
            loop {
                match read_frame(&mut reader).await {
                    Ok(Some(frame)) => {
                        if let Some(id) = frame.correlation_id {
                            if let Some(tx) = rx_pending
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .remove(&id)
                            {
                                let _ = tx.send(frame);
                                continue;
                            }
                        }
                        if let PulsePayload::Event { event } = frame.payload {
                            let _ = rx_events.send(event);
                        }
                    }
                    Ok(None) => break,
                    Err(e) => {
                        tracing::debug!(error=%e,"Pulse connection reader stopped");
                        break;
                    }
                }
            }
            for (_, tx) in rx_pending.lock().unwrap_or_else(|e| e.into_inner()).drain() {
                drop(tx);
            }
        });
        Ok(Self {
            writer: Arc::new(tokio::sync::Mutex::new(writer)),
            pending,
            events: events_tx,
            source: source.into(),
        })
    }
    pub fn subscribe_events(&self) -> broadcast::Receiver<EventEnvelope> {
        self.events.subscribe()
    }
    pub async fn request(
        &self,
        method: impl Into<String>,
        data: serde_json::Value,
        timeout: Duration,
    ) -> std::io::Result<PulseFrame> {
        let frame = PulseFrame::new(
            self.source.clone(),
            PulsePayload::Request {
                method: method.into(),
                data,
            },
            None,
        );
        self.exchange(frame, timeout).await
    }
    pub async fn subscribe(&self, kinds: Vec<String>, timeout: Duration) -> std::io::Result<()> {
        let f = PulseFrame::new(
            self.source.clone(),
            PulsePayload::Subscribe { event_kinds: kinds },
            None,
        );
        let reply = self.exchange(f, timeout).await?;
        match reply.payload {
            PulsePayload::Ack { .. } => Ok(()),
            _ => Err(std::io::Error::other(
                "server did not acknowledge subscription",
            )),
        }
    }
    pub async fn publish(&self, event: EventEnvelope, timeout: Duration) -> std::io::Result<()> {
        let f = PulseFrame::new(self.source.clone(), PulsePayload::Publish { event }, None);
        let reply = self.exchange(f, timeout).await?;
        match reply.payload {
            PulsePayload::Ack { .. } => Ok(()),
            _ => Err(std::io::Error::other("server did not acknowledge event")),
        }
    }
    async fn exchange(&self, frame: PulseFrame, timeout: Duration) -> std::io::Result<PulseFrame> {
        let id = frame.id;
        let (tx, rx) = oneshot::channel();
        self.pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id, tx);
        if let Err(e) = write_frame(&mut *self.writer.lock().await, &frame).await {
            self.pending
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .remove(&id);
            return Err(e);
        }
        match tokio::time::timeout(timeout, rx).await {
            Ok(Ok(reply)) => Ok(reply),
            Ok(Err(_)) => Err(std::io::Error::new(
                std::io::ErrorKind::ConnectionAborted,
                "Pulse connection closed",
            )),
            Err(_) => {
                self.pending
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .remove(&id);
                Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "Pulse request timed out",
                ))
            }
        }
    }
}

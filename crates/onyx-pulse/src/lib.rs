//! Versioned, length-framed ONYX IPC over authenticated Unix domain sockets.
mod client;
mod frame;
pub mod protocol;
mod server;
pub use client::PulseClient;
pub use protocol::{PulseFrame, PulsePayload};
pub use server::PulseServer;

#[cfg(test)]
mod tests {
    use super::*;
    use onyx_core::event::{EventBus, EventEnvelope, OnyxEvent};
    use std::time::Duration;
    use tokio::net::UnixStream;
    use tokio::sync::watch;

    #[tokio::test]
    async fn clients_ping_and_receive_filtered_published_events() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pulse.sock");
        let events = EventBus::new(32);
        let server = PulseServer::bind(&path, events).await.unwrap();
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let server_task = tokio::spawn(server.run(shutdown_rx));

        let publisher = PulseClient::connect(&path, "publisher").await.unwrap();
        let watcher = PulseClient::connect(&path, "watcher").await.unwrap();
        let mut received = watcher.subscribe_events();
        watcher
            .subscribe(vec!["workspace_changed".into()], Duration::from_secs(2))
            .await
            .unwrap();
        let reply = publisher
            .request("ping", serde_json::Value::Null, Duration::from_secs(2))
            .await
            .unwrap();
        assert!(matches!(
            reply.payload,
            PulsePayload::Response { ok: true, .. }
        ));
        let envelope = EventEnvelope::new(
            "test",
            OnyxEvent::WorkspaceChanged {
                previous: 1,
                current: 2,
            },
            None,
        );
        publisher
            .publish(envelope.clone(), Duration::from_secs(2))
            .await
            .unwrap();
        let got = tokio::time::timeout(Duration::from_secs(2), received.recv())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(got.event, envelope.event);
        assert!(got.source.starts_with("uid:"));

        let _ = shutdown_tx.send(true);
        server_task.await.unwrap().unwrap();
        assert!(!path.exists());
    }

    #[tokio::test]
    async fn incompatible_protocol_version_gets_an_explicit_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pulse.sock");
        let server = PulseServer::bind(&path, EventBus::new(8)).await.unwrap();
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let server_task = tokio::spawn(server.run(shutdown_rx));

        let stream = UnixStream::connect(&path).await.unwrap();
        let (mut reader, mut writer) = stream.into_split();
        let mut request = PulseFrame::new(
            "old-client",
            PulsePayload::Request {
                method: "ping".into(),
                data: serde_json::Value::Null,
            },
            None,
        );
        request.version = 2;
        let request_id = request.id;
        crate::frame::write_frame(&mut writer, &request)
            .await
            .unwrap();
        let reply = crate::frame::read_frame(&mut reader)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(reply.correlation_id, Some(request_id));
        assert!(matches!(
            reply.payload,
            PulsePayload::Response {
                ok: false,
                error: Some(message),
                ..
            } if message.contains("unsupported protocol version 2")
        ));

        let _ = shutdown_tx.send(true);
        server_task.await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn components_status_tracks_lifecycle_events() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pulse.sock");
        let events = EventBus::new(32);
        let server = PulseServer::bind(&path, events).await.unwrap();
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let server_task = tokio::spawn(server.run(shutdown_rx));

        let publisher = PulseClient::connect(&path, "publisher").await.unwrap();
        let watcher = PulseClient::connect(&path, "watcher").await.unwrap();
        publisher
            .publish(
                EventEnvelope::new(
                    "test",
                    OnyxEvent::ComponentReady {
                        component_id: "shell".into(),
                    },
                    None,
                ),
                Duration::from_secs(2),
            )
            .await
            .unwrap();

        tokio::time::sleep(Duration::from_millis(20)).await;
        let response = watcher
            .request(
                "components",
                serde_json::Value::Null,
                Duration::from_secs(2),
            )
            .await
            .unwrap();
        assert!(matches!(
            response.payload,
            PulsePayload::Response { ok: true, data, .. }
                if data["components"][0]["id"] == "shell"
                    && data["components"][0]["state"] == "active"
        ));

        let _ = shutdown_tx.send(true);
        server_task.await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn unknown_destination_returns_an_explicit_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pulse.sock");
        let server = PulseServer::bind(&path, EventBus::new(8)).await.unwrap();
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let server_task = tokio::spawn(server.run(shutdown_rx));

        let stream = UnixStream::connect(&path).await.unwrap();
        let (mut reader, mut writer) = stream.into_split();
        let mut request = PulseFrame::new(
            "client",
            PulsePayload::Request {
                method: "ping".into(),
                data: serde_json::Value::Null,
            },
            None,
        );
        request.destination = Some("unknown-service".into());
        let request_id = request.id;
        crate::frame::write_frame(&mut writer, &request)
            .await
            .unwrap();
        let reply = crate::frame::read_frame(&mut reader)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(reply.correlation_id, Some(request_id));
        assert!(matches!(
            reply.payload,
            PulsePayload::Response {
                ok: false,
                error: Some(message),
                ..
            } if message.contains("unknown destination")
        ));

        let _ = shutdown_tx.send(true);
        server_task.await.unwrap().unwrap();
    }
}

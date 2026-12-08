use onyx_core::event::{EventEnvelope, OnyxEvent};
use onyx_pulse::{PulseClient, PulsePayload};
use std::{
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::Duration,
};
use tokio::time::sleep;

struct Daemon(Child);
impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start_daemon(temp: &tempfile::TempDir) -> (Daemon, PathBuf) {
    let config_home = temp.path().join("config");
    let onyx_config = config_home.join("onyx");
    let runtime = temp.path().join("runtime");
    let workspace_dir = onyx_config.join("workspaces");
    std::fs::create_dir_all(&workspace_dir).unwrap();
    std::fs::create_dir_all(&runtime).unwrap();
    let examples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../configs");
    std::fs::copy(examples.join("core.toml"), onyx_config.join("core.toml")).unwrap();
    std::fs::copy(
        examples.join("workspaces/1.toml"),
        workspace_dir.join("1.toml"),
    )
    .unwrap();

    let child = Command::new(env!("CARGO_BIN_EXE_onyx-core-daemon"))
        .env("XDG_CONFIG_HOME", &config_home)
        .env("XDG_RUNTIME_DIR", &runtime)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    (Daemon(child), runtime.join("onyx/pulse.sock"))
}

async fn connect_when_ready(socket: &std::path::Path) -> PulseClient {
    for _ in 0..100 {
        if let Ok(client) = PulseClient::connect(socket, "e2e-test").await {
            return client;
        }
        sleep(Duration::from_millis(20)).await;
    }
    panic!("daemon did not create its Pulse socket");
}

#[tokio::test]
async fn daemon_and_cli_library_communicate_across_process_boundary() {
    let temp = tempfile::tempdir().unwrap();
    let (_daemon, socket) = start_daemon(&temp);
    let client = connect_when_ready(&socket).await;
    let pong = client
        .request("ping", serde_json::Value::Null, Duration::from_secs(2))
        .await
        .unwrap();
    assert!(matches!(
        pong.payload,
        PulsePayload::Response { ok: true, .. }
    ));

    let mut events = client.subscribe_events();
    client
        .subscribe(vec!["workspace_ready".into()], Duration::from_secs(2))
        .await
        .unwrap();
    client
        .publish(
            EventEnvelope::new(
                "e2e-test",
                OnyxEvent::WorkspaceChanged {
                    previous: 0,
                    current: 1,
                },
                None,
            ),
            Duration::from_secs(2),
        )
        .await
        .unwrap();
    let ready = tokio::time::timeout(Duration::from_secs(2), events.recv())
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(
        ready.event,
        OnyxEvent::WorkspaceReady {
            workspace_id: 1,
            ..
        }
    ));
}

#[tokio::test]
async fn daemon_handles_sigterm_and_removes_its_socket() {
    let temp = tempfile::tempdir().unwrap();
    let (mut daemon, socket) = start_daemon(&temp);
    let _client = connect_when_ready(&socket).await;

    let signal = Command::new("/bin/kill")
        .args(["-TERM", &daemon.0.id().to_string()])
        .status()
        .unwrap();
    assert!(signal.success());

    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    loop {
        if daemon.0.try_wait().unwrap().is_some() {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "daemon did not exit after SIGTERM"
        );
        sleep(Duration::from_millis(20)).await;
    }
    assert!(
        !socket.exists(),
        "Pulse socket remained after graceful shutdown"
    );
}

#[tokio::test]
async fn daemon_reload_request_and_runtime_status_are_observable() {
    let temp = tempfile::tempdir().unwrap();
    let (_daemon, socket) = start_daemon(&temp);
    let client = connect_when_ready(&socket).await;

    let status = client
        .request("status", serde_json::Value::Null, Duration::from_secs(2))
        .await
        .unwrap();
    assert!(matches!(
        status.payload,
        PulsePayload::Response { ok: true, data, .. }
            if data["service"] == "onyx-core"
                && data["protocol"] == onyx_pulse::protocol::PROTOCOL_VERSION
    ));

    let reload = client
        .request(
            "reload_config",
            serde_json::Value::Null,
            Duration::from_secs(2),
        )
        .await
        .unwrap();
    assert!(matches!(
        reload.payload,
        PulsePayload::Response { ok: true, .. }
    ));

    let components = client
        .request(
            "components",
            serde_json::Value::Null,
            Duration::from_secs(2),
        )
        .await
        .unwrap();
    assert!(matches!(
        components.payload,
        PulsePayload::Response { ok: true, .. }
    ));
}

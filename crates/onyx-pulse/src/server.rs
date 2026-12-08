use crate::{
    frame::{read_frame, write_frame},
    protocol::{PulseFrame, PulsePayload},
};
use onyx_core::event::EventBus;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tokio::{
    net::{UnixListener, UnixStream},
    sync::broadcast,
};

pub struct PulseServer {
    listener: UnixListener,
    path: PathBuf,
    socket_identity: (u64, u64),
    events: EventBus,
}
impl PulseServer {
    /// Binds a per-user control socket. Existing paths are left untouched for safety.
    pub async fn bind(path: impl AsRef<Path>, events: EventBus) -> std::io::Result<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        if tokio::fs::symlink_metadata(&path).await.is_ok() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AddrInUse,
                format!("socket path already exists: {}", path.display()),
            ));
        }
        let listener = UnixListener::bind(&path).map_err(|error| {
            std::io::Error::new(
                error.kind(),
                format!("could not bind Pulse socket {}: {error}", path.display()),
            )
        })?;
        let metadata = tokio::fs::symlink_metadata(&path).await?;
        #[cfg(unix)]
        use std::os::unix::fs::FileTypeExt;
        if !metadata.file_type().is_socket() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Pulse path stopped referring to the bound socket",
            ));
        }
        #[cfg(unix)]
        let socket_identity = {
            use std::os::unix::fs::MetadataExt;
            (metadata.dev(), metadata.ino())
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Err(error) =
                tokio::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).await
            {
                if !has_private_ancestor(&path) {
                    remove_bound_socket(&path, socket_identity);
                    return Err(error);
                }
                tracing::warn!(socket=%path.display(), error=%error, "socket mode could not be changed; access is confined by a private parent directory");
            }
        }
        Ok(Self {
            listener,
            path,
            socket_identity,
            events,
        })
    }
    pub fn socket_path(&self) -> &Path {
        &self.path
    }
    pub async fn run(
        self,
        mut shutdown: tokio::sync::watch::Receiver<bool>,
    ) -> std::io::Result<()> {
        loop {
            tokio::select! { biased; changed=shutdown.changed()=>{if changed.is_err()||*shutdown.borrow(){break;}}, accepted=self.listener.accept()=>{let (stream,_)=accepted?; let events=self.events.clone(); tokio::spawn(async move{if let Err(e)=serve_client(stream,events).await{tracing::debug!(error=%e,"Pulse client disconnected");}});} }
        }
        remove_bound_socket(&self.path, self.socket_identity);
        Ok(())
    }
}

fn remove_bound_socket(path: &Path, identity: (u64, u64)) {
    use std::os::unix::fs::{FileTypeExt, MetadataExt};
    if let Ok(metadata) = std::fs::symlink_metadata(path)
        && metadata.file_type().is_socket()
        && (metadata.dev(), metadata.ino()) == identity
    {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(target_os = "linux")]
fn has_private_ancestor(path: &Path) -> bool {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let uid = match std::fs::metadata("/proc/self") {
        Ok(metadata) => metadata.uid(),
        Err(_) => return false,
    };
    path.ancestors().skip(1).any(|ancestor| {
        std::fs::metadata(ancestor).is_ok_and(|metadata| {
            metadata.uid() == uid && metadata.permissions().mode() & 0o077 == 0
        })
    })
}

async fn serve_client(stream: UnixStream, events: EventBus) -> std::io::Result<()> {
    let peer = stream.peer_cred()?;
    // Restrictive mode plus kernel credentials identify the local peer. The socket owner check
    // is performed against the current process uid via /proc/self rather than trusting payload data.
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::MetadataExt;
        let owner = std::fs::metadata("/proc/self")
            .map_err(std::io::Error::other)?
            .uid();
        if peer.uid() != owner {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "Pulse accepts same-user peers only",
            ));
        }
    }
    let (mut reader, writer) = stream.into_split();
    let writer = Arc::new(tokio::sync::Mutex::new(writer));
    let kinds = Arc::new(Mutex::new(BTreeSet::<String>::new()));
    let (stop_tx, mut stop_rx) = tokio::sync::watch::channel(false);
    let mut event_rx = events.subscribe();
    let event_writer = writer.clone();
    let event_kinds = kinds.clone();
    let forward = tokio::spawn(async move {
        loop {
            tokio::select! { changed=stop_rx.changed()=>{if changed.is_err()||*stop_rx.borrow(){break;}}, result=event_rx.recv()=>{match result {Ok(event)=>{if event_kinds.lock().unwrap_or_else(|e|e.into_inner()).contains(event.event.kind()){let frame=PulseFrame::new("onyx-core",PulsePayload::Event{event},None);if write_frame(&mut *event_writer.lock().await,&frame).await.is_err(){break;}}},Err(broadcast::error::RecvError::Lagged(n))=>tracing::warn!(dropped=n,"Pulse subscriber fell behind"),Err(broadcast::error::RecvError::Closed)=>break}} }
        }
    });
    let result = async {
        while let Some(frame) = read_frame(&mut reader).await? {
            if let Err(error) = frame.validate() {
                let reply = PulseFrame::new(
                    "onyx-pulse",
                    PulsePayload::Response {
                        ok: false,
                        data: serde_json::Value::Null,
                        error: Some(error),
                    },
                    Some(frame.id),
                );
                write_frame(&mut *writer.lock().await, &reply).await?;
                continue;
            }
            match frame.payload {
                PulsePayload::Request { method, data } => {
                    let response = match method.as_str() {
                        "ping" => PulsePayload::Response {
                            ok: true,
                            data: serde_json::json!({"pong":true}),
                            error: None,
                        },
                        _ => PulsePayload::Response {
                            ok: false,
                            data: serde_json::Value::Null,
                            error: Some(format!("unknown method: {method}")),
                        },
                    };
                    let reply = PulseFrame::new("onyx-pulse", response, Some(frame.id));
                    write_frame(&mut *writer.lock().await, &reply).await?;
                    let _ = data;
                }
                PulsePayload::Subscribe { event_kinds } => {
                    *kinds.lock().unwrap_or_else(|e| e.into_inner()) =
                        event_kinds.into_iter().collect();
                    let ack = PulseFrame::new(
                        "onyx-pulse",
                        PulsePayload::Ack {
                            message: "subscription updated".into(),
                        },
                        Some(frame.id),
                    );
                    write_frame(&mut *writer.lock().await, &ack).await?;
                }
                PulsePayload::Publish { mut event } => {
                    event.source = format!("uid:{}", peer.uid());
                    let _ = events.publish(event);
                    let ack = PulseFrame::new(
                        "onyx-pulse",
                        PulsePayload::Ack {
                            message: "published".into(),
                        },
                        Some(frame.id),
                    );
                    write_frame(&mut *writer.lock().await, &ack).await?;
                }
                _ => {
                    let reply = PulseFrame::new(
                        "onyx-pulse",
                        PulsePayload::Response {
                            ok: false,
                            data: serde_json::Value::Null,
                            error: Some("client sent a server-only message type".into()),
                        },
                        Some(frame.id),
                    );
                    write_frame(&mut *writer.lock().await, &reply).await?;
                }
            }
        }
        Ok::<(), std::io::Error>(())
    }
    .await;
    let _ = stop_tx.send(true);
    forward.abort();
    result
}

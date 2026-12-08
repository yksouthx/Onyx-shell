use onyx_core::{
    component::{ComponentDefinition, ComponentRegistry},
    config::{ConfigStore, config_dir},
    event::{EventBus, OnyxEvent},
    logging::init_logging,
};
use onyx_fast_exec::{
    FastExecute, WorkspaceManifest,
    process::{ProcessController, ProcessSpec},
};
use onyx_pulse::PulseServer;
use serde::Deserialize;
use std::{collections::BTreeMap, path::PathBuf, sync::Arc, time::Duration};
use tokio::sync::watch;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ComponentFile {
    #[serde(default)]
    component: Vec<ManagedComponent>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ManagedComponent {
    #[serde(flatten)]
    definition: ComponentDefinition,
    executable: PathBuf,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    environment: BTreeMap<String, String>,
    working_directory: Option<PathBuf>,
    #[serde(default = "default_start_timeout")]
    startup_timeout_ms: u64,
}
fn default_start_timeout() -> u64 {
    10_000
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = ConfigStore::load_user()?;
    init_logging(&config.active().core.log_level).map_err(std::io::Error::other)?;
    let root = config_dir();
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .ok_or("XDG_RUNTIME_DIR must be set for the ONYX user service")?;
    let socket = runtime.join("onyx/pulse.sock");
    let mut registry = ComponentRegistry::default();
    let mut process_specs = Vec::new();
    let components_file = root.join("components.toml");
    if components_file.exists() {
        let raw = std::fs::read_to_string(&components_file)?;
        let parsed: ComponentFile = toml::from_str(&raw)?;
        for c in parsed.component {
            if !c.executable.is_absolute() {
                return Err(format!(
                    "component '{}' executable must be an absolute path",
                    c.definition.id
                )
                .into());
            }
            let id = c.definition.id.clone();
            registry.register(c.definition)?;
            let mut spec = ProcessSpec::new(id, c.executable);
            spec.args = c.args.into_iter().map(Into::into).collect();
            spec.environment = c
                .environment
                .into_iter()
                .map(|(k, v)| (k.into(), v.into()))
                .collect();
            spec.working_directory = c.working_directory;
            spec.startup_timeout = Duration::from_millis(c.startup_timeout_ms);
            process_specs.push(spec);
        }
    }
    registry.validate_dependencies()?;
    let events = EventBus::new(1024);
    let registered = registry.iter().count();
    let mut engine = FastExecute::new(registry, events.clone());
    for spec in process_specs {
        let id = spec.component_id.clone();
        engine.register_controller(id, Arc::new(ProcessController::new(spec)));
    }
    let mut event_rx = events.subscribe();
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let mut engine_shutdown_rx = shutdown_rx.clone();
    let workspaces = root.join("workspaces");
    let engine_task = tokio::spawn(async move {
        loop {
            tokio::select! {
                biased;
                changed = engine_shutdown_rx.changed() => {
                    if changed.is_err() || *engine_shutdown_rx.borrow() {
                        break;
                    }
                }
                received = event_rx.recv() => match received {
                    Ok(envelope) => match envelope.event {
                        OnyxEvent::WorkspaceChanged { current, .. } => {
                            let path = workspaces.join(format!("{current}.toml"));
                            match WorkspaceManifest::from_path(&path) {
                                Ok(manifest) => {
                                    if let Err(e) = engine.execute_workspace(&manifest).await {
                                        tracing::error!(workspace=current,error=%e,"workspace execution rejected");
                                    }
                                }
                                Err(e) => {
                                    tracing::error!(workspace=current,error=%e,"cannot load workspace manifest")
                                }
                            }
                        }
                        OnyxEvent::RetryRequested { component_id } => {
                            if let Err(e) = engine.retry_component(&component_id, 10_000).await {
                                tracing::error!(component=%component_id,error=%e,"component retry rejected")
                            }
                        }
                        _ => {}
                    },
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                        tracing::warn!(dropped = n, "core event consumer lagged")
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        }
        let failures = engine.shutdown_all(Duration::from_secs(3)).await;
        for (component, error) in failures {
            tracing::error!(%component, %error, "component did not shut down cleanly");
        }
    });
    let server = PulseServer::bind(&socket, events.clone()).await?;
    let mut server_task = tokio::spawn(server.run(shutdown_rx));
    tracing::info!(socket=%socket.display(),registered,"ONYX Core and Pulse started");
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let server_result = tokio::select! {
        result = &mut server_task => Some(result),
        signal = tokio::signal::ctrl_c() => {
            if let Err(error) = signal {
                tracing::error!(%error, "failed to wait for Ctrl-C");
            }
            None
        }
        _ = terminate.recv() => None,
    };
    tracing::info!("shutting down ONYX Core and Pulse");
    let _ = shutdown_tx.send(true);
    let server_result = match server_result {
        Some(Ok(result)) => result,
        Some(Err(error)) => Err(std::io::Error::other(error)),
        None => match server_task.await {
            Ok(result) => result,
            Err(error) => Err(std::io::Error::other(error)),
        },
    };
    let engine_result = engine_task.await;
    server_result?;
    engine_result?;
    tracing::info!("ONYX Core and Pulse stopped cleanly");
    Ok(())
}

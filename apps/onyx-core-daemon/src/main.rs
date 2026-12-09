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
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, RwLock},
    time::Duration,
};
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
    let config = Arc::new(RwLock::new(ConfigStore::load_user()?));
    {
        let config = config.read().unwrap_or_else(|error| error.into_inner());
        init_logging(&config.active().core.log_level).map_err(std::io::Error::other)?;
    }
    let root = config_dir();
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .ok_or("XDG_RUNTIME_DIR must be set for the ONYX user service")?;
    let socket = runtime.join("onyx/pulse.sock");
    let mut registry = ComponentRegistry::default();
    let mut process_specs = Vec::new();
    let components_file = if root.join("components.onyx").exists() {
        root.join("components.onyx")
    } else {
        root.join("components.toml")
    };
    if components_file.exists() {
        let raw = std::fs::read_to_string(&components_file)?;
        let mut components = Vec::new();
        if components_file
            .extension()
            .is_some_and(|extension| extension == "onyx")
        {
            let document =
                onyx_language::parse_config(&raw, &components_file.display().to_string())?;
            onyx_language::validate_config(&document, &components_file.display().to_string())?;
            for block in document
                .declarations
                .iter()
                .filter(|block| block.kind == "component")
            {
                let string = |key: &str| {
                    block.properties.get(key).and_then(|value| match value {
                        onyx_language::ConfigValue::String(value) => Some(value.clone()),
                        _ => None,
                    })
                };
                let executable =
                    string("executable").ok_or("component executable must be a string")?;
                let executable = PathBuf::from(executable);
                if !executable.is_absolute() {
                    return Err(format!(
                        "component '{}' executable must be an absolute path",
                        block.name
                    )
                    .into());
                }
                let name = string("name").unwrap_or_else(|| block.name.clone());
                let version = string("version").unwrap_or_else(|| "0.1.0".into());
                let component_type = match string("component_type").as_deref().unwrap_or("service")
                {
                    "shell" => onyx_core::component::ComponentType::Shell,
                    "service" => onyx_core::component::ComponentType::Service,
                    "utility" => onyx_core::component::ComponentType::Utility,
                    "other" => onyx_core::component::ComponentType::Other,
                    value => {
                        return Err(format!(
                            "component '{}' has unsupported type '{}'",
                            block.name, value
                        )
                        .into());
                    }
                };
                let dependencies = match block.properties.get("dependencies") {
                    Some(onyx_language::ConfigValue::Array(values)) => values
                        .iter()
                        .filter_map(|value| match value {
                            onyx_language::ConfigValue::String(value) => Some(value.clone()),
                            _ => None,
                        })
                        .collect(),
                    None => Vec::new(),
                    _ => {
                        return Err(format!(
                            "component '{}' dependencies must be an array",
                            block.name
                        )
                        .into());
                    }
                };
                let args = match block.properties.get("args") {
                    Some(onyx_language::ConfigValue::Array(values)) => values
                        .iter()
                        .filter_map(|value| match value {
                            onyx_language::ConfigValue::String(value) => Some(value.clone()),
                            _ => None,
                        })
                        .collect(),
                    None => Vec::new(),
                    _ => {
                        return Err(
                            format!("component '{}' args must be an array", block.name).into()
                        );
                    }
                };
                let environment = match block.properties.get("environment") {
                    Some(onyx_language::ConfigValue::Object(values)) => values
                        .iter()
                        .filter_map(|(key, value)| match value {
                            onyx_language::ConfigValue::String(value) => {
                                Some((key.clone(), value.clone()))
                            }
                            _ => None,
                        })
                        .collect(),
                    None => BTreeMap::new(),
                    _ => {
                        return Err(format!(
                            "component '{}' environment must be an object",
                            block.name
                        )
                        .into());
                    }
                };
                let startup_timeout_ms = match block.properties.get("startup_timeout_ms") {
                    Some(onyx_language::ConfigValue::Number(value)) if value.fract() == 0.0 => {
                        *value as u64
                    }
                    None => 10_000,
                    _ => {
                        return Err(format!(
                            "component '{}' startup_timeout_ms must be an integer",
                            block.name
                        )
                        .into());
                    }
                };
                components.push(ManagedComponent {
                    definition: ComponentDefinition {
                        id: block.name.clone(),
                        name,
                        version,
                        component_type,
                        config_location: None,
                        dependencies,
                        priority: 0,
                        restart: Default::default(),
                    },
                    executable,
                    args,
                    environment,
                    working_directory: None,
                    startup_timeout_ms,
                });
            }
        } else {
            components = toml::from_str::<ComponentFile>(&raw)?.component;
        }
        for c in components {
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
    let reload_config = config.clone();
    let reload_root = root.clone();
    for spec in process_specs {
        let id = spec.component_id.clone();
        engine.register_controller(id, Arc::new(ProcessController::new(spec)));
    }
    let mut event_rx = events.subscribe();
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let mut engine_shutdown_rx = shutdown_rx.clone();
    let workspaces = root.join("workspaces");
    let mut health_tick = tokio::time::interval(Duration::from_secs(30));
    let diagnostics_path = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))
        .unwrap_or_else(|| root.join("state"))
        .join("onyx/runtime-diagnostics.json");
    let engine_task = tokio::spawn(async move {
        loop {
            tokio::select! {
                biased;
                changed = engine_shutdown_rx.changed() => {
                    if changed.is_err() || *engine_shutdown_rx.borrow() {
                        break;
                    }
                }
                _ = health_tick.tick() => {
                    let failures = engine.health_check_all(Duration::from_secs(2)).await;
                    if !failures.is_empty() {
                        tracing::warn!(components = failures.len(), "periodic component health check reported failures");
                    }
                    if let Err(error) = engine.persist_diagnostics(&diagnostics_path) {
                        tracing::error!(error=%error,path=%diagnostics_path.display(),"could not persist runtime diagnostics");
                    }
                }
                received = event_rx.recv() => match received {
                    Ok(envelope) => match envelope.event {
                        OnyxEvent::WorkspaceChanged { current, .. } => {
                            let native = workspaces.join(format!("{current}.onyx"));
                            let path = if native.is_file() {
                                native
                            } else {
                                workspaces.join(format!("{current}.toml"))
                            };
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
                        OnyxEvent::RuntimeStateRequested => {
                            engine.publish_runtime_snapshot();
                        }
                        OnyxEvent::ReloadConfigRequested => {
                            let mut store =
                                reload_config.write().unwrap_or_else(|error| error.into_inner());
                            match store.reload_dir(&reload_root) {
                                Ok(changed) => {
                                    tracing::info!(changed, "Core configuration reload requested");
                                    engine.publish_runtime_snapshot();
                                }
                                Err(error) => tracing::error!(%error, "Core configuration reload rejected"),
                            }
                        }
                        _ => {}
                    },
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                        tracing::warn!(dropped = n, "core event consumer lagged");
                        engine.publish_runtime_snapshot();
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        }
        if let Err(error) = engine.persist_diagnostics(&diagnostics_path) {
            tracing::error!(error=%error,path=%diagnostics_path.display(),"could not persist runtime diagnostics");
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
    let mut hangup = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::hangup())?;
    let mut server_result = None;
    loop {
        tokio::select! {
            result = &mut server_task => {
                server_result = Some(result);
                break;
            }
            signal = tokio::signal::ctrl_c() => {
                if let Err(error) = signal {
                    tracing::error!(%error, "failed to wait for Ctrl-C");
                }
                break;
            }
            _ = terminate.recv() => break,
            _ = hangup.recv() => {
                let request = onyx_core::event::EventEnvelope::new(
                    "onyx-core-daemon",
                    onyx_core::event::OnyxEvent::ReloadConfigRequested,
                    None,
                );
                if let Err(error) = events.publish(request) {
                    tracing::error!(%error, "could not queue Core configuration reload");
                }
            }
        }
    }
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

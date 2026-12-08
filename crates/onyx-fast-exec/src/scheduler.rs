use crate::WorkspaceManifest;
use async_trait::async_trait;
use onyx_core::{
    ErrorCode, OnyxError, Result,
    component::ComponentRegistry,
    event::{ComponentRuntimeState, EventBus, EventEnvelope, OnyxEvent},
    lifecycle::ComponentState,
};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::task::JoinSet;

#[derive(Debug, Clone, thiserror::Error)]
#[error("{message}")]
pub struct ComponentError {
    pub code: ErrorCode,
    pub message: String,
}
impl ComponentError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

/// `start` must return only after the component has explicitly reported readiness.
#[async_trait]
pub trait ComponentController: Send + Sync {
    async fn start(&self) -> std::result::Result<(), ComponentError>;
    async fn suspend(&self) -> std::result::Result<(), ComponentError>;
    async fn resume(&self) -> std::result::Result<(), ComponentError>;
    async fn stop(&self) -> std::result::Result<(), ComponentError>;
    async fn health_check(&self) -> std::result::Result<bool, ComponentError>;
}

#[derive(Debug, Clone, Default)]
pub struct TransitionReport {
    pub workspace_id: u32,
    pub elapsed: Duration,
    pub ready: Vec<String>,
    pub failed: BTreeMap<String, ComponentError>,
    pub suspended: Vec<String>,
    pub transition_estimate: Duration,
    pub initialization_ms: BTreeMap<String, u64>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct FailureRecord {
    pub timestamp_unix_ms: u128,
    pub error_code: u32,
    pub message: String,
}

async fn invoke_controller(
    controller: &dyn ComponentController,
    resume: bool,
    timeout: Duration,
    automatic: bool,
    max_retries: u32,
    delay: Duration,
) -> (
    std::result::Result<(), ComponentError>,
    Duration,
    Vec<ComponentError>,
) {
    let started = Instant::now();
    let attempts = if automatic {
        max_retries.saturating_add(1)
    } else {
        1
    };
    let mut failures = Vec::new();
    for attempt in 0..attempts {
        let result = if resume {
            tokio::time::timeout(timeout, controller.resume()).await
        } else {
            tokio::time::timeout(timeout, controller.start()).await
        }
        .unwrap_or_else(|_| {
            Err(ComponentError::new(
                ErrorCode::InitializationTimeout,
                if resume {
                    "component resume timed out"
                } else {
                    "component start timed out"
                },
            ))
        });
        match result {
            Ok(()) => return (Ok(()), started.elapsed(), failures),
            Err(error) => {
                tracing::warn!(attempt = attempt + 1, error = %error, "component operation failed; checking retry policy");
                failures.push(error);
                if attempt + 1 < attempts && !delay.is_zero() {
                    tokio::time::sleep(delay).await;
                }
            }
        }
    }
    let error = failures
        .last()
        .cloned()
        .expect("at least one execution attempt");
    (Err(error), started.elapsed(), failures)
}

pub struct FastExecute {
    pub registry: ComponentRegistry,
    controllers: BTreeMap<String, Arc<dyn ComponentController>>,
    events: EventBus,
    manual_retries: Mutex<BTreeMap<String, u32>>,
    failures: Mutex<BTreeMap<String, VecDeque<FailureRecord>>>,
    failure_streak: Mutex<BTreeMap<String, u32>>,
}
#[cfg(unix)]
fn write_private_diagnostics(path: &std::path::Path, payload: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(payload)?;
    file.sync_all()
}
#[cfg(not(unix))]
fn write_private_diagnostics(path: &std::path::Path, payload: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    file.write_all(payload)?;
    file.sync_all()
}
impl FastExecute {
    pub fn new(registry: ComponentRegistry, events: EventBus) -> Self {
        Self {
            registry,
            controllers: BTreeMap::new(),
            events,
            manual_retries: Mutex::new(BTreeMap::new()),
            failures: Mutex::new(BTreeMap::new()),
            failure_streak: Mutex::new(BTreeMap::new()),
        }
    }
    pub fn register_controller(
        &mut self,
        id: impl Into<String>,
        controller: Arc<dyn ComponentController>,
    ) {
        self.controllers.insert(id.into(), controller);
    }
    pub fn runtime_snapshot(&self) -> OnyxEvent {
        OnyxEvent::RuntimeStateSnapshot {
            components: self
                .registry
                .iter()
                .map(|component| ComponentRuntimeState {
                    id: component.definition.id.clone(),
                    state: component.state,
                })
                .collect(),
        }
    }
    pub fn publish_runtime_snapshot(&self) {
        self.emit(self.runtime_snapshot());
    }

    pub async fn execute_workspace(
        &mut self,
        manifest: &WorkspaceManifest,
    ) -> Result<TransitionReport> {
        let started = Instant::now();
        let required = manifest.required_components(&self.registry)?;
        let required_set: BTreeSet<_> = required.iter().cloned().collect();
        let mut report = TransitionReport {
            workspace_id: manifest.workspace.id,
            ..Default::default()
        };
        // Suspend obsolete components first; a failed suspension is isolated and reported.
        let obsolete: Vec<_> = self
            .registry
            .iter()
            .filter(|c| {
                !required_set.contains(&c.definition.id)
                    && matches!(c.state, ComponentState::Active | ComponentState::Suspended)
            })
            .map(|c| c.definition.id.clone())
            .collect();
        for id in obsolete {
            if self
                .registry
                .get(&id)
                .is_some_and(|c| c.state == ComponentState::Active)
            {
                let Some(controller) = self.controllers.get(&id).cloned() else {
                    report.failed.insert(
                        id.clone(),
                        ComponentError::new(
                            ErrorCode::ComponentNotFound,
                            "no controller registered",
                        ),
                    );
                    continue;
                };
                match controller.suspend().await {
                    Ok(()) => {
                        self.registry.set_state(&id, ComponentState::Suspended)?;
                        report.suspended.push(id.clone());
                        self.emit(OnyxEvent::ComponentSuspended { component_id: id });
                    }
                    Err(e) => {
                        self.fail_state(&id);
                        self.record_failure(&id, &e);
                        report.failed.insert(id, e);
                    }
                }
            }
        }

        let mut pending = BTreeSet::new();
        for id in required {
            let component = self
                .registry
                .get(&id)
                .ok_or_else(|| OnyxError::ComponentNotFound(id.clone()))?;
            if component.state == ComponentState::Active {
                continue;
            }
            let retry_limit = component.definition.restart.max_retries.saturating_add(1);
            let streak = self
                .failure_streak
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(&id)
                .copied()
                .unwrap_or(0);
            if component.state == ComponentState::Failed && streak >= retry_limit {
                let error = ComponentError::new(
                    ErrorCode::ExecutionFailure,
                    "restart circuit is open; use an individual manual retry",
                );
                report.failed.insert(id.clone(), error.clone());
                self.emit(OnyxEvent::ComponentFailed {
                    component_id: id,
                    error_code: error.code as u32,
                });
                continue;
            }
            pending.insert(id);
        }
        let mut succeeded: BTreeSet<String> = required_set
            .iter()
            .filter(|id| {
                self.registry
                    .get(id)
                    .is_some_and(|c| c.state == ComponentState::Active)
            })
            .cloned()
            .collect();
        while !pending.is_empty() {
            let mut ready = Vec::new();
            let mut blocked = Vec::new();
            for id in &pending {
                let c = self
                    .registry
                    .get(id)
                    .ok_or_else(|| OnyxError::ComponentNotFound(id.clone()))?;
                let deps = &c.definition.dependencies;
                if deps.iter().any(|d| report.failed.contains_key(d)) {
                    blocked.push(id.clone());
                } else if deps.iter().all(|d| succeeded.contains(d)) {
                    ready.push(id.clone());
                }
            }
            for id in blocked {
                pending.remove(&id);
                let err = ComponentError::new(
                    ErrorCode::MissingDependency,
                    "a required dependency failed",
                );
                self.fail_state(&id);
                report.failed.insert(id.clone(), err);
                self.emit(OnyxEvent::ComponentFailed {
                    component_id: id,
                    error_code: ErrorCode::MissingDependency as u32,
                });
            }
            if ready.is_empty() {
                if pending.is_empty() {
                    break;
                }
                let id = pending.pop_first().expect("pending not empty");
                let err = ComponentError::new(
                    ErrorCode::MissingDependency,
                    "dependency graph could not make progress",
                );
                self.fail_state(&id);
                report.failed.insert(id.clone(), err);
                self.emit(OnyxEvent::ComponentFailed {
                    component_id: id,
                    error_code: ErrorCode::MissingDependency as u32,
                });
                continue;
            }
            ready.sort_by_key(|id| {
                std::cmp::Reverse(
                    self.registry
                        .get(id)
                        .map(|c| c.definition.priority)
                        .unwrap_or_default(),
                )
            });
            if manifest.execution.strategy == "sequential" {
                for id in ready {
                    self.emit(OnyxEvent::ComponentStartRequested {
                        component_id: id.clone(),
                    });
                    self.run_one(&id, manifest.execution.start_timeout_ms, &mut report)
                        .await;
                    pending.remove(&id);
                    if report.failed.contains_key(&id) {
                    } else {
                        succeeded.insert(id);
                    }
                }
            } else {
                for batch in ready.chunks(manifest.execution.max_concurrent_starts) {
                    let mut jobs = JoinSet::new();
                    for id in batch {
                        let id = id.clone();
                        let controller = self.controllers.get(&id).cloned();
                        let state = self.registry.get(&id).map(|c| c.state);
                        let restart = self.registry.get(&id).map(|c| c.definition.restart.clone());
                        if let Some(c) = self.registry.get(&id) {
                            let target = if c.state == ComponentState::Suspended {
                                ComponentState::Resuming
                            } else {
                                ComponentState::Starting
                            };
                            if let Err(e) = self.registry.set_state(&id, target) {
                                report.failed.insert(
                                    id.clone(),
                                    ComponentError::new(ErrorCode::ExecutionFailure, e.to_string()),
                                );
                                continue;
                            }
                        }
                        let timeout = manifest.execution.start_timeout_ms;
                        self.emit(OnyxEvent::ComponentStartRequested {
                            component_id: id.clone(),
                        });
                        jobs.spawn(async move {
                            let Some(controller) = controller else {
                                let error = ComponentError::new(
                                    ErrorCode::ComponentNotFound,
                                    "no controller registered",
                                );
                                return (id, Err(error.clone()), state, 0, vec![error]);
                            };
                            let restart = restart.unwrap_or_default();
                            let (result, elapsed, failures) = invoke_controller(
                                controller.as_ref(),
                                state == Some(ComponentState::Suspended),
                                Duration::from_millis(timeout),
                                restart.automatic,
                                restart.max_retries,
                                Duration::from_millis(restart.delay_ms),
                            )
                            .await;
                            (
                                id,
                                result,
                                state,
                                elapsed.as_millis().min(u64::MAX as u128) as u64,
                                failures,
                            )
                        });
                    }
                    while let Some(joined) = jobs.join_next().await {
                        let (id, result, _, elapsed_ms, failures) = joined.map_err(|e| {
                            OnyxError::InvalidConfiguration(format!("scheduler task failed: {e}"))
                        })?;
                        for failure in &failures {
                            self.record_failure(&id, failure);
                        }
                        pending.remove(&id);
                        match result {
                            Ok(()) => {
                                self.registry.set_state(&id, ComponentState::Active)?;
                                self.clear_failure_streak(&id);
                                succeeded.insert(id.clone());
                                report.ready.push(id.clone());
                                report.initialization_ms.insert(id.clone(), elapsed_ms);
                                self.emit(OnyxEvent::ComponentStarted {
                                    component_id: id.clone(),
                                });
                                self.emit(OnyxEvent::ComponentReady { component_id: id });
                            }
                            Err(e) => {
                                self.fail_state(&id);
                                self.emit(OnyxEvent::ComponentFailed {
                                    component_id: id.clone(),
                                    error_code: e.code as u32,
                                });
                                report.failed.insert(id, e);
                            }
                        }
                    }
                }
            }
        }
        report.elapsed = started.elapsed();
        report.transition_estimate = report
            .initialization_ms
            .values()
            .map(|elapsed_ms| Duration::from_millis(*elapsed_ms))
            .max()
            .unwrap_or_default()
            .saturating_add(Duration::from_millis(manifest.execution.safety_margin_ms))
            .min(Duration::from_millis(manifest.execution.maximum_wait_ms));
        self.emit(OnyxEvent::WorkspaceReady {
            workspace_id: manifest.workspace.id,
            elapsed_ms: report.elapsed.as_millis().min(u64::MAX as u128) as u64,
            failed: report.failed.keys().cloned().collect(),
        });
        self.emit(self.runtime_snapshot());
        tracing::info!(
            workspace = manifest.workspace.id,
            ready = report.ready.len(),
            failed = report.failed.len(),
            elapsed_ms = report.elapsed.as_millis(),
            "workspace transition evaluated"
        );
        Ok(report)
    }

    async fn run_one(&mut self, id: &str, timeout_ms: u64, report: &mut TransitionReport) {
        let state = self.registry.get(id).map(|c| c.state);
        let target = if state == Some(ComponentState::Suspended) {
            ComponentState::Resuming
        } else {
            ComponentState::Starting
        };
        if let Err(e) = self.registry.set_state(id, target) {
            report.failed.insert(
                id.into(),
                ComponentError::new(ErrorCode::ExecutionFailure, e.to_string()),
            );
            return;
        }
        self.emit(OnyxEvent::ComponentStartRequested {
            component_id: id.into(),
        });
        let Some(controller) = self.controllers.get(id).cloned() else {
            let e = ComponentError::new(ErrorCode::ComponentNotFound, "no controller registered");
            self.fail_state(id);
            self.record_failure(id, &e);
            self.emit(OnyxEvent::ComponentFailed {
                component_id: id.into(),
                error_code: e.code as u32,
            });
            report.failed.insert(id.into(), e);
            return;
        };
        let restart = self
            .registry
            .get(id)
            .map(|c| c.definition.restart.clone())
            .unwrap_or_default();
        let (result, elapsed, failures) = invoke_controller(
            controller.as_ref(),
            target == ComponentState::Resuming,
            Duration::from_millis(timeout_ms),
            restart.automatic,
            restart.max_retries,
            Duration::from_millis(restart.delay_ms),
        )
        .await;
        for failure in &failures {
            self.record_failure(id, failure);
        }
        match result {
            Ok(()) => {
                let _ = self.registry.set_state(id, ComponentState::Active);
                self.clear_failure_streak(id);
                report.ready.push(id.into());
                report
                    .initialization_ms
                    .insert(id.into(), elapsed.as_millis().min(u64::MAX as u128) as u64);
                self.emit(OnyxEvent::ComponentStarted {
                    component_id: id.into(),
                });
                self.emit(OnyxEvent::ComponentReady {
                    component_id: id.into(),
                });
            }
            Err(e) => {
                self.fail_state(id);
                self.emit(OnyxEvent::ComponentFailed {
                    component_id: id.into(),
                    error_code: e.code as u32,
                });
                report.failed.insert(id.into(), e);
            }
        }
    }

    pub async fn health_check_all(
        &mut self,
        timeout: Duration,
    ) -> BTreeMap<String, Result<bool, ComponentError>> {
        let ids: Vec<_> = self
            .registry
            .iter()
            .filter(|component| {
                matches!(
                    component.state,
                    ComponentState::Active | ComponentState::Suspended
                )
            })
            .map(|component| component.definition.id.clone())
            .collect();
        let mut results = BTreeMap::new();
        for id in ids {
            let Some(controller) = self.controllers.get(&id).cloned() else {
                let error =
                    ComponentError::new(ErrorCode::ComponentNotFound, "no controller registered");
                results.insert(id.clone(), Err(error.clone()));
                self.fail_state(&id);
                self.record_failure(&id, &error);
                self.emit(OnyxEvent::ComponentFailed {
                    component_id: id,
                    error_code: error.code as u32,
                });
                continue;
            };
            let result = tokio::time::timeout(timeout, controller.health_check())
                .await
                .unwrap_or_else(|_| {
                    Err(ComponentError::new(
                        ErrorCode::CommunicationFailure,
                        "component health check timed out",
                    ))
                });
            match result {
                Ok(true) => {
                    results.insert(id, Ok(true));
                }
                Ok(false) => {
                    let error = ComponentError::new(
                        ErrorCode::ComponentCrashed,
                        "component health check returned unhealthy",
                    );
                    results.insert(id.clone(), Err(error.clone()));
                    self.fail_state(&id);
                    self.record_failure(&id, &error);
                    self.emit(OnyxEvent::ComponentFailed {
                        component_id: id,
                        error_code: error.code as u32,
                    });
                }
                Err(error) => {
                    results.insert(id.clone(), Err(error.clone()));
                    self.fail_state(&id);
                    self.record_failure(&id, &error);
                    self.emit(OnyxEvent::ComponentFailed {
                        component_id: id,
                        error_code: error.code as u32,
                    });
                }
            }
        }
        results
    }

    pub async fn retry_component(&mut self, id: &str, timeout_ms: u64) -> Result<()> {
        let state = self
            .registry
            .get(id)
            .ok_or_else(|| OnyxError::ComponentNotFound(id.into()))?
            .state;
        if state != ComponentState::Failed {
            return Err(OnyxError::InvalidConfiguration(format!(
                "component '{id}' is not failed"
            )));
        }
        let restart = self.registry.get(id).unwrap().definition.restart.clone();
        let ctrl = self
            .controllers
            .get(id)
            .cloned()
            .ok_or_else(|| OnyxError::ComponentNotFound(id.into()))?;
        let deps = self
            .registry
            .get(id)
            .unwrap()
            .definition
            .dependencies
            .clone();
        for dep in deps {
            if !self
                .registry
                .get(&dep)
                .is_some_and(|c| c.state == ComponentState::Active)
            {
                return Err(OnyxError::MissingDependency {
                    component: id.into(),
                    dependency: dep,
                });
            }
        }
        let current_attempts = self
            .manual_retries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(id)
            .copied()
            .unwrap_or(0);
        if current_attempts >= restart.max_retries.max(1) {
            return Err(OnyxError::InvalidConfiguration(format!(
                "manual retry limit reached for '{id}'"
            )));
        }
        *self
            .manual_retries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(id.into())
            .or_default() += 1;
        self.registry.set_state(id, ComponentState::Starting)?;
        let (result, _, failures) = invoke_controller(
            ctrl.as_ref(),
            false,
            Duration::from_millis(timeout_ms),
            restart.automatic,
            restart.max_retries,
            Duration::from_millis(restart.delay_ms),
        )
        .await;
        for failure in &failures {
            self.record_failure(id, failure);
        }
        match result {
            Ok(()) => {
                self.registry.set_state(id, ComponentState::Active)?;
                self.manual_retries
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .remove(id);
                self.clear_failure_streak(id);
                self.emit(OnyxEvent::ComponentReady {
                    component_id: id.into(),
                });
                Ok(())
            }
            Err(e) => {
                self.fail_state(id);
                self.emit(OnyxEvent::ComponentFailed {
                    component_id: id.into(),
                    error_code: e.code as u32,
                });
                Err(OnyxError::InvalidConfiguration(e.to_string()))
            }
        }
    }

    /// Stops managed components in reverse dependency order. A failure is isolated so
    /// remaining components still receive a shutdown attempt.
    pub async fn shutdown_all(
        &mut self,
        stop_timeout: Duration,
    ) -> BTreeMap<String, ComponentError> {
        let order = self.registry.validate_dependencies().unwrap_or_default();
        let mut failures = BTreeMap::new();
        for id in order.into_iter().rev() {
            let Some(state) = self.registry.get(&id).map(|component| component.state) else {
                continue;
            };
            if state == ComponentState::Stopped {
                continue;
            }
            let Some(controller) = self.controllers.get(&id).cloned() else {
                failures.insert(
                    id.clone(),
                    ComponentError::new(ErrorCode::ComponentNotFound, "no controller registered"),
                );
                continue;
            };
            let result = tokio::time::timeout(stop_timeout, controller.stop())
                .await
                .unwrap_or_else(|_| {
                    Err(ComponentError::new(
                        ErrorCode::InitializationTimeout,
                        "component shutdown timed out",
                    ))
                });
            match result {
                Ok(()) => {
                    if matches!(state, ComponentState::Active | ComponentState::Suspended)
                        && let Err(error) = self.registry.set_state(&id, ComponentState::Stopped)
                    {
                        failures.insert(
                            id,
                            ComponentError::new(ErrorCode::ExecutionFailure, error.to_string()),
                        );
                    }
                }
                Err(error) => {
                    self.record_failure(&id, &error);
                    failures.insert(id, error);
                }
            }
        }
        failures
    }

    pub fn retry_count(&self, id: &str) -> u32 {
        *self
            .manual_retries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(id)
            .unwrap_or(&0)
    }
    pub fn failure_history(&self, id: &str) -> Vec<FailureRecord> {
        self.failures
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(id)
            .map(|entries| entries.iter().cloned().collect())
            .unwrap_or_default()
    }
    pub fn persist_diagnostics(&self, path: &std::path::Path) -> std::io::Result<()> {
        let failures = self
            .failures
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .iter()
            .map(|(id, entries)| (id.clone(), entries.iter().cloned().collect::<Vec<_>>()))
            .collect::<std::collections::BTreeMap<_, _>>();
        let payload = serde_json::to_vec_pretty(&failures).map_err(std::io::Error::other)?;
        let parent = path.parent().ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "diagnostics path has no parent",
            )
        })?;
        std::fs::create_dir_all(parent)?;
        let temporary = parent.join(format!(
            ".{}.{}.tmp",
            path.file_name().unwrap_or_default().to_string_lossy(),
            std::process::id()
        ));
        let write_result = write_private_diagnostics(&temporary, &payload)
            .and_then(|()| std::fs::rename(&temporary, path));
        if write_result.is_err() {
            let _ = std::fs::remove_file(&temporary);
        }
        write_result
    }
    fn record_failure(&self, id: &str, error: &ComponentError) {
        let record = FailureRecord {
            timestamp_unix_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis(),
            error_code: error.code as u32,
            message: error.message.clone(),
        };
        let mut history = self.failures.lock().unwrap_or_else(|e| e.into_inner());
        let entries = history.entry(id.into()).or_default();
        entries.push_back(record);
        *self
            .failure_streak
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(id.into())
            .or_default() += 1;
        while entries.len() > 64 {
            entries.pop_front();
        }
    }
    fn clear_failure_streak(&self, id: &str) {
        self.failure_streak
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(id);
        self.manual_retries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(id);
    }
    fn fail_state(&mut self, id: &str) {
        if let Some(c) = self.registry.get(id)
            && matches!(
                c.state,
                ComponentState::Starting
                    | ComponentState::Resuming
                    | ComponentState::Active
                    | ComponentState::Suspended
            )
        {
            let _ = self.registry.set_state(id, ComponentState::Failed);
        }
    }
    fn emit(&self, event: OnyxEvent) {
        let _ = self
            .events
            .publish(EventEnvelope::new("onyx-fast-exec", event, None));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use onyx_core::{
        EventBus,
        component::{ComponentDefinition, ComponentType, RestartPolicy},
    };
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Mock {
        starts: AtomicUsize,
        fail: bool,
    }
    #[async_trait]
    impl ComponentController for Mock {
        async fn start(&self) -> std::result::Result<(), ComponentError> {
            self.starts.fetch_add(1, Ordering::SeqCst);
            if self.fail {
                Err(ComponentError::new(
                    ErrorCode::ExecutionFailure,
                    "injected failure",
                ))
            } else {
                Ok(())
            }
        }
        async fn suspend(&self) -> std::result::Result<(), ComponentError> {
            Ok(())
        }
        async fn resume(&self) -> std::result::Result<(), ComponentError> {
            Ok(())
        }
        async fn stop(&self) -> std::result::Result<(), ComponentError> {
            Ok(())
        }
        async fn health_check(&self) -> std::result::Result<bool, ComponentError> {
            Ok(true)
        }
    }
    fn def(id: &str, deps: Vec<&str>) -> ComponentDefinition {
        ComponentDefinition {
            id: id.into(),
            name: id.into(),
            version: "1".into(),
            component_type: ComponentType::Service,
            config_location: None,
            dependencies: deps.into_iter().map(str::to_owned).collect(),
            priority: 0,
            restart: RestartPolicy::default(),
        }
    }
    fn manifest() -> WorkspaceManifest {
        WorkspaceManifest::parse("[workspace]\nid=1\nname='test'\n[components]\na=true\nb=true\n")
            .unwrap()
    }
    #[tokio::test]
    async fn independent_failures_do_not_block_other_components() {
        let mut r = ComponentRegistry::default();
        r.register(def("a", vec![])).unwrap();
        r.register(def("b", vec![])).unwrap();
        let mut x = FastExecute::new(r, EventBus::new(8));
        let good = Arc::new(Mock {
            starts: AtomicUsize::new(0),
            fail: false,
        });
        let bad = Arc::new(Mock {
            starts: AtomicUsize::new(0),
            fail: true,
        });
        x.register_controller("a", good.clone());
        x.register_controller("b", bad);
        let report = x.execute_workspace(&manifest()).await.unwrap();
        assert_eq!(report.ready, vec!["a"]);
        assert!(report.failed.contains_key("b"));
        assert_eq!(x.registry.get("a").unwrap().state, ComponentState::Active);
        assert_eq!(x.registry.get("b").unwrap().state, ComponentState::Failed);
    }
    #[tokio::test]
    async fn respects_dependencies_and_skips_dependent_after_failure() {
        let mut r = ComponentRegistry::default();
        r.register(def("a", vec![])).unwrap();
        r.register(def("b", vec!["a"])).unwrap();
        let mut x = FastExecute::new(r, EventBus::new(8));
        let fail = Arc::new(Mock {
            starts: AtomicUsize::new(0),
            fail: true,
        });
        let child = Arc::new(Mock {
            starts: AtomicUsize::new(0),
            fail: false,
        });
        x.register_controller("a", fail);
        x.register_controller("b", child.clone());
        let m = WorkspaceManifest::parse("[workspace]\nid=1\nname='x'\n[components]\nb=true\n")
            .unwrap();
        let report = x.execute_workspace(&m).await.unwrap();
        assert!(report.failed.contains_key("a"));
        assert!(report.failed.contains_key("b"));
        assert_eq!(child.starts.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn automatic_retries_are_bounded_and_failures_are_recorded() {
        let mut definition = def("a", vec![]);
        definition.restart = RestartPolicy {
            automatic: true,
            max_retries: 2,
            delay_ms: 0,
        };
        let mut registry = ComponentRegistry::default();
        registry.register(definition).unwrap();
        let mut engine = FastExecute::new(registry, EventBus::new(8));
        let failing = Arc::new(Mock {
            starts: AtomicUsize::new(0),
            fail: true,
        });
        engine.register_controller("a", failing.clone());
        let workspace =
            WorkspaceManifest::parse("[workspace]\nid=1\nname='test'\n[components]\na=true\n")
                .unwrap();

        let report = engine.execute_workspace(&workspace).await.unwrap();
        assert!(report.failed.contains_key("a"));
        assert_eq!(failing.starts.load(Ordering::SeqCst), 3);
        assert_eq!(engine.failure_history("a").len(), 3);
        let next_transition = engine.execute_workspace(&workspace).await.unwrap();
        assert!(next_transition.failed.contains_key("a"));
        assert_eq!(failing.starts.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn manual_retry_is_available_without_auto_restart_and_is_capped() {
        let mut definition = def("a", vec![]);
        definition.restart.max_retries = 1;
        let mut registry = ComponentRegistry::default();
        registry.register(definition).unwrap();
        let mut engine = FastExecute::new(registry, EventBus::new(8));
        engine.register_controller(
            "a",
            Arc::new(Mock {
                starts: AtomicUsize::new(0),
                fail: true,
            }),
        );
        let workspace =
            WorkspaceManifest::parse("[workspace]\nid=1\nname='test'\n[components]\na=true\n")
                .unwrap();
        engine.execute_workspace(&workspace).await.unwrap();

        assert!(engine.retry_component("a", 100).await.is_err());
        assert_eq!(engine.retry_count("a"), 1);
        assert!(engine.retry_component("a", 100).await.is_err());
        assert_eq!(engine.failure_history("a").len(), 2);
    }

    #[tokio::test]
    async fn unhealthy_active_component_is_failed_and_reported() {
        struct Unhealthy;
        #[async_trait]
        impl ComponentController for Unhealthy {
            async fn start(&self) -> std::result::Result<(), ComponentError> {
                Ok(())
            }
            async fn suspend(&self) -> std::result::Result<(), ComponentError> {
                Ok(())
            }
            async fn resume(&self) -> std::result::Result<(), ComponentError> {
                Ok(())
            }
            async fn stop(&self) -> std::result::Result<(), ComponentError> {
                Ok(())
            }
            async fn health_check(&self) -> std::result::Result<bool, ComponentError> {
                Ok(false)
            }
        }

        let mut registry = ComponentRegistry::default();
        registry.register(def("a", vec![])).unwrap();
        registry.set_state("a", ComponentState::Starting).unwrap();
        registry.set_state("a", ComponentState::Active).unwrap();
        let mut engine = FastExecute::new(registry, EventBus::new(8));
        engine.register_controller("a", Arc::new(Unhealthy));

        let results = engine.health_check_all(Duration::from_secs(1)).await;
        assert!(
            matches!(results.get("a"), Some(Err(error)) if error.code == ErrorCode::ComponentCrashed)
        );
        assert_eq!(
            engine.registry.get("a").unwrap().state,
            ComponentState::Failed
        );
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("onyx/runtime-diagnostics.json");
        engine.persist_diagnostics(&path).unwrap();
        let payload = std::fs::read_to_string(&path).unwrap();
        assert!(payload.contains("\"a\""));
        assert!(payload.contains("component health check returned unhealthy"));
    }

    #[tokio::test]
    async fn shutdown_stops_components_in_reverse_dependency_order() {
        struct StopRecorder {
            id: &'static str,
            order: Arc<std::sync::Mutex<Vec<&'static str>>>,
        }
        #[async_trait]
        impl ComponentController for StopRecorder {
            async fn start(&self) -> std::result::Result<(), ComponentError> {
                Ok(())
            }
            async fn suspend(&self) -> std::result::Result<(), ComponentError> {
                Ok(())
            }
            async fn resume(&self) -> std::result::Result<(), ComponentError> {
                Ok(())
            }
            async fn stop(&self) -> std::result::Result<(), ComponentError> {
                self.order.lock().unwrap().push(self.id);
                Ok(())
            }
            async fn health_check(&self) -> std::result::Result<bool, ComponentError> {
                Ok(true)
            }
        }

        let mut registry = ComponentRegistry::default();
        registry.register(def("base", vec![])).unwrap();
        registry.register(def("ui", vec!["base"])).unwrap();
        for id in ["base", "ui"] {
            registry.set_state(id, ComponentState::Starting).unwrap();
            registry.set_state(id, ComponentState::Active).unwrap();
        }
        let order = Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut engine = FastExecute::new(registry, EventBus::new(8));
        for id in ["base", "ui"] {
            engine.register_controller(
                id,
                Arc::new(StopRecorder {
                    id: if id == "base" { "base" } else { "ui" },
                    order: order.clone(),
                }),
            );
        }

        let failures = engine.shutdown_all(Duration::from_secs(1)).await;
        assert!(failures.is_empty());
        assert_eq!(*order.lock().unwrap(), vec!["ui", "base"]);
        assert_eq!(
            engine.registry.get("base").unwrap().state,
            ComponentState::Stopped
        );
        assert_eq!(
            engine.registry.get("ui").unwrap().state,
            ComponentState::Stopped
        );
    }
}

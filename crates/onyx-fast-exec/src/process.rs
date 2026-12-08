//! Native process adapter. Managed children explicitly write `ONYX_READY <component-id>` to stdout.
use crate::{ComponentController, ComponentError};
use async_trait::async_trait;
use onyx_core::ErrorCode;
use std::{
    collections::BTreeMap, ffi::OsString, path::PathBuf, process::Stdio, sync::Arc, time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::{Child, Command},
    sync::Mutex,
};

struct ProcessGroupGuard {
    process_group: i32,
    armed: bool,
}

impl ProcessGroupGuard {
    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for ProcessGroupGuard {
    fn drop(&mut self) {
        if self.armed {
            signal_group(self.process_group, nix::sys::signal::Signal::SIGKILL);
        }
    }
}

fn signal_group(process_group: i32, signal: nix::sys::signal::Signal) {
    let _ = nix::sys::signal::kill(nix::unistd::Pid::from_raw(-process_group), signal);
}

#[derive(Debug, Clone)]
pub struct ProcessSpec {
    pub component_id: String,
    pub executable: PathBuf,
    pub args: Vec<OsString>,
    pub environment: BTreeMap<OsString, OsString>,
    pub working_directory: Option<PathBuf>,
    pub startup_timeout: Duration,
    pub stop_timeout: Duration,
}
impl ProcessSpec {
    pub fn new(component_id: impl Into<String>, executable: impl Into<PathBuf>) -> Self {
        Self {
            component_id: component_id.into(),
            executable: executable.into(),
            args: Vec::new(),
            environment: BTreeMap::new(),
            working_directory: None,
            startup_timeout: Duration::from_secs(10),
            stop_timeout: Duration::from_secs(2),
        }
    }
}
pub struct ProcessController {
    spec: ProcessSpec,
    child: Arc<Mutex<Option<Child>>>,
}
impl ProcessController {
    pub fn new(spec: ProcessSpec) -> Self {
        Self {
            spec,
            child: Arc::new(Mutex::new(None)),
        }
    }
}

#[async_trait]
impl ComponentController for ProcessController {
    async fn start(&self) -> std::result::Result<(), ComponentError> {
        {
            let mut slot = self.child.lock().await;
            if let Some(child) = slot.as_mut() {
                match child.try_wait() {
                    Ok(None) => {
                        return Err(ComponentError::new(
                            ErrorCode::ExecutionFailure,
                            "component process is already running",
                        ));
                    }
                    Ok(Some(_)) => *slot = None,
                    Err(e) => {
                        return Err(ComponentError::new(
                            ErrorCode::ExecutionFailure,
                            format!("cannot inspect child process: {e}"),
                        ));
                    }
                }
            }
        }
        let mut command = Command::new(&self.spec.executable);
        command
            .args(&self.spec.args)
            .env_clear()
            .envs(&self.spec.environment)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .kill_on_drop(true);
        command.process_group(0);
        if let Some(cwd) = &self.spec.working_directory {
            command.current_dir(cwd);
        }
        let mut child = command.spawn().map_err(|e| {
            ComponentError::new(
                if e.kind() == std::io::ErrorKind::NotFound {
                    ErrorCode::ComponentNotFound
                } else {
                    ErrorCode::ExecutionFailure
                },
                format!("failed to spawn {}: {e}", self.spec.executable.display()),
            )
        })?;
        let process_group = child.id().ok_or_else(|| {
            ComponentError::new(ErrorCode::ExecutionFailure, "child process has no PID")
        })? as i32;
        let mut group_guard = ProcessGroupGuard {
            process_group,
            armed: true,
        };
        let stdout = child.stdout.take().ok_or_else(|| {
            ComponentError::new(
                ErrorCode::ExecutionFailure,
                "child stdout pipe was not created",
            )
        })?;
        let mut lines = BufReader::new(stdout).lines();
        let ready = tokio::time::timeout(self.spec.startup_timeout, lines.next_line()).await;
        match ready {
            Ok(Ok(Some(line)))
                if line.trim() == format!("ONYX_READY {}", self.spec.component_id) => {}
            Ok(Ok(Some(other))) => {
                let _ = child.kill().await;
                return Err(ComponentError::new(
                    ErrorCode::InvalidConfiguration,
                    format!("unexpected readiness response: {other}"),
                ));
            }
            Ok(Ok(None)) => {
                let _ = child.kill().await;
                return Err(ComponentError::new(
                    ErrorCode::ComponentCrashed,
                    "child exited before readiness",
                ));
            }
            Ok(Err(e)) => {
                let _ = child.kill().await;
                return Err(ComponentError::new(
                    ErrorCode::CommunicationFailure,
                    format!("cannot read readiness signal: {e}"),
                ));
            }
            Err(_) => {
                let _ = child.kill().await;
                return Err(ComponentError::new(
                    ErrorCode::InitializationTimeout,
                    "child readiness timed out",
                ));
            }
        }
        match child.try_wait() {
            Ok(None) => {}
            Ok(Some(_)) => {
                return Err(ComponentError::new(
                    ErrorCode::ComponentCrashed,
                    "component exited immediately after reporting readiness",
                ));
            }
            Err(error) => {
                return Err(ComponentError::new(
                    ErrorCode::ExecutionFailure,
                    format!("cannot verify component after readiness: {error}"),
                ));
            }
        }
        let id = self.spec.component_id.clone();
        tokio::spawn(async move {
            while let Ok(Some(line)) = lines.next_line().await {
                tracing::debug!(component=%id,output=%line,"component output");
            }
        });
        *self.child.lock().await = Some(child);
        group_guard.disarm();
        tracing::info!(component=%self.spec.component_id,executable=%self.spec.executable.display(),"component process ready");
        Ok(())
    }
    async fn suspend(&self) -> std::result::Result<(), ComponentError> {
        let mut slot = self.child.lock().await;
        let child = slot.as_mut().ok_or_else(|| {
            ComponentError::new(
                ErrorCode::ComponentCrashed,
                "component process is not running",
            )
        })?;
        let pid = child.id().ok_or_else(|| {
            ComponentError::new(ErrorCode::ComponentCrashed, "component process has no PID")
        })?;
        nix::sys::signal::kill(
            nix::unistd::Pid::from_raw(pid as i32),
            nix::sys::signal::Signal::SIGSTOP,
        )
        .map_err(|e| {
            ComponentError::new(ErrorCode::PermissionFailure, format!("SIGSTOP failed: {e}"))
        })?;
        Ok(())
    }
    async fn resume(&self) -> std::result::Result<(), ComponentError> {
        let mut slot = self.child.lock().await;
        let child = slot.as_mut().ok_or_else(|| {
            ComponentError::new(
                ErrorCode::ComponentCrashed,
                "component process is not running",
            )
        })?;
        let pid = child.id().ok_or_else(|| {
            ComponentError::new(ErrorCode::ComponentCrashed, "component process has no PID")
        })?;
        nix::sys::signal::kill(
            nix::unistd::Pid::from_raw(pid as i32),
            nix::sys::signal::Signal::SIGCONT,
        )
        .map_err(|e| {
            ComponentError::new(ErrorCode::PermissionFailure, format!("SIGCONT failed: {e}"))
        })?;
        drop(slot);
        if !self.health_check().await? {
            return Err(ComponentError::new(
                ErrorCode::ComponentCrashed,
                "component exited while suspended",
            ));
        }
        Ok(())
    }
    async fn stop(&self) -> std::result::Result<(), ComponentError> {
        let mut slot = self.child.lock().await;
        let Some(mut child) = slot.take() else {
            return Ok(());
        };
        if let Some(pid) = child.id() {
            let process_group = pid as i32;
            signal_group(process_group, nix::sys::signal::Signal::SIGCONT);
            signal_group(process_group, nix::sys::signal::Signal::SIGTERM);
        }
        match tokio::time::timeout(self.spec.stop_timeout, child.wait()).await {
            Ok(Ok(_)) => Ok(()),
            Ok(Err(e)) => Err(ComponentError::new(
                ErrorCode::ExecutionFailure,
                format!("waiting for component stop failed: {e}"),
            )),
            Err(_) => {
                if let Some(pid) = child.id() {
                    signal_group(pid as i32, nix::sys::signal::Signal::SIGKILL);
                }
                let _ = child.kill().await;
                let _ = child.wait().await;
                Err(ComponentError::new(
                    ErrorCode::InitializationTimeout,
                    "component did not stop after SIGTERM; sent SIGKILL",
                ))
            }
        }
    }
    async fn health_check(&self) -> std::result::Result<bool, ComponentError> {
        let mut slot = self.child.lock().await;
        let Some(child) = slot.as_mut() else {
            return Ok(false);
        };
        match child.try_wait() {
            Ok(None) => Ok(true),
            Ok(Some(_)) => {
                *slot = None;
                Ok(false)
            }
            Err(e) => Err(ComponentError::new(
                ErrorCode::ExecutionFailure,
                format!("component health check failed: {e}"),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, time::Instant};

    #[tokio::test]
    async fn stop_terminates_the_managed_process_group() {
        let temp = tempfile::tempdir().unwrap();
        let child_pid_file = temp.path().join("child.pid");
        let mut spec = ProcessSpec::new("probe", "/bin/sh");
        spec.args = vec![
            "-c".into(),
            r#"/bin/sleep 60 & echo $! > "$1"; printf 'ONYX_READY %s\n' "$2"; wait"#.into(),
            "onyx-process-test".into(),
            child_pid_file.as_os_str().to_owned(),
            "probe".into(),
        ];
        spec.startup_timeout = Duration::from_secs(2);
        spec.stop_timeout = Duration::from_secs(2);
        let controller = ProcessController::new(spec);

        controller.start().await.unwrap();
        let child_pid: u32 = fs::read_to_string(child_pid_file)
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        controller.stop().await.unwrap();

        let deadline = Instant::now() + Duration::from_secs(1);
        loop {
            let still_running = fs::read_to_string(format!("/proc/{child_pid}/stat"))
                .ok()
                .and_then(|stat| stat.split_whitespace().nth(2).map(str::to_owned))
                .is_some_and(|state| state != "Z");
            if !still_running {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "component descendant remained active"
            );
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
}

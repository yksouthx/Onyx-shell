use onyx_core::event::{EventEnvelope, OnyxEvent};
use onyx_pulse::{PulseClient, PulsePayload};
use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

fn socket_arg() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            use std::os::unix::fs::MetadataExt;
            let uid = std::fs::metadata("/proc/self")
                .map(|m| m.uid())
                .unwrap_or_default();
            PathBuf::from(format!("/run/user/{uid}"))
        })
        .join("onyx/pulse.sock")
}
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let command = args.next().unwrap_or_else(|| "help".into());
    match command.as_str() {
        "status" => {
            let path = args.next().map(PathBuf::from).unwrap_or_else(socket_arg);
            let client = PulseClient::connect(path, "onyxctl").await?;
            let response = client
                .request("status", serde_json::Value::Null, Duration::from_secs(2))
                .await?;
            match response.payload {
                PulsePayload::Response { ok: true, data, .. } => {
                    println!("{}", serde_json::to_string_pretty(&data)?);
                }
                PulsePayload::Response { error, .. } => {
                    return Err(std::io::Error::other(
                        error.unwrap_or_else(|| "status request failed".into()),
                    )
                    .into());
                }
                other => {
                    return Err(std::io::Error::other(format!(
                        "unexpected status response: {other:?}"
                    ))
                    .into());
                }
            }
        }
        "components" => {
            let path = args.next().map(PathBuf::from).unwrap_or_else(socket_arg);
            let client = PulseClient::connect(path, "onyxctl").await?;
            let response = client
                .request(
                    "components",
                    serde_json::Value::Null,
                    Duration::from_secs(2),
                )
                .await?;
            match response.payload {
                PulsePayload::Response { ok: true, data, .. } => {
                    println!("{}", serde_json::to_string_pretty(&data)?);
                }
                PulsePayload::Response { error, .. } => {
                    return Err(std::io::Error::other(
                        error.unwrap_or_else(|| "components request failed".into()),
                    )
                    .into());
                }
                other => {
                    return Err(std::io::Error::other(format!(
                        "unexpected components response: {other:?}"
                    ))
                    .into());
                }
            }
        }
        "version" => {
            println!("onyxctl {}", env!("CARGO_PKG_VERSION"));
        }
        "config" => {
            run_config_command(args).await?;
        }
        "doctor" => {
            run_doctor()?;
        }
        "widgets" => {
            run_widgets(args)?;
        }
        "wallpaper" => {
            run_wallpaper(args.map(OsString::from).collect())?;
        }
        "logs" => {
            run_logs(args)?;
        }
        "diagnostics" => {
            run_diagnostics(args)?;
        }
        "themes" => {
            run_themes(args)?;
        }
        "ui" => {
            run_ui(args)?;
        }
        "widget" => {
            run_widget(args)?;
        }
        "ping" => {
            let path = args.next().map(PathBuf::from).unwrap_or_else(socket_arg);
            let client = PulseClient::connect(path, "onyxctl").await?;
            let response = client
                .request("ping", serde_json::Value::Null, Duration::from_secs(2))
                .await?;
            println!("{}", serde_json::to_string_pretty(&response.payload)?);
        }
        "switch" => {
            let id: u32 = args
                .next()
                .ok_or("usage: onyxctl switch WORKSPACE_ID [SOCKET]")?
                .parse()?;
            let path = args.next().map(PathBuf::from).unwrap_or_else(socket_arg);
            let client = PulseClient::connect(path, "onyxctl").await?;
            let event = EventEnvelope::new(
                "onyxctl",
                OnyxEvent::WorkspaceChanged {
                    previous: 0,
                    current: id,
                },
                None,
            );
            client.publish(event, Duration::from_secs(2)).await?;
            println!("workspace {id} event published");
        }
        "watch" => {
            let path = args.next().map(PathBuf::from).unwrap_or_else(socket_arg);
            let client = PulseClient::connect(path, "onyxctl").await?;
            let mut events = client.subscribe_events();
            client
                .subscribe(
                    vec![
                        "workspace_ready".into(),
                        "component_failed".into(),
                        "component_ready".into(),
                        "runtime_state_snapshot".into(),
                        "reload_config_requested".into(),
                        "volume_changed".into(),
                        "brightness_changed".into(),
                        "media_status_changed".into(),
                        "notification_added".into(),
                    ],
                    Duration::from_secs(2),
                )
                .await?;
            loop {
                let event = events.recv().await?;
                println!("{}", serde_json::to_string(&event)?);
            }
        }
        "bench" => {
            let count: usize = args.next().unwrap_or_else(|| "1000".into()).parse()?;
            if count == 0 || count > 100_000 {
                return Err("benchmark count must be between 1 and 100000".into());
            }
            let path = args.next().map(PathBuf::from).unwrap_or_else(socket_arg);
            let client = PulseClient::connect(path, "onyxctl-bench").await?;
            for _ in 0..20 {
                client
                    .request("ping", serde_json::Value::Null, Duration::from_secs(2))
                    .await?;
            }
            let mut samples = Vec::with_capacity(count);
            let total = Instant::now();
            for _ in 0..count {
                let start = Instant::now();
                client
                    .request("ping", serde_json::Value::Null, Duration::from_secs(2))
                    .await?;
                samples.push(start.elapsed().as_micros() as u64);
            }
            let total_us = total.elapsed().as_micros().max(1) as u64;
            samples.sort_unstable();
            let percentile = |p: usize| samples[((samples.len() - 1) * p) / 100];
            println!(
                "samples={} min_us={} median_us={} p95_us={} p99_us={} max_us={} requests_per_second={:.1}",
                count,
                samples[0],
                percentile(50),
                percentile(95),
                percentile(99),
                samples[samples.len() - 1],
                count as f64 * 1_000_000.0 / total_us as f64
            );
        }
        _ => {
            eprintln!(
                "Usage: onyxctl status [SOCKET] | version | components [SOCKET] | config <check|validate|format|build|diff|migrate|explain|export|reload|show> [ARG] | doctor | widgets | widget <validate|list> [FILE] | ui <check|inspect|run|preview> FILE | wallpaper <ARGS> | themes | logs [COUNT] | diagnostics | ping [SOCKET] | switch WORKSPACE_ID [SOCKET] | watch [SOCKET] | bench [COUNT] [SOCKET]"
            );
        }
    }
    Ok(())
}

async fn run_config_command(
    mut args: impl Iterator<Item = String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let action = args.next().unwrap_or_else(|| "show".into());
    match action.as_str() {
        "check" | "validate" | "format" | "build" | "diff" | "migrate" | "explain" | "export" => {
            run_config_language_action(action, args)?
        }
        "reload" => {
            let path = args.next().map(PathBuf::from).unwrap_or_else(socket_arg);
            if args.next().is_some() {
                return Err("usage: onyxctl config reload [SOCKET]".into());
            }
            let client = PulseClient::connect(path, "onyxctl").await?;
            let response = client
                .request(
                    "reload_config",
                    serde_json::Value::Null,
                    Duration::from_secs(2),
                )
                .await?;
            match response.payload {
                PulsePayload::Response { ok: true, .. } => {
                    println!("configuration reload queued");
                }
                PulsePayload::Response { error, .. } => {
                    return Err(std::io::Error::other(
                        error.unwrap_or_else(|| "configuration reload failed".into()),
                    )
                    .into());
                }
                other => {
                    return Err(std::io::Error::other(format!(
                        "unexpected reload response: {other:?}"
                    ))
                    .into());
                }
            }
        }
        "show" => {
            let root = onyx_core::config::config_dir();
            let name = args.next();
            if args.next().is_some() {
                return Err("usage: onyxctl config show [NAME]".into());
            }
            let files = match name.as_deref() {
                Some(name) => vec![root.join(format!("{name}.onyx"))],
                None => vec![
                    root.join("core.onyx"),
                    root.join("components.onyx"),
                    root.join("desktop.onyx"),
                    root.join("widgets.onyx"),
                    root.join("wallpaper.onyx"),
                ],
            };
            for path in files {
                match fs::read_to_string(&path) {
                    Ok(contents) => {
                        onyx_language::parse_config_file(&path)
                            .map_err(|error| format!("{}: {error}", path.display()))?;
                        println!("## {}", path.display());
                        print!("{contents}");
                        if !contents.ends_with('\n') {
                            println!();
                        }
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                        println!("## {} (default or not present)", path.display());
                    }
                    Err(error) => {
                        return Err(format!("{}: {error}", path.display()).into());
                    }
                }
            }
        }
        other => {
            return Err(
                format!("usage: onyxctl config <reload|show> (unknown action '{other}')").into(),
            );
        }
    }
    Ok(())
}

fn run_config_language_action(
    action: String,
    mut args: impl Iterator<Item = String>,
) -> Result<(), Box<dyn std::error::Error>> {
    if action == "migrate" {
        let first = args.next();
        let mut dry_run = false;
        let mut output = None;
        let mut source = None;
        if let Some(first) = first {
            if first == "--dry-run" {
                dry_run = true;
            } else {
                source = Some(PathBuf::from(first));
            }
        }
        for arg in args {
            match arg.as_str() {
                "--dry-run" => dry_run = true,
                other => {
                    if other.starts_with("--") {
                        return Err(format!("unsupported migrate option '{other}'").into());
                    }
                    if output.is_some() {
                        return Err(
                            "usage: onyxctl config migrate [SOURCE] [OUTPUT] [--dry-run]".into(),
                        );
                    }
                    output = Some(PathBuf::from(other));
                }
            }
        }
        let source = source.unwrap_or_else(onyx_core::config::config_dir);
        let output = output.unwrap_or_else(|| {
            if dry_run {
                source.join("onyx-migrated-preview")
            } else {
                source.join("onyx-migrated")
            }
        });
        let report = onyx_language::migrate_toml_directory(&source, &output, dry_run)
            .map_err(|error| error.to_string())?;
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }

    let first = args.next().ok_or_else(|| {
        format!(
            "usage: onyxctl config {action} FILE{}",
            if action == "diff" { " FILE" } else { "" }
        )
    })?;
    let first_path = PathBuf::from(first);
    let first_document =
        onyx_language::parse_config_file(&first_path).map_err(|error| error.to_string())?;
    onyx_language::validate_config(&first_document, &first_path.display().to_string())
        .map_err(|error| error.to_string())?;

    match action.as_str() {
        "check" | "validate" => {
            if args.next().is_some() {
                return Err(format!("usage: onyxctl config {action} FILE").into());
            }
            println!("{}: valid ONYX configuration", first_path.display());
        }
        "format" => {
            if args.next().is_some() {
                return Err("usage: onyxctl config format FILE".into());
            }
            print!("{}", onyx_language::format_config(&first_document));
        }
        "build" => {
            if args.next().is_some() {
                return Err("usage: onyxctl config build FILE".into());
            }
            let compiled = onyx_language::compile_config(&first_document)
                .map_err(|error| error.to_string())?;
            let output = generated_config_path(&first_path);
            write_new_file(&output, &serde_json::to_vec_pretty(&compiled)?)?;
            println!("generated {}", output.display());
        }
        "export" => {
            let mut output = None;
            let mut format = "json";
            for arg in args {
                match arg.as_str() {
                    "--json" => format = "json",
                    "--lucid-keybinds" => format = "lucid-keybinds",
                    other if other.starts_with("--") => {
                        return Err(format!("unsupported export option '{other}'").into());
                    }
                    other => {
                        if output.is_some() {
                            return Err(
                                "usage: onyxctl config export FILE [OUTPUT] [--json|--lucid-keybinds]".into(),
                            );
                        }
                        output = Some(PathBuf::from(other));
                    }
                }
            }
            let bytes = match format {
                "lucid-keybinds" => onyx_language::export_lucid_keybind_json(
                    &first_document,
                    &first_path.display().to_string(),
                )
                .map_err(|error| error.to_string())?
                .into_bytes(),
                "json" => serde_json::to_vec_pretty(
                    &onyx_language::compile_config(&first_document)
                        .map_err(|error| error.to_string())?,
                )?,
                _ => unreachable!("format is constrained above"),
            };
            if let Some(output) = output {
                if output == first_path {
                    return Err("export output must not overwrite its ONYX source".into());
                }
                write_new_file(&output, &bytes)?;
                println!("exported {}", output.display());
            } else {
                println!("{}", String::from_utf8(bytes)?);
            }
        }
        "diff" => {
            let second = args.next().ok_or("usage: onyxctl config diff FILE FILE")?;
            if args.next().is_some() {
                return Err("usage: onyxctl config diff FILE FILE".into());
            }
            let second_path = PathBuf::from(second);
            let second_document = onyx_language::parse_config_file(&second_path)
                .map_err(|error| error.to_string())?;
            onyx_language::validate_config(&second_document, &second_path.display().to_string())
                .map_err(|error| error.to_string())?;
            let first_value = onyx_language::compile_config(&first_document)
                .map_err(|error| error.to_string())?;
            let second_value = onyx_language::compile_config(&second_document)
                .map_err(|error| error.to_string())?;
            if first_value == second_value {
                println!("configurations are identical");
            } else {
                println!("configurations differ:");
                println!("--- {}", first_path.display());
                println!("{}", serde_json::to_string_pretty(&first_value)?);
                println!("+++ {}", second_path.display());
                println!("{}", serde_json::to_string_pretty(&second_value)?);
            }
        }
        "explain" => {
            let property = args.next();
            if args.next().is_some() {
                return Err("usage: onyxctl config explain FILE [PROPERTY]".into());
            }
            let value = onyx_language::compile_config(&first_document)
                .map_err(|error| error.to_string())?;
            let Some(property) = property else {
                println!(
                    "ONYX configuration: {} declaration(s), {} import(s)",
                    first_document.declarations.len(),
                    first_document.imports.len()
                );
                println!("{}", serde_json::to_string_pretty(&value)?);
                return Ok(());
            };
            let selected = property
                .split('.')
                .try_fold(&value, |value, segment| value.get(segment))
                .ok_or_else(|| format!("configuration property '{property}' was not found"))?;
            println!("{}", serde_json::to_string_pretty(selected)?);
        }
        _ => unreachable!("all supported actions are matched above"),
    }
    Ok(())
}

fn generated_config_path(source: &Path) -> PathBuf {
    let root = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))
        .unwrap_or_else(|| PathBuf::from(".local/state"));
    let name = source
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("config");
    root.join("onyx/generated").join(format!("{name}.json"))
}

fn write_new_file(path: &Path, contents: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                format!(
                    "{} already exists; refusing to overwrite generated or user-maintained data",
                    path.display()
                )
            } else {
                format!("{}: {error}", path.display())
            }
        })?;
    use std::io::Write;
    file.write_all(contents)?;
    Ok(())
}

fn run_doctor() -> Result<(), Box<dyn std::error::Error>> {
    let mut issues = Vec::new();
    let root = onyx_core::config::config_dir();
    if !root.is_dir() {
        issues.push(format!(
            "configuration directory missing: {}",
            root.display()
        ));
    }
    for name in [
        "core.onyx",
        "components.onyx",
        "desktop.onyx",
        "widgets.onyx",
        "wallpaper.onyx",
    ] {
        let path = root.join(name);
        if path.exists() {
            if let Err(error) = onyx_language::parse_config_file(&path) {
                issues.push(format!("invalid ONYX at {}: {error}", path.display()));
            }
        }
    }
    let socket = socket_arg();
    if !socket.exists() {
        issues.push(format!("Pulse socket unavailable: {}", socket.display()));
    }
    match std::env::var_os("XDG_RUNTIME_DIR") {
        Some(_) => {}
        None => issues.push("XDG_RUNTIME_DIR is not set".into()),
    }
    let swww = Command::new("swww")
        .arg("--help")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if !matches!(swww, Ok(status) if status.success()) {
        issues.push("swww executable is unavailable".into());
    }
    if issues.is_empty() {
        println!("ONYX doctor: no immediate issues detected");
    } else {
        println!("ONYX doctor: {} issue(s)", issues.len());
        for issue in issues {
            println!("- {issue}");
        }
        return Err("one or more ONYX diagnostics failed".into());
    }
    Ok(())
}

fn run_widgets(mut args: impl Iterator<Item = String>) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(extra) = args.next() {
        return Err(format!("usage: onyxctl widgets (unexpected '{extra}')").into());
    }
    let root = onyx_core::config::config_dir();
    let path = if root.join("widgets.onyx").exists() {
        root.join("widgets.onyx")
    } else {
        root.join("widgets.toml")
    };
    match onyx_shell::load_widgets_from(&path) {
        Ok(widgets) => {
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::to_value(widgets)?)?
            );
        }
        Err(error) => {
            if error.kind() == std::io::ErrorKind::NotFound {
                println!("[]");
            } else {
                return Err(format!("{}: {error}", path.display()).into());
            }
        }
    }
    Ok(())
}

fn run_wallpaper(args: Vec<OsString>) -> Result<(), Box<dyn std::error::Error>> {
    let executable = std::env::var_os("ONYX_WALLPAPER_BIN")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|path| path.parent().map(|parent| parent.join("onyx-wallpaper")))
        })
        .unwrap_or_else(|| PathBuf::from("onyx-wallpaper"));
    let status = Command::new(executable).args(args).status()?;
    if !status.success() {
        return Err(format!("onyx-wallpaper exited with {status}").into());
    }
    Ok(())
}

fn run_logs(mut args: impl Iterator<Item = String>) -> Result<(), Box<dyn std::error::Error>> {
    let count = args.next().unwrap_or_else(|| "100".into());
    if args.next().is_some() {
        return Err("usage: onyxctl logs [COUNT]".into());
    }
    let count: u32 = count
        .parse()
        .map_err(|_| "log count must be a positive integer")?;
    if count == 0 {
        return Err("log count must be greater than zero".into());
    }
    let status = Command::new("journalctl")
        .args([
            "--no-pager",
            "-n",
            &count.to_string(),
            "-u",
            "onyx-core-daemon.service",
        ])
        .status()?;
    if !status.success() {
        return Err(format!("journalctl exited with {status}").into());
    }
    Ok(())
}

fn run_themes(mut args: impl Iterator<Item = String>) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(extra) = args.next() {
        return Err(format!("usage: onyxctl themes (unexpected '{extra}')").into());
    }
    println!("classic-mono");
    println!("ruby");
    println!("purple");
    println!("creamy");
    Ok(())
}

fn run_diagnostics(
    mut args: impl Iterator<Item = String>,
) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(extra) = args.next() {
        return Err(format!("usage: onyxctl diagnostics (unexpected '{extra}')").into());
    }
    let root = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))
        .unwrap_or_else(|| onyx_core::config::config_dir().join("state"));
    let path = root.join("onyx/runtime-diagnostics.json");
    match fs::read_to_string(&path) {
        Ok(contents) => {
            let _: serde_json::Value = serde_json::from_str(&contents)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            println!("{contents}");
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            println!("{} (no diagnostics recorded)", path.display());
        }
        Err(error) => return Err(format!("{}: {error}", path.display()).into()),
    }
    Ok(())
}

fn run_ui(mut args: impl Iterator<Item = String>) -> Result<(), Box<dyn std::error::Error>> {
    let action = args
        .next()
        .ok_or("usage: onyxctl ui (check|run|preview|inspect) FILE")?;
    let path = args.next().ok_or("ONYX source file is required")?;
    if args.next().is_some() {
        return Err(format!("usage: onyxctl ui {action} FILE").into());
    }
    if !matches!(action.as_str(), "check" | "inspect" | "run" | "preview") {
        return Err(format!("unsupported ui action '{action}'").into());
    }
    if matches!(action.as_str(), "run" | "preview") {
        return Err(format!(
            "ui {action} is not implemented: ONYX rendering/runtime is not available yet"
        )
        .into());
    }
    let document =
        onyx_language::validate_file(Path::new(&path)).map_err(|error| error.to_string())?;
    match action.as_str() {
        "check" => println!("{path}: valid ONYX source"),
        "inspect" => println!("{}", serde_json::to_string_pretty(&document)?),
        "run" | "preview" => return Err(format!("ui {action} is not implemented").into()),
        _ => return Err(format!("unsupported ui action '{action}'").into()),
    }
    Ok(())
}

fn run_widget(mut args: impl Iterator<Item = String>) -> Result<(), Box<dyn std::error::Error>> {
    let action = args
        .next()
        .ok_or("usage: onyxctl widget (validate|list) [PACK]")?;
    match action.as_str() {
        "validate" => {
            let path = args
                .next()
                .ok_or("widget .onyx source or pack is required")?;
            if args.next().is_some() {
                return Err("usage: onyxctl widget validate FILE".into());
            }
            onyx_language::validate_file(Path::new(&path)).map_err(|error| error.to_string())?;
            println!("{path}: valid ONYX widget");
        }
        "list" => {
            if args.next().is_some() {
                return Err("usage: onyxctl widget list".into());
            }
            println!("Built-in widget types (installed widget packs are not enumerated):");
            println!("clock");
            println!("system");
            println!("media");
        }
        _ => return Err(format!("unsupported widget action '{action}'").into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_widget_document_is_parseable() {
        let source = include_str!("../../../configs/widgets.onyx");
        let document = onyx_language::parse_config(source, "widgets.onyx").unwrap();
        assert_eq!(
            document
                .declarations
                .iter()
                .filter(|block| block.kind == "widget")
                .count(),
            3
        );
    }

    #[test]
    fn config_action_requires_supported_reload_or_show() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let result = runtime.block_on(run_config_command(["invalid".to_string()].into_iter()));
        assert!(result.is_err());
    }

    #[test]
    fn ui_run_and_preview_do_not_claim_to_execute_without_a_runtime() {
        for action in ["run", "preview"] {
            let error = run_ui([action.to_string(), "unused.onyx".into()].into_iter())
                .unwrap_err()
                .to_string();
            assert!(error.contains("not implemented"));
        }
    }
}

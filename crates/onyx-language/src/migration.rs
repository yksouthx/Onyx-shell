use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::OnyxError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MigrationStatus {
    Migrated,
    Unsupported,
    Unchanged,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigrationReport {
    pub source: String,
    pub output: String,
    pub dry_run: bool,
    pub files: Vec<MigrationFileReport>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigrationFileReport {
    pub original: String,
    pub migrated: Option<String>,
    pub status: MigrationStatus,
    pub detail: String,
}

pub fn migrate_toml_directory(
    source: &Path,
    output: &Path,
    dry_run: bool,
) -> Result<MigrationReport, OnyxError> {
    if !source.is_dir() {
        return Err(OnyxError::Io {
            path: source.display().to_string(),
            message: "migration source is not a directory".into(),
        });
    }
    let mut files = Vec::new();
    for name in [
        "shell.toml",
        "widgets.toml",
        "core.toml",
        "components.toml",
        "wallpaper.toml",
    ] {
        let original = source.join(name);
        if !original.is_file() {
            continue;
        }
        match name {
            "shell.toml" => {
                let result = migrate_shell(&original, &output.join("desktop.onyx"), dry_run);
                files.push(report_for(&original, result, output.join("desktop.onyx")));
            }
            "widgets.toml" => {
                let widgets_output = output.join("widgets");
                let result = migrate_widgets(&original, &widgets_output, dry_run);
                files.push(report_for(&original, result, widgets_output));
            }
            "core.toml" => {
                let result = migrate_unsupported_copy(
                    &original,
                    &output.join("migration/core-preserved.toml"),
                    dry_run,
                );
                files.push(report_for(
                    &original,
                    result,
                    output.join("migration/core-preserved.toml"),
                ));
            }
            "components.toml" | "wallpaper.toml" => {
                let migrated = output.join(format!(
                    "migration/{}",
                    original.file_name().unwrap_or_default().to_string_lossy()
                ));
                let result = migrate_unsupported_copy(&original, &migrated, dry_run);
                files.push(report_for(&original, result, migrated));
            }
            _ => {}
        }
    }

    let workspaces = source.join("workspaces");
    if workspaces.is_dir() {
        let entries = fs::read_dir(&workspaces).map_err(|error| OnyxError::Io {
            path: workspaces.display().to_string(),
            message: error.to_string(),
        })?;
        for entry in entries.flatten() {
            let original = entry.path();
            if original
                .extension()
                .is_some_and(|extension| extension == "toml")
            {
                let migrated = output.join(format!(
                    "migration/workspaces/{}",
                    original.file_name().unwrap_or_default().to_string_lossy()
                ));
                let result = migrate_unsupported_copy(&original, &migrated, dry_run);
                files.push(report_for(&original, result, migrated));
            }
        }
    }

    Ok(MigrationReport {
        source: source.display().to_string(),
        output: output.display().to_string(),
        dry_run,
        files,
    })
}

fn report_for(
    original: &Path,
    result: Result<String, OnyxError>,
    migrated: PathBuf,
) -> MigrationFileReport {
    match result {
        Ok(detail) => {
            let status = if detail.starts_with("preserved original") {
                MigrationStatus::Unsupported
            } else {
                MigrationStatus::Migrated
            };
            MigrationFileReport {
                original: original.display().to_string(),
                migrated: Some(migrated.display().to_string()),
                status,
                detail,
            }
        }
        Err(error) if matches!(error, OnyxError::Semantic { .. }) => MigrationFileReport {
            original: original.display().to_string(),
            migrated: None,
            status: MigrationStatus::Unsupported,
            detail: error.to_string(),
        },
        Err(error) => MigrationFileReport {
            original: original.display().to_string(),
            migrated: None,
            status: MigrationStatus::Unsupported,
            detail: error.to_string(),
        },
    }
}

fn migrate_shell(original: &Path, destination: &Path, dry_run: bool) -> Result<String, OnyxError> {
    let source = fs::read_to_string(original).map_err(|error| OnyxError::Io {
        path: original.display().to_string(),
        message: error.to_string(),
    })?;
    let value: toml::Value = toml::from_str(&source).map_err(|error| OnyxError::Parse {
        path: original.display().to_string(),
        line: 1,
        column: 1,
        message: format!("invalid TOML: {error}"),
    })?;
    let table = value.as_table().ok_or_else(|| OnyxError::Semantic {
        path: original.display().to_string(),
        message: "shell configuration must be a TOML table".into(),
    })?;

    if table.get("version").and_then(toml::Value::as_integer) != Some(1) {
        return Err(OnyxError::Semantic {
            path: original.display().to_string(),
            message: "unsupported shell configuration version".into(),
        });
    }

    let theme = table
        .get("theme")
        .and_then(toml::Value::as_str)
        .unwrap_or("classic-mono");
    let workspaces = table
        .get("workspaces")
        .and_then(toml::Value::as_integer)
        .unwrap_or(6);
    let panel_height = table
        .get("panel_height")
        .and_then(toml::Value::as_integer)
        .unwrap_or(44);
    let dock_enabled = table
        .get("dock_enabled")
        .and_then(toml::Value::as_bool)
        .unwrap_or(true);
    let dock_height = table
        .get("dock_height")
        .and_then(toml::Value::as_integer)
        .unwrap_or(64);
    let accent = table
        .get("accent")
        .and_then(toml::Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(toml::Value::as_integer)
                .map(|value| value.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_else(|| "100, 158, 255".into());

    let mut output = String::new();
    output.push_str("import onyx-shell\nimport onyx-widgets\nimport onyx-theme\n\n");
    output.push_str("desktop \"main\":\n");
    output.push_str(&format!("    theme: \"{}\"\n", escape_onyx(theme)));
    output.push_str(&format!("    workspaces: {}\n", workspaces));
    output.push_str("    appearance: (\n");
    output.push_str("        corner_radius: 14,\n");
    output.push_str("        transparency: true,\n");
    output.push_str("        blur: true,\n");
    output.push_str("        animations: true\n");
    output.push_str("    )\n");
    output.push_str("    bar \"top\":\n");
    output.push_str("        position: \"top\"\n");
    output.push_str(&format!("        height: {}\n", panel_height));
    output.push_str("        spacing: 12\n");
    output.push_str("    dock \"main\":\n");
    output.push_str("        position: \"bottom\"\n");
    output.push_str("        alignment: \"center\"\n");
    output.push_str(&format!("        floating: {}\n", dock_enabled));
    output.push_str("        appearance: (\n");
    output.push_str(&format!("            height: {},\n", dock_height));
    output.push_str(&format!("            accent: ({})\n", accent));
    output.push_str("        )\n");

    let monitors = table.get("monitors").and_then(toml::Value::as_table);
    if let Some(monitors) = monitors {
        for (name, monitor) in monitors {
            let monitor_table = monitor.as_table();
            if let Some(monitor_table) = monitor_table {
                let detail = monitor_table
                    .iter()
                    .map(|(key, value)| format!("{key}={value}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                output.push_str(&format!(
                    "    # Unsupported monitor override preserved below for review: {} ({})\n",
                    escape_onyx(name),
                    escape_onyx(&detail)
                ));
            }
        }
    }

    write_migrated(destination, &output, dry_run)?;
    let detail = format!(
        "mapped theme, workspace count, panel height, dock enablement/height and accent; monitor overrides preserved as comments"
    );
    Ok(detail)
}

fn migrate_widgets(
    original: &Path,
    destination_directory: &Path,
    dry_run: bool,
) -> Result<String, OnyxError> {
    let source = fs::read_to_string(original).map_err(|error| OnyxError::Io {
        path: original.display().to_string(),
        message: error.to_string(),
    })?;
    let value: toml::Value = toml::from_str(&source).map_err(|error| OnyxError::Parse {
        path: original.display().to_string(),
        line: 1,
        column: 1,
        message: format!("invalid TOML: {error}"),
    })?;
    let table = value.as_table().ok_or_else(|| OnyxError::Semantic {
        path: original.display().to_string(),
        message: "widget configuration must be a TOML table".into(),
    })?;
    if table.get("version").and_then(toml::Value::as_integer) != Some(1) {
        return Err(OnyxError::Semantic {
            path: original.display().to_string(),
            message: "unsupported widget configuration version".into(),
        });
    }
    let widgets = table
        .get("widgets")
        .and_then(toml::Value::as_array)
        .ok_or_else(|| OnyxError::Semantic {
            path: original.display().to_string(),
            message: "missing widgets array".into(),
        })?;

    let mut unsupported = Vec::new();
    let mut migrated_count = 0;
    for widget in widgets {
        let table = widget.as_table().ok_or_else(|| OnyxError::Semantic {
            path: original.display().to_string(),
            message: "each widget entry must be a TOML table".into(),
        })?;
        let id = table
            .get("id")
            .and_then(toml::Value::as_str)
            .unwrap_or("unnamed");
        let kind = table
            .get("kind")
            .and_then(toml::Value::as_str)
            .unwrap_or("unsupported");
        let mapped_kind = match kind {
            "clock" => "system.clock",
            "system" => "system.network",
            _ => {
                unsupported.push(format!("{id}: unsupported kind '{kind}'"));
                ""
            }
        };
        let mut output = String::from("import onyx-widgets\n\n");
        output.push_str(&format!("widget \"{}\":\n", escape_onyx(id)));
        if mapped_kind.is_empty() {
            output.push_str(&format!(
                "    # Unsupported widget kind preserved below: {}\n",
                escape_onyx(kind)
            ));
        } else {
            output.push_str("    display: (\n");
            output.push_str(&format!("        {}(),\n", mapped_kind));
            for (key, value) in table {
                if matches!(key.as_str(), "id" | "kind") {
                    continue;
                }
                output.push_str(&format!(
                    "        # Preserved source value: {} = {}\n",
                    escape_onyx(key),
                    escape_onyx(&value.to_string())
                ));
            }
            output.push_str("    )\n");
        }
        let safe_id = id
            .chars()
            .map(|ch| {
                if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_') {
                    ch
                } else {
                    '-'
                }
            })
            .collect::<String>();
        let safe_id = if safe_id.is_empty() {
            "widget".to_owned()
        } else {
            safe_id
        };
        write_migrated(
            &destination_directory.join(format!("{safe_id}.onyx")),
            &output,
            dry_run,
        )?;
        migrated_count += 1;
    }
    if unsupported.is_empty() {
        Ok(format!(
            "mapped {migrated_count} widget file(s); clock/system kinds map to ONYX calls; preserved unrecognized fields as comments"
        ))
    } else {
        Ok(format!(
            "mapped supported widgets; unsupported: {}",
            unsupported.join("; ")
        ))
    }
}

fn migrate_unsupported_copy(
    original: &Path,
    destination: &Path,
    dry_run: bool,
) -> Result<String, OnyxError> {
    let source = fs::read_to_string(original).map_err(|error| OnyxError::Io {
        path: original.display().to_string(),
        message: error.to_string(),
    })?;
    let rendered = format!(
        "# ONYX migration safety copy: original file was not parsed or converted.\n# Original: {}\n\n{}",
        escape_onyx(&original.display().to_string()),
        source
    );
    write_migrated(destination, &rendered, dry_run)?;
    Ok(
        "preserved original value as a migration safety copy; no behavior equivalent was invented"
            .into(),
    )
}

fn write_migrated(destination: &Path, contents: &str, dry_run: bool) -> Result<(), OnyxError> {
    if dry_run {
        return Ok(());
    }
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|error| OnyxError::Io {
            path: parent.display().to_string(),
            message: error.to_string(),
        })?;
    }
    let mut open = fs::OpenOptions::new();
    open.write(true).create_new(true);
    match open.open(destination) {
        Ok(mut file) => {
            use std::io::Write;
            file.write_all(contents.as_bytes())
                .map_err(|error| OnyxError::Io {
                    path: destination.display().to_string(),
                    message: error.to_string(),
                })?;
            Ok(())
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Err(OnyxError::Io {
            path: destination.display().to_string(),
            message: "refusing to overwrite existing migrated file".into(),
        }),
        Err(error) => Err(OnyxError::Io {
            path: destination.display().to_string(),
            message: error.to_string(),
        }),
    }
}

fn escape_onyx(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("onyx-language-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn dry_run_reports_supported_and_unsupported_files_without_writing() {
        let source = temp_dir("dry-run");
        fs::write(
            source.join("shell.toml"),
            r#"version = 1
theme = "classic-mono"
workspaces = 6
panel_height = 44
dock_enabled = true
dock_height = 64
accent = [100, 158, 255]
"#,
        )
        .unwrap();
        fs::write(
            source.join("widgets.toml"),
            r#"version = 1
[[widgets]]
id = "clock"
kind = "clock"
placement = "fixed"
"#,
        )
        .unwrap();
        fs::write(source.join("core.toml"), "[core]\nversion = 1\n").unwrap();

        let output = source.join("migrated-preview");
        let report = migrate_toml_directory(&source, &output, true).unwrap();
        assert_eq!(report.files.len(), 3);
        assert!(report.files.iter().all(|file| {
            matches!(
                file.status,
                MigrationStatus::Migrated | MigrationStatus::Unsupported
            )
        }));
        assert!(!output.exists());
        let _ = fs::remove_dir_all(source);
    }

    #[test]
    fn migration_creates_source_copies_and_refuses_overwrite() {
        let temp = temp_dir("copies");
        fs::write(
            temp.join("shell.toml"),
            r#"version = 1
theme = "ruby"
workspaces = 4
panel_height = 40
dock_enabled = false
dock_height = 52
accent = [200, 80, 90]
"#,
        )
        .unwrap();
        let output = temp.join("migrated");
        let report = migrate_toml_directory(&temp, &output, false).unwrap();
        assert_eq!(report.files.len(), 1);
        let desktop = output.join("desktop.onyx");
        assert!(desktop.is_file());
        let source = fs::read_to_string(desktop).unwrap();
        assert!(source.contains("theme: \"ruby\""));
        assert!(source.contains("workspaces: 4"));

        let second = migrate_toml_directory(&temp, &output, false).unwrap();
        assert_eq!(second.files[0].status, MigrationStatus::Unsupported);
        let _ = fs::remove_dir_all(temp);
    }

    #[test]
    fn unsupported_toml_copy_does_not_claim_migrated_status() {
        let temp = temp_dir("unsupported");
        fs::write(
            temp.join("wallpaper.toml"),
            "version = 1\nbackend = \"swww\"\n",
        )
        .unwrap();
        let output = temp.join("migrated");
        let report = migrate_toml_directory(&temp, &output, false).unwrap();
        assert_eq!(report.files.len(), 1);
        assert_eq!(report.files[0].status, MigrationStatus::Unsupported);
        assert!(output.join("migration/wallpaper.toml").is_file());
        let _ = fs::remove_dir_all(temp);
    }
}

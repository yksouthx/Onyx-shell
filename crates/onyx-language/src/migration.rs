use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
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

    let lucid_defaults = source.join("defaults");
    if lucid_defaults.is_dir() {
        for name in [
            "prefs.json",
            "widgets.json",
            "wallpaper.json",
            "blur.json",
            "keys-state.json",
            "moji-config.json",
        ] {
            let original = lucid_defaults.join(name);
            if !original.is_file() {
                continue;
            }
            if name == "prefs.json" {
                if source.join("shell.toml").is_file() {
                    let destination = output.join("migration/lucid-prefs.json");
                    let result = migrate_unsupported_copy(&original, &destination, dry_run);
                    files.push(report_for(&original, result, destination));
                } else {
                    let destination = output.join("desktop.onyx");
                    let result = migrate_json_prefs(&original, &destination, dry_run);
                    files.push(report_for(&original, result, destination));
                }
            } else {
                let destination = output.join(format!("migration/lucid-defaults/{name}"));
                let result = migrate_unsupported_copy(&original, &destination, dry_run);
                files.push(report_for(&original, result, destination));
            }
        }
    }
    let lucid_keybinds = source.join("support/hypr/keybinds.json");
    if lucid_keybinds.is_file() {
        let destination = output.join("lucid-keybinds.onyx");
        let result = migrate_lucid_keybinds(&lucid_keybinds, &destination, dry_run);
        files.push(report_for(&lucid_keybinds, result, destination));
    }
    let hypr_modules = source.join("support/hypr/modules");
    if hypr_modules.is_dir() {
        let names = [
            "windowrules.lua",
            "layerrules.lua",
            "animations.lua",
            "input.lua",
            "gestures.lua",
            "monitors.lua",
            "startup.lua",
            "autostart.lua",
            "env.lua",
            "decorations.lua",
            "layout.lua",
            "misc.lua",
            "plugins.lua",
            "specials.lua",
        ];
        for name in names {
            let original = hypr_modules.join(name);
            if original.is_file() {
                let stem = name.trim_end_matches(".lua");
                let destination = output.join("lucid-hypr").join(format!("{stem}.onyx"));
                let result = migrate_lucid_lua_review(&original, &destination, dry_run);
                files.push(report_for(&original, result, destination));
            }
        }
    }
    let themes_root = source.join("support/lucid/themes");
    if themes_root.is_dir() {
        let entries = fs::read_dir(&themes_root).map_err(|error| OnyxError::Io {
            path: themes_root.display().to_string(),
            message: error.to_string(),
        })?;
        for entry in entries.flatten() {
            let name = entry.file_name();
            let theme_path = entry.path().join("quickshell.json");
            if theme_path.is_file() {
                let theme_name = name.to_string_lossy().to_string();
                let destination = output.join("themes").join(format!("{theme_name}.onyx"));
                let result = migrate_lucid_theme(&theme_path, &theme_name, &destination, dry_run);
                files.push(report_for(&theme_path, result, destination));
            }
        }
    }

    let known_exact = [
        "shell.toml",
        "widgets.toml",
        "core.toml",
        "components.toml",
        "wallpaper.toml",
    ];
    for entry in walkdir::WalkDir::new(source)
        .follow_links(false)
        .into_iter()
        .filter_map(|entry| entry.ok())
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let original = entry.path();
        let relative = original
            .strip_prefix(source)
            .unwrap_or(original)
            .to_string_lossy()
            .replace('\\', "/");
        if output.starts_with(source) && original.starts_with(output) {
            continue;
        }
        let extension = original
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or("");
        if !matches!(extension, "toml" | "json" | "yaml" | "yml") {
            continue;
        }
        if known_exact.iter().any(|name| relative == *name)
            || relative.starts_with("workspaces/")
            || relative == "defaults/prefs.json"
            || relative == "support/hypr/keybinds.json"
            || relative == "support/lucid/themes/nord/quickshell.json"
            || relative.starts_with("support/lucid/themes/")
        {
            continue;
        }
        if files
            .iter()
            .any(|file| file.original == original.display().to_string())
        {
            continue;
        }
        let destination = output.join("migration/discovered").join(relative);
        let result = migrate_unsupported_copy(original, &destination, dry_run);
        files.push(report_for(original, result, destination));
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

fn migrate_lucid_lua_review(
    original: &Path,
    destination: &Path,
    dry_run: bool,
) -> Result<String, OnyxError> {
    let source = fs::read_to_string(original).map_err(|error| OnyxError::Io {
        path: original.display().to_string(),
        message: error.to_string(),
    })?;
    let digest = format!("{:x}", Sha256::digest(source.as_bytes()));
    let stem = original
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("module");
    let mut output = String::new();
    output.push_str("import onyx-shell\n\n");
    output.push_str(&format!("integration \"lucid-hypr-{stem}\":\n"));
    output.push_str(&format!(
        "    source: \"{}\"\n",
        escape_onyx(&original.display().to_string())
    ));
    output.push_str(&format!("    source_sha256: \"{digest}\"\n"));
    output.push_str(&format!("    source_lines: {}\n", source.lines().count()));
    output.push_str("    status: \"unsupported\"\n");
    output.push_str("    review_required: true\n");
    output.push_str("    behavior: \"preserved_for_review_only\"\n");
    output.push_str("    # Original Lua behavior was not rewritten or executed.\n");
    write_migrated(destination, &output, dry_run)?;
    Ok("preserved original Lua behavior for review; no native ONYX semantics were invented".into())
}

fn migrate_lucid_theme(
    original: &Path,
    theme_name: &str,
    destination: &Path,
    dry_run: bool,
) -> Result<String, OnyxError> {
    let source = fs::read_to_string(original).map_err(|error| OnyxError::Io {
        path: original.display().to_string(),
        message: error.to_string(),
    })?;
    let value: serde_json::Value =
        serde_json::from_str(&source).map_err(|error| OnyxError::Parse {
            path: original.display().to_string(),
            line: error.line(),
            column: error.column(),
            message: format!("invalid JSON: {error}"),
        })?;
    let table = value.as_object().ok_or_else(|| OnyxError::Semantic {
        path: original.display().to_string(),
        message: "Lucid theme JSON must contain an object".into(),
    })?;

    let mut output = String::new();
    output.push_str("import onyx-theme\n\n");
    output.push_str(&format!("theme \"{}\":\n", escape_onyx(theme_name)));
    let mut keys = table.keys().cloned().collect::<Vec<_>>();
    keys.sort();
    for key in &keys {
        if !key
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-'))
        {
            continue;
        }
        let Some(value) = table[key].as_str() else {
            continue;
        };
        output.push_str(&format!("    {}: \"{}\"\n", key, escape_onyx(value)));
    }
    write_migrated(destination, &output, dry_run)?;
    Ok(format!("mapped {} Lucid theme token(s)", table.len()))
}

fn migrate_lucid_keybinds(
    original: &Path,
    destination: &Path,
    dry_run: bool,
) -> Result<String, OnyxError> {
    let source = fs::read_to_string(original).map_err(|error| OnyxError::Io {
        path: original.display().to_string(),
        message: error.to_string(),
    })?;
    let value: serde_json::Value =
        serde_json::from_str(&source).map_err(|error| OnyxError::Parse {
            path: original.display().to_string(),
            line: error.line(),
            column: error.column(),
            message: format!("invalid JSON: {error}"),
        })?;
    let binds = value
        .get("binds")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| OnyxError::Semantic {
            path: original.display().to_string(),
            message: "Lucid keybind JSON must contain a binds array".into(),
        })?;

    let mut output = String::from("import onyx-shell\n\nshortcuts \"lucid\":\n");
    let mut unsupported = 0usize;
    for bind in binds {
        let Some(table) = bind.as_object() else {
            unsupported += 1;
            continue;
        };
        let id = table
            .get("id")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("unnamed");
        let safe_id = id
            .chars()
            .map(|ch| {
                if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-') {
                    ch
                } else {
                    '-'
                }
            })
            .collect::<String>();
        let keys = table
            .get("keys")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        let bind_type = table
            .get("type")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("unsupported");
        let action = table
            .get("cmd")
            .and_then(serde_json::Value::as_str)
            .or_else(|| table.get("lua").and_then(serde_json::Value::as_str))
            .unwrap_or("");
        output.push_str(&format!(
            "    {}: (\n",
            if safe_id.is_empty() {
                "unnamed"
            } else {
                &safe_id
            }
        ));
        output.push_str(&format!("        keys: \"{}\",\n", escape_onyx(keys)));
        output.push_str(&format!("        type: \"{}\",\n", escape_onyx(bind_type)));
        if !action.is_empty() {
            output.push_str(&format!("        action: \"{}\"\n", escape_onyx(action)));
        } else {
            output.push_str("        action: \"unsupported\"\n");
            unsupported += 1;
        }
        output.push_str("    )\n");
    }
    write_migrated(destination, &output, dry_run)?;
    Ok(format!(
        "mapped {} Lucid keybind entries; {} entries lacked a representable action",
        binds.len(),
        unsupported
    ))
}

fn migrate_json_prefs(
    original: &Path,
    destination: &Path,
    dry_run: bool,
) -> Result<String, OnyxError> {
    let source = fs::read_to_string(original).map_err(|error| OnyxError::Io {
        path: original.display().to_string(),
        message: error.to_string(),
    })?;
    let value: serde_json::Value =
        serde_json::from_str(&source).map_err(|error| OnyxError::Parse {
            path: original.display().to_string(),
            line: error.line(),
            column: error.column(),
            message: format!("invalid JSON: {error}"),
        })?;
    let table = value.as_object().ok_or_else(|| OnyxError::Semantic {
        path: original.display().to_string(),
        message: "Lucid prefs JSON must contain an object".into(),
    })?;

    let bar_height = table
        .get("barHeight")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(44);
    let dock_enabled = table
        .get("dockEnabled")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(true);
    let dock_height = table
        .get("dockHeight")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(64);
    let theme_colour = table
        .get("themeColour")
        .and_then(serde_json::Value::as_str)
        .and_then(parse_hex_rgb)
        .unwrap_or([100, 158, 255]);

    let mut output = String::new();
    output.push_str("import onyx-shell\nimport onyx-widgets\nimport onyx-theme\n\n");
    output.push_str("desktop \"main\":\n");
    output.push_str("    theme: \"classic-mono\"\n");
    output.push_str("    appearance: (\n");
    output.push_str("        animations: true,\n");
    output.push_str("        blur: true,\n");
    output.push_str("        transparency: true\n");
    output.push_str("    )\n");
    output.push_str("    bar \"top\":\n");
    output.push_str("        position: \"top\"\n");
    output.push_str(&format!("        height: {bar_height}\n"));
    output.push_str("        spacing: 12\n");
    output.push_str("    dock \"main\":\n");
    output.push_str("        position: \"bottom\"\n");
    output.push_str("        alignment: \"center\"\n");
    output.push_str(&format!("        floating: {dock_enabled}\n"));
    output.push_str("        appearance: (\n");
    output.push_str(&format!("            height: {dock_height},\n"));
    output.push_str(&format!(
        "            accent: ({}, {}, {})\n",
        theme_colour[0], theme_colour[1], theme_colour[2]
    ));
    output.push_str("        )\n");

    let preserved = [
        "barLayout",
        "fontFamily",
        "barStyle",
        "dockStyle",
        "mediaStyle",
        "systemBlocks",
        "notificationsStyle",
    ];
    for key in preserved {
        if let Some(value) = table.get(key) {
            output.push_str(&format!(
                "    # Lucid preference preserved for review: {} = {}\n",
                escape_onyx(key),
                escape_onyx(&value.to_string())
            ));
        }
    }

    write_migrated(destination, &output, dry_run)?;
    Ok("mapped Lucid bar/dock height, dock enablement and theme accent; preserved layout/style preferences as comments".into())
}

fn parse_hex_rgb(value: &str) -> Option<[u8; 3]> {
    let hex = value.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    Some([
        u8::from_str_radix(&hex[0..2], 16).ok()?,
        u8::from_str_radix(&hex[2..4], 16).ok()?,
        u8::from_str_radix(&hex[4..6], 16).ok()?,
    ])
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

    #[test]
    fn lucid_prefs_json_maps_supported_values() {
        let temp = temp_dir("lucid-prefs");
        fs::create_dir(temp.join("defaults")).unwrap();
        fs::write(
            temp.join("defaults/prefs.json"),
            concat!(
                "{",
                "\"barHeight\":38,",
                "\"dockEnabled\":false,",
                "\"dockHeight\":52,",
                "\"themeColour\":\"#6750a4\",",
                "\"barLayout\":\"{\\\"left\\\":[\\\"workspaces\\\"]}\",",
                "\"fontFamily\":\"Google Sans\"",
                "}"
            ),
        )
        .unwrap();
        let output = temp.join("migrated");
        let report = migrate_toml_directory(&temp, &output, false).unwrap();
        assert_eq!(report.files.len(), 1);
        assert_eq!(report.files[0].status, MigrationStatus::Migrated);
        let desktop = fs::read_to_string(output.join("desktop.onyx")).unwrap();
        assert!(desktop.contains("height: 38"));
        assert!(desktop.contains("floating: false"));
        assert!(desktop.contains("height: 52"));
        assert!(desktop.contains("103, 80, 164"));
        assert!(desktop.contains("Lucid preference preserved"));
        let _ = fs::remove_dir_all(temp);
    }

    #[test]
    fn lucid_lua_modules_are_preserved_as_unsupported_review_sources() {
        let temp = temp_dir("lucid-lua");
        fs::create_dir_all(temp.join("support/hypr/modules")).unwrap();
        fs::write(
            temp.join("support/hypr/modules/animations.lua"),
            "hl.animation({ leaf = \"global\", enabled = true })\n",
        )
        .unwrap();
        let output = temp.join("migrated");
        let report = migrate_toml_directory(&temp, &output, false).unwrap();
        assert!(report.files.iter().any(|file| {
            matches!(file.status, MigrationStatus::Unsupported)
                && file.original.ends_with("animations.lua")
        }));
        let review = fs::read_to_string(output.join("lucid-hypr/animations.onyx")).unwrap();
        assert!(review.contains("status: \"unsupported\""));
        assert!(review.contains("review_required: true"));
        let _ = fs::remove_dir_all(temp);
    }

    #[test]
    fn lucid_theme_json_maps_named_tokens() {
        let temp = temp_dir("lucid-theme");
        fs::create_dir_all(temp.join("support/lucid/themes/nord")).unwrap();
        fs::write(
            temp.join("support/lucid/themes/nord/quickshell.json"),
            concat!(
                "{\"source_color\":\"#88c0d0\",",
                "\"primary\":\"#88c0d0\",",
                "\"surface\":\"#232831\"}"
            ),
        )
        .unwrap();
        let output = temp.join("migrated");
        let report = migrate_toml_directory(&temp, &output, false).unwrap();
        assert!(report.files.iter().any(|file| {
            matches!(file.status, MigrationStatus::Migrated)
                && file.original.ends_with("quickshell.json")
        }));
        let theme = fs::read_to_string(output.join("themes/nord.onyx")).unwrap();
        assert!(theme.contains("theme \"nord\":"));
        assert!(theme.contains("primary: \"#88c0d0\""));
        let _ = fs::remove_dir_all(temp);
    }

    #[test]
    fn lucid_keybind_json_maps_named_shortcuts() {
        let temp = temp_dir("lucid-keybinds");
        fs::create_dir_all(temp.join("support/hypr")).unwrap();
        fs::write(
            temp.join("support/hypr/keybinds.json"),
            concat!(
                "{\"binds\":[",
                "{\"id\":\"launcher\",\"keys\":\"SUPER + Super_L\",\"desc\":\"Launcher\",\"type\":\"exec\",\"cmd\":\"qs ipc call launcher toggle\"}",
                "]}"
            ),
        )
        .unwrap();
        let output = temp.join("migrated");
        let report = migrate_toml_directory(&temp, &output, false).unwrap();
        assert_eq!(report.files.len(), 1);
        assert_eq!(report.files[0].status, MigrationStatus::Migrated);
        let shortcuts = fs::read_to_string(output.join("lucid-keybinds.onyx")).unwrap();
        assert!(shortcuts.contains("shortcuts \"lucid\":"));
        assert!(shortcuts.contains("launcher: ("));
        assert!(shortcuts.contains("keys: \"SUPER + Super_L\""));
        assert!(shortcuts.contains("qs ipc call launcher toggle"));
        let _ = fs::remove_dir_all(temp);
    }

    #[test]
    fn discovers_and_safety_copies_unknown_yaml_and_json() {
        let temp = temp_dir("discovery");
        fs::create_dir_all(temp.join("nested")).unwrap();
        fs::write(temp.join("nested/app.yaml"), "enabled: true\n").unwrap();
        fs::write(temp.join("nested/app.json"), "{\"enabled\":true}\n").unwrap();
        let output = temp.join("migrated");
        let report = migrate_toml_directory(&temp, &output, false).unwrap();
        assert!(report.files.len() >= 2);
        assert!(
            report
                .files
                .iter()
                .all(|file| { matches!(file.status, MigrationStatus::Unsupported) })
        );
        assert!(
            output
                .join("migration/discovered/nested/app.yaml")
                .is_file()
        );
        assert!(
            output
                .join("migration/discovered/nested/app.json")
                .is_file()
        );
        let _ = fs::remove_dir_all(temp);
    }
}

use onyx_core::config::config_dir;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

pub const MAX_WORKSPACES: u32 = 12;
const MAX_CONFIG_BYTES: u64 = 1024 * 1024;
const MAX_WIDGETS: usize = 64;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ShellConfig {
    pub version: u32,
    pub theme: String,
    pub workspaces: u32,
    pub panel_height: u32,
    pub dock_enabled: bool,
    pub dock_height: u32,
    pub app_catalog_limit: usize,
    pub pinned_apps: Vec<String>,
    pub accent: [u8; 3],
    pub monitors: BTreeMap<String, MonitorConfig>,
    #[serde(skip)]
    pub widgets: Vec<WidgetConfig>,
}

impl Default for ShellConfig {
    fn default() -> Self {
        Self {
            version: 1,
            theme: "classic-mono".into(),
            workspaces: 6,
            panel_height: 44,
            dock_enabled: true,
            dock_height: 64,
            app_catalog_limit: 12,
            pinned_apps: Vec::new(),
            accent: [100, 158, 255],
            monitors: BTreeMap::new(),
            widgets: Vec::new(),
        }
    }
}

impl ShellConfig {
    pub fn load_user() -> Result<Self, String> {
        let root = config_dir();
        let mut config = match root.join("desktop.onyx").exists() {
            true => Self::load_onyx_from(&root.join("desktop.onyx"))?,
            false => Self::load_from(&root.join("shell.toml"))?,
        };
        let widgets = root.join("widgets.onyx");
        config.widgets = if widgets.exists() {
            load_widgets_from(&widgets)?
        } else {
            load_widgets_from(&root.join("widgets.toml"))?
        };
        config.validate()?;
        Ok(config)
    }

    pub fn load_onyx_from(path: &Path) -> Result<Self, String> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let document =
            onyx_language::parse_config_file(path).map_err(|error| format!("{error}"))?;
        onyx_language::validate_config(&document, &path.display().to_string())
            .map_err(|error| format!("{error}"))?;
        let document = onyx_language::resolve_variables(&document, &path.display().to_string())
            .map_err(|error| format!("{error}"))?;

        let mut config = Self::default();
        let Some(desktop) = document
            .declarations
            .iter()
            .find(|block| block.kind == "desktop")
        else {
            return Err(format!("{}: missing desktop declaration", path.display()));
        };

        if let Some(onyx_language::ConfigValue::String(theme)) = desktop.properties.get("theme") {
            config.theme = theme.clone();
        }
        if let Some(onyx_language::ConfigValue::Number(workspaces)) =
            desktop.properties.get("workspaces")
        {
            if workspaces.fract() != 0.0 {
                return Err(format!("{}: workspaces must be an integer", path.display()));
            }
            config.workspaces = *workspaces as u32;
        }
        if let Some(onyx_language::ConfigValue::Number(limit)) =
            desktop.properties.get("app_catalog_limit")
        {
            if limit.fract() == 0.0 {
                config.app_catalog_limit = *limit as usize;
            }
        }
        if let Some(onyx_language::ConfigValue::Array(accent)) = desktop.properties.get("accent") {
            let components = accent
                .iter()
                .map(|value| match value {
                    onyx_language::ConfigValue::Number(value)
                        if value.fract() == 0.0 && (0.0..=255.0).contains(value) =>
                    {
                        Some(*value as u8)
                    }
                    _ => None,
                })
                .collect::<Option<Vec<_>>>();
            if let Some(components) = components
                && components.len() == 3
            {
                config.accent = [components[0], components[1], components[2]];
            }
        }
        if let Some(onyx_language::ConfigValue::Object(appearance)) =
            desktop.properties.get("appearance")
            && let Some(onyx_language::ConfigValue::Number(corner_radius)) =
                appearance.get("corner_radius")
        {
            let _: f64 = *corner_radius;
        }

        if let Some(bar) = desktop.children.iter().find(|block| block.kind == "bar") {
            if let Some(onyx_language::ConfigValue::Number(height)) = bar.properties.get("height") {
                if height.fract() != 0.0 {
                    return Err(format!("{}: bar height must be an integer", path.display()));
                }
                config.panel_height = *height as u32;
            }
        }
        if let Some(dock) = desktop.children.iter().find(|block| block.kind == "dock") {
            if let Some(onyx_language::ConfigValue::Bool(floating)) =
                dock.properties.get("floating")
            {
                config.dock_enabled = *floating;
            }
            if let Some(onyx_language::ConfigValue::Object(appearance)) =
                dock.properties.get("appearance")
            {
                if let Some(onyx_language::ConfigValue::Number(height)) = appearance.get("height") {
                    if height.fract() != 0.0 {
                        return Err(format!(
                            "{}: dock height must be an integer",
                            path.display()
                        ));
                    }
                    config.dock_height = *height as u32;
                }
                if let Some(onyx_language::ConfigValue::Array(accent)) = appearance.get("accent") {
                    let components = accent
                        .iter()
                        .map(|value| match value {
                            onyx_language::ConfigValue::Number(value)
                                if value.fract() == 0.0 && (0.0..=255.0).contains(value) =>
                            {
                                Some(*value as u8)
                            }
                            _ => None,
                        })
                        .collect::<Option<Vec<_>>>();
                    if let Some(components) = components
                        && components.len() == 3
                    {
                        config.accent = [components[0], components[1], components[2]];
                    }
                }
            }
        }
        config.validate()?;
        Ok(config)
    }

    pub fn load_from(path: &Path) -> Result<Self, String> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let metadata =
            fs::metadata(path).map_err(|error| format!("{}: {error}", path.display()))?;
        if metadata.len() > MAX_CONFIG_BYTES {
            return Err(format!(
                "{} exceeds the 1 MiB shell configuration limit",
                path.display()
            ));
        }
        let source =
            fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let config: Self =
            toml::from_str(&source).map_err(|error| format!("{}: {error}", path.display()))?;
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err(format!(
                "unsupported shell configuration version {}",
                self.version
            ));
        }
        if onyx_design::Theme::parse(&self.theme).is_none() {
            return Err(format!("unsupported theme '{}'", self.theme));
        }
        if !(1..=MAX_WORKSPACES).contains(&self.workspaces) {
            return Err(format!("workspaces must be between 1 and {MAX_WORKSPACES}"));
        }
        validate_panel_height(self.panel_height)?;
        validate_dock_height(self.dock_height)?;
        if !(1..=100).contains(&self.app_catalog_limit) {
            return Err("app_catalog_limit must be between 1 and 100".into());
        }
        validate_pinned_apps(&self.pinned_apps)?;
        validate_widgets(&self.widgets, self.workspaces)?;
        for (name, monitor) in &self.monitors {
            if name.trim().is_empty() {
                return Err("monitor override names cannot be empty".into());
            }
            if let Some(height) = monitor.panel_height {
                validate_panel_height(height)?;
            }
            if let Some(height) = monitor.dock_height {
                validate_dock_height(height)?;
            }
            if let Some(apps) = &monitor.pinned_apps {
                validate_pinned_apps(apps)?;
            }
        }
        Ok(())
    }

    pub fn height_for(&self, monitor: &str) -> u32 {
        self.monitors
            .get(monitor)
            .and_then(|value| value.panel_height)
            .unwrap_or(self.panel_height)
    }

    pub fn pinned_for<'a>(&'a self, monitor: &str) -> &'a [String] {
        self.monitors
            .get(monitor)
            .and_then(|value| value.pinned_apps.as_deref())
            .unwrap_or(&self.pinned_apps)
    }

    pub fn dock_enabled_for(&self, monitor: &str) -> bool {
        self.monitors
            .get(monitor)
            .and_then(|value| value.dock_enabled)
            .unwrap_or(self.dock_enabled)
    }

    pub fn dock_height_for(&self, monitor: &str) -> u32 {
        self.monitors
            .get(monitor)
            .and_then(|value| value.dock_height)
            .unwrap_or(self.dock_height)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetKind {
    Clock,
    System,
    Media,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PlacementMode {
    #[default]
    Fixed,
    Adaptive,
    Anchored,
    Reactive,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct WidgetConfig {
    pub id: String,
    pub kind: WidgetKind,
    pub enabled: bool,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub monitor: Option<String>,
    pub workspace: Option<u32>,
    pub z_order: i32,
    pub placement: PlacementMode,
    pub anchor: Option<String>,
    pub refresh_ms: u32,
    pub seconds: bool,
}

impl Default for WidgetConfig {
    fn default() -> Self {
        Self {
            id: String::new(),
            kind: WidgetKind::Clock,
            enabled: true,
            x: 32,
            y: 80,
            width: 240,
            height: 112,
            monitor: None,
            workspace: None,
            z_order: 0,
            placement: PlacementMode::Fixed,
            anchor: None,
            refresh_ms: 30_000,
            seconds: false,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct WidgetDocument {
    version: u32,
    #[serde(default)]
    widgets: Vec<WidgetConfig>,
}

pub fn load_widgets_from(path: &Path) -> Result<Vec<WidgetConfig>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let metadata = fs::metadata(path).map_err(|error| format!("{}: {error}", path.display()))?;
    if metadata.len() > MAX_CONFIG_BYTES {
        return Err(format!(
            "{} exceeds the 1 MiB widget configuration limit",
            path.display()
        ));
    }
    let source =
        fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    if path
        .extension()
        .is_some_and(|extension| extension == "onyx")
    {
        let document =
            onyx_language::parse_config_file(path).map_err(|error| format!("{error}"))?;
        onyx_language::validate_config(&document, &path.display().to_string())
            .map_err(|error| format!("{error}"))?;
        let mut widgets = Vec::new();
        for declaration in document
            .declarations
            .iter()
            .filter(|declaration| declaration.kind == "widget")
        {
            let mut widget = WidgetConfig {
                id: declaration.name.clone(),
                ..WidgetConfig::default()
            };
            for (key, value) in &declaration.properties {
                match (key.as_str(), value) {
                    ("enabled", onyx_language::ConfigValue::Bool(value)) => widget.enabled = *value,
                    ("x", onyx_language::ConfigValue::Number(value)) if value.fract() == 0.0 => {
                        widget.x = *value as i32
                    }
                    ("y", onyx_language::ConfigValue::Number(value)) if value.fract() == 0.0 => {
                        widget.y = *value as i32
                    }
                    ("width", onyx_language::ConfigValue::Number(value))
                        if value.fract() == 0.0 =>
                    {
                        widget.width = *value as u32
                    }
                    ("height", onyx_language::ConfigValue::Number(value))
                        if value.fract() == 0.0 =>
                    {
                        widget.height = *value as u32
                    }
                    ("refresh_ms", onyx_language::ConfigValue::Number(value))
                        if value.fract() == 0.0 =>
                    {
                        widget.refresh_ms = *value as u32
                    }
                    ("z_order", onyx_language::ConfigValue::Number(value))
                        if value.fract() == 0.0 =>
                    {
                        widget.z_order = *value as i32
                    }
                    ("seconds", onyx_language::ConfigValue::Bool(value)) => widget.seconds = *value,
                    ("kind", onyx_language::ConfigValue::String(value)) => match value.as_str() {
                        "clock" => widget.kind = WidgetKind::Clock,
                        "system" => widget.kind = WidgetKind::System,
                        "media" => widget.kind = WidgetKind::Media,
                        _ => {
                            return Err(format!(
                                "{}: unsupported widget kind '{}'",
                                path.display(),
                                value
                            ));
                        }
                    },
                    ("placement", onyx_language::ConfigValue::String(value)) => {
                        widget.placement = match value.as_str() {
                            "fixed" => PlacementMode::Fixed,
                            "adaptive" => PlacementMode::Adaptive,
                            "anchored" => PlacementMode::Anchored,
                            "reactive" => PlacementMode::Reactive,
                            _ => {
                                return Err(format!(
                                    "{}: unsupported placement '{}'",
                                    path.display(),
                                    value
                                ));
                            }
                        }
                    }
                    ("monitor", onyx_language::ConfigValue::String(value)) => {
                        widget.monitor = Some(value.clone())
                    }
                    ("anchor", onyx_language::ConfigValue::String(value)) => {
                        widget.anchor = Some(value.clone())
                    }
                    ("workspace", onyx_language::ConfigValue::Number(value))
                        if value.fract() == 0.0 =>
                    {
                        widget.workspace = Some(*value as u32)
                    }
                    _ => {
                        return Err(format!(
                            "{}: unsupported or invalid widget property '{}'",
                            path.display(),
                            key
                        ));
                    }
                }
            }
            widgets.push(widget);
        }
        validate_widgets(&widgets, MAX_WORKSPACES)?;
        return Ok(widgets);
    }
    let document: WidgetDocument =
        toml::from_str(&source).map_err(|error| format!("{}: {error}", path.display()))?;
    if document.version != 1 {
        return Err(format!(
            "unsupported widget configuration version {}",
            document.version
        ));
    }
    validate_widgets(&document.widgets, MAX_WORKSPACES)?;
    Ok(document.widgets)
}

pub fn save_shell_to(path: &Path, config: &ShellConfig) -> Result<(), String> {
    config.validate()?;
    let accent = config.accent;
    let encoded = format!(
        "import onyx-shell\nimport onyx-widgets\nimport onyx-theme\n\ndesktop \"main\":\n    theme: \"{}\"\n    workspaces: {}\n    app_catalog_limit: {}\n    accent: [{accent0}, {accent1}, {accent2}]\n    bar \"top\":\n        position: \"top\"\n        height: {}\n    dock \"main\":\n        floating: {}\n        appearance: (\n            height: {}\n            accent: [{accent0}, {accent1}, {accent2}]\n        )\n",
        config.theme,
        config.workspaces,
        config.app_catalog_limit,
        config.panel_height,
        config.dock_enabled,
        config.dock_height,
        accent0 = accent[0],
        accent1 = accent[1],
        accent2 = accent[2]
    );
    let parent = path
        .parent()
        .ok_or_else(|| format!("{} has no parent directory", path.display()))?;
    fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    let temporary = parent.join(format!(
        ".{}.{}.tmp",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("desktop.onyx"),
        std::process::id()
    ));
    let write_result = write_private_file(&temporary, encoded.as_bytes())
        .and_then(|_| fs::rename(&temporary, path).map_err(|error| error.to_string()));
    if write_result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    write_result.map_err(|error| format!("{}: {error}", path.display()))
}

pub fn save_widgets_to(path: &Path, widgets: &[WidgetConfig]) -> Result<(), String> {
    validate_widgets(widgets, MAX_WORKSPACES)?;
    let mut encoded = String::from("import onyx-widgets\n\n");
    for widget in widgets {
        let kind = match widget.kind {
            WidgetKind::Clock => "clock",
            WidgetKind::System => "system",
            WidgetKind::Media => "media",
        };
        let placement = match widget.placement {
            PlacementMode::Fixed => "fixed",
            PlacementMode::Adaptive => "adaptive",
            PlacementMode::Anchored => "anchored",
            PlacementMode::Reactive => "reactive",
        };
        encoded.push_str(&format!(
            "widget \"{}\":\n    kind: \"{}\"\n    enabled: {}\n    x: {}\n    y: {}\n    width: {}\n    height: {}\n    placement: \"{}\"\n    refresh_ms: {}\n    z_order: {}\n    seconds: {}\n",
            widget.id, kind, widget.enabled, widget.x, widget.y, widget.width,
            widget.height, placement, widget.refresh_ms, widget.z_order, widget.seconds
        ));
        if let Some(monitor) = &widget.monitor {
            encoded.push_str(&format!("    monitor: \"{}\"\n", monitor));
        }
        if let Some(workspace) = widget.workspace {
            encoded.push_str(&format!("    workspace: {}\n", workspace));
        }
        if let Some(anchor) = &widget.anchor {
            encoded.push_str(&format!("    anchor: \"{}\"\n", anchor));
        }
        encoded.push('\n');
    }
    let parent = path
        .parent()
        .ok_or_else(|| format!("{} has no parent directory", path.display()))?;
    fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    let temporary = parent.join(format!(
        ".{}.{}.tmp",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("widgets.onyx"),
        std::process::id()
    ));
    let write_result = write_private_file(&temporary, encoded.as_bytes())
        .and_then(|_| fs::rename(&temporary, path).map_err(|error| error.to_string()));
    if write_result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    write_result.map_err(|error| format!("{}: {error}", path.display()))
}

#[cfg(unix)]
fn write_private_file(path: &Path, contents: &[u8]) -> Result<(), String> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| error.to_string())?;
    file.write_all(contents)
        .map_err(|error| error.to_string())?;
    file.sync_all().map_err(|error| error.to_string())
}

#[cfg(not(unix))]
fn write_private_file(path: &Path, contents: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| error.to_string())?;
    file.write_all(contents)
        .map_err(|error| error.to_string())?;
    file.sync_all().map_err(|error| error.to_string())
}

fn validate_widgets(widgets: &[WidgetConfig], workspace_count: u32) -> Result<(), String> {
    if widgets.len() > MAX_WIDGETS {
        return Err(format!(
            "widgets can contain at most {MAX_WIDGETS} instances"
        ));
    }
    let mut ids = std::collections::BTreeSet::new();
    for widget in widgets {
        if widget.id.is_empty()
            || widget.id.len() > 64
            || !widget
                .id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        {
            return Err(format!(
                "widget ID '{}' must use 1–64 ASCII letters, numbers, '-' or '_'",
                widget.id
            ));
        }
        if !ids.insert(&widget.id) {
            return Err(format!("duplicate widget ID '{}'", widget.id));
        }
        if !(80..=1024).contains(&widget.width) || !(64..=768).contains(&widget.height) {
            return Err(format!(
                "widget '{}' dimensions are outside the supported range",
                widget.id
            ));
        }
        if widget.x < 0 || widget.y < 0 {
            return Err(format!(
                "widget '{}' position cannot be negative",
                widget.id
            ));
        }
        if widget
            .monitor
            .as_deref()
            .is_some_and(|name| name.trim().is_empty())
        {
            return Err(format!(
                "widget '{}' monitor name cannot be empty",
                widget.id
            ));
        }
        if widget
            .workspace
            .is_some_and(|workspace| !(1..=workspace_count).contains(&workspace))
        {
            return Err(format!(
                "widget '{}' workspace is outside the configured range",
                widget.id
            ));
        }
        if !(1_000..=60_000).contains(&widget.refresh_ms) {
            return Err(format!(
                "widget '{}' refresh_ms must be between 1000 and 60000",
                widget.id
            ));
        }
        if widget.placement == PlacementMode::Anchored
            && widget.anchor.as_deref().is_none_or(str::is_empty)
        {
            return Err(format!(
                "widget '{}' needs an anchor when placement is anchored",
                widget.id
            ));
        }
        if widget.placement != PlacementMode::Fixed {
            return Err(format!(
                "widget '{}' uses a placement mode that is not implemented yet",
                widget.id
            ));
        }
    }
    Ok(())
}

fn validate_panel_height(height: u32) -> Result<(), String> {
    if !(32..=96).contains(&height) {
        return Err("panel_height must be between 32 and 96".into());
    }
    Ok(())
}

fn validate_dock_height(height: u32) -> Result<(), String> {
    if !(40..=112).contains(&height) {
        return Err("dock_height must be between 40 and 112".into());
    }
    Ok(())
}

fn validate_pinned_apps(apps: &[String]) -> Result<(), String> {
    if apps.len() > 12 {
        return Err("pinned_apps can contain at most 12 application IDs".into());
    }
    if apps.iter().any(|id| id.trim().is_empty()) {
        return Err("pinned application IDs cannot be empty".into());
    }
    Ok(())
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MonitorConfig {
    pub panel_height: Option<u32>,
    pub dock_enabled: Option<bool>,
    pub dock_height: Option<u32>,
    pub pinned_apps: Option<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComponentStatus {
    Stopped,
    Starting,
    Active,
    Suspended,
    Resuming,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentTile {
    pub id: String,
    pub status: ComponentStatus,
    pub error_code: Option<u32>,
}

impl ComponentTile {
    pub fn failed(id: impl Into<String>, error_code: u32) -> Self {
        Self {
            id: id.into(),
            status: ComponentStatus::Failed,
            error_code: Some(error_code),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionedComponent {
    pub id: String,
    pub x: i32,
    pub y: i32,
}

pub fn visual_order(components: &mut [PositionedComponent]) {
    components
        .sort_by(|left, right| (left.x, left.y, &left.id).cmp(&(right.x, right.y, &right.id)));
}

pub fn pulse_socket_path() -> PathBuf {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            use std::os::unix::fs::MetadataExt;
            let uid = fs::metadata("/proc/self")
                .map(|metadata| metadata.uid())
                .unwrap_or_default();
            PathBuf::from(format!("/run/user/{uid}"))
        });
    runtime.join("onyx/pulse.sock")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_validate_and_parse_the_project_example() {
        ShellConfig::default().validate().unwrap();
        let directory = tempfile::tempdir().unwrap();
        let desktop = directory.path().join("desktop.onyx");
        fs::write(&desktop, include_str!("../../../configs/desktop.onyx")).unwrap();
        let parsed = ShellConfig::load_onyx_from(&desktop).unwrap();
        parsed.validate().unwrap();
        assert_eq!(parsed.workspaces, 6);
        assert_eq!(parsed.dock_height, 64);
        let widget_path = directory.path().join("widgets.onyx");
        fs::write(&widget_path, include_str!("../../../configs/widgets.onyx")).unwrap();
        let widgets = load_widgets_from(&widget_path).unwrap();
        validate_widgets(&widgets, parsed.workspaces).unwrap();
        assert_eq!(widgets.len(), 2);
    }

    #[test]
    fn loads_supported_shell_values_from_onyx_source() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("desktop.onyx");
        fs::write(
            &path,
            r#"import onyx-shell

desktop "main":
    theme: "ruby"
    workspaces: 4
    bar "top":
        position: "top"
        height: 40
    dock "main":
        floating: false
        appearance: (
            height: 52,
            accent: (200, 80, 90)
        )
"#,
        )
        .unwrap();

        let config = ShellConfig::load_onyx_from(&path).unwrap();
        assert_eq!(config.theme, "ruby");
        assert_eq!(config.workspaces, 4);
        assert_eq!(config.panel_height, 40);
        assert!(!config.dock_enabled);
        assert_eq!(config.dock_height, 52);
        assert_eq!(config.accent, [200, 80, 90]);
    }

    #[test]
    fn rejects_invalid_workspace_and_empty_pinned_ids() {
        let mut config = ShellConfig::default();
        config.workspaces = MAX_WORKSPACES + 1;
        assert!(config.validate().is_err());
        config.workspaces = 6;
        config.dock_height = 39;
        assert!(config.validate().is_err());
        config.dock_height = 64;
        config.pinned_apps.push("  ".into());
        assert!(config.validate().is_err());
    }

    #[test]
    fn monitor_overrides_are_validated_and_applied() {
        let mut config = ShellConfig::default();
        config.monitors.insert(
            "DP-1".into(),
            MonitorConfig {
                panel_height: Some(48),
                dock_enabled: Some(false),
                dock_height: Some(72),
                pinned_apps: Some(vec!["org.example.Editor".into()]),
            },
        );
        config.validate().unwrap();
        assert_eq!(config.height_for("DP-1"), 48);
        assert!(!config.dock_enabled_for("DP-1"));
        assert_eq!(config.dock_height_for("DP-1"), 72);
        assert_eq!(config.pinned_for("DP-1"), &["org.example.Editor"]);
    }

    #[test]
    fn visual_order_is_stable_for_ties() {
        let mut items = vec![
            PositionedComponent {
                id: "z".into(),
                x: 10,
                y: 1,
            },
            PositionedComponent {
                id: "b".into(),
                x: 2,
                y: 1,
            },
            PositionedComponent {
                id: "a".into(),
                x: 2,
                y: 1,
            },
        ];
        visual_order(&mut items);
        assert_eq!(
            items
                .iter()
                .map(|item| item.id.as_str())
                .collect::<Vec<_>>(),
            ["a", "b", "z"]
        );
    }

    #[test]
    fn failed_tiles_keep_their_component_and_error_code() {
        assert_eq!(
            ComponentTile::failed("weather", 3),
            ComponentTile {
                id: "weather".into(),
                status: ComponentStatus::Failed,
                error_code: Some(3),
            }
        );
    }

    #[test]
    fn widget_document_round_trips_and_rejects_duplicate_ids() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("widgets.onyx");
        let widgets = vec![WidgetConfig {
            id: "desk-clock".into(),
            ..WidgetConfig::default()
        }];
        save_widgets_to(&path, &widgets).unwrap();
        assert_eq!(load_widgets_from(&path).unwrap()[0].id, "desk-clock");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }

        let duplicate = [widgets[0].clone(), widgets[0].clone()];
        assert!(save_widgets_to(&path, &duplicate).is_err());
    }

    #[test]
    fn anchored_widgets_need_an_anchor_and_unknown_kinds_fail_to_parse() {
        let widget = WidgetConfig {
            id: "clock".into(),
            placement: PlacementMode::Anchored,
            ..WidgetConfig::default()
        };
        assert!(validate_widgets(&[widget], 6).is_err());
        assert!(toml::from_str::<WidgetConfig>("id='bad'\nkind='lyrics'").is_err());
        let rapid = WidgetConfig {
            id: "rapid".into(),
            refresh_ms: 999,
            ..WidgetConfig::default()
        };
        assert!(validate_widgets(&[rapid], 6).is_err());
    }

    #[test]
    fn shell_config_round_trips_through_atomic_save() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("desktop.onyx");
        let mut config = ShellConfig::default();
        config.workspaces = 8;
        config.dock_height = 72;
        config.accent = [180, 60, 70];
        save_shell_to(&path, &config).unwrap();
        let loaded = ShellConfig::load_onyx_from(&path).unwrap();
        assert_eq!(loaded.workspaces, 8);
        assert_eq!(loaded.dock_height, 72);
        assert_eq!(loaded.accent, [180, 60, 70]);
    }
}

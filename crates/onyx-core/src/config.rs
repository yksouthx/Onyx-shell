use crate::{OnyxError, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct CoreConfig {
    pub core: CoreSection,
    pub performance: PerformanceSection,
    pub workspace: WorkspaceSection,
    pub communication: CommunicationSection,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct CoreSection {
    pub version: u32,
    pub log_level: String,
}
impl Default for CoreSection {
    fn default() -> Self {
        Self {
            version: 1,
            log_level: "info".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct PerformanceSection {
    pub profile: String,
    pub max_concurrent_starts: usize,
}
impl Default for PerformanceSection {
    fn default() -> Self {
        Self {
            profile: "balanced".into(),
            max_concurrent_starts: 4,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct WorkspaceSection {
    pub default_transition_ms: u64,
    pub maximum_transition_ms: u64,
}
impl Default for WorkspaceSection {
    fn default() -> Self {
        Self {
            default_transition_ms: 500,
            maximum_transition_ms: 1200,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct CommunicationSection {
    pub transport: String,
}
impl Default for CommunicationSection {
    fn default() -> Self {
        Self {
            transport: "unix_socket".into(),
        }
    }
}

impl CoreConfig {
    pub fn validate(&self) -> Result<()> {
        if self.core.version != 1 {
            return Err(OnyxError::InvalidConfiguration(format!(
                "unsupported configuration version {}; supported version is 1",
                self.core.version
            )));
        }
        if !["trace", "debug", "info", "warn", "error"].contains(&self.core.log_level.as_str()) {
            return Err(OnyxError::InvalidConfiguration(
                "core.log_level must be trace, debug, info, warn, or error".into(),
            ));
        }
        if self.performance.max_concurrent_starts == 0
            || self.performance.max_concurrent_starts > 64
        {
            return Err(OnyxError::InvalidConfiguration(
                "performance.max_concurrent_starts must be between 1 and 64".into(),
            ));
        }
        if self.workspace.default_transition_ms > self.workspace.maximum_transition_ms
            || self.workspace.maximum_transition_ms == 0
        {
            return Err(OnyxError::InvalidConfiguration(
                "workspace transition default must not exceed a non-zero maximum".into(),
            ));
        }
        if self.communication.transport != "unix_socket" {
            return Err(OnyxError::InvalidConfiguration(
                "communication.transport currently supports only unix_socket".into(),
            ));
        }
        Ok(())
    }
}

/// Atomically replaces the active configuration only after its native or legacy files validate.
#[derive(Debug, Default)]
pub struct ConfigStore {
    active: CoreConfig,
}

impl ConfigStore {
    pub fn new() -> Self {
        Self {
            active: CoreConfig::default(),
        }
    }
    pub fn active(&self) -> &CoreConfig {
        &self.active
    }
    /// Loads the standard user configuration directory, using defaults if it is absent.
    pub fn load_user() -> Result<Self> {
        let root = config_dir();
        let mut store = Self::new();
        store.reload_dir(&root)?;
        Ok(store)
    }
    /// Reloads the complete configuration and returns whether its effective value changed.
    ///
    /// Missing directories are treated as empty. Read, parse, or validation errors leave the
    /// active configuration unchanged.
    pub fn reload_dir(&mut self, root: &Path) -> Result<bool> {
        let native = root.join("core.onyx");
        if native.is_file() {
            let document = onyx_language::parse_config_file(&native).map_err(|error| {
                OnyxError::InvalidConfiguration(format!("{}: {error}", native.display()))
            })?;
            onyx_language::validate_config(&document, &native.display().to_string()).map_err(
                |error| OnyxError::InvalidConfiguration(format!("{}: {error}", native.display())),
            )?;
            let resolved =
                onyx_language::resolve_variables(&document, &native.display().to_string())
                    .map_err(|error| {
                        OnyxError::InvalidConfiguration(format!("{}: {error}", native.display()))
                    })?;
            let mut core_declarations = resolved
                .declarations
                .iter()
                .filter(|block| block.kind == "core");
            let core = core_declarations.next().ok_or_else(|| {
                OnyxError::InvalidConfiguration(format!(
                    "{}: missing core declaration",
                    native.display()
                ))
            })?;
            if core_declarations.next().is_some() {
                return Err(OnyxError::InvalidConfiguration(format!(
                    "{}: multiple core declarations are not supported",
                    native.display()
                )));
            }
            let mut candidate = CoreConfig::default();
            if let Some(onyx_language::ConfigValue::Number(version)) =
                core.properties.get("version")
            {
                candidate.core.version = *version as u32;
            }
            if let Some(onyx_language::ConfigValue::String(level)) =
                core.properties.get("log_level")
            {
                candidate.core.log_level = level.clone();
            }
            if let Some(onyx_language::ConfigValue::Object(performance)) =
                core.properties.get("performance")
            {
                if let Some(onyx_language::ConfigValue::String(profile)) =
                    performance.get("profile")
                {
                    candidate.performance.profile = profile.clone();
                }
                if let Some(onyx_language::ConfigValue::Number(limit)) =
                    performance.get("max_concurrent_starts")
                {
                    candidate.performance.max_concurrent_starts = *limit as usize;
                }
            }
            if let Some(onyx_language::ConfigValue::Object(workspace)) =
                core.properties.get("workspace")
            {
                if let Some(onyx_language::ConfigValue::Number(value)) =
                    workspace.get("default_transition_ms")
                {
                    candidate.workspace.default_transition_ms = *value as u64;
                }
                if let Some(onyx_language::ConfigValue::Number(value)) =
                    workspace.get("maximum_transition_ms")
                {
                    candidate.workspace.maximum_transition_ms = *value as u64;
                }
            }
            if let Some(onyx_language::ConfigValue::Object(communication)) =
                core.properties.get("communication")
                && let Some(onyx_language::ConfigValue::String(transport)) =
                    communication.get("transport")
            {
                candidate.communication.transport = transport.clone();
            }
            candidate.validate()?;
            let changed = candidate != self.active;
            if changed {
                self.active = candidate;
            }
            return Ok(changed);
        }
        let mut files = read_toml_files(root, Some("core.toml"))?;
        files.extend(read_toml_files(&root.join("core.d"), None)?);
        files.sort();
        let mut candidate = CoreConfig::default();
        for path in &files {
            let raw = fs::read_to_string(path)
                .map_err(|e| OnyxError::InvalidConfiguration(format!("{}: {e}", path.display())))?;
            let mut value: toml::Value = toml::from_str(&raw)
                .map_err(|e| OnyxError::InvalidConfiguration(format!("{}: {e}", path.display())))?;
            migrate_value(&mut value)
                .map_err(|e| OnyxError::InvalidConfiguration(format!("{}: {e}", path.display())))?;
            merge(&mut candidate, value)
                .map_err(|e| OnyxError::InvalidConfiguration(format!("{}: {e}", path.display())))?;
        }
        candidate.validate()?;
        if candidate == self.active {
            return Ok(false);
        }
        self.active = candidate;
        tracing::info!(config_files = files.len(), "configuration reloaded");
        Ok(true)
    }
}

fn migrate_value(value: &mut toml::Value) -> Result<()> {
    let Some(table) = value.as_table_mut() else {
        return Err(OnyxError::InvalidConfiguration(
            "core configuration must be a TOML table".into(),
        ));
    };
    let core = table
        .entry("core".to_owned())
        .or_insert_with(|| toml::Value::Table(toml::map::Map::new()));
    let core = core
        .as_table_mut()
        .ok_or_else(|| OnyxError::InvalidConfiguration("[core] must be a TOML table".into()))?;
    match core.get("version") {
        None => {
            core.insert("version".into(), toml::Value::Integer(1));
        }
        Some(toml::Value::Integer(0)) => {
            core.insert("version".into(), toml::Value::Integer(1));
        }
        Some(toml::Value::Integer(1)) => {}
        Some(toml::Value::Integer(version)) => {
            return Err(OnyxError::InvalidConfiguration(format!(
                "unsupported core configuration version {version}"
            )));
        }
        Some(_) => {
            return Err(OnyxError::InvalidConfiguration(
                "[core].version must be an integer".into(),
            ));
        }
    }
    Ok(())
}

fn read_toml_files(directory: &Path, only_name: Option<&str>) -> Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut files = Vec::new();
    for entry in entries {
        let path = entry?.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "toml")
            && only_name.is_none_or(|name| path.file_name().is_some_and(|file| file == name))
        {
            files.push(path);
        }
    }
    Ok(files)
}

fn merge(config: &mut CoreConfig, value: toml::Value) -> Result<()> {
    let target = toml::Value::try_from(config.clone())
        .map_err(|e| OnyxError::InvalidConfiguration(e.to_string()))?;
    let merged = merge_value(target, value)?;
    *config = merged
        .try_into()
        .map_err(|e: toml::de::Error| OnyxError::InvalidConfiguration(e.to_string()))?;
    Ok(())
}
fn merge_value(mut base: toml::Value, incoming: toml::Value) -> Result<toml::Value> {
    match (&mut base, incoming) {
        (toml::Value::Table(dst), toml::Value::Table(src)) => {
            for (k, v) in src {
                let next = match dst.remove(&k) {
                    Some(old) => merge_value(old, v)?,
                    None => v,
                };
                dst.insert(k, next);
            }
        }
        (_, value) => base = value,
    }
    Ok(base)
}

pub fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("onyx")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_validate() {
        CoreConfig::default().validate().unwrap();
    }
    #[test]
    fn loads_native_onyx_config_and_prefers_it_to_legacy_toml() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("core.onyx"),
            include_str!("../../../configs/core.onyx")
                .replace("log_level: \"info\"", "log_level: \"debug\""),
        )
        .unwrap();
        fs::write(dir.path().join("core.toml"), "[core]\nversion = 99\n").unwrap();

        let mut store = ConfigStore::new();
        assert!(store.reload_dir(dir.path()).unwrap());
        assert_eq!(store.active().core.log_level, "debug");
        assert_eq!(store.active().performance.max_concurrent_starts, 4);
    }
    #[test]
    fn invalid_native_config_does_not_fall_back_to_legacy_toml() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("core.toml"),
            "[core]\nversion = 1\nlog_level = 'debug'\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("core.onyx"),
            "core \"main\":\n    log_level: 10\n",
        )
        .unwrap();

        let mut store = ConfigStore::new();
        assert!(store.reload_dir(dir.path()).is_err());
        assert_eq!(store.active(), &CoreConfig::default());
    }
    #[test]
    fn rejects_multiple_core_declarations() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("core.onyx"),
            "core \"main\":\n    log_level: \"info\"\ncore \"override\":\n    log_level: \"debug\"\n",
        )
        .unwrap();
        assert!(ConfigStore::new().reload_dir(dir.path()).is_err());
    }
    #[test]
    fn migration_upgrades_missing_and_zero_core_versions() {
        let mut missing: toml::Value =
            toml::from_str("[performance]\nmax_concurrent_starts=2").unwrap();
        migrate_value(&mut missing).unwrap();
        assert_eq!(
            missing
                .get("core")
                .and_then(toml::Value::as_table)
                .and_then(|core| core.get("version"))
                .and_then(toml::Value::as_integer),
            Some(1)
        );

        let mut zero: toml::Value = toml::from_str("[core]\nversion=0").unwrap();
        migrate_value(&mut zero).unwrap();
        assert_eq!(
            zero.get("core")
                .and_then(toml::Value::as_table)
                .and_then(|core| core.get("version"))
                .and_then(toml::Value::as_integer),
            Some(1)
        );
    }
    #[test]
    fn invalid_reload_keeps_previous_config() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("core.toml");
        fs::write(&file, "[core]\nversion=1\nlog_level='debug'\n").unwrap();
        let mut store = ConfigStore::new();
        store.reload_dir(dir.path()).unwrap();
        assert_eq!(store.active.core.log_level, "debug");
        fs::write(&file, "[core]\nversion=9\n").unwrap();
        assert!(store.reload_dir(dir.path()).is_err());
        assert_eq!(store.active.core.log_level, "debug");
        fs::write(&file, "[core\n").unwrap();
        assert!(store.reload_dir(dir.path()).is_err());
        assert_eq!(store.active.core.log_level, "debug");
    }
    #[test]
    fn unchanged_reload_returns_false_and_removed_file_restores_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("core.toml");
        fs::write(&file, "[core]\nversion=1\nlog_level='debug'\n").unwrap();
        let mut store = ConfigStore::new();
        assert!(store.reload_dir(dir.path()).unwrap());
        assert!(!store.reload_dir(dir.path()).unwrap());

        fs::remove_file(file).unwrap();
        assert!(store.reload_dir(dir.path()).unwrap());
        assert_eq!(store.active(), &CoreConfig::default());
        assert!(!store.reload_dir(dir.path()).unwrap());
    }
    #[test]
    fn reload_detects_content_changes_with_unchanged_modification_time() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("core.toml");
        fs::write(&file, "[core]\nversion=1\nlog_level='debug'\n").unwrap();
        let mut store = ConfigStore::new();
        store.reload_dir(dir.path()).unwrap();
        let modified = fs::metadata(&file).unwrap().modified().unwrap();

        fs::write(&file, "[core]\nversion=1\nlog_level='warn'\n").unwrap();
        fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_times(fs::FileTimes::new().set_modified(modified))
            .unwrap();

        assert!(store.reload_dir(dir.path()).unwrap());
        assert_eq!(store.active().core.log_level, "warn");
    }
    #[test]
    fn directory_read_failure_preserves_active_configuration() {
        let temp = tempfile::tempdir().unwrap();
        let config_dir = temp.path().join("config");
        fs::create_dir(&config_dir).unwrap();
        fs::write(
            config_dir.join("core.toml"),
            "[core]\nversion=1\nlog_level='debug'\n",
        )
        .unwrap();
        let mut store = ConfigStore::new();
        store.reload_dir(&config_dir).unwrap();
        let active = store.active().clone();

        let not_a_directory = temp.path().join("not-a-directory");
        fs::write(&not_a_directory, "not a directory").unwrap();
        assert!(store.reload_dir(&not_a_directory).is_err());
        assert_eq!(store.active(), &active);
    }
    #[test]
    fn multiple_files_merge() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("core.toml"), "[core]\nversion=1\n").unwrap();
        fs::create_dir(dir.path().join("core.d")).unwrap();
        fs::write(
            dir.path().join("core.d/performance.toml"),
            "[performance]\nmax_concurrent_starts=2\n",
        )
        .unwrap();
        let mut s = ConfigStore::new();
        s.reload_dir(dir.path()).unwrap();
        assert_eq!(s.active.performance.max_concurrent_starts, 2);
    }
}

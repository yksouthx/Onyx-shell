use onyx_core::{OnyxError, Result, component::ComponentRegistry};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceManifest {
    pub workspace: WorkspaceIdentity,
    pub components: BTreeMap<String, bool>,
    #[serde(default)]
    pub execution: ExecutionSettings,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceIdentity {
    pub id: u32,
    pub name: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ExecutionSettings {
    pub strategy: String,
    pub suspend_on_window: bool,
    pub max_concurrent_starts: usize,
    pub start_timeout_ms: u64,
    pub safety_margin_ms: u64,
    pub maximum_wait_ms: u64,
}
impl Default for ExecutionSettings {
    fn default() -> Self {
        Self {
            strategy: "parallel".into(),
            suspend_on_window: true,
            max_concurrent_starts: 4,
            start_timeout_ms: 10_000,
            safety_margin_ms: 70,
            maximum_wait_ms: 1_200,
        }
    }
}
impl WorkspaceManifest {
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self> {
        let raw = std::fs::read_to_string(path.as_ref()).map_err(OnyxError::Io)?;
        if path
            .as_ref()
            .extension()
            .is_some_and(|extension| extension == "onyx")
        {
            Self::parse_onyx(&raw, &path.as_ref().display().to_string())
        } else {
            Self::parse(&raw)
        }
    }
    pub fn parse_onyx(raw: &str, path: &str) -> Result<Self> {
        let document = onyx_language::parse_config(raw, path)
            .map_err(|error| OnyxError::InvalidConfiguration(error.to_string()))?;
        let resolved = onyx_language::resolve_variables(&document, path)
            .map_err(|error| OnyxError::InvalidConfiguration(error.to_string()))?;
        let workspace = resolved
            .declarations
            .iter()
            .find(|block| block.kind == "workspace")
            .ok_or_else(|| {
                OnyxError::InvalidConfiguration(format!("{path}: missing workspace declaration"))
            })?;
        reject_unknown(
            &workspace.properties,
            &["id", "name", "components", "execution"],
            "workspace",
            path,
        )?;
        let id = integer_property(&workspace.properties, "id", path)?
            .filter(|id| (1..=10).contains(id))
            .ok_or_else(|| {
                OnyxError::InvalidConfiguration(format!(
                    "{path}: workspace.id must be an integer from 1 to 10"
                ))
            })? as u32;
        let name = string_property(&workspace.properties, "name", path)?.ok_or_else(|| {
            OnyxError::InvalidConfiguration(format!("{path}: workspace.name must be a string"))
        })?;
        let mut components = BTreeMap::new();
        match workspace.properties.get("components") {
            Some(onyx_language::ConfigValue::Object(values)) => {
                for (component, enabled) in values {
                    if let onyx_language::ConfigValue::Bool(enabled) = enabled {
                        components.insert(component.clone(), *enabled);
                    } else {
                        return Err(OnyxError::InvalidConfiguration(format!(
                            "{path}: components.{component} must be a boolean"
                        )));
                    }
                }
            }
            None => {}
            Some(_) => {
                return Err(OnyxError::InvalidConfiguration(format!(
                    "{path}: workspace.components must be an object"
                )));
            }
        }
        let mut execution = ExecutionSettings::default();
        match workspace.properties.get("execution") {
            Some(onyx_language::ConfigValue::Object(values)) => {
                reject_unknown(
                    values,
                    &[
                        "strategy",
                        "suspend_on_window",
                        "max_concurrent_starts",
                        "start_timeout_ms",
                        "safety_margin_ms",
                        "maximum_wait_ms",
                    ],
                    "workspace.execution",
                    path,
                )?;
                if let Some(value) = string_property(values, "strategy", path)? {
                    execution.strategy = value;
                }
                if let Some(value) = bool_property(values, "suspend_on_window", path)? {
                    execution.suspend_on_window = value;
                }
                if let Some(value) = integer_property(values, "max_concurrent_starts", path)? {
                    execution.max_concurrent_starts = usize::try_from(value).map_err(|_| {
                        OnyxError::InvalidConfiguration(format!(
                            "{path}: max_concurrent_starts is out of range"
                        ))
                    })?;
                }
                if let Some(value) = integer_property(values, "start_timeout_ms", path)? {
                    execution.start_timeout_ms = value;
                }
                if let Some(value) = integer_property(values, "safety_margin_ms", path)? {
                    execution.safety_margin_ms = value;
                }
                if let Some(value) = integer_property(values, "maximum_wait_ms", path)? {
                    execution.maximum_wait_ms = value;
                }
            }
            None => {}
            Some(_) => {
                return Err(OnyxError::InvalidConfiguration(format!(
                    "{path}: workspace.execution must be an object"
                )));
            }
        }
        let manifest = Self {
            workspace: WorkspaceIdentity { id, name },
            components,
            execution,
        };
        manifest.validate()?;
        Ok(manifest)
    }
    pub fn parse(raw: &str) -> Result<Self> {
        let m: Self =
            toml::from_str(raw).map_err(|e| OnyxError::InvalidConfiguration(e.to_string()))?;
        m.validate()?;
        Ok(m)
    }
    pub fn validate(&self) -> Result<()> {
        if !(1..=10).contains(&self.workspace.id) {
            return Err(OnyxError::InvalidConfiguration(
                "workspace.id must be between 1 and 10".into(),
            ));
        }
        if self.workspace.name.trim().is_empty() {
            return Err(OnyxError::InvalidConfiguration(
                "workspace.name cannot be empty".into(),
            ));
        }
        if !["parallel", "sequential"].contains(&self.execution.strategy.as_str()) {
            return Err(OnyxError::InvalidConfiguration(
                "execution.strategy must be parallel or sequential".into(),
            ));
        }
        if self.execution.max_concurrent_starts == 0 || self.execution.max_concurrent_starts > 64 {
            return Err(OnyxError::InvalidConfiguration(
                "execution.max_concurrent_starts must be between 1 and 64".into(),
            ));
        }
        if self.execution.start_timeout_ms == 0 || self.execution.maximum_wait_ms == 0 {
            return Err(OnyxError::InvalidConfiguration(
                "execution timeouts must be greater than zero".into(),
            ));
        }
        Ok(())
    }
    pub fn validate_registry(&self, registry: &ComponentRegistry) -> Result<()> {
        for id in self.components.keys() {
            if registry.get(id).is_none() {
                return Err(OnyxError::ComponentNotFound(id.clone()));
            }
        }

        registry.validate_dependencies()?;
        Ok(())
    }
    pub(crate) fn required_components(&self, registry: &ComponentRegistry) -> Result<Vec<String>> {
        self.validate_registry(registry)?;
        let mut required = std::collections::BTreeSet::new();
        fn include(
            id: &str,
            r: &ComponentRegistry,
            out: &mut std::collections::BTreeSet<String>,
        ) -> Result<()> {
            if !out.insert(id.to_owned()) {
                return Ok(());
            }
            let c = r
                .get(id)
                .ok_or_else(|| OnyxError::ComponentNotFound(id.into()))?;
            for d in &c.definition.dependencies {
                include(d, r, out)?;
            }
            Ok(())
        }
        for (id, on) in &self.components {
            if *on {
                include(id, registry, &mut required)?;
            }
        }
        let order = registry.validate_dependencies()?;
        Ok(order
            .into_iter()
            .filter(|id| required.contains(id))
            .collect())
    }
}

fn reject_unknown(
    properties: &BTreeMap<String, onyx_language::ConfigValue>,
    allowed: &[&str],
    context: &str,
    path: &str,
) -> Result<()> {
    if let Some(name) = properties
        .keys()
        .find(|name| !allowed.contains(&name.as_str()))
    {
        return Err(OnyxError::InvalidConfiguration(format!(
            "{path}: unsupported {context} property '{name}'"
        )));
    }
    Ok(())
}

fn integer_property(
    properties: &BTreeMap<String, onyx_language::ConfigValue>,
    name: &str,
    path: &str,
) -> Result<Option<u64>> {
    match properties.get(name) {
        None => Ok(None),
        Some(onyx_language::ConfigValue::Number(value))
            if value.fract() == 0.0 && *value >= 0.0 && *value < u64::MAX as f64 =>
        {
            Ok(Some(*value as u64))
        }
        Some(_) => Err(OnyxError::InvalidConfiguration(format!(
            "{path}: {name} must be a non-negative integer"
        ))),
    }
}

fn string_property(
    properties: &BTreeMap<String, onyx_language::ConfigValue>,
    name: &str,
    path: &str,
) -> Result<Option<String>> {
    match properties.get(name) {
        None => Ok(None),
        Some(onyx_language::ConfigValue::String(value)) => Ok(Some(value.clone())),
        Some(_) => Err(OnyxError::InvalidConfiguration(format!(
            "{path}: {name} must be a string"
        ))),
    }
}

fn bool_property(
    properties: &BTreeMap<String, onyx_language::ConfigValue>,
    name: &str,
    path: &str,
) -> Result<Option<bool>> {
    match properties.get(name) {
        None => Ok(None),
        Some(onyx_language::ConfigValue::Bool(value)) => Ok(Some(*value)),
        Some(_) => Err(OnyxError::InvalidConfiguration(format!(
            "{path}: {name} must be a boolean"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_example() {
        let m=WorkspaceManifest::parse("[workspace]\nid=1\nname='Desktop'\n[components]\ndock=true\n[execution]\nstrategy='parallel'\n").unwrap();
        assert_eq!(m.workspace.id, 1);
        assert!(m.components["dock"]);
    }
    #[test]
    fn parses_native_workspace_configuration() {
        let manifest = WorkspaceManifest::parse_onyx(
            include_str!("../../../configs/workspaces/1.onyx"),
            "1.onyx",
        )
        .unwrap();
        assert_eq!(manifest.workspace.id, 1);
        assert_eq!(manifest.workspace.name, "Desktop");
        assert_eq!(manifest.execution.maximum_wait_ms, 1200);
    }
    #[test]
    fn rejects_invalid_native_workspace_types_and_values() {
        for source in [
            "workspace \"x\":\n    id: 1.5\n    name: \"bad\"\n",
            "workspace \"x\":\n    id: -1\n    name: \"bad\"\n",
            "workspace \"x\":\n    id: 11\n    name: \"bad\"\n",
            "workspace \"x\":\n    id: 1\n    name: \"bad\"\n    execution: (strategy: true)\n",
            "workspace \"x\":\n    id: 1\n    name: \"bad\"\n    execution: (unknown: 1)\n",
        ] {
            assert!(
                WorkspaceManifest::parse_onyx(source, "invalid.onyx").is_err(),
                "{source}"
            );
        }
    }
    #[test]
    fn rejects_bad_concurrency() {
        assert!(
            WorkspaceManifest::parse(
                "[workspace]\nid=1\nname='x'\n[execution]\nmax_concurrent_starts=0\n"
            )
            .is_err()
        );
    }
}

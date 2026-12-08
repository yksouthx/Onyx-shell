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
        Self::parse(&raw)
    }
    pub fn parse(raw: &str) -> Result<Self> {
        let m: Self =
            toml::from_str(raw).map_err(|e| OnyxError::InvalidConfiguration(e.to_string()))?;
        m.validate()?;
        Ok(m)
    }
    pub fn validate(&self) -> Result<()> {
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
    fn rejects_bad_concurrency() {
        assert!(
            WorkspaceManifest::parse(
                "[workspace]\nid=1\nname='x'\n[execution]\nmax_concurrent_starts=0\n"
            )
            .is_err()
        );
    }
}

use crate::{
    OnyxError, Result,
    lifecycle::{ComponentState, transition},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ComponentType {
    Shell,
    Service,
    Utility,
    Other,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ComponentDefinition {
    pub id: String,
    pub name: String,
    pub version: String,
    pub component_type: ComponentType,
    pub config_location: Option<String>,
    #[serde(default)]
    pub dependencies: Vec<String>,
    #[serde(default)]
    pub priority: i32,
    #[serde(default)]
    pub restart: RestartPolicy,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct RestartPolicy {
    pub automatic: bool,
    pub max_retries: u32,
    pub delay_ms: u64,
}
impl Default for RestartPolicy {
    fn default() -> Self {
        Self {
            automatic: false,
            max_retries: 3,
            delay_ms: 500,
        }
    }
}
#[derive(Debug, Clone)]
pub struct RegisteredComponent {
    pub definition: ComponentDefinition,
    pub state: ComponentState,
}
#[derive(Debug, Default)]
pub struct ComponentRegistry {
    components: BTreeMap<String, RegisteredComponent>,
}

impl ComponentRegistry {
    pub fn register(&mut self, definition: ComponentDefinition) -> Result<()> {
        if self.components.contains_key(&definition.id) {
            return Err(OnyxError::DuplicateComponent(definition.id));
        }
        if definition.id.trim().is_empty() {
            return Err(OnyxError::InvalidConfiguration(
                "component id cannot be empty".into(),
            ));
        }
        if definition.restart.max_retries > 10 || definition.restart.delay_ms > 60_000 {
            return Err(OnyxError::InvalidConfiguration(format!(
                "component '{}' restart policy exceeds retry or delay limits",
                definition.id
            )));
        }
        let id = definition.id.clone();
        self.components.insert(
            id,
            RegisteredComponent {
                definition,
                state: ComponentState::Stopped,
            },
        );
        Ok(())
    }
    pub fn unregister(&mut self, id: &str) -> Result<RegisteredComponent> {
        self.components
            .remove(id)
            .ok_or_else(|| OnyxError::ComponentNotFound(id.into()))
    }
    pub fn get(&self, id: &str) -> Option<&RegisteredComponent> {
        self.components.get(id)
    }
    pub fn iter(&self) -> impl Iterator<Item = &RegisteredComponent> {
        self.components.values()
    }
    pub fn set_state(&mut self, id: &str, state: ComponentState) -> Result<()> {
        let c = self
            .components
            .get_mut(id)
            .ok_or_else(|| OnyxError::ComponentNotFound(id.into()))?;
        transition(id, c.state, state)?;
        c.state = state;
        Ok(())
    }
    pub fn validate_dependencies(&self) -> Result<Vec<String>> {
        for c in self.components.values() {
            for d in &c.definition.dependencies {
                if !self.components.contains_key(d) {
                    return Err(OnyxError::MissingDependency {
                        component: c.definition.id.clone(),
                        dependency: d.clone(),
                    });
                }
            }
        }
        let mut order = Vec::new();
        let mut visiting = BTreeSet::new();
        let mut visited = BTreeSet::new();
        fn visit(
            id: &str,
            all: &BTreeMap<String, RegisteredComponent>,
            visiting: &mut BTreeSet<String>,
            visited: &mut BTreeSet<String>,
            order: &mut Vec<String>,
        ) -> Result<()> {
            if visited.contains(id) {
                return Ok(());
            }
            if !visiting.insert(id.to_owned()) {
                return Err(OnyxError::DependencyCycle(id.into()));
            }
            for d in &all[id].definition.dependencies {
                visit(d, all, visiting, visited, order)?;
            }
            visiting.remove(id);
            visited.insert(id.to_owned());
            order.push(id.into());
            Ok(())
        }
        for id in self.components.keys() {
            visit(
                id,
                &self.components,
                &mut visiting,
                &mut visited,
                &mut order,
            )?;
        }
        Ok(order)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn def(id: &str, deps: Vec<&str>) -> ComponentDefinition {
        ComponentDefinition {
            id: id.into(),
            name: id.into(),
            version: "0.1".into(),
            component_type: ComponentType::Service,
            config_location: None,
            dependencies: deps.into_iter().map(str::to_owned).collect(),
            priority: 0,
            restart: RestartPolicy::default(),
        }
    }
    #[test]
    fn duplicate_and_lookup() {
        let mut r = ComponentRegistry::default();
        r.register(def("a", vec![])).unwrap();
        assert!(r.register(def("a", vec![])).is_err());
        assert!(r.get("a").is_some());
    }
    #[test]
    fn dependency_order_and_cycle() {
        let mut r = ComponentRegistry::default();
        r.register(def("a", vec![])).unwrap();
        r.register(def("b", vec!["a"])).unwrap();
        assert_eq!(r.validate_dependencies().unwrap(), vec!["a", "b"]);
        let mut c = ComponentRegistry::default();
        c.register(def("a", vec!["b"])).unwrap();
        c.register(def("b", vec!["a"])).unwrap();
        assert!(c.validate_dependencies().is_err());
    }
}

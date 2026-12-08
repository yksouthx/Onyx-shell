use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WidgetDimensions {
    pub min_width: u32,
    pub min_height: u32,
    pub max_width: u32,
    pub max_height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WidgetManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub dimensions: WidgetDimensions,
    pub refresh_ms: u32,
    pub permissions: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetLifecycle {
    Registered,
    Initializing,
    Active,
    Suspended,
    Stopped,
    Failed,
}

pub trait Widget: Send + Sync {
    fn manifest(&self) -> WidgetManifest;
    fn initialize(&mut self) -> Result<(), String>;
    fn update(&mut self) -> Result<serde_json::Value, String>;
    fn suspend(&mut self) -> Result<(), String>;
    fn resume(&mut self) -> Result<(), String>;
    fn shutdown(&mut self) -> Result<(), String>;
}

use onyx_widget_api::{Widget, WidgetLifecycle, WidgetManifest};
use std::collections::BTreeMap;

#[derive(Default)]
pub struct WidgetEngine {
    widgets: BTreeMap<String, (Box<dyn Widget>, WidgetLifecycle)>,
}

impl WidgetEngine {
    pub fn register(&mut self, widget: Box<dyn Widget>) -> Result<WidgetManifest, String> {
        let manifest = widget.manifest();
        if manifest.id.trim().is_empty() {
            return Err("widget ID cannot be empty".into());
        }
        if !(100..=60_000).contains(&manifest.refresh_ms) {
            return Err(format!(
                "widget '{}' refresh_ms must be between 100 and 60000",
                manifest.id
            ));
        }
        if self.widgets.contains_key(&manifest.id) {
            return Err(format!("duplicate widget ID '{}'", manifest.id));
        }
        let id = manifest.id.clone();
        self.widgets
            .insert(id, (widget, WidgetLifecycle::Registered));
        Ok(manifest)
    }

    pub fn initialize(&mut self, id: &str) -> Result<(), String> {
        let (widget, state) = self
            .widgets
            .get_mut(id)
            .ok_or_else(|| format!("widget '{id}' is not registered"))?;
        *state = WidgetLifecycle::Initializing;
        widget.initialize().inspect_err(|_| {
            *state = WidgetLifecycle::Failed;
        })?;
        *state = WidgetLifecycle::Active;
        Ok(())
    }

    pub fn suspend(&mut self, id: &str) -> Result<(), String> {
        let (widget, state) = self
            .widgets
            .get_mut(id)
            .ok_or_else(|| format!("widget '{id}' is not registered"))?;
        widget.suspend().inspect_err(|_| {
            *state = WidgetLifecycle::Failed;
        })?;
        *state = WidgetLifecycle::Suspended;
        Ok(())
    }

    pub fn resume(&mut self, id: &str) -> Result<(), String> {
        let (widget, state) = self
            .widgets
            .get_mut(id)
            .ok_or_else(|| format!("widget '{id}' is not registered"))?;
        widget.resume().inspect_err(|_| {
            *state = WidgetLifecycle::Failed;
        })?;
        *state = WidgetLifecycle::Active;
        Ok(())
    }

    pub fn update(&mut self, id: &str) -> Result<serde_json::Value, String> {
        let (widget, state) = self
            .widgets
            .get_mut(id)
            .ok_or_else(|| format!("widget '{id}' is not registered"))?;
        if *state != WidgetLifecycle::Active {
            return Err(format!("widget '{id}' is not active"));
        }
        widget.update().inspect_err(|_| {
            *state = WidgetLifecycle::Failed;
        })
    }

    pub fn shutdown(&mut self, id: &str) -> Result<(), String> {
        let (widget, state) = self
            .widgets
            .get_mut(id)
            .ok_or_else(|| format!("widget '{id}' is not registered"))?;
        widget.shutdown().inspect_err(|_| {
            *state = WidgetLifecycle::Failed;
        })?;
        *state = WidgetLifecycle::Stopped;
        Ok(())
    }

    pub fn state(&self, id: &str) -> Option<WidgetLifecycle> {
        self.widgets.get(id).map(|(_, state)| *state)
    }

    pub fn manifest(&self, id: &str) -> Option<WidgetManifest> {
        self.widgets.get(id).map(|(widget, _)| widget.manifest())
    }

    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.widgets.keys().map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use onyx_widget_api::{WidgetDimensions, WidgetManifest};

    struct TestWidget;
    impl Widget for TestWidget {
        fn manifest(&self) -> WidgetManifest {
            WidgetManifest {
                id: "test".into(),
                name: "Test".into(),
                version: "1".into(),
                description: "test".into(),
                dimensions: WidgetDimensions {
                    min_width: 100,
                    min_height: 64,
                    max_width: 400,
                    max_height: 400,
                },
                refresh_ms: 1_000,
                permissions: Vec::new(),
            }
        }
        fn initialize(&mut self) -> Result<(), String> {
            Ok(())
        }
        fn update(&mut self) -> Result<serde_json::Value, String> {
            Ok(serde_json::json!({"value":1}))
        }
        fn suspend(&mut self) -> Result<(), String> {
            Ok(())
        }
        fn resume(&mut self) -> Result<(), String> {
            Ok(())
        }
        fn shutdown(&mut self) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn lifecycle_and_update_are_bounded() {
        let mut engine = WidgetEngine::default();
        engine.register(Box::new(TestWidget)).unwrap();
        assert_eq!(engine.state("test"), Some(WidgetLifecycle::Registered));
        engine.initialize("test").unwrap();
        assert_eq!(engine.update("test").unwrap()["value"], 1);
        engine.suspend("test").unwrap();
        assert!(engine.update("test").is_err());
        engine.resume("test").unwrap();
        engine.shutdown("test").unwrap();
        assert_eq!(engine.state("test"), Some(WidgetLifecycle::Stopped));
    }
}

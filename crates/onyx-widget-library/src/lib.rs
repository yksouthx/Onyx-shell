use onyx_mpris::{MediaCommand, MediaState, MprisBackend};
use onyx_widget_api::{Widget, WidgetDimensions, WidgetManifest};
use std::{
    fs,
    time::{SystemTime, UNIX_EPOCH},
};

fn manifest(id: &str, name: &str, description: &str, refresh_ms: u32) -> WidgetManifest {
    WidgetManifest {
        id: id.into(),
        name: name.into(),
        version: "1.0".into(),
        description: description.into(),
        dimensions: WidgetDimensions {
            min_width: 160,
            min_height: 64,
            max_width: 1024,
            max_height: 768,
        },
        refresh_ms,
        permissions: vec!["host.system.read".into()],
    }
}

#[derive(Default)]
pub struct ClockWidget;
impl Widget for ClockWidget {
    fn manifest(&self) -> WidgetManifest {
        manifest("clock", "Clock", "Real local system time", 30_000)
    }
    fn initialize(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn update(&mut self) -> Result<serde_json::Value, String> {
        let unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| error.to_string())?
            .as_millis();
        Ok(serde_json::json!({"unix_ms": unix_ms}))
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

#[derive(Default)]
pub struct SystemWidget {
    previous_cpu: Option<(u64, u64)>,
}

#[derive(Default)]
pub struct MediaWidget {
    state: MediaState,
    initialized: bool,
    selected_player: Option<String>,
}

impl MediaWidget {
    fn runtime() -> Result<tokio::runtime::Runtime, String> {
        tokio::runtime::Runtime::new().map_err(|error| error.to_string())
    }

    pub fn select_player(&mut self, player: Option<String>) {
        self.selected_player = player;
    }

    pub fn previous(&mut self) -> Result<(), String> {
        let selected_player = self.selected_player.clone();
        let runtime = Self::runtime()?;
        runtime.block_on(async {
            let mut backend = MprisBackend::connect()
                .await
                .map_err(|error| error.to_string())?;
            backend.select(selected_player);
            backend
                .discover()
                .await
                .map_err(|error| error.to_string())?;
            backend
                .command(MediaCommand::Previous)
                .await
                .map_err(|error| error.to_string())
        })
    }

    pub fn skip_next(&mut self) -> Result<(), String> {
        let selected_player = self.selected_player.clone();
        let runtime = Self::runtime()?;
        runtime.block_on(async {
            let mut backend = MprisBackend::connect()
                .await
                .map_err(|error| error.to_string())?;
            backend.select(selected_player);
            backend
                .discover()
                .await
                .map_err(|error| error.to_string())?;
            backend
                .command(MediaCommand::Next)
                .await
                .map_err(|error| error.to_string())
        })
    }

    pub fn play_pause(&mut self) -> Result<(), String> {
        let selected_player = self.selected_player.clone();
        let runtime = Self::runtime()?;
        runtime.block_on(async {
            let mut backend = MprisBackend::connect()
                .await
                .map_err(|error| error.to_string())?;
            backend.select(selected_player);
            backend
                .discover()
                .await
                .map_err(|error| error.to_string())?;
            backend
                .command(MediaCommand::PlayPause)
                .await
                .map_err(|error| error.to_string())
        })
    }

    pub fn seek(&mut self, fraction: f64) -> Result<(), String> {
        let selected_player = self.selected_player.clone();
        let runtime = Self::runtime()?;
        runtime.block_on(async {
            let mut backend = MprisBackend::connect()
                .await
                .map_err(|error| error.to_string())?;
            backend.select(selected_player);
            backend
                .discover()
                .await
                .map_err(|error| error.to_string())?;
            backend
                .seek_fraction(fraction)
                .await
                .map_err(|error| error.to_string())
        })
    }
}

impl Widget for MediaWidget {
    fn manifest(&self) -> WidgetManifest {
        manifest("media", "Media", "MPRIS media player and artwork", 500)
    }
    fn initialize(&mut self) -> Result<(), String> {
        self.initialized = true;
        self.update()?;
        Ok(())
    }
    fn update(&mut self) -> Result<serde_json::Value, String> {
        if !self.initialized {
            return Err("media widget is not initialized".into());
        }
        let runtime = Self::runtime()?;
        let selected_player = self.selected_player.clone();
        self.state = runtime.block_on(async {
            let mut backend = MprisBackend::connect()
                .await
                .map_err(|error| error.to_string())?;
            backend.select(selected_player);
            backend.snapshot().await.map_err(|error| error.to_string())
        })?;
        self.selected_player = self.state.player.clone();
        serde_json::to_value(&self.state).map_err(|error| error.to_string())
    }
    fn suspend(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn resume(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn shutdown(&mut self) -> Result<(), String> {
        self.initialized = false;
        Ok(())
    }
}

impl SystemWidget {
    fn cpu_counters() -> Option<(u64, u64)> {
        let line = fs::read_to_string("/proc/stat")
            .ok()?
            .lines()
            .next()?
            .to_owned();
        let values: Vec<u64> = line
            .split_whitespace()
            .skip(1)
            .filter_map(|value| value.parse().ok())
            .collect();
        if values.is_empty() {
            return None;
        }
        let total: u64 = values.iter().sum();
        let idle =
            values.get(3).copied().unwrap_or_default() + values.get(4).copied().unwrap_or_default();
        Some((total, idle))
    }

    fn memory_percent() -> Option<f64> {
        let contents = fs::read_to_string("/proc/meminfo").ok()?;
        let mut total = None;
        let mut available = None;
        for line in contents.lines() {
            let mut fields = line.split_whitespace();
            let key = fields.next();
            let value = fields.next().and_then(|value| value.parse::<u64>().ok());
            match (key, value) {
                (Some("MemTotal:"), Some(value)) => total = Some(value),
                (Some("MemAvailable:"), Some(value)) => available = Some(value),
                _ => {}
            }
        }
        let total = total?;
        let available = available?;
        if total == 0 {
            return None;
        }
        Some(100.0 * (total - available) as f64 / total as f64)
    }
}

impl Widget for SystemWidget {
    fn manifest(&self) -> WidgetManifest {
        manifest("system", "System", "Real CPU and memory usage", 2_000)
    }
    fn initialize(&mut self) -> Result<(), String> {
        self.previous_cpu = Self::cpu_counters();
        Ok(())
    }
    fn update(&mut self) -> Result<serde_json::Value, String> {
        let mut cpu_percent = None;
        if let Some((total, idle)) = Self::cpu_counters() {
            if let Some((old_total, old_idle)) = self.previous_cpu
                && total > old_total
                && idle >= old_idle
            {
                cpu_percent =
                    Some(100.0 * (1.0 - (idle - old_idle) as f64 / (total - old_total) as f64));
            }
            self.previous_cpu = Some((total, idle));
        }
        Ok(serde_json::json!({
            "cpu_percent": cpu_percent,
            "memory_percent": Self::memory_percent(),
        }))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_manifests_are_stable() {
        assert_eq!(ClockWidget.manifest().id, "clock");
        assert_eq!(SystemWidget::default().manifest().id, "system");
        assert_eq!(MediaWidget::default().manifest().id, "media");
    }

    #[test]
    fn media_widget_retains_explicit_player_selection() {
        let mut widget = MediaWidget::default();
        widget.select_player(Some("example.player".into()));
        assert_eq!(widget.selected_player.as_deref(), Some("example.player"));
    }

    #[test]
    fn system_widget_returns_real_linux_values_when_available() {
        if cfg!(target_os = "linux") {
            let mut widget = SystemWidget::default();
            widget.initialize().unwrap();
            let value = widget.update().unwrap();
            assert!(value.get("memory_percent").is_some());
        }
    }
}

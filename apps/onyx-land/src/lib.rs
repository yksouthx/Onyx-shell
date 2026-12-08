//! ONYX Land's compositor-independent window policy.
//!
//! This crate owns ONYX workspace state and layout decisions. The Wayland
//! server/backend adapter consumes these decisions; no foreign compositor API
//! or IPC protocol is part of this interface.

use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

pub const WORKSPACE_COUNT: u8 = 9;
pub const DEFAULT_GAP_PX: i32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WindowId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Option<Self> {
        (width > 0 && height > 0).then_some(Self {
            x,
            y,
            width,
            height,
        })
    }

    fn inset(self, amount: i32) -> Self {
        let amount = amount
            .max(0)
            .min((self.width.min(self.height) - 1).max(0) / 2);
        Self {
            x: self.x + amount,
            y: self.y + amount,
            width: self.width - amount * 2,
            height: self.height - amount * 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    #[default]
    MasterStack,
    Columns,
    Floating,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WorkspaceConfig {
    pub layout: Layout,
    /// Master column width, in thousandths of the usable output width.
    pub master_ratio_millis: u16,
    /// Inner and outer spacing in logical pixels.
    pub gap_px: i32,
}

impl Default for WorkspaceConfig {
    fn default() -> Self {
        Self {
            layout: Layout::MasterStack,
            master_ratio_millis: 550,
            gap_px: DEFAULT_GAP_PX,
        }
    }
}

impl WorkspaceConfig {
    pub fn validate(&self) -> Result<(), &'static str> {
        if !(250..=800).contains(&self.master_ratio_millis) {
            return Err("master_ratio_millis must be between 250 and 800");
        }
        if !(0..=32).contains(&self.gap_px) {
            return Err("gap_px must be between 0 and 32");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowState {
    pub id: WindowId,
    pub workspace: u8,
    pub output: String,
    pub floating: bool,
    pub fullscreen: bool,
    pub floating_rect: Option<Rect>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowError {
    InvalidWorkspace,
    UnknownOutput,
    DuplicateWindow,
    UnknownWindow,
}

#[derive(Debug, Clone)]
pub struct WindowManager {
    outputs: BTreeMap<String, Rect>,
    workspaces: BTreeMap<u8, WorkspaceConfig>,
    windows: BTreeMap<WindowId, WindowState>,
    active_workspace: u8,
    focused: Option<WindowId>,
}

impl Default for WindowManager {
    fn default() -> Self {
        Self {
            outputs: BTreeMap::new(),
            workspaces: (1..=WORKSPACE_COUNT)
                .map(|id| (id, WorkspaceConfig::default()))
                .collect(),
            windows: BTreeMap::new(),
            active_workspace: 1,
            focused: None,
        }
    }
}

impl WindowManager {
    pub fn active_workspace(&self) -> u8 {
        self.active_workspace
    }

    pub fn focused_window(&self) -> Option<WindowId> {
        self.focused
    }

    pub fn window(&self, id: WindowId) -> Option<&WindowState> {
        self.windows.get(&id)
    }

    pub fn output_geometry(&self, name: &str) -> Option<Rect> {
        self.outputs.get(name).copied()
    }

    pub fn add_output(&mut self, name: impl Into<String>, geometry: Rect) {
        self.outputs.insert(name.into(), geometry);
    }

    pub fn remove_output(&mut self, name: &str) {
        self.outputs.remove(name);
        if let Some(fallback) = self.outputs.keys().next().cloned() {
            for window in self.windows.values_mut().filter(|w| w.output == name) {
                window.output.clone_from(&fallback);
            }
        } else if self
            .focused
            .and_then(|id| self.windows.get(&id))
            .is_some_and(|window| window.output == name)
        {
            // Keep window metadata if the last output disconnects. It will be
            // remapped if that output returns; rendering has no target meanwhile.
            self.focused = None;
        }
    }

    pub fn set_workspace_config(
        &mut self,
        workspace: u8,
        config: WorkspaceConfig,
    ) -> Result<(), WindowError> {
        if !self.workspaces.contains_key(&workspace) {
            return Err(WindowError::InvalidWorkspace);
        }
        config
            .validate()
            .map_err(|_| WindowError::InvalidWorkspace)?;
        self.workspaces.insert(workspace, config);
        Ok(())
    }

    pub fn add_window(
        &mut self,
        id: WindowId,
        output: impl Into<String>,
    ) -> Result<(), WindowError> {
        let output = output.into();
        if !self.outputs.contains_key(&output) {
            return Err(WindowError::UnknownOutput);
        }
        if self.windows.contains_key(&id) {
            return Err(WindowError::DuplicateWindow);
        }
        self.windows.insert(
            id,
            WindowState {
                id,
                workspace: self.active_workspace,
                output,
                floating: false,
                fullscreen: false,
                floating_rect: None,
            },
        );
        self.focused = Some(id);
        Ok(())
    }

    pub fn close_window(&mut self, id: WindowId) -> Result<(), WindowError> {
        if self.windows.remove(&id).is_none() {
            return Err(WindowError::UnknownWindow);
        }
        if self.focused == Some(id) {
            self.focused = self
                .windows
                .values()
                .find(|window| window.workspace == self.active_workspace)
                .map(|window| window.id);
        }
        Ok(())
    }

    pub fn focus(&mut self, id: WindowId) -> Result<(), WindowError> {
        let window = self.windows.get(&id).ok_or(WindowError::UnknownWindow)?;
        self.active_workspace = window.workspace;
        self.focused = Some(id);
        Ok(())
    }

    pub fn switch_workspace(&mut self, workspace: u8) -> Result<(), WindowError> {
        if !self.workspaces.contains_key(&workspace) {
            return Err(WindowError::InvalidWorkspace);
        }
        self.active_workspace = workspace;
        if self.focused.is_some_and(|id| {
            self.windows
                .get(&id)
                .is_none_or(|window| window.workspace != workspace)
        }) {
            self.focused = self
                .windows
                .values()
                .find(|window| window.workspace == workspace)
                .map(|window| window.id);
        }
        Ok(())
    }

    pub fn move_to_workspace(&mut self, id: WindowId, workspace: u8) -> Result<(), WindowError> {
        if !self.workspaces.contains_key(&workspace) {
            return Err(WindowError::InvalidWorkspace);
        }
        self.windows
            .get_mut(&id)
            .ok_or(WindowError::UnknownWindow)?
            .workspace = workspace;
        if self.focused == Some(id) && workspace != self.active_workspace {
            self.focused = self
                .windows
                .values()
                .find(|window| window.workspace == self.active_workspace)
                .map(|window| window.id);
        }
        Ok(())
    }

    pub fn set_floating(&mut self, id: WindowId, floating: bool) -> Result<(), WindowError> {
        self.windows
            .get_mut(&id)
            .ok_or(WindowError::UnknownWindow)?
            .floating = floating;
        Ok(())
    }

    pub fn set_fullscreen(&mut self, id: WindowId, fullscreen: bool) -> Result<(), WindowError> {
        self.windows
            .get_mut(&id)
            .ok_or(WindowError::UnknownWindow)?
            .fullscreen = fullscreen;
        Ok(())
    }

    /// Calculate the visible window geometry for one output and workspace.
    /// The compositor applies these logical-pixel rectangles as xdg configure
    /// sizes and positions; a 2 px default gap keeps the desktop edge compact.
    pub fn layout(&self, output: &str, workspace: u8) -> Vec<(WindowId, Rect)> {
        let Some(output_rect) = self.outputs.get(output).copied() else {
            return Vec::new();
        };
        let Some(config) = self.workspaces.get(&workspace) else {
            return Vec::new();
        };
        let mut windows: Vec<_> = self
            .windows
            .values()
            .filter(|window| window.output == output && window.workspace == workspace)
            .collect();
        windows.sort_by_key(|window| window.id);

        if let Some(fullscreen) = windows.iter().find(|window| window.fullscreen) {
            return vec![(fullscreen.id, output_rect)];
        }

        let gap = config.gap_px;
        let usable = output_rect.inset(gap);
        let tiled: Vec<_> = windows
            .iter()
            .copied()
            .filter(|window| !window.floating)
            .collect();
        let floating: Vec<_> = windows
            .iter()
            .copied()
            .filter(|window| window.floating)
            .collect();
        let mut result = Vec::with_capacity(windows.len());

        match config.layout {
            Layout::Floating => {
                for window in &tiled {
                    result.push((window.id, default_floating_rect(usable, result.len())));
                }
            }
            Layout::Columns => {
                append_columns(&mut result, &tiled, usable, gap);
            }
            Layout::MasterStack => {
                append_master_stack(&mut result, &tiled, usable, gap, config.master_ratio_millis);
            }
        }
        for window in floating {
            result.push((
                window.id,
                window
                    .floating_rect
                    .map(|rect| clamp_rect(rect, usable))
                    .unwrap_or_else(|| default_floating_rect(usable, result.len())),
            ));
        }
        result
    }
}

fn append_columns(
    output: &mut Vec<(WindowId, Rect)>,
    windows: &[&WindowState],
    area: Rect,
    gap: i32,
) {
    if windows.is_empty() {
        return;
    }
    let columns = windows.len() as i32;
    let available = (area.width - gap * (columns - 1)).max(columns);
    let base = available / columns;
    let remainder = available % columns;
    let mut x = area.x;
    for (index, window) in windows.iter().enumerate() {
        let width = base + i32::from((index as i32) < remainder);
        output.push((
            window.id,
            Rect {
                x,
                y: area.y,
                width,
                height: area.height,
            },
        ));
        x += width + gap;
    }
}

fn append_master_stack(
    output: &mut Vec<(WindowId, Rect)>,
    windows: &[&WindowState],
    area: Rect,
    gap: i32,
    ratio_millis: u16,
) {
    match windows.len() {
        0 => {}
        1 => output.push((windows[0].id, area)),
        count => {
            let master_width = ((area.width - gap).max(2) * i32::from(ratio_millis) / 1000)
                .clamp(1, area.width - gap - 1);
            output.push((
                windows[0].id,
                Rect {
                    width: master_width,
                    ..area
                },
            ));
            let stack_x = area.x + master_width + gap;
            let stack_width = area.width - master_width - gap;
            let stack_count = count as i32 - 1;
            let stack_height =
                (area.height - gap * (stack_count - 1)).max(stack_count) / stack_count;
            let remainder = (area.height - gap * (stack_count - 1)).max(stack_count) % stack_count;
            let mut y = area.y;
            for (index, window) in windows[1..].iter().enumerate() {
                let height = stack_height + i32::from((index as i32) < remainder);
                output.push((
                    window.id,
                    Rect {
                        x: stack_x,
                        y,
                        width: stack_width,
                        height,
                    },
                ));
                y += height + gap;
            }
        }
    }
}

fn default_floating_rect(area: Rect, index: usize) -> Rect {
    let width = (area.width * 2 / 3).clamp(1, area.width);
    let height = (area.height * 2 / 3).clamp(1, area.height);
    let offset = (index as i32 * 24)
        .min((area.width - width).max(0) / 2)
        .min((area.height - height).max(0) / 2);
    Rect {
        x: area.x + (area.width - width) / 2 + offset,
        y: area.y + (area.height - height) / 2 + offset.min((area.height - height).max(0)),
        width,
        height,
    }
}

fn clamp_rect(rect: Rect, area: Rect) -> Rect {
    let width = rect.width.clamp(1, area.width);
    let height = rect.height.clamp(1, area.height);
    Rect {
        x: rect.x.clamp(area.x, area.x + area.width - width),
        y: rect.y.clamp(area.y, area.y + area.height - height),
        width,
        height,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AnimationConfig {
    pub enabled: bool,
    pub window_ms: u16,
    pub workspace_ms: u16,
    pub fps_cap: u8,
}

impl Default for AnimationConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            window_ms: 160,
            workspace_ms: 220,
            fps_cap: 60,
        }
    }
}

impl AnimationConfig {
    pub fn validate(&self) -> Result<(), &'static str> {
        if !(60..=500).contains(&self.window_ms) || !(80..=700).contains(&self.workspace_ms) {
            return Err("animation durations are outside supported limits");
        }
        if !(24..=120).contains(&self.fps_cap) {
            return Err("fps_cap must be between 24 and 120");
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct RectTransition {
    from: Rect,
    to: Rect,
    started: Instant,
    duration: Duration,
}

impl RectTransition {
    pub fn new(from: Rect, to: Rect, started: Instant, duration: Duration) -> Self {
        Self {
            from,
            to,
            started,
            duration,
        }
    }

    /// Cubic ease-out interpolation. Call only while visible; completed and
    /// suspended windows need no timer or frame callback.
    pub fn sample(&self, now: Instant) -> (Rect, bool) {
        if self.duration.is_zero() || now >= self.started + self.duration {
            return (self.to, true);
        }
        let progress =
            now.saturating_duration_since(self.started).as_secs_f64() / self.duration.as_secs_f64();
        let eased = 1.0 - (1.0 - progress).powi(3);
        let mix = |start: i32, end: i32| {
            (f64::from(start) + f64::from(end - start) * eased).round() as i32
        };
        (
            Rect {
                x: mix(self.from.x, self.to.x),
                y: mix(self.from.y, self.to.y),
                width: mix(self.from.width, self.to.width).max(1),
                height: mix(self.from.height, self.to.height).max(1),
            },
            false,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manager_with_output() -> WindowManager {
        let mut manager = WindowManager::default();
        manager.add_output("DP-1", Rect::new(0, 0, 1920, 1080).unwrap());
        manager
    }

    #[test]
    fn first_window_uses_compact_edges_and_master_stack_splits_windows() {
        let mut manager = manager_with_output();
        manager.add_window(WindowId(1), "DP-1").unwrap();
        assert_eq!(
            manager.layout("DP-1", 1),
            vec![(WindowId(1), Rect::new(2, 2, 1916, 1076).unwrap())]
        );
        manager.add_window(WindowId(2), "DP-1").unwrap();
        let layout = manager.layout("DP-1", 1);
        assert_eq!(layout.len(), 2);
        assert_eq!(layout[0].1.x, 2);
        assert_eq!(layout[0].1.width, 1052);
        assert_eq!(layout[1].1.x, 1056);
        assert!(
            layout
                .iter()
                .all(|(_, rect)| rect.width > 0 && rect.height > 0)
        );
    }

    #[test]
    fn workspace_focus_and_window_moves_are_owned_by_land() {
        let mut manager = manager_with_output();
        manager.add_window(WindowId(1), "DP-1").unwrap();
        manager.add_window(WindowId(2), "DP-1").unwrap();
        manager.move_to_workspace(WindowId(2), 2).unwrap();
        manager.switch_workspace(2).unwrap();
        assert_eq!(manager.active_workspace(), 2);
        assert_eq!(manager.focused_window(), Some(WindowId(2)));
        assert_eq!(manager.layout("DP-1", 1).len(), 1);
        assert_eq!(manager.layout("DP-1", 2).len(), 1);
    }

    #[test]
    fn fullscreen_takes_the_output_and_floating_windows_keep_their_geometry() {
        let mut manager = manager_with_output();
        manager.add_window(WindowId(1), "DP-1").unwrap();
        manager.add_window(WindowId(2), "DP-1").unwrap();
        manager.set_floating(WindowId(2), true).unwrap();
        manager.set_fullscreen(WindowId(2), true).unwrap();
        assert_eq!(
            manager.layout("DP-1", 1),
            vec![(WindowId(2), Rect::new(0, 0, 1920, 1080).unwrap())]
        );
    }

    #[test]
    fn transitions_are_bounded_and_finish_on_the_target_geometry() {
        let from = Rect::new(0, 0, 100, 100).unwrap();
        let to = Rect::new(40, 20, 200, 180).unwrap();
        let start = Instant::now();
        let transition = RectTransition::new(from, to, start, Duration::from_millis(200));
        let (middle, done) = transition.sample(start + Duration::from_millis(100));
        assert!(!done);
        assert!(middle.x > 0 && middle.x < to.x);
        assert_eq!(
            transition.sample(start + Duration::from_millis(201)),
            (to, true)
        );
    }

    #[test]
    fn invalid_layout_and_animation_values_are_rejected() {
        assert!(
            WorkspaceConfig {
                master_ratio_millis: 950,
                ..WorkspaceConfig::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            AnimationConfig {
                fps_cap: 144,
                ..AnimationConfig::default()
            }
            .validate()
            .is_err()
        );
        assert_eq!(
            WindowManager::default().switch_workspace(10),
            Err(WindowError::InvalidWorkspace)
        );
    }
}

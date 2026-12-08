use gtk::{gdk, gio, glib, prelude::*};
use gtk4_layer_shell::LayerShell;
use onyx_core::event::{EventEnvelope, OnyxEvent};
use onyx_pulse::PulseClient;
use std::{
    cell::RefCell,
    fs, process,
    rc::Rc,
    thread,
    time::{Duration, Instant},
};

use onyx_shell::{ShellConfig, WidgetConfig, WidgetKind, pulse_socket_path};

#[derive(Debug)]
enum ShellCommand {
    Workspace(u32),
}

struct PanelHandle {
    window: gtk::ApplicationWindow,
    dock: Option<gtk::ApplicationWindow>,
    workspace_buttons: Vec<gtk::Button>,
    workspace: u32,
    status: gtk::Label,
    clock: gtk::Label,
    clock_timer: Option<glib::SourceId>,
    fullscreen: bool,
    widgets: Vec<WidgetHandle>,
    notification_list: gtk::ListBox,
}

struct WidgetHandle {
    window: gtk::ApplicationWindow,
    workspace: Option<u32>,
    refresh_ms: u32,
    update: Rc<dyn Fn()>,
    timer: Option<glib::SourceId>,
    active: bool,
}

#[derive(Debug, Clone)]
struct NotificationRecord {
    id: u32,
    title: String,
    body: String,
}

#[derive(Default)]
struct SystemProvider {
    last_sample: Option<Instant>,
    previous_cpu: Option<(u64, u64)>,
    cpu_percent: Option<f64>,
    memory_percent: Option<f64>,
}

impl SystemProvider {
    fn snapshot(&mut self) -> (Option<f64>, Option<f64>) {
        let now = Instant::now();
        if self
            .last_sample
            .is_some_and(|last| now.duration_since(last) < Duration::from_secs(1))
        {
            return (self.cpu_percent, self.memory_percent);
        }
        if let Some((total, idle)) = read_cpu_counters() {
            if let Some((old_total, old_idle)) = self.previous_cpu {
                if total > old_total && idle >= old_idle {
                    self.cpu_percent =
                        Some(100.0 * (1.0 - (idle - old_idle) as f64 / (total - old_total) as f64));
                }
            }
            self.previous_cpu = Some((total, idle));
        }
        self.memory_percent = read_memory_usage();
        self.last_sample = Some(now);
        (self.cpu_percent, self.memory_percent)
    }
}

fn main() -> glib::ExitCode {
    let config = match ShellConfig::load_user() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("ONYX Shell: {error}");
            return glib::ExitCode::FAILURE;
        }
    };
    let app = gtk::Application::builder()
        .application_id("org.onyx.Shell")
        .build();
    app.connect_activate(move |app| activate(app, config.clone()));
    app.run()
}

fn activate(app: &gtk::Application, config: ShellConfig) {
    let display = match gdk::Display::default() {
        Some(display) => display,
        None => {
            eprintln!("ONYX Shell: no graphical display is available");
            app.quit();
            return;
        }
    };
    if !gtk4_layer_shell::is_supported() {
        eprintln!(
            "ONYX Shell: this compositor does not support Wayland layer-shell (GNOME Wayland and X11 are unsupported)"
        );
        app.quit();
        return;
    }
    apply_theme(&display, config.accent);

    let (pulse_tx, pulse_rx) = async_channel::unbounded::<EventEnvelope>();
    let (command_tx, command_rx) = async_channel::unbounded::<ShellCommand>();
    spawn_pulse_bridge(pulse_tx, command_rx);
    let system_provider = Rc::new(RefCell::new(SystemProvider::default()));
    let notifications: Rc<RefCell<Vec<NotificationRecord>>> = Rc::new(RefCell::new(Vec::new()));

    let panels: Rc<RefCell<Vec<PanelHandle>>> = Rc::new(RefCell::new(Vec::new()));
    let monitor_model = display.monitors();
    for index in 0..monitor_model.n_items() {
        if let Some(item) = monitor_model.item(index) {
            if let Ok(monitor) = item.downcast::<gdk::Monitor>() {
                let name = monitor
                    .connector()
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| format!("output-{index}"));
                let mut panel = build_panel(
                    app,
                    &monitor,
                    &name,
                    index == 0,
                    &config,
                    command_tx.clone(),
                    system_provider.clone(),
                    notifications.clone(),
                );
                present_panel(&mut panel);
                panels.borrow_mut().push(panel);
            }
        }
    }
    if panels.borrow().is_empty() {
        eprintln!("ONYX Shell: no active monitor was found");
        app.quit();
        return;
    }

    let panels_for_changes = panels.clone();
    let app_for_changes = app.clone();
    let config_for_changes = config.clone();
    let commands_for_changes = command_tx.clone();
    let system_for_changes = system_provider.clone();
    let notifications_for_changes = notifications.clone();
    monitor_model.connect_items_changed(move |model, _, _, _| {
        // Rebuild the small panel set when outputs are added or removed.
        // GTK owns the monitor model and this callback runs on its main context.
        for mut panel in panels_for_changes.borrow_mut().drain(..) {
            close_panel(&mut panel);
        }
        for index in 0..model.n_items() {
            if let Some(item) = model.item(index) {
                if let Ok(monitor) = item.downcast::<gdk::Monitor>() {
                    let name = monitor
                        .connector()
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| format!("output-{index}"));
                    let mut panel = build_panel(
                        &app_for_changes,
                        &monitor,
                        &name,
                        index == 0,
                        &config_for_changes,
                        commands_for_changes.clone(),
                        system_for_changes.clone(),
                        notifications_for_changes.clone(),
                    );
                    present_panel(&mut panel);
                    panels_for_changes.borrow_mut().push(panel);
                }
            }
        }
    });

    let notifications_for_events = notifications.clone();
    let app_for_events = app.clone();
    glib::MainContext::default().spawn_local(async move {
        while let Ok(envelope) = pulse_rx.recv().await {
            match envelope.event {
                OnyxEvent::WorkspaceChanged { current, .. } => {
                    for panel in panels.borrow_mut().iter_mut() {
                        set_workspace(panel, current);
                    }
                }
                OnyxEvent::FullscreenEntered { .. } => {
                    for panel in panels.borrow_mut().iter_mut() {
                        set_panel_fullscreen(panel, true);
                    }
                }
                OnyxEvent::FullscreenExited { .. } => {
                    for panel in panels.borrow_mut().iter_mut() {
                        set_panel_fullscreen(panel, false);
                    }
                }
                OnyxEvent::ComponentReady { component_id } => {
                    for panel in panels.borrow().iter() {
                        panel.status.set_text(&format!("{component_id} ready"));
                    }
                }
                OnyxEvent::ComponentFailed {
                    component_id,
                    error_code,
                } => {
                    for panel in panels.borrow().iter() {
                        panel
                            .status
                            .set_text(&format!("{component_id} failed ({error_code})"));
                    }
                }
                OnyxEvent::VolumeChanged { percent } => {
                    show_osd(&app_for_events, &format!("Volume: {percent}%"));
                    for panel in panels.borrow().iter() {
                        panel.status.set_text(&format!("Volume: {percent}%"));
                    }
                }
                OnyxEvent::BrightnessChanged { percent } => {
                    show_osd(&app_for_events, &format!("Brightness: {percent}%"));
                    for panel in panels.borrow().iter() {
                        panel.status.set_text(&format!("Brightness: {percent}%"));
                    }
                }
                OnyxEvent::MediaStatusChanged {
                    title,
                    artist,
                    playing,
                } => {
                    let label = artist
                        .map(|artist| format!("{title} — {artist}"))
                        .unwrap_or(title);
                    let prefix = if playing { "Playing" } else { "Paused" };
                    show_osd(&app_for_events, &format!("{prefix}: {label}"));
                    for panel in panels.borrow().iter() {
                        panel.status.set_text(&format!("{prefix}: {label}"));
                    }
                }
                OnyxEvent::NotificationAdded { id, title, body } => {
                    notifications_for_events
                        .borrow_mut()
                        .push(NotificationRecord {
                            id,
                            title: title.clone(),
                            body: body.clone(),
                        });
                    for panel in panels.borrow().iter() {
                        panel.status.set_text(&format!("{title}: {body}"));
                        rebuild_notifications(&panel.notification_list, &notifications_for_events);
                    }
                }
                OnyxEvent::NotificationDismissed { id } => {
                    notifications_for_events
                        .borrow_mut()
                        .retain(|notification| notification.id != id);
                    for panel in panels.borrow().iter() {
                        panel
                            .status
                            .set_text(&format!("Notification dismissed: {id}"));
                        rebuild_notifications(&panel.notification_list, &notifications_for_events);
                    }
                }
                _ => {}
            }
        }
    });
}

fn build_panel(
    app: &gtk::Application,
    monitor: &gdk::Monitor,
    monitor_name: &str,
    is_primary: bool,
    config: &ShellConfig,
    command_tx: async_channel::Sender<ShellCommand>,
    system_provider: Rc<RefCell<SystemProvider>>,
    notifications: Rc<RefCell<Vec<NotificationRecord>>>,
) -> PanelHandle {
    let height = config.height_for(monitor_name);
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("ONYX Panel")
        .default_height(height as i32)
        .build();
    window.set_decorated(false);
    window.set_resizable(false);

    window.init_layer_shell();
    window.set_namespace(Some("onyx-panel"));
    window.set_layer(gtk4_layer_shell::Layer::Top);
    window.set_monitor(Some(monitor));
    window.set_anchor(gtk4_layer_shell::Edge::Left, true);
    window.set_anchor(gtk4_layer_shell::Edge::Right, true);
    window.set_anchor(gtk4_layer_shell::Edge::Top, true);
    window.set_exclusive_zone(height as i32);

    let root = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    root.add_css_class("onyx-panel");
    root.set_margin_start(10);
    root.set_margin_end(10);
    root.set_margin_top(4);
    root.set_margin_bottom(4);

    let launcher = build_launcher(config.app_catalog_limit);
    root.append(&launcher);
    let mut workspace_buttons = Vec::new();
    let workspace_box = gtk::Box::new(gtk::Orientation::Horizontal, 3);
    for id in 1..=config.workspaces {
        let button = gtk::Button::with_label(&id.to_string());
        button.set_tooltip_text(Some(&format!("Switch to workspace {id}")));
        let tx = command_tx.clone();
        button.connect_clicked(move |_| {
            let _ = tx.try_send(ShellCommand::Workspace(id));
        });
        workspace_box.append(&button);
        workspace_buttons.push(button);
    }
    root.append(&workspace_box);

    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    root.append(&spacer);
    let status = gtk::Label::new(Some("Pulse: connecting"));
    root.append(&status);
    let (notification_button, notification_list) = build_notification_center(notifications.clone());
    root.append(&notification_button);
    rebuild_notifications(&notification_list, &notifications);
    let clock = gtk::Label::new(None);
    root.append(&clock);

    window.set_child(Some(&root));
    let dock = build_dock(app, monitor, monitor_name, config);
    let widgets = build_widgets(
        app,
        monitor,
        monitor_name,
        is_primary,
        config,
        system_provider,
    );
    let mut panel = PanelHandle {
        window,
        dock,
        workspace_buttons,
        workspace: 1,
        status,
        clock,
        clock_timer: None,
        fullscreen: false,
        widgets,
        notification_list,
    };
    set_workspace(&mut panel, 1);
    panel
}

fn build_notification_center(
    notifications: Rc<RefCell<Vec<NotificationRecord>>>,
) -> (gtk::Button, gtk::ListBox) {
    let button = gtk::Button::with_label("Notifications");
    let popover = gtk::Popover::new();
    let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
    content.set_margin_top(8);
    content.set_margin_bottom(8);
    content.set_margin_start(8);
    content.set_margin_end(8);
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    content.append(&list);
    popover.set_child(Some(&content));
    popover.set_parent(&button);
    rebuild_notifications(&list, &notifications);
    let popover_for_button = popover.clone();
    button.connect_clicked(move |_| popover_for_button.popup());
    (button, list)
}

fn rebuild_notifications(
    list: &gtk::ListBox,
    notifications: &Rc<RefCell<Vec<NotificationRecord>>>,
) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
    let history = notifications.borrow();
    if history.is_empty() {
        let row = gtk::Label::new(Some("No notifications"));
        row.set_halign(gtk::Align::Start);
        list.append(&row);
        return;
    }
    for notification in history.iter().rev().take(64) {
        let row = gtk::Box::new(gtk::Orientation::Vertical, 2);
        let title = gtk::Label::builder()
            .label(&notification.title)
            .halign(gtk::Align::Start)
            .build();
        title.add_css_class("onyx-widget-title");
        let body = gtk::Label::builder()
            .label(&notification.body)
            .halign(gtk::Align::Start)
            .wrap(true)
            .build();
        row.append(&title);
        row.append(&body);
        list.append(&row);
    }
}

fn present_panel(panel: &mut PanelHandle) {
    panel.window.present();
    if let Some(dock) = &panel.dock {
        dock.present();
    }
    update_clock(&panel.clock);
    panel.clock_timer = Some(glib::timeout_add_seconds_local(30, {
        let clock = panel.clock.clone();
        move || {
            update_clock(&clock);
            glib::ControlFlow::Continue
        }
    }));
    refresh_widget_visibility(panel);
}

fn close_panel(panel: &mut PanelHandle) {
    if let Some(timer) = panel.clock_timer.take() {
        timer.remove();
    }
    for widget in &mut panel.widgets {
        if let Some(timer) = widget.timer.take() {
            timer.remove();
        }
        widget.window.close();
    }
    panel.window.close();
    if let Some(dock) = panel.dock.take() {
        dock.close();
    }
}

fn set_panel_fullscreen(panel: &mut PanelHandle, fullscreen: bool) {
    panel.fullscreen = fullscreen;
    panel.window.set_visible(!fullscreen);
    if let Some(dock) = &panel.dock {
        dock.set_visible(!fullscreen);
    }
    if fullscreen {
        if let Some(timer) = panel.clock_timer.take() {
            timer.remove();
        }
    } else {
        update_clock(&panel.clock);
        if panel.clock_timer.is_none() {
            panel.clock_timer = Some(glib::timeout_add_seconds_local(30, {
                let clock = panel.clock.clone();
                move || {
                    update_clock(&clock);
                    glib::ControlFlow::Continue
                }
            }));
        }
    }
    refresh_widget_visibility(panel);
}

fn build_dock(
    app: &gtk::Application,
    monitor: &gdk::Monitor,
    monitor_name: &str,
    config: &ShellConfig,
) -> Option<gtk::ApplicationWindow> {
    if !config.dock_enabled_for(monitor_name) {
        return None;
    }
    let apps = config.pinned_for(monitor_name);
    if apps.is_empty() {
        return None;
    }

    let height = config.dock_height_for(monitor_name);
    let dock = gtk::ApplicationWindow::builder()
        .application(app)
        .title("ONYX Dock")
        .default_height(height as i32)
        .build();
    dock.set_decorated(false);
    dock.set_resizable(false);
    dock.init_layer_shell();
    dock.set_namespace(Some("onyx-dock"));
    dock.set_layer(gtk4_layer_shell::Layer::Top);
    dock.set_monitor(Some(monitor));
    dock.set_anchor(gtk4_layer_shell::Edge::Left, true);
    dock.set_anchor(gtk4_layer_shell::Edge::Right, true);
    dock.set_anchor(gtk4_layer_shell::Edge::Bottom, true);
    dock.set_exclusive_zone(height as i32);

    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.add_css_class("onyx-dock");
    row.set_halign(gtk::Align::Center);
    row.set_valign(gtk::Align::Center);
    row.set_margin_start(12);
    row.set_margin_end(12);
    row.set_margin_top(6);
    row.set_margin_bottom(6);
    for app_id in apps {
        let label = app_id
            .strip_suffix(".desktop")
            .unwrap_or(app_id)
            .rsplit('.')
            .next()
            .unwrap_or(app_id);
        let button = gtk::Button::with_label(label);
        button.set_tooltip_text(Some(app_id));
        let id = app_id.clone();
        button.connect_clicked(move |_| launch_app_id(&id));
        row.append(&button);
    }
    dock.set_child(Some(&row));
    Some(dock)
}

fn show_osd(app: &gtk::Application, text: &str) {
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("ONYX OSD")
        .default_width(320)
        .default_height(80)
        .build();
    window.set_decorated(false);
    window.init_layer_shell();
    window.set_namespace(Some("onyx-osd"));
    window.set_layer(gtk4_layer_shell::Layer::Overlay);
    window.set_anchor(gtk4_layer_shell::Edge::Bottom, true);
    window.set_margin_bottom(96);
    let label = gtk::Label::builder()
        .label(text)
        .halign(gtk::Align::Center)
        .valign(gtk::Align::Center)
        .build();
    label.add_css_class("onyx-widget-card");
    window.set_child(Some(&label));
    window.present();
    glib::timeout_add_seconds_local_once(3, move || window.close());
}

fn apply_theme(display: &gdk::Display, accent: [u8; 3]) {
    let provider = gtk::CssProvider::new();
    let css = format!(
        ".onyx-panel, .onyx-dock {{ background-color: rgba(18, 22, 30, 0.96); color: #eef2f8; border: 1px solid rgb({}, {}, {}); border-radius: 12px; }} .onyx-panel button, .onyx-dock button {{ color: #eef2f8; }} .onyx-widget-window {{ background-color: transparent; }} .onyx-widget-card {{ background-color: rgba(18, 22, 30, 0.92); color: #eef2f8; border: 1px solid rgb({}, {}, {}); border-radius: 12px; padding: 14px; }} .onyx-widget-title {{ color: #b7c1d0; font-size: 0.85em; }} .onyx-widget-value {{ color: #f3f6fb; font-size: 1.8em; font-weight: 600; }}",
        accent[0], accent[1], accent[2], accent[0], accent[1], accent[2]
    );
    provider.load_from_data(&css);
    gtk::style_context_add_provider_for_display(
        display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

fn build_launcher(limit: usize) -> gtk::Button {
    let button = gtk::Button::with_label("ONYX");
    button.set_tooltip_text(Some("Open application launcher"));
    let popover = gtk::Popover::new();
    let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
    content.set_margin_top(8);
    content.set_margin_bottom(8);
    content.set_margin_start(8);
    content.set_margin_end(8);
    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some("Search applications"));
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    content.append(&search);
    content.append(&list);
    popover.set_child(Some(&content));
    popover.set_parent(&button);

    let popover_for_rows = popover.clone();
    let rebuild = {
        let list = list.clone();
        move |query: String| {
            while let Some(child) = list.first_child() {
                list.remove(&child);
            }
            let query = query.to_lowercase();
            let mut apps = gio::AppInfo::all();
            apps.sort_by_key(|app| app.display_name().to_lowercase());
            for app in apps
                .into_iter()
                .filter(|app| {
                    app.should_show()
                        && (query.is_empty()
                            || app.display_name().to_lowercase().contains(&query)
                            || app
                                .id()
                                .map(|id| id.to_string().to_lowercase().contains(&query))
                                .unwrap_or(false))
                })
                .take(limit)
            {
                let row = gtk::Button::with_label(&app.display_name());
                row.set_halign(gtk::Align::Fill);
                let selected = app.clone();
                let popover = popover_for_rows.clone();
                row.connect_clicked(move |_| {
                    let _ = selected.launch(&[], gio::AppLaunchContext::NONE);
                    popover.popdown();
                });
                list.append(&row);
            }
        }
    };
    rebuild(String::new());
    search.connect_search_changed(move |entry| rebuild(entry.text().to_string()));
    let popover_for_button = popover.clone();
    button.connect_clicked(move |_| popover_for_button.popup());
    button
}

fn launch_app_id(app_id: &str) {
    if let Some(app) = gio::AppInfo::all().into_iter().find(|app| {
        app.id().as_deref() == Some(app_id)
            || app
                .id()
                .map(|id| id.trim_end_matches(".desktop") == app_id.trim_end_matches(".desktop"))
                .unwrap_or(false)
    }) {
        if let Err(error) = app.launch(&[], gio::AppLaunchContext::NONE) {
            eprintln!("ONYX Shell: could not start {app_id}: {error}");
        }
    } else {
        eprintln!("ONYX Shell: application '{app_id}' is not installed");
    }
}

fn update_clock(label: &gtk::Label) {
    let now = glib::DateTime::now_local().and_then(|date| date.format("%H:%M"));
    label.set_text(now.as_deref().unwrap_or("--:--"));
}

fn set_workspace(panel: &mut PanelHandle, workspace_id: u32) {
    panel.workspace = workspace_id;
    for (index, button) in panel.workspace_buttons.iter().enumerate() {
        if index as u32 + 1 == workspace_id {
            button.add_css_class("suggested-action");
        } else {
            button.remove_css_class("suggested-action");
        }
    }
    refresh_widget_visibility(panel);
}

fn refresh_widget_visibility(panel: &mut PanelHandle) {
    let workspace = panel.workspace;
    let visible = !panel.fullscreen;
    for widget in &mut panel.widgets {
        let should_show = visible && widget.workspace.is_none_or(|target| target == workspace);
        set_widget_active(widget, should_show);
    }
}

fn set_widget_active(widget: &mut WidgetHandle, active: bool) {
    if widget.active == active {
        return;
    }
    widget.active = active;
    if active {
        widget.window.present();
        (widget.update)();
        let update = widget.update.clone();
        widget.timer = Some(glib::timeout_add_local(
            Duration::from_millis(widget.refresh_ms as u64),
            move || {
                update();
                glib::ControlFlow::Continue
            },
        ));
    } else {
        widget.window.set_visible(false);
        if let Some(timer) = widget.timer.take() {
            timer.remove();
        }
    }
}

fn build_widgets(
    app: &gtk::Application,
    monitor: &gdk::Monitor,
    monitor_name: &str,
    is_primary: bool,
    config: &ShellConfig,
    system_provider: Rc<RefCell<SystemProvider>>,
) -> Vec<WidgetHandle> {
    let mut definitions: Vec<_> = config
        .widgets
        .iter()
        .filter(|widget| widget.enabled)
        .filter(|widget| match widget.monitor.as_deref() {
            Some(name) => name == monitor_name,
            None => is_primary,
        })
        .collect();
    definitions.sort_by_key(|widget| widget.z_order);
    definitions
        .into_iter()
        .map(|widget| build_widget(app, monitor, widget, system_provider.clone()))
        .collect()
}

fn build_widget(
    app: &gtk::Application,
    monitor: &gdk::Monitor,
    config: &WidgetConfig,
    system_provider: Rc<RefCell<SystemProvider>>,
) -> WidgetHandle {
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title(format!("ONYX Widget {}", config.id))
        .default_width(config.width as i32)
        .default_height(config.height as i32)
        .build();
    window.set_decorated(false);
    window.set_resizable(false);
    window.add_css_class("onyx-widget-window");
    window.init_layer_shell();
    window.set_namespace(Some("onyx-widget"));
    window.set_layer(gtk4_layer_shell::Layer::Bottom);
    window.set_monitor(Some(monitor));
    window.set_anchor(gtk4_layer_shell::Edge::Left, true);
    window.set_anchor(gtk4_layer_shell::Edge::Top, true);
    window.set_margin(gtk4_layer_shell::Edge::Left, config.x);
    window.set_margin(gtk4_layer_shell::Edge::Top, config.y);
    window.set_exclusive_zone(0);

    let card = gtk::Box::new(gtk::Orientation::Vertical, 6);
    card.add_css_class("onyx-widget-card");
    card.set_halign(gtk::Align::Fill);
    card.set_valign(gtk::Align::Fill);
    let update: Rc<dyn Fn()> = match config.kind {
        WidgetKind::Clock => {
            let seconds = config.seconds;
            let title = gtk::Label::new(Some("LOCAL TIME"));
            title.add_css_class("onyx-widget-title");
            title.set_halign(gtk::Align::Start);
            let value = gtk::Label::new(None);
            value.add_css_class("onyx-widget-value");
            value.set_halign(gtk::Align::Start);
            let date = gtk::Label::new(None);
            date.add_css_class("onyx-widget-title");
            date.set_halign(gtk::Align::Start);
            card.append(&title);
            card.append(&value);
            card.append(&date);
            Rc::new(move || {
                let format = if seconds { "%H:%M:%S" } else { "%H:%M" };
                let time = glib::DateTime::now_local().and_then(|now| now.format(format));
                let today = glib::DateTime::now_local().and_then(|now| now.format("%A, %d %B"));
                value.set_text(time.as_deref().unwrap_or("--:--"));
                date.set_text(today.as_deref().unwrap_or(""));
            })
        }
        WidgetKind::System => {
            let title = gtk::Label::new(Some("SYSTEM"));
            title.add_css_class("onyx-widget-title");
            title.set_halign(gtk::Align::Start);
            let value = gtk::Label::new(None);
            value.add_css_class("onyx-widget-value");
            value.set_halign(gtk::Align::Start);
            value.set_wrap(true);
            card.append(&title);
            card.append(&value);
            let provider = system_provider.clone();
            Rc::new(move || {
                let (usage, memory) = provider.borrow_mut().snapshot();
                let memory = memory
                    .map(|percent| format!("{percent:.0}%"))
                    .unwrap_or_else(|| "—".into());
                value.set_text(&format!(
                    "CPU {}\nMemory {memory}",
                    usage
                        .map(|percent| format!("{percent:.0}%"))
                        .unwrap_or_else(|| "…".into())
                ));
            })
        }
    };
    update();
    window.set_child(Some(&card));
    let refresh_ms = if config.kind == WidgetKind::Clock && config.seconds {
        config.refresh_ms.min(1_000)
    } else {
        config.refresh_ms
    };
    WidgetHandle {
        window,
        workspace: config.workspace,
        refresh_ms,
        update,
        timer: None,
        active: false,
    }
}

fn read_cpu_counters() -> Option<(u64, u64)> {
    let stat = fs::read_to_string("/proc/stat").ok()?;
    let first = stat.lines().next()?.strip_prefix("cpu ")?;
    let values: Vec<u64> = first
        .split_whitespace()
        .filter_map(|value| value.parse().ok())
        .collect();
    if values.len() < 4 {
        return None;
    }
    let total = values.iter().sum();
    let idle = values[3] + values.get(4).copied().unwrap_or(0);
    Some((total, idle))
}

fn read_memory_usage() -> Option<f64> {
    let data = fs::read_to_string("/proc/meminfo").ok()?;
    let mut total = None;
    let mut available = None;
    for line in data.lines() {
        if let Some(value) = line.strip_prefix("MemTotal:") {
            total = value.split_whitespace().next()?.parse::<u64>().ok();
        }
        if let Some(value) = line.strip_prefix("MemAvailable:") {
            available = value.split_whitespace().next()?.parse::<u64>().ok();
        }
    }
    let total = total?;
    let available = available?;
    (total > 0).then_some(100.0 * (total.saturating_sub(available)) as f64 / total as f64)
}

fn spawn_pulse_bridge(
    event_tx: async_channel::Sender<EventEnvelope>,
    command_rx: async_channel::Receiver<ShellCommand>,
) {
    thread::Builder::new().name("onyx-pulse-ui".into()).spawn(move || {
        let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
            Ok(runtime) => runtime,
            Err(error) => {
                eprintln!("ONYX Shell: could not start Pulse runtime: {error}");
                return;
            }
        };
        runtime.block_on(async move {
            let mut retry_delay = 1u64;
            loop {
                match PulseClient::connect(pulse_socket_path(), "onyx-shell").await {
                    Ok(client) => {
                        let mut events = client.subscribe_events();
                        if let Err(error) = client.subscribe(
                            vec!["workspace_changed", "fullscreen_entered", "fullscreen_exited", "component_ready", "component_failed"].into_iter().map(str::to_owned).collect(),
                            Duration::from_secs(2),
                        ).await {
                            eprintln!("ONYX Shell: Pulse subscription failed: {error}");
                            tokio::time::sleep(Duration::from_secs(retry_delay)).await;
                            retry_delay = (retry_delay * 2).min(30);
                            continue;
                        }
                        retry_delay = 1;
                        let _ = event_tx.send(EventEnvelope::new("onyx-shell", OnyxEvent::ComponentReady { component_id: "pulse-bridge".into() }, None)).await;
                        loop {
                            tokio::select! {
                                command = command_rx.recv() => match command {
                                    Ok(ShellCommand::Workspace(current)) => {
                                        let _ = client.publish(EventEnvelope::new("onyx-shell", OnyxEvent::WorkspaceChanged { previous: 0, current }, None), Duration::from_secs(2)).await;
                                    }
                                    Err(_) => return,
                                },
                                event = events.recv() => match event {
                                    Ok(event) if event.source != "onyx-shell" => {
                                        let _ = event_tx.send(event).await;
                                    }
                                    Ok(_) => {},
                                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                                }
                            }
                        }
                    }
                    Err(error) => eprintln!("ONYX Shell: Pulse unavailable: {error}"),
                }
                let _ = event_tx
                    .send(EventEnvelope::new(
                        "onyx-shell",
                        OnyxEvent::ComponentFailed {
                            component_id: "pulse-bridge".into(),
                            error_code: 1,
                        },
                        None,
                    ))
                    .await;
                tokio::time::sleep(Duration::from_secs(retry_delay)).await;
                retry_delay = (retry_delay * 2).min(30);
            }
        });
    }).unwrap_or_else(|error| {
        eprintln!("ONYX Shell: could not start Pulse bridge: {error}");
        process::exit(1);
    });
}

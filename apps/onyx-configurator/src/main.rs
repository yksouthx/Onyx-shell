use gtk::{glib, prelude::*};
use onyx_core::config::config_dir;
use onyx_design::Theme;
use onyx_pulse::{PulseClient, PulsePayload};
use onyx_shell::{ShellConfig, save_shell_to};
use std::{path::PathBuf, time::Duration};

fn main() -> glib::ExitCode {
    let app = gtk::Application::builder()
        .application_id("org.onyx.Configurator")
        .build();
    app.connect_activate(build_window);
    app.run()
}

fn build_window(app: &gtk::Application) {
    let config = match ShellConfig::load_user() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("ONYX Configurator: {error}");
            app.quit();
            return;
        }
    };

    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("ONYX Configurator")
        .default_width(520)
        .default_height(360)
        .build();
    let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
    root.set_margin_top(16);
    root.set_margin_bottom(16);
    root.set_margin_start(16);
    root.set_margin_end(16);

    let heading = gtk::Label::builder()
        .label("Desktop appearance")
        .halign(gtk::Align::Start)
        .build();
    heading.add_css_class("title-2");
    root.append(&heading);

    let grid = gtk::Grid::builder()
        .column_spacing(12)
        .row_spacing(10)
        .build();
    let workspaces = gtk::SpinButton::with_range(1.0, 12.0, 1.0);
    workspaces.set_value(config.workspaces as f64);
    let panel_height = gtk::SpinButton::with_range(32.0, 96.0, 1.0);
    panel_height.set_value(config.panel_height as f64);
    let dock_enabled = gtk::Switch::new();
    dock_enabled.set_active(config.dock_enabled);
    dock_enabled.set_halign(gtk::Align::Start);
    let dock_height = gtk::SpinButton::with_range(40.0, 112.0, 1.0);
    dock_height.set_value(config.dock_height as f64);
    let accent = gtk::Entry::new();
    accent.set_text(&format!(
        "{},{},{}",
        config.accent[0], config.accent[1], config.accent[2]
    ));
    accent.set_placeholder_text(Some("RGB, for example 100,158,255"));
    let theme = gtk::ComboBoxText::new();
    for preset in Theme::all() {
        theme.append(Some(preset.id()), preset.id());
    }
    let selected = Theme::parse(&config.theme).unwrap_or(Theme::ClassicMono);
    theme.set_active_id(Some(selected.id()));
    let accent_for_theme = accent.clone();
    theme.connect_changed(move |combo| {
        if let Some(id) = combo.active_id()
            && let Some(preset) = Theme::parse(id.as_str())
        {
            let rgb = preset.accent();
            accent_for_theme.set_text(&format!("{},{},{}", rgb[0], rgb[1], rgb[2]));
        }
    });

    add_row(&grid, 0, "Theme", &theme);
    add_row(&grid, 1, "Workspaces", &workspaces);
    add_row(&grid, 2, "Panel height", &panel_height);
    add_row(&grid, 3, "Dock enabled", &dock_enabled);
    add_row(&grid, 4, "Dock height", &dock_height);
    add_row(&grid, 5, "Accent RGB", &accent);
    root.append(&grid);

    let status = gtk::Label::builder()
        .label("Runtime status: checking")
        .halign(gtk::Align::Start)
        .build();
    root.append(&status);

    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    actions.set_halign(gtk::Align::End);
    let save = gtk::Button::with_label("Save");
    actions.append(&save);
    root.append(&actions);

    let message = gtk::Label::builder().halign(gtk::Align::Start).build();
    root.append(&message);
    window.set_child(Some(&root));

    let config_for_save = config.clone();
    save.connect_clicked(move |_| {
        let mut updated = config_for_save.clone();
        if let Some(id) = theme.active_id() {
            updated.theme = id.to_string();
        }
        updated.workspaces = workspaces.value_as_int() as u32;
        updated.panel_height = panel_height.value_as_int() as u32;
        updated.dock_enabled = dock_enabled.is_active();
        updated.dock_height = dock_height.value_as_int() as u32;
        match parse_rgb(accent.text().as_str()) {
            Ok(rgb) => updated.accent = rgb,
            Err(error) => {
                message.set_text(error);
                return;
            }
        }
        match save_shell_to(&config_dir().join("desktop.onyx"), &updated) {
            Ok(()) => message.set_text(
                "Saved. Reload the Shell or send SIGHUP to apply the daemon configuration.",
            ),
            Err(error) => message.set_text(&format!("Save failed: {error}")),
        }
    });

    start_status_check(status);
    window.present();
}

fn add_row(grid: &gtk::Grid, row: i32, label: &str, widget: &impl IsA<gtk::Widget>) {
    grid.attach(
        &gtk::Label::builder()
            .label(label)
            .halign(gtk::Align::Start)
            .build(),
        0,
        row,
        1,
        1,
    );
    grid.attach(widget, 1, row, 1, 1);
}

fn parse_rgb(value: &str) -> Result<[u8; 3], &'static str> {
    let parts: Vec<_> = value.split(',').map(str::trim).collect();
    if parts.len() != 3 {
        return Err("Accent RGB must contain three comma-separated values.");
    }
    let mut rgb = [0; 3];
    for (index, part) in parts.iter().enumerate() {
        let value = part
            .parse::<u16>()
            .map_err(|_| "Accent RGB values must be integers from 0 to 255.")?;
        if value > 255 {
            return Err("Accent RGB values must be integers from 0 to 255.");
        }
        rgb[index] = value as u8;
    }
    Ok(rgb)
}

fn start_status_check(status: gtk::Label) {
    let (sender, receiver) = async_channel::bounded::<String>(1);
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Runtime::new();
        let result = match runtime {
            Ok(runtime) => runtime.block_on(async {
                let socket = socket_path();
                let client = PulseClient::connect(socket, "onyx-configurator").await?;
                let response = client
                    .request("status", serde_json::Value::Null, Duration::from_secs(2))
                    .await?;
                match response.payload {
                    PulsePayload::Response { ok: true, .. } => {
                        Ok("Runtime status: ONYX Core reachable".into())
                    }
                    PulsePayload::Response { error, .. } => Ok(format!(
                        "Runtime status: unavailable ({})",
                        error.unwrap_or_else(|| "unknown Pulse error".into())
                    )),
                    _ => Ok("Runtime status: unexpected Pulse response".into()),
                }
            }),
            Err(error) => Err(std::io::Error::other(error)),
        };
        let text = match result {
            Ok(text) => text,
            Err(error) => format!("Runtime status: unavailable ({error})"),
        };
        let _ = sender.send_blocking(text);
    });
    glib::MainContext::default().spawn_local(async move {
        if let Ok(text) = receiver.recv().await {
            status.set_text(&text);
        }
    });
}

fn socket_path() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            use std::os::unix::fs::MetadataExt;
            let uid = std::fs::metadata("/proc/self")
                .map(|metadata| metadata.uid())
                .unwrap_or_default();
            PathBuf::from(format!("/run/user/{uid}"))
        })
        .join("onyx/pulse.sock")
}

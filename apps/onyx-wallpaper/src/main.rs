use onyx_wallpaper::{Catalog, WallpaperConfig, backend_for};
use serde::{Deserialize, Serialize};
#[cfg(not(unix))]
use std::fs::File;
use std::{
    env,
    ffi::OsString,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::ExitCode,
};

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SelectionState {
    current: Option<PathBuf>,
}

fn main() -> ExitCode {
    match run(env::args_os().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("onyx-wallpaper: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<OsString>) -> Result<(), Box<dyn std::error::Error>> {
    let mut args = args.into_iter();
    let command = args
        .next()
        .and_then(|value| value.into_string().ok())
        .unwrap_or_else(|| "help".into());
    match command.as_str() {
        "help" | "--help" | "-h" => {
            print_usage();
            Ok(())
        }
        "init" => {
            ensure_no_args(args)?;
            let path = config_path()?;
            WallpaperConfig::default().save_new(&path)?;
            println!("created {}", path.display());
            Ok(())
        }
        "discover" => {
            ensure_no_args(args)?;
            let (config, report) = load_catalog()?;
            print_issues(&report.issues);
            println!(
                "indexed {} wallpapers; found {} duplicate groups",
                report.catalog.entries().len(),
                report.catalog.duplicates().len()
            );
            if config.collections.is_empty() {
                eprintln!(
                    "no collections configured; edit {}",
                    config_path()?.display()
                );
            }
            Ok(())
        }
        "list" => {
            let collection = optional_string(args.next())?;
            if args.next().is_some() {
                return Err("usage: onyx-wallpaper list [COLLECTION]".into());
            }
            let (config, report) = load_catalog()?;
            print_issues(&report.issues);
            let mut found = false;
            for entry in report.catalog.entries_in(collection.as_deref()) {
                found = true;
                println!(
                    "{}\t{}\t{} bytes",
                    entry.collection,
                    entry.path.display(),
                    entry.size_bytes
                );
            }
            if !found {
                println!("no wallpapers found");
            }
            if config.collections.is_empty() {
                eprintln!(
                    "no collections configured; edit {}",
                    config_path()?.display()
                );
            }
            Ok(())
        }
        "collections" => {
            ensure_no_args(args)?;
            let (config, report) = load_catalog()?;
            print_issues(&report.issues);
            for name in config.collections.keys() {
                let count = report.catalog.entries_in(Some(name)).count();
                println!("{name}\t{count} wallpapers");
            }
            if config.collections.is_empty() {
                println!(
                    "no collections configured; edit {}",
                    config_path()?.display()
                );
            }
            Ok(())
        }
        "duplicates" => {
            ensure_no_args(args)?;
            let (_, report) = load_catalog()?;
            print_issues(&report.issues);
            for group in report.catalog.duplicates() {
                println!("sha256 {}", group.sha256);
                for path in &group.paths {
                    println!("  {}", path.display());
                }
            }
            if report.catalog.duplicates().is_empty() {
                println!("no duplicate wallpapers found");
            }
            Ok(())
        }
        "select" => {
            let path = args
                .next()
                .map(PathBuf::from)
                .ok_or("usage: onyx-wallpaper select PATH")?;
            ensure_no_args(args)?;
            let (config, report) = load_catalog()?;
            print_issues(&report.issues);
            let requested = fs::canonicalize(&path)?;
            let entry = report
                .catalog
                .find(&requested)
                .ok_or_else(|| onyx_wallpaper::WallpaperError::NotFound(requested.clone()))?;
            let state_path = selection_state_path()?;
            apply_selection(&config, &entry.path)?;
            write_state(&state_path, &entry.path)?;
            println!("selected {}", entry.path.display());
            Ok(())
        }
        "random" | "next" => {
            let collection = optional_string(args.next())?;
            if args.next().is_some() {
                return Err(format!("usage: onyx-wallpaper {command} [COLLECTION]").into());
            }
            let (config, report) = load_catalog()?;
            print_issues(&report.issues);
            let state_path = selection_state_path()?;
            let state = read_state(&state_path)?;
            let current = state.current.as_deref();
            let entry = if command == "random" {
                report.catalog.random(collection.as_deref(), current)?
            } else {
                report.catalog.next(collection.as_deref(), current)?
            };
            apply_selection(&config, &entry.path)?;
            write_state(&state_path, &entry.path)?;
            println!("selected {}", entry.path.display());
            Ok(())
        }
        _ => {
            print_usage();
            Err(format!("unknown command '{command}'").into())
        }
    }
}

fn load_catalog()
-> Result<(WallpaperConfig, onyx_wallpaper::DiscoveryReport), Box<dyn std::error::Error>> {
    let path = config_path()?;
    let config = WallpaperConfig::load_from(&path)?;
    let report = Catalog::discover(&config)?;
    Ok((config, report))
}

fn apply_selection(
    config: &WallpaperConfig,
    path: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let backend = backend_for(&config.backend)?;
    backend.apply(path)?;
    Ok(())
}

fn config_path() -> Result<PathBuf, Box<dyn std::error::Error>> {
    let root = if let Some(path) = env::var_os("XDG_CONFIG_HOME") {
        PathBuf::from(path)
    } else {
        PathBuf::from(env::var_os("HOME").ok_or("HOME must be set to locate ONYX config")?)
            .join(".config")
    };
    let native = root.join("onyx/wallpaper.onyx");
    Ok(if native.exists() {
        native
    } else {
        root.join("onyx/wallpaper.toml")
    })
}

fn selection_state_path() -> Result<PathBuf, Box<dyn std::error::Error>> {
    let root = if let Some(path) = env::var_os("XDG_STATE_HOME") {
        PathBuf::from(path)
    } else {
        PathBuf::from(env::var_os("HOME").ok_or("HOME must be set to locate ONYX state")?)
            .join(".local/state")
    };
    Ok(root.join("onyx/wallpaper.json"))
}

fn read_state(path: &Path) -> Result<SelectionState, Box<dyn std::error::Error>> {
    match fs::read(path) {
        Ok(contents) => Ok(serde_json::from_slice(&contents)?),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(SelectionState::default()),
        Err(error) => Err(format!("cannot read {}: {error}", path.display()).into()),
    }
}

fn write_state(path: &Path, current: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let parent = path.parent().ok_or("state path has no parent directory")?;
    fs::create_dir_all(parent)?;
    let temporary = parent.join(format!(".wallpaper.{}.tmp", std::process::id()));
    let contents = serde_json::to_vec(&SelectionState {
        current: Some(current.to_path_buf()),
    })?;
    let write_result =
        write_private_file(&temporary, &contents).and_then(|()| fs::rename(&temporary, path));
    if let Err(error) = write_result {
        let _ = fs::remove_file(&temporary);
        return Err(format!("cannot update {}: {error}", path.display()).into());
    }
    Ok(())
}

#[cfg(unix)]
fn write_private_file(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(contents)?;
    file.sync_all()
}

#[cfg(not(unix))]
fn write_private_file(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    let mut file = File::options().write(true).create_new(true).open(path)?;
    file.write_all(contents)?;
    file.sync_all()
}

fn optional_string(value: Option<OsString>) -> Result<Option<String>, Box<dyn std::error::Error>> {
    value
        .map(|value| {
            value
                .into_string()
                .map_err(|_| "collection name must be valid UTF-8".into())
        })
        .transpose()
}

fn ensure_no_args(
    mut args: impl Iterator<Item = OsString>,
) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(extra) = args.next() {
        return Err(format!("unexpected argument '{}'", extra.to_string_lossy()).into());
    }
    Ok(())
}

fn print_issues(issues: &[onyx_wallpaper::ScanIssue]) {
    for issue in issues {
        eprintln!("warning: {}: {}", issue.path.display(), issue.message);
    }
}

fn print_usage() {
    println!(
        "Usage: onyx-wallpaper <init|discover|list|collections|duplicates|select|random|next>\n\
         \n\
         init                         create config without replacing existing files\n\
         discover                     recursively index configured collections\n\
         list [COLLECTION]            list indexed wallpapers\n\
         collections                  list configured collections and counts\n\
         duplicates                   list content-identical files\n\
         select PATH                  apply a discovered wallpaper\n\
         random [COLLECTION]          randomly select a wallpaper\n\
         next [COLLECTION]            select the next wallpaper"
    );
}

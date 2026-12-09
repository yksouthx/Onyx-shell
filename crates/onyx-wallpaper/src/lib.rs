use rand::Rng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};
use thiserror::Error;
use walkdir::WalkDir;

const CONFIG_VERSION: u32 = 1;
const SUPPORTED_EXTENSIONS: &[&str] = &["bmp", "gif", "jpeg", "jpg", "png", "tif", "tiff", "webp"];

#[derive(Debug, Error)]
pub enum WallpaperError {
    #[error("I/O error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid wallpaper configuration: {0}")]
    InvalidConfiguration(String),
    #[error("unsupported wallpaper backend '{0}'")]
    UnsupportedBackend(String),
    #[error("no wallpapers found for collection '{0}'")]
    EmptyCollection(String),
    #[error("no wallpapers are configured or available")]
    EmptyCatalog,
    #[error("wallpaper is not in the discovered catalog: {0}")]
    NotFound(PathBuf),
    #[error("backend '{backend}' failed: {message}")]
    BackendFailed { backend: String, message: String },
}

fn io_error(path: impl Into<PathBuf>, source: std::io::Error) -> WallpaperError {
    WallpaperError::Io {
        path: path.into(),
        source,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
/// Versioned user configuration for wallpaper collections and backend choice.
pub struct WallpaperConfig {
    pub version: u32,
    #[serde(default = "default_backend")]
    pub backend: String,
    #[serde(default)]
    pub collections: BTreeMap<String, PathBuf>,
}

impl Default for WallpaperConfig {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            backend: default_backend(),
            collections: BTreeMap::new(),
        }
    }
}

fn default_backend() -> String {
    "swww".into()
}

impl WallpaperConfig {
    /// Loads, validates, and resolves collection paths relative to the config file.
    pub fn load_from(path: impl AsRef<Path>) -> Result<Self, WallpaperError> {
        let path = path.as_ref();
        let contents = fs::read_to_string(path).map_err(|error| io_error(path, error))?;
        let mut config = if path
            .extension()
            .is_some_and(|extension| extension == "onyx")
        {
            let document = onyx_language::parse_config(&contents, &path.display().to_string())
                .map_err(|error| WallpaperError::InvalidConfiguration(error.to_string()))?;
            let resolved = onyx_language::resolve_variables(&document, &path.display().to_string())
                .map_err(|error| WallpaperError::InvalidConfiguration(error.to_string()))?;
            let declaration = resolved
                .declarations
                .iter()
                .find(|block| block.kind == "wallpaper")
                .ok_or_else(|| {
                    WallpaperError::InvalidConfiguration(format!(
                        "{}: missing wallpaper declaration",
                        path.display()
                    ))
                })?;
            let mut config = WallpaperConfig::default();
            if let Some(onyx_language::ConfigValue::Number(version)) =
                declaration.properties.get("version")
            {
                config.version = *version as u32;
            }
            if let Some(onyx_language::ConfigValue::String(backend)) =
                declaration.properties.get("backend")
            {
                config.backend = backend.clone();
            }
            if let Some(onyx_language::ConfigValue::Object(collections)) =
                declaration.properties.get("collections")
            {
                for (name, collection) in collections {
                    if let onyx_language::ConfigValue::String(path) = collection {
                        config.collections.insert(name.clone(), PathBuf::from(path));
                    } else {
                        return Err(WallpaperError::InvalidConfiguration(format!(
                            "collection '{name}' must be a string"
                        )));
                    }
                }
            }
            config
        } else {
            toml::from_str(&contents)
                .map_err(|error| WallpaperError::InvalidConfiguration(error.to_string()))?
        };
        config.resolve_collection_paths(path.parent().unwrap_or_else(|| Path::new(".")))?;
        config.validate()?;
        Ok(config)
    }

    /// Validates the supported version, backend, and collection definitions.
    pub fn validate(&self) -> Result<(), WallpaperError> {
        if self.version != CONFIG_VERSION {
            return Err(WallpaperError::InvalidConfiguration(format!(
                "unsupported version {}; supported version is {CONFIG_VERSION}",
                self.version
            )));
        }
        if self.backend != "swww" {
            return Err(WallpaperError::UnsupportedBackend(self.backend.clone()));
        }
        for (name, path) in &self.collections {
            if name.trim().is_empty() {
                return Err(WallpaperError::InvalidConfiguration(
                    "collection names cannot be empty".into(),
                ));
            }
            if path.as_os_str().is_empty() {
                return Err(WallpaperError::InvalidConfiguration(format!(
                    "collection '{name}' has an empty path"
                )));
            }
        }
        Ok(())
    }

    /// Creates a private config file without replacing an existing file.
    pub fn save_new(&self, path: impl AsRef<Path>) -> Result<(), WallpaperError> {
        self.validate()?;
        let path = path.as_ref();
        let parent = path.parent().ok_or_else(|| {
            WallpaperError::InvalidConfiguration(format!(
                "configuration path has no parent: {}",
                path.display()
            ))
        })?;
        fs::create_dir_all(parent).map_err(|error| io_error(parent, error))?;
        let contents = if path
            .extension()
            .is_some_and(|extension| extension == "onyx")
        {
            let mut collections = String::new();
            for (name, collection) in &self.collections {
                collections.push_str(&format!(
                    "        \"{}\": \"{}\",\n",
                    name,
                    collection.display()
                ));
            }
            format!(
                "import onyx-wallpaper\n\nwallpaper \"main\":\n    version: {}\n    backend: \"{}\"\n    collections: (\n{}\n    )\n",
                self.version, self.backend, collections
            )
        } else {
            toml::to_string_pretty(self)
                .map_err(|error| WallpaperError::InvalidConfiguration(error.to_string()))?
        };
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(path).map_err(|error| io_error(path, error))?;
        use std::io::Write;
        if let Err(error) = file
            .write_all(contents.as_bytes())
            .and_then(|()| file.sync_all())
        {
            let _ = fs::remove_file(path);
            return Err(io_error(path, error));
        }
        Ok(())
    }

    fn resolve_collection_paths(&mut self, config_directory: &Path) -> Result<(), WallpaperError> {
        for (name, path) in &mut self.collections {
            let value = path.to_str().ok_or_else(|| {
                WallpaperError::InvalidConfiguration(format!(
                    "collection '{name}' path is not valid UTF-8"
                ))
            })?;
            let expanded = if value == "~" || value.starts_with("~/") {
                let home = std::env::var_os("HOME").ok_or_else(|| {
                    WallpaperError::InvalidConfiguration(
                        "HOME must be set to expand '~' in collection paths".into(),
                    )
                })?;
                let suffix = value.strip_prefix('~').unwrap_or_default();
                PathBuf::from(home).join(suffix.strip_prefix('/').unwrap_or(suffix))
            } else if path.is_absolute() {
                path.clone()
            } else {
                config_directory.join(&*path)
            };
            *path = expanded;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// Metadata indexed from one supported image in a configured collection.
pub struct WallpaperEntry {
    pub path: PathBuf,
    pub collection: String,
    pub size_bytes: u64,
    pub modified_unix_ms: Option<u128>,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// Distinct paths with identical SHA-256 content digests.
pub struct DuplicateGroup {
    pub sha256: String,
    pub paths: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// Non-fatal filesystem problem encountered while scanning a collection.
pub struct ScanIssue {
    pub path: PathBuf,
    pub message: String,
}

#[derive(Debug, Default)]
/// In-memory metadata index for one discovery pass.
pub struct Catalog {
    entries: Vec<WallpaperEntry>,
    duplicates: Vec<DuplicateGroup>,
}

#[derive(Debug, Default)]
/// Catalog plus filesystem issues that did not prevent discovery from continuing.
pub struct DiscoveryReport {
    pub catalog: Catalog,
    pub issues: Vec<ScanIssue>,
}

impl Catalog {
    /// Recursively indexes supported image files, without following symlinks.
    pub fn discover(config: &WallpaperConfig) -> Result<DiscoveryReport, WallpaperError> {
        config.validate()?;
        let mut report = DiscoveryReport::default();
        for (collection, root) in &config.collections {
            for result in WalkDir::new(root).follow_links(false) {
                let entry = match result {
                    Ok(entry) => entry,
                    Err(error) => {
                        report.issues.push(ScanIssue {
                            path: error.path().unwrap_or(root).to_path_buf(),
                            message: error.to_string(),
                        });
                        continue;
                    }
                };
                if !entry.file_type().is_file() || !is_supported_image(entry.path()) {
                    continue;
                }
                match index_file(entry.path(), collection) {
                    Ok(wallpaper) => report.catalog.entries.push(wallpaper),
                    Err(error) => report.issues.push(ScanIssue {
                        path: entry.path().to_path_buf(),
                        message: error.to_string(),
                    }),
                }
            }
        }
        report.catalog.entries.sort_by(|left, right| {
            (&left.path, &left.collection).cmp(&(&right.path, &right.collection))
        });
        report.catalog.find_duplicates();
        Ok(report)
    }

    /// Returns indexed images in stable path/collection order.
    pub fn entries(&self) -> &[WallpaperEntry] {
        &self.entries
    }

    /// Returns groups of distinct files with matching content digests.
    pub fn duplicates(&self) -> &[DuplicateGroup] {
        &self.duplicates
    }

    /// Iterates over all wallpapers or only those in the named collection.
    pub fn entries_in<'a>(
        &'a self,
        collection: Option<&'a str>,
    ) -> impl Iterator<Item = &'a WallpaperEntry> + 'a {
        self.entries
            .iter()
            .filter(move |entry| collection.is_none_or(|name| entry.collection == name))
    }

    /// Finds an entry by its canonical path.
    pub fn find(&self, path: &Path) -> Option<&WallpaperEntry> {
        self.entries.iter().find(|entry| entry.path == path)
    }

    /// Selects the item after the current path, wrapping to the first item.
    pub fn next(
        &self,
        collection: Option<&str>,
        current: Option<&Path>,
    ) -> Result<&WallpaperEntry, WallpaperError> {
        let entries = self.matching_entries(collection);
        if entries.is_empty() {
            return Err(empty_error(collection));
        }
        let next_index = current
            .and_then(|path| {
                entries
                    .iter()
                    .position(|entry| entry.path.as_path() == path)
            })
            .map_or(0, |index| (index + 1) % entries.len());
        Ok(entries[next_index])
    }

    /// Selects a random item, avoiding the current path when alternatives exist.
    pub fn random(
        &self,
        collection: Option<&str>,
        current: Option<&Path>,
    ) -> Result<&WallpaperEntry, WallpaperError> {
        let entries = self.matching_entries(collection);
        if entries.is_empty() {
            return Err(empty_error(collection));
        }
        let alternatives: Vec<_> = if entries.len() > 1 {
            entries
                .iter()
                .copied()
                .filter(|entry| Some(entry.path.as_path()) != current)
                .collect()
        } else {
            Vec::new()
        };
        let candidates = if alternatives.is_empty() {
            entries
        } else {
            alternatives
        };
        let index = rand::rng().random_range(0..candidates.len());
        Ok(candidates[index])
    }

    fn matching_entries(&self, collection: Option<&str>) -> Vec<&WallpaperEntry> {
        self.entries
            .iter()
            .filter(|entry| collection.is_none_or(|name| entry.collection == name))
            .collect()
    }

    fn find_duplicates(&mut self) {
        let mut by_digest: BTreeMap<&str, BTreeSet<&Path>> = BTreeMap::new();
        for entry in &self.entries {
            by_digest
                .entry(&entry.sha256)
                .or_default()
                .insert(entry.path.as_path());
        }
        self.duplicates = by_digest
            .into_iter()
            .filter_map(|(sha256, paths)| {
                (paths.len() > 1).then(|| DuplicateGroup {
                    sha256: sha256.to_owned(),
                    paths: paths.into_iter().map(Path::to_path_buf).collect(),
                })
            })
            .collect();
    }
}

fn empty_error(collection: Option<&str>) -> WallpaperError {
    collection.map_or(WallpaperError::EmptyCatalog, |name| {
        WallpaperError::EmptyCollection(name.to_owned())
    })
}

fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            SUPPORTED_EXTENSIONS
                .iter()
                .any(|supported| extension.eq_ignore_ascii_case(supported))
        })
}

fn index_file(path: &Path, collection: &str) -> Result<WallpaperEntry, WallpaperError> {
    let path = fs::canonicalize(path).map_err(|error| io_error(path, error))?;
    let metadata = fs::metadata(&path).map_err(|error| io_error(&path, error))?;
    let mut file = File::open(&path).map_err(|error| io_error(&path, error))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| io_error(&path, error))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let modified_unix_ms = metadata
        .modified()
        .ok()
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis());
    Ok(WallpaperEntry {
        path,
        collection: collection.to_owned(),
        size_bytes: metadata.len(),
        modified_unix_ms,
        sha256: format!("{:x}", hasher.finalize()),
    })
}

pub trait WallpaperBackend {
    /// Stable backend identifier used by configuration.
    fn name(&self) -> &'static str;
    /// Applies a discovered wallpaper and returns backend errors explicitly.
    fn apply(&self, path: &Path) -> Result<(), WallpaperError>;
}

#[derive(Debug, Default)]
/// Temporary swww adapter, isolated behind the backend interface.
pub struct SwwwBackend;

impl WallpaperBackend for SwwwBackend {
    fn name(&self) -> &'static str {
        "swww"
    }

    fn apply(&self, path: &Path) -> Result<(), WallpaperError> {
        let output = std::process::Command::new("swww")
            .arg("img")
            .arg(path)
            .output()
            .map_err(|error| WallpaperError::BackendFailed {
                backend: self.name().into(),
                message: error.to_string(),
            })?;
        if !output.status.success() {
            let detail = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            return Err(WallpaperError::BackendFailed {
                backend: self.name().into(),
                message: if detail.is_empty() {
                    format!("process exited with {}", output.status)
                } else {
                    detail
                },
            });
        }
        Ok(())
    }
}

/// Creates the configured backend or rejects unsupported names.
pub fn backend_for(name: &str) -> Result<Box<dyn WallpaperBackend>, WallpaperError> {
    match name {
        "swww" => Ok(Box::<SwwwBackend>::default()),
        other => Err(WallpaperError::UnsupportedBackend(other.to_owned())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn config(collections: impl IntoIterator<Item = (String, PathBuf)>) -> WallpaperConfig {
        WallpaperConfig {
            collections: collections.into_iter().collect(),
            ..WallpaperConfig::default()
        }
    }

    #[test]
    fn discovers_recursively_indexes_metadata_and_finds_duplicates() {
        let temp = tempfile::tempdir().unwrap();
        let first = temp.path().join("first");
        let second = temp.path().join("second");
        fs::create_dir_all(first.join("nested")).unwrap();
        fs::create_dir_all(&second).unwrap();
        fs::write(first.join("nested/one.PNG"), b"same image data").unwrap();
        fs::write(second.join("two.jpg"), b"same image data").unwrap();
        fs::write(first.join("ignore.txt"), b"not an image").unwrap();

        let config = config([("first".into(), first), ("second".into(), second)]);
        let report = Catalog::discover(&config).unwrap();

        assert_eq!(report.catalog.entries().len(), 2);
        assert_eq!(report.catalog.duplicates().len(), 1);
        assert_eq!(report.catalog.duplicates()[0].paths.len(), 2);
        assert!(
            report
                .catalog
                .entries()
                .iter()
                .all(|entry| entry.size_bytes == 15)
        );
        assert!(report.issues.is_empty());
    }

    #[test]
    fn reports_missing_collection_roots_and_continues() {
        let temp = tempfile::tempdir().unwrap();
        let existing = temp.path().join("existing");
        fs::create_dir(&existing).unwrap();
        fs::write(existing.join("wallpaper.webp"), b"wallpaper").unwrap();

        let config = config([
            ("gone".into(), temp.path().join("missing")),
            ("kept".into(), existing),
        ]);
        let report = Catalog::discover(&config).unwrap();

        assert_eq!(report.catalog.entries().len(), 1);
        assert_eq!(report.issues.len(), 1);
        assert!(report.issues[0].path.ends_with("missing"));
    }

    #[test]
    fn next_wraps_and_collection_filter_is_respected() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("collection");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("a.png"), b"a").unwrap();
        fs::write(root.join("b.png"), b"b").unwrap();
        let report = Catalog::discover(&config([("selected".into(), root)])).unwrap();
        let catalog = &report.catalog;
        let items: Vec<_> = catalog.entries_in(Some("selected")).collect();

        assert_eq!(
            catalog
                .next(Some("selected"), Some(&items[0].path))
                .unwrap(),
            items[1]
        );
        assert_eq!(
            catalog
                .next(Some("selected"), Some(&items[1].path))
                .unwrap(),
            items[0]
        );
        assert!(matches!(
            catalog.next(Some("unknown"), None),
            Err(WallpaperError::EmptyCollection(_))
        ));
    }

    #[test]
    fn random_selection_avoids_current_when_multiple_items_exist() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("collection");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("a.png"), b"a").unwrap();
        fs::write(root.join("b.png"), b"b").unwrap();
        let report = Catalog::discover(&config([("selected".into(), root)])).unwrap();
        let current = &report.catalog.entries()[0];

        for _ in 0..20 {
            let selected = report
                .catalog
                .random(Some("selected"), Some(&current.path))
                .unwrap();
            assert_ne!(selected.path, current.path);
        }
    }

    #[test]
    fn config_is_strict_and_new_config_does_not_overwrite_existing_files() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("onyx/wallpaper.toml");
        let config = WallpaperConfig::default();
        config.save_new(&path).unwrap();
        assert_eq!(WallpaperConfig::load_from(&path).unwrap(), config);
        assert!(config.save_new(&path).is_err());

        let invalid = temp.path().join("invalid.toml");
        fs::write(&invalid, "version = 99\nbackend = 'swww'\n").unwrap();
        assert!(matches!(
            WallpaperConfig::load_from(&invalid),
            Err(WallpaperError::InvalidConfiguration(_))
        ));
    }

    #[test]
    fn relative_collection_paths_are_resolved_from_config_location() {
        let temp = tempfile::tempdir().unwrap();
        let config_dir = temp.path().join("config");
        fs::create_dir_all(&config_dir).unwrap();
        let config_path = config_dir.join("wallpaper.toml");
        fs::write(
            &config_path,
            "version = 1\n[collections]\nphotos = '../Pictures'\n",
        )
        .unwrap();

        let config = WallpaperConfig::load_from(&config_path).unwrap();
        assert_eq!(config.collections["photos"], config_dir.join("../Pictures"));
    }

    #[test]
    fn unsupported_backend_is_rejected() {
        let config = WallpaperConfig {
            backend: "other".into(),
            ..WallpaperConfig::default()
        };
        assert!(matches!(
            config.validate(),
            Err(WallpaperError::UnsupportedBackend(_))
        ));
    }

    #[cfg(unix)]
    #[test]
    fn swww_backend_process_isolated_and_reports_failure() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        let executable = temp.path().join("swww");
        fs::write(
            &executable,
            "#!/bin/sh\nif [ \"$1\" = \"img\" ] && [ -n \"$2\" ]; then exit 0; fi\nexit 23\n",
        )
        .unwrap();
        fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();

        let original_path = std::env::var_os("PATH");
        unsafe {
            std::env::set_var(
                "PATH",
                format!(
                    "{}:{}",
                    temp.path().display(),
                    original_path
                        .as_deref()
                        .unwrap_or_default()
                        .to_string_lossy()
                ),
            );
        }
        let result = SwwwBackend.apply(&temp.path().join("wallpaper.png"));
        unsafe {
            if let Some(path) = original_path.as_ref() {
                std::env::set_var("PATH", path);
            } else {
                std::env::remove_var("PATH");
            }
        }
        assert!(result.is_ok());

        let executable = temp.path().join("swww");
        fs::write(
            &executable,
            "#!/bin/sh\necho 'backend unavailable' >&2\nexit 23\n",
        )
        .unwrap();
        fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();
        unsafe {
            std::env::set_var("PATH", temp.path());
        }
        let failure = SwwwBackend.apply(&temp.path().join("missing.png"));
        unsafe {
            if let Some(path) = original_path {
                std::env::set_var("PATH", path);
            } else {
                std::env::remove_var("PATH");
            }
        }
        assert!(matches!(
            failure,
            Err(WallpaperError::BackendFailed { backend, message })
                if backend == "swww" && message.contains("backend unavailable")
        ));
    }
}

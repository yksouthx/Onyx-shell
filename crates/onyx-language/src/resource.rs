use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::Path};

use crate::OnyxError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceKind {
    Image,
    Icon,
    Font,
    Theme,
    Widget,
    Animation,
    Sound,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceEntry {
    pub name: String,
    pub kind: ResourceKind,
    pub path: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ResourceManifest {
    pub root: String,
    pub entries: Vec<ResourceEntry>,
}

#[derive(Debug)]
pub struct ResourceManager {
    manifest: ResourceManifest,
    cache: BTreeMap<String, ResourceEntry>,
}

impl ResourceManager {
    pub fn scan(root: &Path) -> Result<Self, OnyxError> {
        let mut entries = Vec::new();
        if root.is_dir() {
            scan_directory(root, root, &mut entries)?;
        }
        entries.sort_by(|left, right| {
            (&left.kind, &left.name, &left.path).cmp(&(&right.kind, &right.name, &right.path))
        });
        let cache = entries
            .iter()
            .cloned()
            .map(|entry| (entry.sha256.clone(), entry))
            .collect();
        Ok(Self {
            manifest: ResourceManifest {
                root: root.display().to_string(),
                entries,
            },
            cache,
        })
    }

    pub fn manifest(&self) -> &ResourceManifest {
        &self.manifest
    }

    pub fn resolve(&self, name: &str) -> Option<&ResourceEntry> {
        self.manifest
            .entries
            .iter()
            .find(|entry| entry.name == name)
    }

    pub fn resolve_typed(&self, kind: ResourceKind, name: &str) -> Option<&ResourceEntry> {
        self.manifest
            .entries
            .iter()
            .find(|entry| entry.kind == kind && entry.name == name)
    }

    pub fn cached(&self, sha256: &str) -> Option<&ResourceEntry> {
        self.cache.get(sha256)
    }

    pub fn validate_name(name: &str) -> Result<(), OnyxError> {
        if name.trim().is_empty()
            || name.len() > 128
            || name.contains('\\')
            || name.starts_with('/')
            || name.split('/').any(|part| part == "..")
            || !name.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'/')
            })
        {
            return Err(OnyxError::Semantic {
                path: "<resource>".into(),
                message: format!("invalid resource name '{name}'"),
            });
        }
        Ok(())
    }
}

fn scan_directory(
    root: &Path,
    directory: &Path,
    entries: &mut Vec<ResourceEntry>,
) -> Result<(), OnyxError> {
    let read = fs::read_dir(directory).map_err(|error| OnyxError::Io {
        path: directory.display().to_string(),
        message: error.to_string(),
    })?;
    for result in read {
        let result = result.map_err(|error| OnyxError::Io {
            path: directory.display().to_string(),
            message: error.to_string(),
        })?;
        let path = result.path();
        let metadata = fs::metadata(&path).map_err(|error| OnyxError::Io {
            path: path.display().to_string(),
            message: error.to_string(),
        })?;
        if metadata.is_dir() {
            scan_directory(root, &path, entries)?;
            continue;
        }
        if let Some(kind) = classify_resource(&path) {
            let bytes = fs::read(&path).map_err(|error| OnyxError::Io {
                path: path.display().to_string(),
                message: error.to_string(),
            })?;
            let relative = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let name = relative
                .rsplit_once('/')
                .map(|(_, file)| file)
                .unwrap_or(&relative)
                .rsplit_once('.')
                .map(|(stem, _)| stem)
                .unwrap_or(&relative)
                .to_owned();
            entries.push(ResourceEntry {
                name,
                kind,
                path: relative,
                sha256: format!("{:x}", Sha256::digest(&bytes)),
                size: metadata.len(),
            });
        }
    }
    Ok(())
}

fn classify_resource(path: &Path) -> Option<ResourceKind> {
    let relative = path.to_string_lossy().to_lowercase();
    if relative.contains("/widgets/")
        || relative.contains("/widget/")
        || relative.ends_with(".onyx")
    {
        return Some(ResourceKind::Widget);
    }
    if relative.contains("/fonts/")
        || matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("ttf" | "otf" | "woff" | "woff2")
        )
    {
        return Some(ResourceKind::Font);
    }
    if relative.contains("/themes/")
        || matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("onyx-theme" | "palette")
        )
    {
        return Some(ResourceKind::Theme);
    }
    if relative.contains("/animations/")
        || matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("json" | "yaml" | "yml")
        )
    {
        if relative.contains("/animations/") {
            return Some(ResourceKind::Animation);
        }
    }
    if relative.contains("/sounds/")
        || matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("wav" | "ogg" | "mp3" | "flac")
        )
    {
        return Some(ResourceKind::Sound);
    }
    if relative.contains("/icons/")
        || matches!(path.extension().and_then(|ext| ext.to_str()), Some("svg"))
    {
        return Some(ResourceKind::Icon);
    }
    if relative.contains("/wallpapers/")
        || relative.contains("/images/")
        || relative.contains("/art/")
        || matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("png" | "jpg" | "jpeg" | "webp" | "avif" | "gif")
        )
    {
        return Some(ResourceKind::Image);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_resource_root() -> PathBuf {
        let path = std::env::temp_dir().join(format!("onyx-resource-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(path.join("images")).unwrap();
        fs::create_dir_all(path.join("fonts")).unwrap();
        fs::create_dir_all(path.join("sounds")).unwrap();
        fs::write(path.join("images/wallpaper.png"), b"wallpaper").unwrap();
        fs::write(path.join("fonts/Inter.ttf"), b"font").unwrap();
        fs::write(path.join("sounds/startup.wav"), b"sound").unwrap();
        path
    }

    #[test]
    fn scans_and_resolves_typed_resources() {
        let root = temp_resource_root();
        let manager = ResourceManager::scan(&root).unwrap();
        assert_eq!(manager.manifest().entries.len(), 3);
        let image = manager
            .resolve_typed(ResourceKind::Image, "wallpaper")
            .unwrap();
        assert_eq!(image.path, "images/wallpaper.png");
        assert_eq!(manager.cached(&image.sha256).unwrap().path, image.path);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rejects_empty_and_unsafe_resource_names() {
        assert!(ResourceManager::validate_name("").is_err());
        assert!(ResourceManager::validate_name("../secret").is_err());
        assert!(ResourceManager::validate_name("wallpapers/classic").is_ok());
    }
}

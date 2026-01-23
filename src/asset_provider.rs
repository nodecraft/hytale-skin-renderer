use crate::error::{Error, Result};
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub trait AssetProvider: Send + Sync {
    fn read_bytes(&self, path: &Path) -> Result<Vec<u8>>;
}

#[derive(Debug, Default, Clone)]
pub struct FsAssetProvider;

impl AssetProvider for FsAssetProvider {
    fn read_bytes(&self, path: &Path) -> Result<Vec<u8>> {
        std::fs::read(path).map_err(Error::Io)
    }
}

#[derive(Debug, Default, Clone)]
pub struct MemoryAssetProvider {
    assets: HashMap<String, Vec<u8>>,
}

impl MemoryAssetProvider {
    pub fn new(assets: HashMap<String, Vec<u8>>) -> Self {
        Self { assets }
    }

    pub fn insert(&mut self, path: &Path, bytes: Vec<u8>) {
        self.assets.insert(normalize_path(path), bytes);
    }
}

impl AssetProvider for MemoryAssetProvider {
    fn read_bytes(&self, path: &Path) -> Result<Vec<u8>> {
        let key = normalize_path(path);
        self.assets
            .get(&key)
            .cloned()
            .ok_or_else(|| Error::Io(std::io::Error::new(std::io::ErrorKind::NotFound, key)))
    }
}

#[derive(Debug, Clone)]
pub struct ZipAssetProvider {
    data: Arc<Vec<u8>>,
    entries: HashMap<String, String>,
}

impl ZipAssetProvider {
    pub fn from_file(path: &Path) -> Result<Self> {
        let data = std::fs::read(path).map_err(Error::Io)?;
        Self::from_bytes(data)
    }

    pub fn from_bytes(data: Vec<u8>) -> Result<Self> {
        let mut archive = zip::ZipArchive::new(Cursor::new(data.as_slice()))
            .map_err(|e| Error::Parse(format!("Zip error: {}", e)))?;
        let mut entries = HashMap::new();
        let mut has_manifest = false;

        for index in 0..archive.len() {
            let file = archive
                .by_index(index)
                .map_err(|e| Error::Parse(format!("Zip error: {}", e)))?;
            let name = file.name();
            if name.ends_with('/') {
                continue;
            }

            if let Some(key) = normalize_zip_entry(name) {
                if key == "manifest.json" {
                    has_manifest = true;
                }
                entries.entry(key).or_insert_with(|| name.to_string());
            }
        }

        if !has_manifest {
            return Err(Error::InvalidData(
                "Assets.zip is missing manifest.json".to_string(),
            ));
        }

        Ok(Self {
            data: Arc::new(data),
            entries,
        })
    }
}

impl AssetProvider for ZipAssetProvider {
    fn read_bytes(&self, path: &Path) -> Result<Vec<u8>> {
        let key = normalize_lookup_key(path);
        let entry = self.entries.get(&key).ok_or_else(|| {
            Error::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                key.clone(),
            ))
        })?;
        let mut archive = zip::ZipArchive::new(Cursor::new(self.data.as_ref().as_slice()))
            .map_err(|e| Error::Parse(format!("Zip error: {}", e)))?;
        let mut file = archive
            .by_name(entry)
            .map_err(|e| Error::Parse(format!("Zip error: {}", e)))?;
        let mut buffer = Vec::with_capacity(file.size() as usize);
        file.read_to_end(&mut buffer).map_err(Error::Io)?;
        Ok(buffer)
    }
}

#[derive(Debug, Clone)]
pub struct FallbackAssetProvider {
    primary: Arc<dyn AssetProvider>,
    fallback: Arc<dyn AssetProvider>,
}

impl FallbackAssetProvider {
    pub fn new(primary: Arc<dyn AssetProvider>, fallback: Arc<dyn AssetProvider>) -> Self {
        Self { primary, fallback }
    }
}

impl AssetProvider for FallbackAssetProvider {
    fn read_bytes(&self, path: &Path) -> Result<Vec<u8>> {
        match self.primary.read_bytes(path) {
            Ok(bytes) => Ok(bytes),
            Err(err) if is_not_found(&err) => self.fallback.read_bytes(path),
            Err(err) => Err(err),
        }
    }
}

pub fn normalize_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

pub fn resolve_asset_provider() -> Arc<dyn AssetProvider> {
    let fs_provider: Arc<dyn AssetProvider> = Arc::new(FsAssetProvider);
    let Some(zip_path) = find_assets_zip() else {
        return fs_provider;
    };

    match ZipAssetProvider::from_file(&zip_path) {
        Ok(zip_provider) => {
            crate::log_info!("Using Assets.zip at {:?}", zip_path);
            let zip_provider: Arc<dyn AssetProvider> = Arc::new(zip_provider);
            Arc::new(FallbackAssetProvider::new(zip_provider, fs_provider))
        }
        Err(err) => {
            crate::log_warn!(
                "Failed to load Assets.zip at {:?}: {}. Falling back to filesystem assets.",
                zip_path,
                err
            );
            fs_provider
        }
    }
}

fn find_assets_zip() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(parent) = exe_path.parent() {
            candidates.push(parent.to_path_buf());
        }
    }
    if let Ok(current_dir) = std::env::current_dir() {
        candidates.push(current_dir);
    }

    for base in candidates {
        for name in ["Assets.zip", "assets.zip"] {
            let path = base.join(name);
            if path.is_file() {
                return Some(path);
            }
        }
    }

    None
}

fn normalize_lookup_key(path: &Path) -> String {
    let normalized = normalize_path(path);
    normalize_asset_key(&normalized)
}

fn normalize_zip_entry(name: &str) -> Option<String> {
    let trimmed = name.trim_start_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    Some(normalize_asset_key(trimmed))
}

fn normalize_asset_key(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    let trimmed = normalized.trim_start_matches("./").trim_start_matches('/');
    let lower = trimmed.to_ascii_lowercase();
    if let Some(stripped) = lower.strip_prefix("assets/") {
        stripped.to_string()
    } else {
        lower
    }
}

fn is_not_found(error: &Error) -> bool {
    matches!(error, Error::Io(err) if err.kind() == std::io::ErrorKind::NotFound)
}

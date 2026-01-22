use crate::error::{Error, Result};
use std::collections::HashMap;
use std::path::Path;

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

pub fn normalize_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

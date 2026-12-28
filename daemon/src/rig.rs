use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use aidadx_core::pipeline::STATE_DEFAULT_FILE;
use serde::{Deserialize, Serialize};

/// Persisted AIDA-X rig preset stored as JSON under `<data-dir>/rigs/<slug>.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RigPreset {
    pub version: u32,
    pub name: String,
    pub model: String,
    pub cabinet: String,
    /// Map of canonical `aidadx_core` parameter ID (`0..=20`, `24..=75`) -> plain value.
    #[serde(default)]
    pub params: BTreeMap<u32, f32>,
}

impl RigPreset {
    pub fn factory_default() -> Self {
        let mut params = BTreeMap::new();
        // Default warm clean amp setup matching canonical aidadx_core ParameterIndex IDs
        params.insert(5, 1.5); // BASSGAIN +1.5 dB
        params.insert(7, -0.5); // MIDGAIN -0.5 dB
        params.insert(11, 2.0); // TREBLEGAIN +2.0 dB
        params.insert(13, 0.5); // DEPTH +0.5 dB
        params.insert(14, 1.0); // PRESENCE +1.0 dB
        Self {
            version: 1,
            name: "California Clean".to_string(),
            model: STATE_DEFAULT_FILE.to_string(),
            cabinet: STATE_DEFAULT_FILE.to_string(),
            params,
        }
    }
}

/// Manages `<data-dir>/{rigs,models,irs}` on disk.
#[derive(Debug, Clone)]
pub struct RigStore {
    root: PathBuf,
}

impl RigStore {
    pub fn open(root: impl AsRef<Path>) -> Result<Self, String> {
        let root = root.as_ref().to_path_buf();
        for sub in ["rigs", "models", "irs"] {
            fs::create_dir_all(root.join(sub))
                .map_err(|e| format!("failed to create {}/{sub}: {e}", root.display()))?;
        }
        let store = Self { root };
        if store.list_rigs()?.is_empty() {
            store.save_rig("01-california-clean", &RigPreset::factory_default())?;
        }
        Ok(store)
    }

    pub fn rigs_dir(&self) -> PathBuf {
        self.root.join("rigs")
    }

    pub fn models_dir(&self) -> PathBuf {
        self.root.join("models")
    }

    pub fn irs_dir(&self) -> PathBuf {
        self.root.join("irs")
    }

    pub fn save_rig(&self, slug: &str, rig: &RigPreset) -> Result<PathBuf, String> {
        let path = self.rigs_dir().join(format!("{slug}.json"));
        let json = serde_json::to_string_pretty(rig)
            .map_err(|e| format!("failed to serialize rig '{slug}': {e}"))?;
        fs::write(&path, json)
            .map_err(|e| format!("failed to write rig '{}': {e}", path.display()))?;
        Ok(path)
    }

    pub fn load_rig(&self, path: &Path) -> Result<RigPreset, String> {
        let raw = fs::read_to_string(path)
            .map_err(|e| format!("failed to read rig '{}': {e}", path.display()))?;
        serde_json::from_str(&raw)
            .map_err(|e| format!("failed to parse rig '{}': {e}", path.display()))
    }

    pub fn list_rigs(&self) -> Result<Vec<PathBuf>, String> {
        list_by_extensions(&self.rigs_dir(), &["json"])
    }

    pub fn list_models(&self) -> Result<Vec<PathBuf>, String> {
        list_by_extensions(&self.models_dir(), &["aidax", "json"])
    }

    pub fn list_irs(&self) -> Result<Vec<PathBuf>, String> {
        list_by_extensions(&self.irs_dir(), &["wav", "flac"])
    }
}

fn list_by_extensions(dir: &Path, exts: &[&str]) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    let entries = fs::read_dir(dir)
        .map_err(|e| format!("failed to read directory '{}': {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("dir entry error in '{}': {e}", dir.display()))?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let matches = path
            .extension()
            .and_then(|s| s.to_str())
            .map(|ext| exts.iter().any(|allowed| ext.eq_ignore_ascii_case(allowed)))
            .unwrap_or(false);
        if matches {
            out.push(path);
        }
    }
    out.sort();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_factory_rig_and_round_trips() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let store = RigStore::open(tmp.path()).expect("open store");
        let rigs = store.list_rigs().expect("list rigs");
        assert_eq!(rigs.len(), 1);

        let loaded = store.load_rig(&rigs[0]).expect("load rig");
        assert_eq!(loaded.name, "California Clean");
        assert_eq!(loaded.model, STATE_DEFAULT_FILE);
        assert_eq!(loaded.cabinet, STATE_DEFAULT_FILE);
        assert_eq!(loaded.params.get(&5), Some(&1.5));
    }
}

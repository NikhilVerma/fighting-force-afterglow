//! Original WADs with explicit, ordered mod overrides.
//!
//! File-format parsing stays in `pc_assets`; this layer only chooses bytes.
//! A later mod root has higher priority. A root may replace a whole WAD at
//! `WADS/<archive>` or one named record at `records/<archive>/<record>`.

use crate::pc_assets;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AssetOrigin {
    Original(PathBuf),
    ModWad(PathBuf),
    ModRecord(PathBuf),
}

pub struct LoadedRecord {
    /// Bytes from the record start to the end of its source region. The PC
    /// ADT decoder may read beyond a record's declared length.
    pub region: Vec<u8>,
    pub declared_len: usize,
    pub origin: AssetOrigin,
}

///Optional successful-read observer. Receives already loaded bytes; no extra I/O.
pub type AssetReadObserver =
    dyn Fn(&str, Option<&str>, &[u8], usize) -> Result<(), String> + Send + Sync;

pub struct AssetRepository {
    observer: Option<std::sync::Arc<AssetReadObserver>>,
    game_root: PathBuf,
    mod_roots: Vec<PathBuf>,
}

fn component(name: &str) -> Result<&str, String> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
        return Err(format!("invalid asset name {name:?}"));
    }
    Ok(name)
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| format!("{}: {error}", path.display()))
}

impl AssetRepository {
    pub fn new(game_root: impl Into<PathBuf>, mod_roots: Vec<PathBuf>) -> Self {
        Self {
            observer: None,
            game_root: game_root.into(),
            mod_roots,
        }
    }

    pub fn with_read_observer(mut self, observer: std::sync::Arc<AssetReadObserver>) -> Self {
        self.observer = Some(observer);
        self
    }

    /// Read just the original directory when determining texture page order.
    /// Content loading still goes through the override-aware record reader.
    #[cfg(feature = "owner-data")]
    pub fn installed_record_names(
        &self,
        archive: &str,
    ) -> Result<std::collections::BTreeSet<String>, String> {
        use std::io::Read;
        let relative = Path::new("WADS").join(component(archive)?);
        let mut path = self.game_root.join(&relative);
        if !path.exists() {
            // A complete replacement archive can define its own directory.
            if let Some(replacement) = self.mod_roots.iter().rev()
                .map(|root| root.join(&relative)).find(|file| file.is_file()) {
                path = replacement;
            }
        }
        let mut file = fs::File::open(&path).map_err(|e| format!("{archive}: {e}"))?;
        let mut field = [0u8; 4];
        file.read_exact(&mut field).map_err(|e| format!("{archive}: {e}"))?;
        let count = u32::from_be_bytes(field) as usize;
        if count > 10_000 {
            return Err(format!("Invalid directory count in {archive}"));
        }
        let mut directory = vec![0; count * 20];
        file.read_exact(&mut directory).map_err(|e| format!("{archive}: {e}"))?;
        let mut records = std::collections::BTreeSet::new();
        for entry in directory.chunks_exact(20) {
            let name = entry[..12].split(|&x| x == 0).next().unwrap_or_default();
            if let Ok(name) = std::str::from_utf8(name) {
                records.insert(name.to_ascii_uppercase());
            }
        }
        Ok(records)
    }

    pub fn read_wad(&self, archive: &str) -> Result<(Vec<u8>, AssetOrigin), String> {
        let result = self.read_wad_inner(archive)?;
        if let Some(observer) = &self.observer {
            observer(archive, None, &result.0, result.0.len())?;
        }
        Ok(result)
    }

    fn read_wad_inner(&self, archive: &str) -> Result<(Vec<u8>, AssetOrigin), String> {
        let archive = component(archive)?;
        for root in self.mod_roots.iter().rev() {
            let path = root.join("WADS").join(archive);
            if path.is_file() {
                return Ok((read(&path)?, AssetOrigin::ModWad(path)));
            }
        }
        let path = self.game_root.join("WADS").join(archive);
        Ok((read(&path)?, AssetOrigin::Original(path)))
    }

    pub fn read_record(&self, archive: &str, record: &str) -> Result<LoadedRecord, String> {
        let result = self.read_record_inner(archive, record)?;
        if let Some(observer) = &self.observer {
            observer(archive, Some(record), &result.region, result.declared_len)?;
        }
        Ok(result)
    }

    fn read_record_inner(&self, archive: &str, record: &str) -> Result<LoadedRecord, String> {
        let archive = component(archive)?;
        let record = component(record)?;
        for root in self.mod_roots.iter().rev() {
            let path = root.join("records").join(archive).join(record);
            if path.is_file() {
                let region = read(&path)?;
                return Ok(LoadedRecord {
                    declared_len: region.len(),
                    region,
                    origin: AssetOrigin::ModRecord(path),
                });
            }
            let path = root.join("WADS").join(archive);
            if path.is_file() {
                let wad = read(&path)?;
                let (source, declared_len) = pc_assets::record_region(&wad, record)?;
                return Ok(LoadedRecord {
                    region: source.to_vec(),
                    declared_len,
                    origin: AssetOrigin::ModWad(path),
                });
            }
        }
        let path = self.game_root.join("WADS").join(archive);
        let wad = read(&path)?;
        let (source, declared_len) = pc_assets::record_region(&wad, record)?;
        Ok(LoadedRecord {
            region: source.to_vec(),
            declared_len,
            origin: AssetOrigin::Original(path),
        })
    }
}



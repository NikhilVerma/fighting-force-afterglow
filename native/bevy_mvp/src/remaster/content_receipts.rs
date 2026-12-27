//! Receipts for bytes actually consumed by content factories.
//! Keys are logical archive/record names, including override reads.
use fighting_force_pc_core::pc_asset_repository::AssetReadObserver;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};
pub(crate) fn field(hash: &mut blake3::Hasher, bytes: &[u8]) {
    hash.update(&(bytes.len() as u64).to_le_bytes());
    hash.update(bytes);
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct RecordReceipt {
    bytes: [u8; 32],
    declared: usize,
    available: usize,
}
type ReceiptMap = BTreeMap<(String, Option<String>), RecordReceipt>;
#[derive(Clone, Default)]
pub(crate) struct ContentReceipts(Arc<Mutex<ReceiptMap>>);
/// Immutable source provenance, not a live runtime state or byte buffer.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct ReceiptSnapshot(ReceiptMap);
impl ReceiptSnapshot {
    /// Different selected record sets are not changed bytes. The scene renderer
    /// rebuilds those layouts; common immutable resources must retain their bytes.
    pub(crate) fn ensure_common_sources_unchanged(&self, next: &Self) -> Result<(), String> {
        for ((archive, record), old) in &self.0 {
            if let Some(new) = next.0.get(&(archive.clone(), record.clone())) {
                if old != new {
                    return Err(format!(
                        "immutable presentation source {archive}/{record:?} changed; reload required"
                    ));
                }
            }
        }
        Ok(())
    }
}
impl ContentReceipts {
    /// Carry dependencies of an already prepared immutable asset into another
    /// content scope without rereading its bytes. Validate the entire snapshot
    /// first so a conflict cannot leave a partially admitted receipt set.
    pub(crate) fn include_snapshot(&self, snapshot: &ReceiptSnapshot) -> Result<(), String> {
        let mut receipts = self.0.lock().map_err(|_| "source receipt lock poisoned")?;
        for ((archive, record), incoming) in &snapshot.0 {
            if receipts.get(&(archive.clone(), record.clone()))
                .is_some_and(|existing| existing != incoming)
            {
                return Err(format!("content changed during shared preparation: {archive}/{record:?}"));
            }
        }
        receipts.extend(snapshot.0.clone());
        Ok(())
    }
    pub(crate) fn snapshot(&self) -> Result<ReceiptSnapshot, String> {
        Ok(ReceiptSnapshot(
            self.0
                .lock()
                .map_err(|_| "player content read receipt lock poisoned")?
                .clone(),
        ))
    }
    pub(crate) fn observer(&self) -> Arc<AssetReadObserver> {
        let observed = self.0.clone();
        Arc::new(move |archive, record, bytes, declared| {
            let value = RecordReceipt {
                bytes: *blake3::hash(bytes).as_bytes(),
                declared,
                available: bytes.len(),
            };
            let key = (
                archive.to_ascii_uppercase(),
                record.map(str::to_ascii_uppercase),
            );
            let mut map = observed
                .lock()
                .map_err(|_| "player content read receipt lock poisoned")?;
            if let Some(previous) = map.get(&key) {
                if previous != &value {
                    return Err(format!(
                        "content changed during player preparation: {archive}/{record:?}"
                    ));
                }
            } else {
                map.insert(key, value);
            }
            Ok(())
        })
    }
    ///Stable v1 framing. Keep this identical for player revision compatibility.
    pub(crate) fn append_to(&self, hash: &mut blake3::Hasher) -> Result<(), String> {
        for ((archive, record), value) in self
            .0
            .lock()
            .map_err(|_| "player content read receipt lock poisoned")?
            .iter()
        {
            field(hash, archive.as_bytes());
            match record {
                Some(record) => {
                    field(hash, b"record");
                    field(hash, record.as_bytes());
                }
                None => field(hash, b"whole-wad"),
            }
            field(hash, &(value.declared as u64).to_le_bytes());
            field(hash, &(value.available as u64).to_le_bytes());
            field(hash, &value.bytes);
        }
        Ok(())
    }
}


#[derive(Clone,Debug,serde::Serialize,serde::Deserialize,PartialEq,Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct SavedSource {archive:String,record:Option<String>,digest:[u8;32],declared:usize,available:usize}
impl ContentReceipts {
 pub(crate) fn saved_sources(&self)->Result<Vec<SavedSource>,String>{Ok(self.0.lock().map_err(|_|"source receipt lock poisoned")?.iter().map(|((archive,record),r)|SavedSource{archive:archive.clone(),record:record.clone(),digest:r.bytes,declared:r.declared,available:r.available}).collect())}
}
pub(crate) fn verify_saved_sources(repo:&fighting_force_pc_core::pc_asset_repository::AssetRepository,saved:&[SavedSource])->Result<(),String>{
 let mut keys=std::collections::BTreeSet::new();
 for r in saved{
  if r.archive.contains('/')||r.archive.contains('\\')||r.archive.contains("..")||!r.archive.ends_with(".WAD")||r.record.as_ref().is_some_and(|s|s.contains('/')||s.contains('\\')||s.contains("..")){return Err("invalid logical saved source name".into());}
  if !keys.insert((r.archive.clone(),r.record.clone())){return Err("duplicate saved source receipt".into());}
  let(bytes,declared)=if let Some(record)=&r.record{let s=repo.read_record(&r.archive,record)?;(s.region,s.declared_len)}else{let(b,_)=repo.read_wad(&r.archive)?;let n=b.len();(b,n)};
  if *blake3::hash(&bytes).as_bytes()!=r.digest||bytes.len()!=r.available||declared!=r.declared{return Err(format!("saved cinematic source {}/{:?} changed",r.archive,r.record));}
 }Ok(())
}

#[path = "content_receipts_checkpoint.rs"]
mod checkpoint;
pub(crate) use checkpoint::CheckpointSource;

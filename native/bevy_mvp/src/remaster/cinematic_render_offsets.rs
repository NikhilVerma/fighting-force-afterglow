//!C651C0 render translation table, distinct from model initial placement Y.
use crate::cinematic_assets::Cinematic;
use fighting_force_pc_core::pc_asset_repository::AssetRepository;
const COUNT: usize = 0x399;
#[derive(bevy::prelude::Resource,Clone, Debug, PartialEq, Eq)]
pub(crate) struct RenderOffsets {
    values: [i32; COUNT],
}
impl Default for RenderOffsets {fn default()->Self{Self::cold_process()}}
impl RenderOffsets {
    ///Explicit cold-process BSS initialization only. Never call per-stage.
    pub(crate) fn cold_process() -> Self {
        Self { values: [0; COUNT] }
    }
    pub(crate) fn restore(values: [i32; COUNT]) -> Self {
        Self { values }
    }
    pub(crate) fn snapshot(&self) -> &[i32; COUNT] {
        &self.values
    }
    pub(crate) fn get(&self, model: i32) -> Result<i32, String> {
        usize::try_from(model)
            .ok()
            .and_then(|i| self.values.get(i))
            .copied()
            .ok_or_else(|| format!("render offset model{model} outside source table"))
    }
    ///43580 copies signed rawMOD dword0 before vertex/face decode. Byte layout
    ///ends here; offsets remain source16.16 values, with no further shift.
    pub(crate) fn apply_mod_header(&mut self, model: i32, bytes: &[u8]) -> Result<(), String> {
        let i = usize::try_from(model).map_err(|_| "negative render offset model")?;
        let target = self
            .values
            .get_mut(i)
            .ok_or("render offset model outside source table")?;
        let bytes = bytes.get(..4).ok_or("MOD render height dword truncated")?;
        *target = i32::from_le_bytes(bytes.try_into().unwrap());
        Ok(())
    }
    ///All writes validated before mutation. Source table entries not loaded
    ///this stage remain intact; no reset and no geometry-alias propagation.
    pub(crate) fn merge_loaded(&mut self,writes:impl IntoIterator<Item=(i32,i32)>)->Result<(),String>{
        let writes=writes.into_iter().collect::<Vec<_>>();
        if writes.iter().any(|(id,_)|usize::try_from(*id).ok().is_none_or(|i|i>=COUNT)){return Err("loaded render offset id outside source table".into());}
        for(id,value)in writes{self.values[id as usize]=value;}Ok(())
    }
    pub(crate) fn prepare_catalog(&self,catalog:&fighting_force_pc_core::pc_stage_scene_resources::SceneModelCatalog)->Result<Self,String>{let mut next=self.clone();next.merge_loaded(catalog.loaded_render_offsets())?;Ok(next)}
    ///Prepare over the retained live table. Unloaded sprite/alias entries keep
    ///their own prior values;25A must not inherit25B's offset with its geometry.
    pub(crate) fn prepare_cinematic(
        &self,
        repo: &AssetRepository,
        kind: Cinematic,
    ) -> Result<Self, String> {
        let archive = match kind {
            Cinematic::Island => "MODELSC9.WAD",
            Cinematic::Prison => "MODELC11.WAD",
        };
        let mut next = self.clone();
        for binding in kind.models()? {
            let source = repo.read_record(archive, binding.record)?;
            let bytes = source
                .region
                .get(..source.declared_len)
                .ok_or("cinematic model record truncated")?;
            next.apply_mod_header(binding.id, bytes)?;
        }
        Ok(next)
    }
}




#[path="render_offsets_checkpoint.rs"]
mod checkpoint;

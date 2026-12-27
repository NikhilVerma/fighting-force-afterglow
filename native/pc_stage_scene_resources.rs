//! Original or overridden MOD resources for source-selected PC scene models.
//!
//! Model ID, record name, and PDT group come from the PC model-load calls.
//! This boundary resolves bytes once and keeps file layout out of rendering.

use crate::pc_asset_repository::AssetRepository;
use crate::pc_mod_faces::{decode_mod, ModGeometry};
use std::collections::HashMap;

pub struct SceneModelSpec<'a> {
    pub model_id: i32,
    pub archive: &'a str,
    pub record: &'a str,
    pub descriptor_group_base: i16,
}

pub struct SceneModelCatalog {
    models: HashMap<i32, ModGeometry>,
    render_y_offsets: HashMap<i32,i32>,
}

impl SceneModelCatalog {
    pub fn load(repository: &AssetRepository, specs: &[SceneModelSpec<'_>])
        -> Result<Self, String>
    {
        let mut catalog=Self{models:HashMap::with_capacity(specs.len()),render_y_offsets:HashMap::with_capacity(specs.len())};
        for spec in specs{
            let source=repository.read_record(spec.archive,spec.record)?;
            let bytes=source.region.get(..source.declared_len).ok_or("model record exceeds source region")?;
            catalog.insert_loaded(spec.model_id,bytes,spec.descriptor_group_base)
                .map_err(|e|format!("{}: {e}",spec.record))?;
        }
        Ok(catalog)
    }
    fn insert_loaded(&mut self,id:i32,bytes:&[u8],base:i16)->Result<(),String>{
        if self.models.contains_key(&id){return Err(format!("duplicate PC model ID{id}"));}
        let header=bytes.get(..4).ok_or("MOD render offset header truncated")?;
        let offset=i32::from_le_bytes(header.try_into().unwrap());
        let geometry=decode_mod(bytes,base).map_err(str::to_owned)?;
        self.models.insert(id,geometry);self.render_y_offsets.insert(id,offset);Ok(())
    }
    ///Actual43580 table writes only. Pointer aliases do NOT create writes.
    pub fn loaded_render_offsets(&self)->impl Iterator<Item=(i32,i32)>+'_ {
        self.render_y_offsets.iter().map(|(&id,&offset)|(id,offset))
    }

    pub fn geometry(&self, model_id: i32) -> Option<&ModGeometry> {
        self.models.get(&model_id)
    }
    pub fn iter(&self) -> impl Iterator<Item = (i32, &ModGeometry)> {
        self.models.iter().map(|(&id, geometry)| (id, geometry))
    }

    /// Install a second PC model-table index pointing at an already loaded MOD.
    pub fn alias(&mut self, model_id: i32, source_id: i32) -> Result<(), String> {
        if self.models.contains_key(&model_id) {
            return Err(format!("duplicate PC model ID {model_id}"));
        }
        let geometry = self.models.get(&source_id)
            .ok_or_else(|| format!("PC model alias {model_id} has missing source {source_id}"))?
            .clone();
        self.models.insert(model_id, geometry);
        Ok(())
    }
}



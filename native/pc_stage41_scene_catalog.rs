//! Stage 41/42 MOD resource bindings from PC 00414970 -> 00443580.
use crate::pc_asset_repository::AssetRepository;
use crate::pc_stage41_source_pages::Stage41GroupBase;
use crate::pc_stage_scene_resources::{SceneModelCatalog,SceneModelSpec};


pub struct Stage41SceneCatalog { pub models: SceneModelCatalog }



#[cfg(feature = "owner-data")]
fn bindings() -> Result<Vec<(i32, &'static str, u8)>, String> {
    Ok(crate::pc_local_catalog::get()?.models.scene_loads("41")?.to_vec())
}

impl Stage41SceneCatalog {
    /// Stage-local models do not match any row expansion/pose branch in
    /// 00411dc0, 004065f0 or 0041c330. The map loader zeroes heading first.
    /// Source model-height-table Y is a separate loader boundary.
    pub fn initial_object(model_id:i16,z_fixed:i32) -> (i16,u16,i32) {
        (model_id,0,z_fixed)
    }

    /// Resource lookup only; source object init/update/draw remains separate.
    pub fn model_record(model_id:i16) -> Option<&'static str> {
        bindings().ok()?.into_iter().find(|(id,_,_)|*id==i32::from(model_id)).map(|(_,name,_)|name)
    }

    pub fn load(repository:&AssetRepository,groups:&[Stage41GroupBase]) -> Result<Self,String> {
        let specs=bindings()?.into_iter().map(|(model_id,record,group)| {
            let base=groups.iter().find(|row|row.group==group)
                .ok_or_else(||format!("missing Stage41 PDT group {group}"))?.descriptor_base;
            Ok(SceneModelSpec {model_id,archive:"MODELS41.WAD",record,
                descriptor_group_base:i16::try_from(base).map_err(|_|"Stage41 descriptor base exceeds i16")?})
        }).collect::<Result<Vec<_>,String>>()?;
        Ok(Self {models:SceneModelCatalog::load(repository,&specs)?})
    }
}

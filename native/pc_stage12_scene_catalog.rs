//! Stage-index-one opening scene MOD bindings from PC 00412720/00443580.
//!
//! IDs and PDT groups are source content; generic MOD decoding and drawing
//! remain in the shared scene subsystems. The empty 12DOOR1 callback is not
//! part of this first-render catalog.

use crate::pc_asset_repository::AssetRepository;
use crate::pc_scene_frame::StageSceneFrame;
use crate::pc_scene_model_callbacks::CallbackKind;
use crate::pc_stage12_source_pages::Stage12GroupBase;
use crate::pc_stage_scene_renderer::SceneRenderInput;
use crate::pc_stage_scene_resources::{SceneModelCatalog, SceneModelSpec};

pub struct Stage12SceneCatalog {
    pub models: SceneModelCatalog,
}

fn bindings() -> Result<&'static [(i32, &'static str, u8)], String> {
    #[cfg(feature = "owner-data")]
    {
        crate::pc_local_catalog::get()?.models.scene_loads("12")
    }
    
}

impl Stage12SceneCatalog {
    pub fn opening_model_record(model_id: i16) -> Option<&'static str> {
        bindings().ok()?.iter().find(|row| row.0 == i32::from(model_id)).map(|row| row.1)
    }

    pub fn load(repository: &AssetRepository, groups: &[Stage12GroupBase])
        -> Result<Self, String>
    {
        let specs = bindings()?.iter().map(|&(model_id, record, group)| {
            let base = groups.iter().find(|row| row.group == group)
                .ok_or_else(|| format!("missing Stage 12 PDT group {group}"))?
                .descriptor_base;
            Ok(SceneModelSpec {
                model_id, archive: "MODELS12.WAD", record,
                descriptor_group_base: i16::try_from(base)
                    .map_err(|_| "Stage 12 descriptor base exceeds i16")?,
            })
        }).collect::<Result<Vec<_>, String>>()?;
        Ok(Self { models: SceneModelCatalog::load(repository, &specs)? })
    }

    pub fn inputs(&self, frame: &StageSceneFrame) -> Result<Vec<SceneRenderInput>, String> {
        frame.objects.iter().map(|object| {
            let callback = match object.model_id {
                119 | 122 => CallbackKind::DepthBias256,
                123 | 666 => CallbackKind::YawOutside,
                466 => CallbackKind::Empty,
                121 | 124 | 127 | 465 | 584 | 642 | 647 | 649 | 655 | 668 =>
                    CallbackKind::Generic,
                other => return Err(format!("unresolved Stage 12 PC scene callback for model {other}")),
            };
            Ok(SceneRenderInput { callback, visible: true })
        }).collect()
    }
}

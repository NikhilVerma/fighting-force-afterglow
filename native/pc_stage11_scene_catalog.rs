//! Stage 11 MOD and callback registry from PC 0041a590/00412120/00431510.
//!
//! Stage objects use checked callback bindings. The complete common item
//! resource family comes from the original 00431510 loader registry; unknown
//! callbacks still return an error instead of inventing draw behavior.

use crate::pc_asset_repository::AssetRepository;
use crate::pc_scene_frame::StageSceneFrame;
use crate::pc_scene_matrix::SceneMatrix;
use crate::pc_scene_model_callbacks::CallbackKind;
use crate::pc_scene_visibility::visible;
use crate::pc_stage_scene_renderer::SceneRenderInput;
use crate::pc_stage_scene_resources::{SceneModelCatalog, SceneModelSpec};
use std::collections::BTreeMap;

pub struct Stage11SceneCatalog {
    pub models: SceneModelCatalog,
}

fn callback(model: i32) -> Result<CallbackKind, String> {
    use CallbackKind::*;
    let kind = match model {
        56 => Hq1,
        78..=84 => Jeep,
        66 => VanBody,
        96 => FinalCar,
        93 => Wheel,
        94 | 95 | 108 | 109 => Vehicle,
        110 | 114 | 115 | 116 => Animated,
        464 => HeadingGate,
        633 => PlayerFacing,
        59 | 60 | 61 | 65 | 70 | 74 | 75 | 77 | 89 | 106 | 113 | 608 | 614 | 615 | 619 |
        620 | 621 | 622 | 623 | 624 | 627 | 629 | 630 | 641 | 593 => Generic,
        _ => return Err(format!("unresolved Stage 11 PC callback for model {model}")),
    };
    Ok(kind)
}

/// The opening stage uses the expanded model IDs, including aliases.
pub fn opening_models() -> Result<&'static [(i32, &'static str, u8)], String> {
    #[cfg(feature = "owner-data")]
    let rows = crate::pc_local_catalog::get()?.models.model_loads.as_slice();
    
    Ok(rows)
}

impl Stage11SceneCatalog {
    pub fn load(repository: &AssetRepository, group_bases: &[(u8, usize)])
        -> Result<Self, String>
    {
        let mut bindings = BTreeMap::new();
        for &(model_id, record, group) in opening_models()? {
            if let Some(previous) = bindings.insert(model_id, (record, group)) {
                if previous != (record, group) {
                    return Err(format!("conflicting PC model binding {model_id:#x}"));
                }
            }
        }
        let specs: Vec<_> = bindings.into_iter().map(|(model_id, (record, group))| {
            let base = group_bases.iter().find(|(id, _)| *id == group)
                .ok_or_else(|| format!("missing Stage 11 PDT group {group}"))?.1;
            Ok(SceneModelSpec {
                model_id, archive: "MODELS11.WAD", record,
                descriptor_group_base: i16::try_from(base)
                    .map_err(|_| "Stage 11 descriptor base exceeds i16")?,
            })
        }).collect::<Result<_, String>>()?;
        Ok(Self { models: SceneModelCatalog::load(repository, &specs)? })
    }

    /// Callback visibility is tested before each callback's model projection.
    /// PC 0040fbe0 rotates its matrix by object Y before calling 004020e0.
    pub fn inputs(&self, exe: &[u8], frame: &StageSceneFrame,
                  camera_angles: [i16; 2]) -> Result<Vec<SceneRenderInput>, String>
    {
        let mut inputs = Vec::with_capacity(frame.objects.len());
        for (slot, object) in frame.objects.iter().enumerate() {
            if object.model_id < 0x37 { break; }
            let kind = callback(object.model_id)?;
            let needs_visibility = matches!(kind, CallbackKind::Jeep |
                CallbackKind::Wheel | CallbackKind::Vehicle |
                CallbackKind::PlayerFacing);
            let is_visible = if needs_visibility {
                let mut matrix = SceneMatrix::stage_object(exe, camera_angles,
                    frame.camera_fixed, object.position_fixed, None)?;
                if kind == CallbackKind::Wheel {
                    matrix.rotate_y(exe, frame.snapshot_heading[slot] as i32)?;
                }
                visible(exe, matrix.0, 0)?
            } else { true };
            inputs.push(SceneRenderInput { callback: kind, visible: is_visible });
        }
        inputs.resize(frame.objects.len(), SceneRenderInput {
            callback: CallbackKind::Generic, visible: false,
        });
        Ok(inputs)
    }
}

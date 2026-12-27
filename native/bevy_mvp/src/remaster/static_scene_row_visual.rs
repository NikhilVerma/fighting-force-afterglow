//!Exact source-slot projection of sparse rows. Existing Prop/following views
//!remain untouched; initial placement is not a second mutable authority.
use super::StaticSceneRows;
use bevy::{prelude::*, transform::TransformSystems};
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[require(Visibility)]
pub(crate) struct StaticSceneRowVisual {
    pub slot: usize,
    pub externally_selected: bool,
}
#[derive(Component, Clone, Copy, Debug)]
#[require(Visibility)]
pub(crate) struct StaticSceneRowAuxiliary {
    pub slot: usize,
}
pub(crate) struct StaticSceneRowVisualPlugin;
impl Plugin for StaticSceneRowVisualPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            (sync, sync_auxiliary)
                .in_set(crate::remaster_rendering::SurfacePass::Albedo)
                .before(TransformSystems::Propagate),
        );
    }
}
pub(super) fn sync(
    rows: Option<Res<StaticSceneRows>>,
    rails: Option<Res<super::super::rail_weapon::ExtractedRails>>,
    order: Option<Res<super::super::scene_update_order::SceneUpdateOrder>>,
    collision: Option<Res<crate::world_collision::WorldCollision>>,
    handles: Option<Res<crate::stage_visual::item_visual::ItemMeshHandles>>,
    mut visuals: Query<(
        &StaticSceneRowVisual,
        &mut Mesh3d,
        &mut MeshMaterial3d<StandardMaterial>,
        &mut Transform,
        &mut Visibility,
    )>,
) {
    let (Some(rows), Some(collision), Some(handles)) = (rows, collision, handles) else {
        return;
    };
    for (binding, mut mesh, mut material, mut transform, mut visibility) in &mut visuals {
        if order.as_ref().is_some_and(|order|!order.is_live(binding.slot)){*visibility=Visibility::Hidden;continue;}
        //Markers can be installed before deferred begin_stage claims. A Prop-owned
        //slot never receives a sparse write, even if it shares a placement origin.
        let projected;
        let row=if let Some(row)=rows.row(binding.slot){row}else if let Some((region,rails))=collision.extraction_regions().iter().find(|region|region.source_scene_slot==binding.slot).zip(rails.as_deref()){
            projected={let mut row=*rows.initial_row(binding.slot).expect("actual rail initializer pose absent");row.model_id=rails.model(region);row};&projected
        }else{continue};
        match crate::scene_row_visual::draw_transform(collision.executable(), row) {
            Ok(None) => *visibility = Visibility::Hidden,
            Ok(Some(pose)) => match handles.0.get(&row.model_id) {
                Some((model, surface)) => {
                    if !(binding.externally_selected
                        && rows
                            .initial_row(binding.slot)
                            .is_some_and(|initial| initial.model_id == row.model_id))
                    {
                        mesh.0 = model.clone();
                        material.0 = surface.clone();
                        *visibility = Visibility::Visible;
                    }
                    *transform = pose;
                }
                None => {
                    *visibility = Visibility::Hidden;
                    error!(
                        "sparse scene slot{} model{:x} lacks loaded mesh",
                        binding.slot, row.model_id
                    );
                }
            },
            Err(error) => {
                *visibility = Visibility::Hidden;
                error!("sparse scene slot{} transform: {error}", binding.slot);
            }
        }
    }
}

pub(super) fn sync_auxiliary(
    rows: Option<Res<StaticSceneRows>>,
    rails: Option<Res<super::super::rail_weapon::ExtractedRails>>,
    order: Option<Res<super::super::scene_update_order::SceneUpdateOrder>>,
    collision: Option<Res<crate::world_collision::WorldCollision>>,
    mut visuals: Query<
        (&StaticSceneRowAuxiliary, &mut Transform, &mut Visibility),
        Without<StaticSceneRowVisual>,
    >,
) {
    let (Some(rows), Some(collision)) = (rows, collision) else {
        return;
    };
    for (binding, mut transform, mut visibility) in &mut visuals {
        if order.as_ref().is_some_and(|order|!order.is_live(binding.slot)){*visibility=Visibility::Hidden;continue;}
        let projected;
        let row=if let Some(row)=rows.row(binding.slot){row}else if let Some((region,rails))=collision.extraction_regions().iter().find(|region|region.source_scene_slot==binding.slot).zip(rails.as_deref()){
            projected={let mut row=*rows.initial_row(binding.slot).expect("actual rail initializer pose absent");row.model_id=rails.model(region);row};&projected
        }else{continue};
        if rows
            .initial_row(binding.slot)
            .is_none_or(|initial| initial.model_id != row.model_id)
        {
            *visibility = Visibility::Hidden;
            continue;
        }
        //Existing camera callback retains mesh/visibility selection; its auxiliary
        //submission shares the canonical placement and retires with the same row.
        if let Ok(Some(pose)) = crate::scene_row_visual::draw_transform(collision.executable(), row)
        {
            *transform = pose;
        }
    }
}

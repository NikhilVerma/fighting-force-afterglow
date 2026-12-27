//!Projection of an explicitly owned canonical expanded scene row. The slot is
//!431BA0 identity, notMPDorigin (which generatedchildren legitimatelyshare).
use bevy::{prelude::*,transform::TransformSystems};
use fighting_force_pc_core::pc_scene_static_initializer::SourceSceneObject;
use crate::{scripted_object_runtime::SequenceObjects,stage_visual::item_visual::ItemMeshHandles};
#[derive(Component,Clone,Copy,Debug,PartialEq,Eq)]pub(crate) struct SceneRowVisual{pub slot:usize}
pub(crate) struct SceneRowVisualPlugin;
impl Plugin for SceneRowVisualPlugin{fn build(&self,app:&mut App){app.add_systems(PostUpdate,sync.in_set(crate::remaster_rendering::SurfacePass::Albedo).before(TransformSystems::Propagate).run_if(crate::stage_render_binding::ordinary_projection_active));}}
///A retiredmodel37 hides its EXISTINGvisual. Ownership remains slotbased.
pub(crate) fn draw_transform(exe:&[u8],row:&SourceSceneObject)->Result<Option<Transform>,String>{
    if row.model_id==0x37{return Ok(None)}
    crate::stage_scene_visual::source_object_transform(exe,row).map(Some)
}
pub(crate) fn owns_projection(sequence:&SequenceObjects, order:Option<&crate::game::scene_update_order::SceneUpdateOrder>, cryo:Option<&crate::cryo_chamber_host::CryoChamberRuntime>, slot:usize)->bool{
    use crate::game::scene_update_order::SceneOwner;
    if let Some(order)=order{
        return match order.slot(slot).and_then(|id|order.owner(id)){
            Ok(SceneOwner::CanonicalRow{row})=>row.index()==slot&&sequence.shared_motion_row(slot).is_some(),
            Ok(SceneOwner::CryoRow{row})=>row.index()==slot&&cryo.is_some_and(|runtime|runtime.owns_scene_slot(slot))&&sequence.ordered_row(slot).is_some(),
            _=>false,
        };
    }
    sequence.shared_motion_row(slot).is_some()
}
fn sync(order:Option<Res<crate::game::scene_update_order::SceneUpdateOrder>>,cryo:Option<Res<crate::cryo_chamber_host::CryoChamberRuntime>>,sequence:Option<Res<SequenceObjects>>,handles:Option<Res<ItemMeshHandles>>,
    mut visuals:Query<(&SceneRowVisual,&mut Mesh3d,&mut MeshMaterial3d<StandardMaterial>,&mut Transform,&mut Visibility)>){
    let(Some(sequence),Some(handles))=(sequence,handles)else{return};
    let exe=sequence.executable_arc();
    for(binding,mut mesh,mut material,mut transform,mut visibility)in &mut visuals{
        let Some(row)=owns_projection(&sequence,order.as_deref(),cryo.as_deref(),binding.slot).then(||sequence.ordered_row(binding.slot)).flatten()else{
            *visibility=Visibility::Hidden;error!("scenevisual slot{} lost canonical motion ownership",binding.slot);continue;
        };
        match draw_transform(&exe,row){
            Ok(Some(pose))=>{
                let Some((model,surface))=handles.0.get(&row.model_id)else{
                    *visibility=Visibility::Hidden;error!("canonical scene slot{} model{:x} lacks registered mesh",binding.slot,row.model_id);continue;
                };
                mesh.0=model.clone();material.0=surface.clone();*transform=pose;*visibility=Visibility::Visible;
            }
            Ok(None)=>*visibility=Visibility::Hidden,
            Err(error)=>{*visibility=Visibility::Hidden;error!("canonical scene slot{} transform: {error}",binding.slot);}
        }
    }
}


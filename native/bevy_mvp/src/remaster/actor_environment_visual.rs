//!Read-only projections for the canonical12/14 sparse cells and existing63
//!headings. Stage11 already projects its actual StaticSceneRows cells.
use super::*;
use bevy::transform::TransformSystems;
#[derive(Component)]pub(crate) struct EnvironmentControlVisual{pub mpd:usize}
pub(crate) struct EnvironmentControlVisualPlugin;
impl Plugin for EnvironmentControlVisualPlugin{fn build(&self,app:&mut App){app.add_systems(PostUpdate,sync.before(TransformSystems::Propagate));}}
fn sync(controls:Option<Res<super::actor_environment_suffix::EnvironmentControls>>,run:Option<Res<StageRun>>,collision:Option<Res<WorldCollision>>,mut visuals:Query<(&EnvironmentControlVisual,&mut Transform)>){
 let(Some(controls),Some(run),Some(collision))=(controls,run,collision)else{return};
 for (visual,mut transform) in &mut visuals{let Some(row)=controls.row_for_projection(visual.mpd,&run)else{continue};match crate::stage_scene_visual::source_object_transform(collision.executable(),&row){Ok(pose)=>*transform=pose,Err(error)=>error!("environment source scene projection: {error}")}}
}

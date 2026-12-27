//! Shared numeral branch of source443A20, 449620 and dynamite44C4B0.
//! Read-only fuse feedback; no timer, fuse or physics writes.
use super::{ImpactArt, encoded_billboards::{Billboards,
    projected_polygon::{EncodedDiffuse,NativeReverseDepth,PolygonSurface,ProjectedPolygon,ProjectedVertex},
    projected_polygon_render::CountdownPolygonContribution}};
use crate::{camera_heading::{CameraHeading,CameraPose},cinematic_render_offsets::RenderOffsets,
    cinematic_viewport::{OutputSize,ProjectionConstants},game::world_items::{WorldItems,ItemLocation},
    presentation::FollowCamera,stage_flow::StageRun,world_collision::WorldCollision};
use crate::{
    actor_elevation::ActorElevation,
    character_visual::{CharacterAssets, CharacterVisual, RenderedSkeleton},
    content::CharacterId,
    enemy_life::EnemyDeath,
    game::{ActorSlot, Body, EnemyBrain, Player, VehicleBrain, actor_presence,
        jet_native_controller::JetRuntime, scripted_movement_owner::ScriptedActorPlayback,
        world_items::{EnemyEquipment, PlayerEquipment}},
    player_heading::PlayerHeading,
    player_life::PlayerLives,
    vulkan_runtime::VulkanRuntime,
};
use bevy::{ecs::query::QueryData, prelude::*};
use fighting_force_pc_core::{pc_projection::{ProjectionViewport,project_point},pc_scene_matrix::SceneMatrix};

fn ordinal(model:i32,uses:i16,tick:u32)->Option<usize>{
    if !matches!(model,0x1f0|0x1f1)||uses<=0{return None}
    let digit=(i32::from(uses)+29)/30;
    //4496F5..4970C: digit>1 jumps directly to draw, including digit2.
    if digit==1&&tick&2==0{return None}Some((digit+0x79)as usize)
}
/// Actual source free-item anchor. Held items require the hand matrix and are
/// explicitly excluded rather than projected at their actor-owned XZ row.
pub(crate) fn collect_free(
    items:&WorldItems,offsets:&RenderOffsets,exe:&[u8],pose:CameraPose,tick:u32,
    art:&ImpactArt,texture:Handle<Image>,viewport:ProjectionViewport,clip:Mat4,
)->Result<CountdownPolygonContribution,String>{
    let mut rows=Vec::new();
    for(slot,item)in items.slots.iter().enumerate(){
        if !matches!(item.location,ItemLocation::Ground|ItemLocation::Dropped){continue}
        if !matches!(item.model_id,0x1f0|0x1f1)||item.use_count<=0{continue}
        let anchor=[item.position.x,item.y_fixed.wrapping_add(offsets.get(item.model_id)?),item.position.z];
        let mut matrix=SceneMatrix::stage_object(exe,[pose.yaw,pose.pitch],pose.offset,anchor,None)?;
        //44C4B0 projects its fuse tip AFTER item yaw/pitch/roll. The numeral
        //uses local0, so these rotations leave its existing anchor unchanged.
        if item.heading!=0{matrix.rotate_y(exe,i32::from(item.heading))?;}
        if item.presentation_pitch()!=0{matrix.rotate_x(exe,i32::from(item.presentation_pitch()))?;}
        if item.presentation_roll()!=0{matrix.rotate_z(exe,i32::from(item.presentation_roll()))?;}
        if item.model_id==0x1f1{
            if let Some(flare)=free_flare(matrix,viewport,clip,art,texture.clone(),tick,slot as u64)?{rows.push(flare);}
        }
        let Some(ordinal)=ordinal(item.model_id,item.use_count,tick)else{continue};
        if let Some(row)=numeral(matrix,ordinal,viewport,clip,art,texture.clone(),slot as u64)?{
            rows.push(row);
        }
    }
    Ok(CountdownPolygonContribution{rows})
}

fn numeral(matrix:SceneMatrix,ordinal:usize,viewport:ProjectionViewport,clip:Mat4,art:&ImpactArt,
    texture:Handle<Image>,submission:u64)->Result<Option<ProjectedPolygon>,String>{
    let descriptor=art.descriptors().get(ordinal*2).ok_or("countdown FXSPRITE descriptor missing")?;
    if descriptor.flags!=8{return Err("countdown descriptor material differs from proven flag8".into())}
    let point=project_point(matrix.0,[0;3],viewport);
    if point.outside{return Ok(None)}
    let depth=if point.depth>64{point.depth-64}else{point.depth};
    if depth<=0{return Ok(None)}
    let reverse=NativeReverseDepth::from_view_distance(depth as f32/256.,clip)?;
    //4452F0 uses descriptor pixel dimensions, top-left anchor, no perspective
    //size multiplier. Atlas loader uses the proven non-doubled texture mode.
    let[width,height]=descriptor.size;
    let[left,right,top,bottom]=descriptor.bounds;
    let page=Vec2::new(f32::from(descriptor.page%4),f32::from(descriptor.page/4));
    let uv=[[left,top],[right,top],[right,bottom],[left,bottom]];
    let xy=[[point.x as f32,point.y as f32],[point.x as f32+f32::from(width),point.y as f32],
        [point.x as f32+f32::from(width),point.y as f32+f32::from(height)],
        [point.x as f32,point.y as f32+f32::from(height)]];
    let fan=std::array::from_fn(|i|ProjectedVertex{
        viewport_uv:Vec2::from_array(xy[i])/Vec2::new(viewport.right,viewport.bottom),
        reverse_depth:reverse,reciprocal_w:1./depth as f32,
        texture_uv:(page+Vec2::from_array(uv[i]))/4.,
        //Real424AA0 flag8 normalizes ALL four4452F0 corners toFFFFFFFF.
        diffuse:EncodedDiffuse::from_rgba8([255;4]),
    });
    Ok(Some(ProjectedPolygon{fan,surface:PolygonSurface::Textured(texture),
order_depth:depth as f32/256.,submission}))
}

#[derive(QueryData)]
pub(super) struct HeldCountdownActor {
    slot: &'static ActorSlot,
    character: &'static CharacterId,
    body: &'static Body,
    elevation: &'static ActorElevation,
    visual: &'static CharacterVisual,
    skeleton: Option<&'static RenderedSkeleton>,
    scripted: Option<&'static ScriptedActorPlayback>,
    player: Has<Player>,
    player_heading: Option<&'static PlayerHeading>,
    brain: Option<&'static EnemyBrain>,
    player_gear: Option<&'static PlayerEquipment>,
    enemy_gear: Option<&'static EnemyEquipment>,
    death: Option<&'static EnemyDeath>,
    jet: Option<&'static JetRuntime>,
    vulkan: Option<&'static VulkanRuntime>,
    visibility: Option<&'static Visibility>,
}

fn collect_held(
    actors:&Query<HeldCountdownActor,Without<VehicleBrain>>,items:&WorldItems,
    lives:&PlayerLives,source:&CharacterAssets,camera:CameraPose,tick:u32,
    art:&ImpactArt,texture:Handle<Image>,viewport:ProjectionViewport,clip:Mat4,
)->Result<Vec<ProjectedPolygon>,String>{
    let mut ordered=actors.iter().collect::<Vec<_>>();
    // 443A20 draws nonplayers before players. The common compositor rekeys
    // the resulting vector, so equal-depth order follows these submissions.
    ordered.sort_by_key(|actor|(actor.player,actor.slot.0));
    let mut rows=Vec::new();
    for actor in ordered {
        let alias=if actor.player {
            actor.player_gear.and_then(|equipment|equipment.right)
        } else {
            actor.enemy_gear.and_then(|equipment|equipment.right)
        };
        let Some(slot)=alias else{continue};
        let Some(item)=items.slots.get(slot).filter(|item|item.location==ItemLocation::Held)
            else{continue};
        let Some(digit)=ordinal(item.model_id,item.use_count,tick) else{continue};
        if actor.visibility==Some(&Visibility::Hidden){continue;}
        let kind=actor_presence::kind_from_owners(actor.player,Some(*actor.character),
            actor.brain,actor.scripted,false,false)?;
        if actor_presence::project(*actor.slot,actor.player,kind,Some(lives))?.is_none(){continue;}
        let age=if actor.player{lives.get(crate::game::PlayerSlot::FIRST).source_death_age()}else{
            actor.vulkan.map(|runtime|runtime.death_age as u8)
                .or_else(||actor.jet.map(|runtime|runtime.death_age as u8))
                .or_else(||actor.death.map(|death|death.counter)).unwrap_or(0)
        };
        if age&2!=0{continue;}
        let origin=[actor.body.source_position.x,actor.elevation.source_fixed(),actor.body.source_position.z];
        if !source.source_geometry_visible(*actor.character,origin,camera)?{continue;}
        let heading=if actor.player{actor.player_heading.map(|heading|heading.index)}else{
            actor.brain.map(|brain|brain.heading_index)
        }.ok_or("held countdown actor lacks source heading")?;
        let pose=source.actor_render_pose(*actor.character,actor.visual,actor.skeleton)?;
        let matrix=source.source_held_attachment_matrix(
            *actor.character,pose,item.model_id,false,origin,heading,camera,
        )?;
        if let Some(row)=numeral(matrix,digit,viewport,clip,art,texture.clone(),slot as u64)?{
            rows.push(row);
        }
    }
    Ok(rows)
}

///44C4B0->443840(local0,64,0)->445060. Actual FXSPRITE ordinal42 has
///flags11hex and source light50hex, and428560 fixes SRCALPHA/INVSRCALPHA.
///The existing pc_effect_sprite builder owns descriptor/size/clip arithmetic.
fn free_flare(matrix:SceneMatrix,viewport:ProjectionViewport,clip:Mat4,art:&ImpactArt,
    texture:Handle<Image>,tick:u32,submission:u64)->Result<Option<ProjectedPolygon>,String>{
    use fighting_force_pc_core::{pc_actor_packets::ActorDescriptor,
        pc_effect_sprite::{effect_sprite_with_style,EffectSpriteStyle},pc_screen_clip::ClipViewport};
    let descriptor=art.descriptors().get(0x42*2).ok_or("dynamite flare descriptor missing")?;
    if descriptor.flags!=0x11{return Err("dynamite flare descriptor differs from proven11hex".into())}
    let point=project_point(matrix.0,[0,64,0],viewport);
    let descriptors=art.descriptors().iter().map(|d|ActorDescriptor{uv_bounds:d.bounds,flags:d.flags,page:d.page as i16}).collect::<Vec<_>>();
    let sizes=art.descriptors().iter().map(|d|d.size).collect::<Vec<_>>();
    let polygon=effect_sprite_with_style(EffectSpriteStyle{ordinal:0x42,size:if tick&1==0{256.}else{448.},light:0x50},
        0,point,0,&descriptors,&sizes,[viewport.right/320.,viewport.bottom/240.],
        ClipViewport{right:viewport.right,bottom:viewport.bottom,depth_scale:f32::from_bits(0x37800d56)})?;
    let Some(polygon)=polygon else{return Ok(None)};
    let reverse=NativeReverseDepth::from_view_distance(point.depth as f32/256.,clip)?;
    let page=Vec2::new(f32::from(polygon.page%4),f32::from(polygon.page/4));
    let fan=polygon.vertices.iter().map(|v|ProjectedVertex{
        viewport_uv:Vec2::new(v.x/viewport.right,v.y/viewport.bottom),reverse_depth:reverse,
        reciprocal_w:v.reciprocal_depth,texture_uv:(page+Vec2::new(v.u,v.v))/4.,
        diffuse:EncodedDiffuse::from_rgba8([(v.diffuse>>16)as u8,(v.diffuse>>8)as u8,v.diffuse as u8,(v.diffuse>>24)as u8]),
    }).collect::<Vec<_>>().try_into().map_err(|_|"dynamite flare did not produce a four-corner packet")?;
    Ok(Some(ProjectedPolygon{fan,surface:PolygonSurface::Textured(texture),order_depth:point.depth as f32/256.,submission}))
}

pub(super) fn release(world:&mut World){
    let entities=world.query_filtered::<Entity,With<CountdownPolygonContribution>>().iter(world).collect::<Vec<_>>();
    for entity in entities{world.entity_mut(entity).remove::<CountdownPolygonContribution>();}
}

pub(super) fn sync(
    comfort: Option<Res<crate::user_settings::ImpactComfort>>,
    mut commands:Commands,items:Res<WorldItems>,offsets:Option<Res<RenderOffsets>>,
    collision:Res<WorldCollision>,heading:Res<CameraHeading>,run:Res<StageRun>,
    art:Res<ImpactArt>,atlas:Res<Billboards>,phase:Res<State<crate::game::GamePhase>>,
    cameras:Query<(Entity,&Camera),With<FollowCamera>>,
    actors:Query<HeldCountdownActor,Without<VehicleBrain>>,
    source:Res<CharacterAssets>,lives:Res<PlayerLives>,
){
    for(entity,camera)in &cameras{
        let active=matches!(phase.get(),crate::game::GamePhase::Playing|crate::game::GamePhase::Paused);
        let(Some(size),Some(offsets))=(camera.physical_viewport_size().filter(|_|camera.is_active&&active),offsets.as_deref())else{
            commands.entity(entity).remove::<CountdownPolygonContribution>();continue};
        let result=(||{
            let view=crate::cinematic_viewport::view(OutputSize{width:size.x as i32,height:size.y as i32},
                ProjectionConstants::SUPPLIED_PC,[[0.;4];3],1.,100,
                comfort.as_deref().copied().unwrap_or_default().horizontal_offset(run.prop_effect_frames))?;
            let viewport=ProjectionViewport{
                scale_x:view.scale[0],scale_y:view.scale[1],center_x:view.center[0],center_y:view.center[1],
                right:view.bounds[0],bottom:view.bounds[1],
            };
            let clip=camera.clip_from_view();
            let pose=heading.pose();
            let tick=run.ticks as u32;
            let mut rows=collect_held(&actors,&items,&lives,&source,pose,tick,&art,atlas.texture.clone(),viewport,clip)?;
            rows.extend(collect_free(&items,offsets,collision.executable(),pose,tick,&art,atlas.texture.clone(),viewport,clip)?.rows);
            Ok::<_,String>(CountdownPolygonContribution{rows})
        })();
        match result{
            Ok(contribution)if !contribution.rows.is_empty()=>{commands.entity(entity).insert(contribution);}
            Ok(_)=>{commands.entity(entity).remove::<CountdownPolygonContribution>();}
            Err(error)=>{warn!("source grenade countdown: {error}");commands.entity(entity).remove::<CountdownPolygonContribution>();}
        }
    }
}


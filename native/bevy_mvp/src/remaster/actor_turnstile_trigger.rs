//!Concrete40E890 map/hand join. Scene mutation stays on the existing Prop
//!owner; its collision counter is a distinct borrowed field, not a second row.
use super::*;
use super::turnstile_token::{self,TurnstileScene,TurnstileMap};
struct Scene<'a>{model:&'a mut i32,position:[i32;2],mpd:usize}
impl TurnstileScene for Scene<'_>{
    fn model(&self)->i32{*self.model}fn set_model(&mut self,m:i32){*self.model=m;}
    fn position_xz(&self)->[i32;2]{self.position}fn mpd_offset(&self)->usize{self.mpd}
}
struct Map<'a>{collision:&'a mut WorldCollision,health:&'a mut i32,scene_slot:Option<usize>,prop_order:usize}
impl TurnstileMap for Map<'_>{
    fn disable_trigger(&mut self,record:usize)->Result<(),String>{
        self.collision.with_record_gate(record,|gate|*gate=0)?;self.collision.set_region_type(record,17)
    }
    fn rebuild_first_other_linked(&mut self,trigger:usize,_mpd:usize,origin:[i16;2],model:i32)->Result<(),String>{
        if model!=300{return Err("40E890 rebuild requested non300 model".into())}
        let other=(0..self.collision.source_collision_count()).find(|&record|{
            if record==trigger{return false}
            if let Some(slot)=self.scene_slot{return self.collision.linked_scene_slot(record)==Some(slot)}
            match self.collision.callback_target(record){
                Some(crate::world_collision::CollisionCallbackTarget::AppendedObject{order})=>order==self.prop_order,
                Some(crate::world_collision::CollisionCallbackTarget::MapObject{prop_order,..})=>prop_order==Some(self.prop_order),None=>false,
            }
        });
        let Some(record)=other else{return Ok(())};
        let profile=self.collision.turnstile_open_profile()?;
        let fighting_force_pc_core::pc_object_collision::ObjectGeometry::Rectangle{min_x,max_x,min_z,max_z}=profile.geometry else{return Err("300 collision profile must be rectangular".into())};
        let gate=i16::from(profile.collision_code);let initial_hits=profile.initial_hits;let selector=profile.callback_index;
        let bounds=[origin[0].wrapping_add(min_x as i16),origin[0].wrapping_add(max_x as i16),
            origin[1].wrapping_add(min_z as i16),origin[1].wrapping_add(max_z as i16)];
        self.collision.replace_record_rectangle(record,bounds,gate)?;
        self.collision.set_point_probe_selector(record,i16::from(selector))?;
        *self.health=i32::from(initial_hits);
        Ok(())
    }
}
pub(super) fn apply(world:&mut World,actor:Entity,record:usize)->Result<(),String>{
    let alias=if let Some(hand)=world.get::<PlayerEquipment>(actor){hand.right}
        else if let Some(hand)=world.get::<EnemyEquipment>(actor){hand.right}
        else if world.get::<BikeActor>(actor).is_some()||world.get::<VehicleBrain>(actor).is_some(){None}
        else{return Err("40E890 actor has no actual right-hand owner".into())};
    let Some(alias)=alias else{return Ok(())};
    if world.resource::<WorldItems>().slots.get(alias).ok_or("40E890 item alias outside pool")?.model_id!=0x202{return Ok(())}
    let collision=world.resource::<WorldCollision>();let target=collision.callback_target(record).ok_or("40E890 trigger has null scene link")?;
    let scene_slot=collision.linked_scene_slot(record);
    let object=world.iter_entities().find_map(|e|e.get::<Prop>().filter(|p|target.matches_prop(p)).map(|_|e.id()))
        .ok_or("40E890 turnstile lacks its existing canonical Prop owner")?;
    world.resource_scope(|world,mut collision:Mut<WorldCollision>|{
        world.resource_scope(|world,mut items:Mut<WorldItems>|{
            world.resource_scope(|world,mut run:Mut<StageRun>|{
                world.resource_scope(|world,mut sounds:Mut<SoundCueQueue>|{
                    let[mut actor,mut object]=world.get_entity_mut([actor,object]).map_err(|e|e.to_string())?;
                    let mut prop=object.get_mut::<Prop>().ok_or("40E890 turnstile owner disappeared")?;
                    let prop=&mut *prop;
                    let mut map=Map{collision:&mut collision,health:&mut prop.health,scene_slot,prop_order:prop.collision_order};
                    let mut scene=Scene{model:&mut prop.model_id,position:[prop.source_position.x,prop.source_position.z],mpd:prop.source_mpd_offset};
                    if let Some(mut hand)=actor.get_mut::<PlayerEquipment>(){
                        turnstile_token::use_token(record,&mut scene,&mut *hand,&mut items,&mut run,&mut sounds,&mut map)?;
                    }else if let Some(mut hand)=actor.get_mut::<EnemyEquipment>(){
                        turnstile_token::use_token(record,&mut scene,&mut *hand,&mut items,&mut run,&mut sounds,&mut map)?;
                    }else{return Err("40E890 right-hand owner disappeared".into())}
                    Ok(())
                })
            })
        })
    })
}



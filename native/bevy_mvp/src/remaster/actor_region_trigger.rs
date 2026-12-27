//!Source43B000 per-slot +66 clear and4378B0 trigger callbacks.
use super::*;
use fighting_force_pc_core::pc_actor_regions::{self,RegionHost,Region,Shape,OrientedObject};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct RailLink{pub record:usize,pub heading:u16}
#[derive(Component,Clone,Copy,Debug,Default,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ActorRegionState{
    pub directions:u8,
    #[serde(deserialize_with="checkpoint::required_option")]
    pub rail:Option<RailLink>,
    ///Source9D/9E/9F signed light channels; visual application is separate.
    #[serde(deserialize_with="checkpoint::required_option")]
    pub lighting:Option<[i8;3]>,
}
struct Host<'a>{world:&'a mut World,actor:Entity}
impl RegionHost for Host<'_>{
    fn record_count(&self)->usize{self.world.resource::<WorldCollision>().source_collision_count()}
    fn record(&self,index:usize)->Result<Region,String>{
        use fighting_force_pc_core::pc_collision::RuntimeGeometry;
        let collision=self.world.resource::<WorldCollision>();
        let callback_type=collision.region_type(index)?;
        if pc_actor_regions::callback(callback_type)?==pc_actor_regions::Callback::None{return Ok(Region::NoCallback)}
        let shape=match collision.region_geometry(index)?{
            RuntimeGeometry::Rectangle{min_x,max_x,min_z,max_z}=>Shape::Rectangle{min:[min_x,min_z],max:[max_x,max_z]},
            RuntimeGeometry::Circle{center_x,center_z,radius}=>Shape::Circle{center:[center_x,center_z],radius},
            RuntimeGeometry::OrientedRectangle{half_width_x,half_length_z,..}=>{
                let target=collision.allocated_callback_target(index);
                let object=if let Some(target)=target{
                    let prop=self.world.iter_entities().find_map(|e|e.get::<Prop>().filter(|p|target.matches_prop(p)));
                    if let Some(prop)=prop{Some(OrientedObject{center:[prop.source_position.x>>16,prop.source_position.z>>16],heading:prop.source_heading as u16})}
                    else if let Some(row)=collision.allocated_scene_slot(index).and_then(|slot|
                        self.world.get_resource::<crate::scripted_object_runtime::SequenceObjects>().and_then(|objects|objects.ordered_row(slot))){
                        Some(OrientedObject{center:[row.position.x>>16,row.position.z>>16],heading:row.orientation.yaw as u16})
                    }else{return Err(format!("4378B0 oriented linked scene {target:?} has no live canonical owner"))}
                }else{None};
                Shape::Oriented{half:[half_width_x,half_length_z],object}
            }
        };
        Ok(Region::Active{callback_type,shape})
    }
    fn position(&self)->Result<[i32;2],String>{let p=self.world.get::<Body>(self.actor).ok_or("4378B0 actor Body missing")?.source_position;Ok([p.x>>16,p.z>>16])}
    fn heading(&self)->Result<i16,String>{
        self.world.get::<PlayerHeading>(self.actor).map(|h|h.index as i16)
            .or_else(||self.world.get::<EnemyBrain>(self.actor).map(|b|b.heading_index as i16))
            .or_else(||self.world.get::<BikeActor>(self.actor).map(|b|b.motion.heading() as i16))
            .or_else(||self.world.get::<VehicleBrain>(self.actor).map(|v|v.motion.heading as i16))
            .ok_or("4378B0 actor heading missing".into())
    }
    fn light(&mut self,rgb:[i8;3])->Result<(),String>{self.world.get_mut::<ActorRegionState>(self.actor).ok_or("4378B0 actor region state missing")?.lighting=Some(rgb);Ok(())}
    fn rail(&mut self,record:usize,heading:u16,direction:u8)->Result<(),String>{
        let mut state=self.world.get_mut::<ActorRegionState>(self.actor).ok_or("4378B0 actor region state missing")?;
        state.directions|=direction;state.rail=Some(RailLink{record,heading});Ok(())
    }
    fn key_gate(&mut self,record:usize)->Result<(),String>{super::actor_turnstile_trigger::apply(self.world,self.actor,record)}
}
///Runs even if38670 was skipped for finished/null/kind17 admission. There is
///no generic stage callback substitution and no fresh collision snapshot.
pub(super) fn post_slot(world:&mut World,actor:Entity)->Result<(),String>{
    if !super::actor_presence::active(world,actor)?{return Ok(())}
    world.get_mut::<ActorRegionState>(actor).ok_or("43B000 actor region state missing")?.directions=0;
    let exe=world.resource::<WorldCollision>().executable_handle();
    pc_actor_regions::scan(&exe,&mut Host{world,actor})?;Ok(())
}





#[path="actor_region_checkpoint.rs"]
mod checkpoint;

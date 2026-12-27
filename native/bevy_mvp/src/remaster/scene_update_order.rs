//! Order-only ownership of the static43B000 scene slots. The index never owns
//! model, position, animation, health, collider or RNG state.
use bevy::prelude::{Entity,Resource};
use fighting_force_pc_core::pc_ordered_stage_map::{ObjectOrigin,OrderedMapInit};
use super::ActorSlot;
use crate::stage_catalog::StageId;
use std::collections::HashMap;

#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,Hash)]
pub(crate) struct SceneSlot(usize);
impl SceneSlot{pub(crate) fn index(self)->usize{self.0}}

/// A reference to the existing mutable owner, not another scene row.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum SceneOwner{
    Prop(Entity),
    ///Paired noncolliding member stored by that same Prop (shell/vehicle).
    PropFollowing(Entity),
    CanonicalRow{row:SceneSlot},
    ///Sparse actual scene cell, excluding all Prop/following/sequence owners.
    StaticRow{row:SceneSlot},
    ///Existing mutable ExtractedRails model; no duplicate sparse row cell.
    ExtractedRail{row:SceneSlot},
    ///Canonical row with the real shared CryoChamberRuntime state owner.
    CryoRow{row:SceneSlot},
    Stage21Object{object:usize},
    Stage41Object{object:usize},
    ///Existing environment-control cell/aircraft-heading owner, never a row copy.
    EnvironmentControl{control:usize},
}
impl SceneOwner{
    fn entity(self)->Option<Entity>{match self{Self::Prop(e)|Self::PropFollowing(e)=>Some(e),_=>None}}
    fn remapped(self,entities:&HashMap<Entity,Entity>)->Result<Self,String>{
        Ok(match self{
            Self::Prop(entity)=>Self::Prop(*entities.get(&entity).ok_or("scene Prop owner missing from restore entity map")?),
            Self::PropFollowing(entity)=>Self::PropFollowing(*entities.get(&entity).ok_or("scene following owner missing from restore entity map")?),
            other=>other,
        })
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum SceneOrigin{
    Initialized(ObjectOrigin),
    VehicleHandoff{actor:ActorSlot},
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct SceneBinding{
    pub slot:SceneSlot,pub origin:SceneOrigin,
    ///Unclaimed is an explicit incomplete registration, never a successful
    ///empty callback. A global dispatcher must refuse to invent its owner.
    pub owner:Option<SceneOwner>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct VehicleSceneSlots{pub body:SceneSlot,pub following:SceneSlot}

#[derive(Resource,Clone,Debug,PartialEq,Eq)]
pub(crate) struct SceneUpdateOrder{stage:StageId,entries:Vec<SceneBinding>,live_count:usize,initial_origins:Vec<ObjectOrigin>,initial_following:Vec<(SceneSlot,SceneSlot)>}
impl SceneUpdateOrder{
    pub(crate) fn from_initialized(stage:&StageId,initial:&OrderedMapInit)->Result<Self,String>{
        if initial.objects.len()!=initial.origins.len(){return Err("scene order rows and source identities differ in length".into())}
        let mut order=Self::from_provenance(stage,&initial.origins)?;
        for (child,(row,origin)) in initial.objects.iter().zip(&initial.origins).enumerate(){
            let Some(parent)=origin.parent_slot else{continue};let parent_row=initial.objects.get(parent).ok_or("following source parent absent")?;
            let shell=origin.generated_by==fighting_force_pc_core::pc_ordered_stage_map::GeneratedBy::VehicleShell00411dc0&&parent_row.model_id==0x2d0&&row.model_id==0x2d3;
            let wheel=origin.generated_by==fighting_force_pc_core::pc_ordered_stage_map::GeneratedBy::VehicleShell00411dc0&&matches!(parent_row.model_id,0x5e|0x5f|0x6c|0x6d)&&row.model_id==0x5d;
            if shell||wheel{order.add_initial_following(parent,child)?;}
        }Ok(order)
    }
    ///Metadata-only bootstrap when an existing stage loader owns row/item
    ///initialization. No dummy object rows or invented RNG state are needed.
    pub(crate) fn from_provenance(stage:&StageId,origins:&[ObjectOrigin])->Result<Self,String>{
        let mut entries=Vec::with_capacity(origins.len());
        for (index,origin) in origins.iter().copied().enumerate(){
            if origin.parent_slot.is_some_and(|parent|parent>=origins.len()){
                return Err("scene order source parent lies outside initialized pool".into())
            }
            entries.push(SceneBinding{slot:SceneSlot(index),origin:SceneOrigin::Initialized(origin),owner:None});
        }
        Ok(Self{stage:stage.clone(),live_count:entries.len(),entries,initial_origins:origins.to_vec(),initial_following:Vec::new()})
    }
    pub(crate) fn from_stage11(executable:&[u8],mpd:&[u8])->Result<Self,String>{
        let origins=fighting_force_pc_core::pc_stage11_scene_origins::load(executable,mpd)?;
        let mut order=Self::from_provenance(&StageId::parse("11")?,&origins)?;
        for(parent,child)in fighting_force_pc_core::pc_stage11_scene_origins::wheel_pairs(executable,mpd)?{order.add_initial_following(parent,child)?;}
        Ok(order)
    }
    fn add_initial_following(&mut self,parent:usize,child:usize)->Result<(),String>{
        let parent=self.slot(parent)?;let child=self.slot(child)?;
        let p=self.initialized_origin(parent)?;let c=self.initialized_origin(child)?;
        if child.index()!=parent.index()+1||c.parent_slot!=Some(parent.index())||p.mpd_offset!=c.mpd_offset{
            return Err("following source initializer identity is not adjacent to its actual parent".into())
        }
        self.initial_following.push((parent,child));Ok(())
    }
    pub(crate) fn reset_for_new_attempt(&mut self){
        self.live_count=self.initial_origins.len();
        self.entries=self.initial_origins.iter().copied().enumerate().map(|(index,origin)|SceneBinding{
            slot:SceneSlot(index),origin:SceneOrigin::Initialized(origin),owner:None}).collect();
    }
    pub(crate) fn bind_prop(&mut self,slot:SceneSlot,entity:Entity)->Result<(),String>{
        if matches!(self.binding(slot.index())?.owner,Some(SceneOwner::CanonicalRow{..}|SceneOwner::CryoRow{..})){return Ok(())}
        let mut bindings=vec![(slot,SceneOwner::Prop(entity))];
        for &(parent,following)in &self.initial_following{if parent==slot{bindings.push((following,SceneOwner::PropFollowing(entity)));}}
        self.bind_batch(bindings)
    }
    pub(crate) fn bindings(&self)->&[SceneBinding]{&self.entries}

    pub(crate) fn stage(&self)->&StageId{&self.stage}
    ///Source C6F9C0. Allocated identity/cells remain available to linked records.
    pub(crate) fn len(&self)->usize{self.live_count}
    pub(crate) fn is_live(&self,index:usize)->bool{index<self.live_count}
    pub(crate) fn reduce_live_count(&mut self,next_len:usize)->Result<(),String>{
        if next_len>self.live_count{return Err("scene count reduction cannot grow the live pool".into())}
        self.live_count=next_len;Ok(())
    }
    pub(crate) fn slot(&self,index:usize)->Result<SceneSlot,String>{self.binding(index).map(|b|b.slot)}
    ///Call for each cursor turn, not on a captured initial-length iterator.
    ///This allows source tail appends to become visible in the same traversal.
    pub(crate) fn binding(&self,index:usize)->Result<&SceneBinding,String>{
        self.entries.get(index).ok_or_else(||format!("scene slot{index} is outside the live order"))
    }
    pub(crate) fn owner(&self,slot:SceneSlot)->Result<SceneOwner,String>{
        self.binding(slot.0)?.owner.ok_or_else(||format!("scene slot{} has no registered actual owner",slot.0))
    }
    pub(crate) fn initialized_origin(&self,slot:SceneSlot)->Result<ObjectOrigin,String>{
        match self.binding(slot.0)?.origin{SceneOrigin::Initialized(origin)=>Ok(origin),
            SceneOrigin::VehicleHandoff{..}=>Err("dynamic scene slot has no MPD initializer identity".into())}
    }
    pub(crate) fn bind(&mut self,slot:SceneSlot,owner:SceneOwner)->Result<(),String>{self.bind_batch([(slot,owner)])}
    ///Validate the entire registration first: a conflict never leaves a partly
    ///claimed factory, and repeated identical registration is harmless.
    pub(crate) fn bind_batch(&mut self,bindings:impl IntoIterator<Item=(SceneSlot,SceneOwner)>)->Result<(),String>{
        let bindings=bindings.into_iter().collect::<Vec<_>>();
        for (i,&(slot,owner)) in bindings.iter().enumerate(){
            let current=self.binding(slot.0)?;
            if matches!(owner,SceneOwner::CanonicalRow{row}|SceneOwner::CryoRow{row}|SceneOwner::StaticRow{row}|SceneOwner::ExtractedRail{row}if row!=slot){return Err("canonical owner must reference the exact same source scene slot".into())}
            if current.owner.is_some_and(|actual|actual!=owner){return Err(format!("scene slot{} already belongs to another owner",slot.0))}
            if self.entries.iter().any(|entry|entry.slot!=slot&&entry.owner==Some(owner)){
                return Err("one actual scene member cannot own two source slots".into())
            }
            for &(other_slot,other_owner) in &bindings[..i]{
                if other_slot==slot&&other_owner!=owner{return Err("factory claims one scene slot twice".into())}
                if other_slot!=slot&&other_owner==owner{return Err("factory claims one actual scene member twice".into())}
            }
        }
        for (slot,owner) in bindings{self.entries[slot.0].owner=Some(owner);}
        Ok(())
    }
    ///42BD70 counter47 appends42 then41 at the CURRENT static tail. The
    ///following member is real paired state, not an invented second Entity.
    ///Both metadata entries publish together, after all validation/allocation.
    pub(crate) fn append_vehicle_pair(&mut self,entity:Entity,actor:ActorSlot)->Result<VehicleSceneSlots,String>{
        if self.entries.iter().any(|entry|entry.owner.is_some_and(|owner|owner.entity()==Some(entity))){
            return Err("vehicle handoff entity already has registered scene members".into())
        }
        if self.live_count!=self.entries.len(){return Err("vehicle tail reuse of retained inactive scene identities is not joined".into())}
        let body=self.entries.len();let following=body.checked_add(1).ok_or("scene tail overflow")?;
        following.checked_add(1).ok_or("scene tail overflow")?;
        self.entries.try_reserve(2).map_err(|e|format!("cannot reserve vehicle scene pair: {e}"))?;
        let slots=VehicleSceneSlots{body:SceneSlot(body),following:SceneSlot(following)};
        let origin=SceneOrigin::VehicleHandoff{actor};
        self.entries.push(SceneBinding{slot:slots.body,origin,owner:Some(SceneOwner::Prop(entity))});
        self.entries.push(SceneBinding{slot:slots.following,origin,owner:Some(SceneOwner::PropFollowing(entity))});
        self.live_count=self.entries.len();
        Ok(slots)
    }
    ///Source tail-count reductions stop visiting those rows. Return metadata
    ///for the caller's actual owner cleanup; this never despawns/copies state.
    pub(crate) fn truncate_tail(&mut self,next_len:usize)->Result<Vec<SceneBinding>,String>{
        if next_len>self.live_count{return Err("scene tail reduction cannot grow the live pool".into())}
        self.live_count=next_len;Ok(self.entries.split_off(next_len))
    }
    ///Quicksave restoration remaps references only. Validate all mappings
    ///before changing any entry, so missing owners do not corrupt the index.
    pub(crate) fn remap_entities(&mut self,entities:&HashMap<Entity,Entity>)->Result<(),String>{
        let remapped=self.entries.iter().map(|entry|entry.owner.map(|owner|owner.remapped(entities)).transpose()).collect::<Result<Vec<_>,_>>()?;
        for (i,owner) in remapped.iter().enumerate(){
            if owner.is_some()&&remapped[..i].contains(owner){return Err("restore map aliases two actual scene members".into())}
        }
        for (entry,owner) in self.entries.iter_mut().zip(remapped){entry.owner=owner;}
        Ok(())
    }
}







#[path="scene_order_checkpoint.rs"]
mod checkpoint;
pub(crate) use checkpoint::SceneOrderSnapshot;

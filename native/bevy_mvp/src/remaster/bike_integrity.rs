//! Actual kind51 allocation vitality, independent of combat Fighter state.
//!42CAB0 seeds health from the selected stage INT descriptor's byte6.
use bevy::prelude::*;
use fighting_force_pc_core::{pc_asset_repository::AssetRepository,pc_spawn_item};
use crate::stage_catalog::StageId;

#[derive(Component,Clone,Copy,Debug,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BikeIntegrity{current:i16,maximum:i16,defense:u8,accumulated_hit:i16,#[serde(deserialize_with="required_checkpoint_option")]last_damage_from:Option<u8>}
impl BikeIntegrity{
    pub(crate) fn current_integrity(&self)->i16{self.current}
    pub(crate) fn defense(&self)->u8{self.defense}
    pub(crate) fn accumulated_hit(&self)->i16{self.accumulated_hit}
    pub(crate) fn decay_hit_total(&mut self){if self.accumulated_hit>0{self.accumulated_hit-=1;}}
    pub(crate) fn last_damage_from(&self)->Option<u8>{self.last_damage_from}
    ///09210 clears4A before43C380, then explicitly clears81 afterwards.
    pub(crate) fn reset_impact_total(&mut self){self.accumulated_hit=0;}
    pub(crate) fn apply_damage_result(&mut self,result:fighting_force_pc_core::pc_damage::DamageResult){
        self.current=result.health;self.accumulated_hit=result.hit_total;
        self.last_damage_from=(result.last_attacker!=0xff).then_some(result.last_attacker);
    }
    pub(crate) fn clear_damage_credit(&mut self){self.last_damage_from=None;}
    ///40AC60 writes signed+42 directly, even when the result is negative.
    pub(crate) fn set_source_integrity(&mut self,value:i16){self.current=value;}
    pub(crate) fn maximum_integrity(&self)->i16{self.maximum}
}
///Immutable allocation data; it is never a replacement for an existing bike's
///current state. No default exists: construction requires its actual INT file.
#[derive(Resource,Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct BikeSpawnProfile{descriptor_stat:u8,defense:u8}
impl BikeSpawnProfile{
    pub(crate) fn from_stage(repository:&AssetRepository,stage:&StageId,exe:&[u8])->Result<Self,String>{
        let(lev,_)=repository.read_wad(&stage.level_int())
            .map_err(|e|format!("{} bike51 allocation INT: {e}",stage.as_str()))?;
        let(pointer,descriptor_stat)=pc_spawn_item::actor_descriptor_header(exe,&lev,51)
            .map_err(|e|format!("{} bike51 descriptor: {e}",stage.as_str()))?;
        let offset=pointer.checked_sub(0x00c7_3d00).ok_or("bike descriptor precedes INT image")? as usize;
        let defense=*lev.get(offset+7).ok_or("bike descriptor defense byte missing")?;
        Ok(Self{descriptor_stat,defense})
    }
    pub(crate) fn make_source_instance(&self)->BikeIntegrity{
        //Unsigned descriptor byte expands before signed short storage. Even
        //zero produces−4 current integrity, as42CAB0 does, without clamping.
        let maximum=i16::from(self.descriptor_stat)*8;
        BikeIntegrity{current:maximum.wrapping_sub(4),maximum,defense:self.defense,accumulated_hit:0,last_damage_from:Some(0)}
    }
}


fn required_checkpoint_option<'de,D:serde::Deserializer<'de>,T:serde::Deserialize<'de>>(d:D)->Result<Option<T>,D::Error>{<Option<T> as serde::Deserialize>::deserialize(d)}



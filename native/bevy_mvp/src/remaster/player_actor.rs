//! One semantic player allocation shared by Solo entry and local co-op.
//! Raw source45/next−1 is an entry receipt, not another animation clock.
use super::*;
use crate::player_configuration::{PlayerConfiguration,PlayerEntryHealth};
use crate::player_content::paired_attempt::{PreparedPairActor,PreparedPairedAttempt,PairedAttemptParts};

#[derive(Bundle)]
pub(crate) struct PlayerActorBundle {
    player:Player,
    slot:ActorSlot,
    contact:crate::vulkan_runtime::PlayerContactCounter,
    electrical:crate::vulkan_runtime::ElectricalContactState,
    heading:PlayerHeading,
    character:CharacterId,
    equipment:PlayerEquipment,
    fighter:Fighter,
    body:Body,
    stride:PlayerStride,
    elevation:crate::actor_elevation::ActorElevation,
    contact_grace:crate::player_contact_grace::PlayerContactGrace,
}
impl PlayerActorBundle {
    pub(crate) fn equipment_mut(&mut self) -> &mut PlayerEquipment { &mut self.equipment }
    ///Equipment/reward allocation is already complete. Keep its original RNG
    ///order outside this constructor, including developer equipment overrides.
    ///Actor+50 is an explicit carried source word; fresh entries supply0.
    pub(crate) fn solo(config:PlayerConfiguration,health:PlayerEntryHealth,bonus_tokens:i16,contact_grace:u16,
        position:Vec2,heading:u16,equipment:PlayerEquipment)->Self {
        Self::at_position(PlayerSlot::FIRST,config,config.entry_health(health),bonus_tokens,contact_grace,
            position,FixedPoint::from_world(position),0,heading,equipment)
    }
    ///Source-sized seed validation completes before an entity can be published.
    pub(crate) fn from_pair_seed(seed:PreparedPairActor,equipment:PlayerEquipment)->Result<Self,String>{
        let kind=seed.character.player_source_kind().ok_or("paired actor is not a selected player")?;
        let selected=fighting_force_pc_core::pc_player_character::PcPlayerCharacter::from_index(kind as usize)?;
        let config=PlayerConfiguration::from_selection(selected)?;
        if seed.stats!=config.stats()||i32::from(seed.maximum_health)!=config.maximum_health(){
            return Err("paired actor selected profile differs from source configuration".into())
        }
        if seed.initial_action!=0x45||seed.next_frame!= -1||seed.bonus_tokens!=0
            ||seed.yaw!=seed.heading_index.wrapping_mul(32)
            ||seed.death_age!=if seed.health>0{0}else{0x3e}{
            return Err("paired actor seed is not a43FE90/440A40 entry boundary".into())
        }
        Ok(Self::at_position(seed.owner,config,i32::from(seed.health),seed.bonus_tokens,seed.contact_grace,
            seed.position.world(),seed.position,seed.y_fixed,seed.heading_index as u16,equipment))
    }
    fn at_position(owner:PlayerSlot,config:PlayerConfiguration,health:i32,bonus_tokens:i16,contact_grace:u16,
        position:Vec2,source_position:FixedPoint,y_fixed:i32,heading:u16,equipment:PlayerEquipment)->Self {
        Self{player:Player,slot:ActorSlot(owner.index()as u8),
            contact:Default::default(),electrical:Default::default(),heading:PlayerHeading::new(heading),
            character:config.character(),equipment,contact_grace:crate::player_contact_grace::PlayerContactGrace::from_remaining(contact_grace),
            fighter:Fighter{health,maximum_health:config.maximum_health(),hit_total:0,bonus_tokens,
                last_damage_from:None,stats:config.stats(),facing:enemy_steering::facing(heading),stagger:0.,attack:None},
            body:Body{position,source_position,separation_radius:0x78 as f32/256.,velocity:Vec2::ZERO},
            //Preserve Solo's inactive locomotion field12 exactly. The semantic
            //idle cursor isSome0; decoding remains the existing pose/controller owner.
            stride:PlayerStride{frame:12,stand_frame:Some(0),running:false,moving:false,turn_frame:None,
                jump:None,special_speed:0,reaction:None,completed_attack:None,last_root:RootStep::ZERO,
                attack_history:PlayerAttackHistory::default()},
            elevation:crate::actor_elevation::ActorElevation::from_source_fixed(y_fixed)}
    }
}

///Detached CPU/content transaction. Entry publishes both rows together.
pub(crate) struct PreparedPairActorPublication {
    parts:PairedAttemptParts,
    bundles:[PlayerActorBundle;2],
}
impl PreparedPairActorPublication {
    pub(crate) fn into_stage_parts(self) -> (PairedAttemptParts, [PlayerActorBundle; 2]) {
        (self.parts, self.bundles)
    }
    pub(crate) fn prepare(attempt:PreparedPairedAttempt)->Result<Self,String>{
        let mut parts=attempt.into_parts()?;
        let placements=parts.layout.placements.as_slice();
        if placements.len()!=2{return Err("paired actor publication requires actual count2 placement".into())}
        for (index,seed)in parts.actors.iter().enumerate(){
            if seed.owner.index()!=index||seed.character.player_source_kind()!=Some(parts.identity.selected()[index].index()as i16)
                ||seed.position.x!=placements[index].x_fixed||seed.position.z!=placements[index].z_fixed
                ||seed.heading_index!=parts.layout.heading_index{
                return Err("paired actor seed/order differs from prepared source layout".into())
            }
        }
        for seed in &parts.actors {
            let life=parts.lives.get(seed.owner);
            if life.source_death_age()!=seed.death_age||life.actor_removed(){
                return Err("paired actor lifetime differs from admitted43FE90 seed".into())
            }
            if life.has_callback_admission(){
                return Err("paired actor entry life already has callback admission".into())
            }
        }
        let [first_equipment,second_equipment]=std::mem::take(&mut parts.equipment);
        let first=PlayerActorBundle::from_pair_seed(parts.actors[0],first_equipment)?;
        let second=PlayerActorBundle::from_pair_seed(parts.actors[1],second_equipment)?;
        Ok(Self{parts,bundles:[first,second]})
    }
    ///Validate the receiving domain before spawning either row. The caller
    ///receives all prepared content/pages/receipts and state for its own single
    ///publication boundary; this helper does not activate a session/schedule.
    pub(crate) fn publish(self,world:&mut World)->Result<(PairedAttemptParts,[Entity;2]),String>{
        if world.iter_entities().any(|e|e.contains::<Player>()
            ||e.get::<ActorSlot>().is_some_and(|slot|slot.0<2)){
            return Err("paired actor publication requires unoccupied player rows".into())
        }
        if world.get_resource::<StageBlueprint>().is_some_and(|stage|&stage.stage_id!=self.parts.identity.stage()){
            return Err("paired actor publication stage differs from prepared content".into())
        }
        let Self{parts,bundles:[first,second]}=self;
        let displayed=parts.actors.map(|actor|actor.displayed_health);
        let entities=[world.spawn(first).id(),world.spawn(second).id()];
        world.insert_resource(super::player_session::SessionPlayers::paired(entities));
        crate::presentation::paired_hud::initialize_entry(world,displayed);
        Ok((parts,entities))
    }
}



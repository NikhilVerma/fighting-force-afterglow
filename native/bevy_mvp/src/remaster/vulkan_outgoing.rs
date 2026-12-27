//! Synchronous outgoing typed NPC combat. Player state is borrowed from the
//! ordinary native game; this module owns no alternate actor simulation.
use bevy::prelude::Entity;
use crate::world_collision::FixedPoint;
use super::{
    ActorSlot, Body, Fighter, PlayerStride,
    player_grapple::PlayerGrapple,
    world_effects::WorldEffects,
    world_items::{PlayerEquipment, WorldItems},
};
use crate::{
    camera_heading::CameraPose,
    character_pose::SimulationPose,
    character_visual::CharacterAssets,
    content::CharacterId,
    damage::{DamageRules, FighterStats},
    enemy_combat::CombatDirector,
    game_audio::SoundCueQueue,
    hit_reaction::{HitReaction, ReactionClip},
    player_heading::PlayerHeading,
};
use fighting_force_pc_core::{
    pc_collision_math::{approximate_distance, enemy_angle_and_distance},
    pc_combat_audio,
};

pub(super) struct OutgoingBoss<'a> {
    pub slot: u8,
    pub stats: FighterStats,
    pub position: [i32; 3],
    pub pose: &'a SimulationPose,
    pub heading: u16,
    pub action: i32,
}
/// Identity and authoritative cached pose for the shared0042b060 rule.
/// Retains source actor kind at the asset/audio boundary, not in game tuning.
pub(super) struct OutgoingAttacker<'a> {
    pub slot:u8,pub stats:FighterStats,pub position:[i32;3],pub pose:&'a SimulationPose,
    pub heading:u16,pub action:i32,pub character:CharacterId,pub actor_type:i16,
}
///Combat fields after geometry was sampled; no clip/frame is required.
#[derive(Clone,Copy)]
pub(super) struct ContactAttacker {
 pub slot:u8,pub stats:FighterStats,pub position:[i32;3],pub heading:u16,
 pub action:i32,pub character:CharacterId,pub actor_type:i16,
}
impl From<OutgoingAttacker<'_>> for ContactAttacker{
 fn from(a:OutgoingAttacker<'_>)->Self{Self{slot:a.slot,stats:a.stats,position:a.position,heading:a.heading,action:a.action,character:a.character,actor_type:a.actor_type}}
}
impl<'a> From<OutgoingBoss<'a>> for OutgoingAttacker<'a>{
    fn from(boss:OutgoingBoss<'a>)->Self{Self{slot:boss.slot,stats:boss.stats,position:boss.position,
        pose:boss.pose,heading:boss.heading,action:boss.action,character:CharacterId::Vulkan,actor_type:50}}
}
fn check_attacker(actor_type:i16,character:CharacterId)->Result<(),String>{
    let admitted=fighting_force_pc_core::pc_actor_controller_wrappers::has_ordinary_clock(actor_type)
        ||matches!(actor_type,48|50);
    if admitted&&u16::try_from(actor_type).ok().and_then(CharacterId::from_pc_actor_type)==Some(character){Ok(())}
    else{Err("typed joint requires a matching common/mounted or dedicated actor identity".into())}
}
pub(super) struct OutgoingPlayer<'a> {
    pub completion:Option<&'a mut super::player_action_completion::PlayerActionCompletion>,
    pub electrical:Option<&'a mut crate::actor_contact_effect::ActorContactEffect>,
    pub contacts:&'a mut crate::actor_contact_history::ActorContactHistory,
    ///Required for source0B/28 rear HIT4 displacement. Other contacts do not
    ///borrow/move the body; the Jet host supplies the authoritative owner.
    pub body:Option<&'a mut Body>,
    pub slot: u8,
    pub present: bool,
    pub actor_type: i16,
    pub position: [i32; 3],
    /// Exact initialized player-kind radius table entry, in source units.
    pub radius: i16,
    pub action: i32,
    pub fighter: &'a mut Fighter,
    pub stride: &'a mut PlayerStride,
    pub heading: &'a mut PlayerHeading,
    pub equipment: &'a mut PlayerEquipment,
    /// Already sampled pre-controller right3 and left2 hand points.
    pub cached_hands: [[i32; 3]; 2],
    /// Persistent source actor+62; cleared on a successful contact.
    pub contact_counter: &'a mut i16,
}
impl OutgoingPlayer<'_>{
    pub(super) fn selection_accepted(&self,art:&CharacterAssets)->Result<bool,String>{
        let kind=u16::try_from(self.actor_type).map_err(|_|"player source type is negative")?;
        let character=CharacterId::from_pc_actor_type(kind).filter(|id|id.player_source_kind()==Some(self.actor_type))
            .ok_or("outgoing player has no supported source character bank")?;
        if self.completion.as_deref().is_some_and(|completion|super::player_action_completion::requested(completion,self.action)){return Ok(true)}
        player_selection_accepted_for(self.action,self.stride,art,character)
    }
}
///437A60's119 protection uses the actual next decode clock, never a
///guessed finished flag when an unusual player owner is absent.
pub(crate) fn player_selection_accepted(action:i32,stride:&PlayerStride,art:&CharacterAssets)->Result<bool,String>{
    player_selection_accepted_for(action,stride,art,CharacterId::Hawk)
}
pub(crate) fn player_selection_accepted_for(action:i32,stride:&PlayerStride,art:&CharacterAssets,character:CharacterId)->Result<bool,String>{
    if character.player_source_kind().is_none(){return Err("protected player selection has no supported source identity".into())}
    if action!=0x119{return Ok(true)}
    let reaction=stride.reaction.filter(|reaction|reaction.clip.source_slot()==0x119)
        .ok_or("player119 lacks its authoritative next-frame owner")?;
    let clip=art.bound_action_clip(character,0x119).ok_or("player119 has no verified source animation binding")?;
    let next=if reaction.frame>=clip.frames.len(){-1}else{i32::try_from(reaction.frame).map_err(|_|"player119 clock exceeds source integer")?};
    Ok(crate::actor_contact_history::ActorContactHistory::selection_accepted(action,next))
}
pub(super) struct OutgoingServices<'a> {
    pub grapple:Option<&'a mut PlayerGrapple>,
    pub frame_geometry:Option<&'a super::cached_actor_geometry::ActorFrameGeometry>,
    pub art: &'a CharacterAssets,
    pub exe: &'a [u8],
    pub rules: &'a DamageRules,
    pub camera: CameraPose,
    pub items: &'a mut WorldItems,
    pub effects: &'a mut WorldEffects,
    pub combat: &'a mut CombatDirector,
    pub sounds: &'a mut SoundCueQueue,
    pub god_mode: bool,
}
impl OutgoingServices<'_> {
    /// Skip the whole secondary contact, including reaction, drops and RNG.
    /// Player-owned shots still follow their original friendly-fire rules.
    pub(super) fn blocks_player_hit(&self, owner: u8, slot: u8, tick: u64) -> bool {
        self.god_mode
            || ((2..=7).contains(&owner) && self.combat.player_hit_grace_active(slot, tick))
    }

    pub(super) fn commit_player_damage(
        &mut self,
        owner: u8,
        victim: &mut OutgoingPlayer<'_>,
        damage: crate::damage::DamageOutcome,
        tick: u64,
    ) {
        let before = victim.fighter.health;
        victim.fighter.health = i32::from(damage.health);
        victim.fighter.hit_total = damage.hit_total;
        if (2..=7).contains(&owner) {
            self.combat.record_player_hit(victim.slot, tick, before, victim.fighter.health);
        }
    }
}
/// Source0042b060 reads raw action exclusions, not normalized locomotion.
pub(super) fn contact_allowed(action: i32) -> bool {
    !matches!(action,0x93|0x9a|0x95|0x96|0x29|0x84|0xb1..=0xb3|0xb4..=0xbd|
        0x82|0x83|0x4d|0xa7|0xa9|0x21|0x94|0xac)
}
fn sound(sounds: &mut SoundCueQueue, request: pc_combat_audio::CombatSoundRequest) {
    sounds.push(
        request.id as i32,
        request.volume as i32,
        request.pitch as i32,
    );
}
///004336e0 is invoked only after the controller observes a successful joint.
/// In particular type50 uses the ordinary22..24 sample and consumes one word.
pub(super) fn hit_feedback(
    actor_type: i16,
    combat: &mut CombatDirector,
    sounds: &mut SoundCueQueue,
) {
    let request = pc_combat_audio::actor_contact_voice(actor_type, || combat.shared_random_word());
    sound(sounds, request);
}
/// Resolve at most one player in ascending source slot order. All damage,
/// drops, particles and selected reaction are visible before this returns.
/// `joint` is the original1..9 selector, evaluated on the pre-controller pose.
pub(super) fn joint_hit(
    boss: OutgoingBoss<'_>,
    joint: u8,
    players: &mut [OutgoingPlayer<'_>],
    services: OutgoingServices<'_>,
    tick: u64,
) -> Result<Option<u8>, String> {
    joint_hit_typed(boss.into(),joint,players,services,tick)
}
pub(super) fn joint_hit_typed(
    boss:OutgoingAttacker<'_>,joint:u8,players:&mut[OutgoingPlayer<'_>],
    services:OutgoingServices<'_>,tick:u64,
)->Result<Option<u8>,String>{
    //Legacy dedicated compatibility API has no mutable attacker feedback.
    //New common controllers must use the mandatory actual-owner variant.
    if (fighting_force_pc_core::pc_ordinary_actor_family::family(boss.actor_type)==Some(fighting_force_pc_core::pc_ordinary_actor_family::OrdinaryActorFamily::Common)||matches!(boss.actor_type,12|14)){return Err("common joint contact requires canonical attacker feedback".into())}
    joint_hit_typed_observed(boss,joint,players,services,tick,|_|{})
}
///Common controllers lend the actual disjoint feedback component.43C380
///publishes +74 before victim HP/reaction writes; +76 is preserved.
pub(super) fn joint_hit_typed_with_feedback(boss:OutgoingAttacker<'_>,joint:u8,players:&mut[OutgoingPlayer<'_>],
    services:OutgoingServices<'_>,tick:u64,feedback:&mut super::npc_hit_feedback::NpcHitFeedback,
)->Result<Option<u8>,String>{
    joint_hit_typed_observed(boss,joint,players,services,tick,|victim|feedback.record_damage(super::ActorSlot(victim)))
}
fn joint_hit_typed_observed(boss:OutgoingAttacker<'_>,joint:u8,players:&mut[OutgoingPlayer<'_>],
    services:OutgoingServices<'_>,tick:u64,on_damage:impl FnMut(u8),
)->Result<Option<u8>,String>{
    check_attacker(boss.actor_type,boss.character)?;
    if !(1..=9).contains(&joint) {
        return Err("dedicated joint selector outside1..9".into());
    }
    if boss.slot < 2 || boss.slot > 7 {
        return Err("outgoing dedicated actor source slot outside NPC pool".into());
    }
    for (index, player) in players.iter().enumerate() {
        if index >= 2 || usize::from(player.slot) != index {
            return Err("outgoing players must retain source slot order".into());
        }
        i16::try_from(player.fighter.health)
            .map_err(|_| "outgoing victim health outside source short")?;
    }
    let point = if let Some(cache)=services.frame_geometry{cache.bound_view(super::ActorSlot(boss.slot))?.joint(services.art,joint,services.camera)?}else{services.art.simulation_joint_point_fixed(
        boss.character,boss.pose,joint,boss.position,boss.heading,services.camera)?};
    joint_hit_at_typed_observed(boss.into(),point,players,services,tick,Some(joint),on_damage)
}
/// Separate sampled-point boundary permits executable comparisons without
/// replacing the native pose pipeline or allocating a temporary actor record.
pub(super) fn joint_hit_at(
    boss: OutgoingBoss<'_>,
    point: [i32; 3],
    players: &mut [OutgoingPlayer<'_>],
    services: OutgoingServices<'_>,
    tick: u64,
) -> Result<Option<u8>, String> {
    joint_hit_at_typed(boss.into(),point,players,services,tick)
}
pub(super) fn joint_hit_at_typed(
    boss:OutgoingAttacker<'_>,point:[i32;3],players:&mut[OutgoingPlayer<'_>],
    services:OutgoingServices<'_>,tick:u64,
)->Result<Option<u8>,String>{
    if (fighting_force_pc_core::pc_ordinary_actor_family::family(boss.actor_type)==Some(fighting_force_pc_core::pc_ordinary_actor_family::OrdinaryActorFamily::Common)||matches!(boss.actor_type,12|14)){return Err("common sampled joint requires canonical attacker feedback".into())}
    joint_hit_at_typed_observed(boss.into(),point,players,services,tick,None,|_|{})
}
pub(super) fn joint_hit_at_typed_with_feedback(boss:OutgoingAttacker<'_>,point:[i32;3],players:&mut[OutgoingPlayer<'_>],
    services:OutgoingServices<'_>,tick:u64,feedback:&mut super::npc_hit_feedback::NpcHitFeedback,joint:u8,
)->Result<Option<u8>,String>{
    joint_hit_at_typed_observed(boss.into(),point,players,services,tick,Some(joint),|victim|feedback.record_damage(super::ActorSlot(victim)))
}
pub(super) fn joint_hit_sampled_with_feedback(boss:ContactAttacker,point:[i32;3],players:&mut[OutgoingPlayer<'_>],
 services:OutgoingServices<'_>,tick:u64,feedback:&mut super::npc_hit_feedback::NpcHitFeedback,joint:u8,
)->Result<Option<u8>,String>{
 joint_hit_at_typed_observed(boss,point,players,services,tick,Some(joint),|victim|feedback.record_damage(super::ActorSlot(victim)))
}
fn joint_hit_at_typed_observed(boss:ContactAttacker,point:[i32;3],players:&mut[OutgoingPlayer<'_>],
    mut services:OutgoingServices<'_>,tick:u64,joint:Option<u8>,mut on_damage:impl FnMut(u8),
)->Result<Option<u8>,String>{
    check_attacker(boss.actor_type,boss.character)?;
    if players.iter().any(|p|p.present)&&services.grapple.is_none(){return Err("player contact lacks shared relation owner".into())}
    if joint.is_some_and(|j|!(1..=9).contains(&j)){return Err("sampled joint selector outside1..9".into())}
    if !(2..=7).contains(&boss.slot){return Err("sampled joint actor outside NPC slots".into())}
    for(index,player)in players.iter().enumerate(){
        if index>=2||usize::from(player.slot)!=index{return Err("sampled joint players must retain source-slot order".into())}
        i16::try_from(player.fighter.health).map_err(|_|"sampled victim health outside source short")?;
    }

    for victim in players {
        if !victim.present || !contact_allowed(victim.action) {
            continue;
        }
        if approximate_distance(
            victim.position[0] >> 16,
            victim.position[2] >> 16,
            point[0] >> 16,
            point[2] >> 16,
        ) > i32::from(victim.radius)
        {
            continue;
        }
        if services.blocks_player_hit(boss.slot, victim.slot, tick) {
            continue;
        }
        let cryo=joint.is_some_and(|joint|fighting_force_pc_core::pc_actor_contact_status::cryo_joint_applies(boss.actor_type,joint));
        if cryo&&victim.electrical.is_none(){return Err("Cryo contact requires actual player contact-effect owner".into())}
        let bearing = enemy_angle_and_distance(
            services.exe,
            victim.position[0] >> 16,
            victim.position[2] >> 16,
            boss.position[0] >> 16,
            boss.position[2] >> 16,
        )?
        .angle_u16;
        let relative = ((i32::from(victim.heading.index) - 0x200) * 0x20)
            .wrapping_sub(i32::from(bearing)) as i16;
        //Paired Jet callbacks434DC0/434FB0 can select0B/28 even though
        //these raw actions do not appear as direct MVS choices.
        let rear_special=relative<0&&matches!(boss.action,0xb|0x28);
        if rear_special {
            let slot=u16::try_from(boss.action).map_err(|_|"outgoing action outside metadata")?;
            let predicted=services.rules.enemy_strength(i32::from(services.art.action_metadata(slot)?>>8),
                boss.slot,victim.slot,boss.stats,victim.fighter.stats,victim.fighter.health,victim.fighter.hit_total)?;
            if predicted.health>0&&predicted.hit_total<0x31&&victim.body.is_none(){
                return Err("rear HIT4 contact requires authoritative player Body".into());
            }
        }
        let origin = [victim.position[0], point[1], victim.position[2]];
        services
            .items
            .spawn_impact_flash(0x361, origin, services.camera.yaw)?;
        let [right, left] = victim.cached_hands;
        victim
            .equipment
            .release_special_hands(services.items, right, left)?;
        sound(
            services.sounds,
            pc_combat_audio::actor_impact_sound(victim.actor_type, || {
                services.combat.shared_random_word()
            }),
        );
        services.effects.enemy_joint_particles(
            origin,
            (victim.heading.index ^ 0x400) as i16,
            services.combat,
        )?;
        *victim.contact_counter = 0;
        let slot = u16::try_from(boss.action)
            .map_err(|_| "outgoing damage action outside source metadata")?;
        let strength = i32::from(services.art.action_metadata(slot)? >> 8);
        let damage = services.rules.enemy_strength(
            strength,
            boss.slot,
            victim.slot,
            boss.stats,
            victim.fighter.stats,
            victim.fighter.health,
            victim.fighter.hit_total,
        )?;
        //Pure damage calculation has completed; commit the actual attacker
        //owner before publishing victim writes or invoking reaction effects.
        if strength>0{on_damage(victim.slot);}
        services.commit_player_damage(boss.slot, victim, damage, tick);
        victim.fighter.last_damage_from = Some(boss.slot);
        if cryo{
            let effect=victim.electrical.as_deref_mut().expect("validated contact-effect owner");
            fighting_force_pc_core::pc_actor_contact_status::cryo_joint_contact(boss.actor_type,joint.unwrap(),
                &mut victim.fighter.hit_total,&mut effect.flags,&mut effect.until_tick,
                i32::try_from(tick).map_err(|_|"Cryo source clock outside signed integer")?,
                |id,volume,pitch|services.sounds.push(id,volume,pitch));
        }
        let reaction = if damage.health < 1 {
            sound(
                services.sounds,
                services.combat.actor_death_sound(victim.actor_type),
            );
            victim.fighter.health = 0;
            victim
                .equipment
                .release_hands(services.items, right, left)?;
            if relative < 0 {
                ReactionClip::FallRear
            } else {
                ReactionClip::FallFront
            }
        } else if victim.fighter.hit_total < 0x31 && rear_special {
            ReactionClip::HitFour
        } else if victim.fighter.hit_total < 0x31 {
            let word = services.combat.shared_random_word();
            match (relative < 0, word & 1) {
                (true, 0) => ReactionClip::RearA,
                (true, _) => ReactionClip::RearB,
                (false, 0) => ReactionClip::FrontA,
                (false, _) => ReactionClip::FrontB,
            }
        } else {
            //42B27B reloads the attacker slot into EBP;42B350 passes it
            //to409180. Unmatched rider44..46 consumes no voice/RNG word.
            if let Some(voice)=fighting_force_pc_core::pc_combat_audio::actor_strong_hit_voice(boss.actor_type,||services.combat.shared_random_word()) {
                services.sounds.push(voice.id as i32,voice.volume as i32,voice.pitch as i32);
            }
            victim.fighter.hit_total = 0;
            victim
                .equipment
                .release_hands(services.items, right, left)?;
            if relative < 0 {
                ReactionClip::FallRear
            } else {
                ReactionClip::FallFront
            }
        };
        if victim.selection_accepted(services.art)? {
        if let Some(completion)=victim.completion.as_deref_mut(){super::player_action_completion::selection_accepted(completion);}
        victim.fighter.attack = None;
        victim.stride.moving = false;
        victim.stride.turn_frame = None;
        victim.contacts.clear();
        victim.equipment.interrupt_pickup_and_use();
        victim.stride.reaction = Some(HitReaction {
            clip: reaction,
            owner_slot: Some(boss.slot),
            frame: 1,
            entered_tick: tick,
        });
        victim.action = reaction.source_slot();
        }
        if reaction==ReactionClip::HitFour {
            //437A60 selection above precedes the displacement and pair unlink.
            //Source uses signed16 trig values times40/70, with wrapping32 adds.
            let scale=if boss.action==0xb{0x40}else{0x70};
            let dx=fighting_force_pc_core::pc_collision_math::sin(services.exe,usize::from(victim.heading.index))?
                .wrapping_mul(-scale);
            let dz=fighting_force_pc_core::pc_collision_math::cos(services.exe,usize::from(victim.heading.index))?
                .wrapping_mul(scale);
            let body=victim.body.as_deref_mut().ok_or("HIT4 body lost after prevalidation")?;
            body.source_position.x=body.source_position.x.wrapping_add(dx);
            body.source_position.z=body.source_position.z.wrapping_add(dz);
            body.position=body.source_position.world();
            victim.position[0]=body.source_position.x;victim.position[2]=body.source_position.z;
        }
        services.grapple.as_deref_mut().ok_or("player contact lacks shared relation owner")?.damage_holder_link(ActorSlot(victim.slot));
        return Ok(Some(victim.slot));
    }
    Ok(None)
}





/// Disjoint NPC views are gathered once by the ordered actor system. The
/// current shooter is split out; every other live source slot stays available
/// to the independent ray-selection and impact-selection scans.
/// Borrowed controller state; the variant identifies the real animation bank
/// and counter/lifecycle owner. Reborrows never copy or emulate an actor.
pub(super) enum DedicatedNpcState<'a> {
    Scripted{playback:&'a mut super::scripted_movement_owner::ScriptedActorPlayback},
    Vulkan { playback:&'a mut crate::source_action_playback::SourceActionPlayback,
        runtime:&'a mut crate::vulkan_runtime::VulkanRuntime },
    Jet { playback:&'a mut crate::source_action_playback::SourceActionPlayback,
        counters:&'a mut crate::jet_ground_movement::JetActionState,
        runtime:&'a mut super::jet_native_controller::JetRuntime },
}
impl DedicatedNpcState<'_> {
    pub(super) fn playback(&self)->&crate::source_action_playback::SourceActionPlayback {
        match self { Self::Vulkan{playback,..}|Self::Jet{playback,..}=>playback,Self::Scripted{playback}=>playback.source_playback() }
    }
    pub(super) fn reborrow(&mut self)->DedicatedNpcState<'_> {
        match self {
            Self::Scripted{playback}=>DedicatedNpcState::Scripted{playback},
            Self::Vulkan{playback,runtime}=>DedicatedNpcState::Vulkan{playback,runtime},
            Self::Jet{playback,counters,runtime}=>DedicatedNpcState::Jet{playback,counters,runtime},
        }
    }
    pub(super) fn vulkan(&self)->Option<(&crate::source_action_playback::SourceActionPlayback,&crate::vulkan_runtime::VulkanRuntime)> {
        match self {Self::Vulkan{playback,runtime}=>Some((playback,runtime)),Self::Jet{..}|Self::Scripted{..}=>None}
    }
    pub(super) fn vulkan_mut(&mut self)->Option<(&mut crate::source_action_playback::SourceActionPlayback,&mut crate::vulkan_runtime::VulkanRuntime)> {
        match self {Self::Vulkan{playback,runtime}=>Some((playback,runtime)),Self::Jet{..}|Self::Scripted{..}=>None}
    }
}
pub(super) struct OutgoingNpc<'a> {
    pub elevation:&'a mut crate::actor_elevation::ActorElevation,
    pub contacts:&'a mut crate::actor_contact_history::ActorContactHistory,
    pub entity: bevy::prelude::Entity,
    pub slot: super::ActorSlot,
    pub body: &'a super::Body,
    pub fighter: &'a mut Fighter,
    pub brain: &'a mut super::EnemyBrain,
    pub character: CharacterId,
    pub equipment: &'a mut super::world_items::EnemyEquipment,
    pub pose: Option<&'a SimulationPose>,
    pub reaction: Option<&'a mut crate::enemy_reaction::EnemyReaction>,
    pub startup: Option<&'a super::EnemyStartupAction>,
    pub pending_reaction: Option<&'a mut super::npc_action_state::PendingNpcReaction>,
    pub dedicated: Option<DedicatedNpcState<'a>>,
    pub death: Option<&'a mut crate::enemy_life::EnemyDeath>,
    pub hit_feedback: Option<&'a mut super::npc_hit_feedback::NpcHitFeedback>,
    /// A newly created generic death component, owned until the ECS barrier.
    /// Existing components are always borrowed through death above.
    pub pending_death: Option<&'a mut Option<crate::enemy_life::EnemyDeath>>,
    pub mounted: Option<&'a super::MountedRider>,
}
/// Dedicated reaction selection mutates the borrowed actor immediately;
/// ordinary victims retain the shared normal EnemyReaction component path.
pub(super) struct DirectNpcCallbacks<'a, 'w, 's> {
    pub(super) frame_geometry:Option<&'a super::cached_actor_geometry::ActorFrameGeometry>,
    pub(super) elevation:&'a mut crate::actor_elevation::ActorElevation,
    pub(super) scripted:Option<&'a mut super::scripted_movement_owner::ScriptedActorPlayback>,
    pub(super) pending_structural:Option<&'a mut super::npc_action_state::PendingNpcReaction>,
    pub contacts:&'a mut crate::actor_contact_history::ActorContactHistory,
    pub(super) commands: &'a mut bevy::prelude::Commands<'w, 's>,
    pub(super) generic: Option<super::npc_action_state::GenericNpcAction<'a>>,
    pub(super) generic_character: CharacterId,
    pub(super) grab: &'a mut super::enemy_grab::EnemyGrab,
    pub(super) dedicated: Option<(
        &'a mut crate::source_action_playback::SourceActionPlayback,
        &'a mut crate::vulkan_runtime::VulkanRuntime,
    )>,
    pub(super) jet: Option<(
        &'a mut crate::source_action_playback::SourceActionPlayback,
        &'a mut crate::jet_ground_movement::JetActionState,
    )>,
    pub(super) mounted: Option<&'a super::MountedRider>,
    pub(super) bike: Option<&'a mut super::BikeActor>,
}
impl super::enemy_fire::projectile_npc_hit::NpcProjectileCallbacks
    for DirectNpcCallbacks<'_, '_, '_>
{
    fn is_dedicated(&self, _: bevy::prelude::Entity) -> bool {
        self.scripted.is_some() || self.dedicated.is_some() || self.jet.is_some()
    }
    fn retained_hands(&self,victim:Entity,slot:ActorSlot,art:&CharacterAssets,position:FixedPoint,heading:u16,camera:crate::camera_heading::CameraPose)->Result<Option<[[i32;3];2]>,String>{
        if let Some(cache)=self.frame_geometry{let view=cache.view(victim,slot);return Ok(Some([view.joint(art,3,camera)?,view.joint(art,2,camera)?]))}
        let Some(scripted)=self.scripted.as_deref()else{return Ok(None)};
        let cache=super::cached_actor_geometry::CachedActorGeometry::sample(art,scripted,[position.x,self.elevation.source_fixed(),position.z],heading,camera)?;
        Ok(Some([cache.joint(art,3,camera)?,cache.joint(art,2,camera)?]))
    }
    fn animation_slot(
        &self,
        _: bevy::prelude::Entity,
        brain: &super::EnemyBrain,
        reaction: Option<&crate::enemy_reaction::EnemyReaction>,
    ) -> i32 {
        if let Some(playback)=&self.scripted{return playback.action()}
        if let Some((playback,_))=&self.jet {return playback.action()}
        self.dedicated.as_ref().map_or_else(
            || self.generic.as_ref().map_or_else(
                ||super::held_item_actions::projectile_animation_slot(brain,reaction),
                |generic|generic.action_slot(brain)),
            |(p, _)| p.action(),
        )
    }
    fn finalize(
        &mut self,
        hit: super::enemy_fire::projectile_npc_hit::NpcProjectileHit,
        mut reaction: Option<crate::enemy_reaction::EnemyReactionClip>,
        art: &CharacterAssets,
    ) -> Result<(), String> {
        use crate::enemy_reaction::{EnemyReaction, EnemyReactionClip};
        if self.mounted.is_some()&&self.scripted.is_none(){return Err("mounted direct victim lacks its single scripted playback owner".into())}
        if let Some(reaction)=reaction{self.select_reaction(hit,reaction,art)?;}
        let already_cleared=self.generic.as_ref().map(|g|g.pending.mounted_cleared)
            .or_else(||self.pending_structural.as_ref().map(|p|p.mounted_cleared)).unwrap_or(false);
        if self.mounted.is_some()&&!already_cleared{
            self.bike.as_mut().ok_or("mounted outgoing victim has no mutable bike owner")?.motion.unlink();
            if let Some(generic)=self.generic.as_mut(){generic.pending.mounted_cleared=true;generic.pending.flush(self.commands,hit.victim);}
            else if let Some(pending)=self.pending_structural.as_mut(){pending.mounted_cleared=true;pending.flush(self.commands,hit.victim);}
            else{return Err("owned mounted victim lacks its structural pending cell".into())}
            //43A6A0 follows the normal hit selection and retains actual+2C.
            self.commands.entity(hit.victim).remove::<super::MountedRider>();
            reaction=Some(EnemyReactionClip::MountedHit);
            self.select_reaction(hit,EnemyReactionClip::MountedHit,art)?;
        }
        //Strong-shot selection and43A6A0 do not clear78/7A. The actual
        //434990/434870/death callback owns that later directed pair release.
        Ok(())
    }
}

impl DirectNpcCallbacks<'_, '_, '_>{
    fn select_reaction(&mut self,hit:super::enemy_fire::projectile_npc_hit::NpcProjectileHit,
        reaction:crate::enemy_reaction::EnemyReactionClip,art:&CharacterAssets)->Result<bool,String>{
        let state=crate::enemy_reaction::EnemyReaction::new(reaction,hit.owner,hit.tick,
            art.bound_action_clip(self.generic_character,reaction.source_slot() as u16).is_some());
        let accepted=if let Some(playback)=self.scripted.as_deref_mut(){
            super::npc_action_selection::select_reaction(super::npc_action_selection::NpcActionOwner::Scripted(playback),art,self.generic_character,state,self.contacts)?
        }else if let Some((playback,runtime))=self.dedicated.as_mut(){
            super::npc_action_selection::select_reaction(super::npc_action_selection::NpcActionOwner::Vulkan{playback,counters:runtime},art,self.generic_character,state,self.contacts)?
        }else if let Some((playback,counters))=self.jet.as_mut(){
            super::npc_action_selection::select_reaction(super::npc_action_selection::NpcActionOwner::Jet{playback,counters},art,self.generic_character,state,self.contacts)?
        }else{
            let generic=self.generic.as_mut().ok_or("ordinary projectile victim lacks its live action owner")?;
            let selected=generic.select(state,art,self.generic_character,self.contacts);
            generic.pending.flush(self.commands,hit.victim);return selected
        };
        if accepted{self.commands.entity(hit.victim).remove::<(super::EnemyStartupAction,crate::enemy_reaction::EnemyReaction)>();}
        Ok(accepted)
    }
}

/// Shared0040f7f0 player continuation, used immediately inside direct rays.
/// The selector has already chosen the independent impact victim.
fn projectile_player(
    owner: u8,
    owner_stats: FighterStats,
    projectile: &fighting_force_pc_core::pc_item_projectile::Projectile,
    point: [i32; 3],
    victim: &mut OutgoingPlayer<'_>,
    services: &mut OutgoingServices<'_>,
    tick: u64,
) -> Result<(), String> {
    projectile_player_with_accounting(owner,owner_stats,projectile,point,victim,services,tick,|_,_|Ok(()))
}
/// Shared player continuation with the original synchronous owner-accounting boundary.
pub(super) fn projectile_player_with_accounting(
    owner:u8,owner_stats:FighterStats,
    projectile:&fighting_force_pc_core::pc_item_projectile::Projectile,point:[i32;3],
    victim:&mut OutgoingPlayer<'_>,services:&mut OutgoingServices<'_>,tick:u64,
    mut accounting:impl FnMut(&mut OutgoingPlayer<'_>,&mut OutgoingServices<'_>)->Result<(),String>,
)->Result<(),String>{
    if !victim.present || services.blocks_player_hit(owner, victim.slot, tick) {
        return Ok(());
    }
    if services.grapple.is_none(){return Err("player projectile lacks shared relation owner".into())}
    let [right, left] = victim.cached_hands;
    victim
        .equipment
        .release_special_hands(services.items, right, left)?;
    if let Some(strength) =
        super::enemy_fire::projectile_damage(services.exe, projectile.model, owner, victim.slot)?
    {
        let result = services.rules.enemy_strength(
            strength,
            owner,
            victim.slot,
            owner_stats,
            victim.fighter.stats,
            victim.fighter.health,
            victim.fighter.hit_total,
        )?;
        services.commit_player_damage(owner, victim, result, tick);
        victim.fighter.last_damage_from = Some(owner);
        services.grapple.as_deref_mut().ok_or("player projectile lacks shared relation owner")?.damage_holder_link(ActorSlot(victim.slot));
    }
    accounting(victim,services)?;
    let firearm = (499..=505).contains(&projectile.model) || projectile.model == 0x203;
    if firearm && victim.action == 0xfb {
        return Ok(());
    }
    let reaction = if !firearm {
        let angle = fighting_force_pc_core::pc_collision_math::angle_and_distance(
            services.exe,
            point[0] >> 16,
            point[2] >> 16,
            victim.position[0] >> 16,
            victim.position[2] >> 16,
        )?;
        victim.heading.index = angle.angle_index as u16 ^ 0x400;
        victim
            .equipment
            .release_hands(services.items, right, left)?;
        ReactionClip::FallRear
    } else {
        victim.heading.index = ((projectile.heading ^ 0x801f) >> 5) & 0x7ff;
        services
            .items
            .spawn_impact_flash(0x361, point, services.camera.yaw)?;
        let (_, request) = services.effects.pistol_actor_hit(
            victim.actor_type,
            point,
            projectile.heading,
            services.combat,
        )?;
        sound(services.sounds, request);
        victim.fighter.hit_total = if projectile.model == 0x1f8 {
            0x7f
        } else {
            victim.fighter.hit_total.wrapping_add(0x20)
        };
        if victim.fighter.health <= 0 || victim.fighter.hit_total >= 0x31 {
            victim
                .equipment
                .release_hands(services.items, right, left)?;
            ReactionClip::ShotDead
        } else if services.combat.shared_random_word() & 1 == 0 {
            ReactionClip::ShotOne
        } else {
            ReactionClip::ShotTwo
        }
    };
    if victim.selection_accepted(services.art)? {
        if let Some(completion)=victim.completion.as_deref_mut(){super::player_action_completion::selection_accepted(completion);}
    victim.fighter.attack = None;
    victim.stride.moving = false;
    victim.stride.turn_frame = None;
    victim.equipment.interrupt_pickup_and_use();
    victim.contacts.clear();
    victim.stride.reaction = Some(HitReaction {
        clip: reaction,
        owner_slot: Some(owner),
        frame: 1,
        entered_tick: tick,
    });
    victim.action = reaction.source_slot();
    }
    Ok(())
}

/// Map mutations are completed inside the ray callback. The concrete adapter
/// may borrow the normal prop query/run without owning duplicate resources.
pub(super) trait OutgoingMap {
    fn shake(&mut self, duration: i32);
    fn impact(
        &mut self,
        record: i32,
        projectile: &fighting_force_pc_core::pc_item_projectile::Projectile,
        point: [i32; 3],
        services: &mut OutgoingServices<'_>,
    ) -> Result<(), String>;
}
pub(super) struct NativeMap<'a, 'w, 's> {
    pub collision: &'a mut crate::world_collision::WorldCollision,
    pub stage: &'a crate::content::StageBlueprint,
    pub run: &'a mut crate::stage_flow::StageRun,
    pub props: &'a mut bevy::prelude::Query<'w, 's, &'static mut super::Prop>,
    pub sequence_objects: Option<&'a mut crate::scripted_object_runtime::SequenceObjects>,
}
impl OutgoingMap for NativeMap<'_, '_, '_> {
    fn shake(&mut self, duration: i32) {
        self.run.prop_shake = duration;
    }
    fn impact(
        &mut self,
        record: i32,
        p: &fighting_force_pc_core::pc_item_projectile::Projectile,
        point: [i32; 3],
        s: &mut OutgoingServices<'_>,
    ) -> Result<(), String> {
        let outcome = super::projectile_map_contact::apply_projectile_map_hit(
            self.collision,
            self.stage,
            self.run,
            s.items,
            s.effects,
            s.combat,
            s.sounds,
            self.props,
            record,
            p.model,
            point,
            s.camera.yaw,
            self.sequence_objects.as_deref_mut(),
        )?;
        if let super::projectile_map_contact::ProjectileMapOutcome::CallbackPending {
            code,
            mpd_offset,
        } = outcome
        {
            return Err(format!(
                "synchronous outgoing map callback{code} unresolved at{mpd_offset:x}"
            ));
        }
        Ok(())
    }
}

/// One borrowed world for direct499 fan and left-hand rays. Candidate arrays
/// preserve source root/height/link fields from the system's actor snapshot;
/// action, health and positions are refreshed after each synchronous impact.
pub(super) struct OutgoingWorld<'a, 'owner, 'actors, 'w, 's, M> {
    pub owner: OutgoingNpc<'owner>,
    pub npcs: &'a mut [OutgoingNpc<'actors>],
    pub players: &'a mut [OutgoingPlayer<'actors>],
    pub services: OutgoingServices<'a>,
    pub camera: &'a crate::camera_heading::CameraHeading,
    pub map_records: Vec<fighting_force_pc_core::pc_item_projectile_selectors::MapHitRecord>,
    pub ray_candidates:
        [fighting_force_pc_core::pc_item_projectile_selectors::ActorHitCandidate; 8],
    pub impact_candidates:
        [fighting_force_pc_core::pc_item_projectile_impacts::ActorImpactCandidate; 8],
    pub commands: &'a mut bevy::prelude::Commands<'w, 's>,
    pub enemy_grab: &'a mut super::enemy_grab::EnemyGrab,
    pub bikes: &'a mut bevy::prelude::Query<
        'w,
        's,
        &'static mut super::BikeActor,
        bevy::prelude::Without<super::Enemy>,
    >,
    pub map: M,
    pub tick: u64,
}
fn npc_action(npc: &OutgoingNpc<'_>) -> i32 {
    npc.dedicated.as_ref().map_or_else(
        || super::npc_action_state::action_slot(npc.brain,npc.reaction.as_deref(),npc.startup,npc.pending_reaction.as_deref()),
        |state| state.playback().action(),
    )
}
impl<M: OutgoingMap> OutgoingWorld<'_, '_, '_, '_, '_, M> {
    fn validate_roster(&self) -> Result<(), String> {
        let mut slots = [false; 8];
        for player in self.players.iter() {
            let slot = usize::from(player.slot);
            if slot >= 2 || slots[slot] {
                return Err("outgoing duplicate/invalid player source slot".into());
            }
            slots[slot] = true;
            i16::try_from(player.fighter.health)
                .map_err(|_| "outgoing player health outside source short")?;
        }
        fn npc(npc: &OutgoingNpc<'_>, slots: &mut [bool; 8]) -> Result<(), String> {
            let slot = usize::from(npc.slot.0);
            if !(2..8).contains(&slot) || slots[slot] {
                return Err("outgoing duplicate/invalid NPC source slot".into());
            }
            slots[slot] = true;
            if npc.dedicated.is_none()&&npc.pending_reaction.is_none(){return Err("ordinary outgoing NPC lacks pending reaction owner".into())}
            i16::try_from(npc.fighter.health)
                .map_err(|_| "outgoing NPC health outside source short")?;
            Ok(())
        }
        npc(&self.owner, &mut slots)?;
        for actor in self.npcs.iter() {
            npc(actor, &mut slots)?;
        }
        Ok(())
    }
    fn refresh_candidates(&mut self) {
        for p in self.players.iter() {
            let slot = usize::from(p.slot);
            self.ray_candidates[slot].animation_slot = p.action;
            //437800 has no type gate: retain raw HP even when impact presence is false.
            self.ray_candidates[slot].health=p.fighter.health as i16;
            self.ray_candidates[slot].x_fixed = p.position[0];
            self.ray_candidates[slot].z_fixed = p.position[2];
            self.impact_candidates[slot].action = p.action;
            self.impact_candidates[slot].health = p.fighter.health as i16;
            self.impact_candidates[slot].kind = if p.present { p.actor_type } else { -1 };
            self.impact_candidates[slot].x_fixed = p.position[0];
            self.impact_candidates[slot].z_fixed = p.position[2];
        }
        fn refresh_npc(
            npc: &OutgoingNpc<'_>,
            ray_candidates: &mut [fighting_force_pc_core::pc_item_projectile_selectors::ActorHitCandidate;
                     8],
            impact_candidates: &mut [fighting_force_pc_core::pc_item_projectile_impacts::ActorImpactCandidate;
                     8],
        ) {
            let slot = usize::from(npc.slot.0);
            let action = npc_action(npc);
            ray_candidates[slot].animation_slot = action;
            ray_candidates[slot].health = npc.fighter.health as i16;
            ray_candidates[slot].x_fixed = npc.body.source_position.x;
            ray_candidates[slot].z_fixed = npc.body.source_position.z;
            impact_candidates[slot].action = action;
            impact_candidates[slot].kind = npc.brain.source_type;
            impact_candidates[slot].health = npc.fighter.health as i16;
            impact_candidates[slot].x_fixed = npc.body.source_position.x;
            impact_candidates[slot].z_fixed = npc.body.source_position.z;
        }
        refresh_npc(
            &self.owner,
            &mut self.ray_candidates,
            &mut self.impact_candidates,
        );
        for npc in self.npcs.iter() {
            refresh_npc(npc, &mut self.ray_candidates, &mut self.impact_candidates);
        }
    }

    pub(super) fn fire_fan(
        &mut self,
        position: [i32; 3],
        heading: i16,
    ) -> Result<super::enemy_fire::VulkanFanTrace, String> {
        self.validate_roster()?;
        self.refresh_candidates();
        let exe = self.services.exe;
        let owner = i16::from(self.owner.slot.0);
        super::enemy_fire::trace_vulkan_fan(exe, position, heading, owner, self)
    }
    pub(super) fn trace_ray(
        &mut self,
        mut projectile: fighting_force_pc_core::pc_item_projectile::Projectile,
    ) -> Result<crate::vulkan_close_attack::RayResult, String> {
        self.validate_roster()?;
        self.refresh_candidates();
        let exe = self.services.exe;
        let hit =
            fighting_force_pc_core::pc_item_projectile::trace_ray(exe, &mut projectile, self)?;
        Ok(crate::vulkan_close_attack::RayResult { hit, projectile })
    }
}
fn npc_projectile<'a, 'w, 's>(
    npc: &mut OutgoingNpc<'_>,
    hit: super::enemy_fire::projectile_npc_hit::NpcProjectileHit,
    owner_attack: u8,
    services: &mut OutgoingServices<'_>,
    camera: &crate::camera_heading::CameraHeading,
    commands: &mut bevy::prelude::Commands<'w, 's>,
    grab: &mut super::enemy_grab::EnemyGrab,
    bikes: &mut bevy::prelude::Query<
        'w,
        's,
        &'static mut super::BikeActor,
        bevy::prelude::Without<super::Enemy>,
    >,
) -> Result<super::enemy_fire::projectile_npc_hit::NpcProjectileOutcome, String> {
    let mut bike = if let Some(mounted) = npc.mounted {
        Some(
            bikes
                .get_mut(mounted.bike)
                .map_err(|_| "outgoing mounted victim has no mutable bike owner")?,
        )
    } else {
        None
    };
    let (dedicated,jet,scripted)=match npc.dedicated.as_mut() {
        Some(DedicatedNpcState::Vulkan{playback,runtime})=>(Some((&mut **playback,&mut **runtime)),None,None),
        Some(DedicatedNpcState::Jet{playback,counters,..})=>(None,Some((&mut **playback,&mut **counters)),None),
        Some(DedicatedNpcState::Scripted{playback})=>(None,None,Some(&mut **playback)),
        None=>(None,None,None),
    };
    let has_owner=dedicated.is_some()||jet.is_some()||scripted.is_some();
    let mut pending=npc.pending_reaction.as_deref_mut();
    let generic=if !has_owner{Some(super::npc_action_state::GenericNpcAction{
        reaction:npc.reaction.as_deref_mut(),startup:npc.startup,
        pending:pending.take().ok_or("ordinary outgoing NPC lacks required pending reaction owner")?,
    })}else{None};
    let mut side = DirectNpcCallbacks {
        frame_geometry:services.frame_geometry,elevation:npc.elevation,scripted,pending_structural:pending,
        commands,generic,generic_character:npc.character,contacts:npc.contacts,
        grab,
        dedicated,
        jet,
        mounted: npc.mounted,
        bike: bike.as_deref_mut(),
    };
    let base = super::enemy_fire::projectile_damage(
        services.exe,
        hit.model,
        hit.owner_slot.0,
        hit.victim_slot.0,
    )?
    .unwrap_or(0);
    super::enemy_fire::projectile_npc_hit::apply_projectile_npc(
        hit,
        base,
        Some(owner_attack),
        npc.fighter,
        npc.body,
        npc.brain,
        npc.character,
        npc.equipment,
        None, //ordinary live reaction is exclusively borrowed by side.generic
        npc.pose,
        services.art,
        camera,
        services.items,
        services.effects,
        services.combat,
        services.sounds,
        &mut side,
        services.exe,
    services.rules.difficulty())
}
fn apply_npc_at<'w, 's>(
    npc: &mut OutgoingNpc<'_>,
    owner: bevy::prelude::Entity,
    owner_slot: super::ActorSlot,
    owner_attack: u8,
    p: &fighting_force_pc_core::pc_item_projectile::Projectile,
    position: [i32; 3],
    tick: u64,
    services: &mut OutgoingServices<'_>,
    camera: &crate::camera_heading::CameraHeading,
    commands: &mut bevy::prelude::Commands<'w, 's>,
    grab: &mut super::enemy_grab::EnemyGrab,
    bikes: &mut bevy::prelude::Query<
        'w,
        's,
        &'static mut super::BikeActor,
        bevy::prelude::Without<super::Enemy>,
    >,
) -> Result<super::enemy_fire::projectile_npc_hit::NpcProjectileOutcome, String> {
    let hit = super::enemy_fire::projectile_npc_hit::NpcProjectileHit {
        owner,
        owner_slot,
        victim: npc.entity,
        victim_slot: npc.slot,
        model: p.model,
        heading: p.heading,
        position,
        tick,
    };
    npc_projectile(
        npc,
        hit,
        owner_attack,
        services,
        camera,
        commands,
        grab,
        bikes,
    )
}
impl<M: OutgoingMap> fighting_force_pc_core::pc_item_projectile::ProjectileWorld
    for OutgoingWorld<'_, '_, '_, '_, '_, M>
{
    fn map_collision(&mut self, x: i32, z: i32) -> Result<i32, String> {
        fighting_force_pc_core::pc_item_projectile_selectors::select_map(
            self.services.exe,
            x,
            z,
            &self.map_records,
        )
    }
    fn actor_collision(
        &mut self,
        x: i32,
        z: i32,
        p: &fighting_force_pc_core::pc_item_projectile::Projectile,
    ) -> Result<i32, String> {
        Ok(
            fighting_force_pc_core::pc_item_projectile_selectors::select_actor(
                x,
                z,
                Some(p.owner),
                &self.ray_candidates,
            ),
        )
    }
    fn spawn_impact_effect(&mut self, x: i32, y: i32, z: i32) -> Result<(), String> {
        self.services.effects.projectile_spark([x, y, z]);
        Ok(())
    }
    fn impact(
        &mut self,
        impact: fighting_force_pc_core::pc_item_projectile::Impact,
        p: &fighting_force_pc_core::pc_item_projectile::Projectile,
    ) -> Result<(), String> {
        use fighting_force_pc_core::pc_item_projectile::Impact;
        match impact {
            Impact::Map { record, x, z } => {
                self.map.impact(record, p, [x, p.y, z], &mut self.services)
            }
            Impact::Actor { x, z, .. } => {
                //Source0040f7f0 independently scans again; do not trust the
                //earlier ray's actor index or omit the projectile's owner.
                self.refresh_candidates();
                let Some(slot) =
                    fighting_force_pc_core::pc_item_projectile_impacts::first_actor_impact(
                        x,
                        z,
                        &self.impact_candidates,
                    )
                else {
                    return Ok(());
                };
                let owner = self.owner.slot;
                let owner_entity = self.owner.entity;
                let stats = self.owner.fighter.stats;
                if slot < 2 {
                    let victim = self
                        .players
                        .iter_mut()
                        .find(|v| usize::from(v.slot) == slot)
                        .ok_or("impact-selected player missing from native roster")?;
                    projectile_player(
                        owner.0,
                        stats,
                        p,
                        [x, p.y, z],
                        victim,
                        &mut self.services,
                        self.tick,
                    )
                } else {
                    let result = if slot == usize::from(self.owner.slot.0) {
                        apply_npc_at(
                            &mut self.owner,
                            owner_entity,
                            owner,
                            stats.attack,
                            p,
                            [x, p.y, z],
                            self.tick,
                            &mut self.services,
                            self.camera,
                            self.commands,
                            self.enemy_grab,
                            self.bikes,
                        )?
                    } else {
                        let npc = self
                            .npcs
                            .iter_mut()
                            .find(|v| usize::from(v.slot.0) == slot)
                            .ok_or("impact-selected NPC missing from native roster")?;
                        apply_npc_at(
                            npc,
                            owner_entity,
                            owner,
                            stats.attack,
                            p,
                            [x, p.y, z],
                            self.tick,
                            &mut self.services,
                            self.camera,
                            self.commands,
                            self.enemy_grab,
                            self.bikes,
                        )?
                    };
                    if let Some(reaction) = result.reaction {
                        self.ray_candidates[slot].animation_slot = reaction.source_slot();
                        self.impact_candidates[slot].action = reaction.source_slot();
                    }
                    Ok(())
                }
            }
        }
    }
}

impl<M: OutgoingMap> OutgoingWorld<'_, '_, '_, '_, '_, M> {
    ///0040f400 model25c scan. Each selected victim's full damage/reaction
    ///continuation completes before moving to the next source actor slot.
    pub(super) fn charge_splash(&mut self, position: [i32; 2]) -> Result<(), String> {
        use fighting_force_pc_core::pc_missile_splash::{self, SplashActor, SplashRequest};
        self.validate_roster()?;
        self.refresh_candidates();
        let actors = std::array::from_fn(|slot| {
            let a = self.impact_candidates[slot];
            SplashActor {
                kind: a.kind,
                action: a.action,
                health: a.health,
                projectile_immunity: a.projectile_immunity,
                position: [a.x_fixed, a.z_fixed],
            }
        });
        let requests = pc_missile_splash::splash_contacts(
            self.services.exe,
            0x25c,
            position,
            i16::from(self.owner.slot.0),
            &actors,
        )?;
        let projectile = fighting_force_pc_core::pc_item_projectile::Projectile {
            model: 0x25c,
            x: position[0],
            y: 0,
            z: position[1],
            heading: 0,
            owner: i16::from(self.owner.slot.0),
        };
        let owner_slot = self.owner.slot;
        let owner_entity = self.owner.entity;
        let stats = self.owner.fighter.stats;
        for request in requests {
            //The shared generic-model continuation below applies all six
            //ordered requests for this victim; do not apply them twice.
            let SplashRequest::DamageFromModel { victim, .. } = request else {
                continue;
            };
            if victim < 2 {
                let player = self
                    .players
                    .iter_mut()
                    .find(|p| usize::from(p.slot) == victim)
                    .ok_or("splash-selected player missing from native roster")?;
                projectile_player(
                    owner_slot.0,
                    stats,
                    &projectile,
                    [position[0], 0, position[1]],
                    player,
                    &mut self.services,
                    self.tick,
                )?;
            } else {
                let npc = self
                    .npcs
                    .iter_mut()
                    .find(|p| usize::from(p.slot.0) == victim)
                    .ok_or("splash-selected NPC missing from native roster")?;
                let hit = super::enemy_fire::projectile_npc_hit::NpcProjectileHit {
                    owner: owner_entity,
                    owner_slot,
                    victim: npc.entity,
                    victim_slot: npc.slot,
                    model: 0x25c,
                    heading: 0,
                    position: [position[0], 0, position[1]],
                    tick: self.tick,
                };
                npc_projectile(
                    npc,
                    hit,
                    stats.attack,
                    &mut self.services,
                    self.camera,
                    self.commands,
                    self.enemy_grab,
                    self.bikes,
                )?;
            }
        }
        Ok(())
    }
    ///The transform must be prepared from the source pre-controller pose and
    ///heading, before contact/planning can turn or select this actor.
    pub(super) fn charge_event(
        &mut self,
        transform: &crate::character_visual::ChargePointTransform<'_>,
    ) -> Result<(), String> {
        if self.owner.dedicated.as_ref().and_then(DedicatedNpcState::vulkan).is_none() {
            return Err("charge event requires Vulkan source state".into());
        }
        let owner = i16::from(self.owner.slot.0);
        let position = [
            self.owner.body.source_position.x,
            self.owner.body.source_position.z,
        ];
        fighting_force_pc_core::pc_vulkan_actions::charge_frame_event(
            owner,
            position,
            &mut ChargeAdapter {
                world: self,
                transform,
            },
        )
    }
}
struct ChargeAdapter<'call, 'transform, 'world, 'owner, 'actors, 'w, 's, M> {
    world: &'call mut OutgoingWorld<'world, 'owner, 'actors, 'w, 's, M>,
    transform: &'call crate::character_visual::ChargePointTransform<'transform>,
}
impl<M: OutgoingMap> fighting_force_pc_core::pc_vulkan_actions::ChargeFrameHost
    for ChargeAdapter<'_, '_, '_, '_, '_, '_, '_, M>
{
    type Error = String;
    fn events(&self) -> u32 {
        self.world
            .owner
            .dedicated
            .as_ref()
            .map(DedicatedNpcState::playback)
            .expect("validated charge actor")
            .events()
            .into()
    }
    fn flags(&self) -> u32 {
        self.world
            .owner
            .dedicated
            .as_ref()
            .and_then(DedicatedNpcState::vulkan)
            .expect("validated charge actor")
            .1
            .flags
    }
    fn mark_contact(&mut self) {
        self.world
            .owner
            .dedicated
            .as_mut()
            .and_then(DedicatedNpcState::vulkan_mut)
            .expect("validated charge actor")
            .1
            .flags |= 1;
    }
    fn blast(
        &mut self,
        model: i32,
        position: [i32; 3],
        owner: i16,
    ) -> Result<Option<usize>, String> {
        Ok(self
            .world
            .services
            .effects
            .source_owned_blast(model, position, owner))
    }
    fn sound(&mut self, id: i32, volume: i32, pitch: i32) {
        self.world.services.sounds.push(id, volume, pitch);
    }
    fn shake(&mut self, duration: i32) {
        self.world.map.shake(duration);
    }
    fn splash(&mut self, position: [i32; 2], _blast: Option<usize>) -> Result<(), String> {
        //Retain logical model/owner on visual-pool exhaustion. The PC passes
        //null to0040f400 in that case and faults; a full visual pool must not
        //disable damage or crash a native remaster.
        self.world.charge_splash(position)
    }
    fn transform(&mut self, point: [i32; 3]) -> Result<[i32; 3], String> {
        self.transform.point(point)
    }
    fn trail(&mut self, model: i32, position: [i32; 3], delta: [i32; 3]) -> Result<(), String> {
        self.world.services.effects.source_charge_trail(
            fighting_force_pc_core::pc_charge_trail::Trail {
                model,
                position,
                delta,
            },
            self.world.services.combat,
        )?;
        Ok(())
    }
}



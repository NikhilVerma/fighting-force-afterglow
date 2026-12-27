//! Enemy-owned actor pairs. PC choice, pair placement, callback transitions,
//! player escape and thrown-player recovery keep their original owners/order.
use super::*;
use crate::actor_contact_history::ActorContactHistory;
use super::player_grapple::PairAttachment;
use crate::hit_reaction::ReactionClip;
use fighting_force_pc_core::pc_enemy_grab::{self as source, GrabCandidate, NextAction};

#[derive(Clone, Copy, Debug,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PairedAction {
    pub slot: u16,
    /// Next decoded ADT frame; contact callbacks read frame - 1.
    #[serde(with="checkpoint::index")]
    pub frame: usize,
    pub callback_timer: u16,
    pub selected_tick: u64,
    ///Actor-local forward pose translation; reset by accepted selection.
    ///World Body remains the sole owner of world coordinates.
    pub local_forward_offset: i32,
}
impl PairedAction {
    fn new(slot: u16, tick: u64) -> Self {
        Self {
            slot,
            frame: 1,
            callback_timer: 0,
            selected_tick: tick,
            local_forward_offset: 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Pair {
    pub victim: crate::game::PlayerSlot,
    pub holder: ActorSlot,
    pub character: CharacterId,
    pub actor_type: i16,
    pub attachment:PairAttachment,
    pub holder_action: Option<PairedAction>,
    pub victim_action: Option<PairedAction>,
}

#[derive(Resource,Default,Clone,Debug)]
pub struct EnemyGrab { pairs:Vec<Pair> }
impl serde::Serialize for EnemyGrab {
    fn serialize<S:serde::Serializer>(&self,s:S)->Result<S::Ok,S::Error>{
        if self.pairs.len()>1 || self.pairs.first().is_some_and(|p|p.victim!=crate::game::PlayerSlot::FIRST){
            return Err(serde::ser::Error::custom("paired EnemyGrab snapshots are not supported"));
        }
        serde::Serialize::serialize(&self.pairs.first().copied(),s)
    }
}
impl<'de> serde::Deserialize<'de> for EnemyGrab {
    fn deserialize<D:serde::Deserializer<'de>>(d:D)->Result<Self,D::Error>{
        let pair=<Option<Pair> as serde::Deserialize>::deserialize(d)?;
        if pair.is_some_and(|p|p.victim!=crate::game::PlayerSlot::FIRST||!(2..8).contains(&p.holder.0)){
            return Err(serde::de::Error::custom("unsupported EnemyGrab snapshot endpoints"));
        }
        Ok(Self::from_solo(pair))
    }
}
impl EnemyGrab {
    pub fn from_pair(pair:Pair)->Self{Self{pairs:vec![pair]}}
    pub fn from_solo(pair:Option<Pair>)->Self{Self{pairs:pair.into_iter().collect()}}
    pub fn iter(&self)->impl Iterator<Item=&Pair>{self.pairs.iter()}
    pub fn is_empty(&self)->bool{self.pairs.is_empty()}
    ///Solo life reset owns only this victim lifecycle, not the other player.
    pub fn forget_victim(&mut self,victim:crate::game::PlayerSlot){self.pairs.retain(|p|p.victim!=victim);}
    pub fn pair_for_victim(&self,victim:crate::game::PlayerSlot)->Option<&Pair>{
        self.pairs.iter().find(|p|p.victim==victim&&(p.victim_action.is_some()||p.attachment.victim_is_held()))
            .or_else(||self.pairs.iter().find(|p|p.victim==victim))
    }
    pub fn pair_for_holder(&self,holder:ActorSlot)->Option<&Pair>{
        self.pairs.iter().find(|p|p.holder==holder&&(p.holder_action.is_some()||p.attachment.holder_holds_victim()))
    }
    pub fn pair_for_victim_mut(&mut self,victim:crate::game::PlayerSlot)->Option<&mut Pair>{
        let index=self.pairs.iter().position(|p|p.victim==victim&&(p.victim_action.is_some()||p.attachment.victim_is_held()))
            .or_else(||self.pairs.iter().position(|p|p.victim==victim))?;self.pairs.get_mut(index)
    }
    pub fn pair_for_holder_mut(&mut self,holder:ActorSlot)->Option<&mut Pair>{
        self.pairs.iter_mut().find(|p|p.holder==holder&&(p.holder_action.is_some()||p.attachment.holder_holds_victim()))
    }
    ///Commit this exact lifecycle, never overwrite an unrelated pair.
    pub fn replace_pair(&mut self,pair:Pair)->Result<(),String>{
        if !(2..8).contains(&pair.holder.0){return Err("invalid enemy-held endpoints".into())}
        for p in &self.pairs {if (p.holder,p.victim)!=(pair.holder,pair.victim){
            if p.victim==pair.victim&&((p.victim_action.is_some()&&pair.victim_action.is_some())||(p.attachment.victim_is_held()&&pair.attachment.victim_is_held())){return Err("enemy victim owner conflict".into())}
            if p.holder==pair.holder&&((p.holder_action.is_some()&&pair.holder_action.is_some())||(p.attachment.holder_holds_victim()&&pair.attachment.holder_holds_victim())){return Err("enemy holder owner conflict".into())}
        }}
        if let Some(old)=self.pairs.iter_mut().find(|p|(p.holder,p.victim)==(pair.holder,pair.victim)){*old=pair}else{self.pairs.push(pair)};Ok(())
    }
    ///42A180 overwrites current holder7A but does NOT clear old victim78.
    ///Selectors replace only the new holder/victim action owners.
    fn publish_admission(&mut self,pair:Pair)->Result<(),String>{
        if self.links(ActorSlot(pair.victim.index()as u8)).held_by.is_some(){return Err("enemy grab victim already held".into())}
        //Build/validate the entire successor before writing the live graph.
        //No actor/action callback or RNG is invoked by this graph preparation.
        let mut next=self.clone();
        for old in &mut next.pairs{
            if old.holder==pair.holder{old.attachment.clear_holder_link();old.holder_action=None;}
            if old.victim==pair.victim{old.attachment.clear_victim_link();old.victim_action=None;}
        }
        next.cleanup();next.replace_pair(pair)?;*self=next;Ok(())
    }
    pub fn links(&self,slot:ActorSlot)->player_grapple::ActorPairLinks{
        let mut links=player_grapple::ActorPairLinks::default();for p in &self.pairs{
            if p.holder==slot&&p.attachment.holder_holds_victim(){links.holding=Some(ActorSlot(p.victim.index()as u8))}
            if p.victim.index()==usize::from(slot.0)&&p.attachment.victim_is_held(){links.held_by=Some(p.holder)}
        }links
    }
    pub fn clear_victim_link(&mut self,victim:ActorSlot){for p in &mut self.pairs{if p.victim.index()==usize::from(victim.0){p.attachment.clear_victim_link();}}}
    ///438EF0: old victim78 addresses holder's CURRENT7A, possibly another victim.
    pub fn clear_pair_containing_victim(&mut self,victim:ActorSlot){
        let holder=self.links(victim).held_by;self.clear_victim_link(victim);
        if let Some(holder)=holder{for p in &mut self.pairs{if p.holder==holder{p.attachment.clear_holder_link();}}}
    }
    pub fn clear_outgoing_pair(&mut self,holder:ActorSlot){
        let victim=self.links(holder).holding;
        for p in &mut self.pairs{if p.holder==holder{p.attachment.clear_holder_link();}}
        if let Some(victim)=victim{self.clear_victim_link(victim)}
    }
    pub fn damage_holder_link(&mut self,holder:ActorSlot){if self.links(holder).holding.is_some_and(|v|v.0!=0){self.clear_outgoing_pair(holder)}}
    pub fn forget_holder(&mut self,holder:ActorSlot){
        let current=self.pair_for_holder(holder).map(|p|p.victim);self.clear_outgoing_pair(holder);
        self.pairs.retain(|p|!(p.holder==holder&&Some(p.victim)==current));self.cleanup();
    }
    pub fn holder_or_unpaired(&mut self,victim:crate::game::PlayerSlot,slot:ActorSlot,character:CharacterId,actor_type:i16,tick:u64)->Result<PairedAction,String>{
        if slot.0>=8||usize::from(slot.0)==victim.index(){return Err("invalid enemy-held endpoints".into())}
        if let Some(pair)=self.pair_for_holder(slot){if pair.victim!=victim{return Err("enemy holder addresses another victim".into())}if let Some(action)=pair.holder_action{return Ok(action)}}
        if self.pair_for_victim(victim).is_some_and(|p|p.holder!=slot){return Err("enemy unpaired victim lifecycle occupied".into())}
        let action=PairedAction::new(0xa6,tick);
        if let Some(pair)=self.pairs.iter_mut().find(|p|p.holder==slot&&p.victim==victim){pair.holder_action=Some(action)}else{
            self.replace_pair(Pair{victim,holder:slot,character,actor_type,attachment:PairAttachment::Unlinked,holder_action:Some(action),victim_action:None})?;
        }Ok(action)
    }
    pub fn pose(&self,slot:ActorSlot,art:&CharacterAssets)->Option<SimulationPose>{self.pose_for_character(slot,art,CharacterId::Hawk)}
    pub fn pose_for_character(&self,slot:ActorSlot,art:&CharacterAssets,victim_character:CharacterId)->Option<SimulationPose>{
        let (id,action)=if slot.0<2{let p=self.pair_for_victim(crate::game::PlayerSlot::new(slot.0).ok()?)?;(victim_character,p.victim_action?)}else{let p=self.pair_for_holder(slot)?;(p.character,p.holder_action?)};
        let clip=art.action_clip(id,action.slot).ok()?;Some(SimulationPose{clip:clip.name.clone(),frame:action.frame.saturating_sub(1).min(clip.frames.len().saturating_sub(1)),vertical_root:None,local_forward_offset:Some(action.local_forward_offset)})
    }
    pub fn try_begin(&mut self,victim:crate::game::PlayerSlot,candidate:GrabCandidate,slot:ActorSlot,character:CharacterId,actor_type:i16,tick:u64,art:&CharacterAssets)->Result<bool,String>{
        self.try_begin_for_player(victim,candidate,slot,character,actor_type,tick,art,CharacterId::Hawk)
    }
    pub fn try_begin_for_player(&mut self,victim:crate::game::PlayerSlot,candidate:GrabCandidate,slot:ActorSlot,character:CharacterId,actor_type:i16,tick:u64,art:&CharacterAssets,victim_character:CharacterId)->Result<bool,String>{
        if slot.0>=8||usize::from(slot.0)==victim.index(){return Err("invalid enemy-held endpoints".into())}
        let kind=victim_character.player_source_kind().ok_or("grab victim lacks actual player kind")?;
        let [base,alternate]=fighting_force_pc_core::pc_actor_spawn::default_action_slots(art.executable(),kind)?;
        let candidate=GrabCandidate{victim_action:fighting_force_pc_core::pc_actor_spawn::normalize_action_slot(candidate.victim_action,base,alternate),
            victim_held:candidate.victim_held||self.links(ActorSlot(victim.index()as u8)).held_by.is_some(),..candidate};
        if !source::eligible(candidate){return Ok(false)}
        art.action_clip(character,0xa6)?;art.action_clip(victim_character,0xab)?;
        self.publish_admission(Pair{victim,holder:slot,character,actor_type,attachment:PairAttachment::Linked,
            holder_action:Some(PairedAction::new(0xa6,tick)),victim_action:Some(PairedAction::new(0xab,tick))})?;Ok(true)
    }
    pub fn cleanup(&mut self){self.pairs.retain(|p|p.holder_action.is_some()||p.victim_action.is_some()||p.attachment!=PairAttachment::Unlinked)}
    
    
    
}

pub fn reset(mut grab: ResMut<EnemyGrab>, run: Res<StageRun>) {
    if !run.started {
        *grab = EnemyGrab::default();
    }
}

///Explicit developer fixture: place and seed one real pair, then use the
///ordinary actor callbacks, input, movement and snapshot owners thereafter.
#[derive(Resource, Default)]
struct DeveloperFixture {
    seeded: bool,
}

pub fn install_developer_fixture(app: &mut App) {
    app.init_resource::<DeveloperFixture>().add_systems(
        FixedUpdate,
        seed_developer_fixture
            .after(super::direct_enemies)
            .before(apply_victim_selection)
            .run_if(in_state(GamePhase::Playing)),
    );
}

fn seed_developer_fixture(
    mut commands: Commands,
    run: Res<StageRun>,
    art: Res<CharacterAssets>,
    math: Res<MotionMath>,
    time: Res<Time<Fixed>>,
    mut fixture: ResMut<DeveloperFixture>,
    mut pair: ResMut<EnemyGrab>,
    mut player_grapple: ResMut<PlayerGrapple>,
    mut sounds: ResMut<SoundCueQueue>,
    mut player: Query<
        (
            &mut Body,
            &mut Fighter,
            &mut PlayerStride,
            &mut PlayerHeading,
        ),
        (With<Player>, Without<Enemy>),
    >,
    mut enemies: Query<
        (
            Entity,
            &ActorSlot,
            &CharacterId,
            &mut Body,
            &mut Fighter,
            &mut EnemyBrain,
            &mut ActorContactHistory,
        ),
        (With<Enemy>, Without<Player>),
    >,
) {
    if fixture.seeded || run.ticks < 8 {
        return;
    }
    let Some(entity) = enemies
        .iter()
        .filter(|(_, _, _, _, fighter, _, _)| fighter.health > 0)
        .min_by_key(|(_, slot, _, _, _, _, _)| slot.0)
        .map(|row| row.0)
    else {
        return;
    };
    let Ok((mut victim_body, mut victim, mut stride, mut heading)) = player.single_mut() else {
        return;
    };
    let Ok((entity, slot, character, mut holder_body, mut holder, mut brain, mut holder_contacts)) =
        enemies.get_mut(entity)
    else {
        return;
    };
    fixture.seeded = true;
    holder_body.source_position =
        FixedPoint::from_world(victim_body.position + Vec2::new(0.0, 0.5));
    holder_body.position = holder_body.source_position.world();
    holder_body.velocity = Vec2::ZERO;
    victim_body.source_position = FixedPoint::from_world(victim_body.position);
    victim_body.position = victim_body.source_position.world();
    victim_body.velocity = Vec2::ZERO;
    heading.apply_contact(1024, 0x8000u16 as i16);
    victim.facing = enemy_steering::facing(heading.index);
    victim.attack = None;
    stride.reaction = None;
    stride.jump = None;
    stride.turn_frame = None;
    stride.moving = false;
    stride.last_root = RootStep::ZERO;
    brain.heading_index = 0;
    brain.birth_frame = None;
    brain.spawn_grace_remaining = 0;
    brain.weapon_phase = None;
    brain.pickup = None;
    brain.attack_completion = None;
    brain.last_root = RootStep::ZERO;
    holder.attack = None;
    holder.stagger = 0.0;
    holder.facing = enemy_steering::facing(0);
    commands
        .entity(entity)
        .remove::<(EnemyReaction, GuardHit)>();
    player_grapple.clear_active_for(crate::game::PlayerSlot::FIRST);
    *pair = EnemyGrab::default();
    let candidate = candidate(
        &pair,
        &holder_body,
        brain.heading_index,
        &victim_body,
        heading.index,
        victim.health,
        0x45,
        &player_grapple,
    );
    let result = pair
        .try_begin(crate::game::PlayerSlot::FIRST, candidate,
            *slot,
            *character,
            brain.source_type,
            run.ticks + 1,
            &art,
        )
        .and_then(|started| {
            if !started {
                return Err("source geometry rejected the developer pair".into());
            }
            let action = pair.pair_for_holder(*slot)
                .and_then(|pair| pair.holder_action)
                .ok_or("fixture pair has no holder action")?;
            select_holder_action(
                action,
                &art,
                *character,
                &mut holder_body,
                &mut brain,
                &mut holder,
                &math,
                time.delta_secs(),
                &mut holder_contacts,
            )
        });
    match result {
        Ok(()) => {
            let sound = pc_combat_audio::actor_grab_voice(brain.source_type);
            sounds.push(sound.id as i32, sound.volume as i32, sound.pitch as i32);
            info!(
                "enemy grab fixture seeded at tick{}: holder slot{} type{} character{:?}; normal pair callbacks resume",
                run.ticks + 1,
                slot.0,
                brain.source_type,
                *character
            );
        }
        Err(error) => error!(
            "enemy grab fixture could not seed slot{} type{}: {error}",
            slot.0, brain.source_type
        ),
    }
}

pub fn apply_victim_selection(
    grab: Res<EnemyGrab>,
    run: Res<StageRun>,
    art: Res<CharacterAssets>,
    motion_math: Res<MotionMath>,
    time: Res<Time<Fixed>>,
    dedicated:Query<(&ActorSlot,&EnemyBrain,&crate::source_action_playback::SourceActionPlayback),With<super::jet_native_controller::JetRuntime>>,
    mut player: Query<
        (
            &CharacterId,
            &mut Fighter,
            &mut Body,
            &mut PlayerStride,
            &PlayerHeading,
            &mut PlayerEquipment,
            &mut ActorContactHistory,
            &mut super::player_action_completion::PlayerActionCompletion,
        ),
        With<Player>,
    >,
) {
    let Some(pair) = grab.pair_for_victim(crate::game::PlayerSlot::FIRST).copied() else { return };
    //The native Jet callback applies44E320 synchronously. Only its actual
    //dedicated runtime/playback owner skips this later generic handoff.
    if dedicated.iter().any(|(slot,brain,_)|*slot==pair.holder&&brain.source_type==48){return}
    let Some(_) = pair
        .victim_action
        .filter(|action| action.selected_tick == run.ticks + 1)
    else {
        return;
    };
    let Ok((character, mut fighter, mut body, mut stride, heading, mut equipment, mut contacts,mut completion)) = player.single_mut()
    else {
        return;
    };
    if apply_victim_selection_to_character(&pair,&art,&motion_math,time.delta_secs(),*character,
        &mut fighter,&mut body,&mut stride,heading,&mut equipment,&mut contacts).is_ok(){super::player_action_completion::selection_accepted(&mut completion);}
}

///Same-stack44E320 player selection shared by native dedicated callbacks and
///the ordinary pair system. No selection is deferred by this function.
#[allow(clippy::too_many_arguments)]
pub(super) fn apply_victim_selection_to_actor(pair:&Pair,art:&CharacterAssets,motion_math:&MotionMath,dt:f32,
    fighter:&mut Fighter,body:&mut Body,stride:&mut PlayerStride,heading:&PlayerHeading,
    equipment:&mut PlayerEquipment,contacts:&mut ActorContactHistory)->Result<(),String>{
    apply_victim_selection_to_character(pair,art,motion_math,dt,CharacterId::Hawk,fighter,body,stride,heading,equipment,contacts)
}
///44E320 selects the victim's actual player bank. Existing solo Hawk callers
///retain the wrapper above; native roster callers supply their real identity.
#[allow(clippy::too_many_arguments)]
pub(super) fn apply_victim_selection_to_character(pair:&Pair,art:&CharacterAssets,motion_math:&MotionMath,dt:f32,
    character:CharacterId,fighter:&mut Fighter,body:&mut Body,stride:&mut PlayerStride,heading:&PlayerHeading,
    equipment:&mut PlayerEquipment,contacts:&mut ActorContactHistory)->Result<(),String>{
    let action=pair.victim_action.ok_or("paired victim selection has no action")?;
    let clip=art.action_clip(character,action.slot)?;
    fighter.attack = None;
    stride.reaction = None;
    stride.jump = None;
    stride.turn_frame = None;
    stride.moving = false;
    contacts.clear(); //validated44E320→437A60 accepted source selection
    equipment.animation = None;
    equipment.held_action = None;
    body.velocity = if pair.attachment.victim_is_held() {
        Vec2::ZERO
    } else {
        motion_math.displacement(
            RootStep {
                lateral: stride.last_root.lateral,
                forward: clip.selection_preload[1] >> 15,
            },
            heading.index,
        ) / dt
    };
    stride.last_root = clip
        .frames
        .first()
        .map_or(RootStep::ZERO, |frame| RootStep {
            lateral: frame.root[1] >> 15,
            forward: frame.root[2] >> 15,
        });
    Ok(())
}

pub fn candidate(
    pair: &EnemyGrab,
    holder: &Body,
    heading: u16,
    victim: &Body,
    victim_heading: u16,
    health: i32,
    action: i32,
    _player_grapple: &PlayerGrapple,
) -> GrabCandidate {
    GrabCandidate {
        holder_angle_error: enemy_steering::facing_error(heading, holder.position, victim.position),
        victim_angle_error: enemy_steering::facing_error(
            victim_heading,
            victim.position,
            holder.position,
        ),
        distance: enemy_steering::approximate_distance(holder.position, victim.position),
        victim_health: health,
        victim_held: pair.pair_for_victim(crate::game::PlayerSlot::FIRST).is_some_and(|pair|pair.attachment.victim_is_held()),
        victim_action: action,
    }
}

pub fn select_holder_action(
    action: PairedAction,
    art: &CharacterAssets,
    character: CharacterId,
    body: &mut Body,
    brain: &mut EnemyBrain,
    fighter: &mut Fighter,
    motion_math: &MotionMath,
    dt: f32,
    contacts:&mut ActorContactHistory,
) -> Result<(), String> {
    let clip = art.action_clip(character, action.slot)?;
    contacts.clear();
    let entry = RootStep {
        lateral: brain.last_root.lateral,
        forward: clip.selection_preload[1] >> 15,
    };
    body.velocity = motion_math.displacement(entry, brain.heading_index) / dt;
    brain.last_root = clip
        .frames
        .first()
        .map_or(RootStep::ZERO, |frame| RootStep {
            lateral: frame.root[1] >> 15,
            forward: frame.root[2] >> 15,
        });
    fighter.attack = None;
    Ok(())
}

/// Called in the holder's normal actor-slot callback, before ordinary AI.
pub fn advance_holder(
    grab: &mut EnemyGrab,
    slot: ActorSlot,
    tick: u64,
    art: &CharacterAssets,
    motion_math: &MotionMath,
    dt: f32,
    combat: &mut CombatDirector,
    body: &mut Body,
    fighter: &mut Fighter,
    brain: &mut EnemyBrain,
    sounds: &mut SoundCueQueue,
    interrupted: bool,
    victim_alive: bool,
    contacts:&mut ActorContactHistory,
) -> Result<bool, String> {advance_holder_for_player(grab,slot,tick,art,motion_math,dt,combat,body,fighter,brain,sounds,interrupted,victim_alive,contacts,CharacterId::Hawk)}
pub fn advance_holder_for_player(
    grab: &mut EnemyGrab,
    slot: ActorSlot,
    tick: u64,
    art: &CharacterAssets,
    motion_math: &MotionMath,
    dt: f32,
    combat: &mut CombatDirector,
    body: &mut Body,
    fighter: &mut Fighter,
    brain: &mut EnemyBrain,
    sounds: &mut SoundCueQueue,
    interrupted: bool,
    victim_alive: bool,
    contacts:&mut ActorContactHistory,
    victim_character:CharacterId,
) -> Result<bool, String> {
    let Some(mut pair) = grab.pair_for_holder(slot).copied() else {
        return Ok(false);
    };
    //This callback still receives the Solo victim body/services. Storage
    //capacity alone must not redirect those borrows to another player.
    if pair.victim!=crate::game::PlayerSlot::FIRST{return Err("Solo enemy holder callback requires victim zero".into())}
    let Some(mut action) = pair.holder_action else {
        return Ok(false);
    };
    if fighter.health <= 0 || interrupted || !victim_alive {
        pair.attachment.clear_both();
        pair.holder_action = None;
        grab.replace_pair(pair)?;
        return Ok(false);
    }
    let clip = art.action_clip(pair.character, action.slot)?;
    if action.frame.checked_sub(1).and_then(|i|clip.frames.get(i)).is_some_and(|f|f.events&0x800!=0){contacts.clear();}
    if action.frame >= clip.frames.len() {
        let style = source::style(pair.actor_type as u16)?;
        if action.slot == 0xb1 {
            if style != source::GrabStyle::Heavy {
                brain.heading_index ^= 0x400;
            }
            pair.holder_action = None;
        } else {
            let word = if source::needs_random(action.slot, pair.attachment.holder_holds_victim(), style) {
                combat.shared_random_word()
            } else {
                0
            };
            match source::completed(action.slot, pair.attachment.holder_holds_victim(), style, word) {
                NextAction::CloseCombat => pair.holder_action = None,
                NextAction::HoldAttack(slot) => {
                    action = PairedAction::new(slot, tick);
                    select_holder_action(
                        action,
                        art,
                        pair.character,
                        body,
                        brain,
                        fighter,
                        motion_math,
                        dt,
                        contacts,
                    )?;
                    pair.holder_action = Some(action);
                    grab.replace_pair(pair)?;
                    return Ok(true);
                }
                NextAction::Throw { holder, victim } => {
                    // Validate both before atomically unlinking the pair.
                    art.action_clip(pair.character, holder)?;
                    art.action_clip(victim_character, victim)?;
                    pair.attachment.clear_both();
                    pair.victim_action = Some(PairedAction::new(victim, tick));
                    action = PairedAction::new(holder, tick);
                    select_holder_action(
                        action,
                        art,
                        pair.character,
                        body,
                        brain,
                        fighter,
                        motion_math,
                        dt,
                        contacts,
                    )?;
                    pair.holder_action = Some(action);
                    grab.replace_pair(pair)?;
                    return Ok(true);
                }
            }
        }
        fighter.attack = None;
        brain.attack_completion = Some(EnemyAttackCompletion::CloseCombat);
        grab.replace_pair(pair)?;
        grab.cleanup();
        return Ok(false);
    }
    if action.frame > 0 && clip.frames[action.frame - 1].events & 0x4000 != 0 {
        let sound = pc_combat_audio::enemy_step_sound(pair.actor_type, combat.step_sound_word());
        sounds.push(sound.id as i32, sound.volume as i32, sound.pitch as i32);
    }
    body.velocity = motion_math.displacement(brain.last_root, brain.heading_index) / dt;
    let decoded = &clip.frames[action.frame];
    brain.last_root = RootStep {
        lateral: decoded.root[1] >> 15,
        forward: decoded.root[2] >> 15,
    };
    // Existing contact projection/damage owns the source ADT contact bits.
    if matches!(action.slot, 0x0a..=0x0d | 0x28) {
        fighter.attack = Some(Attack { event_count: 0,
            kind: AttackKind::Punch,
            clip: AttackClip::SourceSlot(action.slot),
            suit_strike: Some(action.slot),
            duration: clip.frames.len() as u16,
            frame: action.frame as u16,
        });
    } else {
        fighter.attack = None;
    }
    action.frame += 1;
    pair.holder_action = Some(action);
    grab.replace_pair(pair)?;
    Ok(true)
}

/// Player0044e970 held-input path. Primary input clears the pair; movement
/// does not move a held victim.0042c9d0 owns collision-checked placement.
#[allow(clippy::too_many_arguments)]
pub fn advance_player(
    grab: &mut EnemyGrab,
    intent: &mut PlayerIntent,
    fighter: &mut Fighter,
    body: &mut Body,
    stride: &mut PlayerStride,
    heading: &mut PlayerHeading,
    equipment: &mut PlayerEquipment,
    nearby: &GrappleEnemyInputs,
    collision: &WorldCollision,
    props: &Query<&Prop>,
    run: &StageRun,
    art: &CharacterAssets,
    camera: &CameraHeading,
    motion_math: &MotionMath,
    dt: f32,
    items: &mut WorldItems,
    effects: &mut WorldEffects,
    combat: &mut CombatDirector,
    sounds: &mut SoundCueQueue,
    damage: &DamageRules,
    god_mode: bool,
    contacts:&mut ActorContactHistory,
) -> Result<bool, String> {
    advance_player_with_carry(grab,intent,fighter,body,stride,heading,equipment,nearby,collision,props,run,art,camera,motion_math,dt,items,effects,combat,sounds,damage,god_mode,contacts,0)
}

pub fn advance_player_with_carry(
    grab: &mut EnemyGrab,
    intent: &mut PlayerIntent,
    fighter: &mut Fighter,
    body: &mut Body,
    stride: &mut PlayerStride,
    heading: &mut PlayerHeading,
    equipment: &mut PlayerEquipment,
    nearby: &GrappleEnemyInputs,
    collision: &WorldCollision,
    props: &Query<&Prop>,
    run: &StageRun,
    art: &CharacterAssets,
    camera: &CameraHeading,
    motion_math: &MotionMath,
    dt: f32,
    items: &mut WorldItems,
    effects: &mut WorldEffects,
    combat: &mut CombatDirector,
    sounds: &mut SoundCueQueue,
    damage: &DamageRules,
    god_mode: bool,
    contacts:&mut ActorContactHistory,
    victim_carry_mode:u8,
) -> Result<bool, String> {
    advance_player_with_geometry(grab,intent,fighter,body,stride,heading,equipment,nearby,collision,props,run,art,camera,motion_math,dt,items,effects,combat,sounds,damage,god_mode,contacts,victim_carry_mode,None)
}

pub(super) fn advance_player_with_geometry(
    grab: &mut EnemyGrab,
    intent: &mut PlayerIntent,
    fighter: &mut Fighter,
    body: &mut Body,
    stride: &mut PlayerStride,
    heading: &mut PlayerHeading,
    equipment: &mut PlayerEquipment,
    nearby: &GrappleEnemyInputs,
    collision: &WorldCollision,
    props: &Query<&Prop>,
    run: &StageRun,
    art: &CharacterAssets,
    camera: &CameraHeading,
    motion_math: &MotionMath,
    dt: f32,
    items: &mut WorldItems,
    effects: &mut WorldEffects,
    combat: &mut CombatDirector,
    sounds: &mut SoundCueQueue,
    damage: &DamageRules,
    god_mode: bool,
    contacts:&mut ActorContactHistory,
    victim_carry_mode:u8,
    geometry:Option<super::cached_actor_geometry::GeometryView<'_>>,
) -> Result<bool, String> {advance_player_with_geometry_for_character(grab,crate::game::PlayerSlot::FIRST,intent,fighter,body,stride,heading,equipment,nearby,collision,props,run,art,camera,motion_math,dt,items,effects,combat,sounds,damage,god_mode,contacts,victim_carry_mode,geometry,CharacterId::Hawk)}
pub(super) fn advance_player_with_geometry_for_character(
    grab: &mut EnemyGrab,
    victim:crate::game::PlayerSlot,
    intent: &mut PlayerIntent,
    fighter: &mut Fighter,
    body: &mut Body,
    stride: &mut PlayerStride,
    heading: &mut PlayerHeading,
    equipment: &mut PlayerEquipment,
    nearby: &GrappleEnemyInputs,
    collision: &WorldCollision,
    props: &Query<&Prop>,
    run: &StageRun,
    art: &CharacterAssets,
    camera: &CameraHeading,
    motion_math: &MotionMath,
    dt: f32,
    items: &mut WorldItems,
    effects: &mut WorldEffects,
    combat: &mut CombatDirector,
    sounds: &mut SoundCueQueue,
    damage: &DamageRules,
    god_mode: bool,
    contacts:&mut ActorContactHistory,
    victim_carry_mode:u8,
    geometry:Option<super::cached_actor_geometry::GeometryView<'_>>,
    character:CharacterId,
) -> Result<bool, String> {
    advance_player_with_geometry_and_completion_for_character(grab,victim,intent,fighter,body,stride,heading,equipment,nearby,collision,props,run,art,camera,motion_math,dt,items,effects,combat,sounds,damage,god_mode,contacts,victim_carry_mode,geometry,character,None)
}
pub(super) fn advance_player_with_geometry_and_completion_for_character(
    grab: &mut EnemyGrab,
    victim:crate::game::PlayerSlot,
    intent: &mut PlayerIntent,
    fighter: &mut Fighter,
    body: &mut Body,
    stride: &mut PlayerStride,
    heading: &mut PlayerHeading,
    equipment: &mut PlayerEquipment,
    nearby: &GrappleEnemyInputs,
    collision: &WorldCollision,
    props: &Query<&Prop>,
    run: &StageRun,
    art: &CharacterAssets,
    camera: &CameraHeading,
    motion_math: &MotionMath,
    dt: f32,
    items: &mut WorldItems,
    effects: &mut WorldEffects,
    combat: &mut CombatDirector,
    sounds: &mut SoundCueQueue,
    damage: &DamageRules,
    god_mode: bool,
    contacts:&mut ActorContactHistory,
    victim_carry_mode:u8,
    geometry:Option<super::cached_actor_geometry::GeometryView<'_>>,
    character:CharacterId,
    mut completion:Option<&mut super::player_action_completion::PlayerActionCompletion>,
) -> Result<bool, String> {
    let Some(mut pair) = grab.pair_for_victim(victim).copied() else {
        return Ok(false);
    };
    let Some(mut action) = pair.victim_action else {
        return Ok(false);
    };
    //44EAFA releases before health/action checks, carry mode or42C9D0 placement.
    if pair.attachment.victim_is_held() && (equipment.right.is_some()||equipment.left.is_some()){
        let [right,left]=if let Some(geometry)=geometry{
            [geometry.joint(art,3,camera.pose())?,geometry.joint(art,2,camera.pose())?]
        }else{
            let clip=art.action_clip(character,action.slot)?;
            art.enemy_held_release_points(character,&clip.name,action.frame.saturating_sub(1).min(clip.frames.len().saturating_sub(1)),body.position,heading.index,camera.pose())?
        };
        equipment.release_hands(items,right,left)?;
    }
    if pair.attachment.victim_is_held() && victim_carry_mode==1 && action.slot==0x4d && stride.reaction.is_none() {
        body.velocity=Vec2::ZERO;
        return Ok(true);
    }
    let holder = nearby
        .nearby
        .iter()
        .find(|(slot, _, _, _,..)| **slot == pair.holder)
        .map(|(slot,body,fighter,brain,..)|(slot,body,fighter,brain));
    if holder.is_none() {
        pair.holder_action = None;
    }
    if pair.attachment.victim_is_held() && holder.is_none_or(|(_, _, fighter, _)| fighter.health <= 0) {
        pair.attachment.clear_both();
    }
    if let Some(reaction) = stride.reaction.take() {
        action = PairedAction {
            slot: reaction.clip.source_slot() as u16,
            frame: reaction.frame,
            callback_timer: 0,
            selected_tick: reaction.entered_tick,
            local_forward_offset: 0,
        };
    }
    if pair.attachment.victim_is_held() {
        let (slot, holder_body, _, brain) = holder.ok_or("linked enemy grab lost holder")?;
        let active = collision.active_shapes(
            run.exit_barrier_open(),
            run.section == StageSection::GateOpened,
            props
                .iter()
                .map(|prop| (prop.collision_order, prop.collision_code)),
        )?;
        let follow = pc_held_actor_follow::follow_held_actor(
            collision.executable(),
            Holder {
                actor_type: brain.source_type,
                heading: brain.heading_index,
                position: [holder_body.source_position.x, holder_body.source_position.z],
                hold_mode: 0,
            },
            HeldActor {
                action: action.slot as i32,
                heading: heading.index,
                position: [body.source_position.x, body.source_position.z],
                hold_mode: victim_carry_mode,
            },
            |from, to| {
                collision
                    .resolve_fixed(
                        FixedPoint {
                            x: from[0],
                            z: from[1],
                        },
                        FixedPoint { x: to[0], z: to[1] },
                        &active,
                    )
                    .map(|point| [point.x, point.z])
            },
        )?;
        heading.index = follow.actor.heading;
        fighter.facing = enemy_steering::facing(heading.index);
        body.source_position = FixedPoint {
            x: follow.actor.position[0],
            z: follow.actor.position[1],
        };
        body.position = body.source_position.world();
        if !follow.still_linked{pair.attachment.clear_both();}
        if intent.primary_held || intent.queued_attack == Some(AttackKind::Punch) {
            pair.attachment.clear_both();
            intent.queued_attack = None;
            intent.primary_buffer_expires_at = 0;
        }
        let _ = slot;
    }
    let clip = art.action_clip(character, action.slot)?;
    if action.frame.checked_sub(1).and_then(|i|clip.frames.get(i)).is_some_and(|f|f.events&0x800!=0){contacts.clear();}
    let forced=completion.as_deref().and_then(|state|state.pending).is_some_and(|request|request.applies(i32::from(action.slot)));
    if forced || action.frame >= clip.frames.len() {
        if !pair.attachment.victim_is_held() && action.slot==0x4d {
            contacts.clear();
            action=PairedAction::new(0x4d,run.ticks+1);
            if let Some(completion)=completion.as_deref_mut(){completion.pending=None;}
        } else if pair.attachment.victim_is_held() {
            art.action_clip(character,0xab)?;
            contacts.clear();
            action = PairedAction::new(0xab, run.ticks + 1);
            if let Some(completion)=completion.as_deref_mut(){completion.pending=None;}
        } else {
            pair.victim_action = None;
            if matches!(action.slot, 0xb4..=0xb6 | 0x93 | 0x9a) {
                if action.slot == 0xb5 {
                    heading.index ^= 0x400;
                }
                if fighter.health > 0 {
                    let recovery = if action.slot == 0xb6 || action.slot == 0x9a {
                        ReactionClip::GetUpFront
                    } else {
                        ReactionClip::GetUpRear
                    };
                    if let Some(completion)=completion.as_deref_mut(){completion.pending=None;}
                    stride.reaction = Some(HitReaction {
                        clip: recovery,
                        owner_slot: Some(pair.holder.0),
                        frame: 1,
                        entered_tick: run.ticks,
                    });
                    let clip = art.action_clip(character, recovery.source_slot() as u16)?;
                    contacts.clear();
                    body.velocity = motion_math.displacement(
                        RootStep {
                            lateral: stride.last_root.lateral,
                            forward: clip.selection_preload[1] >> 15,
                        },
                        heading.index,
                    ) / dt;
                    stride.last_root =
                        clip.frames
                            .first()
                            .map_or(RootStep::ZERO, |frame| RootStep {
                                lateral: frame.root[1] >> 15,
                                forward: frame.root[2] >> 15,
                            });
                }
                fighter.hit_total = 0;
            }
            grab.replace_pair(pair)?;
            grab.cleanup();
            if stride.reaction.is_none() {
                body.velocity = Vec2::ZERO;
            }
            return Ok(true);
        }
    } else if action.frame > 0 {
        let event = clip.frames[action.frame - 1].events;
        if event & 0x1000 != 0 && matches!(action.slot, 0xb4..=0xb6 | 0x93) {
            //00410510 has two damage calls;004106e0 has one on timer0.
            let calls = if matches!(action.slot, 0xb4 | 0x93) {
                2
            } else if action.callback_timer == 0 {
                1
            } else {
                0
            };
            if calls > 0 {
                effects
                    .prop_break_effect(0x25e, [body.source_position.x, 0, body.source_position.z]);
                let strength = art.action_strength(action.slot)?;
                for hit in 0..calls {
                    if hit == 0 && calls == 1 {
                        if let Some(sound) =
                            pc_combat_audio::actor_reaction_sound(character.player_source_kind().ok_or("paired victim is not a player character")?, combat.shared_random_word())
                        {
                            sounds.push(sound.id as i32, sound.volume as i32, sound.pitch as i32);
                        }
                    }
                    if !god_mode && let Some((_, _, owner, _)) = holder {
                        let outcome = damage.apply_animation_strength(
                            HitAction::SuitStrike(action.slot),
                            strength,
                            ContactResponse::Normal,
                            owner.stats,
                            fighter.stats,
                            fighter.health,
                            fighter.hit_total,
                        )?;
                        fighter.health = outcome.health as i32;
                        fighter.hit_total = outcome.hit_total;
                        fighter.last_damage_from = Some(pair.holder.0);
                    }
                    if hit == 0 && calls == 2 {
                        if let Some(sound) =
                            pc_combat_audio::actor_reaction_sound(character.player_source_kind().ok_or("paired victim is not a player character")?, combat.shared_random_word())
                        {
                            sounds.push(sound.id as i32, sound.volume as i32, sound.pitch as i32);
                        }
                    }
                }
            } else if matches!(action.slot, 0xb5 | 0xb6) {
                let point = if let Some(geometry)=geometry{geometry.joint(art,1,camera.pose())?}else{art.simulation_joint_point_fixed(
                    character, &SimulationPose{clip:clip.name.clone(),frame:action.frame-1,vertical_root:None,local_forward_offset:Some(action.local_forward_offset)},
                    1,
                    [body.source_position.x,0,body.source_position.z],
                    heading.index,
                    camera.pose(),
                )?};
                effects.grabbed_throw_blood(character.player_source_kind().ok_or("paired victim is not a player character")?, point, heading.index, combat);
            }
            action.callback_timer = action.callback_timer.wrapping_add(1);
        }
        if art.action_metadata(action.slot)?&1==0 {
            //Existing ordinary paired controller path remains unchanged.
            if !pair.attachment.victim_is_held(){body.velocity=motion_math.displacement(stride.last_root,heading.index)/dt;}
            let root=&clip.frames[action.frame].root;
            stride.last_root=RootStep{lateral:root[1]>>15,forward:root[2]>>15};
            action.frame+=1;
        }
        //The local-pose metadata family is decoded once in438670 instead;
        //its +20 accumulation must also work when carry mode1 skips here.
    }
    if pair.attachment.victim_is_held() || art.action_metadata(action.slot)?&1!=0 {body.velocity=Vec2::ZERO;}
    fighter.attack = None;
    stride.moving = false;
    stride.jump = None;
    stride.turn_frame = None;
    pair.victim_action = Some(action);
    grab.replace_pair(pair)?;
    Ok(true)
}



#[path="enemy_grab_checkpoint.rs"]
mod checkpoint;
pub(crate) use checkpoint::SavedEnemyGrabs;



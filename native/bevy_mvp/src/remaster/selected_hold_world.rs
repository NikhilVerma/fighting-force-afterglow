//!Synchronous selected holding choices over actual borrowed ECS owners.
use super::*;
use fighting_force_pc_core::{
    pc_driver_pair_actions as carry_math,
    pc_player_hold_choice::{self as choice, Operation, Participant},
    pc_selected_hold_followup as follow,
};

pub(super) struct Actor<'a> {
    pub owner: PlayerSlot,
    pub character: CharacterId,
    pub intent: &'a mut PlayerIntent,
    pub fighter: &'a mut Fighter,
    pub body: &'a mut Body,
    pub stride: &'a mut PlayerStride,
    pub heading: &'a mut PlayerHeading,
    pub contacts: &'a mut ActorContactHistory,
    pub carry: &'a mut actor_carry_state::ActorCarryState,
    pub completion:&'a mut player_action_completion::PlayerActionCompletion,
    pub equipment: &'a PlayerEquipment,
}
pub(super) struct Services<'a> {
    pub art: &'a CharacterAssets,
    pub motion: &'a MotionProfile,
    pub math: &'a MotionMath,
    pub items: &'a WorldItems,
    pub tick: u64,
    pub dt: f32,
    pub camera: i16,
}
fn slot(clip: AttackClip, _motion: &MotionProfile) -> Option<u16> {
    match clip {
        AttackClip::SelectedHold(slot) => Some(slot),
        _ => None,
    }
}
fn linked(grapple: &PlayerGrapple, owner:PlayerSlot) -> bool {
    grapple.active_for(owner)
        .is_some_and(|p| p.attachment.holder_holds_victim())
}
fn punch(a: &Actor<'_>, s: &Services<'_>) -> bool {
    a.intent.linked_primary(s.tick)
}
struct World<'a, 'w, 's> {
    a: Actor<'a>,
    s: Services<'a>,
    inputs: &'a mut GrappleEnemyInputs<'w, 's>,
    grapple: &'a mut PlayerGrapple,
    victim: Option<ActorSlot>,
    current: u16,
    selected_holder: bool,
}
impl World<'_, '_, '_> {
    fn victim(&self) -> Result<(Entity, ActorSlot), String> {
        let slot = self
            .victim
            .ok_or("selected holding operation has no source victim")?;
        let mut found = None;
        for (entity, id) in &self.inputs.entities {
            if *id != slot {
                continue;
            }
            if self
                .inputs
                .nearby
                .get(entity)
                .is_ok_and(|(_, _, _, brain, ..)| brain.source_type != -1)
            {
                if found.replace(entity).is_some() {
                    return Err("selected holding has duplicate allocated victim slot".into());
                }
            }
        }
        Ok((
            found.ok_or("selected holding lost actual victim owner")?,
            slot,
        ))
    }
    fn select_holder(&mut self, requested: u16) -> Result<(), String> {
        let right = self
            .a
            .equipment
            .right
            .and_then(|i| self.s.items.slots.get(i))
            .map(|i| i.model_id);
        let left = self
            .a
            .equipment
            .left
            .and_then(|i| self.s.items.slots.get(i))
            .map(|i| i.model_id);
        let next=super::player_action_selection::request(self.a.carry,i32::from(self.current),
            i32::from(requested),left,right,self.s.motion.has_player_slot(0x47));
        let Some(next) = next else { return Ok(()) };
        let next = u16::try_from(next).map_err(|_| "selected holder action out of range")?;
        if !player_action_completion::selection_admitted(self.a.completion,i32::from(self.current),||vulkan_outgoing::player_selection_accepted_for(
            i32::from(self.current),self.a.stride,self.s.art,self.a.character))? {
            return Ok(());
        }
        let clip = self.s.art.action_clip(self.a.character, next)?;
        self.selected_holder = true;
        player_action_completion::selection_accepted(self.a.completion);
        self.a.contacts.clear();
        self.a.stride.completed_attack = None;
        self.a.stride.reaction = None;
        self.a.stride.jump = None;
        self.a.stride.turn_frame = None;
        self.a.stride.moving = false;
        self.a.stride.stand_frame = None;
        let category = ((self.s.art.action_metadata(next)? & 0x78) >> 3) as u8;
        self.a.stride.attack_history.select_category(category);
        if next == 0x45 || next == 0x4a {
            self.a.fighter.attack = None;
            let profile = self
                .s
                .motion
                .bound_player_motion(if next == 0x45 { "STBY1" } else { "STBY7" })
                .ok_or("selected holder idle motion absent")?;
            self.a.body.velocity = self.s.math.displacement(
                RootStep {
                    lateral: self.a.stride.last_root.lateral,
                    forward: profile.entry.forward,
                },
                self.a.heading.index,
            ) / self.s.dt;
            self.a.stride.last_root = *profile
                .steps
                .first()
                .ok_or("selected idle has no actual frames")?;
            if next == 0x45 {
                self.a.stride.frame = 12;
                self.a.stride.stand_frame = Some(1);
            } else {
                self.grapple.hold_for(self.a.owner, self.s.tick);
            }
        } else {
            let n = self
                .s
                .motion
                .bound_player_action_name(next)
                .ok_or("selected holder slot has no resolved player-bank binding")?;
            if clip.name != n {
                return Err("selected hold slot/name provenance differs".into());
            }
            let profile = self
                .s
                .motion
                .bound_player_motion(n)
                .ok_or("selected hold motion absent")?;
            self.a.fighter.attack = Some(Attack {
                kind: AttackKind::Grab,
                clip: AttackClip::SelectedHold(next),
                suit_strike: None,
                duration: u16::try_from(clip.frames.len())
                    .map_err(|_| "selected holder clip too long")?,
                frame: 0,
                event_count: 0,
            });
            self.a.body.velocity = self.s.math.displacement(
                RootStep {
                    lateral: self.a.stride.last_root.lateral,
                    forward: profile.entry.forward,
                },
                self.a.heading.index,
            ) / self.s.dt;
            self.a.stride.last_root = *profile
                .steps
                .first()
                .ok_or("selected hold has no actual frames")?;
        }
        self.current = next;
        Ok(())
    }
    fn operation(&mut self, op: Operation) -> Result<(), String> {
        match op {
            Operation::ResetInputs => clear_held_action_input(self.a.intent),
            Operation::Select(Participant::Holder, action) => self.select_holder(action)?,
            Operation::Select(Participant::Victim, action) => {
                let (entity, _) = self.victim()?;
                let mut history = self
                    .inputs
                    .histories
                    .get_mut(entity)
                    .map_err(|_| "selected victim contact owner absent")?;
                if !select_dedicated_npc_action(
                    &mut self.inputs.dedicated_actions,
                    entity,
                    i32::from(action),
                    self.s.art,
                    &mut self.inputs.commands,
                    &mut history,
                )? {
                    return Err("selected held victim has no joined actual playback owner".into());
                }
            }
            Operation::ClearHolderLink => {
                if let Some(p) = self.grapple.active_for_mut(self.a.owner) {
                    p.attachment.clear_holder_link();
                }
            }
            Operation::ClearVictimLink => {
                let slot = self
                    .victim
                    .ok_or("selected victim unlink has no identity")?;
                self.grapple.clear_victim_link(slot);
            }
            Operation::CreditVictimToHolder => {
                let (entity, _) = self.victim()?;
                let (_, _, mut fighter, ..) = self
                    .inputs
                    .nearby
                    .get_mut(entity)
                    .map_err(|_| "selected victim credit owner absent")?;
                fighter.last_damage_from = Some(0);
            }
            Operation::ResetRepeats => {
                self.grapple.active_for_mut(self.a.owner)
                    .ok_or("selected repeat counter has no pair")?
                    .completed_repeats = 0
            }
            Operation::RememberVictimWithNoCooldown => {
                self.inputs.target.get_mut(self.a.owner).slot = self.victim;
                self.inputs.target.get_mut(self.a.owner).remaining = 0;
            }
            Operation::CarryVictim => {
                let (entity, _) = self.victim()?;
                self.inputs
                    .carry
                    .get_mut(entity)
                    .map_err(|_| "selected victim carry state absent")?
                    .mode = 1;
            }
            Operation::AcrobaticHolderPlacement => self.a.carry.mode = 2,
            Operation::VictimRecoveryAfter(delay) => {
                let (entity, _) = self.victim()?;
                let tick = i32::try_from(self.s.tick)
                    .map_err(|_| "selected recovery clock exceeds source range")?
                    .wrapping_add(delay);
                if !set_dedicated_npc_recovery(
                    &self.inputs.dedicated_actions,
                    &mut self.inputs.dedicated_planning,
                    entity,
                    tick,
                )? {
                    return Err("selected recovery owner absent".into());
                }
            }
        }
        Ok(())
    }
    fn follow(&mut self, op: follow::Op) -> Result<(), String> {
        match op {
            follow::Op::Choice(op) => self.operation(op)?,
            follow::Op::SetRepeats(n) => {
                self.grapple.active_for_mut(self.a.owner)
                    .ok_or("selected combo counter has no pair")?
                    .completed_repeats = n
            }
            follow::Op::ClearVictimCarryMode => {
                let (entity, _) = self.victim()?;
                self.inputs
                    .carry
                    .get_mut(entity)
                    .map_err(|_| "selected victim carry mode absent")?
                    .mode = 0;
            }
            follow::Op::CaptureCarryOffset => {
                let (entity, _) = self.victim()?;
                let (_, body, ..) = self
                    .inputs
                    .nearby
                    .get(entity)
                    .map_err(|_| "selected carried body absent")?;
                self.a.carry.offset = carry_math::capture_offset(
                    self.s.art.executable(),
                    self.transform(),
                    carry_math::Transform {
                        position: [body.source_position.x, body.source_position.z],
                        heading: 0,
                    },
                )?;
            }
            follow::Op::PlaceCarriedVictim => {
                let placed = carry_math::carried_transform(
                    self.s.art.executable(),
                    self.transform(),
                    self.a.carry.offset,
                )?;
                let (entity, _) = self.victim()?;
                let (_, mut body, mut fighter, mut brain, ..) = self
                    .inputs
                    .nearby
                    .get_mut(entity)
                    .map_err(|_| "selected carried transform owner absent")?;
                body.source_position = FixedPoint {
                    x: placed.position[0],
                    z: placed.position[1],
                };
                body.position = body.source_position.world();
                brain.heading_index = placed.heading;
                fighter.facing = enemy_steering::facing(placed.heading);
            }
        }
        Ok(())
    }
    fn transform(&self) -> carry_math::Transform {
        carry_math::Transform {
            position: [self.a.body.source_position.x, self.a.body.source_position.z],
            heading: self.a.heading.index,
        }
    }
    fn move_active(&mut self) -> Result<(), String> {
        //A newly accepted selection has already published its source entry root.
        //Do not replace it with the old-action movement path in this callback.
        if self.selected_holder {
            return Ok(());
        }
        if let Some(attack) = self.a.fighter.attack {
            let action = slot(attack.clip, self.s.motion)
                .ok_or("selected active hold has another action")?;
            let profile = self
                .s
                .motion
                .bound_player_motion(attack.clip.name(self.s.motion))
                .ok_or("selected active motion absent")?;
            if self.s.art.action_metadata(action)? & 1 == 0 {
                let previous =
                    usize::from(attack.frame.saturating_sub(1)).min(profile.steps.len() - 1);
                self.a.body.velocity = self
                    .s
                    .math
                    .displacement(profile.steps[previous], self.a.heading.index)
                    / self.s.dt;
            } else {
                self.a.body.velocity = Vec2::ZERO;
            }
            self.a.stride.last_root =
                profile.steps[usize::from(attack.frame).min(profile.steps.len() - 1)];
            self.a.stride.moving = false;
        }
        Ok(())
    }
}
///One controller callback; all selected operations and placements finish now.
pub(super) fn advance(
    mut a: Actor<'_>,
    s: Services<'_>,
    inputs: &mut GrappleEnemyInputs<'_, '_>,
    grapple: &mut PlayerGrapple,
) -> Result<bool, String> {
    if a.character == CharacterId::Hawk || a.stride.reaction.is_some() {
        return Ok(false);
    }
    let kind = a
        .character
        .player_source_kind()
        .ok_or("selected hold actor identity absent")?;
    if s.motion.player_character().index() != kind as usize {
        return Err("selected holder motion identity differs".into());
    }
    let active = a.fighter.attack.and_then(|v| slot(v.clip, s.motion));
    let completed = a.stride.completed_attack.and_then(|v| slot(v, s.motion));
    let holding = linked(grapple,a.owner)
        && grapple.active_for(a.owner)
            .is_some_and(|p| p.phase == GrapplePhase::Holding);
    if !holding && active.is_none() && completed.is_none() {
        return Ok(false);
    }
    let victim = grapple.active_for(a.owner).map(|p| p.slot);
    let current = active.or(completed).unwrap_or(0x4a);
    if a.character == CharacterId::Mace && matches!(current, 0x13..=0x17) {
        return selected_hold_adapter::mace_combo(
            a.owner,a.character,
            a.intent,
            s.motion,
            a.fighter,
            a.body,
            a.stride,
            a.heading.index,
            false,
            s.math,
            s.dt,
            a.contacts,
            a.carry,
            a.completion,
            grapple,
            s.tick,
        );
    }
    //A9 alone overrides the source linked-action turn lock. No nearby aim occurs
    //while7A is present; only the verified digital turn is performed here.
    if current == 0xa9 {
        a.heading.advance(a.intent.movement, s.camera, 0xa9);
        a.fighter.facing = enemy_steering::facing(a.heading.index);
    }
    let mut world = World {
        a,
        s,
        inputs,
        grapple,
        victim,
        current,
        selected_holder: false,
    };
    if current == 0x4a && active.is_none() && completed.is_none() {
        let facing = world
            .a
            .heading
            .carried_facing(world.a.intent.movement, world.s.camera);
        let input = choice::Input {
            front: facing.front,
            rear: facing.rear,
            release: world.a.intent.contextual_buffered(world.s.tick),
            jump: world.a.intent.queued_jump,
            punch: punch(&world.a, &world.s),
            kick: world.a.intent.secondary_buffered(world.s.tick),
        };
        let plan = player_hold_capabilities::holding(
            world.s.art,
            world.s.motion,
            world.a.character,
            input,
            true,
        )?;
        for op in plan.operations {
            world.operation(op)?;
        }
        if world.a.fighter.attack.is_none() {
            world.a.body.velocity = Vec2::ZERO;
            world.a.stride.moving = false;
        }
        return Ok(true);
    }
    let alive = if let Ok((entity, _)) = world.victim() {
        world
            .inputs
            .nearby
            .get(entity)
            .map(|(_, _, f, ..)| f.health > 0)
            .unwrap_or(false)
    } else {
        false
    };
    let forced=player_action_completion::requested(world.a.completion,i32::from(current));
    let state = follow::State {
        action: current,
        exhausted: completed.is_some()||forced,
        linked: linked(world.grapple,world.a.owner),
        victim_alive: alive,
        punch: punch(&world.a, &world.s),
        kick: world.a.intent.secondary_buffered(world.s.tick),
        repeats: world.grapple.active_for(world.a.owner).map_or(0, |p| p.completed_repeats),
    };
    if let Some(ops) = follow::advance(state)? {
        for op in ops {
            world.follow(op)?;
        }
        world.move_active()?;
        return Ok(true);
    }
    if completed.is_some()||forced {
        if current == 0xb3 && kind == 1 {
            world.a.heading.index = world.a.heading.index.wrapping_sub(0x200) & 0x7ff;
            world.a.fighter.facing = enemy_steering::facing(world.a.heading.index);
        }
        world.select_holder(0x45)?;
        return Ok(true);
    }
    world.move_active()?;
    Ok(true)
}

//! The PC free-item, missile and grenade scans all address player slots 0 and
//! 1. Capture identities and selector inputs at this item's turn in the pool.
//! Damage, hands, contacts and feedback always write to the live owners.
use super::*;
use crate::{
    damage::FighterStats,
    game::{PlayerSlot, player_grapple::PlayerGrapple},
    player_life::PlayerLives,
};

#[derive(Clone, Copy, Debug)]
pub(super) struct Row {
    pub entity: Entity,
    pub seat: PlayerSlot,
    pub actor: FreeItemActor,
    pub stats: FighterStats,
    pub heading: u16,
    pub root: i32,
    pub height: i32,
}

#[derive(Default)]
pub(super) struct Roster([Option<Row>; 2]);

impl Roster {
    pub fn project(
        players: &PlayerActors,
        ids: &Query<&ActorSlot, With<Player>>,
        projections: &PlayerProjection,
        motion: &crate::character_pose::PoseMotionParams,
        art: &CharacterAssets,
        run: &StageRun,
        items: &WorldItems,
        grapple: &PlayerGrapple,
        lives: &PlayerLives,
    ) -> Result<Self, String> {
        let mut roster = Self::default();
        for (entity, fighter, body, heading, stride, equipment, visual) in players.iter() {
            let slot = *ids.get(entity).map_err(|_| "Item player lacks a slot")?;
            let seat = PlayerSlot::new(slot.0)?;
            let (character, elevation, grace) = projections
                .get(entity)
                .map_err(|_| "Item player lacks identity, elevation or contact grace")?;
            let kind = character
                .player_source_kind()
                .ok_or("Unsupported item player identity")?;
            let action = crate::game::player_held_victim_action_for_owner(
                seat, *character, fighter, stride, equipment, grapple, art, items,
            )?;
            let selected_motion = motion
                .for_actor(true, slot, *character)
                .map_err(|error| format!("Item player motion: {error:?}"))?;
            let pose = crate::character_pose::select_simulation_pose(
                art,
                selected_motion,
                run,
                items,
                grapple,
                slot,
                *character,
                fighter,
                body,
                Some(stride),
                Some(equipment),
                None,
                None,
                None,
                None,
                None,
                None,
                visual,
            );
            let root = pose_root_y(art, *character, &pose)?;
            let height = elevation.source_fixed();
            let actor = FreeItemActor {
                slot: slot.0,
                kind: crate::game::actor_presence::projected_kind(slot, true, kind, Some(lives))?,
                action,
                grace: grace.remaining() as i16,
                health: fighter.health as i16,
                position: [body.source_position.x, body.source_position.z],
                vertical_sum: height.wrapping_add(root),
                loaded: true,
            };
            let row = Row {
                entity,
                seat,
                actor,
                stats: fighter.stats,
                heading: heading.index,
                root,
                height,
            };
            if roster.0[seat.index()].replace(row).is_some() {
                return Err(format!("Two players claim item slot {}", slot.0));
            }
        }
        if roster.0[0].is_none() {
            return Err("Item dispatch has no primary player".into());
        }
        Ok(roster)
    }

    pub fn iter(&self) -> impl Iterator<Item = Row> + '_ {
        self.0.iter().flatten().copied()
    }

    pub fn get(&self, index: usize) -> Option<Row> {
        self.0.get(index).copied().flatten()
    }

    pub fn owner(&self, index: i16) -> Option<Row> {
        self.get(usize::try_from(index).ok()?)
    }
}

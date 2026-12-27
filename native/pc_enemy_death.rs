//! First-level enemy death bookkeeping from FFORCE.EXE `00438ef0`.
//!
//! The same cleanup sequence is in the lethal hit paths of `0043a8f0` and
//! `00439a60`. `00433780` calls `00438ef0` for a suit with health <= 0.
//! The returned events stand for other original functions; their internal
//! inventory and score-display effects are outside this bounded translation.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActorDeathState {
    pub health: i16,         // actor+0x42
    pub death_ticks: i8,     // actor+0x77
    pub carried_actor: i8,   // actor+0x78
    pub carrying_actor: i8,  // actor+0x7a
    pub action_7d: i8,       // actor+0x7d
    pub action_7e: i8,       // actor+0x7e
    pub score_owner: i8,     // actor+0x81
    pub character_type: i16, // actor+0x34
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeathEvent {
    ClearOwnedObject(usize), // 00408d10
    ClearInventory(usize),   // 00432330
    RefreshScore(usize),     // 0044a930
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeathBookkeeping {
    pub actors: [ActorDeathState; 8],
    pub remaining_enemies: i32,  // 00c5a6e4
    pub player_scores: [i32; 2], // 00c6bf10
}

impl Default for DeathBookkeeping {
    fn default() -> Self {
        Self {
            actors: [ActorDeathState::default(); 8],
            remaining_enemies: 0,
            player_scores: [0; 2],
        }
    }
}

/// Translate `00438ef0` for actor slots 0..7. The caller supplies the score
/// value from the original `00c744c0[character_type]` table.
pub fn enter_death(
    world: &mut DeathBookkeeping,
    actor_index: usize,
    score_value: i32,
) -> Result<Vec<DeathEvent>, &'static str> {
    if actor_index >= world.actors.len() {
        return Err("actor slot outside PC active array");
    }
    let previous_ticks = world.actors[actor_index].death_ticks;
    world.actors[actor_index].health = 0;
    if previous_ticks != 0 {
        return Ok(Vec::new());
    }

    let mut events = vec![
        DeathEvent::ClearOwnedObject(actor_index),
        DeathEvent::ClearInventory(actor_index),
    ];
    world.actors[actor_index].action_7e = -1;
    world.actors[actor_index].action_7d = -1;

    if actor_index > 1 {
        world.remaining_enemies = world.remaining_enemies.wrapping_sub(1);
        let owner = world.actors[actor_index].score_owner;
        if owner == 0 || owner == 1 {
            let index = owner as usize;
            world.player_scores[index] = world.player_scores[index].wrapping_add(score_value);
            events.push(DeathEvent::RefreshScore(index));
        }
        let carried = world.actors[actor_index].carried_actor;
        world.actors[actor_index].carried_actor = -1;
        world.actors[actor_index].death_ticks = 1;
        if carried != -1 {
            let index = carried as usize;
            if index >= world.actors.len() {
                return Err("linked actor outside PC active array");
            }
            world.actors[index].carrying_actor = -1;
        }
    }
    Ok(events)
}

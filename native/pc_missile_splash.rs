//! Explosive contact target selection and ordered actor requests from PC 0040f400.
//! Damage, inventory release, and animation changes are applied by the host.

use crate::pc_collision_math::{angle_and_distance, approximate_distance};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SplashActor {
    pub kind: i16,
    pub action: i32,
    pub health: i16,
    pub projectile_immunity: i16,
    pub position: [i32; 2],
}

impl SplashActor {
    pub const EMPTY: Self = Self {
        kind: -1,
        action: 0,
        health: 0,
        projectile_immunity: 0,
        position: [0, 0],
    };
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SplashRequest {
    Damage { owner: i16, victim: usize, amount: i32 },
    /// Source `0043c520` derives damage from the model's data table.
    DamageFromModel { owner: i16, victim: usize, model_id: i32 },
    HitAccounting { owner: i16, victim: usize },
    FaceAway { victim: usize, heading: u16 },
    ReleaseHands { victim: usize },
    Fall { victim: usize, source_slot: i32 },
    PostReaction { victim: usize },
}

/// `0040f400` scans all eight actor slots, in order. The ordinary rocket
/// (`0x23c`) uses radius 512 and damage -160; the guided rocket (`0x23e`)
/// uses radius 256 and damage -120. Model `0x203` uses radius 256 and asks
/// `0043c520` to determine damage. Vulkan blast0x25c uses radius512 and
/// that same model-derived damage path. The bullet-model branch has distinct
/// effects and remains outside this translation.
pub fn splash_contacts(
    exe: &[u8],
    model_id: i32,
    impact: [i32; 2],
    owner: i16,
    actors: &[SplashActor; 8],
) -> Result<Vec<SplashRequest>, String> {
    let (radius, damage) = match model_id {
        0x23c => (0x200, Some(-160)),
        0x23e => (0x100, Some(-120)),
        0x203 => (0x100, None),
        0x25c => (0x200, None),
        _ => return Err(format!("0040f400 splash contacts cannot use model {model_id:#x}")),
    };
    let mut requests = Vec::new();
    for (victim, actor) in actors.iter().enumerate() {
        if victim == owner as usize
            || actor.projectile_immunity != 0
            || matches!(actor.kind, -1 | 0x11 | 0x33)
            || actor.position == impact
            || matches!(actor.action, 0xcd | 0xcb)
            || actor.health <= 0
        {
            continue;
        }
        let distance = approximate_distance(
            impact[0] >> 16, impact[1] >> 16,
            actor.position[0] >> 16, actor.position[1] >> 16,
        );
        if distance >= radius {
            continue;
        }
        let bearing = angle_and_distance(
            exe,
            impact[0] >> 16, impact[1] >> 16,
            actor.position[0] >> 16, actor.position[1] >> 16,
        )?.angle_index as u16;
        requests.push(match damage {
            Some(amount) => SplashRequest::Damage { owner, victim, amount },
            None => SplashRequest::DamageFromModel { owner, victim, model_id },
        });
        requests.extend([
            SplashRequest::HitAccounting { owner, victim },
            SplashRequest::FaceAway { victim, heading: bearing ^ 0x400 },
            SplashRequest::ReleaseHands { victim },
            SplashRequest::Fall { victim, source_slot: 0x93 },
            SplashRequest::PostReaction { victim },
        ]);
    }
    Ok(requests)
}

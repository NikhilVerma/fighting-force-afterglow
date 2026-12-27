//! Persistent four-fighter state for the PC Stage FE scheduler at `0042ec10`.
//!
//! This is the live `00c6a500` actor and `00c68a40` pose boundary. The
//! renderer copies these rows and `00444540 -> 00427180` then writes joint
//! coordinates into the *copied* poses. Those draw-time coordinates are not
//! actor simulation state.

use crate::pc_actor_animation::{bind_pc_slots, ActorAnimationState, AnimationBinding};
use crate::pc_assets::{AnimationClip, animation_clips, record};
use crate::pc_collision_math::{cos, sin};
use crate::pc_frontend_scene_catalog::frontend_loads;

pub const MENU_ACTORS: usize = 4;
pub const PC_ACTOR_ROWS: usize = 8;
pub const MENU_ACTOR_BYTES: usize = 0xf4;
pub const MENU_POSE_BYTES: usize = 0x238;
const STANDBY_SLOT: u16 = 0x45;
const KIND_BY_MENU_ROW: [i16; MENU_ACTORS] = [3, 0, 1, 2];

fn put_i32(row: &mut [u8], at: usize, value: i32) {
    row[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn put_i16(row: &mut [u8], at: usize, value: i16) {
    row[at..at + 2].copy_from_slice(&value.to_le_bytes());
}

fn read_i32(row: &[u8], at: usize) -> i32 {
    i32::from_le_bytes(row[at..at + 4].try_into().unwrap())
}

struct FighterClip {
    clips: Vec<AnimationClip>,
    bindings: Vec<AnimationBinding>,
    standby_binding: usize,
    bones: usize,
}

impl FighterClip {
    fn standby(&self) -> (&AnimationClip, u16) {
        let binding = &self.bindings[self.standby_binding];
        (&self.clips[binding.clip_index], binding.metadata_flags)
    }
}

/// One persistent actor-state machine. `advance` corresponds to the four
/// `00438670` calls inside each visible `0042ec10` loop iteration.
pub struct FrontActorRuntime {
    actors: [[u8; MENU_ACTOR_BYTES]; PC_ACTOR_ROWS],
    poses: [[u8; MENU_POSE_BYTES]; PC_ACTOR_ROWS],
    animations: [ActorAnimationState; MENU_ACTORS],
    resources: [FighterClip; MENU_ACTORS],
    frame: u32,
}

impl FrontActorRuntime {
    /// Apply `0042ec10`'s zero, `004406d0`/`0043fe90` actor initialization,
    /// STBY1 resource binding, and trigonometric ring placement. Source ADT
    /// and sine/cosine words come from the supplied PC files.
    pub fn from_pc_assets(exe: &[u8], models_fe_wad: &[u8]) -> Result<Self, String> {
        Self::from_pc_assets_after_stage(exe, models_fe_wad, 0)
    }

    /// `00432680` runs before Stage FE changes the stage global to 0x1a;
    /// its starting RGB depends on the stage that entered the menu.
    pub fn from_pc_assets_after_stage(
        exe: &[u8], models_fe_wad: &[u8], previous_stage: u32,
    ) -> Result<Self, String> {
        let mut resources = Vec::with_capacity(MENU_ACTORS);
        for load in &frontend_loads()?.fighters {
            let (name, ach_name) = (load.adt, load.ach);
            let adt = record(models_fe_wad, name)?;
            let ach = record(models_fe_wad, ach_name)?;
            let bones = u32::from_le_bytes(ach.get(24..28)
                .ok_or("short Stage FE ACH bone count")?.try_into().unwrap()) as usize;
            if bones == 0 || 0x118 + bones * 6 > MENU_POSE_BYTES {
                return Err(format!("{ach_name} bone count exceeds PC pose row"));
            }
            let clips = animation_clips(adt, bones)?;
            let bindings = bind_pc_slots(exe, &clips)?;
            let standby_binding = bindings.iter().position(|row| row.slot == STANDBY_SLOT)
                .ok_or_else(|| format!("{name} lacks PC STBY1 slot"))?;
            if clips[bindings[standby_binding].clip_index].name != "STBY1" {
                return Err(format!("{name} slot 0x45 is not STBY1"));
            }
            resources.push(FighterClip { clips, bindings, standby_binding, bones });
        }
        let resources: [FighterClip; MENU_ACTORS] = resources.try_into()
            .map_err(|_| "expected four Stage FE ADT records")?;
        let mut actors = [[0; MENU_ACTOR_BYTES]; PC_ACTOR_ROWS];
        let poses = [[0; MENU_POSE_BYTES]; PC_ACTOR_ROWS];
        let mut animations = std::array::from_fn(|_| ActorAnimationState {
            slot: -1, next_frame: -1, roots: [0; 3], events: 0,
            field_20: 0, field_52: 0, field_54: 0,
        });
        // `0043fe90` resets all eight rows after `004406d0` sets health;
        // `0042ec10` then populates only the first four with menu fighters.
        let initial_tint = if matches!(previous_stage,
            0 | 8 | 9 | 10 | 11 | 12 | 13 | 16 | 19 | 21 | 22 | 24) {
            0xd0
        } else { 0 };
        for (slot, actor) in actors.iter_mut().enumerate() {
            for at in [0x42, 0x44, 0x46] { put_i16(actor, at, 0x17c); }
            put_i16(actor, 0x48, 0x180);
            put_i32(actor, 0x04, -1);
            put_i32(actor, 0x0c, STANDBY_SLOT as i32);
            if slot >= 2 { put_i16(actor, 0x34, -1); }
            put_i16(actor, 0x58, -1);
            actor[0x74] = 0xff;
            actor[0x78] = 0xff;
            actor[0x7a] = 0xff;
            actor[0x7d] = 0xff;
            actor[0x7e] = 0xff;
            actor[0x9d..0xa0].fill(initial_tint);
        }
        for slot in 0..MENU_ACTORS {
            let actor = &mut actors[slot];
            let kind = KIND_BY_MENU_ROW[slot];
            let heading = ((slot as i32 * 0x80 - 0xc0) & 0x7ff) as i16;
            let s = sin(exe, heading as usize)?;
            let c = cos(exe, heading as usize)?;
            // `0042ec10` writes these as signed 16.16 world coordinates.
            put_i32(actor, 0x28, s.wrapping_shl(10));
            put_i32(actor, 0x30, (-0x34000_i32).wrapping_sub(c).wrapping_mul(0x400));
            put_i16(actor, 0x34, kind);
            put_i16(actor, 0x38, heading);
            put_i16(actor, 0x3a, 0);
            put_i32(actor, 0x3c, (heading as i32) << 16);
            // `004406d0` writes the new-game health and `0043fe90` marks
            // ordinary actor slots. The opaque PC allocator pointer at +0
            // is deliberately left unset in this native representation.
            let (clip, flags) = resources[kind as usize].standby();
            animations[slot].select_common(Some(clip), STANDBY_SLOT as i32, flags, kind)?;
            Self::write_animation(actor, &animations[slot]);
        }
        Ok(Self { actors, poses, animations, resources, frame: 0 })
    }

    fn write_animation(actor: &mut [u8; MENU_ACTOR_BYTES], state: &ActorAnimationState) {
        put_i32(actor, 0x04, state.next_frame);
        put_i32(actor, 0x0c, state.slot);
        for (index, root) in state.roots.iter().enumerate() {
            put_i32(actor, 0x10 + index * 4, *root);
        }
        put_i32(actor, 0x1c, state.events);
        put_i32(actor, 0x20, state.field_20);
        put_i16(actor, 0x52, state.field_52);
        put_i16(actor, 0x54, state.field_54);
    }

    /// Advance each actor once. The actor's `+0x20` displacement uses the
    /// previous decoded root Z, because `00438670` saves that word before
    /// calling `004488f0`; the newly decoded root applies on the next tick.
    pub fn advance(&mut self) -> Result<(), String> {
        for slot in 0..MENU_ACTORS {
            let kind = KIND_BY_MENU_ROW[slot] as usize;
            let (clip, flags) = self.resources[kind].standby();
            let state = &mut self.animations[slot];
            if state.next_frame == -1 {
                state.select_common(Some(clip), STANDBY_SLOT as i32, flags, kind as i16)?;
            }
            let previous_root_z = state.roots[2];
            let frame = state.advance(Some(clip))?
                .ok_or("Stage FE STBY1 frame absent")?;
            if frame.angles.len() != self.resources[kind].bones {
                return Err("Stage FE ADT frame does not match ACH bone count".into());
            }
            // Slot 0x45 is in the `00438670` branch that accumulates +0x20
            // and retains the four source ring positions.
            state.field_20 = state.field_20.wrapping_add(previous_root_z);
            Self::write_animation(&mut self.actors[slot], state);
            for (bone, triple) in frame.angles.iter().enumerate() {
                for (axis, value) in triple.iter().enumerate() {
                    put_i16(&mut self.poses[slot], 0x118 + bone * 6 + axis * 2, *value);
                }
            }
        }
        self.frame = self.frame.wrapping_add(1);
        Ok(())
    }

    pub fn frame(&self) -> u32 { self.frame }
    pub fn actors(&self) -> &[[u8; MENU_ACTOR_BYTES]; PC_ACTOR_ROWS] { &self.actors }
    pub fn poses(&self) -> &[[u8; MENU_POSE_BYTES]; PC_ACTOR_ROWS] { &self.poses }

    /// The original render copy and selection-focus code read actor XYZ.
    pub fn positions_xz(&self) -> [[i32; 2]; MENU_ACTORS] {
        std::array::from_fn(|slot| {
            [read_i32(&self.actors[slot], 0x28), read_i32(&self.actors[slot], 0x30)]
        })
    }
}

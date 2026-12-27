//! Single native decoder cursor per intro actor; outer scene owns timeline time.
use super::cinematic_track::CameraSample;
use super::intro_c1_actor_assets::{IntroActorAssets, IntroActorBank};
use fighting_force_pc_core::{
    pc_actor_animation::ActorAnimationState, pc_collision_math, pc_pose_joints,
    pc_scene_matrix::SceneMatrix,
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct IntroActorState {
    pub kind: u8,
    pub position: [i32; 3],
    pub heading: u16,
    pub color: [i8; 3],
    pub root_word: i32,
    #[serde(with = "AnimationSnapshot")]
    animation: ActorAnimationState,
    ///Retained decoded pose cache identity, never a second advancing clock.
    #[serde(deserialize_with = "required_option")]
    displayed_frame: Option<u16>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct IntroActors {
    pub players: Vec<IntroActorState>,
}
///Source entry preserves these prior actor/pose channels; caller supplies them.
///The C1 initializer itself replaces X/Z and forces frame=-1, not worldY/colors.
pub(crate) struct IntroActorSeed {
    pub kind: u8,
    pub y: i32,
    pub animation: ActorAnimationState,
    pub heading: u16,
    pub root_word: i32,
    pub color: [i8; 3],
}
pub(crate) struct IntroActorRenderSnapshot {
    pub kind: u8,
    pub color: [i8; 3],
    pub frame: u16,
    pub position: [i32; 3],
    pub roots: [i32; 3],
    pub local_forward: i32,
    pub root_word: i32,
    pub character_matrix: SceneMatrix,
    pub shadow_matrix: SceneMatrix,
    pub pose: [u8; pc_pose_joints::POSE_BYTES],
}
impl IntroActors {
    pub(crate) fn prepare(
        seeds: Vec<IntroActorSeed>,
        assets: &IntroActorAssets,
    ) -> Result<Self, String> {
        if seeds.is_empty() || seeds.len() > 2 {
            return Err("C1 selected player count outside1..2".into());
        }
        let xz = [
            [0xfa000000u32 as i32, 0xf2680000u32 as i32],
            [0xfa180000u32 as i32, 0xf1b00000u32 as i32],
        ];
        let mut players = Vec::new();
        for (slot, seed) in seeds.into_iter().enumerate() {
            assets.bank(seed.kind)?;
            let mut animation = seed.animation;
            animation.next_frame = -1;
            players.push(IntroActorState {
                kind: seed.kind,
                position: [xz[slot][0], seed.y, xz[slot][1]],
                heading: seed.heading,
                color: seed.color,
                root_word: seed.root_word,
                animation,
                displayed_frame: None,
            });
        }
        Ok(Self { players })
    }
    ///Called exactly once after441720's timeline tick increment. No input controller.
    ///43B000 precedes44C950; retain their separate calls even at clip exhaustion.
    pub(crate) fn step(
        &mut self,
        assets: &IntroActorAssets,
        exe: &[u8],
        draw_frame: i32,
        camera: CameraSample,
    ) -> Result<Vec<IntroActorRenderSnapshot>, String> {
        if !(1..=550).contains(&draw_frame) {
            return Err("C1 actor draw frame outside1..550".into());
        }
        //Preflight all banks before any source actor mutates.
        for player in &self.players {
            assets.bank(player.kind)?;
        }
        for player in &mut self.players {
            let target = if player.animation.slot == 0x45 {
                pc_collision_math::sin(exe, ((draw_frame as usize) & 0x7f) * 16)? >> 6
            } else {
                0
            };
            let old = i32::from((player.root_word as i16).wrapping_shl(4) >> 4);
            player.root_word = old.wrapping_add(target.wrapping_sub(old) >> 3) & 0xffe;
            player.advance(assets.bank(player.kind)?)?;
        }
        if draw_frame <= 400 {
            return Ok(Vec::new());
        }
        let mut snapshots = Vec::with_capacity(self.players.len());
        for player in &mut self.players {
            let bank = assets.bank(player.kind)?;
            player.heading = 0x200;
            if player.animation.next_frame == -1 {
                player.animation.select_common_with_stage(
                    Some(&bank.idle),
                    0x45,
                    bank.metadata,
                    i16::from(player.kind),
                    Some(27),
                )?;
            }
            player.advance(bank)?;
            snapshots.push(player.render_snapshot(bank, exe, camera)?);
        }
        Ok(snapshots)
    }
}
impl IntroActorState {
    fn advance(&mut self, bank: &IntroActorBank) -> Result<(), String> {
        if self.animation.next_frame == -1 {
            return Ok(());
        }
        if self.animation.slot != 0x45 || bank.metadata != 1 {
            return Err("C1 actor has unsupported selected action".into());
        }
        let frame =
            u16::try_from(self.animation.next_frame).map_err(|_| "invalid C1 decoder frame")?;
        let previous_forward = self.animation.roots[2];
        self.animation.advance_raw(Some(&bank.idle))?;
        //438670 saves +18 before decode; metadata1 accumulates that OLD root.
        self.animation.field_20 = self.animation.field_20.wrapping_add(previous_forward);
        self.displayed_frame = Some(frame);
        Ok(())
    }
    fn render_snapshot(
        &self,
        bank: &IntroActorBank,
        exe: &[u8],
        camera: CameraSample,
    ) -> Result<IntroActorRenderSnapshot, String> {
        let frame = self
            .displayed_frame
            .ok_or("visible C1 actor has no decoded pose")?;
        let angles = &bank
            .idle
            .frames
            .get(usize::from(frame))
            .ok_or("C1 retained pose frame outside source bank")?
            .angles;
        let mut base = SceneMatrix::identity();
        base.rotate_x(exe, i32::from(camera.pitch))?;
        base.rotate_y(exe, i32::from(camera.yaw))?;
        let mut character = base;
        let height =
            fighting_force_pc_core::pc_character_model_origin::origin_y_fixed(u16::from(self.kind));
        character.translate([
            self.position[0].wrapping_sub(camera.position[0]),
            height
                .wrapping_add(self.position[1])
                .wrapping_sub(camera.position[1]),
            self.position[2].wrapping_sub(camera.position[2]),
        ]);
        character.rotate_y(exe, 0x8000 - i32::from(self.heading) * 32)?;
        character.translate([0, self.animation.roots[0], self.animation.field_20]);
        let pose = pc_pose_joints::pose_from_render_matrix_game(
            exe,
            &bank.ach,
            self.root_word,
            angles,
            character.0,
        )?;
        let mut shadow = base;
        shadow.translate([
            self.position[0].wrapping_sub(camera.position[0]),
            camera.position[1].wrapping_neg(),
            self.position[2].wrapping_sub(camera.position[2]),
        ]);
        shadow.rotate_x(exe, 0x8000)?;
        shadow.rotate_y(exe, i32::from(self.heading) * 32)?;
        Ok(IntroActorRenderSnapshot {
            kind: self.kind,
            color: self.color,
            frame,
            position: self.position,
            roots: self.animation.roots,
            local_forward: self.animation.field_20,
            root_word: self.root_word,
            character_matrix: character,
            shadow_matrix: shadow,
            pose,
        })
    }
}
fn required_option<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}
#[derive(Serialize, Deserialize)]
#[serde(remote = "ActorAnimationState", deny_unknown_fields)]
struct AnimationSnapshot {
    slot: i32,
    next_frame: i32,
    roots: [i32; 3],
    events: i32,
    field_20: i32,
    field_52: i16,
    field_54: i16,
}



impl IntroActors {
    ///Read-only admission at a quiescent outer-host frame boundary. This accepts
    ///no clock or decoder restart and performs no RNG/selection/advance.
    pub(crate) fn validate_snapshot(
        &self,
        assets: &IntroActorAssets,
        completed_draw_frame: Option<u16>,
        active_kinds: &[u8],
    ) -> Result<(), String> {
        if !(1..=2).contains(&active_kinds.len()) || self.players.len() != active_kinds.len() {
            return Err("C1 saved selected player count differs from source context".into());
        }
        if completed_draw_frame.is_some_and(|f| !(1..=550).contains(&f)) {
            return Err("C1 saved frame association outside source duration".into());
        }
        for (slot, (player, &kind)) in self.players.iter().zip(active_kinds).enumerate() {
            if player.kind != kind || kind > 3 {
                return Err("C1 saved player identity differs from prepared source context".into());
            }
            let bank = assets.bank(kind)?;
            let len = bank.idle.frames.len();
            let expected_xz = [
                [0xfa000000u32 as i32, 0xf2680000u32 as i32],
                [0xfa180000u32 as i32, 0xf1b00000u32 as i32],
            ][slot];
            if [player.position[0], player.position[2]] != expected_xz {
                return Err("C1 saved player placement differs from source entry".into());
            }
            if completed_draw_frame.is_some()
                && (!(0..=0xffe).contains(&player.root_word) || player.root_word & 1 != 0)
            {
                return Err("C1 saved root accumulator violates completed normal pass".into());
            }
            let visible = completed_draw_frame.is_some_and(|f| f > 400);
            if !visible {
                if player.animation.next_frame != -1 || player.displayed_frame.is_some() {
                    return Err("C1 hidden actor has fabricated decoded pose/active decoder".into());
                }
                continue;
            }
            let frame = usize::from(
                player
                    .displayed_frame
                    .ok_or("visible C1 saved actor lacks retained pose")?,
            );
            if len == 0 {
                return Err("prepared C1 idle bank has no frames".into());
            }
            //401 decodes0 once; later source normal+draw passes decode twice.
            //Odd clips exhaust in the late pass, even clips exhaust normally
            //then reselect0 in that same late pass: both periodceil(len/2).
            let draw = usize::from(completed_draw_frame.expect("visible frame checked"));
            let expected_frame = 2 * ((draw - 401) % len.div_ceil(2));
            if frame != expected_frame {
                return Err(
                    "saved C1 decoded pose is inconsistent with shared completed frame".into(),
                );
            }
            let decoded = bank
                .idle
                .frames
                .get(frame)
                .ok_or("saved C1 displayed frame outside actual bank")?;
            let next = if frame + 1 == len {
                -1
            } else {
                (frame + 1) as i32
            };
            let forward = bank.idle.frames[..frame]
                .iter()
                .fold(bank.idle.selection_preload[1], |sum, f| {
                    sum.wrapping_add(f.root[2])
                });
            if bank.metadata != 1
                || player.animation.slot != 0x45
                || player.animation.next_frame != next
                || player.animation.roots != decoded.root
                || player.animation.events != i32::from(decoded.events as i16)
                || player.animation.field_20 != forward
                || player.animation.field_52 != 0
                || player.animation.field_54 != 0
                || player.heading != 0x200
            {
                return Err("saved C1 decoder/retained pose differs from actual idle bank".into());
            }
        }
        Ok(())
    }
}


impl IntroActors {
    ///Recreate the retained publication pose without decoding, RNG or clock writes.
    pub(crate) fn render_current(
        &self,
        assets: &IntroActorAssets,
        exe: &[u8],
        draw_frame: i32,
        camera: CameraSample,
    ) -> Result<Vec<IntroActorRenderSnapshot>, String> {
        if !(1..=550).contains(&draw_frame) {
            return Err("C1 restored draw frame outside authored scene".into());
        }
        if draw_frame <= 400 {
            return Ok(Vec::new());
        }
        self.players
            .iter()
            .map(|p| p.render_snapshot(assets.bank(p.kind)?, exe, camera))
            .collect()
    }
}

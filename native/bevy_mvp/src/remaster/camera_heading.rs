//! Stage camera state shared by player control, combat points, and the view.
//! The PC's fixed-point camera calculations stay inside the content boundary.
use super::stage_flow::{StageRun, StageSection};
use super::world_collision::FixedPoint;
use crate::stage_catalog::StageId;
use bevy::prelude::*;
use fighting_force_pc_core::{
    pc_camera::{CameraSmoothingState, CameraTargets},
    pc_camera_target::CameraActor,
    pc_stage_camera::{StageCameraFrame, StageCameraPlayer, StageCameraState},
    pc_stage41_camera::{self, SubwayCameraContext},
};
use std::path::Path;

#[path="camera_player_input.rs"]
mod player_input;
pub(crate) use player_input::{CameraPlayers,CameraPlayerRows};

const FIXED_PER_METRE: f64 = 256.0 * 65536.0;

fn fixed(value: f32) -> i32 {
    (f64::from(value) * FIXED_PER_METRE).round() as i32
}

#[derive(Clone, Copy)]
pub struct CameraSubject {
    pub slot: u8,
    pub kind: i16,
    pub health: i32,
    pub position: FixedPoint,
}

#[derive(Clone, Copy)]
pub struct CameraPose {
    pub offset: [i32; 3],
    pub yaw: i16,
    pub pitch: i16,
}

#[derive(Resource)]
pub struct CameraHeading {
    pub current: i16,
    pub distance_input: bool,
    stage: CameraStage,
    state: StageCameraState,
    executable: Vec<u8>,
    stage33a_effects: fighting_force_pc_core::pc_stage33a_camera::CameraEffects,
    boss_anchor: FixedPoint,
}

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraSaveState {
    current: i16,
    distance_input: bool,
    #[serde(with = "checkpoint::StageState")]
    state: StageCameraState,
    #[serde(with = "checkpoint::Effects")]
    stage33a_effects: fighting_force_pc_core::pc_stage33a_camera::CameraEffects,
    #[serde(with = "checkpoint::Anchor")]
    boss_anchor: FixedPoint,
}

#[derive(Clone, Copy)]
enum CameraStage {
    Stage11,
    Stage12,
    Stage13,
    Stage14,
    Stage15,
    Stage21,
    Stage22,
    Stage31,
    Stage32(fighting_force_pc_core::pc_stage32_camera::Branch),
    Stage33,
    Stage33A,
    Stage41,
    Stage51,
    Stage65,
    Stage61,
    Stage62,
    Stage63,
    Stage64,
    Stage71,
    Stage72,
    Boss(fighting_force_pc_core::pc_boss_stage_camera::BossArena),
}

impl CameraHeading {
    /// The PC branch overlay refreshes player focus and the shared angle
    /// distance cache. Its input is focus, not the smoothed camera position.
    pub(crate) fn stage22_route_selection(
        &mut self, players: &fighting_force_pc_core::pc_stage_control::PlayerGate,
    ) -> Result<u8, String> {
        // 449AD0 invokes 4042F0 again at the junction, before the normal
        // camera update. Choose from the living pair's focus, even if P1 died.
        let [(x1, z1), (x2, z2)] = players.positions;
        self.state.focus = fighting_force_pc_core::pc_camera::select_focus(
            self.state.focus, players.health[0] > 0,
            players.player_count == 2 && players.health[1] > 0,
            x1, z1, x2, z2,
        );
        let angle = fighting_force_pc_core::pc_collision_math::enemy_angle_and_distance(
            &self.executable, -0x600, 0x200,
            self.state.focus.x >> 16, self.state.focus.z.wrapping_neg() >> 16,
        )?;
        self.state.last_angle_distance = angle.approximate_distance;
        Ok(fighting_force_pc_core::pc_stage_progression::stage22_route_for_view_angle(
            angle.angle_u16 as i16,
        ))
    }

    /// Source446A80 uses the same actual heading and EXE sine table.
    pub(crate) fn advance_aircraft_sky_scroll(&self,scroll:i32)->Result<i32,String> {
        fighting_force_pc_core::pc_sky_recipe::aircraft_scroll_step(&self.executable,scroll,self.pose().yaw)
    }

    ///Read-only source tracking state for issue reports; no camera policy.
    pub(crate) fn diagnostic_state(&self)->serde_json::Value {
        serde_json::json!({"nearby_mask":self.state.nearby_mask,"nearby_hold":self.state.nearby_hold,
            "target_y":self.state.targets.y,"target_pitch":self.state.targets.pitch,
            "smoothed_yaw":self.state.smooth.heading,"smoothed_pitch":self.state.smooth.pitch})
    }

    pub fn save_state(&self) -> CameraSaveState {
        CameraSaveState {
            current: self.current,
            distance_input: self.distance_input,
            state: self.state,
            stage33a_effects: self.stage33a_effects,
            boss_anchor: self.boss_anchor,
        }
    }

    pub fn load_state(&mut self, saved: CameraSaveState) {
        self.current = saved.current;
        self.distance_input = saved.distance_input;
        self.state = saved.state;
        self.stage33a_effects = saved.stage33a_effects;
        self.boss_anchor = saved.boss_anchor;
    }

    pub fn from_pc(root: &Path, initial: i16, player_start: Vec2) -> Result<Self, String> {
        Self::from_stage(root, &StageId::parse("11")?, initial, player_start)
    }

    pub fn from_stage(
        root: &Path,
        stage: &StageId,
        initial: i16,
        player_start: Vec2,
    ) -> Result<Self, String> {
        let stage = match stage.as_str() {
            "11" => CameraStage::Stage11,
            "12" => CameraStage::Stage12,
            "13" => CameraStage::Stage13,
            "14" => CameraStage::Stage14,
            "15" => CameraStage::Stage15,
            "21" => CameraStage::Stage21,
            "22" => CameraStage::Stage22,
            "31" => CameraStage::Stage31,
            "32A" => CameraStage::Stage32(fighting_force_pc_core::pc_stage32_camera::Branch::A),
            "32B" => CameraStage::Stage32(fighting_force_pc_core::pc_stage32_camera::Branch::B),
            "33" => CameraStage::Stage33,
            "33A" => CameraStage::Stage33A,
            "41" | "42" => CameraStage::Stage41,
            "51" => CameraStage::Stage51,
            "65" => CameraStage::Stage65,
            "71" => CameraStage::Stage71,
            "72" => CameraStage::Stage72,
            "73" => CameraStage::Boss(fighting_force_pc_core::pc_boss_stage_camera::BossArena::FinalZeng),
            "61" => CameraStage::Stage61,
            "62" => CameraStage::Stage62,
            "63" => CameraStage::Stage63,
            "64" => CameraStage::Stage64,
            "66" => CameraStage::Boss(fighting_force_pc_core::pc_boss_stage_camera::BossArena::Jet),
            "67" => CameraStage::Boss(fighting_force_pc_core::pc_boss_stage_camera::BossArena::Vulkan),
            other => return Err(format!("stage {other} camera callback is unverified")),
        };
        let executable = fighting_force_pc_core::pc_assets::installed_image(root)?.into_owned();
        let mut camera = Self {
            current: initial,
            stage,
            state: StageCameraState::default(),
            executable,
            stage33a_effects: Default::default(),
            boss_anchor: FixedPoint { x: 0, z: 0 },
            distance_input: false,
        };
        camera.reset(initial, player_start);
        Ok(camera)
    }

    ///440A40 placement is narrower than a fresh camera/stage constructor.
    ///Retain decoded pitch, focus, targets and stage-specific cached effects.
    pub(crate) fn apply_player_start(&mut self, start:fighting_force_pc_core::pc_player_startup::PlayerStartCamera){
        let smooth=&mut self.state.smooth;
        smooth.x=start.x_fixed;smooth.y=start.y_fixed;smooth.z=start.z_fixed;
        smooth.heading=start.yaw;smooth.x_response=0;smooth.y_response=0;smooth.z_response=0;
        //Native current caches the heading for the next player callback;
        //440D40 copies this newly placed yaw at its next44117C prefix.
        self.current=start.yaw;
        //440A40 calls449600, clearing the C71854 Solo-distance input latch.
        self.distance_input=false;
    }

    pub fn reset(&mut self, initial: i16, player_start: Vec2) {
        self.current = initial;
        self.distance_input = false;
        self.stage33a_effects = Default::default();
        self.boss_anchor = FixedPoint { x: 0, z: 0 };
        self.state = StageCameraState {
            smooth: CameraSmoothingState {
                x: fixed(player_start.x),
                y: -384 << 16,
                z: fixed(player_start.y),
                heading: initial,
                ..Default::default()
            },
            targets: CameraTargets::default(),
            ..Default::default()
        };
    }

    pub fn stage63_ambient(&self,clock:u32)
        ->Result<fighting_force_pc_core::pc_stage_ambient_audio::AmbientModulation,String> {
        fighting_force_pc_core::pc_stage_ambient_audio::stage63_modulation(&self.executable,self.state.focus.z,clock)
    }

    

    pub fn pose(&self) -> CameraPose {
        CameraPose {
            offset: [
                self.state.smooth.x,
                self.state.smooth.y,
                self.state.smooth.z,
            ],
            yaw: self.state.smooth.heading,
            pitch: self.state.smooth.pitch,
        }
    }

    pub fn advance(
        &mut self,
        player_position: FixedPoint,
        player_health: i32,
        enemies: impl IntoIterator<Item = CameraSubject>,
        run: &mut StageRun,
        stage21: Option<&crate::stage21_object_host::Stage21ObjectHost>,
        script_gate: Option<&crate::script_gate_runtime::ScriptGateRuntime>,
        stage41: Option<&crate::stage41_host::Stage41Host>,
    ) -> Result<(), String> {
        self.advance_with_items(player_position,player_health,enemies,run,stage21,script_gate,stage41,None)
            .map(|_| ())
    }

    pub fn advance_with_items(
        &mut self,
        player_position: FixedPoint,
        player_health: i32,
        enemies: impl IntoIterator<Item = CameraSubject>,
        run: &mut StageRun,
        stage21: Option<&crate::stage21_object_host::Stage21ObjectHost>,
        script_gate: Option<&crate::script_gate_runtime::ScriptGateRuntime>,
        stage41: Option<&crate::stage41_host::Stage41Host>,
        items: Option<&[fighting_force_pc_core::pc_hover_bike_camera::CameraItem;64]>,
    ) -> Result<bool, String> {
        let frame=stage21.map(|host|host.camera_input(None)).transpose()?;
        self.advance_with_stage21_frame(player_position,player_health,enemies,run,frame,script_gate,stage41,items)
    }

    pub(crate) fn advance_with_stage21_frame(
        &mut self,
        player_position: FixedPoint,
        player_health: i32,
        enemies: impl IntoIterator<Item = CameraSubject>,
        run: &mut StageRun,
        stage21: Option<crate::stage21_object_host::Stage21CameraInput>,
        script_gate: Option<&crate::script_gate_runtime::ScriptGateRuntime>,
        stage41: Option<&crate::stage41_host::Stage41Host>,
        items: Option<&[fighting_force_pc_core::pc_hover_bike_camera::CameraItem;64]>,
    ) -> Result<bool, String> {
        self.advance_with_player_input(CameraPlayers::solo(player_position, player_health),
            enemies,run,stage21,script_gate,stage41,items)
    }

    ///Explicit admitted player rows in source slot order; no roster inferred
    ///from currently living actors. Stage callbacks retain their own policy.
    pub(crate) fn advance_with_player_input(
        &mut self,
        players: CameraPlayers,
        enemies: impl IntoIterator<Item = CameraSubject>,
        run: &mut StageRun,
        stage21: Option<crate::stage21_object_host::Stage21CameraInput>,
        script_gate: Option<&crate::script_gate_runtime::ScriptGateRuntime>,
        stage41: Option<&crate::stage41_host::Stage41Host>,
        items: Option<&[fighting_force_pc_core::pc_hover_bike_camera::CameraItem;64]>,
    ) -> Result<bool, String> {
        //40D40/437430 tests actual type and signed HP of both source rows.
        if !players.any_live() { return Ok(false); }
        //Stage63 retains its source P0 position gate even when only P1 lives.
        let player_position=FixedPoint{x:players.rows()[0].x,z:players.rows()[0].z};
        let mut actors = [CameraActor {
            actor_type: -1,
            ..Default::default()
        }; 6];
        for enemy in enemies {
            if let Some(actor) = enemy
                .slot
                .checked_sub(2)
                .and_then(|slot| actors.get_mut(slot as usize))
            {
                *actor = CameraActor {
                    actor_type: enemy.kind,
                    health: enemy.health as i16,
                    x: enemy.position.x,
                    z: enemy.position.z,
                };
            }
        }
        if matches!(self.stage, CameraStage::Boss(_)) {
            //4087F0/408860 read the arena opponent position even after its
            //actor is retired. Keep that camera anchor without retaining an
            //inactive gameplay entity or giving it live target eligibility.
            if actors[0].actor_type != -1 {
                self.boss_anchor = FixedPoint { x: actors[0].x, z: actors[0].z };
            } else {
                actors[0].x = self.boss_anchor.x;
                actors[0].z = self.boss_anchor.z;
            }
        }
        let stage_state = run.source_stage_state();
        let mut frame = StageCameraFrame {
            players: players.rows(),
            player_count: players.count(),
            enemies: actors,
            stage_state: script_gate.map_or_else(|| stage21.map_or(stage_state, |host| host.stage_state), |host| host.source_stage_state()),
            wave_lock: script_gate.map_or_else(|| stage21.map_or(run.section == StageSection::GateArmed, |host| host.script_locked), |host| host.script_locked()),
            wave_gate_open: false,
            final_wave: run.exit_barrier_open(),
            single_player_distance_flag: self.distance_input,
            pitch_override: 0,
        };
        if matches!(self.stage,CameraStage::Boss(fighting_force_pc_core::pc_boss_stage_camera::BossArena::Jet)) {
            frame.stage_state=run.scripted_sequence.state.stage_phase;
            frame.wave_lock=run.scripted_sequence.state.script_locked;
        }
        if matches!(self.stage,CameraStage::Stage63) {
            frame.stage_state = run.scripted_sequence.state.stage_phase;
            frame.wave_lock = run.scripted_sequence.state.script_locked;
            frame.wave_gate_open = player_position.z > -0x11b8_0000;
        }
        let step = match self.stage {
            CameraStage::Stage11 => self.state.tick_stage11(&self.executable, &frame)?,
            CameraStage::Stage12 => self.state.tick_stage12(&self.executable, &frame)?,
            CameraStage::Stage13 => self.state.tick_stage13(&self.executable, &frame)?,
            CameraStage::Stage14 => self.state.tick_stage14(&self.executable, &frame)?,
            CameraStage::Stage15 => {
                self.state.tick_stage15(&self.executable, &frame,run.ticks.wrapping_add(1))?
            }
            CameraStage::Stage21 => self.state.tick_stage21(&self.executable, &frame, stage21.and_then(|frame|frame.target))?,
            CameraStage::Stage22 => self.state.tick_stage22(&self.executable, &frame)?,
            CameraStage::Stage31 => self.state.tick_stage31(&self.executable, &frame)?,
            CameraStage::Stage32(branch) => fighting_force_pc_core::pc_stage32_camera::tick(
                &mut self.state, &self.executable, &frame, branch)?,
            CameraStage::Stage33 => fighting_force_pc_core::pc_stage33_camera::tick(
                &mut self.state,&self.executable,&frame)?,
            CameraStage::Stage33A => fighting_force_pc_core::pc_stage33a_camera::tick(
                &mut self.state,&mut self.stage33a_effects,&self.executable,&frame)?,
            CameraStage::Stage61 => fighting_force_pc_core::pc_stage61_camera::tick(
                &mut self.state, &self.executable, &frame, &run.scripted_sequence.state)?,
            CameraStage::Boss(arena) => fighting_force_pc_core::pc_boss_stage_camera::tick(&mut self.state,&self.executable,&frame,arena)?,
            CameraStage::Stage62 => fighting_force_pc_core::pc_stage62_camera::tick(&mut self.state,&self.executable,&frame)?,
            CameraStage::Stage63 => fighting_force_pc_core::pc_stage63_camera::tick(
                &mut self.state,&self.executable,&frame,&mut run.hover_bike_tracking,
                items.ok_or("Stage63 camera requires live item views")?,run.ticks as u32)?,
            CameraStage::Stage64 => {
                // Sequence commands and flight write this same PC pitch/hold
                // value. Tracking's timer is a temporary view of that owner.
                run.hover_bike_tracking.timer = run.scripted_sequence.state.pitch_override;
                let target = run.scripted_sequence.state.active
                    .then_some(run.scripted_sequence.state.camera_point);
                let step = fighting_force_pc_core::pc_stage64_camera::tick(
                    &mut self.state, &self.executable, &frame, &mut run.hover_bike_tracking,
                    items.ok_or("Stage64 camera requires live item views")?, run.ticks as u32, target)?;
                run.scripted_sequence.state.pitch_override = run.hover_bike_tracking.timer;
                step
            }
            CameraStage::Stage65 => fighting_force_pc_core::pc_stage65_camera::tick(&mut self.state,&self.executable,&frame)?,
            CameraStage::Stage71 => fighting_force_pc_core::pc_stage71_camera::tick(&mut self.state,&self.executable,&frame)?,
            CameraStage::Stage72 => {
                let views=items.ok_or("Stage72 camera requires live item views")?;
                run.hover_bike_tracking.timer=run.scripted_sequence.state.pitch_override;
                let step=fighting_force_pc_core::pc_stage72_camera::tick(&mut self.state,&self.executable,&frame,&mut run.hover_bike_tracking,views)?;
                run.scripted_sequence.state.pitch_override=run.hover_bike_tracking.timer;
                step
            }
            CameraStage::Stage51 => {
                //advance_prop_motion already advances the shared0043b000
                //timer before camera dispatch. Keep one snapshotted owner.
                let mut effects=fighting_force_pc_core::pc_stage51_camera::TrainCameraEffects {shake_timer:run.prop_shake};
                let step=fighting_force_pc_core::pc_stage51_camera::tick(&mut self.state,&mut effects,
                    &self.executable,&frame,run.ticks.wrapping_add(1) as u32)?;
                run.prop_shake=effects.shake_timer;
                step
            },
            CameraStage::Stage41 => {
                let world = &stage41
                    .ok_or("Stage 41 camera requires the Stage 41 runtime")?
                    .runtime
                    .world;
                // 00440d40 runs the stage callback and object updates before
                // camera dispatch. These fields come from that same world.
                frame.stage_state = world.stage_state;
                frame.wave_lock = world.script_locked;
                frame.final_wave = world.final_wave;
                pc_stage41_camera::tick(
                    &mut self.state,
                    &self.executable,
                    &frame,
                    SubwayCameraContext {
                        campaign_index: world.campaign_index,
                        respawn_count: world.respawn_count,
                        selected_side: world.selected_side,
                    },
                )?
            }
        };
        self.current = self.state.smooth.heading;
        Ok(matches!(self.stage,CameraStage::Stage63) && step.wave_unlocked)
    }
}















#[path = "camera_checkpoint.rs"]
mod checkpoint;





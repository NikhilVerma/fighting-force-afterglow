//! Persistent visible-frame scheduler for PC Stage FE `0042ec10`.
//!
//! Camera, callback/input handoff, phase clocks, and actor/scene render-copy
//! order are source translated. The caller must advance the four live actor
//! rows, pose rows, and scene rows through their own PC subsystems before
//! passing them here; this module does not invent those animations.

use crate::pc_character_select::{CharacterSelection, SelectionTransition};
use crate::pc_front_menu::{FrontMenu, FrontTransition, MenuSound};
use crate::pc_front_options::{FrontOptions, OptionTransition};
use crate::pc_frontend_handoff::{completion_tick, selected_handoff, CompletionTick, FrontendHandoff};
use crate::pc_frontend_actor_draw::{
    actor_draws, MenuActorDraw, MenuActorPulse, MENU_ACTOR_BYTES, MENU_FIGHTERS,
};
use crate::pc_frontend_camera::FrontCamera;
use crate::pc_pose_joints::POSE_BYTES;

/// `0042ec10` copies 0x480 dwords, or 128 rows of 0x24 bytes.
pub const FRONT_SCENE_ROWS: usize = 128;
pub const FRONT_SCENE_ROW_BYTES: usize = 0x24;
pub const FRONT_ACTOR_ROWS: usize = 8;
pub const FRONT_POSE_ROWS: usize = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FrontCallback { MainMenu, CharacterSelection, Options }

#[derive(Clone, Debug)]
pub struct FrontRuntime {
    pub frame_counter: u32,
    pub camera: FrontCamera,
    pub menu: FrontMenu,
    pub selection: Option<CharacterSelection>,
    pub options: Option<FrontOptions>,
    pub returned_from_options: bool,
    /// `0046c460/64` persist when the selection callback returns to menu.
    pub selected_characters: [i32; 2],
    /// `009522dc`; the locking frame is completion iteration one.
    pub completion_counter: i32,
    /// `00c5a6c8` and `009522f4`, supplied by the new-game host.
    pub handoff_mode: u32,
    pub alternate_stage: i32,
    pub handoff: Option<FrontendHandoff>,
    /// `00952340`, advanced only by the `0042f3b0` callback.
    pub main_tint_phase: u16,
    /// `00952344`, advanced by the Options callback.
    pub options_tint_phase: u16,
    /// `00c5a444` and `00c5a440`, advanced by `00444540`.
    pub actor_pulse: MenuActorPulse,
    pending_visible_tick: bool,
}

#[derive(Clone, Debug)]
pub struct FrontRuntimeFrame {
    pub frame_counter: u32,
    pub camera: FrontCamera,
    pub drawn_callback: FrontCallback,
    pub drawn_cursor: i32,
    pub drawn_characters: [i32; 2],
    pub menu_palette_input_phase: Option<u16>,
    pub options_palette_input_phase: Option<u16>,
    pub drawn_options: Option<FrontOptions>,
    pub main_tint_phase_at_present: u16,
    pub actor_pulse_at_present: MenuActorPulse,
    pub actor_calls: Vec<MenuActorDraw>,
    pub sounds: Vec<MenuSound>,
    /// `009522d8` suppresses the callback on frames after the lock frame.
    pub callback_suppressed: bool,
    pub completion: Option<CompletionTick>,
    pub handoff: Option<FrontendHandoff>,
    /// `0042ec10` copies live actors before `00444540` edits their draw rows.
    pub render_actors: [[u8; MENU_ACTOR_BYTES]; FRONT_ACTOR_ROWS],
    pub render_poses: [[u8; POSE_BYTES]; FRONT_POSE_ROWS],
    pub render_scene: [[u8; FRONT_SCENE_ROW_BYTES]; FRONT_SCENE_ROWS],
}

impl FrontRuntime {
    /// Source initialization in `0042ec10`, before its first camera tick.
    pub fn from_exe(exe: &[u8]) -> Result<Self, String> {
        let mut camera = FrontCamera::default();
        camera.phase = 0x80;
        camera.start_pitch = -0x2f00;
        camera.pitch = -0x2f00;
        camera.start_position = [0, -0x1100000, -0x10800000];
        camera.position = camera.start_position;
        camera.delta_position = [0, 0x600000, 0];
        Ok(Self { frame_counter: 0, camera, menu: FrontMenu::from_exe(exe)?,
            selection: None, options: None, returned_from_options: false,
            selected_characters: [1, 2], completion_counter: 0,
            handoff_mode: 0, alternate_stage: 0, handoff: None,
            main_tint_phase: 0, options_tint_phase: 0,
            actor_pulse: MenuActorPulse::default(), pending_visible_tick: false })
    }

    /// Begin `0042ec10`: camera tick and frame increment happen before live
    /// actor and scene callbacks. The caller then advances those subsystems.
    pub fn begin_tick(&mut self, exe: &[u8]) -> Result<(u32, FrontCamera), String> {
        if self.pending_visible_tick {
            return Err("previous Stage FE tick has not finished".into());
        }
        if self.handoff.is_some() {
            return Err("Stage FE has already handed off to gameplay".into());
        }
        self.camera.tick(exe)?;
        self.frame_counter = self.frame_counter.wrapping_add(1);
        self.pending_visible_tick = true;
        Ok((self.frame_counter, self.camera))
    }

    /// Finish a visible frame after the caller has advanced live actor/pose
    /// and scene rows. Input is consumed after the callback draws its text.
    pub fn finish_visible(
        &mut self, exe: &[u8], input: [u32; 2],
        live_actors: &[[u8; MENU_ACTOR_BYTES]; FRONT_ACTOR_ROWS],
        live_poses: &[[u8; POSE_BYTES]; FRONT_POSE_ROWS],
        live_scene: &[[u8; FRONT_SCENE_ROW_BYTES]; FRONT_SCENE_ROWS],
        body_models: &[u32; MENU_FIGHTERS],
        type_heights: &[i32; MENU_FIGHTERS],
        shadow_model: u32, marker_models: [u32; 2],
    ) -> Result<FrontRuntimeFrame, String> {
        if !self.pending_visible_tick {
            return Err("Stage FE visible frame requires begin_tick".into());
        }
        let mut next = self.clone();
        let frame = next.finish_visible_inner(exe, input, live_actors, live_poses,
            live_scene, body_models, type_heights, shadow_model, marker_models)?;
        next.pending_visible_tick = false;
        *self = next;
        Ok(frame)
    }

    /// Convenience for already-updated rows in bounded headless probes. Live
    /// integration should call `begin_tick`, update actor/scene state, then
    /// `finish_visible` to retain the original interleaving.
    pub fn tick_visible(
        &mut self, exe: &[u8], input: [u32; 2],
        live_actors: &[[u8; MENU_ACTOR_BYTES]; FRONT_ACTOR_ROWS],
        live_poses: &[[u8; POSE_BYTES]; FRONT_POSE_ROWS],
        live_scene: &[[u8; FRONT_SCENE_ROW_BYTES]; FRONT_SCENE_ROWS],
        body_models: &[u32; MENU_FIGHTERS],
        type_heights: &[i32; MENU_FIGHTERS],
        shadow_model: u32, marker_models: [u32; 2],
    ) -> Result<FrontRuntimeFrame, String> {
        let mut next = self.clone();
        next.begin_tick(exe)?;
        let frame = next.finish_visible(exe, input, live_actors, live_poses,
            live_scene, body_models, type_heights, shadow_model, marker_models)?;
        *self = next;
        Ok(frame)
    }

    fn finish_visible_inner(
        &mut self, exe: &[u8], input: [u32; 2],
        live_actors: &[[u8; MENU_ACTOR_BYTES]; FRONT_ACTOR_ROWS],
        live_poses: &[[u8; POSE_BYTES]; FRONT_POSE_ROWS],
        live_scene: &[[u8; FRONT_SCENE_ROW_BYTES]; FRONT_SCENE_ROWS],
        body_models: &[u32; MENU_FIGHTERS],
        type_heights: &[i32; MENU_FIGHTERS],
        shadow_model: u32, marker_models: [u32; 2],
    ) -> Result<FrontRuntimeFrame, String> {
        let mut render_actors = *live_actors;
        let render_poses = *live_poses;
        let render_scene = *live_scene;
        let drawn_callback;
        let drawn_cursor = self.menu.option;
        let drawn_characters = self.selected_characters;
        let menu_palette_input_phase;
        let mut options_palette_input_phase = None;
        let drawn_options = self.options.clone();
        let mut sounds = Vec::new();
        let mut returning_to_menu = false;
        let mut callback_suppressed = false;
        if let Some(options) = &mut self.options {
            drawn_callback = FrontCallback::Options;
            menu_palette_input_phase = None;
            options_palette_input_phase = Some(self.options_tint_phase);
            self.options_tint_phase = self.options_tint_phase.wrapping_add(0x20) & 0x7ff;
            let tick = options.tick(input, 0);
            sounds = tick.sounds;
            match options.transition.take() {
                Some(OptionTransition::MainMenu | OptionTransition::Back) => {
                    self.camera.return_from_options(exe)?;
                    self.menu.previous_input = options.previous_input;
                    self.menu.pressed_input = options.pressed_input;
                    returning_to_menu = true;
                    self.returned_from_options = true;
                }
                Some(OptionTransition::PlayerOneControls | OptionTransition::HighScores) =>
                    return Err("PC Options nested screen is not source-joined".into()),
                None => {},
            }
        } else if let Some(selection) = &mut self.selection {
            drawn_callback = FrontCallback::CharacterSelection;
            menu_palette_input_phase = None;
            if selection.selection_complete {
                callback_suppressed = true;
            } else {
                let previous_characters = selection.character;
                sounds = selection.tick(input);
                self.selected_characters = selection.character;
                if selection.transition == Some(SelectionTransition::FrontMenu) {
                    self.camera.return_to_opening(exe)?;
                    self.menu.previous_input = selection.previous_input;
                    self.menu.pressed_input = selection.pressed_input;
                    self.menu.locked_players = 0;
                    returning_to_menu = true;
                }
                if selection.character != previous_characters && !returning_to_menu {
                let positions = std::array::from_fn(|index| {
                    let row = &live_actors[index];
                    let read = |at: usize| i32::from_le_bytes(row[at..at+4].try_into().unwrap());
                    [read(0x28), read(0x30)]
                });
                let selected = selection.character[..selection.player_count as usize]
                    .iter().map(|&n| n as usize).collect::<Vec<_>>();
                self.camera.focus_on_characters(exe, &selected, &positions)?;
                }
            }
        } else {
            drawn_callback = FrontCallback::MainMenu;
            menu_palette_input_phase = Some(self.main_tint_phase);
            self.main_tint_phase = self.main_tint_phase.wrapping_add(0x20) & 0x7ff;
            sounds = self.menu.tick(input);
            match self.menu.transition.take() {
                Some(FrontTransition::CharacterSelection { .. }) => {
                    let selection = CharacterSelection::after_front_menu(
                        &self.menu, self.selected_characters);
                    let positions = std::array::from_fn(|index| {
                        let row = &live_actors[index];
                        let read = |at: usize| i32::from_le_bytes(row[at..at+4].try_into().unwrap());
                        [read(0x28), read(0x30)]
                    });
                    self.camera.focus_on_characters(exe,
                        &selection.character[..selection.player_count as usize]
                            .iter().map(|&n| n as usize).collect::<Vec<_>>(),
                        &positions)?;
                    self.selection = Some(selection);
                }
                Some(FrontTransition::Options) => {
                    self.camera.focus_on_options();
                    // Retail `0046f004` starts at ffff0001; `0042de60`
                    // forces the sound byte to 0x7f before Stage FE.
                    self.options = Some(FrontOptions {
                        selected: 0, previous_input: self.menu.previous_input,
                        pressed_input: self.menu.pressed_input,
                        settings_word: 0xff7f_0001, difficulty: 1,
                        cheat_flags: self.handoff_mode, stage_choice: self.alternate_stage as u32,
                        team_choice: 0, transition: None,
                    });
                }
                None => {},
            }
        }
        let selected = self.selection.as_ref().map_or(Vec::new(), |selection|
            selection.character[..selection.player_count as usize].iter()
                .map(|&index| index as u8).collect::<Vec<_>>());
        let mut fighters = std::array::from_fn(|index| render_actors[index]);
        let actor_calls = actor_draws(exe, &mut fighters, &selected,
            self.camera.position, &mut self.actor_pulse, body_models,
            type_heights, shadow_model, marker_models)?;
        render_actors[..MENU_FIGHTERS].copy_from_slice(&fighters);
        if returning_to_menu {
            self.selection = None;
            self.options = None;
        }
        let mut completion = None;
        let mut handoff = None;
        if self.selection.as_ref().is_some_and(|selection| selection.selection_complete) {
            let tick = completion_tick(self.completion_counter);
            self.completion_counter = tick.counter;
            if tick.ready {
                let selection = self.selection.as_ref().unwrap();
                let chosen = [selection.character[0] as usize,
                    selection.character[1] as usize];
                let result = selected_handoff(exe, chosen,
                    selection.player_count as usize, self.handoff_mode,
                    self.alternate_stage)?;
                self.handoff = Some(result);
                handoff = Some(result);
            }
            completion = Some(tick);
        }
        Ok(FrontRuntimeFrame {
            frame_counter: self.frame_counter, camera: self.camera,
            drawn_callback, drawn_cursor, drawn_characters,
            menu_palette_input_phase, options_palette_input_phase, drawn_options,
            main_tint_phase_at_present: self.main_tint_phase,
            actor_pulse_at_present: self.actor_pulse, actor_calls,
            sounds, callback_suppressed, completion, handoff,
            render_actors, render_poses, render_scene,
        })
    }
}

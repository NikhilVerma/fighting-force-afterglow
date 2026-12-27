//! Persistent Stage FE frame input boundary. The runtime, actor animation,
//! scene callbacks, and draw-time pose writes advance in PC `0042ec10` order.
//! The full Stage FE draw path serves opening, selection, and Options poses.

use crate::pc_asset_repository::AssetRepository;
use crate::pc_assets::record;
use crate::pc_frontend_actor_pose::copy_and_build_menu_render_poses;
use crate::pc_frontend_actor_runtime::FrontActorRuntime;
use crate::pc_frontend_opening_source::FrontOpeningSource;
use crate::pc_frontend_runtime::{FrontCallback, FrontRuntime, FrontRuntimeFrame};
use crate::pc_frontend_scene::load_map_objects;
use crate::pc_frontend_scene_catalog::frontend_loads;
use crate::pc_frontend_scene_runtime::FrontendSceneRuntime;
use crate::pc_frontend_selection_frame::FrontSelectionFrame;
use crate::pc_frontend_selection_source::FrontSelectionSource;
use crate::pc_model_vertices::ModelVertexView;
use crate::pc_player_character::PcPlayerCharacter;

#[derive(Clone, Copy, Debug)]
pub struct FrontDisplay {
    pub scale: [f32; 2],
    pub center: [f32; 2],
    pub bounds: [f32; 2],
    pub near: f32,
    pub far: f32,
    pub depth_scale: f32,
    pub reciprocal_scale: f32,
    pub background_scale: [f32; 2],
}

impl FrontDisplay {
    /// PC 640x480 DirectDraw setup at `004288bd..004289a8`.
    pub fn pc_640x480() -> Self {
        Self {
            scale: [f32::from_bits(0x43ff_999a), f32::from_bits(0x43ff_7777)],
            center: [320.0, 240.0],
            bounds: [639.0, 479.0],
            near: 0.0,
            far: f32::from_bits(0x477f_ff00),
            depth_scale: f32::from_bits(0x3780_0d56),
            reciprocal_scale: 1.0,
            background_scale: [639.0 / 320.0, 479.0 / 240.0],
        }
    }

    pub fn model_view(self) -> ModelVertexView {
        ModelVertexView {
            matrix: [[0.0; 4]; 3],
            scale: self.scale,
            center: self.center,
            bounds: self.bounds,
            near: self.near,
            far: self.far,
            depth_scale: self.depth_scale,
            reciprocal_scale: self.reciprocal_scale,
            light: 100,
        }
    }
}

/// Source `0041c5d0` loads fighter ACH resources in type order and generic
/// SHADOW/TARGET/TARGETG models into the numbered scene catalog.
#[derive(Clone, Copy, Debug)]
pub struct FrontActorBindings {
    pub body_models: [u32; 4],
    pub type_heights: [i32; 4],
    pub shadow_model: u32,
    pub marker_models: [u32; 2],
}

impl FrontActorBindings {
    pub fn from_source_catalog() -> Result<Self, String> {
        let loads = frontend_loads()?;
        let find = |name: &str| {
            loads
                .models
                .iter()
                .find(|(_, record, _)| *record == name)
                .map(|(id, _, _)| *id as u32)
                .ok_or_else(|| format!("missing Stage FE {name} model binding"))
        };
        for (kind, load) in loads.fighters.iter().enumerate() {
            let character = PcPlayerCharacter::from_index(kind)?;
            if character.resources().ach_name != load.ach
                || character.resources().texture_group != load.group
            {
                return Err(format!(
                    "Stage FE fighter binding {kind} disagrees with PC catalog"
                ));
            }
        }
        // These are native slot handles. Original PC pointers differ between
        // runs; actor_draws carries the handle but never dereferences it.
        Ok(Self {
            body_models: [0, 1, 2, 3],
            type_heights: std::array::from_fn(|kind| {
                PcPlayerCharacter::from_index(kind)
                    .unwrap()
                    .render_height_fixed()
            }),
            shadow_model: find("SHADOW.MOD")?,
            marker_models: [find("TARGET.MOD")?, find("TARGETG.MOD")?],
        })
    }
}

pub struct FrontSourceFrame {
    pub state: FrontRuntimeFrame,
    pub render: Option<FrontSelectionFrame>,
}

pub struct FrontFrameProducer {
    exe: Vec<u8>,
    achs: [Vec<u8>; 4],
    runtime: FrontRuntime,
    actors: FrontActorRuntime,
    scene: FrontendSceneRuntime,
    opening: FrontOpeningSource,
    selection: FrontSelectionSource,
    bindings: FrontActorBindings,
    display: FrontDisplay,
    capabilities: [u32; 2],
}

impl FrontFrameProducer {
    /// `00441c60` reenters `0042ec10` after code 4. The original keeps
    /// `0046c460/64` (the two selected fighter indices) across that visit.
    pub fn load_after_game_over(
        repository: &AssetRepository,
        exe: &[u8],
        display: FrontDisplay,
        capabilities: [u32; 2],
        selected_characters: [i32; 2],
    ) -> Result<Self, String> {
        if selected_characters.iter().any(|&index| !(0..4).contains(&index)) {
            return Err("PC returning Stage FE selection is outside four fighters".into());
        }
        let mut front = Self::load(repository, exe, display, capabilities)?;
        front.runtime.selected_characters = selected_characters;
        Ok(front)
    }

    pub fn load(
        repository: &AssetRepository,
        exe: &[u8],
        display: FrontDisplay,
        capabilities: [u32; 2],
    ) -> Result<Self, String> {
        let (models_wad, _) = repository.read_wad("MODELSFE.WAD")?;
        let achs = frontend_loads()?
            .fighters
            .map(|load| record(&models_wad, load.ach).map(|bytes| bytes.to_vec()))
            .into_iter()
            .collect::<Result<Vec<_>, _>>()?
            .try_into()
            .map_err(|_| "missing four Stage FE ACH models")?;
        let map = load_map_objects(repository, exe)?;
        Ok(Self {
            exe: exe.to_vec(),
            achs,
            runtime: FrontRuntime::from_exe(exe)?,
            actors: FrontActorRuntime::from_pc_assets(exe, &models_wad)?,
            scene: FrontendSceneRuntime::from_map_objects(&map)?,
            opening: FrontOpeningSource::load(exe, repository)?,
            selection: FrontSelectionSource::load(repository, exe)?,
            bindings: FrontActorBindings::from_source_catalog()?,
            display,
            capabilities,
        })
    }

    pub fn runtime(&self) -> &FrontRuntime {
        &self.runtime
    }
    pub fn bindings(&self) -> FrontActorBindings {
        self.bindings
    }

    /// Advance one PC visible frame and return exact source state. The typed
    /// opening or character-selection render is attached from the source
    /// path chosen by the scheduler.
    pub fn tick(&mut self, input: [u32; 2]) -> Result<FrontSourceFrame, String> {
        self.runtime.begin_tick(&self.exe)?;
        self.actors.advance()?;
        self.scene.advance(&self.exe)?;
        let mut state = self.runtime.finish_visible(
            &self.exe,
            input,
            self.actors.actors(),
            self.actors.poses(),
            &self.scene.rows,
            &self.bindings.body_models,
            &self.bindings.type_heights,
            self.bindings.shadow_model,
            self.bindings.marker_models,
        )?;
        state.render_poses = copy_and_build_menu_render_poses(
            &self.exe,
            self.achs.each_ref().map(Vec::as_slice),
            self.actors.actors(),
            self.actors.poses(),
            state.camera.position,
            [state.camera.yaw, state.camera.pitch],
        )?;
        let render = match state.drawn_callback {
            // The opening-only composer was proved for frames 13–18, before
            // scene callbacks become visible. The full source path also
            // submits 0041f980/0041fa60 vehicle parts at later camera poses.
            FrontCallback::MainMenu => Some(self.selection.compose_returned_menu(
                &state, self.opening.glyphs(&state)?, self.display.model_view(),
                self.display.background_scale, self.capabilities)?),
            FrontCallback::CharacterSelection => Some(
                self.selection.compose(
                    &state,
                    self.runtime
                        .selection
                        .as_ref()
                        .ok_or("selection callback has no state")?
                        .player_count as usize,
                    self.display.model_view(),
                    self.display.background_scale,
                    self.capabilities,
                )?,
            ),
            FrontCallback::Options => Some(self.selection.compose_options(
                &state, self.display.model_view(), self.display.background_scale,
                self.capabilities,
            )?),
        };
        Ok(FrontSourceFrame { state, render })
    }
}

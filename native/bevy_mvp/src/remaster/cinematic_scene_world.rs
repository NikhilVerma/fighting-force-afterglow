//! Canonical mutable scene/pool boundary shared by C9 and interstage scenes.
use crate::{
    cinematic_island_world::CinematicShake,
    cinematic_track::{CameraSample, CinematicTrack},
    enemy_combat::CombatDirector,
    game::{world_effects::WorldEffects, world_items::WorldItems},
    game_audio::SoundCueQueue,
    interstage_timeline::{InterstageRandom, InterstageWorld},
    island_timeline::{IslandRandom, IslandWorld},
};
use fighting_force_pc_core::{
    pc_scene_matrix::SceneMatrix, pc_scene_static_initializer::SourceSceneObject,
};
use std::collections::BTreeMap;
pub(crate) struct CanonicalSceneWorld<'a> {
    pub exe: &'a [u8],
    pub tracks: &'a BTreeMap<&'static str, CinematicTrack>,
    pub rows: &'a mut [SourceSceneObject],
    pub scene_count: &'a mut usize,
    pub items: &'a mut WorldItems,
    pub effects: &'a mut WorldEffects,
    pub combat: &'a mut CombatDirector,
    pub sounds: &'a mut SoundCueQueue,
    pub shake: &'a mut CinematicShake,
    pub camera_yaw: i16,
}
impl CanonicalSceneWorld<'_> {
    fn row(&mut self, slot: usize) -> Result<&mut SourceSceneObject, String> {
        self.rows
            .get_mut(slot)
            .ok_or_else(|| format!("cinematic scene slot{slot} outside canonical rows"))
    }
    pub(crate) fn preflight(
        &self,
        rows: usize,
        tracks: &[(&str, usize)],
        items: &[i32],
    ) -> Result<(), String> {
        if self.rows.len() < rows {
            return Err("cinematic needs initialized canonical scene rows".into());
        }
        for &(name, count) in tracks {
            let t = self
                .tracks
                .get(name)
                .ok_or_else(|| format!("missing actual{name}"))?;
            if t.len() < count {
                return Err(format!("{name} lacks{count} authored rows"));
            }
        }
        for &model in items {
            if fighting_force_pc_core::pc_item_update_registry::callback_address(model)?.is_none() {
                return Err(format!("required item{model:x} has no source callback"));
            }
        }
        Ok(())
    }
}
impl IslandWorld for CanonicalSceneWorld<'_> {
    fn set_scene_count(&mut self, count: usize) -> Result<(), String> {
        if count > self.rows.len() {
            return Err("cinematic scene count exceeds initialized rows".into());
        }
        *self.scene_count = count;
        Ok(())
    }
    fn scene_position(&self, slot: usize) -> Result<[i32; 3], String> {
        let p = self
            .rows
            .get(slot)
            .ok_or("cinematic scene row missing")?
            .position;
        Ok([p.x, p.y, p.z])
    }
    fn set_scene_model(&mut self, slot: usize, model: i32) -> Result<(), String> {
        self.row(slot)?.model_id = model;
        Ok(())
    }
    fn set_scene_y(&mut self, slot: usize, y: i32) -> Result<(), String> {
        self.row(slot)?.position.y = y;
        Ok(())
    }
    fn add_scene_roll(&mut self, slot: usize, delta: i16) -> Result<(), String> {
        let row = self.row(slot)?;
        row.orientation.roll = row.orientation.roll.wrapping_add(delta as u16);
        Ok(())
    }
    fn random(&mut self, _source: IslandRandom) -> Result<u32, String> {
        Ok(self.combat.shared_random_word())
    }
    fn item(
        &mut self,
        model: i32,
        position: [i32; 3],
        heading: Option<u16>,
    ) -> Result<Option<usize>, String> {
        self.items
            .spawn_callback_item(model, position, heading, self.camera_yaw)
    }
    fn blast(&mut self, model: i32, position: [i32; 3]) -> Result<Option<usize>, String> {
        self.effects.cinematic_island_blast(model, position)
    }
    fn wreck(&mut self, model: i32, position: [i32; 3]) -> Result<Option<usize>, String> {
        self.effects
            .cinematic_island_wreck(self.exe, model, position, self.combat)
    }
    fn sound(&mut self, id: i32, volume: i32, pitch: i32) -> Result<(), String> {
        if id < 0 || volume < 0 || pitch < 0 {
            return Err("invalid cinematic sound command".into());
        }
        self.sounds.push(id, volume, pitch);
        Ok(())
    }
    fn shake(&mut self, first: i32, second: i32) -> Result<(), String> {
        self.shake.horizontal = first;
        self.shake.secondary = second;
        Ok(())
    }
    fn sample_object(
        &mut self,
        slot: usize,
        track: &'static str,
        tick: usize,
    ) -> Result<(), String> {
        let pose = self
            .tracks
            .get(track)
            .ok_or_else(|| format!("missing cinematic track{track}"))?
            .object(tick)?;
        let row = self.row(slot)?;
        row.position.x = pose.position[0];
        row.position.y = pose.position[1];
        row.position.z = pose.position[2];
        row.orientation.yaw = pose.yaw as u16;
        row.orientation.pitch = pose.pitch as u16;
        row.orientation.roll = pose.roll as u16;
        Ok(())
    }
}

///Borrowed canonical services plus sampled source camera. This contains no
///clock/RNG/pool of its own. The temporary basis models a pushed/reset scope;
///dropping it leaves the caller's enclosing transform untouched.
pub(crate) struct CanonicalInterstageWorld<'a> {
    pub common: CanonicalSceneWorld<'a>,
    pub camera: &'a mut CameraSample,
    basis: Option<SceneMatrix>,
}
impl<'a> CanonicalInterstageWorld<'a> {
    pub(crate) fn new(common: CanonicalSceneWorld<'a>, camera: &'a mut CameraSample) -> Self {
        Self {
            common,
            camera,
            basis: None,
        }
    }
    pub(crate) fn preflight(
        &self,
        scene: crate::interstage_timeline::InterstageScene,
    ) -> Result<(), String> {
        use crate::interstage_timeline::InterstageScene::*;
        let (rows, tracks, items): (usize, &[(&str, usize)], &[i32]) = match scene {
            CityChase => (
                33,
                &[
                    ("C3_13.CCT", 400),
                    ("C3_15.CCT", 400),
                    ("C3_16.CCT", 400),
                    ("C3_17.CCT", 400),
                    ("C3_18.CCT", 400),
                    ("C3_19.CCT", 400),
                    ("C3_20.CCT", 400),
                ],
                &[],
            ),
            NavalEscape => (
                4,
                &[
                    ("C5_13.CCT", 400),
                    ("C5_15.CCT", 400),
                    ("C5_16.CCT", 400),
                    ("C5_17.CCT", 400),
                ],
                &[],
            ),
            WingDeparture => (17, &[("C6_13.CCT", 500)], &[]),
            IslandArrival => (
                6,
                &[
                    ("C7_13.CCT", 500),
                    ("C7_15.CCT", 500),
                    ("C7_16.CCT", 500),
                    ("C7_17.CCT", 500),
                    ("C7_18.CCT", 500),
                ],
                &[],
            ),
            WingCrash => (
                4,
                &[("C8_13.CCT", 450), ("C8_15.CCT", 450), ("C8_16.CCT", 450)],
                &[0x23f, 0x240],
            ),
        };
        self.common.preflight(rows, tracks, items)?;
        //Validate lookup-table source before entering a mutable transform scope.
        if scene == WingCrash {
            let _ = scene_basis(self.common.exe, [0, 0, 0])?;
        }
        Ok(())
    }
}
impl IslandWorld for CanonicalInterstageWorld<'_> {
    fn set_scene_count(&mut self, count: usize) -> Result<(), String> {
        self.common.set_scene_count(count)
    }
    fn scene_position(&self, slot: usize) -> Result<[i32; 3], String> {
        self.common.scene_position(slot)
    }
    fn set_scene_model(&mut self, slot: usize, model: i32) -> Result<(), String> {
        self.common.set_scene_model(slot, model)
    }
    fn set_scene_y(&mut self, slot: usize, y: i32) -> Result<(), String> {
        self.common.set_scene_y(slot, y)
    }
    fn add_scene_roll(&mut self, slot: usize, delta: i16) -> Result<(), String> {
        self.common.add_scene_roll(slot, delta)
    }
    fn random(&mut self, source: IslandRandom) -> Result<u32, String> {
        self.common.random(source)
    }
    fn item(
        &mut self,
        model: i32,
        position: [i32; 3],
        heading: Option<u16>,
    ) -> Result<Option<usize>, String> {
        self.common.item(model, position, heading)
    }
    fn blast(&mut self, model: i32, position: [i32; 3]) -> Result<Option<usize>, String> {
        self.common.blast(model, position)
    }
    fn wreck(&mut self, model: i32, position: [i32; 3]) -> Result<Option<usize>, String> {
        self.common.wreck(model, position)
    }
    fn sound(&mut self, id: i32, volume: i32, pitch: i32) -> Result<(), String> {
        self.common.sound(id, volume, pitch)
    }
    fn shake(&mut self, first: i32, second: i32) -> Result<(), String> {
        self.common.shake(first, second)
    }
    fn sample_object(
        &mut self,
        slot: usize,
        track: &'static str,
        tick: usize,
    ) -> Result<(), String> {
        self.common.sample_object(slot, track, tick)
    }
}
impl InterstageWorld for CanonicalInterstageWorld<'_> {
    fn camera_y(&self) -> i32 {
        self.camera.position[1]
    }
    fn set_camera_y(&mut self, y: i32) -> Result<(), String> {
        self.camera.position[1] = y;
        Ok(())
    }
    fn add_camera_pitch(&mut self, d: i16) -> Result<(), String> {
        self.camera.pitch = self.camera.pitch.wrapping_add(d);
        Ok(())
    }
    fn begin_scene_basis(&mut self, slot: usize) -> Result<(), String> {
        if self.basis.is_some() {
            return Err("interstage source basis already pushed".into());
        }
        let row = self
            .common
            .rows
            .get(slot)
            .ok_or("interstage basis row missing")?;
        let basis = scene_basis(
            self.common.exe,
            [
                row.orientation.roll as i16,
                row.orientation.pitch as i16,
                row.orientation.yaw as i16,
            ],
        )?;
        self.basis = Some(basis);
        Ok(())
    }
    fn transform_local(&mut self, p: [i32; 3]) -> Result<[i32; 3], String> {
        let matrix = self
            .basis
            .as_ref()
            .ok_or("interstage local point outside pushed basis")?;
        Ok(scene_point(matrix, p))
    }
    fn end_scene_basis(&mut self) -> Result<(), String> {
        self.basis
            .take()
            .ok_or("interstage source basis not pushed")?;
        Ok(())
    }
    fn shake_second(&mut self, value: i32) -> Result<(), String> {
        self.common.shake.secondary = value;
        Ok(())
    }
    fn interstage_random(&mut self, _site: InterstageRandom) -> Result<u32, String> {
        Ok(self.common.combat.shared_random_word())
    }
}
///4010F0 identity then4012F0 Z,4014F0 X,4013F0 Y. The PC CRT default
///is53-bit precision (549A0); retain f64 intermediates until each matrixFSTP.
///Do not reuse the car helper's explicit24-bit arithmetic policy here.
fn scene_basis(exe: &[u8], angles: [i16; 3]) -> Result<SceneMatrix, String> {
    let [roll, pitch, yaw] = angles;
    let mut m = SceneMatrix::identity();
    for (axis, angle) in [
        (2, i32::from(roll)),
        (0, i32::from(pitch)),
        (1, -i32::from(yaw)),
    ] {
        let index = ((angle / 32) & 0x7ff) as usize;
        let sine = f64::from(fighting_force_pc_core::pc_collision_math::sin(exe, index)?) / 32768.0;
        let cosine =
            f64::from(fighting_force_pc_core::pc_collision_math::cos(exe, index)?) / 32768.0;
        for row in &mut m.0 {
            let [x, y, z] = [f64::from(row[0]), f64::from(row[1]), f64::from(row[2])];
            match axis {
                2 => {
                    row[1] = (y * cosine + x * (-sine)) as f32;
                    row[0] = (y * sine + x * cosine) as f32;
                }
                0 => {
                    row[2] = (y * (-sine) + z * cosine) as f32;
                    row[1] = (y * cosine + z * sine) as f32;
                }
                1 => {
                    row[0] = (x * cosine + z * (-sine)) as f32;
                    row[2] = (x * sine + z * cosine) as f32;
                }
                _ => unreachable!(),
            }
        }
    }
    Ok(m)
}
///401220's observed53-bit intermediates; source adds X+Z, thenY, then
///translation, multiplies65536 and __ftol truncates towardzero. Matrix cells
///remain sourceFSTP f32; only arithmetic precision differs fromcar policy.
fn scene_point(matrix: &SceneMatrix, point: [i32; 3]) -> [i32; 3] {
    let p = point.map(|v| f64::from(v) / 65536.0);
    std::array::from_fn(|axis| {
        let r = matrix.0[axis].map(f64::from);
        (((r[0] * p[0] + r[2] * p[2]) + r[1] * p[1] + r[3]) * 65536.0) as i32
    })
}



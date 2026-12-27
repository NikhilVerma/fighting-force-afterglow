//!4181E0 adapter over canonical scene rows, item/effect pools and campaign RNG.
use crate::{
    cinematic_assets::{Cinematic, NativeCinematicAssets},
    enemy_combat::CombatDirector,
    game::world_effects::WorldEffects,
    game::world_items::WorldItems,
    game_audio::SoundCueQueue,
    island_timeline::{IslandRandom, IslandTracks, IslandWorld},
};
use fighting_force_pc_core::pc_scene_static_initializer::SourceSceneObject;
///Actual source counters C6D2AC/C6BEA0; consumed by viewport/world services.
///No independent cinematic clock, random stream, scene clone or particle pool.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CinematicShake {
    pub horizontal: i32,
    pub secondary: i32,
}
impl CinematicShake {
    ///43B000 runs after timeline and before render; decrement only positive.
    pub(crate) fn advance_world(&mut self) {
        if self.horizontal > 0 {
            self.horizontal -= 1;
        }
        if self.secondary > 0 {
            self.secondary -= 1;
        }
    }
}
pub(crate) struct CanonicalIslandWorld<'a> {
    pub exe: &'a [u8],
    pub assets: &'a NativeCinematicAssets,
    pub rows: &'a mut [SourceSceneObject],
    pub scene_count: &'a mut usize,
    pub items: &'a mut WorldItems,
    pub effects: &'a mut WorldEffects,
    pub combat: &'a mut CombatDirector,
    pub sounds: &'a mut SoundCueQueue,
    pub shake: &'a mut CinematicShake,
    pub camera_yaw: i16,
}
impl CanonicalIslandWorld<'_> {
    pub(crate) fn preflight(&self) -> Result<(), String> {
        if self.assets.cinematic != Cinematic::Island {
            return Err("IslandWorld requires actual C9 resources".into());
        }
        if self.rows.len() < 6 {
            return Err("IslandWorld needs six initialized canonical scene rows".into());
        }
        for name in ["C9_15.CCT", "C9_16.CCT", "C9_17.CCT", "C9_18.CCT"] {
            if !self.assets.tracks.contains_key(name) {
                return Err(format!("missing actual {name}"));
            }
        }
        for model in [0x23f, 0x240, 0x1c0] {
            if fighting_force_pc_core::pc_item_update_registry::callback_address(model)?.is_none() {
                return Err(format!("required item{model:x} has no source callback"));
            }
        }
        Ok(())
    }
    fn row(&mut self, slot: usize) -> Result<&mut SourceSceneObject, String> {
        self.rows
            .get_mut(slot)
            .ok_or_else(|| format!("cinematic scene slot{slot} outside canonical rows"))
    }
}
impl CanonicalIslandWorld<'_> {
    fn common(&mut self) -> crate::cinematic_scene_world::CanonicalSceneWorld<'_> {
        crate::cinematic_scene_world::CanonicalSceneWorld {
            exe: self.exe,
            tracks: &self.assets.tracks,
            rows: self.rows,
            scene_count: self.scene_count,
            items: self.items,
            effects: self.effects,
            combat: self.combat,
            sounds: self.sounds,
            shake: self.shake,
            camera_yaw: self.camera_yaw,
        }
    }
}
impl IslandWorld for CanonicalIslandWorld<'_> {
    fn set_scene_count(&mut self, count: usize) -> Result<(), String> {
        self.common().set_scene_count(count)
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
        self.common().set_scene_model(slot, model)
    }
    fn set_scene_y(&mut self, slot: usize, y: i32) -> Result<(), String> {
        self.common().set_scene_y(slot, y)
    }
    fn add_scene_roll(&mut self, slot: usize, delta: i16) -> Result<(), String> {
        self.common().add_scene_roll(slot, delta)
    }
    fn random(&mut self, source: IslandRandom) -> Result<u32, String> {
        self.common().random(source)
    }
    fn item(
        &mut self,
        model: i32,
        position: [i32; 3],
        heading: Option<u16>,
    ) -> Result<Option<usize>, String> {
        self.common().item(model, position, heading)
    }
    fn blast(&mut self, model: i32, position: [i32; 3]) -> Result<Option<usize>, String> {
        self.common().blast(model, position)
    }
    fn wreck(&mut self, model: i32, position: [i32; 3]) -> Result<Option<usize>, String> {
        self.common().wreck(model, position)
    }
    fn sound(&mut self, id: i32, volume: i32, pitch: i32) -> Result<(), String> {
        self.common().sound(id, volume, pitch)
    }
    fn shake(&mut self, first: i32, second: i32) -> Result<(), String> {
        self.common().shake(first, second)
    }
    fn sample_object(
        &mut self,
        slot: usize,
        track: &'static str,
        tick: usize,
    ) -> Result<(), String> {
        self.common().sample_object(slot, track, tick)
    }
}
impl IslandTracks for CanonicalIslandWorld<'_> {
    fn ordered_tracks(&self) -> Result<&'static [&'static str], String> {
        self.assets.cinematic.tracks()
    }
}




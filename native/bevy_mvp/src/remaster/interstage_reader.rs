//! Read the five transition loaders reached from PC 00441720. Only the
//! authenticated image is accepted here. Addresses are data, never callbacks.

use super::{InterstageDescriptor, InterstageScene};
use fighting_force_pc_core::{pc_level_data::pe_offset, pc_local_catalog};
use std::{collections::BTreeMap, ops::Deref, sync::OnceLock};

type Result<T> = std::result::Result<T, String>;
type Terrain = (&'static str, &'static str, &'static str);
type Group = (u8, &'static str);
type Model = (i32, &'static str, u8);

// Keep both the owned storage and the borrowed descriptor views for the
// life of this installation. No duplicated EXE buffer or leaked slices.
struct Catalog {
    scenes: Vec<Scene>,
    groups: Vec<Group>,
    players: Vec<Group>,
}

struct Scene {
    scene: InterstageScene,
    source: u8,
    stage: u8,
    models_wad: String,
    stage_wad: String,
    table: u32,
    terrain: Terrain,
    aliases: Vec<(i32, i32)>,
    duration: usize,
    camera_limit: usize,
    music: u8,
    models: Vec<Model>,
    tracks: Vec<&'static str>,
}

impl Scene {
    fn descriptor(&'static self, catalog: &'static Catalog) -> InterstageDescriptor {
        InterstageDescriptor {
            scene: self.scene,
            source_index: self.source,
            stage_index: self.stage,
            model_archive: &self.models_wad,
            stage_archive: &self.stage_wad,
            model_table: self.table,
            terrain: self.terrain,
            groups: &catalog.groups,
            player_groups: &catalog.players,
            aliases: &self.aliases,
            duration: self.duration,
            camera_limit: self.camera_limit,
            music: self.music,
            models: &self.models,
            tracks: &self.tracks,
        }
    }
}

pub(crate) struct Directory;
pub(crate) static INTERSTAGE: Directory = Directory;

pub(super) fn installed() -> Result<&'static [InterstageDescriptor]> {
    static DATA: OnceLock<Result<Catalog>> = OnceLock::new();
    static VIEWS: OnceLock<Vec<InterstageDescriptor>> = OnceLock::new();
    if let Some(rows) = VIEWS.get() {
        return Ok(rows);
    }
    // Don't cache a lookup before the application has installed its image.
    let image = pc_local_catalog::image()?;
    let data = DATA
        .get_or_init(|| Image(image).read())
        .as_ref()
        .map_err(Clone::clone)?;
    Ok(VIEWS.get_or_init(|| {
        data.scenes
            .iter()
            .map(|scene| scene.descriptor(data))
            .collect()
    }))
}

impl Deref for Directory {
    type Target = [InterstageDescriptor];

    fn deref(&self) -> &Self::Target {
        // Production callers already reject a missing descriptor on lookup.
        installed().unwrap_or_else(|error| {
            eprintln!("Interstage directory unavailable: {error}");
            &[]
        })
    }
}

struct Image(&'static [u8]);

impl Image {
    fn bytes(&self, va: u32, len: usize) -> Result<&'static [u8]> {
        let start = pe_offset(self.0, va)?;
        self.0
            .get(start..start + len)
            .ok_or_else(|| format!("short scene field at {va:#x}"))
    }

    fn expect(&self, va: u32, prefix: &[u8]) -> Result<()> {
        if self.bytes(va, prefix.len())? != prefix {
            return Err(format!("unexpected scene field at {va:#x}"));
        }
        Ok(())
    }

    fn operand(&self, va: u32, prefix: &[u8]) -> Result<u32> {
        self.expect(va, prefix)?;
        let data = self.bytes(va + prefix.len() as u32, 4)?;
        Ok(u32::from_le_bytes(
            data.try_into().map_err(|_| "short operand")?,
        ))
    }

    fn call(&self, va: u32) -> Result<u32> {
        Ok((va + 5).wrapping_add(self.operand(va, &[0xe8])?))
    }

    fn name(&self, va: u32, extension: &str) -> Result<&'static str> {
        let bytes = self.bytes(va, 24)?;
        let end = bytes
            .iter()
            .position(|&b| b == 0)
            .ok_or("unterminated scene name")?;
        let name = std::str::from_utf8(&bytes[..end]).map_err(|_| "invalid scene name")?;
        let name = name.strip_prefix("wads\\").unwrap_or(name);
        if name.len() > 12
            || !name.ends_with(extension)
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        {
            return Err(format!("bad {extension} record at {va:#x}"));
        }
        Ok(name)
    }

    // 00418f00 installs both WAD paths and sparse texture group pointers.
    fn archive(&self, store: u32, slot: u8) -> Result<String> {
        if self.operand(store, &[0xc7, 5])? != 0xc74d00 + u32::from(slot) * 4 {
            return Err(format!("unexpected scene WAD slot at {store:#x}"));
        }
        Ok(self
            .name(self.operand(store + 6, &[])?, ".wad")?
            .to_ascii_uppercase())
    }

    fn textures(&self) -> Result<BTreeMap<u8, &'static str>> {
        let mut groups = BTreeMap::new();
        for va in (0x418f03..0x4191c9).step_by(10) {
            let offset = self.operand(va, &[0xc7, 5])?.wrapping_sub(0xc78740);
            let name = self.name(self.operand(va + 6, &[])?, ".PDT")?;
            if offset % 4 != 0
                || offset / 4 >= 79
                || groups.insert((offset / 4) as u8, name).is_some()
            {
                return Err(format!("invalid texture slot at {va:#x}"));
            }
        }
        Ok(groups)
    }

    // 0041a590 installs map-table pointers at C6778C and terrain loaders
    // at C718CC. The last two transitions share both register values.
    fn terrain(&self, source: u8) -> Result<(u32, Terrain)> {
        let (table, loader) = match source {
            1 => (self.operand(0x41c12b, &[])?, self.operand(0x41c135, &[])?),
            2 => (
                self.operand(0x41bd5e, &[0xb9])?,
                self.operand(0x41bd63, &[0xbd])?,
            ),
            3 => (
                self.operand(0x41bd4f, &[0xbb])?,
                self.operand(0x41bd54, &[0xbf])?,
            ),
            4 | 5 => (
                self.operand(0x41c010, &[0xb9])?,
                self.operand(0x41c015, &[0xb8])?,
            ),
            _ => return Err("invalid transition index".into()),
        };
        if !(0x448000..0x448500).contains(&loader)
            || !(0x460000..0x460600).contains(&table)
            || self.call(loader + 15)? != 0x429b10
            || self.call(loader + 33)? != 0x429d40
        {
            return Err("invalid terrain binding".into());
        }
        let record = |off, ext| self.name(self.operand(loader + off, &[0x68])?, ext);
        Ok((
            table,
            (
                record(10, ".PDT")?,
                record(28, ".PBL")?,
                record(23, ".MPD")?,
            ),
        ))
    }

    fn read(&self) -> Result<Catalog> {
        use InterstageScene::*;
        let textures = self.textures()?;
        let scenes = [
            CityChase,
            NavalEscape,
            WingDeparture,
            IslandArrival,
            WingCrash,
        ]
        .into_iter()
        .enumerate()
        .map(|(i, scene)| self.scene(scene, i as u8 + 1, &textures))
        .collect::<Result<_>>()?;
        let (groups, players) = textures
            .into_iter()
            .partition(|(g, _)| !(36..=40).contains(g));
        Ok(Catalog {
            scenes,
            groups,
            players,
        })
    }

    fn scene(
        &self,
        scene: InterstageScene,
        source: u8,
        textures: &BTreeMap<u8, &'static str>,
    ) -> Result<Scene> {
        // 00441720 dispatches a loader per stage. The later comparison
        // selects a cue number only. CCT records below contain transforms.
        let i = u32::from(source);
        let dispatch = 0x4417e0 + i * 15;
        let stage = self.bytes(dispatch + 2, 1)?[0];
        self.expect(dispatch, &[0x83, 0xf8, 27 + source, 0x75, 10])?;
        let loader = self.call(dispatch + 5)?;
        if !(0x416b00..0x4172b0).contains(&loader) || self.call(loader + 8)? != 0x4434c0 {
            return Err("invalid transition loader".into());
        }
        let cue = self.operand(0x4418dd + i * 10, &[0x83, 0xf9, stage, 0x75, 5, 0xbe])?;
        let music = u8::try_from(cue).map_err(|_| "invalid scene cue")?;
        self.expect(loader + 6, &[0x6a])?;
        let bank = self.bytes(loader + 7, 1)?[0];
        let models_wad = self.archive(0x41972a + i * 10, bank)?;
        let stage_wad = self.archive(0x4195f4 + i * 10, 32 + source)?;
        let (table, terrain) = self.terrain(source)?;
        let (models, aliases, pos) = self.registrations(loader, textures)?;
        let (duration, camera_limit, pos) = self.limits(pos)?;
        let tracks = self.tracks(pos)?;
        if models.is_empty() || tracks.is_empty() || camera_limit == 0 || camera_limit > duration {
            return Err("incomplete scene resources".into());
        }
        Ok(Scene {
            scene,
            source,
            stage,
            models_wad,
            stage_wad,
            table,
            terrain,
            aliases,
            duration: duration as usize,
            camera_limit: camera_limit as usize,
            music,
            models,
            tracks,
        })
    }

    fn registrations(
        &self,
        loader: u32,
        textures: &BTreeMap<u8, &'static str>,
    ) -> Result<(Vec<Model>, Vec<(i32, i32)>, u32)> {
        let mut pos = loader
            + match self.bytes(loader + 29, 1)?[0] {
                0xa3 => 34, // WAD cursor stored from EAX
                0xd1 => 36, // or from EDX
                _ => return Err("invalid scene preamble".into()),
            };
        let mut models = Vec::new();
        let mut aliases = Vec::new();
        while self.bytes(pos, 1)?[0] == 0x6a {
            let group = self.bytes(pos + 1, 1)?[0];
            let id = self.operand(pos + 2, &[0x68])?;
            let name = self.name(self.operand(pos + 7, &[0x68])?, ".MOD")?;
            if self.call(pos + 12)? != 0x443580 || id >= 0x399 || !textures.contains_key(&group) {
                return Err(format!("invalid model binding at {pos:#x}"));
            }
            models.push((id as i32, name, group));
            pos += 17;
            if self.bytes(pos, 1)?[0] == 0x8b {
                // 004171e5 copies a pointer via EDX across stack cleanup.
                let slot = |addr: u32| {
                    let offset = addr.wrapping_sub(0xc5a6f8);
                    if offset % 4 != 0 || offset / 4 >= 0x399 {
                        return Err("invalid scene alias");
                    }
                    Ok((offset / 4) as i32)
                };
                let from = slot(self.operand(pos, &[0x8b, 0x15])?)?;
                self.expect(pos + 6, &[0x83, 0xc4, 12])?;
                let to = slot(self.operand(pos + 9, &[0x89, 0x15])?)?;
                if from != id as i32 {
                    return Err("scene alias does not reference preceding model".into());
                }
                aliases.push((to, from));
                pos += 15;
            } else {
                self.expect(pos, &[0x83, 0xc4, 12])?;
                pos += 3;
            }
        }
        Ok((models, aliases, pos))
    }

    fn limits(&self, mut pos: u32) -> Result<(u32, u32, u32)> {
        // City Chase writes two different limits. Other loaders reuse EAX.
        let (duration, camera_limit) = if self.bytes(pos, 1)?[0] == 0xb8 {
            let frames = self.operand(pos, &[0xb8])?;
            if self.operand(pos + 5, &[0xa3])? != 0xc74cfc
                || self.operand(pos + 10, &[0xa3])? != 0xc78704
            {
                return Err("invalid shared scene limit".into());
            }
            pos += 15;
            (frames, frames)
        } else {
            if self.operand(pos, &[0xc7, 5])? != 0xc78704
                || self.operand(pos + 10, &[0xc7, 5])? != 0xc74cfc
            {
                return Err("invalid scene limits".into());
            }
            let duration = self.operand(pos + 6, &[])?;
            let camera = self.operand(pos + 16, &[])?;
            pos += 20;
            (duration, camera)
        };
        Ok((duration, camera_limit, pos))
    }

    fn tracks(&self, mut pos: u32) -> Result<Vec<&'static str>> {
        let mut tracks = Vec::new();
        while self.bytes(pos, 1)?[0] == 0x68 {
            let name = self.name(self.operand(pos, &[0x68])?, ".CCT")?;
            if self.call(pos + 5)? != 0x443390
                || self.operand(pos + 10, &[0x83, 0xc4, 4, 0xa3])?
                    != 0xc79860 + tracks.len() as u32 * 4
            {
                return Err(format!("invalid track registration at {pos:#x}"));
            }
            tracks.push(name);
            pos += 18;
        }
        self.expect(pos, &[0xc3])?;
        Ok(tracks)
    }
}



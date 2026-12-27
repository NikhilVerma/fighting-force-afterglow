//! Resource rows for the opening scene and both finales. The distributed app
//! reads them out of the player's own FFORCE.EXE, which the core has already
//! authenticated. Those bytes are data here: nothing from them runs. Any
//! instruction outside the recovered loader format is an error, never a guess.
use fighting_force_pc_core::pc_asset_repository::AssetRepository;
use std::{collections::BTreeMap, sync::OnceLock};



#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scene { Introduction, Island, Prison }

/// Rows keep the order in which the PC loads them.
#[derive(Debug, PartialEq)]
pub(crate) struct SceneCatalog {
    /// Model ID, record, texture group and draw callback address.
    pub models: Vec<(i32, &'static str, u8, u32)>,
    pub tracks: Vec<&'static str>,
    /// Sky, terrain and map records in the stage archive.
    pub terrain: [&'static str; 3],
    /// PC address of the map's model table.
    pub model_table: u32,
    /// Texture directory shared by every scene.
    directory: BTreeMap<u8, &'static str>,
}
impl SceneCatalog {
    /// 004292b0 visits the directory in group order and loads each record that
    /// the scene's stage archive contains. As in the numbered stages, only the
    /// original archive decides: page order stays put when a mod replaces bytes.
    pub(crate) fn textures(&self, repo: &AssetRepository, archive: &str) -> Result<Vec<(u8, &'static str)>, String> {
        #[cfg(feature = "owner-data")]
        let present = {
            let records = repo.installed_record_names(archive)?;
            move |name: &str| records.contains(name)
        };
        // The private directory already lists just this scene's records.
        
        let groups = self.directory.iter().filter(|(_, name)| present(name))
            .map(|(&group, &name)| (group, name)).collect::<Vec<_>>();
        if groups.is_empty() {
            return Err(format!("{archive} has no PC texture records"));
        }
        Ok(groups)
    }
}

pub(crate) fn scene(scene: Scene) -> Result<&'static SceneCatalog, String> {
    static SCENES: OnceLock<Result<[SceneCatalog; 3], String>> = OnceLock::new();
    let scenes = match SCENES.get() {
        Some(scenes) => scenes,
        None => {
            // A missing installation is not cached, so a later install can work.
            #[cfg(feature = "owner-data")]
            let image = fighting_force_pc_core::pc_local_catalog::image()?;
            #[cfg(feature = "owner-data")]
            { SCENES.get_or_init(|| installed::read(image).map(|scenes| scenes.map(|s| s.catalog))) }
            
        }
    };
    scenes.as_ref().map(|scenes| &scenes[scene as usize]).map_err(Clone::clone)
}



#[cfg(feature = "owner-data")]
mod installed {
    use super::SceneCatalog;
    use fighting_force_pc_core::pc_level_data::pe_offset;
    use std::collections::{BTreeMap, BTreeSet};

    /// PC scene index, model archive slot, and the loader's first and last byte.
    /// 00441720 selects the loader by scene index.
    const SCENES: [(u32, u8, u32, u32); 3] = [
        (27, 0x43, 0x4166f0, 0x416af6),
        (33, 0x49, 0x4172b0, 0x41748b),
        (34, 0x4a, 0x417490, 0x4175f4),
    ];
    // Zero-filled tables that 0041a590 writes at startup.
    const MODEL_TABLES: u32 = 0xc67720;
    const TERRAIN_LOADERS: u32 = 0xc71860;
    const DRAW_CALLBACKS: u32 = 0xc72780;
    const MODEL_SLOTS: u32 = 0xc5a6f8;
    const MODEL_COUNT: u32 = 0x399;
    const TRACK_SLOTS: u32 = 0xc79860;
    const ARCHIVE_CURSOR: u32 = 0xc6d874;
    /// Scene lengths and player start values. The timelines own these.
    const SETTINGS: [u32; 6] = [0xc74cfc, 0xc78704, 0xc6a528, 0xc6a530, 0xc6a61c, 0xc6a624];

    /// What a loader registers, beside the rows that the app uses.
    pub(super) struct Installed {
        pub catalog: SceneCatalog,
        /// Pointer copies, as (destination model, source model).
        #[cfg_attr(not(test), allow(dead_code))]
        pub aliases: Vec<(i32, i32)>,
        /// Player kind, animation, character and texture group.
        #[cfg_attr(not(test), allow(dead_code))]
        pub players: Vec<(u8, &'static str, &'static str, u8)>,
    }

    pub(super) fn read(exe: &'static [u8]) -> Result<[Installed; 3], String> {
        let startup = startup_stores(exe)?;
        let directory = textures(exe)?;
        let [a, b, c] = SCENES.map(|row| scene(exe, row, &startup, &directory));
        Ok([a?, b?, c?])
    }

    fn bytes(exe: &'static [u8], start: u32, end: u32) -> Result<&'static [u8], String> {
        let at = pe_offset(exe, start)?;
        exe.get(at..at + (end - start) as usize).ok_or_else(|| format!("short PC data at {start:#x}"))
    }
    fn word(bytes: &[u8]) -> Result<u32, String> {
        Ok(u32::from_le_bytes(*bytes.first_chunk().ok_or("truncated PC operand")?))
    }
    fn record(exe: &'static [u8], address: u32, extension: &str) -> Result<&'static str, String> {
        let field = bytes(exe, address, address + 13)?;
        let end = field.iter().position(|&b| b == 0).ok_or("unterminated PC record name")?;
        std::str::from_utf8(&field[..end]).ok()
            .filter(|name| name.strip_suffix(extension).is_some_and(|stem| !stem.is_empty()
                && stem.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')))
            .ok_or_else(|| format!("invalid {extension} record name at {address:#x}"))
    }

    /// 00418f00 names a texture record per group. 004292b0 later loads, in
    /// group order, each one that the scene's stage archive contains.
    fn textures(exe: &'static [u8]) -> Result<BTreeMap<u8, &'static str>, String> {
        let mut groups = BTreeMap::new();
        for row in bytes(exe, 0x418f03, 0x4191c9)?.chunks_exact(10) {
            let slot = word(&row[2..])?.wrapping_sub(0xc78740);
            if row[..2] != [0xc7, 0x05] || slot % 4 != 0 || slot / 4 >= 79
                || groups.insert((slot / 4) as u8, record(exe, word(&row[6..])?, ".PDT")?).is_some() {
                return Err("unexpected PC texture directory".into());
            }
        }
        Ok(groups)
    }

    fn scene(exe: &'static [u8], (index, archive, start, end): (u32, u8, u32, u32),
        startup: &BTreeMap<u32, u32>, directory: &BTreeMap<u8, &'static str>) -> Result<Installed, String> {
        let stored = |table: u32, slot: u32| startup.get(&(table + slot * 4)).copied()
            .ok_or_else(|| format!("no PC table value for scene{index} slot{slot:x}"));
        let rows = Loader::run(exe, start, end, archive)?;
        let mut ids = BTreeSet::new();
        let mut models = Vec::with_capacity(rows.models.len());
        for (id, record, group) in rows.models {
            if !ids.insert(id) || !directory.contains_key(&group) {
                return Err(format!("invalid model{id:x} in PC scene{index}"));
            }
            models.push((id as i32, record, group, stored(DRAW_CALLBACKS, id)?));
        }
        let mut aliases = Vec::new();
        for (target, source) in rows.aliases {
            if !ids.contains(&source) || ids.contains(&target) {
                return Err(format!("invalid model alias{target:x} in PC scene{index}"));
            }
            aliases.push((target as i32, source as i32));
        }
        if rows.animations.len() != rows.characters.len() || rows.tracks.is_empty() {
            return Err(format!("incomplete PC scene{index}"));
        }
        let players = rows.animations.into_iter().zip(rows.characters)
            .map(|((kind, animation), (owner, character, group))| {
                let kind = u8::try_from(kind).ok().filter(|_| kind == owner && directory.contains_key(&group))
                    .ok_or_else(|| format!("mismatched player files in PC scene{index}"))?;
                Ok((kind, animation, character, group))
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Installed {
            catalog: SceneCatalog {
                models,
                tracks: rows.tracks,
                terrain: terrain(exe, stored(TERRAIN_LOADERS, index)?)?,
                model_table: stored(MODEL_TABLES, index)?,
                directory: directory.clone(),
            },
            aliases,
            players,
        })
    }

    /// CALL reset; PUSH palette; PUSH sky; CALL; PUSH map; PUSH terrain; CALL; RET.
    fn terrain(exe: &'static [u8], start: u32) -> Result<[&'static str; 3], String> {
        let code = bytes(exe, start, start + 0x2a)?;
        let call = |at: usize| Ok::<_, String>((start + at as u32 + 5).wrapping_add(word(&code[at + 1..])?));
        let shape = [(0, 0xe8), (5, 0x68), (10, 0x68), (15, 0xe8), (23, 0x68), (28, 0x68), (33, 0xe8), (41, 0xc3)];
        if shape.iter().any(|&(at, op)| code[at] != op) || code[20..23] != [0x83, 0xc4, 8] || code[38..41] != [0x83, 0xc4, 8]
            || [call(0)?, call(15)?, call(33)?] != [0x428da0, 0x429b10, 0x429d40] {
            return Err(format!("unexpected PC terrain loader at {start:#x}"));
        }
        record(exe, word(&code[6..])?, ".PPL")?;
        Ok([
            record(exe, word(&code[11..])?, ".PDT")?,
            record(exe, word(&code[29..])?, ".PBL")?,
            record(exe, word(&code[24..])?, ".MPD")?,
        ])
    }

    #[derive(Default)]
    struct Loader {
        models: Vec<(u32, &'static str, u8)>,
        aliases: Vec<(u32, u32)>,
        animations: Vec<(u32, &'static str)>,
        characters: Vec<(u32, &'static str, u8)>,
        tracks: Vec<&'static str>,
    }
    enum Accumulator { Unknown, Number, Track(&'static str) }

    impl Loader {
        /// Follow one straight-line scene loader to its RET.
        fn run(exe: &'static [u8], start: u32, end: u32, archive: u8) -> Result<Self, String> {
            let code = bytes(exe, start, end)?;
            let mut rows = Self::default();
            // Open the model archive, then advance the cursor past its bytes.
            let opened = (start + 13).wrapping_add(word(&code[9..])?);
            let mut at = match code[0x1d..] {
                [0xa3, ..] => 0x22,
                [0xd1, 0x89, 0x15, ..] => 0x24,
                _ => 0,
            };
            if code[..9] != [0xa1, 0x74, 0xd8, 0xc6, 0x00, 0x50, 0x6a, archive, 0xe8] || opened != 0x4434c0
                || at == 0 || word(&code[at - 4..])? != ARCHIVE_CURSOR {
                return Err(format!("unexpected PC scene archive at {start:#x}"));
            }
            let mut args = Vec::with_capacity(3);
            let mut cleanup = None;
            let mut eax = Accumulator::Unknown;
            let mut edx = None;
            while at < code.len() {
                let here = start + at as u32;
                let fail = || format!("unexpected PC scene loader data at {here:#x}");
                let slot = |address: u32| {
                    let offset = address.wrapping_sub(MODEL_SLOTS);
                    (offset % 4 == 0 && offset / 4 < MODEL_COUNT).then_some(offset / 4).ok_or_else(fail)
                };
                let group = |value: u32| u8::try_from(value).map_err(|_| fail());
                at += match &code[at..] {
                    [0x6a, value, ..] if *value < 128 && cleanup.is_none() => { args.push(u32::from(*value)); 2 }
                    [0x68, rest @ ..] if cleanup.is_none() => { args.push(word(rest)?); 5 }
                    [0xe8, rest @ ..] if cleanup.is_none() => {
                        eax = Accumulator::Unknown;
                        edx = None;
                        match ((here + 5).wrapping_add(word(rest)?), args.as_slice()) {
                            (0x443580, &[g, id, name]) if id < MODEL_COUNT =>
                                rows.models.push((id, record(exe, name, ".MOD")?, group(g)?)),
                            (0x431ad0, &[kind, name]) => rows.animations.push((kind, record(exe, name, ".ADT")?)),
                            (0x443680, &[g, kind, name]) =>
                                rows.characters.push((kind, record(exe, name, ".ACH")?, group(g)?)),
                            (0x443390, &[name]) => eax = Accumulator::Track(record(exe, name, ".CCT")?),
                            _ => return Err(fail()),
                        }
                        cleanup = Some(args.len() as u8 * 4);
                        args.clear();
                        5
                    }
                    [0x83, 0xc4, size, ..] if cleanup == Some(*size) => { cleanup = None; 3 }
                    // 004172b0 copies one model pointer between two slots.
                    [0x8b, 0x15, rest @ ..] => { edx = Some(slot(word(rest)?)?); 6 }
                    [0x89, 0x15, rest @ ..] => {
                        rows.aliases.push((slot(word(rest)?)?, edx.take().ok_or_else(fail)?));
                        6
                    }
                    [0xb8, ..] if !matches!(eax, Accumulator::Track(_)) => { eax = Accumulator::Number; 5 }
                    [0xa3, rest @ ..] => {
                        let address = word(rest)?;
                        match eax {
                            Accumulator::Track(name) if address == TRACK_SLOTS + rows.tracks.len() as u32 * 4 => {
                                rows.tracks.push(name);
                                eax = Accumulator::Unknown;
                            }
                            Accumulator::Number if SETTINGS.contains(&address) => {}
                            _ => return Err(fail()),
                        }
                        5
                    }
                    [0xc7, 0x05, rest @ ..] if SETTINGS.contains(&word(rest)?) => 10,
                    [0xc3] if args.is_empty() && cleanup.is_none() && !matches!(eax, Accumulator::Track(_)) =>
                        return Ok(rows),
                    _ => return Err(fail()),
                };
            }
            Err(format!("unterminated PC scene loader at {start:#x}"))
        }
    }

    /// Every 32-bit constant that 0041a590 stores, by address. It has no
    /// branches or calls. Later startup routines also write the draw table, but
    /// for none of these scenes' models. See the parity note in cinematics.md.
    fn startup_stores(exe: &'static [u8]) -> Result<BTreeMap<u32, u32>, String> {
        const START: u32 = 0x41a590;
        const EAX: usize = 0;
        const ECX: usize = 1;
        const EDI: usize = 7;
        let code = bytes(exe, START, 0x41c179)?;
        let mut stores = BTreeMap::new();
        let mut regs = [None::<u32>; 8];
        let watched = |address: u32| [(MODEL_TABLES, 36), (TERRAIN_LOADERS, 36), (DRAW_CALLBACKS, MODEL_COUNT)]
            .iter().any(|&(base, count)| address + 3 >= base && address < base + count * 4);
        let mut at = 0;
        while at < code.len() {
            let fail = || format!("unexpected PC startup data at {:#x}", START + at as u32);
            let register = |modrm: u8| (modrm & 0xc7 == 5).then_some(usize::from(modrm >> 3)).ok_or_else(fail);
            let mut store = |address: u32, value: Option<u32>| {
                if watched(address) {
                    if address % 4 != 0 { return Err(fail()); }
                    stores.insert(address, value.ok_or_else(fail)?);
                }
                Ok(())
            };
            // Smaller stores belong to other tables.
            let narrow = |address: u32| if watched(address) { Err(fail()) } else { Ok(()) };
            at += match &code[at..] {
                [0xc3] => return Ok(stores),
                [0x50..=0x53 | 0x55..=0x57, ..] => 1,
                [op @ (0x58..=0x5b | 0x5d..=0x5f), ..] => { regs[usize::from(op & 7)] = None; 1 }
                [op @ (0xb8..=0xbb | 0xbd..=0xbf), rest @ ..] => { regs[usize::from(op & 7)] = Some(word(rest)?); 5 }
                [op @ 0xb0..=0xb3, value, ..] => {
                    let register = &mut regs[usize::from(op & 3)];
                    *register = register.map(|old| old & !0xff | u32::from(*value));
                    2
                }
                [0x31 | 0x33, modrm @ 0xc0..=0xff, ..] if modrm >> 3 & 7 == modrm & 7 => {
                    regs[usize::from(modrm & 7)] = Some(0);
                    2
                }
                [0xa3, rest @ ..] => { store(word(rest)?, regs[EAX])?; 5 }
                [0x89, modrm, rest @ ..] => { store(word(rest)?, regs[register(*modrm)?])?; 6 }
                [0xc7, 0x05, rest @ ..] => { store(word(rest)?, Some(word(rest.get(4..).ok_or_else(fail)?)?))?; 10 }
                [0xa2, rest @ ..] => { narrow(word(rest)?)?; 5 }
                [0x88, modrm, rest @ ..] => { register(*modrm)?; narrow(word(rest)?)?; 6 }
                [0xc6, 0x05, rest @ ..] => { narrow(word(rest)?)?; 7 }
                [0x66, 0xa3, rest @ ..] => { narrow(word(rest)?)?; 6 }
                [0x66, 0x89, modrm, rest @ ..] => { register(*modrm)?; narrow(word(rest)?)?; 7 }
                [0x66, 0xc7, 0x05, rest @ ..] => { narrow(word(rest)?)?; 9 }
                [0xf3, 0xab, ..] => {
                    let count = regs[ECX].filter(|&count| count <= 0x1000).ok_or_else(fail)?;
                    let target = regs[EDI].ok_or_else(fail)?;
                    for i in 0..count { store(target.wrapping_add(i * 4), regs[EAX])?; }
                    regs[EDI] = Some(target.wrapping_add(count * 4));
                    regs[ECX] = Some(0);
                    2
                }
                [0x66, 0xab, ..] => {
                    let target = regs[EDI].ok_or_else(fail)?;
                    narrow(target)?;
                    regs[EDI] = Some(target.wrapping_add(2));
                    2
                }
                [0xaa, ..] => {
                    let target = regs[EDI].ok_or_else(fail)?;
                    narrow(target)?;
                    regs[EDI] = Some(target.wrapping_add(1));
                    1
                }
                _ => return Err(fail()),
            };
        }
        Err("unterminated PC startup tables".into())
    }
}



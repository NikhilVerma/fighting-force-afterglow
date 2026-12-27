//! Numbered PC stage assets at the boundary between WAD files and Bevy content.
//!
//! This catalog describes files that are present. It does not imply that a
//! stage has gameplay rules, model callbacks, or a Bevy scene implementation.

use fighting_force_pc_core::{pc_asset_repository::AssetRepository, pc_assets};
use std::{fs, path::Path};

/// Campaign stage index, WAD suffix, MPD model table, and event stream from
/// PC 0041a590. The Stage 22 WAD name is installed by 0041fcf0.
const CAMPAIGN_STAGES: [(&str, u32, u32); 25] = [
    ("11", 0x0046_00a0, 0x0046_3890),
    ("12", 0x0046_0110, 0x0046_3ac0),
    ("13", 0x0046_0138, 0x0046_3d58),
    ("14", 0x0046_0150, 0x0046_4030),
    ("15", 0x0046_0168, 0x0046_4198),
    ("21", 0x0046_0178, 0x0046_4310),
    ("22", 0x0046_01b8, 0x0046_47d0),
    ("31", 0x0046_0208, 0x0046_47f8),
    ("32A", 0x0046_0288, 0x0046_4bc8),
    ("32B", 0x0046_02c8, 0x0046_4e68),
    ("33", 0x0046_0308, 0x0046_5308),
    ("33A", 0x0046_0338, 0x0046_5610),
    ("41", 0x0046_0390, 0x0046_5868),
    ("42", 0x0046_0390, 0x0046_5b58),
    ("51", 0x0046_03d8, 0x0046_5b88),
    ("61", 0x0046_03f8, 0x0046_5e50),
    ("62", 0x0046_0448, 0x0046_61c8),
    ("63", 0x0046_0488, 0x0046_6538),
    ("64", 0x0046_04b8, 0x0046_6978),
    ("65", 0x0046_04e8, 0x0046_6b50),
    ("66", 0x0046_03f8, 0x0046_7468),
    ("67", 0x0046_0448, 0x0046_7490),
    ("71", 0x0046_0500, 0x0046_6d40),
    ("72", 0x0046_0538, 0x0046_7160),
    ("73", 0x0046_0548, 0x0046_7418),
];

#[cfg(feature = "owner-data")]
#[path = "stage_starts.rs"]
mod stage_starts;


#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StageStartPose {
    pub x_units: i16,
    pub z_units: i16,
    pub heading_index: u16,
    pub camera_heading: i16,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct StageId(String);

impl StageId {
    /// MPD placements which PC 00431ba0 puts in its dynamic item pool.
    /// Each placement consumes one 00453610 word for its initial heading.
    pub fn initial_item_placements(
        &self,
        repository: &AssetRepository,
        game_root: &Path,
    ) -> Result<Vec<BoundStagePlacement>, String> {
        let mpd = repository.read_record(&self.stage_wad(), &self.terrain_record("MPD"))?;
        let exe = pc_assets::installed_image(game_root)?;
        Ok(StageMap::parse(&mpd.region[..mpd.declared_len])?
            .bind_models(
                &exe,
                self.model_table_va().ok_or("stage model table missing")?,
            )?
            .into_iter()
            .filter(|placement| {
                fighting_force_pc_core::pc_stage_initial_state::is_initial_free_item_model(placement.model_id)
            })
            .collect())
    }

    /// Source-ordered world preparation for recovered initializer families.
    /// The incoming stream belongs to the session; a stage does not reseed it.
    pub fn initial_world_plan(
        &self, repository: &AssetRepository, game_root: &Path,
        incoming_rng: u32, current_heading: i16,
    ) -> Result<Option<fighting_force_pc_core::pc_ordered_stage_map::OrderedMapInit>, String> {
        if !matches!(self.as_str(), "12" | "13" | "14" | "15" | "22" | "31" | "32A" | "32B" | "33" | "33A" | "41" | "42" | "51" | "61" | "62" | "63" | "64" | "65" | "66" | "67" | "71" | "72" | "73") { return Ok(None); }
        let mpd = repository.read_record(&self.stage_wad(), &self.terrain_record("MPD"))?;
        let exe = pc_assets::installed_image(game_root)?;
        let map = fighting_force_pc_core::pc_level_data::stage_map_with_model_table(
            &exe, &mpd.region[..mpd.declared_len], self.model_table_va().ok_or("stage model table missing")?)?;
        fighting_force_pc_core::pc_ordered_map_assets::initialize_bound_map_for_stage(
            &exe, &map, incoming_rng, current_heading,self.campaign_index()).map(Some)
    }

    pub fn source_start_pose(&self) -> Result<StageStartPose, String> {
        let index = self
            .campaign_index()
            .ok_or_else(|| format!("stage {} is absent from PC 0041a590 campaign table", self.0))?;
        #[cfg(feature = "owner-data")]
        let starts = {
            static STARTS: std::sync::OnceLock<Result<stage_starts::Starts, String>> =
                std::sync::OnceLock::new();
            let image = fighting_force_pc_core::pc_local_catalog::image()?;
            STARTS
                .get_or_init(|| stage_starts::read(image))
                .as_ref()
                .map_err(Clone::clone)?
        };
        
        let (x_units, z_units, heading) = starts
            .get(index)
            .copied()
            .ok_or_else(|| format!("stage {} PC start pose is not recovered", self.0))?;
        Ok(StageStartPose {
            x_units,
            z_units,
            heading_index: heading as u16,
            camera_heading: heading.wrapping_sub(0x400).wrapping_mul(32),
        })
    }
    pub fn parse(value: &str) -> Result<Self, String> {
        let bytes = value.as_bytes();
        if (bytes.len() == 2 || bytes.len() == 3)
            && bytes[..2].iter().all(u8::is_ascii_digit)
            && (bytes.len() == 2 || bytes[2].is_ascii_uppercase())
        {
            Ok(Self(value.to_owned()))
        } else {
            Err(format!("invalid numbered stage {value:?}"))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn stage_wad(&self) -> String {
        format!("STAGE{}.WAD", self.0)
    }

    pub fn terrain_record(&self, extension: &str) -> String {
        format!("STG{}.{}", self.0, extension)
    }

    pub fn models_wad(&self) -> String {
        // Both subway stages use the 00414970 model loader and archive.
        match self.as_str() {
            "32A" | "32B" => "MODELS32.WAD".into(),
            "33A" => "MODEL33A.WAD".into(),
            "42" => "MODELS41.WAD".into(),
            _ => format!("MODELS{}.WAD", self.0),
        }
    }

    pub fn characters_wad(&self) -> String {
        format!("CHARS{}.WAD", self.0)
    }

    // PC0042d820 indexes the explicit0041fcf0 path table, not the
    // stage suffix. Unused branch-specific files also exist in the install.
    fn level_data_suffix(&self) -> &str {
        match self.as_str() { "32B" => "32A", "67" => "66", _ => self.as_str() }
    }

    pub fn level_int(&self) -> String {
        format!("LEV{}.INT", self.level_data_suffix())
    }

    pub fn level_mvs(&self) -> String {
        format!("LEV{}.MVS", self.level_data_suffix())
    }

    pub fn campaign_index(&self) -> Option<usize> {
        CAMPAIGN_STAGES.iter().position(|(id, _, _)| *id == self.0)
    }

    /// PC 0042fc30 shows the area at 0046c3b8[009522f4]. 0042ec10
    /// commits that selection as the campaign index. Index 25 is the end
    /// sequence, so it has no area in the playable catalog.
    pub fn menu_title(&self) -> String {
        let Some(index) = self.campaign_index() else {
            return format!("Stage {}", self.0);
        };
        #[cfg(feature = "owner-data")]
        let name = fighting_force_pc_core::pc_local_catalog::image()
            .ok()
            .and_then(|exe| stage_starts::selector_name(exe, index));
        
        match name {
            Some(name) => format!("Stage {} · {name}", self.0),
            None => format!("Stage {}", self.0),
        }
    }

    /// PC 00441c60's return-code-two campaign branch. Some later routes use
    /// 00c5b578 and cannot be selected from the archive suffix alone.
    pub fn next_campaign_stage(&self) -> Result<Option<Self>, String> {
        let index = self
            .campaign_index()
            .ok_or_else(|| format!("stage {} is absent from PC 0041a590 campaign table", self.0))?;
        let next = match index {
            6 | 14 => {
                return Err(format!(
                    "stage {} handoff needs a retained PC 00c5b578 route selection",
                    self.0
                ));
            }
            7 | 9 | 11 => 12,
            15 => 20,
            16 => 21,
            17 | 18 => 22,
            19 => 16,
            20 => 17,
            21 => 18,
            _ => index + 1,
        };
        Ok(CAMPAIGN_STAGES
            .get(next)
            .map(|(id, _, _)| Self((*id).to_owned())))
    }

    pub fn next_campaign_stage_with_route(&self, route: u8) -> Result<Option<Self>, String> {
        let index = self.campaign_index()
            .ok_or_else(|| format!("stage {} is absent from PC campaign table", self.0))?;
        if matches!(index, 6 | 14) {
            let next = fighting_force_pc_core::pc_stage_progression::routed_campaign_successor(index, route)?;
            return Ok(CAMPAIGN_STAGES.get(next).map(|(id, _, _)| Self((*id).to_owned())));
        }
        self.next_campaign_stage()
    }

    /// Model-code lookup array installed by PC 0041a590 for this stage.
    pub fn model_table_va(&self) -> Option<u32> {
        self.campaign_index().map(|index| CAMPAIGN_STAGES[index].1)
    }

    /// Event stream selected by PC 0041a590 for this stage.
    pub fn script_va(&self) -> Option<u32> {
        self.campaign_index().map(|index| CAMPAIGN_STAGES[index].2)
    }
}

pub fn campaign_stages() -> Vec<StageId> {
    CAMPAIGN_STAGES
        .iter()
        .map(|(id, _, _)| StageId((*id).to_owned()))
        .collect()
}



/// Discover numbered stages from the original installation, in filename order.
/// This is asset inventory, not the executable's campaign progression order.
pub fn discover(game_root: &Path) -> Result<Vec<StageId>, String> {
    let directory = game_root.join("WADS");
    let mut stages = fs::read_dir(&directory)
        .map_err(|error| format!("{}: {error}", directory.display()))?
        .map(|entry| {
            let entry = entry.map_err(|error| error.to_string())?;
            let filename = entry.file_name();
            let filename = filename.to_string_lossy();
            let Some(suffix) = filename
                .strip_prefix("STAGE")
                .and_then(|name| name.strip_suffix(".WAD"))
            else {
                return Ok(None);
            };
            Ok(StageId::parse(suffix).ok())
        })
        .filter_map(|result: Result<Option<StageId>, String>| result.transpose())
        .collect::<Result<Vec<_>, _>>()?;
    stages.sort();
    stages.dedup();
    Ok(stages)
}

#[derive(Debug)]
pub struct StageSource {
    pub id: StageId,
    pub map_bytes: usize,
    pub terrain_pbl_bytes: usize,
    pub placements: usize,
    pub collision_records: usize,
    pub backdrop_records: Vec<String>,
    pub texture_records: Vec<String>,
    pub model_wad_bytes: Option<usize>,
    pub character_wad_bytes: Option<usize>,
    pub level_int_bytes: Option<usize>,
    pub level_mvs_bytes: Option<usize>,
}

impl StageSource {
    /// Load the stage's named source files through mod-aware repository lookup.
    /// File presence is a prerequisite for Bevy loading, not proof of playability.
    pub fn load(repository: &AssetRepository, id: StageId) -> Result<Self, String> {
        let stage_wad = id.stage_wad();
        let read_record = |extension: &str| {
            repository
                .read_record(&stage_wad, &id.terrain_record(extension))
                .map_err(|error| format!("stage {} {extension}: {error}", id.as_str()))
        };
        let map = read_record("MPD")?;
        let palette = read_record("PBL")?;
        let decoded_map = StageMap::parse(&map.region[..map.declared_len])?;
        let (wad, _) = repository.read_wad(&stage_wad)?;
        let records = wad_record_names(&wad)?;
        let backdrop_records = records
            .iter()
            .filter(|name| name.starts_with("STG") && name.ends_with(".PDT"))
            .cloned()
            .collect();
        let texture_records = records
            .iter()
            .filter(|name| name.starts_with("STAGE") && name.ends_with(".PDT"))
            .cloned()
            .collect();
        let read_wad = |name: String| {
            repository
                .read_wad(&name)
                .map(|(bytes, _)| bytes.len())
                .map_err(|error| format!("stage {} {name}: {error}", id.as_str()))
        };
        Ok(Self {
            model_wad_bytes: read_wad(id.models_wad()).ok(),
            character_wad_bytes: read_wad(id.characters_wad()).ok(),
            level_int_bytes: read_wad(id.level_int()).ok(),
            level_mvs_bytes: read_wad(id.level_mvs()).ok(),
            map_bytes: map.declared_len,
            terrain_pbl_bytes: palette.declared_len,
            placements: decoded_map.placements.len(),
            collision_records: decoded_map.collisions.len(),
            backdrop_records,
            texture_records,
            id,
        })
    }

    /// Decode the shared 64x64 terrain tile format for a concrete stage.
    /// The PC may read beyond a PBL record's declared length into its WAD
    /// allocation, so use the repository's full source region here.
    pub fn terrain(
        repository: &AssetRepository,
        id: &StageId,
    ) -> Result<pc_assets::RgbaSheet, String> {
        let archive = id.stage_wad();
        let pbl = repository.read_record(&archive, &id.terrain_record("PBL"))?;
        let mpd = repository.read_record(&archive, &id.terrain_record("MPD"))?;
        let pbl = pbl
            .region
            .get(..512 + 256 * 256)
            .ok_or_else(|| format!("stage {} PBL source region is short", id.as_str()))?;
        pc_assets::stage_terrain(pbl, &mpd.region[..mpd.declared_len])
            .map_err(|error| format!("stage {} terrain: {error}", id.as_str()))
    }
}

/// The common MPD record envelope. Model IDs and collision responses are
/// stage-specific executable data; this boundary leaves those bytes intact.
pub struct StageMap {
    pub placements: Vec<StagePlacement>,
    pub collisions: Vec<StageCollision>,
}

pub struct StagePlacement {
    pub source_offset: usize,
    pub model_code: u8,
    pub x_fixed: i32,
    pub z_fixed: i32,
}

pub struct StageCollision {
    pub source_offset: usize,
    pub type_code: u8,
    pub raw_bounds: [i16; 4],
}

pub struct BoundStagePlacement {
    pub source: StagePlacement,
    pub model_id: i16,
}

impl StageMap {
    pub fn parse(mpd: &[u8]) -> Result<Self, String> {
        if mpd.len() < 0x2002 {
            return Err("MPD is shorter than its 64x64 terrain table".into());
        }
        let mut cursor = 0x2000;
        let mut placements = Vec::new();
        while mpd.get(cursor) != Some(&0xff) {
            let row = mpd
                .get(cursor..cursor + 5)
                .ok_or("truncated MPD placement")?;
            let source_coord = |start: usize| i16::from_be_bytes([row[start], row[start + 1]]);
            placements.push(StagePlacement {
                source_offset: cursor,
                model_code: row[0],
                // 00431ba0 scales the big-endian MPD short by -8 and stores
                // a 16.16 world position. Stage 12 runtime confirms this.
                x_fixed: i32::from(source_coord(1))
                    .checked_mul(-0x80000)
                    .ok_or("MPD X position overflow")?,
                z_fixed: i32::from(source_coord(3))
                    .checked_mul(-0x80000)
                    .ok_or("MPD Z position overflow")?,
            });
            cursor += 5;
        }
        cursor += 1;
        let mut collisions = Vec::new();
        while mpd.get(cursor) != Some(&0xff) {
            let row = mpd
                .get(cursor..cursor + 9)
                .ok_or("truncated MPD collision")?;
            let raw_bounds = std::array::from_fn(|index| {
                let at = 1 + index * 2;
                i16::from_be_bytes([row[at], row[at + 1]])
            });
            collisions.push(StageCollision {
                source_offset: cursor,
                type_code: row[0],
                raw_bounds,
            });
            cursor += 9;
        }
        if cursor + 1 != mpd.len() {
            return Err(format!("MPD trailing or truncated data at {cursor:#x}"));
        }
        Ok(Self {
            placements,
            collisions,
        })
    }

    pub fn bind_models(
        self,
        executable: &[u8],
        model_table_va: u32,
    ) -> Result<Vec<BoundStagePlacement>, String> {
        self.placements
            .into_iter()
            .map(|source| {
                let address = model_table_va
                    .checked_sub(2)
                    .and_then(|base| base.checked_add(u32::from(source.model_code) * 2))
                    .ok_or("MPD model table address overflow")?;
                let offset = pe_offset(executable, address)?;
                let bytes: [u8; 2] = executable
                    .get(offset..offset + 2)
                    .ok_or("short model table entry")?
                    .try_into()
                    .map_err(|_| "short model table entry")?;
                Ok(BoundStagePlacement {
                    source,
                    model_id: i16::from_le_bytes(bytes),
                })
            })
            .collect()
    }
}

fn pe_offset(executable: &[u8], va: u32) -> Result<usize, String> {
    let short = |at: usize| -> Result<usize, String> {
        let bytes: [u8; 2] = executable
            .get(at..at + 2)
            .ok_or("short PE word")?
            .try_into()
            .map_err(|_| "short PE word")?;
        Ok(u16::from_le_bytes(bytes) as usize)
    };
    let long = |at: usize| -> Result<usize, String> {
        let bytes: [u8; 4] = executable
            .get(at..at + 4)
            .ok_or("short PE dword")?
            .try_into()
            .map_err(|_| "short PE dword")?;
        Ok(u32::from_le_bytes(bytes) as usize)
    };
    if executable.get(..2) != Some(b"MZ") {
        return Err("model table source is not a PE executable".into());
    }
    let pe = long(0x3c)?;
    if executable.get(pe..pe + 4) != Some(b"PE\0\0") {
        return Err("invalid PE signature".into());
    }
    let section_count = short(pe + 6)?;
    let optional_size = short(pe + 20)?;
    let image_base = long(pe + 24 + 28)?;
    let rva = usize::try_from(va)
        .map_err(|_| "model table VA exceeds host address size")?
        .checked_sub(image_base)
        .ok_or("model table VA below image base")?;
    for index in 0..section_count {
        let entry = pe + 24 + optional_size + index * 40;
        let section_rva = long(entry + 12)?;
        let raw_size = long(entry + 16)?;
        if rva >= section_rva && rva - section_rva < raw_size {
            return Ok(long(entry + 20)? + rva - section_rva);
        }
    }
    Err(format!("model table VA {va:#x} is outside PE sections"))
}

fn wad_record_names(wad: &[u8]) -> Result<Vec<String>, String> {
    let word = |offset: usize| -> Result<usize, String> {
        let bytes: [u8; 4] = wad
            .get(offset..offset + 4)
            .ok_or("short WAD table")?
            .try_into()
            .map_err(|_| "short WAD table")?;
        Ok(u32::from_be_bytes(bytes) as usize)
    };
    let count = word(0)?;
    if count > 10_000 || 4 + count * 20 > wad.len() {
        return Err("invalid WAD record count".into());
    }
    (0..count)
        .map(|index| {
            let start = 4 + index * 20;
            let raw = &wad[start..start + 12];
            let end = raw.iter().position(|&byte| byte == 0).unwrap_or(12);
            let name = std::str::from_utf8(&raw[..end]).map_err(|error| error.to_string())?;
            let length = word(start + 12)?;
            let offset = word(start + 16)?;
            if offset < 4 + count * 20
                || offset.checked_add(length).is_none_or(|end| end > wad.len())
            {
                return Err(format!("invalid WAD record {name}"));
            }
            Ok(name.to_owned())
        })
        .collect()
}

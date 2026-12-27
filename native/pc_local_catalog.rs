//! Data for one installed revision of the PC game. We authenticate the file
//! before interpreting any offsets. The OS never loads it as executable code.
//! The application has one installation per process, including in local co-op.

#[path = "pc_local_characters.rs"]
mod characters;
#[path = "pc_local_models.rs"]
mod models;
#[path = "pc_local_resources.rs"]
mod resources;
#[path = "pc_local_rules.rs"]
mod rules;
pub use rules::{enemy_event_handlers, scene_draw_handlers};



use std::{fs::File, io::Read, path::Path, sync::OnceLock};

const IMAGE_LEN: usize = 468_992;
const IMAGE_BLAKE3: &str = "1c50e00530f780ab74ea05ea58c902e559effe9fda9ef4f7a367466a3c81492e";

static IMAGE: OnceLock<Vec<u8>> = OnceLock::new();
static CATALOG: OnceLock<Result<Catalog, String>> = OnceLock::new();

pub(crate) struct Catalog {
    pub characters: characters::CharacterCatalog,
    pub models: models::ModelCatalog,
    pub rules: rules::RuleCatalog,
    pub resources: resources::ResourceNames,
}

impl Catalog {
    fn read(image: &'static [u8]) -> Result<Self, String> {
        let characters = characters::read(image)?;
        let models = models::read(image)?;
        let resources = resources::read(image)?;
        let rules = rules::read(image)?;
        for (&stage, row) in &characters.stages {
            if models.stage_loads(stage).is_none() || resources.samples.get(row.slot).is_none() {
                return Err(format!("Incomplete resource directory for stage {stage}"));
            }
        }
        Ok(Self {
            characters,
            models,
            resources,
            rules,
        })
    }

    pub fn stage(&self, stage: &str) -> Result<(&'static str, &characters::Stage), String> {
        self.characters
            .stages
            .get_key_value(stage)
            .map(|(&name, row)| (name, row))
            .ok_or_else(|| format!("Unknown campaign stage {stage}"))
    }
}

/// Call once after locating the game and before asset loading. Re-check even
/// a second installation request. Only the supported revision may be reused.
pub fn install(root: &Path) -> Result<(), String> {
    let mut image = Vec::with_capacity(IMAGE_LEN + 1);
    File::open(root.join("FFORCE.EXE"))
        .and_then(|file| file.take((IMAGE_LEN + 1) as u64).read_to_end(&mut image))
        .map_err(|err| format!("Cannot read the original FFORCE.EXE: {err}"))?;
    if image.len() != IMAGE_LEN || blake3::hash(&image).to_hex().as_str() != IMAGE_BLAKE3 {
        return Err("Unsupported FFORCE.EXE. Select the original, unmodified PC installation with its WADS folder. The original files have not been changed.".into());
    }
    // All record names borrow one immutable, validated buffer. Publish the
    // catalog only when every directory has been checked.
    let image = IMAGE.get_or_init(|| image);
    CATALOG
        .get_or_init(|| Catalog::read(image))
        .as_ref()
        .map(|_| ())
        .map_err(Clone::clone)
}

/// The authenticated bytes used for all installed-data lookups. An asset
/// reader should borrow this buffer instead of reopening an unchecked file.
pub fn image() -> Result<&'static [u8], String> {
    get()?;
    IMAGE
        .get()
        .map(Vec::as_slice)
        .ok_or_else(|| "The PC installation has not been loaded".into())
}

pub(crate) fn installed_image(root: &Path) -> Result<&'static [u8], String> {
    if CATALOG.get().is_none() {
        install(root)?;
    }
    image()
}

pub(crate) fn get() -> Result<&'static Catalog, String> {
    // Tests and command-line probes bypass remaster's main. They may supply
    // the same explicit installation used by the private comparison tools.
    if CATALOG.get().is_none() {
        if let Some(root) = std::env::var_os("FF_GAME_ROOT") {
            install(Path::new(&root))?;
        }
    }
    CATALOG
        .get()
        .ok_or("The PC installation has not been loaded")?
        .as_ref()
        .map_err(Clone::clone)
}

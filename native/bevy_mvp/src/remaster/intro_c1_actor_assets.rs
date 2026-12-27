//! Immutable C1 actor banks. No numbered-stage fallback or mutable animation clock.
use fighting_force_pc_core::{
    pc_actor_animation, pc_asset_repository::AssetRepository, pc_assets,
    pc_player_character::animation_bone_count,
};
use std::collections::BTreeMap;
pub(crate) struct IntroActorBank {
    pub kind: u8,
    pub ach: Vec<u8>,
    pub model: pc_assets::CharacterModel,
    pub idle: pc_assets::AnimationClip,
    pub metadata: u16,
}
pub(crate) struct IntroActorAssets {
    banks: BTreeMap<u8, IntroActorBank>,
}
impl IntroActorAssets {
    pub(crate) fn prepare(
        repo: &AssetRepository,
        exe: &[u8],
        kinds: &[u8],
    ) -> Result<Self, String> {
        if kinds.is_empty() || kinds.len() > 2 {
            return Err("C1 requires one or two selected players".into());
        }
        let mut banks = BTreeMap::new();
        for &kind in kinds {
            if kind == 4 {
                return Err(
                    "Brohawk has no source C1 ADT/ACH/PDT actor recipe; no identity remap".into(),
                );
            }
            let name = *["HAWK", "MACE", "SMASHER", "ALANA"]
                .get(usize::from(kind))
                .ok_or("unknown C1 player kind")?;
            if banks.contains_key(&kind) {
                continue;
            }
            let ach = repo.read_record("MODELSC1.WAD", &format!("{name}.ACH"))?;
            let ach = ach.region[..ach.declared_len].to_vec();
            let bones = animation_bone_count(&ach)?;
            let adt = repo.read_record("MODELSC1.WAD", &format!("{name}.ADT"))?;
            let mut clips =
                pc_assets::animation_clips_region(&adt.region, adt.declared_len, bones)?;
            let bindings = pc_actor_animation::bind_pc_slots(exe, &clips)?;
            let binding = bindings
                .iter()
                .find(|b| b.slot == 0x45)
                .ok_or("C1 bank has no source STBY1 binding")?;
            if clips.len() != 1
                || clips[0].name != "STBY1"
                || binding.clip_index != 0
                || binding.metadata_flags != 1
            {
                return Err(
                    "C1 actor bank differs from recovered idle-only metadata1 contract".into(),
                );
            }
            let metadata = binding.metadata_flags;
            let idle = clips.remove(0);
            let model = pc_assets::character(&ach)?;
            banks.insert(
                kind,
                IntroActorBank {
                    kind,
                    ach,
                    model,
                    idle,
                    metadata,
                },
            );
        }
        Ok(Self { banks })
    }
    pub(crate) fn bank(&self, kind: u8) -> Result<&IntroActorBank, String> {
        self.banks
            .get(&kind)
            .ok_or_else(|| format!("C1 actor kind{kind} was not prepared"))
    }
    pub(crate) fn kinds(&self) -> impl Iterator<Item = u8> + '_ {
        self.banks.keys().copied()
    }
}

impl IntroActorAssets {
    pub(crate) fn checkpoint_digest(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(b"campaign-intro-actor-assets-v1");
        macro_rules! n {
            ($v:expr) => {
                h.update(&($v).to_le_bytes());
            };
        }
        n!((self.banks.len() as u64));
        for (kind, b) in &self.banks {
            n!(*kind);
            n!(b.kind);
            n!(b.metadata);
            n!((b.ach.len() as u64));
            h.update(&b.ach);
            n!((b.idle.name.len() as u64));
            h.update(b.idle.name.as_bytes());
            for v in b.idle.selection_preload {
                n!(v);
            }
            n!((b.idle.frames.len() as u64));
            for f in &b.idle.frames {
                for v in f.root {
                    n!(v);
                }
                n!(f.events);
                n!((f.angles.len() as u64));
                for a in &f.angles {
                    for &v in a {
                        n!(v);
                    }
                }
            }
        }
        *h.finalize().as_bytes()
    }
}

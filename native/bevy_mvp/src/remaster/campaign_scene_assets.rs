//!Original campaign-scene resources. Loading is not scene activation.
use crate::{
    cinematic_resource_loader::{
        self, ModelResource, ResourceRecipe, SceneResources, TrackResource,
    },
    interstage_descriptors::{self, INTERSTAGE},
    interstage_timeline::InterstageScene,
    intro_c1_descriptor as intro,
};
use fighting_force_pc_core::pc_asset_repository::AssetRepository;

///Retained source actor0/actor1 kinds, including an inactive slot. Texture
///admission uses these fields, not inferred health or current UI portraits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ScenePlayerKinds([i16; 2]);
impl ScenePlayerKinds {
    pub(crate) fn new(kinds: [i16; 2]) -> Result<Self, String> {
        if kinds.iter().any(|kind| !(-1..=4).contains(kind)) {
            return Err("campaign scene player kind outside source character family".into());
        }
        Ok(Self(kinds))
    }
    pub(crate) fn slots(self) -> [i16; 2] {
        self.0
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CampaignScene {
    Introduction,
    Transition(InterstageScene),
}
pub(crate) struct CampaignSceneResources {
    pub scene: CampaignScene,
    pub players: ScenePlayerKinds,
    pub source_stage_index: i32,
    pub duration: usize,
    pub camera_limit: usize,
    pub music: u8,
    pub resources: SceneResources,
}
impl CampaignSceneResources {
    pub(crate) fn load(
        repo: &AssetRepository,
        exe: &[u8],
        scene: CampaignScene,
        players: ScenePlayerKinds,
    ) -> Result<Self, String> {
        let (
            index,
            duration,
            camera_limit,
            music,
            model_archive,
            stage_archive,
            model_table,
            sky,
            terrain,
            map,
            groups,
            models,
            aliases,
            names,
        ) = match scene {
            CampaignScene::Introduction => (
                intro::SOURCE_STAGE_INDEX,
                intro::DURATION,
                intro::DURATION,
                intro::MUSIC_TRACK,
                intro::MODEL_ARCHIVE,
                intro::STAGE_ARCHIVE,
                intro::MAP_MODEL_TABLE,
                intro::SKY_RECORD,
                intro::TERRAIN_RECORD,
                intro::MAP_RECORD,
                intro::texture_groups(repo, players.slots())?,
                intro::models()?
                    .iter()
                    .map(|m| ModelResource {
                        id: m.id,
                        record: m.record,
                        group: m.texture_group,
                    })
                    .collect::<Vec<_>>(),
                &[][..],
                &[intro::CAMERA_TRACK, intro::HELICOPTER_TRACK][..],
            ),
            CampaignScene::Transition(kind) => {
                let d = INTERSTAGE
                    .iter()
                    .find(|d| d.scene == kind)
                    .ok_or("missing source campaign scene descriptor")?;
                (
                    i32::from(d.stage_index),
                    d.duration,
                    d.camera_limit,
                    d.music,
                    d.model_archive,
                    d.stage_archive,
                    d.model_table,
                    d.terrain.0,
                    d.terrain.1,
                    d.terrain.2,
                    interstage_descriptors::admitted_groups(repo, d, players.slots())?,
                    d.models
                        .iter()
                        .map(|&(id, record, group)| ModelResource { id, record, group })
                        .collect::<Vec<_>>(),
                    d.aliases,
                    d.tracks,
                )
            }
        };
        let tracks = names
            .iter()
            .map(|&record| TrackResource {
                record,
                frames: camera_limit,
            })
            .collect::<Vec<_>>();
        let resources = cinematic_resource_loader::load(
            repo,
            exe,
            ResourceRecipe {
                source_stage_index: index,
                model_archive,
                stage_archive,
                groups: &groups,
                models: &models,
                aliases,
                tracks: &tracks,
                sky,
                terrain,
                map,
                model_table,
            },
        )?;
        Ok(Self {
            scene,
            players,
            source_stage_index: index,
            duration,
            camera_limit,
            music,
            resources,
        })
    }
}


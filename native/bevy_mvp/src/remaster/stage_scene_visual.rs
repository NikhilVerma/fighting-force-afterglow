//! Stage scene renderer for source-bound MOD/PDT catalogs.
//! Stage selection and callback rules stay in the content loader.

use super::modern_texture_atlas::preserve_source_color_key;
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, Face, TextureDimension, TextureFormat},
};
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository, pc_character_texture_pages::Descriptor,
    pc_registered_model_lookup::RegisteredModels,
    pc_stage_scene_resources::{SceneModelCatalog, SceneModelSpec},
    pc_stage12_source_pages::load_stage12_source_textures,
    pc_stage13_source_pages::load_stage13_source_textures,
    pc_stage14_source_pages::load_stage14_source_textures,
    pc_stage15_source_pages::load_stage15_source_textures,
    pc_stage21_scene_catalog::initial_object_pose,
    pc_stage21_source_pages::load_stage21_source_textures,
    pc_stage22_source_pages::load_stage22_source_textures,
    pc_stage31_scene_catalog::Stage31SceneCatalog,
    pc_stage31_source_pages::load_stage31_source_textures,
    pc_stage41_scene_catalog::Stage41SceneCatalog,
    pc_stage41_source_pages::load_subway_source_textures,
    pc_stage41_surface_binding::SubwaySurfaceBinding,
    pc_stage51_surface_binding::DoorSurfaceBinding,
    pc_stage41_train_draw::{self, MeshRef},
    pc_scene_matrix::SceneMatrix,
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::Path,
};

use super::stage_flow::{StageRun, StageSection};
use super::game::Prop;
use crate::{
    stage_catalog::{StageId, StageMap},
    stage_scene_mesh,
};

const WORLD_SCALE: f32 = 1.0 / 256.0;

#[path = "helcop_overlay.rs"]
mod helcop_overlay;

/// Projects canonical stage companion surfaces on the ordinary game camera.
pub(crate) struct StageOverlayProjectionPlugin;
impl Plugin for StageOverlayProjectionPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::impact_visual::encoded_billboards::projected_polygon_render::ProjectedPolygonPlugin)
            .add_systems(
                PostUpdate,
                helcop_overlay::sync
                    .after(bevy::camera::CameraUpdateSystems)
                    .run_if(crate::stage_render_binding::ordinary_projection_active),
            );
    }
}

pub struct SceneInstance {
    ///Exact expanded431BA0 row, including generatedchildren sharingMPDorigin.
    pub source_scene_slot:Option<usize>,
    pub placement_index: Option<usize>,
    pub source_mpd_offset: Option<usize>,
    pub linked_owner: Option<usize>,
    pub model_id: i32,
    pub x_fixed: i32,
    pub y_fixed: i32,
    pub z_fixed: i32,
    pub heading_u16: u16,
}

#[derive(Resource)]
pub struct StageSceneAssets {
    stage: StageId,
    models: SceneModelCatalog,
    textures: SceneTextures,
    moving_tiles: Vec<MovingTile>,
    instances: Vec<SceneInstance>,
    stage41_surface_binding: Option<SubwaySurfaceBinding>,
    stage51_surface_binding: Option<(DoorSurfaceBinding,[i16;6])>,
    aircraft_surface_binding: Option<(fighting_force_pc_core::pc_stage63_surface_binding::AircraftSurfaceBinding,[i16;2])>,
    stage41_train_draws: HashMap<usize, [pc_stage41_train_draw::DrawPart; 5]>,
    helcop_overlay_art: Option<helcop_overlay::OverlayArt>,
}

/// A scrolling pair samples two moving windows of one fixed PDT upload.
/// Keep the original placement before a PC callback replaces the bounds.
/// The packer needs the full image including the texels hidden at rest.
struct MovingTile {
    owner: usize,
    alias: usize,
    upload: Descriptor,
}

struct SceneTextures {
    pages: Vec<Vec<u16>>,
    pdt_descriptors: Vec<Descriptor>,
    modern_atlas: Option<(fighting_force_pc_core::pc_assets::RgbaSheet, Vec<super::modern_texture_atlas::texture_pack::Patch>)>,
    source_descriptors: Option<Vec<Descriptor>>,
    uv_mapping: stage_scene_mesh::DescriptorUvMapping,
}

impl SceneTextures {
    fn initialize_windows(
        &mut self,
        aliases: impl Iterator<Item = (usize, usize)>,
        apply: impl FnOnce(&mut [Descriptor]) -> Result<(), String>,
    ) -> Result<Vec<MovingTile>, String> {
        let source = self.source_descriptors.as_mut().ok_or("missing animated PDT table")?;
        let mut tiles = Vec::new();
        for (owner, alias) in aliases {
            let upload = *source.get(owner).ok_or("missing animated PDT upload")?;
            if alias >= source.len() {
                return Err("missing animated PDT alias".into());
            }
            tiles.push(MovingTile { owner, alias, upload });
        }
        apply(source)?;
        self.pdt_descriptors.clone_from(source);
        Ok(tiles)
    }
}

impl StageSceneAssets {
    pub(crate) fn loaded_render_offsets(&self)->impl Iterator<Item=(i32,i32)>+'_ {self.models.loaded_render_offsets()}

    

    pub(crate) fn aircraft_door_controls(&self) -> impl Iterator<Item = &SceneInstance> {
        self.instances.iter().filter(|instance| self.stage.as_str() == "63"
            && (464..472).contains(&instance.model_id) && instance.model_id != 466)
    }

    pub fn from_stage(
        repository: &AssetRepository,
        root: &Path,
        stage: &StageId,
    ) -> Result<Self, String> {
        let initialized = stage.initial_world_plan(repository, root, 1, 0)?;
        Self::from_initialized_stage(repository, root, stage, initialized.as_ref())
    }

    pub fn from_initialized_stage(
        repository: &AssetRepository, root: &Path, stage: &StageId,
        initialized: Option<&fighting_force_pc_core::pc_ordered_stage_map::OrderedMapInit>,
    ) -> Result<Self, String> {
        if !matches!(stage.as_str(), "12" | "13" | "14" | "15" | "21" | "22" | "31" | "32A" | "32B" | "33" | "33A" | "41" | "42" | "51" | "61" | "62" | "63" | "64" | "65" | "66" | "67" | "71" | "72" | "73") {
            return Err(format!(
                "stage {} source scene bindings have not been verified",
                stage.as_str()
            ));
        }
        let mpd = repository.read_record(&stage.stage_wad(), &stage.terrain_record("MPD"))?;
        let exe = fighting_force_pc_core::pc_assets::installed_image(root)?;
        let placements = StageMap::parse(&mpd.region[..mpd.declared_len])?.bind_models(
            &exe,
            stage
                .model_table_va()
                .ok_or_else(|| format!("Stage {} model table missing", stage.as_str()))?,
        )?;
        let mut instances = if let Some(initial) = initialized {
            use fighting_force_pc_core::pc_ordered_stage_map::GeneratedBy;
            if initial.objects.len() != initial.origins.len() { return Err("initialized object origins disagree".into()); }
            initial.objects.iter().zip(&initial.origins).enumerate()
                .filter(|(_, (object,_))| !matches!(object.model_id,55 | 466))
                .map(|(slot,(object,origin))| SceneInstance {
                    source_scene_slot:Some(slot),
                    placement_index: placements.iter().position(|placement| placement.source.source_offset == origin.mpd_offset),
                    source_mpd_offset: (origin.generated_by == GeneratedBy::Placement).then_some(origin.mpd_offset),
                    linked_owner: (origin.generated_by == GeneratedBy::VehicleShell00411dc0).then_some(origin.mpd_offset),
                    model_id: object.model_id, x_fixed:object.position.x,y_fixed:object.position.y,
                    z_fixed:object.position.z,heading_u16:object.orientation.yaw,
                }).collect::<Vec<_>>()
        } else { placements
            .into_iter()
            .enumerate()
            // Model 55 is the PC's null-resource marker (00418f00), not a
            // drawable MOD; model466 is another earlier-stage null callback.
            // Free items are rendered by their mutable live item records.
            .filter(|(_, placement)| !matches!(placement.model_id, 55 | 466)
                && !fighting_force_pc_core::pc_stage_initial_state::is_initial_free_item_model(placement.model_id))
            .flat_map(|(placement_index, placement)| {
                let (model_id, heading_u16, z_fixed) = if stage.as_str() == "21" {
                    let (heading, z) = initial_object_pose(placement.model_id, placement.source.z_fixed);
                    (placement.model_id, heading, z)
                } else if stage.as_str() == "31" {
                    Stage31SceneCatalog::initial_object(placement.model_id, placement.source.z_fixed)
                } else if matches!(stage.as_str(), "41" | "42") {
                    Stage41SceneCatalog::initial_object(placement.model_id, placement.source.z_fixed)
                } else {
                    (placement.model_id, 0, placement.source.z_fixed)
                };
                let mut body = SceneInstance {
                    source_scene_slot:None,
                    placement_index: Some(placement_index),
                    source_mpd_offset: Some(placement.source.source_offset),
                    linked_owner: None,
                    model_id: i32::from(model_id),
                    x_fixed: placement.source.x_fixed,
                    y_fixed: 0,
                    z_fixed,
                    heading_u16,
                };
                let mut rows = Vec::with_capacity(2);
                if stage.as_str() == "31" && model_id == 0x2d0 {
                    use fighting_force_pc_core::pc_vehicle_shell_init::{SceneObject, expand_shell};
                    let mut source = SceneObject { model: i32::from(model_id), position: [body.x_fixed,0,body.z_fixed], heading: body.heading_u16 as i16 };
                    let mut following = SceneObject { model: 0, position: [0;3], heading: 0 };
                    expand_shell(source.model,source.position[0],source.position[2],&mut source,&mut following);
                    body.heading_u16 = source.heading as u16;
                    rows.push(body);
                    rows.push(SceneInstance { source_scene_slot:None, placement_index: None, source_mpd_offset: None,
                        linked_owner: Some(placement.source.source_offset), model_id: following.model,
                        x_fixed: following.position[0],y_fixed: following.position[1],z_fixed: following.position[2],heading_u16: following.heading as u16 });
                } else { rows.push(body); }
                rows
            })
            .collect::<Vec<_>>() };
        let (mut textures, group_bases): (SceneTextures, Vec<(u8, usize)>) = match stage.as_str() {
            "12" => {
                // 00412720/00443990 add this gate beyond the MPD rows.
                instances.push(SceneInstance {
                    source_scene_slot:None,                    placement_index: None,
                    source_mpd_offset: None,
                    linked_owner: None,
                    model_id: 123,
                    x_fixed: 0,
                    y_fixed: 0,
                    z_fixed: 1572864,
                    heading_u16: 0,
                });
                let textures = load_stage12_source_textures(repository)?;
                let groups = textures.groups.iter().map(|g| (g.group, g.descriptor_base)).collect();
                (
                    SceneTextures {
                        pages: textures.pages,
                        pdt_descriptors: textures.pdt_descriptors,
                        modern_atlas: None,
                        source_descriptors: None,
                        uv_mapping: stage_scene_mesh::DescriptorUvMapping::SourcePages,
                    },
                    groups,
                )
            }
            "13" => {
                let textures = load_stage13_source_textures(repository)?;
                let groups = textures.groups.iter().map(|g| (g.group, g.descriptor_base)).collect();
                (
                    SceneTextures {
                        pages: textures.pages,
                        pdt_descriptors: textures.pdt_descriptors,
                        modern_atlas: None,
                        source_descriptors: None,
                        uv_mapping: stage_scene_mesh::DescriptorUvMapping::SourcePages,
                    },
                    groups,
                )
            }
            "14" => {
                let textures = load_stage14_source_textures(repository)?;
                let groups = textures.groups.iter().map(|g| (g.group, g.descriptor_base)).collect();
                (
                    SceneTextures {
                        pages: textures.pages,
                        pdt_descriptors: textures.pdt_descriptors,
                        modern_atlas: None,
                        source_descriptors: None,
                        uv_mapping: stage_scene_mesh::DescriptorUvMapping::SourcePages,
                    },
                    groups,
                )
            }
            "15" => {
                let textures = load_stage15_source_textures(repository)?;
                let groups = textures.groups.iter().map(|g| (g.group, g.descriptor_base)).collect();
                (
                    SceneTextures {
                        pages: textures.pages,
                        pdt_descriptors: textures.pdt_descriptors,
                        modern_atlas: None,
                        source_descriptors: None,
                        uv_mapping: stage_scene_mesh::DescriptorUvMapping::SourcePages,
                    },
                    groups,
                )
            }
            "21" => {
                let textures = load_stage21_source_textures(repository)?;
                let groups = textures.groups.iter().map(|g| (g.group, g.descriptor_base)).collect();
                (
                    SceneTextures {
                        pages: textures.pages,
                        pdt_descriptors: textures.pdt_descriptors,
                        modern_atlas: None,
                        source_descriptors: None,
                        uv_mapping: stage_scene_mesh::DescriptorUvMapping::SourcePages,
                    },
                    groups,
                )
            }
            "22" => {
                let textures = load_stage22_source_textures(repository)?;
                let groups = textures.groups.iter().map(|g| (g.group, g.descriptor_base)).collect();
                (
                    SceneTextures {
                        pages: textures.pages,
                        pdt_descriptors: textures.pdt_descriptors,
                        modern_atlas: None,
                        source_descriptors: None,
                        uv_mapping: stage_scene_mesh::DescriptorUvMapping::SourcePages,
                    },
                    groups,
                )
            }
            "31" => {
                let textures = load_stage31_source_textures(repository)?;
                let groups = textures.groups.iter().map(|g| (g.group, g.descriptor_base)).collect();
                (
                    SceneTextures {
                        pages: textures.pages,
                        pdt_descriptors: textures.pdt_descriptors,
                        modern_atlas: None,
                        source_descriptors: None,
                        uv_mapping: stage_scene_mesh::DescriptorUvMapping::SourcePages,
                    },
                    groups,
                )
            }
            "41" | "42" => {
                let textures = load_subway_source_textures(repository, stage.as_str())?;
                let groups = textures.groups.iter().map(|g| (g.group, g.descriptor_base)).collect();
                (
                    SceneTextures { pages: textures.pages,
                        source_descriptors: Some(textures.pdt_descriptors.clone()),
                        pdt_descriptors: textures.pdt_descriptors, modern_atlas: None,
                        uv_mapping: stage_scene_mesh::DescriptorUvMapping::SourcePages },
                    groups,
                )
            }
            "71" | "73"=>{
                //448320 resets surfaces thenloads PBL/MPD only: no429B10.
                let textures=fighting_force_pc_core::pc_campaign_source_pages::load_campaign_source_textures_without_backdrop(repository,stage.as_str())?;
                let groups=textures.groups.iter().map(|g|(g.group,g.descriptor_base)).collect();
                (SceneTextures{pages:textures.pages,source_descriptors:Some(textures.pdt_descriptors.clone()),pdt_descriptors:textures.pdt_descriptors,
                    modern_atlas:None,uv_mapping:stage_scene_mesh::DescriptorUvMapping::SourcePages},groups)
            }
            "72"=>{
                //448340 selectsSTG72.PDT; lift meshes use416540's real groups.
                let textures=fighting_force_pc_core::pc_campaign_source_pages::load_campaign_source_textures(repository,stage.as_str(),"STG72.PDT")?;
                let groups=textures.groups.iter().map(|g|(g.group,g.descriptor_base)).collect();
                (SceneTextures{pages:textures.pages,source_descriptors:Some(textures.pdt_descriptors.clone()),pdt_descriptors:textures.pdt_descriptors,
                    modern_atlas:None,uv_mapping:stage_scene_mesh::DescriptorUvMapping::SourcePages},groups)
            }
            "32A" | "32B" | "33" | "33A" | "51" | "61" | "62" | "63" | "64" | "65" | "66" | "67" => {
                //004481a0/004481d0/00448290 select backdrop separately from terrain.
                let backdrop=match stage.as_str() {
                    "32A"|"32B"=>"STG32.PDT", "33"=>"STG33.PDT", "33A"=>"STG33A.PDT", "51"=>"STG11.PDT", "61"=>"STG61.PDT", "62"=>"STG62.PDT", "63"|"64"=>"STG63.PDT", "65"|"67"=>"STG62.PDT", "66"=>"STG61.PDT",
                    _=>unreachable!("source backdrop branch"),
                };
                let textures = fighting_force_pc_core::pc_campaign_source_pages::load_campaign_source_textures(repository,stage.as_str(),backdrop)?;
                let groups=textures.groups.iter().map(|g|(g.group,g.descriptor_base)).collect();
                (SceneTextures {pages:textures.pages,source_descriptors:Some(textures.pdt_descriptors.clone()),
                    pdt_descriptors:textures.pdt_descriptors,modern_atlas:None,
                    uv_mapping:stage_scene_mesh::DescriptorUvMapping::SourcePages},groups)
            }
            _ => unreachable!("stage binding checked above"),
        };
        stage_scene_mesh::source_page_atlas(&textures.pages)?;
        let helcop_overlay_art = if instances.iter().any(|row| rotating_scene_attachment(row.model_id).is_some()) {
            // 44B310 reads the original group70 OBJECT.PDT descriptor+52
            // (normal orientation of raw record26). Group bases include
            // the 256 terrain descriptors, which this PDT slice omits.
            let descriptor_index = group_bases.iter().find(|(group, _)| *group == 70)
                .and_then(|(_, absolute)| absolute.checked_sub(256))
                .and_then(|base| base.checked_add(52))
                .ok_or("background helicopter overlay PDT group absent")?;
            let descriptor = *textures.pdt_descriptors.get(descriptor_index)
                .ok_or("background helicopter overlay descriptor absent")?;
            let page = textures.pages.get(usize::from(descriptor.page))
                .filter(|page| page.len() == 256 * 256)
                .ok_or("background helicopter overlay texture page absent")?;
            let rgba = page.iter().flat_map(|&word| {
                if word == 0 { [0; 4] } else { fighting_force_pc_core::pc_assets::pc_rgb555_rgba(word) }
            }).collect();
            Some(helcop_overlay::OverlayArt { rgba, descriptor })
        } else {
            None
        };
        let stage41_surface_binding = if matches!(stage.as_str(), "41" | "42") {
            let base = group_bases.iter().find(|(group, _)| *group == 70)
                .ok_or("Stage 41 OBJECT.PDT group 70 missing")?.1;
            Some(SubwaySurfaceBinding::new(base.checked_sub(256)
                .ok_or("Stage 41 OBJECT.PDT group precedes terrain descriptors")?)?)
        } else { None };
        let mut moving_tiles = Vec::new();
        let stage51_surface_binding = if stage.as_str()=="51" {
            let base=group_bases.iter().find(|(group,_)|*group==20).ok_or("Stage51 group20 missing")?.1;
            let binding=DoorSurfaceBinding::new(base.checked_sub(256).ok_or("door group precedes terrain prefix")?)?;
            let offsets = binding.packed_offsets(&textures.pdt_descriptors)?;
            moving_tiles = textures.initialize_windows(binding.image_aliases(), |source| {
                binding.apply(source, offsets, [0, 0], false)
            })?;
            Some((binding, offsets))
        } else {None};
        let mut stage41_train_draws = HashMap::new();
        if matches!(stage.as_str(), "41" | "42") {
            for instance in &instances {
                if instance.model_id != 302 { continue; }
                let offset = instance.source_mpd_offset.ok_or("Stage 41 train has no MPD origin")?;
                let parts = pc_stage41_train_draw::train_draw(
                    &exe, instance.model_id, instance.x_fixed, SceneMatrix::identity(),
                )?;
                stage41_train_draws.insert(offset, parts);
            }
        }
        let aircraft_surface_binding=if stage.as_str()=="63" {
            let base=group_bases.iter().find(|(group,_)|*group==23).ok_or("aircraft surface group missing")?.1;
            let binding=fighting_force_pc_core::pc_stage63_surface_binding::AircraftSurfaceBinding::new(
                base.checked_sub(256).ok_or("aircraft group precedes PDT prefix")?)?;
            let offsets=binding.packed_offsets(&textures.pdt_descriptors)?;
            moving_tiles = textures.initialize_windows(binding.image_aliases(), |source| {
                binding.apply(source, offsets, 0, false)
            })?;
            Some((binding,offsets))
        } else {None};
        // Rendering and collision resolve the same final stage/common
        // registration sequence, including point-in-time alias copies.
        let registered=RegisteredModels::from_stage(stage.as_str())?;
        let bindings=registered.iter().filter(|(_,binding)|binding.texture_group!=0)
            .map(|(id,binding)|(id,(binding.record,binding.texture_group))).collect::<BTreeMap<_,_>>();
        let archive = stage.models_wad();
        let specs = bindings.iter().map(|(&model_id, &(record, group))| {
            let base = group_bases.iter().find(|(id, _)| *id == group)
                .ok_or_else(|| format!("Stage {} PDT group {group} missing for {model_id:#x} {record}", stage.as_str()))?.1;
            Ok(SceneModelSpec {
                model_id,
                archive: &archive,
                record,
                descriptor_group_base: i16::try_from(base)
                    .map_err(|_| format!("Stage {} PDT group {group} base exceeds i16", stage.as_str()))?,
            })
        }).collect::<Result<Vec<_>, String>>()?;
        let mut models = SceneModelCatalog::load(repository, &specs)?;
        let mut drawn_models: HashSet<_> = instances.iter().map(|instance|instance.model_id).collect();
        if instances.iter().any(|instance|instance.model_id==0x155) {
            drawn_models.insert(0x234);
            if stage.campaign_index() != Some(18) { drawn_models.insert(0x342); }
        }
        drawn_models.extend(instances.iter().filter_map(|row| rotating_scene_attachment(row.model_id)));
        if stage.as_str()=="72" {
            //44BD80/44BD30 draw registered models absent from the one-row MPD.
            drawn_models.extend(0x1b5..=0x1ba);
        }
        for id in drawn_models {
            let geometry = models
                .geometry(id)
                .ok_or_else(|| format!("Stage {} scene model {id} is missing", stage.as_str()))?;
            stage_scene_mesh::model_mesh(geometry, &textures.pdt_descriptors, 256)
                .map_err(|error| format!("Stage {} scene model {id}: {error}", stage.as_str()))?;
        }
        Ok(Self {
            stage: stage.clone(),
            models,
            textures,
            moving_tiles,
            instances,
            stage41_surface_binding,
            stage51_surface_binding,
            aircraft_surface_binding,
            stage41_train_draws,
            helcop_overlay_art,
        })
    }

    pub(crate) fn with_modern_atlas(mut self) -> Result<Self, String> {
        let mut source = fighting_force_pc_core::pc_assets::RgbaSheet {
            width: 1024,
            height: 1024,
            pixels: stage_scene_mesh::source_page_atlas(&self.textures.pages)?,
        };
        // Key before retaining the patch source. A live switch must leave
        // transparent holes in exactly the same place as the original art.
        preserve_source_color_key(&mut source.pixels);
        // Compute the transform from original uploads. A scrolled V
        // endpoint is not the top of a new texture. Pair deduplication
        // gives both windows the same padded cell, scale and mip chain.
        for tile in &self.moving_tiles {
            self.textures.pdt_descriptors[tile.owner] = tile.upload;
            self.textures.pdt_descriptors[tile.alias] = tile.upload;
        }
        let (atlas, mut descriptors, patches) = super::modern_texture_atlas::painted(
            &source, &self.textures.pdt_descriptors,
        )?;
        if let Some(source_descriptors) = &self.textures.source_descriptors {
            self.textures.uv_mapping = stage_scene_mesh::DescriptorUvMapping::repacked(
                &self.textures.pdt_descriptors, &descriptors,
            )?;
            for tile in self.moving_tiles.drain(..) {
                for index in [tile.owner, tile.alias] {
                    descriptors[index] = self.textures.uv_mapping
                        .mapped_descriptor(index, &source_descriptors[index])?;
                }
            }
        }
        self.textures.modern_atlas = Some((atlas, patches));
        self.textures.pdt_descriptors = descriptors;
        Ok(self)
    }

    /// Check incremental UV patches against fresh meshes on the actual assets.
    pub fn verify_proximity_door_meshes(&self) -> Result<usize,String> {
        let Some((binding,offsets))=self.stage51_surface_binding else {return Ok(0)};
        let source=self.textures.source_descriptors.as_ref().ok_or("door source descriptors missing")?;
        let changed:Vec<_>=binding.descriptor_window().collect();
        let uv_values=|mesh:&Mesh| -> Result<Vec<[f32;2]>,String> {
            match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
                Some(bevy::mesh::VertexAttributeValues::Float32x2(values))=>Ok(values.clone()),
                _=>Err("door mesh has no UVs".into()),
            }
        };
        let mut checked=0;
        for (_,geometry) in self.models.iter() {
            let (mut mesh,uv)=stage_scene_mesh::model_mesh_with_uv_bindings(geometry,source,256,&self.textures.uv_mapping)?;
            if !changed.iter().any(|index|uv.uses_descriptor(*index)) {continue;}
            for counters in [[0,0],[64,0],[0,64],[64,64],[0,0]] {
                let mut updated=source.clone();
                binding.apply(&mut updated,offsets,counters,false)?;
                uv.refresh(&mut mesh,&updated,&changed,&self.textures.uv_mapping)?;
                let (fresh,_)=stage_scene_mesh::model_mesh_with_uv_bindings(geometry,&updated,256,&self.textures.uv_mapping)?;
                if mesh.count_vertices()!=fresh.count_vertices() || uv_values(&mesh)?!=uv_values(&fresh)? {
                    return Err("incremental door UVs differ from rebuilt source mesh".into());
                }
                checked+=1;
            }
        }
        if checked==0 {return Err("Stage51 model catalog has no door texture consumers".into());}
        Ok(checked)
    }

    pub fn instance_count(&self) -> usize {
        self.instances.len()
    }
}

// BEGIN SCRIPTED_HELICOPTER_DRAW_CORE
/// 00443990 object matrix followed by 00409ac0's body, rotor and shadow
/// submissions. This world-space boundary excludes the source camera matrix.
pub fn source_helicopter_draws(
    exe: &[u8],
    object: &fighting_force_pc_core::pc_scene_static_initializer::SourceSceneObject,
    tick: u64,
    stage_index: i32,
) -> Result<Vec<(i32, SceneMatrix)>, String> {
    if object.model_id != 0x155 || (stage_index == 18 && object.position.x < -0x1ad0_0000) {
        return Ok(Vec::new());
    }
    let base = source_object_base(exe, object)?;
    let mut body = base;
    body.translate([0, 0x0200_0000, 0]);
    body.rotate_y(exe, i32::from(object.orientation.yaw as i16))
        .map_err(str::to_owned)?;
    source_rotate_z(&mut body, exe, -i32::from(object.orientation.roll as i16))?;
    body.rotate_x(exe, i32::from(object.orientation.pitch as i16))
        .map_err(str::to_owned)?;
    let amplitude = (object.position.y.wrapping_neg() >> 18).min(64);
    //00409b33..45: byte frame *16 is a byte address, hence sine index *8.
    let bob = fighting_force_pc_core::pc_collision_math::sin(exe, ((tick as usize) & 255) * 8)?
        .wrapping_mul(amplitude);
    body.translate([0, bob, 0]);
    let mut draws = vec![(0x155, body)];
    body.translate([0, 0x0010_0000, 0]);
    body.rotate_y(exe, (tick as u32).wrapping_shl(12) as i32)
        .map_err(str::to_owned)?;
    draws.push((0x234, body));
    if stage_index != 18 {
        let mut shadow = base;
        shadow
            .rotate_y(exe, i32::from(object.orientation.yaw as i16))
            .map_err(str::to_owned)?;
        shadow.translate([0, object.position.y, -0x0140_0000]);
        let scale = (object.position.y >> 14).wrapping_add(0x4000);
        for row in &mut shadow.0 {
            for basis in &mut row[..3] {
                *basis = (f64::from(*basis) * f64::from(scale) * (1.0 / 16384.0)) as f32;
            }
        }
        draws.push((0x342, shadow));
    }
    Ok(draws)
}

fn source_object_base(
    exe: &[u8],
    object: &fighting_force_pc_core::pc_scene_static_initializer::SourceSceneObject,
) -> Result<SceneMatrix, String> {
    let mut matrix = SceneMatrix::identity();
    matrix.translate([object.position.x, object.position.y, object.position.z]);
    matrix.rotate_x(exe, 0x8000).map_err(str::to_owned)?;
    Ok(matrix)
}

fn source_rotate_z(matrix: &mut SceneMatrix, exe: &[u8], angle: i32) -> Result<(), String> {
    let index = ((angle / 32) & 0x7ff) as usize;
    let sine = fighting_force_pc_core::pc_collision_math::sin(exe, index)? as f64 / 32768.0;
    let cosine = fighting_force_pc_core::pc_collision_math::cos(exe, index)? as f64 / 32768.0;
    for row in &mut matrix.0 {
        let x = f64::from(row[0]);
        let y = f64::from(row[1]);
        row[1] = (y * cosine - x * sine) as f32;
        row[0] = (y * sine + x * cosine) as f32;
    }
    Ok(())
}
///00409df0 uses height-adjusted XYZ followed by flip, yaw, negative bank,
///then pitch. The caller resolves the MOD header height before this boundary.
pub fn source_item_matrix(exe: &[u8], position: [i32; 3], yaw: i16, pitch: i16, bank: i16)
    -> Result<SceneMatrix, String> {
    let mut matrix = SceneMatrix::identity();
    matrix.translate(position);
    matrix.rotate_x(exe, 0x8000).map_err(str::to_owned)?;
    matrix.rotate_y(exe, i32::from(yaw)).map_err(str::to_owned)?;
    source_rotate_z(&mut matrix, exe, -i32::from(bank))?;
    matrix.rotate_x(exe, i32::from(pitch)).map_err(str::to_owned)?;
    Ok(matrix)
}
/// 00409cd0 fan callback after00443990's object translation and X flip.
/// Rotation is display-clock driven; there is no gameplay motion state.
pub fn source_fan_matrix(exe: &[u8], position: [i32; 3], tick: u64) -> Result<SceneMatrix, String> {
    let mut object = fighting_force_pc_core::pc_scene_static_initializer::SourceSceneObject::placement(
        0x190, position[0], position[2]);
    object.position.y = position[1];
    let mut matrix = source_object_base(exe, &object)?;
    matrix.translate([0, 0x0280_0000, 0]);
    let clock = tick as u32;
    let clock = if position[0] > 0 { clock.wrapping_neg() } else { clock };
    source_rotate_z(&mut matrix, exe, clock.wrapping_shl(12) as i32)?;
    Ok(matrix)
}
// END SCRIPTED_HELICOPTER_DRAW_CORE

/// Mesh conversion reflects local Z; native world conversion reflects source
/// Y. Apply those two basis changes to each source matrix, including offsets.
pub(crate) fn source_matrix_transform(matrix: SceneMatrix) -> Transform {
    let row = matrix.0;
    Transform::from_matrix(Mat4::from_cols(
        Vec4::new(row[0][0], -row[1][0], row[2][0], 0.0),
        Vec4::new(row[0][1], -row[1][1], row[2][1], 0.0),
        Vec4::new(-row[0][2], row[1][2], -row[2][2], 0.0),
        Vec4::new(
            row[0][3] * WORLD_SCALE,
            -row[1][3] * WORLD_SCALE,
            row[2][3] * WORLD_SCALE,
            1.0,
        ),
    ))
}

/// Generic004096e0 body draw for the live sequence-owned prop, preserving the
///source yaw, roll, pitch order rather than limiting render updates to yaw.
pub(crate) fn source_object_transform(
    exe: &[u8],
    object: &fighting_force_pc_core::pc_scene_static_initializer::SourceSceneObject,
) -> Result<Transform, String> {
    Ok(source_matrix_transform(source_object_matrix(exe, object)?))
}

/// 443990 translates and flips both broken-pipe draw families. The
/// aircraft's 4096E0 reads yaw, roll and pitch. 4459C0 submits the lab
/// pipe directly, so its live row's angle words do not affect the mesh.
fn broken_pipe_transform(exe: &[u8], prop: &Prop,
    family: fighting_force_pc_core::pc_broken_pipe::BrokenPipe,
) -> Result<Transform, String> {
    use fighting_force_pc_core::pc_broken_pipe::BrokenPipe;
    use fighting_force_pc_core::pc_scene_static_initializer::SourceSceneObject;
    let mut row = SourceSceneObject::placement(
        prop.model_id, prop.source_position.x, prop.source_position.z,
    );
    row.position.y = prop.bounce_y_fixed;
    match family {
        BrokenPipe::Aircraft { .. } => {
            row.orientation.yaw = prop.source_heading as u16;
            row.orientation.pitch = prop.tilt_angle as u16;
            row.orientation.roll = prop.roll_angle as u16;
            source_object_transform(exe, &row)
        }
        BrokenPipe::Lab => Ok(source_matrix_transform(source_object_base(exe, &row)?)),
    }
}

fn source_object_matrix(
    exe: &[u8],
    object: &fighting_force_pc_core::pc_scene_static_initializer::SourceSceneObject,
) -> Result<SceneMatrix, String> {
    let mut matrix = source_object_base(exe, object)?;
    if object.orientation.yaw != 0 {
        matrix
            .rotate_y(exe, i32::from(object.orientation.yaw as i16))
            .map_err(str::to_owned)?;
    }
    if object.orientation.roll != 0 {
        source_rotate_z(&mut matrix, exe, i32::from(object.orientation.roll as i16))?;
    }
    if object.orientation.pitch != 0 {
        matrix
            .rotate_x(exe, i32::from(object.orientation.pitch as i16))
            .map_err(str::to_owned)?;
    }
    Ok(matrix)
}

/// 004206C0 writes C72780[0x10c] = 0044B310. Its first
/// continuation (0041F630) draws registered companion C5AFC8[0x234].
fn rotating_scene_attachment(model: i32) -> Option<i32> {
    match model {
        0x10c => Some(0x234),
        _ => None,
    }
}

#[derive(Component)]
struct RotatingSceneAttachment {
    slot: usize,
    companion: i32,
}

fn sync_rotating_scene_attachments(
    run: Res<StageRun>,
    sequence: Option<Res<crate::scripted_object_runtime::SequenceObjects>>,
    order: Option<Res<crate::game::scene_update_order::SceneUpdateOrder>>,
    mut attachments: Query<(&RotatingSceneAttachment, &mut Transform, &mut Visibility)>,
) {
    let Some(sequence) = sequence else { return };
    let exe = sequence.executable_arc();
    for (attachment, mut transform, mut visibility) in &mut attachments {
        let row = scene_row_visual::owns_projection(
            &sequence, order.as_deref(), None, attachment.slot,
        )
        .then(|| sequence.ordered_row(attachment.slot))
        .flatten();
        let Some(row) = row.filter(|row| rotating_scene_attachment(row.model_id) == Some(attachment.companion)) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let matrix = source_object_matrix(&exe, row).and_then(|mut matrix| {
            // 0041F630 rotates the same authored body basis by C5B560 << 12.
            matrix.rotate_y(&exe, (run.ticks as u32).wrapping_shl(12) as i32)?;
            Ok(matrix)
        });
        match matrix {
            Ok(matrix) => {
                *transform = source_matrix_transform(matrix);
                *visibility = Visibility::Visible;
            }
            Err(error) => {
                *visibility = Visibility::Hidden;
                error!("scene attachment slot {}: {error}", attachment.slot);
            }
        }
    }
}

fn sync_clock_fans(
    run: Res<StageRun>, collision: Res<crate::world_collision::WorldCollision>,
    mut fans: Query<(&ClockFanVisual, &mut Transform)>,
) {
    for (fan, mut transform) in &mut fans {
        *transform = source_matrix_transform(source_fan_matrix(collision.executable(),
            fan.position, run.ticks).expect("source fan matrix tables"));
    }
}

fn sync_scripted_helicopter(
    sequence: Option<Res<crate::scripted_object_runtime::SequenceObjects>>,
    collision: Res<crate::world_collision::WorldCollision>,
    mut visuals: Query<(&ScriptedHelicopterVisual, &mut Transform, &mut Visibility)>,
) {
    let Some(sequence) = sequence else { return };
    let stage = collision
        .stage_id()
        .campaign_index()
        .expect("numbered source stage") as i32;
    for (visual, mut transform, mut visibility) in &mut visuals {
        let Some(object) = sequence.placement(visual.origin) else {
            continue;
        };
        let draws = source_helicopter_draws(collision.executable(), object, sequence.tick, stage)
            .expect("source helicopter draw tables");
        if let Some((_, matrix)) = draws.into_iter().find(|(model, _)| *model == visual.model) {
            *transform = source_matrix_transform(matrix);
            *visibility = Visibility::Visible;
        } else {
            *visibility = Visibility::Hidden;
        }
    }
}

pub struct StageSceneVisualPlugin;

#[derive(Component)]
pub(crate) struct Stage12GatePart {
    model_id: i32,
    x_fixed: i32,
    z_fixed: i32,
}

#[derive(Component)]
struct Stage21ObjectVisual { slot: usize, model: i16 }

#[derive(Resource, Default)]
pub(crate) struct Stage21MeshHandles(HashMap<i16, Handle<Mesh>>);

#[derive(Component)]
struct Stage41TrainVisual { origin: usize }

#[derive(Component)]
struct ScriptedHelicopterVisual { origin: usize, model: i32 }

#[derive(Component)]
struct ClockFanVisual { position: [i32; 3] }


#[derive(Resource)]
struct Stage41SurfaceMesh {
    mesh: Handle<Mesh>,
    bindings: stage_scene_mesh::ModelUvBindings,
    source_descriptors: Vec<Descriptor>,
    mapping: stage_scene_mesh::DescriptorUvMapping,
    surface: SubwaySurfaceBinding,
    last_spans: Option<[[f32; 2]; 4]>,
}

#[derive(Resource)]
struct ProximityDoorMeshes {
    meshes: Vec<(Handle<Mesh>,stage_scene_mesh::ModelUvBindings)>,
    descriptors: Vec<Descriptor>,
    mapping: stage_scene_mesh::DescriptorUvMapping,
    binding: DoorSurfaceBinding,
    offsets: [i16;6],
    last_counters: Option<[i32;2]>,
}

#[derive(Resource)]
struct AircraftSurfaceMeshes {
    meshes: Vec<(Handle<Mesh>,stage_scene_mesh::ModelUvBindings)>,
    descriptors: Vec<Descriptor>,
    mapping: stage_scene_mesh::DescriptorUvMapping,
    binding: fighting_force_pc_core::pc_stage63_surface_binding::AircraftSurfaceBinding,
    offsets: [i16;2],
    last_counter: Option<i32>,
}

impl Plugin for StageSceneVisualPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<crate::stage_render_binding::SharedStageViewsPlugin>(){
            app.add_plugins(crate::stage_render_binding::SharedStageViewsPlugin);
        }
        app.add_plugins((scene_row_visual::SceneRowVisualPlugin,crate::stage72_environment_visual::Stage72EnvironmentVisualPlugin))
            .init_resource::<Stage21MeshHandles>()
            .init_resource::<crate::stage_render_binding::StageRenderAllocations>()
            .add_systems(Startup, setup_stage_scene.run_if(bevy::ecs::schedule::common_conditions::resource_exists::<StageSceneAssets>))
            .add_systems(
                PostUpdate,
                sync_rotating_scene_attachments
                    .before(bevy::transform::TransformSystems::Propagate)
                    .run_if(crate::stage_render_binding::ordinary_projection_active),
            )
            .add_systems(Update, (
                update_stage12_gate,
                update_stage21_objects,
                sync_stage41_trains,
                sync_scripted_helicopter,
                sync_clock_fans,
                sync_scripted_bus,
                refresh_stage41_surface,
                refresh_proximity_door_surfaces,
                refresh_aircraft_surfaces,
                update_sliding_doors,
                update_final_door,
                update_section_visibility,
                sync_damageable_scene.after(update_section_visibility),
                sync_linked_parts,
            ).in_set(crate::stage_render_binding::StageSurfaceProjection).run_if(crate::stage_render_binding::ordinary_projection_active)
                .run_if(bevy::ecs::schedule::common_conditions::resource_exists::<StageSceneAssets>));
    }
}

pub(crate) fn setup_stage_scene(
    mut commands: Commands,
    scene: Res<StageSceneAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut raster: ResMut<super::remaster_rendering::RemasterSurfaceRegistry>,
    mut stage21_meshes: ResMut<Stage21MeshHandles>,
    host: Option<Res<crate::stage21_object_host::Stage21ObjectHost>>,
    stage41_host: Option<Res<crate::stage41_host::Stage41Host>>,
    sequence: Option<Res<crate::scripted_object_runtime::SequenceObjects>>,
    scene_order: Option<Res<crate::game::scene_update_order::SceneUpdateOrder>>,
    cryo: Option<Res<crate::cryo_chamber_host::CryoChamberRuntime>>,
    collision: Res<crate::world_collision::WorldCollision>,
    blueprint: Res<super::content::StageBlueprint>,
    mut owned:ResMut<crate::stage_render_binding::StageRenderAllocations>,
) {
    if let Some(art) = &scene.helcop_overlay_art {
        let texture = owned.image(&mut images, Image::new(
            Extent3d { width: 256, height: 256, depth_or_array_layers: 1 },
            TextureDimension::D2,
            art.rgba.clone(),
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        ));
        commands.insert_resource(helcop_overlay::OverlaySurface { texture, descriptor: art.descriptor });
    }
    let texture = owned.image(&mut images,if let Some((atlas, _)) = &scene.textures.modern_atlas {
        let mut keyed = fighting_force_pc_core::pc_assets::RgbaSheet {
            width: atlas.width, height: atlas.height, pixels: atlas.pixels.clone(),
        };
        preserve_source_color_key(&mut keyed.pixels);
        // Key before mip generation, so the modern sampler retains source holes.
        super::modern_texture_atlas::image(&keyed)
    } else {
        let mut pixels = stage_scene_mesh::source_page_atlas(&scene.textures.pages)
            .expect("source texture pages checked before app startup");
        preserve_source_color_key(&mut pixels);
        Image::new(
            Extent3d {
                width: 1024,
                height: 1024,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            pixels,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        )
    });
    if let Some((_, patches)) = &scene.textures.modern_atlas {
        owned.art(&texture, patches);
    }
    let material = owned.material(&mut materials,StandardMaterial {
        base_color_texture: Some(texture.clone()),
        //00428ad0 enables the source texture color key. Alpha is binary here.
        alpha_mode: AlphaMode::Mask(0.5),
        unlit: true,
        cull_mode: Some(Face::Front),
        ..default()
    });
    //00426de0 leaves TL alpha 100 after each mesh; 00424ed0 enables blending
    //for descriptor low bits 1/2/3. Preserve that coverage in both views.
    let blend_material = owned.material(&mut materials,StandardMaterial {
        base_color_texture: Some(texture),
        base_color: Color::srgba(1.0,1.0,1.0,100.0/255.0),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        cull_mode: Some(Face::Front),
        ..default()
    });
    raster.register(&material);
    // Helicopter panels are textured 3D meshes even when their PDT
    // descriptor requests alpha. Keep their PC blend and share the opaque
    // atlas's response maps in the lit view.
    raster.register(&blend_material);
    let item_meshes: HashMap<_, _> = scene.models.iter().filter_map(|(id, geometry)| {
        match stage_scene_mesh::model_mesh(geometry, &scene.textures.pdt_descriptors, 256) {
            Ok(mesh) => Some((id, (owned.mesh(&mut meshes,mesh), material.clone()))),
            Err(error) => {
                warn!("Stage {} source model {id:#x} has no generic MOD surface: {error}", scene.stage.as_str());
                None
            }
        }
    }).collect();
    let mut train_meshes = HashMap::new();
    if let Some(surface) = scene.stage41_surface_binding {
        let source_descriptors = scene.textures.source_descriptors.as_ref()
            .expect("Stage 41 source descriptors retained");
        let geometry = scene.models.geometry(302).expect("Stage 41 TRAIN1 loaded");
        let (train_mesh, bindings) = stage_scene_mesh::model_mesh_with_uv_bindings(
            geometry, source_descriptors, 256, &scene.textures.uv_mapping,
        ).expect("Stage 41 TRAIN1 source UV binding checked");
        let handle = owned.mesh(&mut meshes,train_mesh);
        train_meshes.insert(302, handle.clone());
        for id in [303, 304] {
            let geometry = scene.models.geometry(id).expect("Stage 41 train part loaded");
            train_meshes.insert(id, owned.mesh(&mut meshes,stage_scene_mesh::model_mesh(
                geometry, &scene.textures.pdt_descriptors, 256,
            ).expect("Stage 41 train part source mesh checked")));
        }
        commands.insert_resource(Stage41SurfaceMesh {
            mesh: handle,
            bindings,
            source_descriptors: source_descriptors.clone(),
            mapping: scene.textures.uv_mapping.clone(),
            surface,
            last_spans: None,
        });
    }
    let mut handles = HashMap::new();
    if let Some((binding,offsets))=scene.stage51_surface_binding {
        let descriptors=scene.textures.source_descriptors.as_ref().expect("door source descriptors retained");
        let mut animated=Vec::new();
        for (id,geometry) in scene.models.iter() {
            let uses_door=geometry.faces.iter().any(|face| !face.line && usize::try_from(face.descriptor_index).ok()
                .and_then(|i|i.checked_sub(256)).is_some_and(|i|binding.descriptor_window().contains(&i)));
            if !uses_door {continue;}
            let (mesh,uv)=stage_scene_mesh::model_mesh_with_uv_bindings(geometry,descriptors,256,&scene.textures.uv_mapping)
                .expect("source door mesh checked");
            let handle=owned.mesh(&mut meshes,mesh);
            handles.insert(id,handle.clone());
            animated.push((handle,uv));
        }
        commands.insert_resource(ProximityDoorMeshes {meshes:animated,descriptors:descriptors.clone(),
            mapping:scene.textures.uv_mapping.clone(),binding,offsets,last_counters:None});
    }
    if let Some((binding,offsets))=scene.aircraft_surface_binding {
        let descriptors=scene.textures.source_descriptors.as_ref().expect("aircraft source descriptors retained");
        let changed=binding.indices();let mut animated=Vec::new();
        for (id,geometry) in scene.models.iter() {
            if !geometry.faces.iter().any(|face|!face.line && usize::try_from(face.descriptor_index).ok()
                .and_then(|i|i.checked_sub(256)).is_some_and(|i|changed.contains(&i))) {continue;}
            let (mesh,uv)=stage_scene_mesh::model_mesh_with_uv_bindings(geometry,descriptors,256,&scene.textures.uv_mapping)
                .expect("source aircraft surface mesh");
            let handle=owned.mesh(&mut meshes,mesh);handles.insert(id,handle.clone());animated.push((handle,uv));
        }
        commands.insert_resource(AircraftSurfaceMeshes {meshes:animated,descriptors:descriptors.clone(),
            mapping:scene.textures.uv_mapping.clone(),binding,offsets,last_counter:None});
    }
    if scene.stage.as_str() == "21" {
        for id in [0xa3, 0xae] {
            let geometry = scene.models.geometry(id).expect("Stage 21 break model loaded");
            stage21_meshes.0.insert(id as i16, owned.mesh(&mut meshes,stage_scene_mesh::model_mesh(geometry, &scene.textures.pdt_descriptors,256).expect("Stage 21 break mesh")));
        }
    }
    let art_records = RegisteredModels::from_stage(scene.stage.as_str()).ok();
    for instance in &scene.instances {
        if instance.model_id == 0x155 {
            let origin = instance.source_mpd_offset.expect("scripted helicopter placement identity");
            let initial = fighting_force_pc_core::pc_scene_static_initializer::SourceSceneObject {
                position: fighting_force_pc_core::pc_scene_static_initializer::SourcePosition {
                    x: instance.x_fixed, y: instance.y_fixed, z: instance.z_fixed,
                },
                orientation: fighting_force_pc_core::pc_scene_static_initializer::ObjectOrientation {
                    yaw: instance.heading_u16, ..Default::default()
                },
                model_id: instance.model_id, ..Default::default()
            };
            let object = sequence.as_ref().and_then(|s|s.placement(origin)).unwrap_or(&initial);
            let tick = sequence.as_ref().map_or(0,|s|s.tick);
            let stage_index = scene.stage.campaign_index().expect("numbered stage camera index") as i32;
            let draws = source_helicopter_draws(collision.executable(),object,tick,stage_index)
                .expect("source helicopter draw tables");
            for model in [0x155,0x234,0x342] {
                if model == 0x342 && stage_index == 18 { continue; }
                let mesh = handles.entry(model).or_insert_with(|| {
                    let geometry = scene.models.geometry(model).expect("source helicopter part loaded");
                    owned.mesh(&mut meshes,stage_scene_mesh::model_mesh(geometry,&scene.textures.pdt_descriptors,256)
                        .expect("source helicopter part mesh"))
                });
                let matrix = draws.iter().find(|(id,_)|*id==model).map(|(_,matrix)|*matrix);
                let geometry = scene.models.geometry(model).expect("source helicopter part loaded");
                let blended = geometry.faces.iter().filter(|face|!face.line).any(|face| {
                    let index = usize::try_from(face.descriptor_index).expect("validated descriptor");
                    scene.textures.pdt_descriptors[index-256].flags & 3 != 0
                });
                commands.spawn((crate::stage_render_binding::StageRenderEntity,ScriptedHelicopterVisual {origin,model}, Mesh3d(mesh.clone()),
                    MeshMaterial3d(if blended {blend_material.clone()} else {material.clone()}),
                    if matrix.is_some() {Visibility::Visible} else {Visibility::Hidden},
                    matrix.map(source_matrix_transform).unwrap_or_default()));
            }
            continue;
        }
        if matches!(scene.stage.as_str(), "41" | "42") && instance.model_id == 302 {
            let origin = instance.source_mpd_offset.expect("Stage 41 train MPD origin");
            let parts = scene.stage41_train_draws.get(&origin)
                .expect("Stage 41 train draw plan");
            let runtime_index = stage41_host.as_ref()
                .and_then(|host| host.train_origins.iter().position(|value| *value == origin))
                .expect("Stage 41 train origin absent from canonical runtime");
            let runtime_z = stage41_host.as_ref().unwrap().runtime.objects[runtime_index].z;
            let mut train = commands.spawn((crate::stage_render_binding::StageRenderEntity,
                Stage41TrainVisual { origin },
                Visibility::Visible,
                Transform::from_xyz(
                    instance.x_fixed as f32 / 65536.0 * WORLD_SCALE,
                    -(instance.y_fixed as f32) / 65536.0 * WORLD_SCALE,
                    runtime_z as f32 / 65536.0 * WORLD_SCALE,
                ).with_rotation(Quat::from_rotation_y(
                    -(instance.heading_u16 as f32) * std::f32::consts::TAU / 65536.0,
                )),
            ));
            train.with_children(|children| {
                for part in parts {
                    let model = match part.mesh {
                        MeshRef::Current(id) => id,
                        other => other.model_id(),
                    };
                    let position = part.matrix.0;
                    let reversed = position[0][0] < 0.0;
                    // MOD vertices already reflect source local Z at the mesh
                    // boundary; reflect each callback-local translation too.
                    children.spawn((
                        Mesh3d(train_meshes.get(&model).expect("Stage 41 part mesh").clone()),
                        MeshMaterial3d(material.clone()),
                        Visibility::Visible,
                        Transform::from_xyz(
                            position[0][3] * WORLD_SCALE,
                            -position[1][3] * WORLD_SCALE,
                            -position[2][3] * WORLD_SCALE,
                        ).with_rotation(if reversed { Quat::from_rotation_y(std::f32::consts::PI) }
                            else { Quat::IDENTITY }),
                    ));
                }
            });
            continue;
        }
        let mesh = handles.entry(instance.model_id).or_insert_with(|| {
            let geometry = scene
                .models
                .geometry(instance.model_id)
                .expect("source model checked before app startup");
            owned.mesh(&mut meshes,
                stage_scene_mesh::model_mesh(geometry, &scene.textures.pdt_descriptors, 256)
                    .expect("source mesh checked before app startup"),
            )
        });
        if scene.stage.as_str() == "21" {
            stage21_meshes.0.insert(instance.model_id as i16, mesh.clone());
        }
        let mut entity = commands.spawn((crate::stage_render_binding::StageRenderEntity,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Visibility::Visible,
            Transform::from_xyz(
                instance.x_fixed as f32 / 65536.0 * WORLD_SCALE,
                -(instance.y_fixed as f32) / 65536.0 * WORLD_SCALE,
                instance.z_fixed as f32 / 65536.0 * WORLD_SCALE,
            ).with_rotation(Quat::from_rotation_y(
                -(instance.heading_u16 as f32) * std::f32::consts::TAU / 65536.0,
            )),
        ));
        if let Some(art) = art_records.as_ref().and_then(|r| r.get(instance.model_id)) {
            crate::afterglow::SetPiece::attach_record(&mut entity, art.record, instance.source_mpd_offset);
        }
        if scene.stage.as_str()=="72"&&instance.model_id==0x1b4{
            //41A590 C72E50→44BD80 draws registered lift bands relative to this row.
            entity.insert(crate::stage72_environment_visual::Stage72EnvironmentRoot);
        }
        //Only the simulation owner can claim this expandedslot; generated
        //children must never resolve through their sharedMPDoffset.
        let canonical_scene_slot=instance.source_scene_slot.filter(|&slot|
            sequence.as_ref().is_some_and(|owner|scene_row_visual::owns_projection(owner,scene_order.as_deref(),cryo.as_deref(),slot)));
        if let Some(slot)=canonical_scene_slot{entity.insert(scene_row_visual::SceneRowVisual{slot});}
        //Non-sparse owners are ignored; preserve the authored initialized mesh.
        if let Some(slot)=instance.source_scene_slot{entity.insert(crate::game::static_scene_rows::visual::StaticSceneRowVisual{slot,externally_selected:true});}
        //42C560 controls have one live owner; Stage11 uses StaticSceneRows.
        if scene.stage.campaign_index().is_some_and(|i|matches!(i,1|3|17))&&(464..472).contains(&instance.model_id){
            if let Some(mpd)=instance.source_mpd_offset{entity.insert(crate::game::actor_environment_visual::EnvironmentControlVisual{mpd});}
        }
        if instance.model_id==0x5d{if let Some(slot)=instance.source_scene_slot{entity.insert(crate::game::parked_wheels::visual::ParkedWheelVisual{slot});}}
        if instance.model_id == 0x190 {
            let position = [instance.x_fixed, instance.y_fixed, instance.z_fixed];
            entity.insert((ClockFanVisual { position }, source_matrix_transform(
                source_fan_matrix(collision.executable(), position, 0).expect("source fan matrix tables"))));
        }
        if let Some(owner) = instance.linked_owner { entity.insert(LinkedPropVisual { owner }); }
        if instance.model_id==0x10d {
            if let Some(origin)=instance.source_mpd_offset {
                if sequence.as_ref().and_then(|owner|owner.placement(origin)).is_some() {
                    entity.insert(ScriptedBusVisual {origin});
                }
            }
        }

        if scene.stage.as_str() == "21" {
            if let Some(slot) = instance.placement_index.and_then(|index| host.as_ref().and_then(|host| host.static_slot_for_placement(index))) {
                entity.insert(Stage21ObjectVisual { slot, model: instance.model_id as i16 });
            }
        }
        if scene.stage.as_str() == "31" {
            if let Some(rule) = fighting_force_pc_core::pc_stage31_visibility::model_rule(instance.model_id) {
                entity.insert(SectionVisibility { rule, x: instance.x_fixed, z: instance.z_fixed });
            }
        }
        // The gate assembly has its own source draw/removal rules. Every
        // other bound Prop follows its live model, regardless of hit family.
        let stage12_gate_draw = scene.stage.as_str() == "12"
            && matches!(instance.model_id, 123 | 124);
        if let Some(offset) = instance.source_mpd_offset {
            if !stage12_gate_draw && instance.model_id!=0x5d
                && blueprint.props.iter().any(|prop| prop.source_mpd_offset == offset) {
                entity.insert(DamageableSceneObject { offset });
            }
        }
        // 0040ff90 draws MDOOR twice, with the second half turned 180°.
        if scene.stage.as_str() == "31" && instance.model_id == 212 {
            let origin = Vec3::new(instance.x_fixed as f32 / 65536.0 * WORLD_SCALE,
                0.0, instance.z_fixed as f32 / 65536.0 * WORLD_SCALE);
            entity.insert(FinalDoorVisual { origin });
        }
        // 0040fef0/0040ff40 translate these source models along local X/Z.
        if scene.stage.as_str() == "31" && matches!(instance.model_id, 467..=470) {
            entity.insert(SlidingDoorVisual {
                model: instance.model_id,
                origin: Vec3::new(instance.x_fixed as f32 / 65536.0 * WORLD_SCALE,
                    0.0, instance.z_fixed as f32 / 65536.0 * WORLD_SCALE),
            });
        }
        // PC 0043b000 removes the added 12GATE1 object and replaces each
        // 12GATE2 object with model 55, the null-resource marker.
        if stage12_gate_draw {
            entity.insert(Stage12GatePart {
                model_id: instance.model_id,
                x_fixed: instance.x_fixed,
                z_fixed: instance.z_fixed,
            });
        }
        if scene.stage.as_str() == "31" && instance.model_id == 212 {
            let origin = Vec3::new(instance.x_fixed as f32 / 65536.0 * WORLD_SCALE,
                0.0, instance.z_fixed as f32 / 65536.0 * WORLD_SCALE);
            commands.spawn((crate::stage_render_binding::StageRenderEntity,Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()),
                Visibility::Visible, Transform::from_translation(origin)
                    .with_rotation(Quat::from_rotation_y(std::f32::consts::PI)),
                FinalDoorVisual { origin }));
        }
        if let Some(slot) = canonical_scene_slot {
            if let Some(companion) = rotating_scene_attachment(instance.model_id) {
                let (mesh, surface) = item_meshes.get(&companion)
                    .expect("admitted rotating scene attachment mesh");
                commands.spawn((
                    crate::stage_render_binding::StageRenderEntity,
                    RotatingSceneAttachment { slot, companion },
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(surface.clone()),
                    Transform::default(),
                    Visibility::Hidden,
                ));
            }
        }
    }
    commands.insert_resource(crate::stage_visual::item_visual::ItemMeshHandles(item_meshes));
    info!(
        "Stage {} source scene: {} drawn instances, {} unique meshes",
        scene.stage.as_str(),
        scene.instances.len(),
        handles.len()
    );
}

fn sync_stage41_trains(
    host: Option<Res<crate::stage41_host::Stage41Host>>,
    mut trains: Query<(&Stage41TrainVisual, &mut Transform)>,
) {
    let Some(host) = host else { return };
    for (train, mut transform) in &mut trains {
        let Some(index) = host.train_origins.iter().position(|offset| *offset == train.origin)
            else { continue };
        if let Some(object) = host.runtime.objects.get(index) {
            transform.translation.z = object.z as f32 / 65536.0 * WORLD_SCALE;
        }
    }
}

fn refresh_stage41_surface(
    host: Option<Res<crate::stage41_host::Stage41Host>>,
    surface: Option<ResMut<Stage41SurfaceMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut reported: Local<bool>,
) {
    let (Some(host), Some(mut surface)) = (host, surface) else { return };
    let spans = host.runtime.projected_spans.map(|span| [span.near, span.far]);
    // Stage41Runtime starts with zeroed output; only the stage callback
    // projects the first descriptor spans.
    if spans.iter().all(|span| *span == [0.0, 0.0]) { return; }
    if surface.last_spans == Some(spans) { return; }
    let outcome = (|| {
        if usize::try_from(host.runtime.surface.descriptor_group_base).ok()
            != Some(surface.surface.descriptor_group_base) {
            return Err("Stage 41 runtime and loaded OBJECT.PDT group bases differ".to_string());
        }
        surface.surface.apply(&mut surface.source_descriptors, spans)?;
        let mut mesh = meshes.get_mut(&surface.mesh)
            .ok_or("Stage 41 TRAIN1 mesh is unavailable")?;
        surface.bindings.refresh(&mut mesh, &surface.source_descriptors,
            &surface.surface.descriptor_indices, &surface.mapping)?;
        Ok::<_, String>(())
    })();
    match outcome {
        Ok(()) => { surface.last_spans = Some(spans); *reported = false; }
        Err(error) if !*reported => { warn!("Stage 41 moving surface: {error}"); *reported = true; }
        Err(_) => {}
    }
}

fn refresh_proximity_door_surfaces(
    host: Option<Res<crate::script_gate_runtime::ScriptGateRuntime>>,
    surfaces: Option<ResMut<ProximityDoorMeshes>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let (Some(host),Some(mut surfaces))=(host,surfaces) else {return};
    let Some(counters)=host.proximity_door_counters() else {return};
    if surfaces.last_counters==Some(counters) {return;}
    let binding=surfaces.binding;
    let offsets=surfaces.offsets;
    binding.apply(&mut surfaces.descriptors,offsets,counters,false).expect("validated source door binding");
    let changed:Vec<_>=binding.descriptor_window().collect();
    for (handle,uv) in &surfaces.meshes {
        let mut mesh=meshes.get_mut(handle).expect("persistent door mesh");
        uv.refresh(&mut mesh,&surfaces.descriptors,&changed,&surfaces.mapping).expect("validated door UV patch");
    }
    surfaces.last_counters=Some(counters);
}

fn refresh_aircraft_surfaces(
    run:Option<Res<StageRun>>,surfaces:Option<ResMut<AircraftSurfaceMeshes>>,mut meshes:ResMut<Assets<Mesh>>,
) {
    let (Some(run),Some(mut surfaces))=(run,surfaces) else {return;};
    let counter=run.aircraft_door_opening;
    if surfaces.last_counter==Some(counter) {return;}
    let binding=surfaces.binding;let offsets=surfaces.offsets;
    binding.apply(&mut surfaces.descriptors,offsets,counter,false).expect("source aircraft surface descriptors");
    for (handle,uv) in &surfaces.meshes {
        uv.refresh(&mut meshes.get_mut(handle).expect("persistent aircraft mesh"),&surfaces.descriptors,
            &binding.indices(),&surfaces.mapping).expect("source aircraft UV update");
    }
    surfaces.last_counter=Some(counter);
}

fn update_stage12_gate(
    run: Option<Res<StageRun>>,
    props: Query<&Prop>,
    mut gates: Query<(&Stage12GatePart, &mut Visibility, &mut Transform)>,
    mut reported: Local<bool>,
) {
    let Some(run) = run else { return };
    let open = matches!(run.section,StageSection::GateOpened|StageSection::BeyondGate);
    let mut count = 0;
    for (part, mut visibility, mut transform) in &mut gates {
        let panel = (part.model_id == 124).then(|| props.iter().find(|prop| {
            prop.gate_motion.as_ref().is_some_and(|motion| {
                motion.origin.x == part.x_fixed && motion.origin.z == part.z_fixed
            })
        })).flatten();
        let broken = panel.is_some_and(|prop| prop.model_id == 0x37);
        if let Some(prop) = panel {
            transform.translation.x = prop.source_position.x as f32 / 65536.0 * WORLD_SCALE;
            transform.translation.z = prop.source_position.z as f32 / 65536.0 * WORLD_SCALE;
        }
        *visibility = if open || broken {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
        count += 1;
    }
    if open && !*reported {
        info!("Stage 12 gate assembly visibility disabled for {count} source instance(s)");
        *reported = true;
    }
}


fn update_stage21_objects(
    host: Option<Res<crate::stage21_object_host::Stage21ObjectHost>>,
    meshes: Res<Stage21MeshHandles>,
    props:Query<&crate::game::Prop>,
    mut visuals: Query<(&mut Stage21ObjectVisual, &mut Transform, &mut Mesh3d, &mut Visibility)>,
) {
    let Some(host) = host else {return;};
    for (mut visual,mut transform,mut mesh,mut visibility) in &mut visuals {
        let prop=host.prop_owner(visual.slot).and_then(|entity|props.get(entity).ok());
        let object=match host.view(visual.slot,prop){Ok(view)=>view,Err(error)=>{*visibility=Visibility::Hidden;error!("Stage21 current scene owner: {error}");continue}};
        *visibility = if object.model == 0x37 { Visibility::Hidden } else { Visibility::Visible };
        transform.translation = Vec3::new(
            object.position[0] as f32 / 65536.0 * WORLD_SCALE,
            -object.position[1] as f32 / 65536.0 * WORLD_SCALE,
            object.position[2] as f32 / 65536.0 * WORLD_SCALE,
        );
        transform.rotation = Quat::from_rotation_y(-(object.heading as f32)*std::f32::consts::TAU/65536.0)
            * Quat::from_rotation_x(-(object.pitch as f32)*std::f32::consts::TAU/65536.0);
        let Ok(model)=i16::try_from(object.model)else{*visibility=Visibility::Hidden;error!("Stage21 draw model outside source short catalog");continue};
        if model!=visual.model{if let Some(handle)=meshes.0.get(&model){mesh.0=handle.clone();visual.model=model;}}
    }
}


/// Render-only source draw transform; collision remains owned by gate controls.
#[derive(Component)]
pub(crate) struct SlidingDoorVisual { model: i32, origin: Vec3 }

fn update_sliding_doors(
    host: Option<Res<crate::script_gate_runtime::ScriptGateRuntime>>,
    mut doors: Query<(&SlidingDoorVisual, &mut Transform)>,
) {
    let Some(host) = host else { return };
    // MOD geometry reflects local Z at the asset boundary; offsets must match.
    let distance = f32::from(host.door_motion_counter()) * 8.0 * WORLD_SCALE;
    for (door, mut transform) in &mut doors {
        let local = match door.model {
            467 => Vec3::new(-distance, 0.0, 0.0),
            468 => Vec3::new(distance, 0.0, 0.0),
            469 => Vec3::new(0.0, 0.0, -distance),
            470 => Vec3::new(0.0, 0.0, distance),
            _ => unreachable!("source sliding door models validated at attachment"),
        };
        transform.translation = door.origin + transform.rotation * local;
    }
}

#[derive(Component)]
pub(crate) struct FinalDoorVisual { origin: Vec3 }

fn update_final_door(
    host: Option<Res<crate::script_gate_runtime::ScriptGateRuntime>>,
    mut doors: Query<(&FinalDoorVisual, &mut Transform), Without<SlidingDoorVisual>>,
) {
    let Some(host) = host else { return };
    let offset = Vec3::new(0.0, 0.0, -(host.final_door_counter() as f32) * 8.0 * WORLD_SCALE);
    for (door, mut transform) in &mut doors {
        transform.translation = door.origin + transform.rotation * offset;
    }
}

#[derive(Component)]
struct SectionVisibility {
    rule: fighting_force_pc_core::pc_stage31_visibility::SectionDrawRule,
    x: i32,
    z: i32,
}

fn update_section_visibility(
    host: Option<Res<crate::script_gate_runtime::ScriptGateRuntime>>,
    mut objects: Query<(&SectionVisibility, &mut Visibility)>,
) {
    let Some(host) = host else { return };
    for (object, mut visibility) in &mut objects {
        *visibility = if fighting_force_pc_core::pc_stage31_visibility::visible(
            object.rule, host.source_stage_state(), host.door_motion_counter(), object.x, object.z,
        ) { Visibility::Visible } else { Visibility::Hidden };
    }
}

#[derive(Component)]
pub(crate) struct DamageableSceneObject { pub(crate) offset: usize }

fn sync_damageable_scene(
    props: Query<&Prop>,
    handles: Option<Res<crate::stage_visual::item_visual::ItemMeshHandles>>,
    host: Option<Res<crate::script_gate_runtime::ScriptGateRuntime>>,
    sequence: Option<Res<crate::scripted_object_runtime::SequenceObjects>>,
    collision: Res<crate::world_collision::WorldCollision>,
    mut visuals: Query<(&DamageableSceneObject, &mut Mesh3d, &mut Visibility, &mut Transform)>,
) {
    let Some(handles) = handles else { return };
    for (visual, mut mesh, mut visibility, mut transform) in &mut visuals {
        let Some(prop) = props.iter().find(|p| p.source_mpd_offset == visual.offset) else { continue };
        if prop.model_id == 0x37 { *visibility = Visibility::Hidden; continue; }
        if let Some(shell) = &prop.shell {
            let pose = shell.draw_pose;
            let angle = |value: i16| f32::from(value) * std::f32::consts::TAU / 65536.0;
            transform.translation.y = super::world_collision::FixedPoint::height_world(prop.bounce_y_fixed)
                + pose.translation_y as f32 / 65536.0 * WORLD_SCALE;
            transform.rotation = Quat::from_rotation_y(-angle(pose.heading))
                * Quat::from_rotation_z(-angle(pose.pitch_angle))
                * Quat::from_rotation_x(-angle(pose.roll_angle));
        }

        if let Some(body) = crate::game::parked_wheels::visual::body_transform(collision.executable(), prop) {
            *transform = body;
        } else if prop.uses_simple_motion_pose() {
            let angle = |value: i16| f32::from(value) * std::f32::consts::TAU / 65536.0;
            transform.translation.y = super::world_collision::FixedPoint::height_world(prop.bounce_y_fixed);
            transform.rotation = Quat::from_rotation_y(-angle(prop.source_heading))
                * Quat::from_rotation_x(-angle(prop.tilt_angle))
                * Quat::from_rotation_z(-angle(prop.roll_angle));
        }
        //The physical car owns its live pose even after2ED replaces its model.
        if prop.pimpcar_motion.is_some() {
            let position=prop.source_position.world();
            transform.translation.x=position.x;
            transform.translation.z=position.y;
        }
        if let Some(motion) = prop.gate_motion {
            let position = prop.source_position.world();
            transform.translation.x = position.x;
            transform.translation.z = position.y;
            // Same shared GateMotion render boundary as StageVisual: source
            //shaking changes the live position; falling changes the X turn.
            transform.rotation = Quat::from_rotation_y(
                -(prop.source_heading as f32) * std::f32::consts::TAU / 65536.0,
            ) * Quat::from_rotation_x(
                -(motion.angle as f32) * std::f32::consts::TAU / 65536.0,
            );
        }
        // A model replacement may switch from a section callback to generic draw.
        let visible = host.as_ref().map_or(true, |host| {
            fighting_force_pc_core::pc_stage31_visibility::model_rule(prop.model_id).map_or(true, |rule| {
                fighting_force_pc_core::pc_stage31_visibility::visible(rule,host.source_stage_state(),
                    host.door_motion_counter(),prop.source_position.x,prop.source_position.z)
            })
        });
        *visibility = if visible { Visibility::Visible } else { Visibility::Hidden };
        if let Some(object) = sequence.as_ref().and_then(|s|s.placement(visual.offset)) {
            if object.model_id == 0x37 { *visibility = Visibility::Hidden; continue; }
            *transform = source_object_transform(collision.executable(),object)
                .expect("source sequence object draw tables");
        }
        if let Some(family) = fighting_force_pc_core::pc_broken_pipe::BrokenPipe::from_model(prop.model_id) {
            *transform = broken_pipe_transform(collision.executable(), prop, family)
                .expect("verified broken pipe draw matrix tables");
        }
        if let Some((handle, _)) = handles.0.get(&prop.model_id) { mesh.0 = handle.clone(); }
    }
}



#[derive(Component)]
struct LinkedPropVisual { owner: usize }

fn sync_linked_parts(
    props: Query<&Prop>,
    handles: Option<Res<crate::stage_visual::item_visual::ItemMeshHandles>>,
    mut visuals: Query<(&LinkedPropVisual, &mut Mesh3d, &mut Visibility, &mut Transform)>,
) {
    let Some(handles) = handles else { return };
    for (link,mut mesh,mut visibility,mut transform) in &mut visuals {
        let Some(part) = props.iter().find(|p|p.source_mpd_offset == link.owner)
            .and_then(|p|p.shell.as_ref()).map(|s|s.following) else { continue };
        *visibility = if part.model == 0x37 { Visibility::Hidden } else { Visibility::Visible };
        if let Some((handle,_)) = handles.0.get(&part.model) { mesh.0 = handle.clone(); }
        transform.translation = Vec3::new(part.position[0] as f32 / 65536.0 * WORLD_SCALE,
            super::world_collision::FixedPoint::height_world(part.position[1]), part.position[2] as f32 / 65536.0 * WORLD_SCALE);
        transform.rotation = Quat::from_rotation_y(-(f32::from(part.heading)) * std::f32::consts::TAU / 65536.0);
    }
}






#[derive(Component)]
struct ScriptedBusVisual {origin:usize}
fn sync_scripted_bus(
    sequence:Option<Res<crate::scripted_object_runtime::SequenceObjects>>,
    handles:Option<Res<crate::stage_visual::item_visual::ItemMeshHandles>>,
    mut visuals:Query<(&ScriptedBusVisual,&mut Mesh3d,&mut MeshMaterial3d<StandardMaterial>)>,
) {
    let (Some(sequence),Some(handles))=(sequence,handles) else {return;};
    for (visual,mut mesh,mut material) in &mut visuals {
        if let Some(object)=sequence.placement(visual.origin) {
            if let Some((handle,surface))=handles.0.get(&object.model_id) {
                mesh.0=handle.clone();material.0=surface.clone();
            }
        }
    }
}












#[path="scene_row_visual.rs"]
pub(crate) mod scene_row_visual;







impl StageSceneAssets{
    pub(crate) fn validate_render_data(&self)->Result<(),String>{
        for row in &self.instances{
            let geometry=self.models.geometry(row.model_id).ok_or_else(||format!("stage scene model {:x} absent",row.model_id))?;
            stage_scene_mesh::model_mesh(geometry,&self.textures.pdt_descriptors,256)?;
        }
        if self.stage41_surface_binding.is_some(){
            let descriptors=self.textures.source_descriptors.as_ref().ok_or("train source descriptors absent")?;
            let train=self.models.geometry(302).ok_or("train302 absent")?;
            stage_scene_mesh::model_mesh_with_uv_bindings(train,descriptors,256,&self.textures.uv_mapping)?;
            for id in[303,304]{stage_scene_mesh::model_mesh(self.models.geometry(id).ok_or("train part absent")?,&self.textures.pdt_descriptors,256)?;}
        }
        if self.instances.iter().any(|r|r.model_id==0x155){for id in[0x155,0x234,0x342]{
            if id==0x342&&self.stage.campaign_index()==Some(18){continue}
            stage_scene_mesh::model_mesh(self.models.geometry(id).ok_or("helicopter part absent")?,&self.textures.pdt_descriptors,256)?;
        }}
        for model in self.instances.iter().filter_map(|row| rotating_scene_attachment(row.model_id)) {
            let geometry = self.models.geometry(model).ok_or("rotating scene attachment absent")?;
            stage_scene_mesh::model_mesh(geometry, &self.textures.pdt_descriptors, 256)?;
        }
        if self.stage.as_str()=="21"{for id in[0xa3,0xae]{stage_scene_mesh::model_mesh(self.models.geometry(id).ok_or("stage21 break mesh absent")?,&self.textures.pdt_descriptors,256)?;}}
        if self.stage.as_str()=="72"{stage_scene_mesh::model_mesh(self.models.geometry(0x1b8).ok_or("stage72 lift band absent")?,&self.textures.pdt_descriptors,256)?;}
        if self.textures.modern_atlas.is_none(){stage_scene_mesh::source_page_atlas(&self.textures.pages)?;}
        Ok(())
    }
    pub(crate) fn render_topology(&self)->[u8;32]{
        let mut hash=blake3::Hasher::new();hash.update(self.stage.as_str().as_bytes());
        for row in &self.instances{for v in[row.source_scene_slot,row.placement_index,row.source_mpd_offset,row.linked_owner]{hash.update(&v.unwrap_or(usize::MAX).to_le_bytes());}for v in[row.model_id,row.x_fixed,row.y_fixed,row.z_fixed]{hash.update(&v.to_le_bytes());}hash.update(&row.heading_u16.to_le_bytes());}
        *hash.finalize().as_bytes()
    }
}
pub(crate) fn init_render_cache(world:&mut World){world.init_resource::<Stage21MeshHandles>();}
pub(crate) fn release_render_cache(world:&mut World){
    helcop_overlay::release(world);
    world.remove_resource::<Stage21MeshHandles>();world.remove_resource::<Stage41SurfaceMesh>();
    world.remove_resource::<ProximityDoorMeshes>();world.remove_resource::<AircraftSurfaceMeshes>();
}
pub(crate) fn validate_render_world(world:&World)->Result<(),String>{
    let scene=world.get_resource::<StageSceneAssets>().ok_or("stage scene CPU assets absent")?;
    let collision=world.get_resource::<crate::world_collision::WorldCollision>().ok_or("stage scene collision absent")?;
    if !world.contains_resource::<crate::content::StageBlueprint>(){return Err("stage scene blueprint absent".into())}
    scene.validate_runtime_bindings(collision,world.get_resource::<crate::stage41_host::Stage41Host>())?;
    Ok(())
}



impl StageSceneAssets{
    pub(crate) fn validate_runtime_bindings(&self,collision:&crate::world_collision::WorldCollision,subway:Option<&crate::stage41_host::Stage41Host>)->Result<(),String>{
    if matches!(self.stage.as_str(),"41"|"42"){
        let host=subway.ok_or("train scene runtime absent")?;
        for row in self.instances.iter().filter(|row|row.model_id==302){
            let origin=row.source_mpd_offset.ok_or("train source origin absent")?;
            if !host.train_origins.contains(&origin)||!self.stage41_train_draws.contains_key(&origin){return Err("train render origin differs from canonical runtime".into())}
        }
    }
    //These table readers are read-only and run before any previous views release.
    for row in &self.instances{
        if row.model_id==0x190{source_fan_matrix(collision.executable(),[row.x_fixed,row.y_fixed,row.z_fixed],0)?;}
    }
        for row in self.instances.iter().filter(|row|row.model_id==0x155){
            let object=fighting_force_pc_core::pc_scene_static_initializer::SourceSceneObject{
                model_id:row.model_id,
                position:fighting_force_pc_core::pc_scene_static_initializer::SourcePosition{x:row.x_fixed,y:row.y_fixed,z:row.z_fixed},
                orientation:fighting_force_pc_core::pc_scene_static_initializer::ObjectOrientation{yaw:row.heading_u16,..Default::default()},..Default::default()};
            source_helicopter_draws(collision.executable(),&object,0,self.stage.campaign_index().ok_or("stage scene index absent")? as i32)?;
        }
        Ok(())
    }
}



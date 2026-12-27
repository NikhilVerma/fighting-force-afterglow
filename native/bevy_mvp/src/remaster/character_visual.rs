//! Native Bevy meshes from the PC ACH, ADT, and PDT character resources.
#[path="action_metadata.rs"] pub(crate) mod action_metadata;
use action_metadata::ActionMetadata;
#[path = "actor_draw_rgb.rs"]
mod actor_draw_rgb;
pub(crate) use actor_draw_rgb::{ActorRgbPlugin, SurfacePrepassPlugin};
use super::{
    camera_heading::CameraPose,
    content::{CharacterId, MotionProfile},
    enemy_life::EnemyDeath,
    enemy_reaction::EnemyReaction,
    game::world_items::{PlayerEquipment, WorldItems},
    game::{ActorSlot, BikeActor, Body, EnemyBrain, EnemyStartupAction, Fighter, MountedRider, Player, PlayerStride, StageRun, VehicleBrain},
    game::player_grapple::{GrapplePhase, PlayerGrapple},
    stage13_drop::Stage13Drop,
};
use crate::stage_catalog::StageId;
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat},
};
use fighting_force_pc_core::{
    pc_asset_repository::AssetRepository,
    pc_animation_bank_registry::ColdAnimationBindings,
    pc_campaign_texture_pages::CampaignTexturePages,
    pc_campaign_character_registry::LoadedAnimationBank,
    pc_player_character::PcPlayerCharacter,
    pc_actor_animation, pc_actor_held_adjustment, pc_actor_held_model::held_model_matrix,
    pc_assets, pc_attack_point, pc_campaign_character_registry::StageCharacterConfig, pc_character_skinning, pc_character_texture_pages::{self, TexturePages}, pc_pose_joints,
    pc_scene_matrix::SceneMatrix,
    pc_special_joint_point::{SpecialJointPointInput, actor_local_world_point, special_joint_world_point},
    pc_stage15_source_pages, pc_stage21_source_pages,
};
use std::{collections::HashMap, path::Path};

use super::character_pose::{self, SimulationPose};
use super::game::scripted_movement_owner::ScriptedActorPlayback;

#[path = "actor_effect_visual.rs"]
mod actor_effect_visual;

#[path = "character_smoothing.rs"]
pub(crate) mod character_smoothing;
#[path = "fighter_rig.rs"]
pub(crate) mod fighter_rig;
use character_smoothing::{AnimationSmoothing, PoseBlend, smooth_characters};

const WORLD_SCALE: f32 = 1.0 / 256.0;

/// PC texture groups carry their own record count. Keep this at the asset
/// boundary so later-stage outfits do not need guessed per-stage counts.
fn player_asset_characters()->[(CharacterId,fighting_force_pc_core::pc_player_character::PcPlayerCharacter);3]{
    use fighting_force_pc_core::pc_player_character::PcPlayerCharacter;
    [(CharacterId::Mace,PcPlayerCharacter::Mace),(CharacterId::Smasher,PcPlayerCharacter::Smasher),(CharacterId::Alana,PcPlayerCharacter::Alana)]
}

/// 440D40 loads selected ADTs in source player-slot order after the NPC
/// banks. The loader takes an ordered selection, independent of live actors.
fn prepare_selected_player_banks(
    repository: &AssetRepository,
    exe: &[u8],
    selected: &[PcPlayerCharacter],
) -> Result<(Vec<LoadedAnimationBank>, ColdAnimationBindings), String> {
    if !(1..=2).contains(&selected.len()) {
        return Err("expected one or two source player selections".into());
    }
    if selected.len() == 2 && selected[0] == selected[1] {
        return Err("source character selection requires distinct fighters".into());
    }
    for &player in selected {
        crate::player_configuration::PlayerConfiguration::from_selection(player)?;
    }
    let mut banks = Vec::with_capacity(selected.len());
    for &player in selected {
        let names = player.resources();
        let record = repository.read_record(names.wad_name, names.adt_name)?;
        banks.push(LoadedAnimationBank {
            selector: player.index() as u32,
            adt_record: names.adt_name,
            region: record.region,
            declared_len: record.declared_len,
            origin: record.origin,
        });
    }
    let bindings = ColdAnimationBindings::resolve(exe, &banks)?;
    Ok((banks, bindings))
}

///Build this selected player's group in the actual stage preload context.
///Leading8x8 descriptors may alias the preceding group's last placed tile.
fn selected_player_atlas(repository:&AssetRepository,stage:&StageId,player:fighting_force_pc_core::pc_player_character::PcPlayerCharacter)
    ->Result<pc_assets::CharacterTextureAtlas,String>{
    use fighting_force_pc_core::pc_campaign_texture_pages::{CampaignTexturePages,TextureGroupBase};
    let baseline=CampaignTexturePages::load(repository,stage.as_str())?;
    let mut selected=CampaignTexturePages{stage:baseline.stage,groups:Vec::new(),pages:TexturePages::default()};
    let names=player.resources();let index=stage.campaign_index().ok_or("selected player stage index absent")?as i32;
    for entry in baseline.groups{
        let(group,name)=if entry.group==36{(names.texture_group,names.pdt_name)}else{(entry.group,entry.pdt_record)};
        let record=repository.read_record(&stage.stage_wad(),name)?;
        let base=selected.pages.append_normal_group_for_stage(&record.region[..record.declared_len],&[0;128],false,group,index)?;
        selected.groups.push(TextureGroupBase{group,pdt_record:name,descriptor_base:base});
        if group==names.texture_group{
            let records=(selected.pages.descriptors.len()-base)/2;
            return selected.character_atlas(group,records)
        }
    }
    Err("source stage preload lacks selected player group boundary".into())
}

fn source_character_atlas(bytes: &[u8]) -> Result<pc_assets::CharacterTextureAtlas, String> {
    let mut pages = TexturePages::default();
    pages.append_normal_group(bytes, false)?;
    if pages.descriptors.len() % 2 != 0 {
        return Err("PC character texture descriptor pair is incomplete".into());
    }
    pc_assets::character_page_atlas(bytes, pages.descriptors.len() / 2)
}

fn character_texture_span(
    repository: &AssetRepository,
    archive: &str,
    bodies: &[&str],
) -> Result<usize, String> {
    bodies.iter().try_fold(0usize, |span, name| {
        let record = repository.read_record(archive, name)?;
        let faces = pc_assets::pc_character_materials::faces(&record.region[..record.declared_len])?;
        Ok(span.max(faces.iter().map(|face| usize::from(face.texture_ordinal) + 1)
            .max().unwrap_or(0)))
    })
}

struct CharacterSource {
    ach: Vec<u8>,
    model: pc_assets::CharacterModel,
    rig: fighter_rig::Rig,
    floor_y: f32,
    origin_y_fixed: i32,
}

// These are the action-dependent predicates read by 00409210 and its
// 00438950 neighbor separation pass. An accepted representative is only
// for these predicates; it is never used to select an animation.
fn vehicle_contact_action_gates(slot: u16) -> (bool, bool, bool) {
    let separation_excluded = matches!(slot,
        0xb1..=0xbd | 10..=23 | 0xfd | 0xfc | 0x9b | 0x9c | 0x8c |
        0x8d | 0x8e | 0x94 | 0x91 | 0x92 | 0x8b | 0xab | 0x4a |
        0xa6 | 0x4d | 0xa9 | 0xae | 0xa8 | 0xac | 0xa7 | 0xad |
        0xaa | 0x41 | 4 | 3 | 0xcd | 0xcb | 0x119 | 0x10d);
    (slot == 0x93, separation_excluded, matches!(slot, 0x85..=0x88))
}

/// One sampled source matrix and camera, reusable for the four charge trail
/// points without rebuilding the actor pose for each endpoint.
pub(crate) struct ChargePointTransform<'a> {
    executable: &'a [u8],
    matrix_with_leading_word: [u8; 52],
    camera: CameraPose,
}
impl ChargePointTransform<'_> {
    pub(crate) fn point(&self, local: [i32; 3]) -> Result<[i32; 3], String> {
        actor_local_world_point(self.executable, &self.matrix_with_leading_word,
            local, self.camera.yaw, self.camera.pitch, self.camera.offset)
    }
}

/// Cached source Jet jetpack matrix(+64), kept apart from a later heading
/// or animation selected by its controller. Spans share this one sampled pose.
pub(crate) struct JetThrusterTransform<'a>{
    point:ChargePointTransform<'a>,local_origin:[i32;3],
}
impl JetThrusterTransform<'_>{
    pub(crate) fn points(&self,span:i32,thruster_length:i32)
        ->Result<[fighting_force_pc_core::pc_jet_flight::JetTrail;2],String>{
        let delta=if span==0{[-0x80000,thruster_length,-0xc0000]}else{
            [span.wrapping_mul(-8),span.wrapping_mul(0x59),span.wrapping_mul(-12)]};
        let base=self.local_origin;let end=std::array::from_fn(|i|base[i].wrapping_add(delta[i]));
        let first=self.point.point(base)?;let first_end=self.point.point(end)?;
        let second=self.point.point([base[0].wrapping_neg(),base[1],base[2]])?;
        let second_end=self.point.point([end[0].wrapping_neg(),end[1],end[2]])?;
        Ok([fighting_force_pc_core::pc_jet_flight::JetTrail{position:first,delta:std::array::from_fn(|i|first_end[i].wrapping_sub(first[i]))},
            fighting_force_pc_core::pc_jet_flight::JetTrail{position:second,delta:std::array::from_fn(|i|second_end[i].wrapping_sub(second[i]))}])
    }
}

use super::modern_texture_atlas::{Bindings, preserve_source_color_key, texture_pack::Patch};

/// Banks are shared between actors. Patch each unique GPU image exactly once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Outfit {
    Hawk, Enemy, Thug, Orange, Security, Zeng, Biker, Bike, Group(u8), Paired,
}

#[derive(Resource)]
pub struct CharacterAssets {
    wardrobe: HashMap<Outfit, Vec<Patch>>,
    exe: Vec<u8>,
    actor_effects: actor_effect_visual::ActorEffectAssets,
    sources: HashMap<CharacterId, CharacterSource>,
    resolved_clips: HashMap<CharacterId, std::collections::BTreeMap<u16, std::sync::Arc<pc_assets::AnimationClip>>>,
    hawk_clips: Vec<pc_assets::AnimationClip>,
    hawk_action_indices: HashMap<u16, usize>,
    action_flags: ActionMetadata,
    hawk_atlas: Option<pc_assets::CharacterTextureAtlas>,
    shared_atlas: Option<SharedCharacterAtlas>,
    enemy_atlas: Option<pc_assets::CharacterTextureAtlas>,
    source_groups: HashMap<CharacterId,u8>,
    source_atlases: HashMap<u8,pc_assets::CharacterTextureAtlas>,
    thug_atlas: Option<pc_assets::CharacterTextureAtlas>,
    orange_atlas: Option<pc_assets::CharacterTextureAtlas>,
    security_atlas: Option<pc_assets::CharacterTextureAtlas>,
    zeng_atlas: Option<pc_assets::CharacterTextureAtlas>,
    biker_atlas: Option<pc_assets::CharacterTextureAtlas>,
    bike_atlas: Option<pc_assets::CharacterTextureAtlas>,
    modern_atlases: bool,
}

struct SharedCharacterAtlas {
    atlas: pc_assets::CharacterTextureAtlas,
    ordinal_bases: HashMap<CharacterId, usize>,
}

impl SharedCharacterAtlas {
    /// Repack only the spans addressed by actor faces. The PC page allocation
    /// also contains scenery and effects. Preserve its *pixels*, including PDT
    /// aliases across group boundaries, and move descriptor pairs together.
    fn retain_actor_spans(&mut self, sources: &HashMap<CharacterId, CharacterSource>) -> Result<(), String> {
        let mut spans = std::collections::BTreeMap::new();
        for (&id, &base) in &self.ordinal_bases {
            let source = sources.get(&id).ok_or_else(|| format!("missing {id:?} body"))?;
            let span = source.model.surfaces.iter().map(|face| face.texture + 1).max().unwrap_or(0);
            let length = spans.entry(base).or_insert(0);
            *length = span.max(*length);
        }
        let mut compact = Vec::new();
        let mut offsets = HashMap::new();
        for (base, span) in spans {
            let pairs = self.atlas.descriptors.get(base * 2..(base + span) * 2)
                .ok_or("actor descriptor span exceeds the shared allocation")?;
            offsets.insert(base, compact.len() / 2);
            compact.extend_from_slice(pairs);
        }
        for base in self.ordinal_bases.values_mut() {
            *base = offsets[&*base];
        }
        self.atlas.descriptors = compact;
        Ok(())
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum PairedCharacterContentError {
    UnsupportedStage,
    Source(String),
}

///Borrow of a specific actor's existing action bank, not new content state.
pub(crate) struct PlayerIdleBindings<'a>{assets:&'a CharacterAssets,character:CharacterId}
impl crate::game::world_items::PlayerIdleBank for PlayerIdleBindings<'_>{
    fn idle_action_name(&self,slot:u16)->Option<&str>{
        self.assets.bound_action_clip(self.character,slot).map(|clip|clip.name.as_str())
    }
}
impl CharacterAssets {
    pub(crate) fn player_idle_bindings(&self,character:CharacterId)->PlayerIdleBindings<'_>{
        PlayerIdleBindings{assets:self,character}
    }

    pub(crate) fn executable(&self) -> &[u8] { &self.exe }

    pub(crate) fn with_modern_atlases(mut self) -> Result<Self, String> {
        fn repack(atlas: &mut pc_assets::CharacterTextureAtlas) -> Result<Vec<Patch>, String> {
            let source = atlas.descriptors.iter().map(|descriptor|
                pc_character_texture_pages::Descriptor {
                    bounds: descriptor.bounds,
                    size: descriptor.size,
                    flags: descriptor.flags,
                    page: descriptor.page,
                }
            ).collect::<Vec<_>>();
            // 004292b0 detects zero in torn cloth and hair. Key it before
            // copying the source tiles into the switchable HD wardrobe.
            preserve_source_color_key(&mut atlas.sheet.pixels);
            let (sheet, descriptors, patches) = super::modern_texture_atlas::painted(&atlas.sheet, &source)?;
            atlas.sheet = sheet;
            atlas.descriptors = descriptors.into_iter().map(|descriptor|
                pc_assets::pc_character_texture_pages::Descriptor {
                    bounds: descriptor.bounds,
                    size: descriptor.size,
                    flags: descriptor.flags,
                    page: descriptor.page,
                }
            ).collect();
            Ok(patches)
        }
        if let Some(shared) = &mut self.shared_atlas {
            shared.retain_actor_spans(&self.sources)?;
            self.wardrobe.insert(Outfit::Paired, repack(&mut shared.atlas)?);
            self.modern_atlases = true;
            return Ok(self);
        }
        for (bank, atlas) in [
            (Outfit::Hawk, &mut self.hawk_atlas),
            (Outfit::Enemy, &mut self.enemy_atlas),
            (Outfit::Thug, &mut self.thug_atlas),
            (Outfit::Orange, &mut self.orange_atlas),
            (Outfit::Security, &mut self.security_atlas),
            (Outfit::Zeng, &mut self.zeng_atlas),
            (Outfit::Biker, &mut self.biker_atlas),
            (Outfit::Bike, &mut self.bike_atlas),
        ] {
            if let Some(atlas) = atlas {
                self.wardrobe.insert(bank, repack(atlas)?);
            }
        }
        for (&group, atlas) in &mut self.source_atlases {
            self.wardrobe.insert(Outfit::Group(group), repack(atlas)?);
        }
        self.modern_atlases = true;
        Ok(self)
    }

    /// The fixed target already published by the body renderer. A canonical
    /// body uploads its retained skeleton, independently of clip metadata.
    pub(crate) fn actor_render_pose<'a>(
        &'a self, id: CharacterId, visual: &CharacterVisual, canonical: Option<&'a RenderedSkeleton>,
    ) -> Result<ActorRenderPose<'a>, String> {
        if let Some(skeleton) = canonical {
            return Ok(ActorRenderPose {
                angles: &skeleton.angles,
                vertical_root: skeleton.vertical_root,
                local_forward_offset: skeleton.local_forward_offset,
            });
        }
        let frame = self.clip(id, &visual.clip)?.frames.get(visual.frame)
            .ok_or("actor render frame outside ADT")?;
        Ok(ActorRenderPose {
            angles: &frame.angles,
            vertical_root: visual.vertical_root.unwrap_or(frame.root[0]),
            local_forward_offset: visual.local_forward_offset.unwrap_or(0),
        })
    }

    /// Actor-local held MOD transform from the same source target as the body.
    /// 00443A20 loads the 00427180 hand then applies the source adjustment row.
    pub(crate) fn held_model_transform(
        &self, id: CharacterId, pose: ActorRenderPose<'_>, model_id: i32, left_hand: bool,
    ) -> Result<Transform, String> {
        let source = self.sources.get(&id).ok_or("missing held model actor body")?;
        let adjustment = pc_actor_held_adjustment::for_model(model_id)
            .ok_or_else(|| format!("model {model_id:#x} outside source hand adjustment table"))?;
        let mut actor_matrix = SceneMatrix::identity();
        actor_matrix.translate([0, pose.vertical_root, pose.local_forward_offset]);
        let joints = pc_pose_joints::pose_from_render_matrix(
            &self.exe, &source.ach, 0, pose.angles, actor_matrix.0,
        )?;
        let matrix = held_model_matrix(&self.exe, &joints, left_hand, adjustment)?.0;
        // Stage MOD local vertices are (x,y,-z). Character vertices are
        // (x,floor_y-y-root,z). Convert the PC hand matrix between those
        // already established Bevy local spaces, before actor heading.
        let columns = [
            Vec4::new(matrix[0][0], -matrix[1][0], matrix[2][0], 0.0),
            Vec4::new(matrix[0][1], -matrix[1][1], matrix[2][1], 0.0),
            Vec4::new(-matrix[0][2], matrix[1][2], -matrix[2][2], 0.0),
            Vec4::new(matrix[0][3] * WORLD_SCALE,
                (source.floor_y - matrix[1][3]) * WORLD_SCALE,
                matrix[2][3] * WORLD_SCALE, 1.0),
        ];
        let (scale, rotation, translation) = Mat4::from_cols_array_2d(&[
            columns[0].to_array(), columns[1].to_array(), columns[2].to_array(), columns[3].to_array(),
        ]).to_scale_rotation_translation();
        Ok(Transform { translation, rotation, scale })
    }

    /// The 443A20 attachment matrix in the active source camera view.
    /// Draw-only consumers project local zero without touching the item row.
    pub(crate) fn source_held_attachment_matrix(
        &self, id: CharacterId, pose: ActorRenderPose<'_>, model: i32, left_hand: bool,
        origin: [i32; 3], heading: u16, camera: CameraPose,
    ) -> Result<SceneMatrix, String> {
        let adjustment = pc_actor_held_adjustment::for_model(model)
            .ok_or_else(|| format!("model {model:#x} outside source hand adjustment table"))?;
        let joints = self.scripted_skeleton_pose_with_offset(
            id, pose.angles, [pose.vertical_root, 0, 0], pose.local_forward_offset,
            origin, heading, camera,
        )?;
        held_model_matrix(&self.exe, &joints, left_hand, adjustment)
    }

    /// Actor-selector predicates need the decoded vertical root and the
    /// original action gates, not a zero-height stand-in. Clip names can bind
    /// more than one PC slot; accept them only when both contact gates agree.
    pub(crate) fn projectile_contact_pose(&self, id: CharacterId, visual: &SimulationPose) -> Result<(i32, i32), String> {
        if !self.sources.contains_key(&id) { return Err(format!("contact pose character {id:?} is not loaded")); }
        let clip = self.clip(id, &visual.clip)?;
        let root = visual.vertical_root.unwrap_or(
            clip.frames.get(visual.frame).ok_or("contact pose frame outside source clip")?.root[0],
        );
        let bindings = pc_actor_animation::bind_pc_slots(&self.exe, &[pc_assets::AnimationClip {
            name: visual.clip.to_owned(), selection_preload: [0; 2], frames: Vec::new(),
        }])?;
        let first = bindings.first().ok_or("contact pose has no PC action binding")?.slot as i32;
        let gates = |slot| (fighting_force_pc_core::pc_item_projectile_selectors::excluded_animation(slot), matches!(slot, 0xcd | 0xcb));
        if bindings.iter().any(|b| gates(i32::from(b.slot)) != gates(first)) {
            return Err(format!("ambiguous projectile contact gates for {}", visual.clip));
        }
        Ok((first, root))
    }

    pub(crate) fn contact_clip_slot(&self, id: CharacterId, name: &str) -> Result<i32, String> {
        if !self.sources.contains_key(&id) {
            return Err(format!("contact character {id:?} is not loaded"));
        }
        let clip = self.clip(id, name)?;
        let bindings = pc_actor_animation::bind_pc_slots(&self.exe, std::slice::from_ref(clip))?;
        let first = bindings.first().ok_or_else(|| format!("{id:?} {name} has no PC action slot"))?;
        if bindings.iter().any(|binding| vehicle_contact_action_gates(binding.slot) != vehicle_contact_action_gates(first.slot)) {
            return Err(format!("{id:?} {name} has ambiguous PC action slots {:?}", bindings.iter().map(|b| b.slot).collect::<Vec<_>>()));
        }
        Ok(i32::from(first.slot))
    }

    /// Resolve only aliases that agree on the consumer's melee-choice gate.
    pub(crate) fn melee_target_action_slot(&self, name: &str) -> Result<i32,String> {
        let clip=self.clip(CharacterId::Hawk,name)?;
        let bindings=pc_actor_animation::bind_pc_slots(&self.exe,std::slice::from_ref(clip))?;
        let first=bindings.first().ok_or_else(||format!("Hawk {name} has no PC action slot"))?;
        let gate=fighting_force_pc_core::pc_melee_sequence::target_action_allows_melee;
        if bindings.iter().any(|binding|gate(i32::from(binding.slot))!=gate(i32::from(first.slot))) {
            return Err(format!("Hawk {name} aliases disagree on melee-choice eligibility"));
        }
        Ok(i32::from(first.slot))
    }

    /// 0042b4d0 reads the selected action slot, whose hit gate can differ
    /// between aliases of the same ADT clip. Never infer a side of that gate
    /// from the clip name when its executable bindings disagree.
    pub(crate) fn held_victim_action_slot(&self, name: &str) -> Result<i32, String> {
        self.held_victim_action_slot_for(CharacterId::Hawk,name)
    }
    pub(crate) fn held_victim_action_slot_for(&self,id:CharacterId,name:&str)->Result<i32,String>{
        let clip = self.clip(id, name)?;
        let bindings = pc_actor_animation::bind_pc_slots(&self.exe, std::slice::from_ref(clip))?;
        let first = bindings.first()
            .ok_or_else(|| format!("{id:?} {name} has no PC action slot"))?;
        if bindings.iter().any(|binding|
            super::enemy_held_combat::unavailable_action(i32::from(binding.slot))
                != super::enemy_held_combat::unavailable_action(i32::from(first.slot))) {
            return Err(format!("{id:?} {name} has ambiguous held-hit action slots {:?}",
                bindings.iter().map(|binding| binding.slot).collect::<Vec<_>>()));
        }
        Ok(i32::from(first.slot))
    }

    pub fn source_count(&self) -> usize {
        self.sources.len()
    }

    pub fn verify_roster_meshes(&self) -> Result<(), String> {
        for id in self.sources.keys() {
            self.mesh(*id, Self::idle_clip(*id), 0)?;
        }
        Ok(())
    }

    pub fn verify_motion_bindings(&self, motion: &MotionProfile) -> Result<(), String> {
        for (character, slots) in &self.resolved_clips {
            let profile = motion.for_enemy(*character);
            for slot in 0..0x121 {
                if profile.has_enemy_slot(slot) != slots.contains_key(&slot) {
                    return Err(format!("{character:?} motion/pose binding differs at slot {slot:#x}"));
                }
            }
        }
        Ok(())
    }

    ///427BC0 tests visibility after world translation, before heading/root.
    pub(crate) fn source_geometry_visible(&self,id:CharacterId,origin:[i32;3],camera:CameraPose)->Result<bool,String>{
        let source=self.sources.get(&id).ok_or("source geometry body missing")?;
        let matrix=pc_pose_joints::view_matrix_stages_game(&self.exe,[camera.yaw,camera.pitch],origin,camera.offset,source.origin_y_fixed,0,0,0)?[1];
        fighting_force_pc_core::pc_scene_visibility::visible(&self.exe,matrix,0)
    }
    pub(crate) fn simulation_cached_pose(&self,id:CharacterId,pose:&SimulationPose,origin:[i32;3],heading:u16,camera:CameraPose)->Result<[u8;pc_pose_joints::POSE_BYTES],String>{
        self.source_pose_at(id,&pose.clip,pose.frame,origin,heading,camera,pose.vertical_root,pose.local_forward_offset)
    }
    pub(crate) fn scripted_skeleton_pose(&self,id:CharacterId,angles:&[[i16;3]],root:[i32;3],
        actor_position:[i32;3],heading:u16,camera:CameraPose)->Result<[u8;pc_pose_joints::POSE_BYTES],String>{
        self.scripted_skeleton_pose_with_offset(id,angles,root,0,actor_position,heading,camera)
    }
    pub(crate) fn scripted_skeleton_pose_with_offset(&self,id:CharacterId,angles:&[[i16;3]],root:[i32;3],local_forward_offset:i32,
        actor_position:[i32;3],heading:u16,camera:CameraPose)->Result<[u8;pc_pose_joints::POSE_BYTES],String>{
        let source=self.sources.get(&id).ok_or("scripted skeleton body missing")?;
        pc_pose_joints::pose_in_game_view_with_actor_pre_yaw(&self.exe,&source.ach,0,angles,[camera.yaw,camera.pitch],
            actor_position,camera.offset,source.origin_y_fixed,heading as i16,if id==CharacterId::Bike{Some(0x8000)}else{None},root[0],local_forward_offset)
    }
    pub(crate) fn bike_cached_rider_point(&self,angles:&[[i16;3]],root:[i32;3],
        position:[i32;3],heading:u16,camera:CameraPose)->Result<[i32;3],String>{
        self.bike_cached_rider_point_with_offset(angles,root,0,position,heading,camera)
    }
    pub(crate) fn bike_cached_rider_point_with_offset(&self,angles:&[[i16;3]],root:[i32;3],offset:i32,
        position:[i32;3],heading:u16,camera:CameraPose)->Result<[i32;3],String>{
        let pose=self.scripted_skeleton_pose_with_offset(CharacterId::Bike,angles,root,offset,position,heading,camera)?;
        let joint_position=[0x10c,0x110,0x114].map(|at|i32::from_le_bytes(pose[at..at+4].try_into().unwrap()));
        pc_attack_point::point_game(&self.exe,pc_attack_point::AttackPointInput{
            joint:1,joint_position,camera_yaw:camera.yaw,camera_pitch:camera.pitch,stage_offset:camera.offset})
    }
    pub(crate) fn bike_cached_front_point(&self,angles:&[[i16;3]],root:[i32;3],
        position:[i32;3],heading:u16,camera:CameraPose)->Result<[i32;3],String>{
        self.bike_cached_front_point_with_offset(angles,root,0,position,heading,camera)
    }
    pub(crate) fn bike_cached_front_point_with_offset(&self,angles:&[[i16;3]],root:[i32;3],offset:i32,
        position:[i32;3],heading:u16,camera:CameraPose)->Result<[i32;3],String>{
        let pose=self.scripted_skeleton_pose_with_offset(CharacterId::Bike,angles,root,offset,position,heading,camera)?;
        actor_local_world_point(&self.exe,&pose,[0,0x10_0000,0x100_0000],camera.yaw,camera.pitch,camera.offset)
    }

    pub fn bike_clip_len(&self, action: super::bike_motion::BikeAction) -> usize {
        let name = match action {
            super::bike_motion::BikeAction::Riding => "BSTBY",
            super::bike_motion::BikeAction::Turning => "B180",
        };
        self.clip(CharacterId::Bike, name).expect("source BIKE.ADT action").frames.len()
    }

    pub fn bike_rider_joint(
        &self, action: super::bike_motion::BikeAction, frame: usize,
        position: Vec2, heading: u16, camera: CameraPose,
    ) -> Result<Vec2, String> {
        let name = match action {
            super::bike_motion::BikeAction::Riding => "BSTBY",
            super::bike_motion::BikeAction::Turning => "B180",
        };
        let frame = frame % self.bike_clip_len(action);
        let point = self.joint_point(CharacterId::Bike, name, frame, 1, position, heading, camera)?;
        Ok(Vec2::new(
            point[0] as f32 / (65536.0 * 256.0),
            point[2] as f32 / (65536.0 * 256.0),
        ))
    }

    /// 00435cc0 transforms BIKE's local front point before 00435b30 scans
    /// actors. This shares the exact pose and camera path with joint points.
    pub fn bike_front_contact_point(
        &self, action: super::bike_motion::BikeAction, frame: usize,
        position: Vec2, heading: u16, camera: CameraPose,
    ) -> Result<[i32; 3], String> {
        let name = match action {
            super::bike_motion::BikeAction::Riding => "BSTBY",
            super::bike_motion::BikeAction::Turning => "B180",
        };
        let source = self.sources.get(&CharacterId::Bike).ok_or("missing source bike body")?;
        let clip = self.clip(CharacterId::Bike, name)?;
        let frame = &clip.frames[frame % clip.frames.len()];
        let fixed = |value: f32| (value * 256.0 * 65536.0) as i32;
        // 00427bc0 applies an additional half turn to actor type 0x33
        // before building the bike pose used by 00435cc0.
        let pose = pc_pose_joints::pose_in_game_view(
            &self.exe, &source.ach, 0, &frame.angles,
            [camera.yaw, camera.pitch], [fixed(position.x), 0, fixed(position.y)],
            camera.offset, source.origin_y_fixed, (heading ^ 0x400) as i16, frame.root[0], 0,
        )?;
        actor_local_world_point(
            &self.exe, &pose, [0, 0x10_0000, 0x100_0000],
            camera.yaw, camera.pitch, camera.offset,
        )
    }

    pub fn from_pc(repository: &AssetRepository, root: &Path) -> Result<Self, String> {
        Self::from_stage(repository, root, &StageId::parse("11")?)
    }

    pub fn from_stage(repository:&AssetRepository,root:&Path,stage:&StageId)->Result<Self,String>{
        Self::from_stage_for_player(repository,root,stage,fighting_force_pc_core::pc_player_character::PcPlayerCharacter::Hawk)
    }
    pub fn from_stage_for_player(
        repository: &AssetRepository,
        root: &Path,
        stage: &StageId,
        selected_player:fighting_force_pc_core::pc_player_character::PcPlayerCharacter,
    ) -> Result<Self, String> {
        Self::from_stage_for_player_with_metadata(repository, root, stage, selected_player, ActionMetadata::default())
    }

    pub(crate) fn from_stage_with_metadata(repository: &AssetRepository, root: &Path, stage: &StageId,
        metadata: ActionMetadata) -> Result<Self, String> {
        Self::from_stage_for_player_with_metadata(repository, root, stage,
            fighting_force_pc_core::pc_player_character::PcPlayerCharacter::Hawk, metadata)
    }

    pub(crate) fn from_stage_for_player_with_metadata(repository: &AssetRepository, root: &Path,
        stage: &StageId, selected_player: fighting_force_pc_core::pc_player_character::PcPlayerCharacter,
        metadata: ActionMetadata) -> Result<Self, String> {
        Self::prepare_character_assets(repository, root, stage, &[selected_player], None, metadata)
    }

    pub(crate) fn validate_paired_stage(
        stage: &StageId,
    ) -> Result<(), PairedCharacterContentError> {
        if stage.campaign_index().is_none() {
            return Err(PairedCharacterContentError::UnsupportedStage);
        }
        Ok(())
    }

    /// Detached preparation for verified paired content stages. The caller supplies the immutable pack
    /// built from the retained source kinds, separately from ordered ADT selection.
    pub(crate) fn from_paired_stage(
        repository: &AssetRepository,
        root: &Path,
        stage: &StageId,
        selected: [PcPlayerCharacter; 2],
        pages: &CampaignTexturePages,
        modern: bool,
        metadata: ActionMetadata,
    ) -> Result<Self, PairedCharacterContentError> {
        Self::validate_paired_stage(stage)?;
        if pages.stage != stage.as_str() {
            return Err(PairedCharacterContentError::UnsupportedStage);
        }
        Self::prepare_character_assets(repository, root, stage, &selected, Some(pages), metadata)
            .and_then(|art| if modern { art.with_modern_atlases() } else { Ok(art) })
            .map_err(PairedCharacterContentError::Source)
    }

    fn prepare_character_assets(
        repository: &AssetRepository,
        root: &Path,
        stage: &StageId,
        selected: &[PcPlayerCharacter],
        shared_pages: Option<&CampaignTexturePages>,
        metadata: ActionMetadata,
    ) -> Result<Self, String> {
        if selected.contains(&PcPlayerCharacter::Hawk2){return Err("Hawk2 native asset capability is not installed".into())}
        if stage.campaign_index().is_none() {
            return Err(format!(
                "stage {} character roster is unverified",
                stage.as_str()
            ));
        }
        let char_wad = stage.characters_wad();
        let stage_wad = stage.stage_wad();
        let exe = fighting_force_pc_core::pc_assets::installed_image(root)?.into_owned();
        let load_clips = |archive: &str, name: &str, bones| -> Result<_, String> {
            let record = repository.read_record(archive, name)?;
            pc_assets::animation_clips_region(&record.region, record.declared_len, bones)
        };
        let hawk_clips = load_clips("HAWK.WAD", "HAWK.ADT", 20)?;
        let mut hawk_action_indices = HashMap::new();
        for binding in pc_actor_animation::bind_pc_slots(&exe, &hawk_clips)? {
            hawk_action_indices.entry(binding.slot).or_insert(binding.clip_index);
        }
        //The source metadata owner is populated only by actual431AD0
        //matches below, not all executable name definitions.
        let action_flags=metadata;
        let hawk_pdt = if shared_pages.is_none() {
            Some(repository.read_record(&stage_wad, "HAWK.PDT")?)
        } else {
            None
        };
        let solo = shared_pages.is_none();
        let stage15_pages = if solo && stage.as_str() == "15" {
            Some(pc_stage15_source_pages::load_stage15_source_textures(repository)?)
        } else {
            None
        };
        let hawk_atlas = hawk_pdt.as_ref().map(|pdt|
            pc_assets::character_page_atlas(&pdt.region[..pdt.declared_len], 464)
        ).transpose()?;
        let enemy_atlas = if shared_pages.is_some() || matches!(stage.as_str(),"32A" | "32B" | "33" | "33A" | "51" | "61" | "62" | "63" | "64" | "65" | "66" | "67" | "71" | "72" | "73") {None} else {Some(if stage.as_str() == "42" {
            fighting_force_pc_core::pc_campaign_texture_pages::CampaignTexturePages::load(repository, "42")?
                .character_atlas(65, character_texture_span(repository, &char_wad, &["EXC.ACH"])?)?
        } else if stage.as_str() == "22" {
            // DRIVER1 aliases earlier descriptors. The campaign directory now
            // includes the late PC group registration at 0041fcf0.
            CampaignTexturePages::load(repository, "22")?
                .character_atlas(55, character_texture_span(repository, &char_wad, &["DRIVER.ACH"])?)?
        } else if stage.as_str() == "21" {
            // PC 00440260/80 and 00440300 use texture group 0x2b.
            let pdt = repository.read_record(&stage_wad, "THUG1.PDT")?;
            source_character_atlas(&pdt.region[..pdt.declared_len])?
        } else if let Some(pages) = &stage15_pages {
            pc_stage15_source_pages::character_atlas(pages, 44, 224)?
        } else {
            let enemy_pdt = repository.read_record(&stage_wad, "BADDIE1.PDT")?;
            pc_assets::character_page_atlas(&enemy_pdt.region[..enemy_pdt.declared_len], 245)?
        })};
        // PC 004402a0/00440320/00440340 bind Stage 31/41 types 20/24/25
        // to texture group 0x2b, the same THUG1.PDT group as Stage 21.
        let thug_atlas = if solo && matches!(stage.as_str(), "31" | "41") {
            let pdt = repository.read_record(&stage_wad, "THUG1.PDT")?;
            Some(source_character_atlas(&pdt.region[..pdt.declared_len])?)
        } else { None };
        let zeng_atlas = if let Some(pages) = &stage15_pages {
            // ZENG.ACH reaches face texture ordinal 255, past ZENG.PDT's
            // 192 records and into the following PC group 70 descriptors.
            Some(pc_stage15_source_pages::character_atlas(pages, 46, 256)?)
        } else {
            None
        };
        let orange_atlas = if solo && matches!(stage.as_str(), "12" | "31") {
            let pdt = repository.read_record(&stage_wad, "BADDIE5.PDT")?;
            Some(pc_assets::character_page_atlas(
                &pdt.region[..pdt.declared_len],
                104,
            )?)
        } else {
            None
        };
        // PC 00440400 binds actor type 0x1b to SECURITY.ACH, texture group
        // 0x32. Stage 13 supplies that group as SECURIT1.PDT.
        let security_atlas = if solo && matches!(stage.as_str(), "13" | "14" | "21" | "31") {
            let pdt = repository.read_record(&stage_wad, "SECURIT1.PDT")?;
            Some(source_character_atlas(&pdt.region[..pdt.declared_len])?)
        } else {
            None
        };
        let stage21_pages = if solo && stage.as_str() == "21" {
            Some(pc_stage21_source_pages::load_stage21_source_textures(repository)?)
        } else { None };
        let biker_atlas = stage21_pages.as_ref()
            .map(|pages| pc_stage21_source_pages::character_atlas(
                pages, 62, character_texture_span(repository, &char_wad,
                    &["CASBIKER.ACH", "CASBIKE2.ACH", "CASBIKE3.ACH"])?))
            .transpose()?;
        let bike_atlas = stage21_pages.as_ref()
            .map(|pages| pc_stage21_source_pages::character_atlas(
                pages, 70, character_texture_span(repository, &char_wad, &["BIKE.ACH"])?))
            .transpose()?;
        let mut assets = Self {
            actor_effects: actor_effect_visual::ActorEffectAssets::load(repository, stage, &exe, &hawk_clips)?,
            exe,
            sources: HashMap::new(),
            resolved_clips: HashMap::new(),
            hawk_clips,
            hawk_action_indices,
            action_flags,
            hawk_atlas,
            shared_atlas: None,
            enemy_atlas,
            source_groups: HashMap::new(),
            source_atlases: HashMap::new(),
            thug_atlas,
            orange_atlas,
            security_atlas,
            zeng_atlas,
            biker_atlas,
            bike_atlas,
            modern_atlases: false,
            wardrobe: HashMap::new(),
        };
        let mut roster = Vec::new();
        if shared_pages.is_none() || selected.contains(&PcPlayerCharacter::Hawk) {
            roster.push((CharacterId::Hawk, 0, "HAWK.WAD".to_string(), "HAWK.ACH"));
        }
        //4400D0/440120/440170 load distinct player archives and selector1/2/3
        //banks. This adds asset capability, not a Hawk MotionProfile alias.
        for(id,player)in player_asset_characters(){
            if !selected.contains(&player) { continue; }
            let names=player.resources();let kind=player.index()as u16;
            let (archive, ach, group) = (names.wad_name, names.ach_name, names.texture_group);
            if shared_pages.is_none() {
                let span = character_texture_span(repository, archive, &[ach])?;
                assets.source_groups.insert(id, group);
                let atlas = selected_player_atlas(repository, stage, player)?;
                if span > atlas.descriptors.len() / 2 {
                    return Err(format!("{id:?} ACH needs {span} texture records, PDT has {}", atlas.descriptors.len() / 2));
                }
                assets.source_atlases.insert(group, atlas);
            }
            roster.push((id,kind,archive.to_owned(),ach));
        }
        let source_roster = StageCharacterConfig::from_stage(stage.as_str())?;
        if solo && matches!(stage.as_str(),"32A" | "32B" | "33" | "33A" | "51" | "61" | "62" | "63" | "64" | "65" | "66" | "67" | "71" | "72" | "73") {
            let pages=fighting_force_pc_core::pc_campaign_texture_pages::CampaignTexturePages::load(repository,stage.as_str())?;
            let mut spans: HashMap<u8,usize>=HashMap::new();
            for binding in &source_roster.actors {
                let group=u8::try_from(binding.texture_group).map_err(|_|"character group exceeds byte")?;
                let span=character_texture_span(repository,&char_wad,&[binding.ach_record])?;
                spans.entry(group).and_modify(|old|*old=(*old).max(span)).or_insert(span);
                assets.source_groups.insert(CharacterId::from_pc_actor_type(binding.actor_type).ok_or("unknown source character")?,group);
            }
            for (group,span) in spans {assets.source_atlases.insert(group,pages.character_atlas(group,span)?);}
        }
        let banks = source_roster.load_animation_banks(repository)?;
        // Keep player clip tables distinct from the NPC overlay bindings,
        // while applying both sets of writes to the one active metadata table.
        let resolved = ColdAnimationBindings::resolve(&assets.exe, &banks)?;
        assets.action_flags.overlay(resolved.metadata_entries())?;
        let (player_banks, player_bindings) =
            prepare_selected_player_banks(repository, &assets.exe, selected)?;
        assets.action_flags.overlay(player_bindings.metadata_entries())?;

        if let Some(pages) = shared_pages {
            let mut ordinal_bases = HashMap::new();
            let mut bind = |id, group, archive: &str, ach: &str| -> Result<(), String> {
                let base = pages.group(group)
                    .ok_or_else(|| format!("{id:?} requires resident texture group {group}"))?
                    .descriptor_base;
                if base % 2 != 0 {
                    return Err(format!("{id:?} texture group {group} has an unpaired descriptor base"));
                }
                let span = character_texture_span(repository, archive, &[ach])?;
                if span > pages.pages.descriptors.len().saturating_sub(base) / 2 {
                    return Err(format!("{id:?} texture span exceeds the shared allocation"));
                }
                if let Some(previous) = ordinal_bases.insert(id, base / 2) {
                    if previous != base / 2 {
                        return Err(format!("{id:?} has conflicting texture groups"));
                    }
                }
                Ok(())
            };
            for &player in selected {
                let id = CharacterId::from_pc_actor_type(player.index() as u16)
                    .ok_or("unknown selected character")?;
                let names = player.resources();
                bind(id, names.texture_group, names.wad_name, names.ach_name)?;
            }
            for binding in &source_roster.actors {
                let id = CharacterId::from_pc_actor_type(binding.actor_type)
                    .ok_or("unknown source character")?;
                let group = u8::try_from(binding.texture_group)
                    .map_err(|_| "character group exceeds byte")?;
                bind(id, group, &char_wad, binding.ach_record)?;
            }
            assets.shared_atlas = Some(SharedCharacterAtlas {
                atlas: pages.shared_character_atlas()?,
                ordinal_bases,
            });
        }

        let mut seen = std::collections::HashSet::new();
        for binding in source_roster.actors {
            let id = CharacterId::from_pc_actor_type(binding.actor_type)
                .ok_or_else(|| format!("stage {} PC actor type {} needs a native character owner", stage.as_str(), binding.actor_type))?;
            if seen.insert(id) {
                roster.push((id, binding.actor_type, char_wad.clone(), binding.ach_record));
            }
        }
        for (id, actor_type, archive, name) in roster {
            let record = repository.read_record(&archive, name)?;
            let ach = record.region[..record.declared_len].to_vec();
            let model = pc_assets::character(&ach).map_err(|error| format!("{name}: {error}"))?;
            if id != CharacterId::Hawk {
                let clips = if player_banks.iter().any(|bank| bank.selector == u32::from(actor_type)) {
                    player_bindings.decode_actor(actor_type, &ach, &player_banks)?
                } else {
                    resolved.decode_actor(actor_type, &ach, &banks)?
                };
                assets.resolved_clips.insert(id,clips);
            }
            let idle_name = Self::idle_clip(id);
            let idle = assets.clip(id, idle_name)?;
            // Pose word zero is the actor's extra joint turn, not the ADT
            // X root used for movement. The captured PC body draw leaves it 0.
            let posed = pc_character_skinning::skin_vertices(
                &assets.exe,
                &ach,
                0,
                &idle.frames[0].angles,
                [0, 0, 0],
            )
            .map_err(|error| format!("{name} {idle_name} skin: {error}"))?;
            // 004488f0 decodes ADT root[0] into actor +0x10, and 00443a20
            // translates the body by that value before drawing its mesh.
            // Anchor the idle feet with both terms so every other clip can
            // retain its source vertical root without moving the baseline.
            let floor_y = posed
                .iter()
                .map(|point| point[1])
                .fold(f32::NEG_INFINITY, f32::max)
                + idle.frames[0].root[0] as f32 / 65536.0;
            let rig = fighter_rig::Rig::new(
                &model, &posed, &pc_pose_joints::joint_matrices(&assets.exe, &ach, 0, &idle.frames[0].angles)?,
            );
            assets.sources.insert(
                id,
                CharacterSource {
                    ach,
                    model,
                    rig,
                    floor_y,
                    origin_y_fixed: fighting_force_pc_core::pc_character_model_origin::origin_y_fixed(actor_type),
                },
            );
        }
        Ok(assets)
    }

    pub(crate) fn saved_action_metadata(&self) -> ActionMetadata { self.action_flags }

    pub(crate) fn restore_action_metadata(&mut self, metadata: ActionMetadata) { self.action_flags = metadata; }

    pub(crate) fn action_metadata(&self,slot:u16)->Result<u16,String> {
        if slot>0x120 {return Err(format!("unknown source action {slot:#x}"))}
        //431ad0 writes only matched named slots into the initialized BSS
        //metadata table. Sparse valid slots (e.g. F3..F6) retain zero even
        //though437a60 can select their null clip and retain the cached pose.
        self.action_flags.word(slot)
    }
    ///Actual resolved action-table registration, not ACH/mesh availability.
    pub(crate) fn source_bank_loaded(&self,id:CharacterId)->bool {
        if id==CharacterId::Hawk { !self.hawk_action_indices.is_empty() }
        else { self.resolved_clips.contains_key(&id) }
    }

    pub(crate) fn bound_action_clip(&self,id:CharacterId,slot:u16)->Option<&pc_assets::AnimationClip> {
        if id==CharacterId::Hawk {return self.hawk_action_indices.get(&slot).map(|&i|&self.hawk_clips[i]);}
        self.resolved_clips.get(&id).and_then(|clips|clips.get(&slot)).map(std::sync::Arc::as_ref)
    }

    pub(crate) fn action_clip(&self, id: CharacterId, slot: u16) -> Result<&pc_assets::AnimationClip, String> {
        if id == CharacterId::Hawk {
            let index = self.hawk_action_indices.get(&slot)
                .ok_or_else(|| format!("Hawk has no action {slot:#x}"))?;
            return Ok(&self.hawk_clips[*index]);
        }
        self.resolved_clips.get(&id).and_then(|clips| clips.get(&slot))
            .map(std::sync::Arc::as_ref)
            .ok_or_else(|| format!("{id:?} has no action {slot:#x}"))
    }

    pub(crate) fn action_strength(&self, slot: u16) -> Result<i32, String> {
        //43C4E0 reads the very same matched global word as other callers.
        Ok(i32::from(self.action_metadata(slot)?>>8))
    }

    pub(crate) fn clip(&self, id: CharacterId, name: &str) -> Result<&pc_assets::AnimationClip, String> {
        if id == CharacterId::Hawk {
            return self.hawk_clips.iter().find(|clip| clip.name == name)
                .ok_or_else(|| format!("missing Hawk clip {name}"));
        }
        self.resolved_clips.get(&id).into_iter().flat_map(|slots| slots.values())
            .find(|clip| clip.name == name).map(std::sync::Arc::as_ref)
            .ok_or_else(|| format!("{id:?} has no source-bound clip {name}"))
    }

    pub(crate) fn idle_clip(id: CharacterId) -> &'static str {
        match id {
            CharacterId::Biker1 | CharacterId::Biker2 | CharacterId::Biker3 => "RSTBY",
            CharacterId::Bike => "BSTBY",
            _ => "STBY1",
        }
    }

    /// The PC player callback uses the pre-input ACH/ADT pose built by
    /// 00427bc0, then 00438fb0 restores its world-space joint point.
    pub fn player_attack_point(
        &self,
        clip_name: &str,
        frame_index: usize,
        joint: u8,
        position: Vec2,
        heading: u16,
        camera: CameraPose,
    ) -> Result<Vec2, String> {
        self.attack_point(
            CharacterId::Hawk,
            clip_name,
            frame_index,
            joint,
            position,
            heading,
            camera,
        )
    }

    /// Full PC 00438fb0 point for stage-object callbacks, including height.
    pub fn player_attack_point_fixed(
        &self,
        clip_name: &str,
        frame_index: usize,
        joint: u8,
        position: Vec2,
        heading: u16,
        camera: CameraPose,
    ) -> Result<[i32; 3], String> {
        self.joint_point(
            CharacterId::Hawk,
            clip_name,
            frame_index,
            joint,
            position,
            heading,
            camera,
        )
    }

    /// The live character visual keeps an unbounded idle frame counter while
    /// the source ADT clip loops. Use its decoded frame for the pre-input
    /// right-hand point requested by PC 0040e0d0 -> 00438fb0.
    pub fn sample_player_action_trail(&self, trails: &mut crate::action_trails::ActionTrails,
        clip: &str, frame: usize, position: Vec2, heading: u16, camera: CameraPose, item_model: i32) -> Result<(), String> {
        let Some(style) = trails.actors.get(&0).filter(|trail|trail.active).map(|trail|trail.style) else {return Ok(());};
        let frame_count=self.clip(CharacterId::Hawk,clip)?.frames.len();
        if frame_count==0 {return Err(format!("Hawk {clip} has no trail pose frames"));}
        let frame=frame % frame_count;
        let (point, mode) = match style {
            crate::action_trails::TrailStyle::BodySweep => (self.player_visual_joint_point_fixed(clip, frame, 4, position, heading, camera)?,1),
            crate::action_trails::TrailStyle::HeldWeapon => (self.player_held_contact_point(clip,frame,item_model,0,position,heading,camera)?,2),
            crate::action_trails::TrailStyle::JointSweep => (self.player_visual_joint_point_fixed(clip,frame,4,position,heading,camera)?,3),
        };
        let fixed = |v: f32| (v * 256.0 * 65536.0) as i32;
        let step = fighting_force_pc_core::pc_special_transform_motion::trail_age_step(&self.exe, mode)?;
        let height = self.sources.get(&CharacterId::Hawk).ok_or("missing Hawk trail body")?.origin_y_fixed;
        trails.sample(&self.exe, 0, [fixed(position.x), 0, fixed(position.y)], point, height, step)
    }

    pub(crate) fn player_trail_style(&self, clip: &str) -> Option<crate::action_trails::TrailStyle> {
        match self.actor_effects.callback_mode(clip)? {
            1 => Some(crate::action_trails::TrailStyle::BodySweep),
            2 => Some(crate::action_trails::TrailStyle::HeldWeapon),
            3 => Some(crate::action_trails::TrailStyle::JointSweep),
            _ => None,
        }
    }

    ///Source44F5CB/4A6F0 over the actual427BC0 cache, before input or a
    ///new action selection changes the decoded pose. No clip/frame clock here.
    pub(crate) fn sample_player_action_trail_for(&self,trails:&mut crate::action_trails::ActionTrails,
        character:CharacterId,action:i32,geometry:crate::game::cached_actor_geometry::GeometryView<'_>,
        center:[i32;3],camera:CameraPose,item_model:i32)->Result<(),String>{
        let Some(style)=trails.actors.get(&0).filter(|t|t.active).map(|t|t.style)else{return Ok(())};
        let kind=character.player_source_kind().ok_or("ribbon owner is not a selectable fighter")?;
        let joint=fighting_force_pc_core::pc_player_trail::sampled_joint(kind,action)?;
        let(point,mode)=match style{
            crate::action_trails::TrailStyle::BodySweep=>(geometry.joint(self,joint,camera)?,1),
            crate::action_trails::TrailStyle::HeldWeapon=>(geometry.held(self,item_model,0,camera)?,2),
            crate::action_trails::TrailStyle::JointSweep=>(geometry.joint(self,joint,camera)?,3),
        };
        let height=self.sources.get(&character).ok_or("selected ribbon body is not loaded")?.origin_y_fixed;
        let step=fighting_force_pc_core::pc_special_transform_motion::trail_age_step(&self.exe,mode)?;
        trails.sample(&self.exe,0,center,point,height,step)
    }
    ///41A590 table +4103B0's character-specific21/27 branches. The actual
    ///selected bank must bind a recognized action; no Hawk clip-name lookup.
    pub(crate) fn player_trail_style_for(&self,character:CharacterId,action:i32)->Result<Option<crate::action_trails::TrailStyle>,String>{
        let kind=character.player_source_kind().ok_or("ribbon owner is not a selectable fighter")?;
        let action=u16::try_from(action).map_err(|_|"negative ribbon source action")?;
        let Some(mode)=fighting_force_pc_core::pc_player_trail::start_mode(kind,action)?else{return Ok(None)};
        self.action_clip(character,action)?;
        use fighting_force_pc_core::pc_player_trail::TrailMode;
        Ok(Some(match mode{TrailMode::BodyJoint=>crate::action_trails::TrailStyle::BodySweep,
            TrailMode::HeldTip=>crate::action_trails::TrailStyle::HeldWeapon,TrailMode::JointPoint=>crate::action_trails::TrailStyle::JointSweep}))
    }

    pub fn player_visual_joint_point_fixed(
        &self,
        clip_name: &str,
        visual_frame: usize,
        joint: u8,
        position: Vec2,
        heading: u16,
        camera: CameraPose,
    ) -> Result<[i32; 3], String> {
        let frames = self.clip(CharacterId::Hawk, clip_name)?.frames.len();
        if frames == 0 {
            return Err(format!("Hawk {clip_name} has no ADT frames"));
        }
        self.joint_point(
            CharacterId::Hawk, clip_name, visual_frame % frames, joint,
            position, heading, camera,
        )
    }

    /// 00432330 asks 00438fb0 for right bone 3, then left bone 2 when a
    /// held item is released. Both points use the current pre-input pose.
    pub fn player_held_release_points(
        &self,
        clip_name: &str,
        frame_index: usize,
        position: Vec2,
        heading: u16,
        camera: CameraPose,
    ) -> Result<[[i32; 3]; 2], String> {
        Ok([
            self.joint_point(CharacterId::Hawk, clip_name, frame_index, 3, position, heading, camera)?,
            self.joint_point(CharacterId::Hawk, clip_name, frame_index, 2, position, heading, camera)?,
        ])
    }

    /// `00432330` uses the suit pose prepared before the impact callback.
    pub fn enemy_held_release_points(
        &self, character: CharacterId, clip_name: &str, frame_index: usize,
        position: Vec2, heading: u16, camera: CameraPose,
    ) -> Result<[[i32; 3]; 2], String> {
        Ok([
            self.joint_point(character, clip_name, frame_index, 3, position, heading, camera)?,
            self.joint_point(character, clip_name, frame_index, 2, position, heading, camera)?,
        ])
    }

    pub fn enemy_hand_point_fixed(
        &self, character: CharacterId, clip_name: &str, frame_index: usize,
        position: Vec2, heading: u16, camera: CameraPose,
    ) -> Result<[i32; 3], String> {
        self.joint_point(character, clip_name, frame_index, 3, position, heading, camera)
    }

    /// PC 0043a750 evaluates the two held-item points from Hawk's pre-input
    /// right-hand matrix. The supplied frame is the last decoded ADT frame.
    pub fn player_held_contact_point(
        &self,
        clip_name: &str,
        frame_index: usize,
        item_model: i32,
        selector: i32,
        position: Vec2,
        heading: u16,
        camera: CameraPose,
    ) -> Result<[i32; 3], String> {
        self.held_contact_point(
            CharacterId::Hawk, clip_name, frame_index, item_model, selector,
            position, heading, camera,
        )
    }

    /// PC 0043a750 uses the equipped enemy's own ADT pose and ACH right-hand
    /// matrix for event 0x400. The same joint calculation serves the player.
    pub fn enemy_held_contact_point(
        &self,
        character: CharacterId,
        clip_name: &str,
        frame_index: usize,
        item_model: i32,
        position: Vec2,
        heading: u16,
        camera: CameraPose,
    ) -> Result<[i32; 3], String> {
        self.held_contact_point(
            character, clip_name, frame_index, item_model, 0,
            position, heading, camera,
        )
    }

    /// Held contact uses the same cached actor pose as joint hits, retaining
    /// decoded root offsets and exact fixed coordinates across input changes.
    pub(crate) fn simulation_held_contact_point_fixed(
        &self, id: CharacterId, pose: &SimulationPose, item_model: i32,
        selector: i32, actor_position: [i32; 3], heading: u16, camera: CameraPose,
    ) -> Result<[i32; 3], String> {
        let sampled = self.source_pose_at(id, &pose.clip, pose.frame, actor_position,
            heading, camera, pose.vertical_root, pose.local_forward_offset)?;
        special_joint_world_point(&self.exe, SpecialJointPointInput {
            pose: &sampled[0x30..], held_model: item_model, selector,
            camera_yaw: camera.yaw, camera_pitch: camera.pitch, camera_fixed: camera.offset,
        })
    }

    ///Special held point over the same retained438FB0 pose cache.
    pub(crate) fn cached_pose_held_point(&self,pose:&[u8],item_model:i32,selector:i32,camera:CameraPose)->Result<[i32;3],String>{
        special_joint_world_point(&self.exe,SpecialJointPointInput{pose:&pose[0x30..],held_model:item_model,selector,
            camera_yaw:camera.yaw,camera_pitch:camera.pitch,camera_fixed:camera.offset})
    }

    fn held_contact_point(
        &self,
        character: CharacterId,
        clip_name: &str,
        frame_index: usize,
        item_model: i32,
        selector: i32,
        position: Vec2,
        heading: u16,
        camera: CameraPose,
    ) -> Result<[i32; 3], String> {
        let source = self
            .sources
            .get(&character)
            .ok_or("missing held attack body")?;
        let frame = self
            .clip(character, clip_name)?
            .frames
            .get(frame_index)
            .ok_or("held-contact frame outside actor ADT")?;
        let fixed = |value: f32| (value * 256.0 * 65536.0) as i32;
        let pose = pc_pose_joints::pose_in_game_view(
            &self.exe,
            &source.ach,
            0,
            &frame.angles,
            [camera.yaw, camera.pitch],
            [fixed(position.x), 0, fixed(position.y)],
            camera.offset,
            source.origin_y_fixed,
            heading as i16,
            frame.root[0],
            0,
        )?;
        special_joint_world_point(
            &self.exe,
            SpecialJointPointInput {
                pose: &pose[0x30..],
                held_model: item_model,
                selector,
                camera_yaw: camera.yaw,
                camera_pitch: camera.pitch,
                camera_fixed: camera.offset,
            },
        )
    }

    /// PC 0042b060 tests this joint against the player's actor radius.
    pub fn enemy_attack_point(
        &self,
        id: CharacterId,
        clip_name: &str,
        frame_index: usize,
        joint: u8,
        position: Vec2,
        heading: u16,
        camera: CameraPose,
    ) -> Result<Vec2, String> {
        self.attack_point(id, clip_name, frame_index, joint, position, heading, camera)
    }

    pub fn enemy_attack_point_fixed(
        &self,
        id: CharacterId,
        clip_name: &str,
        frame_index: usize,
        joint: u8,
        position: Vec2,
        heading: u16,
        camera: CameraPose,
    ) -> Result<[i32; 3], String> {
        self.joint_point(id, clip_name, frame_index, joint, position, heading, camera)
    }

    pub fn thrown_joint_one(
        &self,
        id: CharacterId,
        frame_index: usize,
        position: Vec2,
        heading: u16,
        camera: CameraPose,
    ) -> Result<[i32; 3], String> {
        self.joint_point(id, "THROWN9", frame_index, 1, position, heading, camera)
    }

    fn attack_point(
        &self,
        id: CharacterId,
        clip_name: &str,
        frame_index: usize,
        joint: u8,
        position: Vec2,
        heading: u16,
        camera: CameraPose,
    ) -> Result<Vec2, String> {
        let point = self.joint_point(id, clip_name, frame_index, joint, position, heading, camera)?;
        Ok(Vec2::new(
            point[0] as f32 / 65536.0 / 256.0,
            point[2] as f32 / 65536.0 / 256.0,
        ))
    }

    fn joint_point(
        &self,
        id: CharacterId,
        clip_name: &str,
        frame_index: usize,
        joint: u8,
        position: Vec2,
        heading: u16,
        camera: CameraPose,
    ) -> Result<[i32; 3], String> {
        let fixed = |value: f32| (value * 256.0 * 65536.0) as i32;
        self.joint_point_at(id, clip_name, frame_index, joint,
            [fixed(position.x), 0, fixed(position.y)], heading, camera, None, None)
    }

    /// Contact callbacks consume the sampled source pose, including an action
    /// selection's retained/overridden vertical root and exact actor position.
    pub(crate) fn simulation_joint_point_fixed(
        &self, id: CharacterId, pose: &SimulationPose, joint: u8,
        actor_position: [i32; 3], heading: u16, camera: CameraPose,
    ) -> Result<[i32; 3], String> {
        self.joint_point_at(id, &pose.clip, pose.frame, joint, actor_position,
            heading, camera, pose.vertical_root, pose.local_forward_offset)
    }

    fn joint_point_at(
        &self, id: CharacterId, clip_name: &str, frame_index: usize, joint: u8,
        actor_position: [i32; 3], heading: u16, camera: CameraPose,
        vertical_root: Option<i32>, local_forward_offset: Option<i32>,
    ) -> Result<[i32; 3], String> {
        let pose = self.source_pose_at(id, clip_name, frame_index, actor_position,
            heading, camera, vertical_root, local_forward_offset)?;
        self.cached_pose_joint_point(&pose,joint,camera)
    }

    ///438FB0 geometry already constructed from the actual retained skeleton.
    ///This never decodes a clip or chooses an animation frame.
    pub(crate) fn cached_pose_joint_point(&self,pose:&[u8],joint:u8,camera:CameraPose)->Result<[i32;3],String>{
        let camera_fixed=camera.offset;let camera_angles=[camera.yaw,camera.pitch];
        let joint_offsets = match joint {
            1 => [0x10c, 0x110, 0x114],
            2 => [0x10, 0x20, 0x30],
            3 => [0x40, 0x50, 0x60],
            4 => [0xc4, 0xc8, 0xcc],
            5 => [0xd0, 0xd4, 0xd8],
            6 => [0xdc, 0xe0, 0xe4],
            7 => [0xe8, 0xec, 0xf0],
            8 => [0xf4, 0xf8, 0xfc],
            9 => [0x100, 0x104, 0x108],
            _ => return Err("unsupported attack joint".into()),
        };
        let joint_position =
            joint_offsets.map(|at| i32::from_le_bytes(pose[at..at + 4].try_into().unwrap()));
        pc_attack_point::point_game(
            &self.exe,
            pc_attack_point::AttackPointInput {
                joint: i32::from(joint),
                joint_position,
                camera_yaw: camera_angles[0],
                camera_pitch: camera_angles[1],
                stage_offset: camera_fixed,
            },
        )
    }

    ///0041cac0 passes pose+0x94 to0043fde0. The shared point helper reads
    /// its matrix after a leading word, so its slice starts at+0x90, not+0x94.
    pub(crate) fn vulkan_charge_point_transform(
        &self, visual: &SimulationPose, actor_position: [i32; 3],
        heading: u16, camera: CameraPose,
    ) -> Result<ChargePointTransform<'_>, String> {
        let pose = self.source_pose_at(CharacterId::Vulkan, &visual.clip,
            visual.frame, actor_position, heading, camera, visual.vertical_root, visual.local_forward_offset)?;
        Ok(ChargePointTransform { executable: &self.exe,
            matrix_with_leading_word: pose[0x90..0xc4].try_into().unwrap(), camera })
    }

    ///00402b80 loads12 matrix words at cached pose+64. The shared point
    ///helper skips a leading word, so this byte view begins at+60.
    pub(crate) fn jet_thruster_transform(&self,visual:&SimulationPose,actor_position:[i32;3],
        heading:u16,camera:CameraPose)->Result<JetThrusterTransform<'_>,String>{
        let pose=self.source_pose_at(CharacterId::Jet,&visual.clip,visual.frame,actor_position,
            heading,camera,visual.vertical_root,visual.local_forward_offset)?;
        let local_origin=fighting_force_pc_core::pc_jet_flight::thruster_local_offset(&self.exe)?;
        Ok(JetThrusterTransform{point:ChargePointTransform{executable:&self.exe,
            matrix_with_leading_word:pose[0x60..0x94].try_into().unwrap(),camera},local_origin})
    }

    pub(crate) fn cached_charge_point_transform(&self,pose:&[u8],camera:CameraPose)->Result<ChargePointTransform<'_>,String>{
        let matrix_with_leading_word=pose.get(0x90..0xc4).ok_or("short cached charge pose")?.try_into().map_err(|_|"short charge matrix")?;
        Ok(ChargePointTransform{executable:&self.exe,matrix_with_leading_word,camera})
    }
    pub(crate) fn cached_jet_thruster_transform(&self,pose:&[u8],camera:CameraPose)->Result<JetThrusterTransform<'_>,String>{
        let matrix_with_leading_word=pose.get(0x60..0x94).ok_or("short cached thruster pose")?.try_into().map_err(|_|"short thruster matrix")?;
        Ok(JetThrusterTransform{point:ChargePointTransform{executable:&self.exe,matrix_with_leading_word,camera},local_origin:fighting_force_pc_core::pc_jet_flight::thruster_local_offset(&self.exe)?})
    }

    fn source_pose_at(
        &self, id: CharacterId, clip_name: &str, frame_index: usize,
        actor_position: [i32; 3], heading: u16, camera: CameraPose,
        vertical_root: Option<i32>, local_forward_offset: Option<i32>,
    ) -> Result<[u8; pc_pose_joints::POSE_BYTES], String> {
        let source = self.sources.get(&id).ok_or("missing attack body")?;
        let clip = self.clip(id, clip_name)?;
        let frame = clip
            .frames
            .get(frame_index)
            .ok_or("attack frame outside ADT")?;
        // 00427bc0 builds the joint in the current camera frame. 00438fb0
        // then restores the live camera transform before the reach test.
        let camera_fixed = camera.offset;
        let camera_angles = [camera.yaw, camera.pitch];
        // 00427bc0 gives actor type 0x33 an extra 0x8000 Y rotation.
        pc_pose_joints::pose_in_game_view_with_actor_pre_yaw(
            &self.exe,
            &source.ach,
            0,
            &frame.angles,
            camera_angles,
            actor_position,
            camera_fixed,
            source.origin_y_fixed,
            heading as i16,
            if id==CharacterId::Bike{Some(0x8000)}else{None},
            vertical_root.unwrap_or(frame.root[0]),
            local_forward_offset.unwrap_or(0),
        )
    }

    fn mesh(&self, id: CharacterId, clip_name: &str, frame_index: usize) -> Result<Mesh, String> {
        self.mesh_with_root(id, clip_name, frame_index, None)
    }

    fn mesh_with_root(&self, id: CharacterId, clip_name: &str, frame_index: usize,
        vertical_root: Option<i32>) -> Result<Mesh, String> {
        self.mesh_with_pose_offsets(id, clip_name, frame_index, vertical_root, None)
    }

    fn mesh_with_pose_offsets(&self, id: CharacterId, clip_name: &str, frame_index: usize,
        vertical_root: Option<i32>, local_forward_offset: Option<i32>) -> Result<Mesh, String> {
        let clip = self.clip(id, clip_name)?;
        let frame = &clip.frames[frame_index.min(clip.frames.len() - 1)];
        self.mesh_with_skeleton(id,&frame.angles,vertical_root.unwrap_or(frame.root[0]),local_forward_offset.unwrap_or(0))
    }

    /// Geometry and wardrobe shading must resolve the very same PDT bank.
    fn body_texture(&self, id: CharacterId) -> Result<(&pc_assets::CharacterTextureAtlas, usize, Outfit), String> {
        if let Some(shared) = &self.shared_atlas {
            let base = shared.ordinal_bases.get(&id).ok_or("shared character texture group missing")?;
            return Ok((&shared.atlas, *base, Outfit::Paired));
        }
        if let Some(&group) = self.source_groups.get(&id) {
            let atlas = self.source_atlases.get(&group).ok_or("source character atlas missing")?;
            return Ok((atlas, 0, Outfit::Group(group)));
        }
        let (atlas, bank) = match id {
            CharacterId::Hawk => (&self.hawk_atlas, Outfit::Hawk),
            CharacterId::Orange => (&self.orange_atlas, Outfit::Orange),
            CharacterId::Security => (&self.security_atlas, Outfit::Security),
            CharacterId::Thug3 | CharacterId::AfroThug2 | CharacterId::AfroThug3 =>
                (&self.thug_atlas, Outfit::Thug),
            CharacterId::Zeng => (&self.zeng_atlas, Outfit::Zeng),
            CharacterId::Biker1 | CharacterId::Biker2 | CharacterId::Biker3 =>
                (&self.biker_atlas, Outfit::Biker),
            CharacterId::Bike => (&self.bike_atlas, Outfit::Bike),
            _ => (&self.enemy_atlas, Outfit::Enemy),
        };
        Ok((atlas.as_ref().ok_or_else(|| format!("{id:?} PDT missing"))?, 0, bank))
    }

    ///The decoded skeletal cache is independent of the selected action clock.
    ///Fresh paired bikes have real zero angles until their first late decode.
    pub(crate) fn mesh_with_skeleton(&self,id:CharacterId,angles:&[[i16;3]],vertical_root:i32,local_forward_offset:i32)->Result<Mesh,String>{
        let source=self.sources.get(&id).ok_or_else(||format!("missing {id:?} body"))?;
        let vertices = pc_character_skinning::skin_vertices(
            &self.exe,
            &source.ach,
            0,
            angles,
            [0, 0, 0],
        )?;
        let (atlas, ordinal_base, _) = self.body_texture(id)?;
        let mut positions = Vec::with_capacity(source.model.model.triangles.len() * 3);
        let mut uvs = Vec::with_capacity(positions.capacity());
        for (triangle, surface) in source
            .model
            .model
            .triangles
            .iter()
            .zip(&source.model.surfaces)
        {
            let corners = atlas.uv_corners(ordinal_base + surface.texture, surface.orientation & 2 != 0)?;
            // ACH flag 0 permits both sides; the PC rejects the back of
            // every other face in 00426880/00425c00. Keep that distinction
            // when presenting the skinned mesh through Bevy's depth buffer.
            for winding in [
                Some([0, 1, 2]),
                (surface.orientation & 1 != 0).then_some([0, 2, 1]),
            ]
            .into_iter()
            .flatten()
            {
                for corner in winding {
                    let vertex = vertices[triangle[corner]];
                    positions.push([
                        vertex[0] * WORLD_SCALE,
                        (source.floor_y - vertex[1] - vertical_root as f32 / 65536.0)
                            * WORLD_SCALE,
                        (vertex[2] + local_forward_offset as f32 / 65536.0) * WORLD_SCALE,
                    ]);
                    uvs.push(corners[surface.corners[corner] as usize]);
                }
            }
        }
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
        mesh.compute_flat_normals();
        Ok(mesh)
    }
}

#[derive(Resource)]
struct CharacterMaterials {
    bindings: Bindings,
    revision: Option<crate::player_content::ContentRevision>,
    owned_materials: Vec<Handle<StandardMaterial>>,
    owned_textures: Vec<Handle<Image>>,
    hawk: Option<Handle<StandardMaterial>>,
    enemy: Option<Handle<StandardMaterial>>,
    source: HashMap<CharacterId,Handle<StandardMaterial>>,
    thug: Option<Handle<StandardMaterial>>,
    orange: Option<Handle<StandardMaterial>>,
    security: Option<Handle<StandardMaterial>>,
    zeng: Option<Handle<StandardMaterial>>,
    biker: Option<Handle<StandardMaterial>>,
    bike: Option<Handle<StandardMaterial>>,
}

impl CharacterMaterials {
    /// Every actor renderer resolves the same source character binding.
    fn for_character(&self, id: CharacterId) -> Handle<StandardMaterial> {
        if let Some(material) = self.source.get(&id) { return material.clone(); }
        let material = match id {
            CharacterId::Hawk => &self.hawk,
            CharacterId::Orange => &self.orange,
            CharacterId::Security => &self.security,
            CharacterId::Thug3 | CharacterId::AfroThug2 | CharacterId::AfroThug3 => &self.thug,
            CharacterId::Zeng => &self.zeng,
            CharacterId::Biker1 | CharacterId::Biker2 | CharacterId::Biker3 => &self.biker,
            CharacterId::Bike => &self.bike,
            _ => &self.enemy,
        };
        material.clone().unwrap_or_else(|| panic!("{id:?} source material missing"))
    }
}

/// A disposable mesh upload cache. The scripted body keeps its retained
/// angles even when its action changes before the next pose decode.
#[derive(Component)]
pub(crate) struct RenderedSkeleton {
    angles: Vec<[i16; 3]>,
    vertical_root: i32,
    local_forward_offset: i32,
    locomotion: bool,
}
impl RenderedSkeleton {
    fn locomotion(animation: &ScriptedActorPlayback) -> bool {
        animation.pose().is_some_and(|pose| character_smoothing::locomotion(&pose.clip))
    }

    fn from_animation(animation: &ScriptedActorPlayback) -> Self {
        Self {
            angles: animation.skeleton_angles().to_vec(),
            vertical_root: animation.roots()[0],
            local_forward_offset: animation.local_forward_offset(),
            locomotion: Self::locomotion(animation),
        }
    }

    fn matches(&self, animation: &ScriptedActorPlayback) -> bool {
        self.vertical_root == animation.roots()[0]
            && self.local_forward_offset == animation.local_forward_offset()
            && self.angles == animation.skeleton_angles()
            && self.locomotion == Self::locomotion(animation)
    }
}

/// Borrowed source pose, independent of display smoothing or a second clock.
#[derive(Clone, Copy)]
pub(crate) struct ActorRenderPose<'a> {
    pub(crate) angles: &'a [[i16; 3]],
    pub(crate) vertical_root: i32,
    pub(crate) local_forward_offset: i32,
}

#[derive(Component)]
pub(crate) struct CharacterVisual {
    pub(crate) clip: String,
    pub(crate) frame: usize,
    pub(crate) vertical_root: Option<i32>,
    pub(crate) local_forward_offset: Option<i32>,
}



pub struct CharacterVisualPlugin;

impl Plugin for CharacterVisualPlugin {
    fn build(&self, app: &mut App) {
        actor_effect_visual::install(app);
        app.add_systems(PostUpdate, apply_wardrobe.in_set(crate::remaster_rendering::SurfacePass::Albedo));
        app.add_systems(Startup, setup_materials)
            .add_systems(Update, (rebind_character_materials, attach_characters, attach_bikes, animate_characters, animate_bikes).chain().run_if(crate::stage_render_binding::ordinary_projection_active));
        app.add_systems(Update, crate::stage41_host::sync_player_visibility.after(animate_characters).run_if(crate::stage_render_binding::ordinary_projection_active));
        app.add_systems(Update, sync_corpse_visibility.after(animate_characters).run_if(crate::stage_render_binding::ordinary_projection_active));
        if let Some(settings) = AnimationSmoothing::startup(app.world()) {
            info!("modern character pose smoothing: {} ms", settings.duration_seconds * 1000.0);
            app.insert_resource(settings);
        }
        app.add_systems(Update, smooth_characters
            .run_if(crate::stage_render_binding::ordinary_projection_active).run_if(bevy::ecs::schedule::common_conditions::resource_exists::<AnimationSmoothing>)
            .after(animate_characters).before(crate::stage_visual::held_visual::sync_held_models));
    }
}

fn apply_wardrobe(
    settings: Option<Res<super::remaster_rendering::RemasterRenderingSettings>>,
    owned: Option<ResMut<CharacterMaterials>>,
    images: Option<ResMut<Assets<Image>>>,
) {
    let (Some(settings), Some(mut owned), Some(mut images)) = (settings, owned, images) else { return };
    owned.bindings.apply(&mut images, &settings, "wardrobe");
}

fn sheet_image(images: &mut Assets<Image>, sheet: &pc_assets::RgbaSheet, modern: bool) -> Handle<Image> {
    if modern {
        return images.add(super::modern_texture_atlas::image(sheet));
    }
    let mut pixels = sheet.pixels.clone();
    preserve_source_color_key(&mut pixels);
    images.add(Image::new(
        Extent3d {
            width: sheet.width,
            height: sheet.height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    ))
}

///Build the disposable GPU material generation from the already-loaded CPU
///content. Startup and content rebind share this exact construction path.
fn build_character_materials(
    art: &CharacterAssets,
    revision: Option<crate::player_content::ContentRevision>,
    images: &mut Assets<Image>,
    materials: &mut Assets<StandardMaterial>,
    raster: &mut super::remaster_rendering::RemasterSurfaceRegistry,
) -> CharacterMaterials {
    let mut owned_materials = Vec::new();
    let mut owned_textures = Vec::new();
    let mut bindings = Bindings::default();
    let mut make = |bank, sheet: &pc_assets::RgbaSheet| {
        let texture = sheet_image(images, sheet, art.modern_atlases);
        if let Some(patches) = art.wardrobe.get(&bank) {
            bindings.register(&texture, patches);
        }
        owned_textures.push(texture.clone());
        let handle = materials.add(StandardMaterial {
            base_color_texture: Some(texture),
            alpha_mode: AlphaMode::Mask(0.5),
            unlit: true,
            double_sided: false,
            // Actual ACH fronts use the existing converted-world winding.
            cull_mode: Some(bevy::render::render_resource::Face::Front),
            ..default()
        });
        owned_materials.push(handle.clone());
        handle
    };
    let source = if let Some(shared) = &art.shared_atlas {
        let material = make(Outfit::Paired, &shared.atlas.sheet);
        shared.ordinal_bases.keys().map(|&id| (id, material.clone())).collect()
    } else {
        let groups: HashMap<_, _> = art.source_atlases.iter()
            .map(|(&group, atlas)| (group, make(Outfit::Group(group), &atlas.sheet)))
            .collect();
        art.source_groups.iter().map(|(&id, group)| (id, groups[group].clone())).collect()
    };
    let mut created = CharacterMaterials {
        bindings: Bindings::default(),
        revision,
        owned_materials: Vec::new(),
        owned_textures: Vec::new(),
        hawk: art.hawk_atlas.as_ref().map(|a| make(Outfit::Hawk, &a.sheet)),
        enemy: art.enemy_atlas.as_ref().map(|a| make(Outfit::Enemy, &a.sheet)),
        source,
        thug: art.thug_atlas.as_ref().map(|a| make(Outfit::Thug, &a.sheet)),
        orange: art.orange_atlas.as_ref().map(|a| make(Outfit::Orange, &a.sheet)),
        security: art.security_atlas.as_ref().map(|a| make(Outfit::Security, &a.sheet)),
        zeng: art.zeng_atlas.as_ref().map(|a| make(Outfit::Zeng, &a.sheet)),
        biker: art.biker_atlas.as_ref().map(|a| make(Outfit::Biker, &a.sheet)),
        bike: art.bike_atlas.as_ref().map(|a| make(Outfit::Bike, &a.sheet)),
    };
    drop(make);
    for handle in &owned_materials {
        raster.register_fighter(handle);
    }
    created.bindings = bindings;
    created.owned_materials = owned_materials;
    created.owned_textures = owned_textures;
    created
}
fn setup_materials(
    mut commands: Commands,
    art: Res<CharacterAssets>,
    loaded: Option<Res<crate::player_content::LoadedPlayerContent>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut raster: ResMut<super::remaster_rendering::RemasterSurfaceRegistry>,
) {
    commands.insert_resource(build_character_materials(
        &art,
        loaded.as_ref().map(|c| c.revision()),
        &mut images,
        &mut materials,
        &mut raster,
    ));
}
///CPU restores run in PreUpdate. This chain applies removals/resource replacement
///before either attachment or animation observes the new content generation.
fn rebind_character_materials(
    mut commands: Commands,
    art: Res<CharacterAssets>,
    loaded: Option<Res<crate::player_content::LoadedPlayerContent>>,
    current: Option<Res<CharacterMaterials>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut raster: ResMut<super::remaster_rendering::RemasterSurfaceRegistry>,
    actors: Query<(Entity, Option<&Mesh3d>), Or<(With<CharacterVisual>, With<RenderedSkeleton>)>>,
) {
    // Legacy isolated fixtures can use Startup construction without the CPU
    //loader. Actual content replacement is signalled only by its real owner.
    let Some(loaded) = loaded else { return };
    let revision = Some(loaded.revision());
    if current.as_ref().is_some_and(|c| c.revision == revision) {
        return;
    }
    let next = build_character_materials(&art, revision, &mut images, &mut materials, &mut raster);
    if let Some(old) = current {
        for handle in &old.owned_materials {
            raster.unregister(handle);
            materials.remove(handle.id());
        }
        for handle in &old.owned_textures {
            images.remove(handle.id());
        }
    }
    for (entity, mesh) in &actors {
        if let Some(mesh) = mesh {
            meshes.remove(mesh.0.id());
        }
        let mut entity = commands.entity(entity);
        actor_draw_rgb::remove_projection(&mut entity);
        entity.remove::<(
            Mesh3d,
            MeshMaterial3d<StandardMaterial>,
            CharacterVisual,
            RenderedSkeleton,
            PoseBlend,
            bevy::camera::primitives::Aabb,
        )>();
    }
    commands.insert_resource(next);
}

fn attach_characters(
    mut commands: Commands,
    art: Res<CharacterAssets>,
    materials: Res<CharacterMaterials>,
    mut meshes: ResMut<Assets<Mesh>>,
    fighters: Query<(Entity, &CharacterId,Option<&ScriptedActorPlayback>), (With<Fighter>, Without<Mesh3d>)>,
) {
    for (entity, id,scripted) in &fighters {
        if *id == CharacterId::Vehicle {
            continue;
        }
        let idle = CharacterAssets::idle_clip(*id);
        match scripted.map_or_else(||art.mesh(*id,idle,0),|a|art.mesh_with_skeleton(*id,a.skeleton_angles(),a.roots()[0],a.local_forward_offset())) {
            Ok(mesh) => {
                commands.entity(entity).insert((
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(materials.for_character(*id)),
                    CharacterVisual {
                        clip: idle.into(),
                        frame: 0,
                        vertical_root: None,
                        local_forward_offset: None,
                    },
                    PoseBlend::default(),
                    Transform::default(),
                ));
                if let Some(scripted)=scripted{commands.entity(entity).insert(RenderedSkeleton::from_animation(scripted));}
            }
            Err(error) => error!("cannot draw {id:?}: {error}"),
        }
    }
}

fn attach_bikes(
    mut commands: Commands,
    art: Res<CharacterAssets>,
    materials: Res<CharacterMaterials>,
    mut meshes: ResMut<Assets<Mesh>>,
    bikes: Query<(Entity,&ScriptedActorPlayback), (With<BikeActor>, Without<Mesh3d>)>,
) {
    for (entity,scripted) in &bikes {
        match art.mesh_with_skeleton(CharacterId::Bike,scripted.skeleton_angles(),scripted.roots()[0],scripted.local_forward_offset()) {
            Ok(mesh) => {
                commands.entity(entity).insert((
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(materials.for_character(CharacterId::Bike)),
                    CharacterVisual { clip: "BSTBY".into(), frame: 0, vertical_root: None, local_forward_offset: None },
                    Transform::default(),
                ));
                commands.entity(entity).insert(RenderedSkeleton::from_animation(scripted));
            }
            Err(error) => error!("cannot draw Bike: {error}"),
        }
    }
}

#[derive(bevy::ecs::query::QueryData)]
#[query_data(mutable)]
pub(crate) struct AnimatedFighterQuery {
    slot: &'static ActorSlot,
    is_player: Has<crate::game::Player>,
    id: &'static CharacterId,
    fighter: &'static Fighter,
    body: &'static Body,
    stride: Option<&'static PlayerStride>,
    equipment: Option<&'static PlayerEquipment>,
    brain: Option<&'static EnemyBrain>,
    startup: Option<&'static EnemyStartupAction>,
    reaction: Option<&'static EnemyReaction>,
    death: Option<&'static EnemyDeath>,
    drop: Option<&'static Stage13Drop>,
    mounted: Option<&'static MountedRider>,
    simulation_pose: Option<&'static SimulationPose>,
    completion:Option<&'static super::game::player_action_completion::PlayerActionCompletion>,
    playback: Option<&'static crate::source_action_playback::SourceActionPlayback>,
    scripted: Option<&'static ScriptedActorPlayback>,
    rendered_skeleton: Option<&'static mut RenderedSkeleton>,
    elevation: Option<&'static crate::actor_elevation::ActorElevation>,
    mesh: &'static Mesh3d,
    visual: &'static mut CharacterVisual,
    transform: &'static mut Transform,
}

pub(crate) fn animate_characters(
    art: Res<CharacterAssets>,
    motion: character_pose::PoseMotionParams,
    run: Res<StageRun>,
    items: Res<WorldItems>,
    grapple: Res<PlayerGrapple>,
    enemy_grab: Res<super::game::enemy_grab::EnemyGrab>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut fighters: Query<AnimatedFighterQuery, Without<VehicleBrain>>,
) {
    for AnimatedFighterQueryItem {
        slot,
        is_player,
        id,
        fighter,
        body,
        stride,
        equipment,
        brain,
        startup,
        reaction,
        death,
        drop,
        mounted,
        simulation_pose,
        completion,
        playback,
        scripted,
        rendered_skeleton,
        elevation,
        mesh,
        mut visual,
        mut transform,
    } in &mut fighters
    {
        if let Some(scripted)=scripted{
            // DerefMut signals a fresh target to the blend even when all
            // angles match. Borrow immutably until the replacement is ready.
            if let Some(mut rendered)=rendered_skeleton{
                if !rendered.matches(scripted){
                    match art.mesh_with_skeleton(*id,scripted.skeleton_angles(),scripted.roots()[0],scripted.local_forward_offset()){
                        Ok(replacement)=>{if let Some(mut mesh)=meshes.get_mut(&mesh.0){*mesh=replacement;*rendered=RenderedSkeleton::from_animation(scripted);}},
                        Err(error)=>error!("cannot animate scripted {id:?}: {error}"),
                    }
                }
            }
            transform.translation=Vec3::new(body.position.x,elevation.map_or(0.0,|y|y.world_y()),body.position.y);
            transform.rotation=Quat::from_rotation_y(fighter.facing.x.atan2(fighter.facing.y));
            continue;
        }
        let fallback = SimulationPose { clip: visual.clip.clone(), frame: visual.frame,
            vertical_root: visual.vertical_root, local_forward_offset: visual.local_forward_offset };
        let retained_completion=if is_player&&playback.is_none(){
            match super::game::player_action_completion::preserves_decoded(completion,*slot){
                Ok(value)=>value,Err(error)=>{error!("completed player visual: {error}");continue;}
            }
        }else{false};
        let mut pose = if retained_completion{simulation_pose.cloned().unwrap_or_else(||fallback.clone())}else if let Some(pose)=playback.and_then(|p|p.pose()) {
            pose.clone()
        }else{
            let selected_motion=match motion.for_actor(is_player, *slot, *id){
                Ok(profile)=>profile,
                Err(error)=>{error!("visual pose motion slot{} {id:?}: {error:?}",slot.0);continue;}
            };
            character_pose::select_simulation_pose(
            &art, selected_motion, &run, &items, &grapple, *slot, *id, fighter,
            body, stride, equipment, brain, startup, reaction, death, drop, mounted,
            simulation_pose.or(Some(&fallback)),
        )};
        if !retained_completion && (fighter.health > 0 || slot.0 == 0) && reaction.is_none()
            && stride.is_none_or(|stride| stride.reaction.is_none()) {
            if let Some(paired) = enemy_grab.pose_for_character(*slot, &art,*id) { pose = paired; }
        }
        if (visual.clip != pose.clip || visual.frame != pose.frame || visual.vertical_root != pose.vertical_root || visual.local_forward_offset != pose.local_forward_offset)
            && let Some(mut slot) = meshes.get_mut(&mesh.0)
        {
            match art.mesh_with_pose_offsets(*id, &pose.clip, pose.frame, pose.vertical_root, pose.local_forward_offset) {
                Ok(replacement) => {
                    *slot = replacement;
                    visual.clip = pose.clip;
                    visual.frame = pose.frame;
                    visual.vertical_root = pose.vertical_root;
                    visual.local_forward_offset = pose.local_forward_offset;
                }
                Err(error) => error!("cannot animate {id:?}: {error}"),
            }
        }
        transform.translation = Vec3::new(
            body.position.x,
            reaction.and_then(|r|r.dismounted_height).unwrap_or_else(||drop.map_or(0.0, |drop| drop.height_world())),
            body.position.y,
        );
        // PC 00443a20 rotates the actor by 0x8000 - heading * 32. The
        // facing vector is (sin heading, -cos heading), so this atan2 gives
        // the same half-turn-minus-heading angle in Bevy's world axes.
        transform.rotation = Quat::from_rotation_y(fighter.facing.x.atan2(fighter.facing.y));
    }
}

/// Visibility saved only while this presentation system owns the hiding.
#[derive(Component)]
pub(crate) struct CorpseBlinkVisibility(Visibility);

pub(crate) fn sync_corpse_visibility(
    mut commands: Commands,
    mut actors: Query<(
        Entity,
        Option<&EnemyDeath>,
        Option<&crate::game::jet_native_controller::JetRuntime>,
        Option<&crate::vulkan_runtime::VulkanRuntime>,
        &mut Visibility,
        Option<&mut CorpseBlinkVisibility>,
    ), (With<CharacterVisual>, Without<Player>)>,
) {
    for (entity, death, jet, vulkan, mut visibility, saved) in &mut actors {
        // Dedicated lifecycle owners override any leftover ordinary death component.
        let age = vulkan.map(|runtime| runtime.death_age as u8)
            .or_else(|| jet.map(|runtime| runtime.death_age as u8))
            .or_else(|| death.map(|death| death.counter))
            .unwrap_or(0);
        if age & 2 != 0 {
            if *visibility == Visibility::Hidden {
                continue;
            }
            if let Some(mut saved) = saved {
                saved.0 = *visibility;
            } else {
                commands.entity(entity).insert(CorpseBlinkVisibility(*visibility));
            }
            *visibility = Visibility::Hidden;
        } else if let Some(saved) = saved {
            if *visibility == Visibility::Hidden {
                *visibility = saved.0;
            }
            commands.entity(entity).remove::<CorpseBlinkVisibility>();
        }
    }
}

fn animate_bikes(
    art:Res<CharacterAssets>,mut meshes:ResMut<Assets<Mesh>>,
    mut bikes:Query<(&BikeActor,&Body,&ScriptedActorPlayback,&Mesh3d,&mut RenderedSkeleton,&mut Transform)>,
){
    for(bike,body,animation,mesh,mut rendered,mut transform)in &mut bikes{
        if !rendered.matches(animation){
            match art.mesh_with_skeleton(CharacterId::Bike,animation.skeleton_angles(),animation.roots()[0],animation.local_forward_offset()){
                Ok(replacement)=>{if let Some(mut mesh)=meshes.get_mut(&mesh.0){*mesh=replacement;*rendered=RenderedSkeleton::from_animation(animation);}},
                Err(error)=>error!("cannot animate Bike: {error}"),
            }
        }
        transform.translation=Vec3::new(body.position.x,0.0,body.position.y);
        let facing=super::enemy_steering::facing(bike.motion.heading());
        //27BC0 gives BIKE an extra half-turn before its normal heading.
        transform.rotation=Quat::from_rotation_y(facing.x.atan2(facing.y))*Quat::from_rotation_y(std::f32::consts::PI);
    }
}















































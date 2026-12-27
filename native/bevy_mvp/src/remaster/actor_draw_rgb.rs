//! Per-instance 43A20 signed ACH color, with shared texture and PBR state.
use super::{CharacterMaterials, CharacterVisual};
use bevy::{
    asset::{AssetId, AssetPath, embedded_asset, embedded_path},
    mesh::{MeshTag, MeshVertexBufferLayoutRef},
    pbr::{
        ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
        MaterialPlugin,
    },
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};
use std::collections::HashMap;

type ActorMaterial = ExtendedMaterial<StandardMaterial, ActorColorExtension>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
struct ActorColorExtension {}

impl MaterialExtension for ActorColorExtension {
    fn prepass_vertex_shader() -> ShaderRef {
        AssetPath::from(format!(
            "embedded://{}",
            embedded_path!("actor_motion.wesl").display()
        ))
        .into()
    }

    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let pose = crate::afterglow::PREVIOUS_POSE;
        if layout.0.contains(pose)
            && descriptor
                .vertex
                .shader_defs
                .contains(&"MOTION_VECTOR_PREPASS".into())
        {
            let extra = layout.0.get_layout(&[pose.at_shader_location(8)])?;
            bevy::log::info_once!(
                "Afterglow motion: previous animated vertex positions bound to velocity prepass"
            );
            descriptor.vertex.buffers[0]
                .attributes
                .extend(extra.attributes);
            descriptor
                .vertex
                .shader_defs
                .push("ACTOR_PREVIOUS_POSE".into());
        }
        Ok(())
    }

    fn prepass_fragment_shader() -> ShaderRef {
        AssetPath::from(format!(
            "embedded://{}",
            embedded_path!("actor_prepass.wesl").display()
        ))
        .into()
    }

    fn fragment_shader() -> ShaderRef {
        AssetPath::from(format!(
            "embedded://{}",
            embedded_path!("actor_draw_rgb.wesl").display()
        ))
        .into()
    }
}

#[derive(Component)]
pub(super) struct SourceBank(Handle<StandardMaterial>);

#[derive(Resource, Default)]
struct ActorBanks(HashMap<AssetId<StandardMaterial>, Handle<ActorMaterial>>);

/// The city and the actors both load this shader as soon as their material
/// plugin is added. Register it before either one asks the asset server.
pub(crate) struct SurfacePrepassPlugin;

impl Plugin for SurfacePrepassPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "actor_prepass.wesl");
        
    }
}

pub(crate) struct ActorRgbPlugin;

impl Plugin for ActorRgbPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<SurfacePrepassPlugin>() {
            app.add_plugins(SurfacePrepassPlugin);
        }
        embedded_asset!(app, "actor_draw_rgb.wesl");
        embedded_asset!(app, "actor_motion.wesl");
        
        crate::remaster_rendering::surface_audit::watch::<ActorMaterial>(app, "actors", |m| {
            &m.base
        });
        app.add_plugins(MaterialPlugin::<ActorMaterial>::default())
            .init_resource::<ActorBanks>()
            .add_systems(
                PostUpdate,
                bind.in_set(crate::remaster_rendering::SurfacePass::Project)
                    .run_if(crate::stage_render_binding::ordinary_projection_active),
            );
    }
}

fn tag(lighting: Option<[i8; 3]>, initial: [i8; 3]) -> MeshTag {
    let [r, g, b] = lighting.unwrap_or(initial);
    MeshTag::with_type::<SourceBank>(u32::from_le_bytes([r as u8, g as u8, b as u8, 1]))
}

#[derive(bevy::ecs::query::QueryData)]
struct ActorDraw {
    entity: Entity,
    player: Has<crate::game::Player>,
    source: Option<&'static SourceBank>,
    standard: Option<&'static MeshMaterial3d<StandardMaterial>>,
    projected: Option<&'static MeshMaterial3d<ActorMaterial>>,
    tag: Option<&'static MeshTag>,
    region: Option<&'static crate::game::actor_region_trigger::ActorRegionState>,
}

fn bind(
    mut commands: Commands,
    rendering: Option<Res<crate::remaster_rendering::RemasterRenderingSettings>>,
    stage: Option<Res<crate::content::StageBlueprint>>,
    generation: Option<Res<CharacterMaterials>>,
    standards: Res<Assets<StandardMaterial>>,
    mut materials: ResMut<Assets<ActorMaterial>>,
    mut banks: ResMut<ActorBanks>,
    mut last_atlas: Local<Option<(bool, bool)>>,
    actors: Query<ActorDraw, With<CharacterVisual>>,
) {
    let (Some(generation), Some(variant)) = (
        generation,
        stage.and_then(|stage| stage.stage_id.campaign_index()),
    ) else {
        return;
    };
    let initial = [fighting_force_pc_core::pc_stage_actor_color::initial_rgb_for_stage_variant(
        variant as i32,
    ) as i8; 3];
    // The character asset generation is the bank owner even if no actor is
    // using a bank this frame. Rebinding retires old textures and projections.
    banks.0.retain(|id, handle| {
        if generation
            .owned_materials
            .iter()
            .any(|bank| bank.id() == *id)
        {
            true
        } else {
            materials.remove(handle.id());
            false
        }
    });
    // A mip chain or sampler change can replace a texture view without
    // changing the Bevy handle held by a projected actor's bind group.
    let atlas = rendering.as_ref().map_or((false, false), |r|
        (r.modern_raster && r.hd_textures, r.anisotropic_atlases));
    let refresh = last_atlas.replace(atlas).is_some_and(|old| old != atlas);
    for source in &generation.owned_materials {
        let Some(base) = standards.get(source) else {
            continue;
        };
        let projected = banks.0.entry(source.id()).or_insert_with(|| {
            materials.add(ActorMaterial {
                base: base.clone(),
                extension: ActorColorExtension {},
            })
        });
        // These are the fields RemasterRendering mutates on ordinary banks.
        // Asset changes are emitted only on a real mode/settings transition.
        if materials
            .get(&*projected)
            .is_some_and(|current| refresh || crate::remaster_rendering::response_changed(&current.base, base))
        {
            materials.get_mut(&*projected).unwrap().base = base.clone();
        }
    }
    for actor in &actors {
        let Some(source) = actor
            .standard
            .map(|material| &material.0)
            .or_else(|| actor.source.map(|bank| &bank.0))
        else {
            continue;
        };
        let Some(material) = banks.0.get(&source.id()) else {
            continue;
        };
        let mut color = tag(actor.region.and_then(|region| region.lighting), initial);
        // The low three bytes and bit 24 belong to the PC color projection.
        if rendering.as_ref().is_some_and(|r| r.stylized()) {
            color.value |= 1 << 25;
            // The normal prepass uses bit 26 to protect visible player pixels.
            if actor.player {
                color.value |= 1 << 26;
            }
        }
        let mut entity = commands.entity(actor.entity);
        if actor.tag.is_none_or(|old| old.value != color.value) {
            entity.insert(color);
        }
        if actor.projected.is_none_or(|old| old.0 != *material) || actor.standard.is_some() {
            entity
                .remove::<MeshMaterial3d<StandardMaterial>>()
                .insert((SourceBank(source.clone()), MeshMaterial3d(material.clone())));
        }
    }
}

pub(super) fn remove_projection(entity: &mut EntityCommands) {
    entity.remove::<(SourceBank, MeshMaterial3d<ActorMaterial>, MeshTag)>();
}



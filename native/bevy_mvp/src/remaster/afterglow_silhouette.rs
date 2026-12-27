//! Show the player's current pose through intervening scenery. The normal
//! camera, hidden enemies and the gameplay mesh remain untouched.
use super::RemasterRenderingSettings;
use crate::{
    character_visual::CharacterVisual, game::Player,
    stage_render_binding::ordinary_projection_active,
};
use bevy::{
    asset::{AssetPath, embedded_asset, embedded_path},
    camera::visibility::RenderLayers,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, CompareFunction, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
    transform::TransformSystems,
};

pub(super) struct SilhouettePlugin;

impl Plugin for SilhouettePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "afterglow_silhouette.wesl");
        app.add_plugins(MaterialPlugin::<ScreenInk>::default())
            .add_systems(
                PostUpdate,
                ordinary_projection_active
                    .pipe(attach)
                    .before(TransformSystems::Propagate),
            );
    }
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
struct ScreenInk {}

impl Material for ScreenInk {
    fn fragment_shader() -> ShaderRef {
        AssetPath::from(format!(
            "embedded://{}",
            embedded_path!("afterglow_silhouette.wesl").display()
        ))
        .into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        // Reverse Z. This transparent pass draws only when a closer opaque
        // surface has already won the depth test.
        if let Some(depth) = descriptor.depth_stencil.as_mut() {
            depth.depth_compare = Some(CompareFunction::Less);
            depth.depth_write_enabled = Some(false);
        }
        Ok(())
    }
}

#[derive(Component)]
struct PlayerPrint;

type Hero = (With<Player>, With<CharacterVisual>);

fn attach(
    In(ordinary): In<bool>,
    mut commands: Commands,
    settings: Res<RemasterRenderingSettings>,
    mut ink: Local<Option<Handle<ScreenInk>>>,
    mut materials: ResMut<Assets<ScreenInk>>,
    players: Query<(Entity, &Mesh3d, Option<&RenderLayers>), Hero>,
    mut prints: Query<(Entity, &ChildOf, &mut Mesh3d), (With<PlayerPrint>, Without<Player>)>,
) {
    let enabled = ordinary && settings.stylized();
    for (id, parent, mut mesh) in &mut prints {
        if enabled && let Ok((_, original, _)) = players.get(parent.parent()) {
            mesh.set_if_neq(original.clone());
        } else {
            commands.entity(id).try_despawn();
        }
    }
    if !enabled {
        return;
    }
    for (player, mesh, layers) in &players {
        if prints.iter().any(|(_, owner, _)| owner.parent() == player) {
            continue;
        }
        let material = ink.get_or_insert_with(|| materials.add(ScreenInk::default()));
        commands.spawn((
            PlayerPrint,
            ChildOf(player),
            mesh.clone(),
            MeshMaterial3d(material.clone()),
            Transform::IDENTITY,
            Visibility::Inherited,
            layers.cloned().unwrap_or_default(),
        ));
    }
}

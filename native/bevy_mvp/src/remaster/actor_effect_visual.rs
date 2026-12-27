//! Original actor contact shadows and SPECIAL0 weapon/movement ribbons.
//! PC 00443a20 submits these after the actor; authored ADT callbacks start
//! the ribbon and 0044a6f0 advances its 18 vertex rows once per game tick.
use super::*;
use crate::{
    camera_heading::CameraHeading,
    game::{GamePhase, Player},
    player_life::PlayerLives,
};
use fighting_force_pc_core::{
    pc_mod_faces::{ModGeometry, decode_mod},
    pc_special_transform_motion,
    pc_transform_reset::{RESET_BYTES, reset_transform_rows},
};

pub(super) struct ActorEffectAssets {
    shadow: ModGeometry,
    special: ModGeometry,
    descriptors: Vec<pc_character_texture_pages::Descriptor>,
    pixels: Vec<u8>,
    callback_modes: HashMap<String, i16>,
}
impl ActorEffectAssets {
    pub(super) fn callback_mode(&self, clip: &str) -> Option<i16> {
        self.callback_modes.get(clip).copied()
    }
    pub fn load(
        repository: &AssetRepository,
        stage: &StageId,
        exe: &[u8],
        clips: &[pc_assets::AnimationClip],
    ) -> Result<Self, String> {
        let load = |name| -> Result<ModGeometry, String> {
            let source = repository.read_record(&stage.models_wad(), name)?;
            decode_mod(&source.region[..source.declared_len], 0).map_err(str::to_owned)
        };
        let pdt = repository.read_record(&stage.stage_wad(), "FXSPRITE.PDT")?;
        let mut pages = TexturePages::default();
        pages.append_normal_group(&pdt.region[..pdt.declared_len], false)?;
        let mut pixels = vec![0; 1024 * 1024 * 4];
        for page in 0..14 {
            let source = pages
                .source_page(page)
                .ok_or("missing actor-effect texture page")?;
            for (index, &word) in source.iter().enumerate() {
                let x = page % 4 * 256 + index % 256;
                let y = page / 4 * 256 + index / 256;
                let out = (y * 1024 + x) * 4;
                pixels[out..out + 4].copy_from_slice(&pc_assets::pc_rgb555_rgba(word));
                pixels[out + 3] = if word == 0 { 0 } else { 255 };
            }
        }
        let mut callback_modes = HashMap::new();
        for binding in pc_actor_animation::bind_pc_slots(exe, clips)? {
            let slot = i32::from(binding.slot);
            if fighting_force_pc_core::pc_attack_frame_callback::unarmed_attack_callback_slot(slot)
                || fighting_force_pc_core::pc_attack_frame_callback::generic_swoosh_callback_slot(
                    slot,
                )
                || matches!(slot, 0x9e | 0x27 | 0x21)
            {
                callback_modes.insert(
                    clips[binding.clip_index].name.clone(),
                    if slot == 0x21 { 1 } else { 2 },
                );
            }
        }
        Ok(Self {
            shadow: load("SHADOW.MOD")?,
            special: load("SPECIAL0.MOD")?,
            descriptors: pages.descriptors,
            pixels,
            callback_modes,
        })
    }
    fn mesh(&self, geometry: &ModGeometry, positions: Option<&[[i16; 3]]>) -> Mesh {
        let vertices = positions.unwrap_or(&geometry.vertices);
        let mut xyz = Vec::new();
        let mut uv = Vec::new();
        for face in geometry.faces.iter().filter(|face| !face.line) {
            let d = &self.descriptors[face.descriptor_index as usize];
            let [left, right, top, bottom] = d.bounds;
            let px = f32::from(d.page % 4);
            let py = f32::from(d.page / 4);
            let corners = [
                [(px + left) / 4.0, (py + top) / 4.0],
                [(px + right) / 4.0, (py + top) / 4.0],
                [(px + right) / 4.0, (py + bottom) / 4.0],
                [(px + left) / 4.0, (py + bottom) / 4.0],
            ];
            for triangle in [[0, 1, 2], [0, 2, 3]] {
                for corner in triangle {
                    let v = vertices[face.indices[corner] as usize];
                    // Same PC MOD -> Bevy axes as ordinary held/stage models.
                    xyz.push(if positions.is_some() {
                        // SPECIAL rows are already world displacement vectors;
                        // unlike stage MODs there is no source X half-turn.
                        [
                            f32::from(v[0]) * WORLD_SCALE,
                            -f32::from(v[1]) * WORLD_SCALE,
                            f32::from(v[2]) * WORLD_SCALE,
                        ]
                    } else {
                        [
                            f32::from(v[0]) * WORLD_SCALE,
                            f32::from(v[1]) * WORLD_SCALE,
                            -f32::from(v[2]) * WORLD_SCALE,
                        ]
                    });
                    uv.push(corners[corner]);
                }
            }
        }
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, xyz);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
        mesh.compute_flat_normals();
        mesh
    }
}
#[derive(Component)]
struct ActorShadow(Entity);
#[derive(Component)]
struct PlayerTrail;
#[derive(Resource)]
struct EffectHandles {
    revision:Option<crate::player_content::ContentRevision>,
    image:Handle<Image>,
    shadow: Handle<Mesh>,
    shadow_material: Handle<StandardMaterial>,
    trail_material: Handle<StandardMaterial>,
}
// Historical ribbon fixture only; the live owner is ActionTrails.



pub(super) fn install(app: &mut App) {
    // direct_player owns source44F5CB sampling and source41A590 event starts
    // for the selected fighter. A presentation sampler must not start a
    // second Hawk ribbon before that owner runs on the same tick.
    app.add_plugins(crate::action_trails::ActionTrailPlugin)
        .add_systems(Startup, setup)
        .add_systems(Update,rebind_effect_handles.run_if(crate::stage_render_binding::ordinary_projection_active).before(super::animate_characters).before(crate::action_trails::present_action_trails))
        .add_systems(
            Update,
            sync_shadows
                .after(super::smooth_characters)
                .after(super::animate_bikes)
                .after(super::sync_corpse_visibility)
                .after(crate::stage41_host::sync_player_visibility)
                .run_if(crate::stage_render_binding::ordinary_projection_active),
        );
}
fn build_effect_handles(
    art: &CharacterAssets,
    revision: Option<crate::player_content::ContentRevision>,
    images: &mut Assets<Image>,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) -> (EffectHandles, crate::action_trails::ActionTrailRenderAssets) {
    let fx = &art.actor_effects;
    let image = images.add(Image::new(
        Extent3d {
            width: 1024,
            height: 1024,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        fx.pixels.clone(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    ));
    let material = |alpha| StandardMaterial {
        base_color: Color::srgba(1., 1., 1., alpha),
        base_color_texture: Some(image.clone()),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        cull_mode: None,
        depth_bias: 1.,
        ..default()
    };
    let trail_material = materials.add(material(80. / 255.));
    let shadow_material = materials.add(material(100. / 255.));
    let vertex_rows = fx
        .special
        .faces
        .iter()
        .filter(|face| !face.line)
        .flat_map(|face| [0, 1, 2, 0, 2, 3].map(|corner| usize::from(face.indices[corner])))
        .collect();
    let trail_assets = crate::action_trails::ActionTrailRenderAssets {
        template: fx.mesh(&fx.special, None),
        vertex_rows,
        material: trail_material.clone(),
    };
    let handles = EffectHandles {
        revision,
        image,
        shadow: meshes.add(fx.mesh(&fx.shadow, None)),
        shadow_material,
        trail_material,
    };
    (handles, trail_assets)
}
fn setup(
    mut commands: Commands,
    art: Res<CharacterAssets>,
    loaded: Option<Res<crate::player_content::LoadedPlayerContent>>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (handles, trails) = build_effect_handles(
        &art,
        loaded.as_ref().map(|c| c.revision()),
        &mut images,
        &mut meshes,
        &mut materials,
    );
    commands.insert_resource(handles);
    commands.insert_resource(trails);
}
///Only the render generation changes. Canonical ActionTrails and the legacy
///trail sampler retain their actual state through CPU snapshot restoration.
fn rebind_effect_handles(
    mut commands: Commands,
    art: Res<CharacterAssets>,
    loaded: Option<Res<crate::player_content::LoadedPlayerContent>>,
    current: Option<Res<EffectHandles>>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    projections: Query<(Entity, &Mesh3d), Or<(With<ActorShadow>, With<PlayerTrail>)>>,
) {
    let Some(loaded) = loaded else { return };
    let revision = Some(loaded.revision());
    if current.as_ref().is_some_and(|c| c.revision == revision) {
        return;
    }
    let (handles, trails) =
        build_effect_handles(&art, revision, &mut images, &mut meshes, &mut materials);
    if let Some(old) = current {
        meshes.remove(old.shadow.id());
        materials.remove(old.shadow_material.id());
        materials.remove(old.trail_material.id());
        images.remove(old.image.id());
    }
    for (entity, mesh) in &projections {
        meshes.remove(mesh.0.id());
        commands.entity(entity).despawn();
    }
    commands.insert_resource(handles);
    commands.insert_resource(trails);
}

// 00443a20 always projects SHADOW.MOD onto Y=0. With real cast shadows the
// quad is useful as a landing cue only. Match the two contact falloffs in
// afterglow.wgsl::contact, using the lowest point of the displayed pose.
// A jump can be entirely in the ADT mesh, with no change to actor elevation.
fn landing_alpha(mesh: &Mesh, pose: &Transform) -> f32 {
    const TIGHT_END: f32 = 0.19;
    const SOFT_END: f32 = 0.51;
    const AIRBORNE_ALPHA: f32 = 35. / 255.;
    let Some(bevy::mesh::VertexAttributeValues::Float32x3(points)) =
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return 0.;
    };
    let up = (pose.rotation.inverse() * Vec3::Y) * pose.scale;
    let mut clearance = f32::INFINITY;
    for &point in points {
        let height = up.dot(Vec3::from(point)) + pose.translation.y;
        if height <= TIGHT_END {
            return 0.;
        }
        clearance = clearance.min(height);
    }
    if !clearance.is_finite() {
        return 0.;
    }
    let t = ((clearance - TIGHT_END) / (SOFT_END - TIGHT_END)).min(1.);
    AIRBORNE_ALPHA * t * t * (3. - 2. * t)
}

// Keep the PC material immutable. A fighter only needs a separate material
// once they leave the floor. Their landing must not dim another player's cue.
fn landing_material(
    materials: &mut Assets<StandardMaterial>,
    source: &Handle<StandardMaterial>,
    current: &Handle<StandardMaterial>,
    alpha: f32,
) -> Handle<StandardMaterial> {
    if current != source
        && let Some(mut cue) = materials.get_mut(current)
    {
        if cue.base_color.alpha() != alpha {
            cue.base_color.set_alpha(alpha);
        }
        return current.clone();
    }
    let Some(mut cue) = materials.get(source).cloned() else {
        return source.clone();
    };
    cue.base_color.set_alpha(alpha);
    materials.add(cue)
}

#[derive(bevy::ecs::query::QueryData)]
struct ShadowOwner {
    actor: Entity,
    body: &'static Body,
    fighter: Option<&'static Fighter>,
    player: Has<Player>,
    slot: Option<&'static ActorSlot>,
    visibility: Option<&'static Visibility>,
    id: &'static CharacterId,
    brain: Option<&'static EnemyBrain>,
    pose: Option<&'static SimulationPose>,
    drop: Option<&'static Stage13Drop>,
    scripted: Option<&'static ScriptedActorPlayback>,
    elevation: Option<&'static crate::actor_elevation::ActorElevation>,
    reaction: Option<&'static EnemyReaction>,
    bike: Option<&'static BikeActor>,
    rendered: Option<(&'static Mesh3d, &'static Transform)>,
}

fn sync_shadows(
    mut commands: Commands,
    handles: Res<EffectHandles>,
    lives: Res<PlayerLives>,
    art: Res<CharacterAssets>,
    settings: Option<Res<crate::remaster_rendering::RemasterRenderingSettings>>,
    meshes: Res<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    actors: Query<ShadowOwner, Without<ActorShadow>>,
    mut shadows: Query<(
        Entity,
        &ActorShadow,
        &mut Transform,
        &mut Visibility,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
    mut existing: Local<HashMap<Entity, Entity>>,
) {
    let dynamic = settings.is_some_and(|s| s.dynamic_shadows());
    existing.extend(shadows.iter().map(|(e, owner, ..)| (owner.0, e)));
    for owner in &actors {
        let actor = owner.actor;
        let previous = existing.remove(&actor);
        let hidden = owner.visibility == Some(&Visibility::Hidden)
            || owner.player
                && owner
                    .slot
                    .and_then(|slot| crate::game::PlayerSlot::new(slot.0).ok())
                    .is_some_and(|slot| lives.get(slot).actor_removed());
        let source = shadow_transform(
            &art,
            owner.body,
            owner.fighter,
            owner.player,
            *owner.id,
            owner.brain,
            owner.pose,
            owner.drop,
            owner.scripted,
            owner.elevation,
            owner.reaction,
            owner.bike,
        );
        let Some(transform) = source.filter(|_| !hidden) else {
            if let Some(entity) = previous
                && let Ok((_, _, _, mut visibility, _)) = shadows.get_mut(entity)
            {
                visibility.set_if_neq(Visibility::Hidden);
            }
            continue;
        };

        let alpha = if dynamic {
            owner
                .rendered
                .and_then(|(mesh, pose)| Some(landing_alpha(meshes.get(&mesh.0)?, pose)))
                .unwrap_or(0.)
        } else {
            100. / 255.
        };
        let visible = if alpha > 0. {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let material = |current: &Handle<StandardMaterial>,
                        materials: &mut Assets<StandardMaterial>| {
            if !dynamic {
                handles.shadow_material.clone()
            } else if alpha > 0. {
                landing_material(materials, &handles.shadow_material, current, alpha)
            } else {
                current.clone()
            }
        };
        if let Some(entity) = previous
            && let Ok((_, _, mut tr, mut visibility, mut mat)) = shadows.get_mut(entity)
        {
            tr.set_if_neq(transform);
            visibility.set_if_neq(visible);
            let handle = material(&mat.0, &mut materials);
            mat.set_if_neq(MeshMaterial3d(handle));
        } else {
            commands.spawn((
                ActorShadow(actor),
                bevy::light::NotShadowCaster,
                bevy::light::NotShadowReceiver,
                Mesh3d(handles.shadow.clone()),
                MeshMaterial3d(material(&handles.shadow_material, &mut materials)),
                transform,
                visible,
            ));
        }
    }
    for (_, orphan) in existing.drain() {
        commands.entity(orphan).despawn();
    }
}

fn shadow_transform(
    art: &CharacterAssets,
    body: &Body,
    fighter: Option<&Fighter>,
    player: bool,
    id: CharacterId,
    brain: Option<&EnemyBrain>,
    pose: Option<&SimulationPose>,
    drop: Option<&Stage13Drop>,
    scripted: Option<&ScriptedActorPlayback>,
    elevation: Option<&crate::actor_elevation::ActorElevation>,
    reaction: Option<&EnemyReaction>,
    bike: Option<&BikeActor>,
) -> Option<Transform> {
    //Kind51 owns kinematics/integrity, not a fabricated combat Fighter.
    //Its source43A20 path still submits the ordinary SHADOW.MOD.
    let mut yaw = if let Some(bike)=bike {
        if id!=CharacterId::Bike || scripted?.source_identity().0!=51 {return None;}
        std::f32::consts::PI-f32::from(bike.motion.heading())*std::f32::consts::TAU/2048.0
    }else{
        let fighter=fighter?;
        fighter.facing.x.atan2(fighter.facing.y)
    };
    let mut scale = 1.0;
    if !player {
        let kind = scripted.map(|a|a.source_identity().0).or_else(||brain.map(|brain|brain.source_type))?;
        let root = scripted.map(|animation|animation.roots()[0]).unwrap_or_else(||pose
            .and_then(|pose| {
                art.clip(id, &pose.clip)
                    .ok()
                    .and_then(|clip| clip.frames.get(pose.frame))
            })
            .map_or(0, |frame| pose.and_then(|pose| pose.vertical_root)
                .unwrap_or(frame.root[0])));
        let y_fixed = if scripted.is_some() {
            elevation?.source_fixed()
        } else {
            let height=reaction.and_then(|r|r.dismounted_height)
                .unwrap_or_else(||drop.map_or(0.0,|drop|drop.height_world()));
            (-height*256.0*65536.0) as i32
        };
        let scale_fixed = y_fixed
            .wrapping_add(root)
            .wrapping_shr(12)
            .wrapping_add(if kind == 0x32 { 0x6000 } else { 0x4000 });
        if scale_fixed <= 0 {
            return None;
        }
        scale = scale_fixed as f32 / 16384.0;
        if matches!(kind, 0x1c | 0x33) {
            yaw += std::f32::consts::FRAC_PI_2;
        }
    }
    Some(
        Transform::from_xyz(body.position.x, 0.002, body.position.y)
            .with_rotation(Quat::from_rotation_y(yaw))
            .with_scale(Vec3::splat(scale)),
    )
}









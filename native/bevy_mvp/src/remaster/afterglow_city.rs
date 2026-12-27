//! Attach art by the supplied PC model record. A placement, its projected
//! mesh and its damage state remain under the stage renderer's ownership.
#[path = "afterglow_sight.rs"]
mod sight;
#[path = "afterglow_trim.rs"]
mod trim;
use super::RemasterRenderingSettings;
use crate::{game::Prop, object_contact::CarBodyPhase};
use bevy::{
    asset::{AssetId, AssetPath, embedded_asset, embedded_path},
    camera::visibility::{RenderLayers, VisibilitySystems},
    light::NotShadowCaster,
    mesh::{MeshTag, MeshVertexBufferLayoutRef},
    pbr::{
        ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
        MaterialPlugin,
    },
    prelude::*,
    render::{
        render_resource::{
            AsBindGroup, BlendComponent, BlendFactor, BlendOperation, RenderPipelineDescriptor,
            SpecializedMeshPipelineError,
        },
        storage::ShaderBuffer,
    },
    shader::ShaderRef,
};
use std::collections::HashMap;
pub(super) use trim::street::Vent;

pub(super) struct CityPlugin;

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Finish {
    Scene = 0,
    Tower = 1,
    Office,
    Police,
    Sedan,
    Concrete,
    Metal = 7,
    Lamp,
    Bollard,
    Van,
    Camera,
    Gate,
    Turnstile,
    Cooler,
    Sconce,
    Display,
    Column,
    BrushedSteel,
    LobbyStone,
    EntryMetal,
    Storefront,
    Parasol,
    Awning,
    Atrium,
    MarbleWall,
    Ground,
    CafeChair,
    FoodCart,
    Bench,
}

#[derive(Component)]
pub(crate) struct SetPiece {
    kind: Finish,
    owner: Option<usize>,
    initial_body: Option<CarBodyPhase>,
}

impl SetPiece {
    pub(super) fn scenery() -> Self {
        Self {
            kind: Finish::Scene,
            owner: None,
            initial_body: None,
        }
    }

    pub(crate) fn ground() -> Self {
        Self {
            kind: Finish::Ground,
            owner: None,
            initial_body: None,
        }
    }

    fn vehicle(&self) -> bool {
        matches!(self.kind, Finish::Police | Finish::Sedan | Finish::Van)
    }

    pub(super) fn casts_underbody_shade(&self) -> bool {
        self.vehicle()
    }

    pub(crate) fn attach_common(entity: &mut EntityCommands, model: i32, owner: Option<usize>) {
        if let Some(row) = fighting_force_pc_core::pc_stage11_scene_catalog::opening_models()
            .ok()
            .and_then(|models| models.iter().find(|row| row.0 == model))
        {
            Self::attach_record(entity, row.1, owner)
        }
    }
    pub(crate) fn attach_record(
        entity: &mut EntityCommands,
        record: &'static str,
        owner: Option<usize>,
    ) {
        let kind = match record {
            "BUILD1.MOD" | "BUILD2.MOD" | "BUILD3.MOD" | "BUILD4.MOD" | "BUILD5.MOD" => {
                Finish::Tower
            }
            "HQ1.MOD" | "HQ2.MOD" | "HQ3.MOD" => Finish::Office,
            "PCARBOD1.MOD" | "PCARBOD2.MOD" | "PCARBOD3.MOD" => Finish::Police,
            "CAR1BOD1.MOD" | "CAR1BOD2.MOD" | "CAR1BOD3.MOD" => Finish::Sedan,
            "STG1WALL.MOD" => Finish::Concrete,
            "TREE.MOD" | "TREE2.MOD" | "BUSH.MOD" | "STG1BUSH.MOD" => {
                entity.insert(super::Planting(record));
                return;
            }
            "STG1GATE.MOD" | "STG1GTE2.MOD" | "STG1GTE3.MOD" | "STG1GTE4.MOD" | "STG1GTE5.MOD"
            | "STG1GTE6.MOD" | "STG1GTE7.MOD" => Finish::Gate,
            "STG1BAR.MOD" | "PRKFENCE.MOD" => Finish::Metal,
            "LAMP.MOD" | "LAMP2.MOD" => Finish::Lamp,
            "PARKLAMP.MOD" => Finish::Bollard,
            "VAN2BOD.MOD" | "VAN1BOD2.MOD" => Finish::Van,
            "VAN1WHLS.MOD" => {
                entity.insert(super::wheels::VanAxles);
                return;
            }
            "SECURCAM.MOD" => Finish::Camera,
            "TURNSTLE.MOD" | "TURNSTL2.MOD" | "TURNSTLX.MOD" => Finish::Turnstile,
            "DRNKMCH2.MOD" => Finish::Cooler,
            "HALL12.MOD" => Finish::LobbyStone,
            "12GATE1.MOD" | "12GATE2.MOD" | "12GATE5.MOD" | "12GATE6.MOD" | "DOOR.MOD"
            | "12DOOR1.MOD" => Finish::EntryMetal,
            "1GEKO1.MOD" | "1GEKO2.MOD" | "1REVARD.MOD" | "1REVARD1.MOD" | "1MUSICX1.MOD"
            | "1TVZONE.MOD" | "1TVZONE1.MOD" | "1PIZZA.MOD" | "1PIZZA1.MOD" | "1NUKUT.MOD"
            | "1VENNET1.MOD" => Finish::Storefront,
            "CAFETABL.MOD" => Finish::Parasol,
            "CAFESEAT.MOD" => Finish::CafeChair,
            "HDOGSTND.MOD" => Finish::FoodCart,
            "BENCH1.MOD" => Finish::Bench,
            "CANOPY.MOD" | "CANOPY1.MOD" => Finish::Awning,
            "MALL01.MOD" | "MALL02M.MOD" | "MALL02A.MOD" | "MALL03.MOD" | "MALL04L.MOD"
            | "BACKWALL.MOD" | "SUBMAINL.MOD" | "SUBMAINR.MOD" => Finish::Atrium,
            "CORRIDOR.MOD" => Finish::MarbleWall,
            "INFOSCRN.MOD" | "MONITOR.MOD" => Finish::Display,
            "WALLAMP.MOD" | "WALLAMP1.MOD" | "WALLAMP2.MOD" | "WALLAMP3.MOD" => Finish::Sconce,
            "WALLTV1.MOD" | "WALLTV2.MOD" | "INFOTV1.MOD" | "INFOTV2.MOD" => Finish::Display,
            "PILLAR.MOD" => Finish::Column,
            "METGATE1.MOD" | "METGATE2.MOD" | "METGATE3.MOD" | "METGATE4.MOD" | "METGATE5.MOD"
            | "SUBRAIL1.MOD" | "DRNKFNTN.MOD" => Finish::BrushedSteel,
            _ => Finish::Scene,
        };
        let initial_body = match record {
            "PCARBOD1.MOD" | "CAR1BOD1.MOD" => Some(CarBodyPhase::Intact),
            "PCARBOD2.MOD" | "CAR1BOD2.MOD" => Some(CarBodyPhase::Dented),
            "PCARBOD3.MOD" | "CAR1BOD3.MOD" => Some(CarBodyPhase::Open),
            _ => None,
        };
        entity.insert(Self {
            kind,
            owner,
            initial_body,
        });
    }
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
#[bind_group_data(SceneryPass)]
struct CityExtension {
    #[storage(100, read_only)]
    street: Handle<ShaderBuffer>,
    cutaway: bool,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum SceneryPass {
    Surface,
    Cutaway,
}

impl From<&CityExtension> for SceneryPass {
    fn from(value: &CityExtension) -> Self {
        if value.cutaway {
            Self::Cutaway
        } else {
            Self::Surface
        }
    }
}

type CityMaterial = ExtendedMaterial<StandardMaterial, CityExtension>;

impl MaterialExtension for CityExtension {
    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(pass) = &mut descriptor.fragment {
            pass.shader_defs.push("CITY_SIGHT".into());
            if key.bind_group_data == SceneryPass::Cutaway {
                // Keep the nearest edge over the inside of thick walls.
                // The scene is RGBA16F. Positive alpha on solid draws holds
                // material data. In the feather only, retain opacity as
                // negative alpha so the rain pass can attenuate the road
                // behind the wall instead of reflecting on top of it.
                if let Some(depth) = &mut descriptor.depth_stencil {
                    depth.depth_write_enabled = Some(true);
                }
                if let Some(Some(color)) = pass.targets.first_mut()
                    && let Some(blend) = &mut color.blend
                {
                    blend.alpha = BlendComponent {
                        src_factor: BlendFactor::One,
                        dst_factor: BlendFactor::Zero,
                        operation: BlendOperation::ReverseSubtract,
                    };
                }
            }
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
            embedded_path!("city.wesl").display()
        ))
        .into()
    }
}

#[derive(Component)]
struct Styled {
    draw: Entity,
    mesh: AssetId<Mesh>,
    source: AssetId<StandardMaterial>,
    layers: Option<RenderLayers>,
    tag: u32,
}

// Distinct hues also drive the post-process lens response.
#[derive(Component, Clone, Copy)]
pub(super) enum Lamp {
    Red,
    Blue,
    Sodium,
    Porcelain,
    Security,
    Lobby,
    Backlight,
    Guide,
    Skylight,
    Brass,
    Awning,
    Exit,
}

impl Lamp {
    fn settings(self) -> (Color, f32, f32, f32) {
        match self {
            Self::Red => (Color::srgb(1.0, 0.04, 0.11), 45_000., 3.6, 0.24),
            Self::Blue => (Color::srgb(0.035, 0.43, 1.0), 68_000., 3.6, 0.24),
            Self::Sodium => (Color::srgb(1.0, 0.70, 0.37), 168_000., 8.0, 0.45),
            Self::Porcelain => (Color::srgb(0.40, 0.85, 1.0), 5_000., 1.65, 0.14),
            Self::Security => (Color::srgb(1.0, 0.125, 0.045), 3_000., 1.5, 0.11),
            Self::Lobby => (Color::srgb(1.0, 0.65, 0.26), 51_000., 5.25, 0.51),
            Self::Backlight => (Color::srgb(0.14, 0.76, 1.0), 9_000., 2.35, 0.35),
            Self::Guide => (Color::srgb(0.04, 1.0, 0.79), 4_650., 1.32, 0.17),
            Self::Skylight => (Color::srgb(0.31, 0.62, 1.0), 128_000., 6., 0.70),
            Self::Brass => (Color::srgb(1.0, 0.59, 0.25), 106_000., 5.2, 0.53),
            Self::Awning => (Color::srgb(1.0, 0.60, 0.27), 18_000., 2.75, 0.35),
            Self::Exit => (Color::srgb(0.035, 0.74, 1.0), 46_000., 3.6, 0.38),
        }
    }

    fn scale(self, seconds: f32) -> f32 {
        let rotor = (seconds * 4.7).cos();
        match self {
            Self::Red => 0.12 + 0.88 * (0.5 + 0.5 * rotor).powi(3),
            Self::Blue => 0.12 + 0.88 * (0.5 - 0.5 * rotor).powi(3),
            _ => 1.0,
        }
    }

    pub(super) fn signal(self, seconds: f32) -> Option<f32> {
        Some(match self {
            Self::Red => self.scale(seconds),
            Self::Blue => -self.scale(seconds),
            Self::Sodium => 2.,
            Self::Porcelain => 3.,
            Self::Security => 4.,
            Self::Lobby => 5.,
            Self::Backlight
            | Self::Guide
            | Self::Skylight
            | Self::Brass
            | Self::Awning
            | Self::Exit => return None,
        })
    }
}

impl Plugin for CityPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<crate::character_visual::SurfacePrepassPlugin>() {
            app.add_plugins(crate::character_visual::SurfacePrepassPlugin);
        }
        sight::install(app);
        embedded_asset!(app, "city.wesl");
        
        crate::remaster_rendering::surface_audit::watch::<CityMaterial>(app, "city", |m| &m.base);
        app.add_plugins(MaterialPlugin::<CityMaterial>::default())
            .add_systems(
                PostUpdate,
                (
                    finish_surfaces,
                    trim::attach,
                    trim::street::dress,
                    trim::street::wind,
                    sight::prepare,
                    pulse,
                )
                    .chain()
                    .in_set(crate::remaster_rendering::SurfacePass::Project)
                    .before(TransformSystems::Propagate)
                    .before(VisibilitySystems::VisibilityPropagate),
            );
    }
}

fn pulse(time: Res<Time>, mut lights: Query<(&Lamp, &mut PointLight)>) {
    for (lamp, mut light) in &mut lights {
        let strength = lamp.settings().1 * lamp.scale(time.elapsed_secs());
        if light.intensity != strength {
            light.intensity = strength;
        }
    }
}

fn fixtures(kind: Finish) -> &'static [(Lamp, [f32; 3])] {
    // Local anchors in MOD space, not positions scripted into a map.
    // PCARBOD side rectangles are 110 wide at y=159..182, z=-11..37.
    // LAMP heads span z=247..503. PARKLAMP has a glass section at y=65..130.
    match kind {
        Finish::Police => &[
            (Lamp::Red, [-59., 181., 12.]),
            (Lamp::Blue, [59., 181., 12.]),
        ],
        Finish::Lamp => &[
            (Lamp::Sodium, [0., 1142., -375.]),
            (Lamp::Sodium, [0., 1142., 375.]),
        ],
        Finish::Bollard => &[(Lamp::Porcelain, [0., 104., 0.])],
        // The camera housing starts at 503 above the post. The office
        // canopy sits between the two portal jambs at -495 and 624.
        Finish::Camera => &[(Lamp::Security, [0., 520., 78.])],
        Finish::Office => &[
            (Lamp::Lobby, [-465., 336., -2116.]),
            (Lamp::Lobby, [594., 336., -2116.]),
        ],
        // TURNSTLE mast has its cap at 191, the card reader at 145..162.
        // DRNKMCH2 reaches 289, PILLAR has a cornice at 791.
        Finish::Turnstile => &[(Lamp::Guide, [29., 159., 0.])],
        Finish::Cooler => &[(Lamp::Backlight, [0., 207., 0.])],
        Finish::Sconce => &[(Lamp::Lobby, [0., 0., 0.])],
        Finish::Display => &[(Lamp::Backlight, [0., 0., 0.])],
        Finish::Column => &[(Lamp::Skylight, [0., 694., 0.])],
        // HALL12 side bays at x = +/- 1023, rear wall at -744 and a
        // narrower bank of elevators at 2591. Hang lamps below the
        // second tier (y=692), facing the floor rather than the walls.
        Finish::LobbyStone => &[
            (Lamp::Exit, [-700., 469., -600.]),
            (Lamp::Exit, [700., 469., -600.]),
            (Lamp::Brass, [-725., 555., 571.]),
            (Lamp::Brass, [725., 555., 571.]),
            (Lamp::Exit, [-820., 510., 1632.]),
            (Lamp::Exit, [820., 510., 1632.]),
            (Lamp::Brass, [0., 528., 2250.]),
        ],
        // Shop signs start at 399. CAFETABL's canopy runs from
        // y=241 to 292, while CANOPY has a transom at 398.
        Finish::Storefront => &[(Lamp::Exit, [0., 382., 0.])],
        Finish::Parasol => &[(Lamp::Awning, [0., 224., 0.])],
        Finish::Awning => &[(Lamp::Awning, [0., 372., 0.])],
        _ => &[],
    }
}

// One PC atlas can supply both concrete and a car. Clearcoat enables
// a different Bevy lighting pipeline, so keep their cache entries distinct.
fn city_base(source: &StandardMaterial, coated: bool) -> StandardMaterial {
    let mut base = source.clone();
    if coated {
        base.clearcoat = 0.74;
        base.clearcoat_perceptual_roughness = 0.19;
    }
    base
}

fn finish_surfaces(
    mut commands: Commands,
    settings: Res<RemasterRenderingSettings>,
    props: Query<&Prop>,
    view: Option<Res<sight::StreetView>>,
    originals: Res<Assets<StandardMaterial>>,
    mut materials: ResMut<Assets<CityMaterial>>,
    pieces: Query<
        (
            Entity,
            Option<&SetPiece>,
            Option<&Mesh3d>,
            Option<&MeshMaterial3d<StandardMaterial>>,
            Option<&RenderLayers>,
            Option<&Styled>,
        ),
        Or<(With<SetPiece>, With<Styled>)>,
    >,
    mut cache: Local<HashMap<(AssetId<StandardMaterial>, bool), Handle<CityMaterial>>>,
) {
    // A scene row owns its original mesh, material and visibility. Several
    // PC projection systems require that complete tuple even on a hidden
    // frame. Style a child draw, leaving the row free to swap or retire.
    if !settings.stylized() {
        cache.clear();
    }
    cache.retain(|(id, _), _| originals.contains(*id));
    for (entity, piece, mesh, base, layers, applied) in &pieces {
        let active = piece.zip(mesh).zip(base).filter(|((piece, _), handle)| {
            // Generic rows may include blended effects or unlit signs. Those
            // never write solid foreground depth, so keep their own shader.
            settings.stylized()
                && (piece.kind != Finish::Scene
                    || (settings.scene.clear_view
                        && originals.get(&handle.0).is_some_and(|m| {
                            !m.unlit
                                && matches!(m.alpha_mode, AlphaMode::Opaque | AlphaMode::Mask(_))
                        })))
        });
        let Some(((piece, mesh), base)) = active else {
            if let Some(old) = applied {
                commands.entity(old.draw).try_despawn();
                let mut owner = commands.entity(entity);
                owner.remove::<(Styled, RenderLayers)>();
                if let Some(mask) = &old.layers {
                    owner.insert(mask.clone());
                }
            }
            continue;
        };
        // 0043ceb0 switches the model in-place. An intact body, its dented
        // variant and a fully open wreck must not share one glass finish.
        let body = piece.initial_body.map(|initial| {
            piece
                .owner
                .and_then(|offset| {
                    props
                        .iter()
                        .find(|p| p.source_mpd_offset == offset)?
                        .car_phase
                })
                .unwrap_or(initial)
        });
        let powered = body != Some(CarBodyPhase::Open);
        let damaged = body.is_some_and(|phase| phase != CarBodyPhase::Intact);
        // Share a single normal target with the hero silhouette. Bit 27
        // requests a short local reflection on polished paint and metal.
        let polished = matches!(
            piece.kind,
            Finish::Police
                | Finish::Sedan
                | Finish::Van
                | Finish::Metal
                | Finish::Gate
                | Finish::Turnstile
                | Finish::BrushedSteel
                | Finish::EntryMetal
                | Finish::Storefront
                | Finish::LobbyStone
                | Finish::MarbleWall
                | Finish::Ground
        );
        let tag = piece.kind as u32
            | (u32::from(powered) << 8)
            | (u32::from(damaged) << 9)
            | (u32::from(polished) << 27);
        let source = base.0.id();
        let Some(material) = originals.get(source) else {
            continue;
        };
        let coated = piece.vehicle();
        let projected = cache.entry((source, coated)).or_insert_with(|| {
            materials.add(CityMaterial {
                base: city_base(material, coated),
                extension: CityExtension {
                    street: view.as_deref().map(|v| v.0.clone()).unwrap_or_default(),
                    cutaway: false,
                },
            })
        });
        if originals.is_changed()
            && materials
                .get(&*projected)
                .is_some_and(|m| crate::remaster_rendering::response_changed(&m.base, material))
        {
            materials.get_mut(&*projected).unwrap().base = city_base(material, coated);
        }
        let mut mask = layers.cloned();
        if let Some(previous) = applied {
            if previous.tag == tag && previous.mesh == mesh.0.id() && previous.source == source {
                continue;
            }
            commands.entity(previous.draw).try_despawn();
            mask = previous.layers.clone();
        }
        let draw = commands
            .spawn((
                ChildOf(entity),
                Transform::IDENTITY,
                Visibility::Inherited,
                mask.clone().unwrap_or_default(),
                mesh.clone(),
                MeshMaterial3d(projected.clone()),
                MeshTag::with_type::<SetPiece>(tag),
            ))
            .id();
        commands.entity(entity).insert((
            RenderLayers::none(),
            Styled {
                draw,
                mesh: mesh.0.id(),
                source,
                layers: mask,
                tag,
            },
        ));
        if powered {
            for &(lamp, [x, y, z]) in fixtures(piece.kind) {
                let (color, intensity, range, radius) = lamp.settings();
                commands.spawn((
                    ChildOf(draw),
                    lamp,
                    NotShadowCaster,
                    Transform::from_translation(Vec3::new(x, y, -z) / 256.),
                    PointLight {
                        color,
                        intensity,
                        range,
                        radius,
                        shadow_maps_enabled: false,
                        ..default()
                    },
                ));
            }
        }
    }
}



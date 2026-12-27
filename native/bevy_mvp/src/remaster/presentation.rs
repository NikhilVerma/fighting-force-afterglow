//! Bevy visuals for the independent gameplay runtime.
use super::{
    camera_heading::CameraHeading,
    content::StageBlueprint,
    game::{ActorSlot, Enemy, EnemyBrain, Fighter, GamePhase, HudDisplayedHealth, HudName, Player, StageRun, TargetSelection},
    player_life::PlayerLives,
    game::save_state::QuickSave,
    source_hud::{HeldAmmoHud, HeldItemHud, SourceHudArt, TargetHud, AMMO_HEIGHT, AMMO_Y, GAME_OVER_HEIGHT, HEIGHT as HUD_HEIGHT, WIDTH as HUD_WIDTH},
    game::world_items::{PlayerEquipment, WorldItems},
};
use crate::{
    stage_catalog::{StageId, StageSource},
    stage_scene_mesh,
};
use bevy::{
    asset::RenderAssetUsages,
    ecs::system::SystemParam,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use fighting_force_pc_core::{pc_asset_repository::AssetRepository, pc_assets};

#[path="player_hud_projection.rs"]
pub(crate) mod player_hud_projection;
#[path="hud_life_caption.rs"]
mod hud_life_caption;
#[path = "hud_protection.rs"]
mod hud_protection;
#[path="paired_hud.rs"]
pub(crate) mod paired_hud;

#[derive(Resource)]
pub struct GameArt {
    pub terrain: pc_assets::RgbaSheet,
}

impl GameArt {
    pub fn from_pc(repository: &AssetRepository) -> Result<Self, String> {
        Self::from_stage(repository, &StageId::parse("11")?)
    }

    pub fn from_stage(repository: &AssetRepository, stage: &StageId) -> Result<Self, String> {
        //429D40 expands a fixed65536 indices from the loaded WAD allocation,
        //including short declared PBL records. One capability for every MPD.
        let mut terrain=StageSource::terrain(repository,stage)?;
        //423EA0 negates worldX/Z when selecting MPD cells; Plane3d UV grows
        //positiveX/Z. All stages share this coordinate boundary.
        terrain.pixels=stage_scene_mesh::world_aligned_terrain(&terrain)?;
        Ok(Self{terrain})
    }
}

#[derive(Component)]
pub(super) struct FollowCamera;
#[derive(Component)]
struct Hud;
#[derive(Resource)]
pub(crate) struct SourceHudImage(pub Handle<Image>);
#[derive(Resource)]
pub(crate) struct SourceAmmoImage(pub Handle<Image>);
#[derive(Resource, Default)]
pub(crate) struct SourceAmmoState { pub(crate) last_rendered: Option<HeldAmmoHud> }
#[derive(Resource)]
pub(crate) struct SourceGameOverImage {
    pub image: Handle<Image>,
    visible: bool,
}
#[derive(Resource)]
pub(crate) struct SourceHudState {
    displayed_health: i16,
    //Only an explicitly installed internal paired roster owns this second row.
    secondary_displayed:Option<i16>,
    last_rendered: Option<HudImageKey>,
}

impl SourceHudState {
    pub(crate) fn solo(&self) -> bool {
        self.secondary_displayed.is_none()
    }

    pub(crate) fn letter_layer(
        &self,
        art: &SourceHudArt,
        letters: &mut Vec<crate::source_hud::HudLetter>,
    ) -> Option<Vec<u8>> {
        self.last_rendered.as_ref()?.paint(art, Some(letters)).ok()
    }

    pub(crate) fn new(health: i16) -> Self {
        Self { displayed_health: health, secondary_displayed:None,last_rendered: None }
    }

    pub(crate) fn displayed_health(&self) -> i16 { self.displayed_health }
    pub(crate) fn displayed_health_for(&self,owner:crate::game::PlayerSlot)->Option<i16>{
        if owner==crate::game::PlayerSlot::FIRST{Some(self.displayed_health)}else{self.secondary_displayed}
    }

    ///44A930 refreshes score digits only; retain each source+44 health word.
    pub(crate) fn refresh_score_for(&mut self,owner:crate::game::PlayerSlot)->Result<(),String>{
        if self.displayed_health_for(owner).is_none(){return Err("score HUD owner absent".into())}
        self.last_rendered=None;Ok(())
    }

    pub(crate) fn restore_displayed_health(&mut self, health: i16) {
        self.displayed_health = health;
        self.secondary_displayed=None;
        self.last_rendered = None;
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct HudImageKey {
    character: fighting_force_pc_core::pc_player_character::PcPlayerCharacter,
    health: i16,
    displayed: i16,
    maximum: i16,
    lives: i32,
    score: i32,
    target: Option<TargetHudKey>,
    protection: hud_protection::Indicator,
}

impl HudImageKey {
    fn paint(
        &self,
        art: &SourceHudArt,
        letters: crate::source_hud::Lettering<'_>,
    ) -> Result<Vec<u8>, String> {
        let target = self.target.as_ref().map(|target| TargetHud {
            name: &target.name,
            kind: target.kind,
            health: target.health,
            displayed_health: target.displayed,
            maximum_health: target.maximum,
        });
        let mut pixels = art.player_with_letters(
            self.character, self.health, self.displayed, self.maximum,
            self.lives, self.score, target.as_ref(), letters,
        )?;
        self.protection.paint(&mut pixels, crate::source_hud::HudSide::Primary);
        Ok(pixels)
    }
}

#[derive(SystemParam)]
struct HudEquipment<'w, 's> {
    recovery: hud_protection::HitRecovery<'w>,
    items: Res<'w, WorldItems>,
    player: Query<'w, 's, (Entity,&'static ActorSlot,&'static Fighter, &'static PlayerEquipment, &'static crate::content::CharacterId), With<Player>>,
}

/// The screen player reads the same visible counters a desktop player can
/// enable under Developer. Fixed-key showcase captures leave them off.
#[derive(Resource)]
pub(crate) struct ShowPlaytestOverlay;

#[derive(SystemParam)]
struct HudCanvas<'w> {
    overlay: Option<Res<'w, ShowPlaytestOverlay>>,
    menu: Option<Res<'w, crate::modern_menu::MenuState>>,
    legend: Option<Res<'w, crate::game::InputLegend>>,
    rendering: Option<Res<'w, crate::remaster_rendering::RemasterRenderingSettings>>,
    image: Option<Res<'w, SourceHudImage>>,
    ammo_image: Option<Res<'w, SourceAmmoImage>>,
    game_over: Option<ResMut<'w, SourceGameOverImage>>,
    state: Option<ResMut<'w, SourceHudState>>,
    ammo_state: Option<ResMut<'w, SourceAmmoState>>,
    images: ResMut<'w, Assets<Image>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct TargetHudKey {
    slot: u8,
    name: String,
    kind: i16,
    health: i16,
    displayed: i16,
    maximum: i16,
}

// PC frame-13 viewport uses 510.933 vertical focal pixels for 480 pixels.
pub(crate) const OPENING_VERTICAL_FOV: f32 = 0.878_277_2;

fn source_camera(heading: &CameraHeading) -> Transform {
    source_camera_pose(heading.pose())
}

///Shared projection for gameplay and authored cinematic camera tracks.
pub(crate) fn source_camera_pose(pose: crate::camera_heading::CameraPose) -> Transform {
    // The stage callback and 00404200 provide the absolute camera position
    // and angles. PC 004013f0 gives the view depth row a negative sine X
    // coefficient; the Bevy world reverses source Y.
    let to_metres = |fixed: i32| fixed as f32 / (256.0 * 65536.0);
    let origin = Vec3::new(
        to_metres(pose.offset[0]),
        -to_metres(pose.offset[1]),
        to_metres(pose.offset[2]),
    );
    let yaw = f32::from(pose.yaw) * std::f32::consts::TAU / 65536.0;
    let pitch = f32::from(pose.pitch) * std::f32::consts::TAU / 65536.0;
    let forward = Vec3::new(
        -yaw.sin() * pitch.cos(),
        -pitch.sin(),
        yaw.cos() * pitch.cos(),
    );
    Transform::from_translation(origin)
        .looking_at(origin + forward, Vec3::Y)
        .with_scale(Vec3::new(-1.0, 1.0, 1.0))
}

pub struct GamePresentationPlugin;

impl Plugin for GamePresentationPlugin {
    fn build(&self, app: &mut App) {
        crate::game::pickup_prompt::install(app);
        crate::game::control_feedback::install(app);
        app.add_systems(Startup, (crate::terrain_binding::startup,setup).chain())
            .add_systems(FixedUpdate, step_displayed_health)
            .add_systems(Update, update_hud)
            .add_systems(Update, (follow_player, sync_impact_view).run_if(crate::stage_render_binding::ordinary_projection_active));
    }
}

/// PC004256e0 shifts the projection center during impacts. Bevy's
/// sub-view support expresses that off-axis frustum without moving the
/// gameplay camera or displacing the screen-space HUD.
fn sync_impact_view(
    comfort: Option<Res<crate::user_settings::ImpactComfort>>,
    run: Res<StageRun>,
    mut cameras: Query<&mut Camera, With<FollowCamera>>,
) {
    let shift = comfort.as_deref().copied().unwrap_or_default().horizontal_offset(run.prop_effect_frames);
    for mut camera in &mut cameras {
        let next = camera.physical_viewport_size().and_then(|size| {
            (shift.is_finite() && shift != 0.0 && size.x > 0 && size.y > 0).then_some(
                bevy::camera::SubCameraView {
                    full_size: size,
                    size,
                    // Moving the crop left shifts the projected scene right.
                    offset: Vec2::new(-shift, 0.0),
                },
            )
        });
        if camera.sub_camera_view != next {
            camera.sub_camera_view = next;
        }
    }
}

fn setup(
    mut commands: Commands,
    stage: Res<StageBlueprint>,
    heading: Res<CameraHeading>,
    mut capture: Option<ResMut<crate::CaptureRequest>>,
    mut images: ResMut<Assets<Image>>,
    existing_hud: Option<Res<SourceHudState>>,
) {
    commands.spawn((
        // Keep the near shadows precise at fighter scale. The last cascade
        // still covers the diagonal of the 64 m terrain with room to spare.
        bevy::light::CascadeShadowConfigBuilder {
            first_cascade_far_bound: 5.0,
            maximum_distance: 96.0,
            ..default()
        }.build(),
        DirectionalLight {
            // The default 20 mm offset visibly detaches shadows from narrow
            // bases. Keep the normal bias scaled by the shadow map texel.
            shadow_depth_bias: 0.002,
            illuminance: 4500.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -1.1, -0.4, -0.2)),
    ));
    let camera = source_camera(&heading);
    // Scene comparisons use an offscreen target; full-window captures must
    // exercise the normal window camera so the HUD and controls are included.
    if let Some(capture) = capture.as_mut().filter(|capture| !capture.include_ui) {
        let target = images.add(Image::new_target_texture(
            960,
            600,
            TextureFormat::Rgba8UnormSrgb,
            None,
        ));
        capture.target = Some(target.clone());
        commands.spawn((
            Camera3d::default(),
            // PC textures/effects are already display-authored. Camera3d's
            // implicit TonyMcMapface compresses even unlit sprite colours.
            bevy::core_pipeline::tonemapping::Tonemapping::None,
            bevy::core_pipeline::tonemapping::DebandDither::Disabled,
            Projection::Perspective(PerspectiveProjection {
                fov: OPENING_VERTICAL_FOV,
                ..default()
            }),
            bevy::camera::RenderTarget::Image(target.into()),
            Msaa::Off,
            bevy::ui::IsDefaultUiCamera,
            FollowCamera,
            bevy::camera::ShadowLodOrigin,
            camera,
        ));
    } else {
        commands.spawn((
            Camera3d::default(),
            // PC textures/effects are already display-authored. Camera3d's
            // implicit TonyMcMapface compresses even unlit sprite colours.
            bevy::core_pipeline::tonemapping::Tonemapping::None,
            bevy::core_pipeline::tonemapping::DebandDither::Disabled,
            Projection::Perspective(PerspectiveProjection {
                fov: OPENING_VERTICAL_FOV,
                ..default()
            }),
            bevy::ui::IsDefaultUiCamera,
            FollowCamera,
            bevy::camera::ShadowLodOrigin,
            camera,
        ));
    }
    let hud_pixels = vec![0; HUD_WIDTH * HUD_HEIGHT * 4];
    let hud_image = images.add(Image::new(
        Extent3d { width: HUD_WIDTH as u32, height: HUD_HEIGHT as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        hud_pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    ));
    commands.insert_resource(SourceHudImage(hud_image.clone()));
    if existing_hud.is_none(){commands.insert_resource(SourceHudState::new(stage.player_health as i16));}
    commands.spawn((
        crate::cinematic_view_isolation::GameplayHudRoot,
        ImageNode::new(hud_image),
        Node {
            position_type: PositionType::Absolute,
            top: px(0),
            left: px(0),
            width: vw(100.0),
            height: vh(100.0 * HUD_HEIGHT as f32 / 240.0),
            ..default()
        },
    ));
    let ammo_image = images.add(Image::new(
        Extent3d { width: HUD_WIDTH as u32, height: AMMO_HEIGHT as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        vec![0; HUD_WIDTH * AMMO_HEIGHT * 4],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    ));
    commands.insert_resource(SourceAmmoImage(ammo_image.clone()));
    commands.insert_resource(SourceAmmoState::default());
    commands.spawn((
        crate::cinematic_view_isolation::GameplayHudRoot,
        ImageNode::new(ammo_image),
        Node {
            position_type: PositionType::Absolute,
            top: vh(AMMO_Y * 100.0 / 240.0),
            left: px(0),
            width: vw(100.0),
            height: vh(100.0 * AMMO_HEIGHT as f32 / 240.0),
            ..default()
        },
    ));
    let game_over_image = images.add(Image::new(
        Extent3d { width: HUD_WIDTH as u32, height: GAME_OVER_HEIGHT as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        vec![0; HUD_WIDTH * GAME_OVER_HEIGHT * 4],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    ));
    commands.insert_resource(SourceGameOverImage {
        image: game_over_image.clone(),
        visible: false,
    });
    commands.spawn((
        crate::cinematic_view_isolation::GameplayHudRoot,
        ImageNode::new(game_over_image),
        Node {
            position_type: PositionType::Absolute,
            top: vh(50.0),
            left: px(0),
            width: vw(100.0),
            height: vh(100.0 * GAME_OVER_HEIGHT as f32 / 240.0),
            ..default()
        },
    ));
    commands.spawn((
        Text::new("FIGHTING FORCE  |  ENTER TO START"),
        TextFont {
            font_size: 15.0.into(),
            ..default()
        },
        TextColor(Color::WHITE),
        BackgroundColor(Color::NONE),
        BorderColor::all(Color::srgb(1., 0.61, 0.16)),
        Node {
            position_type: PositionType::Absolute,
            bottom: px(10),
            left: px(14),
            ..default()
        },
        Hud,
        crate::cinematic_view_isolation::GameplayHudRoot,
    ));
}

fn step_displayed_health(
    mut hud: Option<ResMut<SourceHudState>>,
    player: Query<(Entity,&ActorSlot,&Fighter), With<Player>>,
    pair:Option<Res<crate::game::player_session::SessionPlayers>>,
    lives:Option<Res<PlayerLives>>,
    mut enemies: Query<(&Fighter, &mut HudDisplayedHealth), With<Enemy>>,
) {
    if let Some(pair)=pair.filter(|pair|pair.count()==2) {
        let Some(hud)=hud.as_mut()else{error!("paired HUD smoothing state absent");return};
        let Some(lives)=lives.as_deref()else{error!("paired HUD life owners absent");return};
        let mut targets=[None;2];
        for index in 0..2 {
            let Ok((_,slot,fighter))=player.get(pair.entities()[index])else{error!("paired HUD actor missing");return};
            if slot.0 as usize!=index{error!("paired HUD actor identity changed");return}
            if !lives.get(crate::game::PlayerSlot::new(index as u8).unwrap()).actor_removed(){targets[index]=Some(fighter.health);}
        }
        let Some(second)=hud.secondary_displayed else{error!("paired HUD secondary displayed owner absent");return};
        if let Some(health)=targets[0]{hud.displayed_health=paired_hud::step_health(hud.displayed_health,health);}
        if let Some(health)=targets[1]{hud.secondary_displayed=Some(paired_hud::step_health(second,health));}
    }else if let (Some(hud), Ok((_,_,player))) = (hud.as_mut(), player.single()) {
        hud.displayed_health=paired_hud::step_health(hud.displayed_health,player.health);
    }
    for (fighter, mut displayed) in &mut enemies {
        let target = fighter.health.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
        let difference = i32::from(target) - i32::from(displayed.0);
        displayed.0 = (i32::from(displayed.0) + difference.clamp(-4, 4)) as i16;
    }
}

fn follow_player(
    heading: Res<CameraHeading>,
    mut camera: Query<&mut Transform, (With<FollowCamera>, Without<Player>)>,
) {
    let Ok(mut camera) = camera.single_mut() else {
        return;
    };
    *camera = source_camera(&heading);
}

fn update_hud(
    phase: Res<State<GamePhase>>,
    post_game: Option<Res<crate::post_game_host::PostGameScreen>>,
    run: Res<StageRun>,
    stage: Res<StageBlueprint>,
    lives: Res<PlayerLives>,
    quick: Res<QuickSave>,
    mut selection: ResMut<crate::game::PlayerTargetSelections>,
    dev: Res<super::game::DevStart>,
    art: Res<SourceHudArt>,
    mut canvas: HudCanvas,
    equipment: HudEquipment,
    enemies: Query<Entity, With<Enemy>>,
    target_actors: Query<(&ActorSlot, &Fighter, &EnemyBrain, &HudName, &HudDisplayedHealth), With<Enemy>>,
    mut hud: Query<(&mut Text, &mut Node, &mut BackgroundColor), With<Hud>>,
    pair:Option<Res<crate::game::player_session::SessionPlayers>>,
) {
    if let Some(pair)=pair.as_deref().filter(|pair|pair.count()==2) {
        let caption=match paired_hud::render(&pair,&equipment,&lives,&mut selection,&art,&mut canvas,&target_actors){
            Ok(())=>hud_life_caption::GameplayCaption::for_session(Some(pair),&lives),
            Err(error)=>{error!("paired HUD: {error}");hud_life_caption::GameplayCaption::None}
        };
        hud_life_caption::render(caption,*phase.get(),&art,art.is_changed(),&mut canvas);
        for (mut text, mut node, mut backdrop) in &mut hud{
            text.clear();
            node.padding = UiRect::ZERO;
            node.border = UiRect::ZERO;
            backdrop.0 = Color::NONE;
        }
        return;
    }
    //The public renderer deliberately remains Solo. Project the actual row
    //through the same owner-aware CPU boundary used by internal pair fixtures.
    let displayed=canvas.state.as_ref().map_or(0,|state|state.displayed_health());
    let projected=equipment.player.single().ok().and_then(|(_,slot,fighter,hands,character)|{
        player_hud_projection::project_player(player_hud_projection::HudParticipants::Solo,crate::game::PlayerSlot::FIRST,*slot,*character,
            fighter,hands,displayed,&equipment.items,&lives,&selection).ok()
    });
    let mut selection = selection.map_unchanged(|bank| bank.get_mut(crate::game::PlayerSlot::FIRST));
    // Equal health/ammo values can use different incoming stage font pixels.
    // Refresh disposable canvases without changing displayed-health smoothing.
    let art_changed = art.is_changed();
    let health=projected.as_ref().map_or(0,|input|i32::from(input.health));
    let player_hud=projected.as_ref().map(|input|(input.character,input.maximum_health));
    let held=projected.as_ref().map_or_else(HeldAmmoHud::default,|input|input.held);
    if let (Some(ammo_image), Some(ammo_state)) = (canvas.ammo_image.as_ref(), canvas.ammo_state.as_mut()) {
        if art_changed || ammo_state.last_rendered != Some(held) {
            if let (Some(mut image), Ok(pixels)) = (canvas.images.get_mut(&ammo_image.0), art.ammo_strip(held)) {
                info!("PC held ammo HUD at tick {}: right={:?} left={:?}", run.ticks, held.right, held.left);
                image.data = Some(pixels);
                ammo_state.last_rendered = Some(held);
            }
        }
    }
    let caption=hud_life_caption::GameplayCaption::for_session(pair.as_deref(),&lives);
    hud_life_caption::render(caption,*phase.get(),&art,art.is_changed(),&mut canvas);
    if let (Some(image), Some(state),Some((character,maximum))) = (canvas.image.as_ref(), canvas.state.as_mut(),player_hud) {
        let target = selection.slot.filter(|_| selection.remaining > 0).and_then(|selected| {
            target_actors.iter().find_map(|(slot, fighter, brain, name, displayed)| {
                (slot.0 == selected.0 && brain.source_type != -1 && fighter.health > 0).then(|| TargetHudKey {
                    slot: slot.0,
                    name: name.0.clone(),
                    kind: brain.source_type,
                    health: fighter.health.clamp(0, i16::MAX as i32) as i16,
                    displayed: displayed.0,
                    maximum: fighter.maximum_health.clamp(0, i16::MAX as i32) as i16,
                })
            })
        });
        if selection.slot.is_some() && target.is_none() && selection.remaining != 0 {
            // 00449D83 clears the visibility timer +0x76. The remembered
            // actor slot +0x74 survives, including when the timer just expires.
            selection.remaining = 0;
        }
        let key = HudImageKey {
            character,
            maximum,
            health: health.clamp(0, i16::MAX as i32) as i16,
            displayed: state.displayed_health,
            lives: lives.get(crate::game::PlayerSlot::FIRST).remaining,
            score: lives.get(crate::game::PlayerSlot::FIRST).score,
            target,
            protection: equipment.recovery.indicator(crate::game::PlayerSlot::FIRST, health.clamp(0, i16::MAX as i32) as i16, maximum),
        };
        let previous_slot = state.last_rendered.as_ref()
            .and_then(|previous| previous.target.as_ref().map(|target| target.slot));
        let current_slot = key.target.as_ref().map(|target| target.slot);
        if previous_slot != current_slot {
            if let Some(target) = &key.target {
                info!("PC target HUD: slot {} name {} HP {}/{} timer {} at tick {}",
                    target.slot, target.name, target.health, target.maximum,
                    selection.remaining, run.ticks);
            } else if previous_slot.is_some() {
                info!("PC target HUD cleared at tick {}", run.ticks);
            }
        }
        if art_changed || state.last_rendered.as_ref() != Some(&key) {
            if let Ok(pixels) = key.paint(&art, None) {
                if let Some(mut image) = canvas.images.get_mut(&image.0) {
                    image.data = Some(pixels);
                    state.last_rendered = Some(key);
                }
            }
        }
    }
    let Ok((mut hud, mut node, mut backdrop)) = hud.single_mut() else {
        return;
    };
    let compact = canvas.rendering.as_ref().is_some_and(|r| r.stylized());
    let playtest = canvas.menu.as_ref()
        .map_or(canvas.overlay.is_some(), |m| m.settings.playtest_overlay);
    let label = match phase.get() {
        // The desktop menu owns these prompts, including the selected pad layout.
        GamePhase::Title | GamePhase::Paused | GamePhase::Lost | GamePhase::Cleared
            if canvas.menu.as_ref().is_some_and(|menu| menu.capture) => String::new(),
        GamePhase::Title => "FIGHTING FORCE  |  ENTER TO START".into(),
        GamePhase::Paused if compact => "PAUSED    ESC resume    F5 save    F9 load    F8 report issue".into(),
        GamePhase::Paused => "PAUSED  |  ESC TO RESUME".into(),
        GamePhase::Cinematic => String::new(),
        GamePhase::Lost if post_game.as_ref().is_some_and(|screen| screen.showing) => String::new(),
        GamePhase::Lost => "ENTER TO RETRY  |  F9 TO LOAD SAVE".into(),
        GamePhase::Cleared if post_game.as_ref().is_some_and(|screen|screen.showing) => String::new(),
        GamePhase::Cleared => "STAGE CLEAR  |  ENTER TO RESTART".into(),
        GamePhase::Playing if lives.get(crate::game::PlayerSlot::FIRST).remaining == 0 && lives.get(crate::game::PlayerSlot::FIRST).is_dying() => "".into(),
        // Keep diagnostics independent of the art style. The PC panels above
        // already show the player's health, score, lives and ammunition.
        GamePhase::Playing if !playtest => match (dev.god_mode, quick.status.is_empty()) {
            (true, true) => "GOD ON".into(),
            (true, false) => format!("GOD ON    {}", quick.status),
            (false, _) => quick.status.clone(),
        },
        GamePhase::Playing if compact => {
            let mut label = format!("WAVE {:02}/{:02}    ENEMIES {}", run.wave, stage.waves.len(), enemies.iter().count());
            if dev.god_mode {
                label.push_str("    GOD ON");
            }
            if !quick.status.is_empty() {
                label.push_str("    ");
                label.push_str(&quick.status);
            }
            label
        }
        GamePhase::Playing => format!(
            "HP {}  |  LIVES {}  |  WAVE {}/{}  |  ENEMIES {}  |  {}\nF5 SAVE  F9 LOAD  G GOD {}  |  {}",
            health,
            lives.get(crate::game::PlayerSlot::FIRST).remaining,
            run.wave,
            stage.waves.len(),
            enemies.iter().count(),
            canvas.legend.as_deref().unwrap_or(&Default::default()).help_with_interact(crate::game::PlayerSlot::FIRST,
                canvas.menu.as_ref().is_some_and(|m| m.settings.responsive_controls && m.settings.separate_interact)),
            if dev.god_mode { "ON" } else { "OFF" },
            quick.status,
        ),
    };
    if **hud != label {
        **hud = label;
    }
    let badge = compact && !hud.is_empty();
    let border = if badge { UiRect::left(px(4)) } else { UiRect::ZERO };
    if node.border != border {
        node.border = border;
        node.padding = if badge { UiRect::axes(px(12), px(6)) } else { UiRect::ZERO };
        node.bottom = px(if badge {18} else {10});
        node.left = px(if badge {20} else {14});
        backdrop.0 = if badge {Color::srgba(0.02, 0.025, 0.085, 0.84)} else {Color::NONE};
    }
}













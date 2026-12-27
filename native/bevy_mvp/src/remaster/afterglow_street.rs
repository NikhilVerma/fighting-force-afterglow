//! The environment has its own small collection of scenic props. Their
//! transforms belong to the furnishing they sit beside. They never enter
//! the PC pickup list or collision grid.
use super::{
    CityExtension, CityMaterial, Finish, Metal::*, SetPiece, StreetView, Styled, TrimMesh, palette,
};
use crate::{game::Player, remaster_rendering::RemasterRenderingSettings};
use bevy::{math::vec3 as p, mesh::MeshTag, prelude::*};
use std::f32::consts::TAU;

#[derive(Component)]
pub(crate) struct Vent;

#[derive(Component)]
pub(in crate::afterglow::city) struct Dressing;

#[derive(Component)]
pub(in crate::afterglow::city) struct Scrap {
    base: Vec3,
    phase: f32,
    sweep: Vec3,
}

pub(in crate::afterglow::city) struct Props {
    drain: Handle<Mesh>,
    newspaper: Handle<Mesh>,
    stub: Handle<Mesh>,
    cup: Handle<Mesh>,
    paint: Handle<CityMaterial>,
}

fn grating() -> TrimMesh {
    let mut t = TrimMesh::default();
    t.plate(p(0., 1., 0.), p(157., 3., 69.), 1., Gasket);
    for s in [-1., 1.] {
        t.plate(p(0., 3., s * 31.), p(157., 4., 6.), 1., Steel);
        t.plate(p(s * 75., 3., 0.), p(6., 5., 64.), 1., Steel);
    }
    for i in -7..=7 {
        t.plate(p(i as f32 * 9.8, 3., 0.), p(4.5, 5., 60.), 1., Gunmetal);
    }
    t.plate(p(0., 3., 0.), p(149., 4., 5.), 1., Steel);
    t
}

// One folded corner, colored masthead and two printed columns. Distinct
// proportions and movement keep these separate from gold bars and health.
fn paper(folded: bool) -> TrimMesh {
    let mut t = TrimMesh::default();
    if folded {
        t.plate(p(0., 0., 0.), p(37., 0.75, 48.), 0., Newsprint);
        t.plate(p(0., 0.5, -17.), p(33., 0.6, 7.), 0., Flier);
        t.plate(p(-9., 0.5, -4.), p(15., 0.6, 13.), 0., Paint);
        for row in 0..7 {
            let y = 3. * row as f32;
            t.plate(p(8., 0.5, -10. + y), p(13., 0.55, 1.25), 0., Gunmetal);
            if row >= 4 {
                t.plate(p(-8., 0.5, -6. + y), p(14., 0.5, 1.3), 0., Gunmetal);
            }
        }
        let corner = p(14., 3., 16.);
        t.oriented(
            corner,
            p(11., 1., 13.),
            Quat::from_rotation_z(0.46),
            0.,
            Newsprint,
        );
    } else {
        t.plate(Vec3::ZERO, p(17., 0.7, 28.), 0., Newsprint);
        t.plate(p(0., 0.42, -6.), p(17., 0.6, 12.), 0., Paint);
        t.plate(p(0., 0.48, 4.), p(14., 0.6, 2.), 0., Flier);
    }
    t
}

fn cup() -> TrimMesh {
    let mut t = TrimMesh::default();
    let rim = |i: usize, r: f32, y: f32| {
        let a = TAU * i as f32 / 12.;
        p(r * a.cos(), y, r * a.sin())
    };
    for i in 0..12 {
        for (r, y, r2, y2, material) in [
            (7., 0., 8., 5., Newsprint),
            (8., 5., 10., 19., Flier),
            (10., 19., 11., 23., Newsprint),
            (11.5, 23., 11.5, 25., Newsprint),
        ] {
            t.surface(
                [
                    rim(i, r, y),
                    rim(i + 1, r, y),
                    rim(i + 1, r2, y2),
                    rim(i, r2, y2),
                ],
                rim(i, 1., 0.),
                material,
            );
        }
        t.surface(
            [rim(i, 10.5, 22.), rim(i + 1, 10.5, 22.), p(0., 21., 0.)],
            Vec3::Y,
            Gasket,
        );
    }
    t
}

pub(in crate::afterglow::city) fn dress(
    mut commands: Commands,
    settings: Res<RemasterRenderingSettings>,
    view: Res<StreetView>,
    rows: Query<(&SetPiece, Ref<Styled>, &Transform)>,
    existing: Query<Entity, With<Dressing>>,
    mut props: Local<Option<Props>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<CityMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    if !settings.stylized() || !settings.scene.ambience {
        for entity in &existing {
            commands.entity(entity).try_despawn();
        }
        *props = None;
        return;
    }
    let first = props.is_none();
    let kit = props.get_or_insert_with(|| {
        let mut add = |geometry: TrimMesh| meshes.add(geometry.finish().unwrap());
        Props {
            drain: add(grating()),
            newspaper: add(paper(true)),
            stub: add(paper(false)),
            cup: add(cup()),
            paint: materials.add(CityMaterial {
                base: palette(&mut images),
                extension: CityExtension {
                    street: view.0.clone(),
                    cutaway: false,
                },
            }),
        }
    });
    for (piece, row, pose) in &rows {
        if !first && !row.is_changed() {
            continue;
        }
        let phase = pose.translation.dot(p(13.7, 4.83, 7.34));
        let bundle = |mesh: &Handle<Mesh>, origin: Vec3| {
            (
                ChildOf(row.draw),
                Dressing,
                Transform::from_translation(origin / 256.),
                Visibility::Inherited,
                row.layers.clone().unwrap_or_default(),
                Mesh3d(mesh.clone()),
                MeshMaterial3d(kit.paint.clone()),
                MeshTag::with_type::<Dressing>(0),
            )
        };
        let ticker = |base: Vec3, seed: f32, sweep: Vec3| Scrap {
            base: base / 256.,
            phase: phase + seed,
            sweep: sweep / 256.,
        };
        match piece.kind {
            Finish::Office
                if meshes
                    .get(row.mesh)
                    .is_some_and(super::fittings::has_street_face) =>
            {
                // The street curb is part of the HQ mesh. Stay outside its
                // foot at Z -2246, on either side of the actual gate posts.
                for x in [-850., 1230.] {
                    commands.spawn((bundle(&kit.drain, p(x, 0., -2314.)), Vent));
                    let paper = p(x - 226., 2.2, -2350.);
                    commands.spawn((
                        bundle(&kit.newspaper, paper),
                        ticker(paper, 0.002 * x, p(93., 0., -34.)),
                    ));
                    let stub = p(x + 199., 1.6, -2394.);
                    commands.spawn((
                        bundle(&kit.stub, stub),
                        ticker(stub, -0.004 * x, p(28., 0., -19.)),
                    ));
                }
            }
            Finish::Concrete => {
                for x in [-921., 921.] {
                    commands.spawn((bundle(&kit.drain, p(x, 0., -152.)), Vent));
                    let street = p(x + 150., 2.1, -175.);
                    commands.spawn((
                        bundle(&kit.newspaper, street),
                        ticker(street, x, p(88., 0., -39.)),
                    ));
                    let ticket = p(x - 155., 1.3, -145.);
                    commands.spawn((
                        bundle(&kit.stub, ticket),
                        ticker(ticket, -x, p(31., 0., -20.)),
                    ));
                }
            }
            Finish::Lamp | Finish::Bollard => {
                let origin = p(87., 1.4, 62.);
                commands.spawn((
                    bundle(&kit.stub, origin),
                    ticker(origin, 2.4, p(45., 0., 15.)),
                ));
            }
            Finish::Cooler => {
                commands.spawn(bundle(&kit.cup, p(-93., 0.7, -98.)));
                let origin = p(-125., 1.8, -115.);
                commands.spawn((
                    bundle(&kit.stub, origin),
                    ticker(origin, 0.5, p(23., 0., 12.)),
                ));
            }
            Finish::Column | Finish::Turnstile if phase.cos() > 0. => {
                let paper = if piece.kind == Finish::Column {
                    &kit.newspaper
                } else {
                    &kit.stub
                };
                let origin = p(-55., 1.5, -158.);
                commands.spawn((bundle(paper, origin), ticker(origin, 6.2, p(43., 0., -14.))));
            }
            _ => {}
        }
    }
}

pub(in crate::afterglow::city) fn wind(
    time: Res<Time>,
    players: Query<&GlobalTransform, With<Player>>,
    mut papers: Query<(&Scrap, &GlobalTransform, &mut Transform)>,
) {
    // A passing boot lifts the loose edge. One bounded cycle always returns
    // the paper to its own curb, independent of how many frames were drawn.
    for (paper, previous, mut pose) in &mut papers {
        let nearest = players
            .iter()
            .map(|p| p.translation().distance_squared(previous.translation()))
            .fold(f32::INFINITY, f32::min);
        let kick = (1. - nearest / 0.28).clamp(0., 1.);
        let t = time.elapsed_secs() + paper.phase;
        let draft = (0.5 + 0.5 * (t * 0.97).cos()).powi(7);
        let lift = (draft + kick * 0.78).min(1.);
        let sweep = (t * 2.35).sin() * draft;
        pose.translation = paper.base
            + paper.sweep * sweep
            + Vec3::Y * (lift * (0.085 + 0.045 * (t * 5.).sin()) + 0.003);
        pose.rotation = Quat::from_euler(
            EulerRot::YXZ,
            paper.phase + 1.38 * sweep,
            lift * 0.52 * (t * 4.).sin(),
            lift * 0.41 * (t * 6.2).cos(),
        );
    }
}

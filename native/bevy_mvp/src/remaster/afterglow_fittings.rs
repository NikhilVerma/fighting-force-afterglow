//! Local design dimensions are in the supplied MOD's axes after the draw
//! reflection. No placement, level number or collision rule lives here.
use super::{Finish, Mesh, Metal::*, TrimMesh, Vec3, VertexAttributeValues};
use bevy::math::{Quat, vec3 as p};
use std::f32::consts::PI;

pub(super) fn fit(kind: Finish, source: &Mesh, powered: bool, dented: bool) -> Option<Mesh> {
    let VertexAttributeValues::Float32x3(vertices) = source.attribute(Mesh::ATTRIBUTE_POSITION)?
    else {
        return None;
    };
    let mut trim = TrimMesh::default();
    let points = || vertices.iter().map(|v| Vec3::from_array(*v) * 256.);
    let extents = || {
        points().fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(a, b), q| (a.min(q), b.max(q)),
        )
    };
    match kind {
        Finish::Police | Finish::Sedan => {
            let police = kind == Finish::Police;
            let (_, max) = extents();
            // A broken door, bonnet or trunk lid has its own model and pivot.
            // Reject replacement geometry with a different silhouette.
            if (max.z - if police { 367. } else { 383. }).abs() < 2. && max.y >= 165. {
                saloon(&mut trim, police, powered, dented);
            }
        }
        Finish::Van => van(&mut trim),
        Finish::Gate => gate(&mut trim, points().collect()),
        Finish::Concrete => concrete(&mut trim),
        Finish::Lamp => lamp(&mut trim),
        Finish::Bollard => bollard(&mut trim),
        Finish::Turnstile => turnstile(&mut trim, points()),
        Finish::Column => column(&mut trim),
        Finish::Cooler if extents().1.y > 287. => cooler(&mut trim),
        Finish::Parasol if extents().1.y == 292. => super::interiors::table(&mut trim),
        Finish::CafeChair if extents().1.y == 160. => super::interiors::chair(&mut trim),
        Finish::Awning if extents().1.y >= 575. => super::interiors::awning(&mut trim),
        Finish::Bench if extents().1.y == 78. => super::interiors::bench(&mut trim),
        Finish::FoodCart if extents().1.y >= 384. => super::interiors::cart(&mut trim),
        Finish::Storefront => super::interiors::lintels(&mut trim, points()),
        Finish::EntryMetal | Finish::BrushedSteel => super::interiors::frame(&mut trim, extents()),
        Finish::Tower => tower(&mut trim, points().collect()),
        Finish::Office => headquarters(&mut trim, extents().1.y, has_street_face(source)),
        Finish::LobbyStone => lobby(&mut trim),
        Finish::Metal => {
            let (lo, hi) = extents();
            // Only reinforce the short, flat PRKFENCE profile. A pulled
            // railing switches to another shape without leaving these shoes.
            if (hi.y - 66.).abs() < 1. && lo.x <= -598. && hi.x >= 546. {
                for x in [-598., -407., -216., -25., 165., 355., 546.] {
                    trim.plate(p(x, 4., 0.), p(21., 8., 22.), 2., Gunmetal);
                    trim.rod(p(x, 5., 0.), p(x, 60., 0.), 4.2, Steel);
                    trim.rod(p(x, 51., 0.), p(x, 59., 0.), 6., Brass);
                }
                trim.rod(p(lo.x, 61., 0.), p(hi.x, 61., 0.), 6.5, Steel);
            }
        }
        _ => return None,
    }
    trim.finish()
}

fn saloon(t: &mut TrimMesh, police: bool, power: bool, damaged: bool) {
    // PCARBOD1..3 have shoulder, roof and center post at 91, 159 and -37.
    // The CAR1BOD family is larger. The tires share the same axle locations.
    let (x, y, top, roof, front, back, nose, tail) = if police {
        (136.5, 91., 159., 110., 138., -207., 367., -367.)
    } else {
        (142.5, 95., 166., 115., 144., -216., 383., -382.)
    };
    for s in [-1., 1.] {
        let side = |height, z| p(s * x, height, z);
        let pane = |height: f32, z| p(s * (x + (roof - x) * (height - y) / (top - y)), height, z);
        // Real posts, chrome rub rail, rocker, separate pulls and keyholes.
        t.plate(side(y - 2., -34.), p(4., 5., front - back), 1.3, Nickel);
        t.plate(side(7., -16.), p(6., 12., 326.), 1.7, Gunmetal);
        t.plate(side(13., -16.), p(7., 1.8, 325.), 0., Steel);
        for (base, cap, width) in [
            (back, back * 0.716, 6.),
            (-37., -37., 8.),
            (front, front * 0.35, 5.),
        ] {
            let high = pane(top, cap);
            t.strip(side(y, base), high, width, width, Gasket);
            t.strip(
                side(y, base) + Vec3::X * s * width * 0.52,
                high + Vec3::X * s * width * 0.52,
                1.65,
                2.,
                Nickel,
            );
        }
        t.strip(
            pane(top, back * 0.716),
            pane(top, front * 0.35),
            3.6,
            3.6,
            Nickel,
        );
        for z in [-122., -11.] {
            t.plate(side(y - 18., z), p(3., 9., 32.), 1.3, Gasket);
            t.plate(
                side(y - 17., z) + s * Vec3::X * 2.,
                p(5., 4., 27.),
                1.45,
                Chrome,
            );
        }
        t.plate(side(51., -37.), p(2., 74., 1.5), 0., Gasket);
        if !power {
            continue;
        }
        // CAR1WHLS has its axle at y=55.5. The live body, never the
        // wheel row, is lifted by 40 units in 00448EB0.
        for z in [250., -216.] {
            let arc = |i: usize, r: f32, lift: f32| {
                let (sin, cos) = (PI * i as f32 / 16.).sin_cos();
                p(s * (x + lift), 15.5 + sin * r, z + cos * r)
            };
            for i in 0..16 {
                let n = s * Vec3::X;
                t.surface(
                    [
                        arc(i, 56., 2.),
                        arc(i, 65., 1.),
                        arc(i + 1, 65., 1.),
                        arc(i + 1, 56., 2.),
                    ],
                    n,
                    Gasket,
                );
                t.surface(
                    [
                        arc(i, 61., 3.),
                        arc(i, 65., 3.),
                        arc(i + 1, 65., 3.),
                        arc(i + 1, 61., 3.),
                    ],
                    n,
                    Steel,
                );
                t.surface(
                    [
                        arc(i, 65., 3.),
                        arc(i, 67., -1.),
                        arc(i + 1, 67., -1.),
                        arc(i + 1, 65., 3.),
                    ],
                    arc(i, 1., 0.) - side(15.5, z),
                    Nickel,
                );
            }
        }
        if !damaged {
            let stalk = side(y - 2., front - 34.);
            let mirror = stalk + p(s * 22., 13., -5.);
            t.strip(stalk, mirror, 6., 7., Gasket);
            t.oriented(
                mirror,
                p(29., 17., 13.),
                Quat::from_rotation_y(0.22 * s),
                4.,
                Gunmetal,
            );
            t.oriented(
                mirror - p(1.4 * s, 0., 6.),
                p(22., 11., 2.),
                Quat::from_rotation_y(0.22 * s),
                0.8,
                Mirror,
            );
            t.plate(mirror + p(s * 10., 0., 3.5), p(9., 3., 3.), 0.75, Amber);
        }
        // Staggered wipers sit on the front pane, not the hood lid.
        let blade = |u, q: f32| p(u, y + (top - y) * q + 1.7, front * (1. - q * 0.65) + 1.7);
        let a = s * 56.;
        t.strip(blade(a + 28., 0.03), blade(a - 4., 0.115), 2.8, 3., Gasket);
        t.strip(
            blade(a - 50., 0.14),
            blade(a + 37., 0.095),
            2.3,
            2.8,
            Gunmetal,
        );
        let lamp = p(s * 98., 52., nose - 13.);
        let slope = Quat::from_rotation_x(-0.26);
        t.oriented(lamp, p(59., 32., 8.), slope, 2.9, Chrome);
        t.oriented(lamp + Vec3::Z * 3.5, p(55., 28., 5.), slope, 1.8, Gasket);
        for a in [-13., 8.] {
            t.oriented(
                lamp + p(s * a, 0., 6.),
                p(19., 22., 5.),
                slope,
                2.,
                if damaged { Mirror } else { Cold },
            );
        }
        t.oriented(lamp + p(s * 22., 0., 6.), p(7., 22., 5.), slope, 1.2, Amber);
        let rear = p(s * 94., 52., tail + 4.);
        t.plate(rear, p(71., 34., 10.), 3., Gasket);
        t.plate(rear - Vec3::Z * 5., p(65., 27., 6.), 2.3, Red);
        t.plate(rear + p(24. * s, 0., -9.), p(10., 22., 3.), 1., Amber);
        for dy in [-6., 5.] {
            t.plate(rear + p(0., dy, -8.), p(65., 2.6, 4.), 0., Gunmetal);
        }
    }
    if !power {
        return;
    }
    let grille = p(0., 52., nose - 13.);
    t.oriented(
        grille,
        p(137., 46., 7.),
        Quat::from_rotation_x(-0.26),
        3.,
        Steel,
    );
    t.oriented(
        grille + Vec3::Z * 3.,
        p(131., 41., 7.),
        Quat::from_rotation_x(-0.26),
        2.,
        Gasket,
    );
    for i in -6..=6 {
        t.oriented(
            grille + p(i as f32 * 9.7, 1., 7.),
            p(3., 38., 3.5),
            Quat::from_rotation_x(-0.26),
            0.,
            Nickel,
        );
    }
    for (z, s) in [(nose, 1.), (tail, -1.)] {
        let centre = p(0., 17., z);
        t.plate(centre, p(2. * x + 4., 28., 24.), 6., Gunmetal);
        t.plate(
            centre + p(0., 7., 9. * s),
            p(2. * x + 1., 6., 10.),
            2.5,
            Nickel,
        );
        t.plate(centre + p(0., -1., 12. * s), p(58., 21., 4.), 1., Gasket);
        t.plate(
            centre + p(0., -1., 14. * s),
            p(50., 16., 4.),
            1.4,
            if police { Enamel } else { Nickel },
        );
        for dx in [-82., 82.] {
            t.plate(centre + p(dx, 1., 10. * s), p(17., 31., 15.), 3.5, Gasket);
        }
    }
    if police {
        t.plate(p(0., 161., -12.), p(223., 7., 52.), 2.7, Gasket);
        t.plate(p(0., 181.5, -12.), p(207., 4., 34.), 1.8, Steel);
        t.plate(p(0., 172., -12.), p(38., 21., 47.), 2., Gunmetal);
        for sign in [-1., 1.] {
            let x = sign * 57.;
            t.rod(p(x, 9., nose + 18.), p(x, 68., nose + 9.), 5.7, Gunmetal);
            t.rod(p(x, 53., nose + 12.), p(x, 69., nose + 9.), 6.1, Nickel);
        }
        for y in [20., 59.] {
            t.rod(p(-57., y, nose + 14.), p(57., y, nose + 14.), 4., Gunmetal);
        }
    }
}

fn van(t: &mut TrimMesh) {
    for s in [-1., 1.] {
        t.plate(p(s * 169., 87., -1.), p(7., 8., 778.), 2., Steel);
        t.plate(p(s * 169., 125., -48.), p(7., 11., 32.), 2., Gasket);
        t.plate(p(s * 172., 126., -48.), p(6., 4., 27.), 1.5, Nickel);
        t.plate(p(s * 146., 273., 108.), p(8., 12., 546.), 3., Steel);
        t.strip(
            p(s * 164., 165., -200.),
            p(s * 200., 172., -187.),
            6.,
            9.,
            Gunmetal,
        );
        t.plate(p(s * 201., 182., -187.), p(19., 36., 18.), 4., Gunmetal);
        t.plate(p(s * 201., 182., -178.), p(15., 29., 3.), 1., Mirror);
        t.plate(p(0., 30., s * 394.), p(350., 41., 34.), 7., Gunmetal);
        t.plate(p(0., 38., s * 407.), p(341., 10., 13.), 3., Steel);
        for x in [-119., 119.] {
            t.plate(p(x, 105., s * 394.), p(71., 48., 9.), 3., Gasket);
            t.plate(
                p(x, 105., s * 400.),
                p(62., 37., 5.),
                2.,
                if s > 0. { Red } else { Cold },
            );
        }
    }
    for y in [78., 94., 110., 126.] {
        t.plate(p(0., y, -396.), p(155., 6., 10.), 2., Steel);
    }
}

fn gate(t: &mut TrimMesh, points: Vec<Vec3>) {
    // All seven gate variants have rows at 0, 197 and 395. Some are bent,
    // torn in half or just one fallen panel. Pair the real endpoints on
    // each row, keeping the two missing center bays open after the blast.
    let mut rows = [vec![], vec![], vec![]];
    for pt in points {
        match pt.y.round() as i32 {
            0 => rows[0].push(pt),
            197 => rows[1].push(pt),
            395 => rows[2].push(pt),
            _ => return,
        }
    }
    for row in &mut rows {
        row.sort_by(|a, b| a.x.total_cmp(&b.x));
        row.dedup_by(|a, b| (a.x - b.x).abs() < 3.);
    }
    if rows[0].len() < 2 || rows.iter().any(|r| r.len() != rows[0].len()) {
        return;
    }
    for i in 0..rows[0].len() {
        let point = |r: usize| rows[r][i];
        for r in 0..2 {
            t.strip(point(r), point(r + 1), 12., 15., Gunmetal);
        }
        for y in [0.19, 0.82] {
            let center = point(0).lerp(point(1), y);
            t.plate(center, p(19., 23., 19.), 2., Steel);
            t.rod(center - Vec3::Z * 11., center + Vec3::Z * 11., 4., Nickel);
        }
        if i == 0 || point(0).x - rows[0][i - 1].x > 300. {
            continue;
        }
        for r in [0, 2] {
            t.strip(rows[r][i - 1], point(r), 9., 13., Steel);
            let edge = Vec3::Y * if r == 0 { 30. } else { -30. };
            t.strip(rows[r][i - 1] + edge, point(r) + edge, 7., 10., Gunmetal);
            for f in [0.08, 0.92] {
                let lamp = rows[r][i - 1].lerp(point(r), f) + edge;
                t.plate(lamp, p(22., 5., 13.), 1.3, Amber);
            }
        }
        for n in [0.25, 0.50, 0.75] {
            let along = |r: usize| rows[r][i - 1].lerp(point(r), n);
            for r in 0..2 {
                t.strip(along(r), along(r + 1), 4., 5., Steel);
            }
        }
    }
}

fn concrete(t: &mut TrimMesh) {
    // STG1WALL's inclined face recedes from -99 at ground to -35 at 193.
    for i in 0..18 {
        let x = (i as f32 - 8.5) * 206.17;
        t.plate(p(x, 193., 32.), p(205., 10., 146.), 3., Stone);
        t.plate(p(x, 185., -39.), p(204., 6., 8.), 1., Gunmetal);
        t.plate(p(x, 22., -95.), p(205., 25., 12.), 3., Gunmetal);
        if i % 2 == 0 {
            t.plate(p(x, 130., -57.), p(66., 18., 16.), 3., Gunmetal);
            t.plate(p(x, 129., -65.), p(56., 7., 4.), 1.2, Amber);
            t.plate(p(x, 141., -61.), p(70., 4., 20.), 1.6, Steel);
        }
    }
}

fn bollard(t: &mut TrimMesh) {
    for (y, h, r, finish) in [
        (0., 10., 21., Gunmetal),
        (11., 6., 17., Steel),
        (62., 8., 18., Nickel),
        (127., 6., 18., Gunmetal),
        (133., 7., 14., Steel),
        (141., 4., 12., Gasket),
    ] {
        t.rod(p(0., y, 0.), p(0., y + h, 0.), r, finish);
    }
    for x in [-12., 12.] {
        for z in [-12., 12.] {
            t.rod(p(x, 65., z), p(x, 130., z), 1.8, Gunmetal);
        }
    }
}

fn lamp(t: &mut TrimMesh) {
    t.plate(p(0., 8., 0.), p(92., 16., 92.), 6., Gunmetal);
    t.rod(Vec3::Y * 10., Vec3::Y * 77., 37., Steel);
    for y in [22., 72., 155.] {
        t.rod(p(0., y, 0.), p(0., y + 9., 0.), 38., Gunmetal);
    }
    for side in [-1., 1.] {
        t.strip(
            p(0., 1082., 0.),
            p(0., 1185., side * 281.),
            12.,
            12.,
            Gunmetal,
        );
        let c = p(0., 1153., side * 379.);
        t.oriented(
            c,
            p(55., 13., 257.),
            Quat::from_rotation_x(-0.07 * side),
            4.,
            Gunmetal,
        );
        t.oriented(
            c - 9. * Vec3::Y,
            p(41., 9., 237.),
            Quat::from_rotation_x(-0.07 * side),
            3.,
            Amber,
        );
    }
}

fn turnstile(t: &mut TrimMesh, points: impl Iterator<Item = Vec3>) {
    // The short variants omit the barrier. Never put it back when open.
    for (y, h, w, d, finish) in [
        (6., 12., 74., 182., Gunmetal),
        (12., 4., 69., 178., Nickel),
        (112., 6., 63., 169., Steel),
        (164., 5., 62., 171., Gunmetal),
        (191., 9., 67., 175., Steel),
        (196., 3., 56., 157., Gunmetal),
    ] {
        t.plate(p(29., y, 0.), p(w, h, d), h * 0.34, finish);
    }
    for end in [-1., 1.] {
        let z = end * 83.;
        for x in [1., 57.] {
            t.plate(p(x, 95., z), p(7., 174., 7.), 2., Steel);
        }
        t.plate(p(29., 66., z), p(42., 65., 5.), 2., Gunmetal);
        for y in [48., 56., 64., 72., 80.] {
            t.plate(p(29., y, z + 3. * end), p(29., 3., 3.), 1., Steel);
        }
        t.plate(p(29., 179., z), p(40., 13., 10.), 2., Gasket);
        t.plate(p(29., 179., z + 5. * end), p(27., 3., 4.), 1., Mint);
    }
    t.plate(p(29., 198., 37.), p(41., 9., 58.), 3., Gasket);
    t.plate(p(29., 203., 37.), p(33., 3., 44.), 1., Mirror);
    t.plate(p(29., 204., 45.), p(25., 2., 4.), 0.8, Mint);
    // Fit a sleeve around the actual triangular end. Both loaders have
    // already reflected local Z. Reading a raw MOD coordinate here put
    // a second arm on the other side of the housing.
    let mut cap = Vec::with_capacity(3);
    for v in points.filter(|v| v.x < -120.) {
        if !cap.contains(&v) {
            cap.push(v);
        }
    }
    let [a, b, c] = cap.as_slice() else {
        return;
    };
    let center = (*a + *b + *c) / 3.;
    let shaft = |x| p(x, center.y, center.z);
    let radius = cap.iter().map(|q| q.distance(center)).fold(0., f32::max) + 0.7;
    t.rod(shaft(-6.), shaft(0.), 22., Gunmetal);
    t.rod(shaft(-16.), shaft(-2.), 16., Steel);
    t.rod(shaft(center.x + 1.), shaft(-12.), radius, Nickel);
    t.rod(
        shaft(center.x - 1.),
        shaft(center.x + 35.),
        radius + 1.,
        Enamel,
    );
    for offset in [3., 15., 27.] {
        let x = center.x + offset;
        t.rod(shaft(x), shaft(x + 6.), radius + 1.45, Gasket);
    }
}

fn column(t: &mut TrimMesh) {
    for (y, h, pad, metal) in [
        (15., 30., 32., Gunmetal),
        (34., 10., 19., Steel),
        (41., 5., 13., Brass),
        (683., 17., 20., Gunmetal),
        (701., 6., 12., Nickel),
        (722., 8., 14., Gunmetal),
        (757., 50., 36., Steel),
        (785., 17., 58., Gunmetal),
    ] {
        t.plate(p(-0.5, y, 0.5), p(193. + pad, h, 215. + pad), 4., metal);
    }
    for x in [-95., 94.] {
        for z in [-105., 106.] {
            t.plate(p(x, 358., z), p(12., 642., 12.), 3.5, Gunmetal);
        }
    }
}

fn cooler(t: &mut TrimMesh) {
    for sign in [-1., 1.] {
        for z in [-75., 75.] {
            t.plate(p(64. * sign, 144.5, z), p(9., 288., 10.), 3., Steel);
        }
        t.plate(p(sign * 64., 50., 0.), p(5., 59., 130.), 2., Gunmetal);
        for i in 0..7 {
            t.plate(
                p(sign * 68., 31. + 6. * i as f32, 0.),
                p(5., 3., 113.),
                1.,
                Steel,
            );
        }
    }
    t.plate(p(0., 9., 0.), p(138., 18., 156.), 5., Gunmetal);
    t.plate(p(0., 285., 0.), p(139., 13., 160.), 5., Nickel);
    t.plate(p(0., 36., -75.), p(107., 30., 10.), 4., Gasket);
    t.plate(p(0., 45., -80.), p(95., 7., 6.), 2., Steel);
    t.plate(p(45., 168., -75.), p(25., 85., 10.), 4., Gunmetal);
    for i in 0..4 {
        t.plate(
            p(45., 149. + 14. * i as f32, -82.),
            p(15., 6., 4.),
            1.,
            if i == 2 { Mint } else { Cold },
        );
    }
}

fn lobby(t: &mut TrimMesh) {
    // HALL12 has a segmented bank of elevators facing the reception floor.
    for s in [-1., 1.] {
        let x = 1023. * s;
        t.plate(p(x, 692., -471.), p(57., 38., 2432.), 9., Gunmetal);
        t.plate(p(x - 23. * s, 675., -471.), p(16., 9., 2432.), 3., Brass);
        t.plate(p(x - 21. * s, 706., -471.), p(15., 7., 2432.), 3., Amber);
        for z in [487., 228., -534., -1170., -1687.] {
            t.plate(p(x, 509., z), p(36., 330., 38.), 8., Steel);
            t.plate(p(x - 18. * s, 509., z), p(7., 319., 11.), 2., Brass);
            t.plate(p(x - 13. * s, 363., z), p(50., 30., 61.), 6., Gunmetal);
        }
    }
}

// Only HQ1 includes the street-facing planes. HQ2 and HQ3 leave
// two vertices at the gate, but omit the entire exterior on both sides.
pub(super) fn has_street_face(mesh: &Mesh) -> bool {
    let Some(VertexAttributeValues::Float32x3(points)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return false;
    };
    points
        .iter()
        .any(|[x, y, z]| *x < -4. && y.abs() < 0.01 && (*z * 256. + 2246.).abs() < 1.)
}

fn planter(t: &mut TrimMesh) {
    // Follow the actual slope between (0, -2246) and (250, -2169).
    // The old enamel light pattern repeats every 277 units on the wall.
    let pitch = Quat::from_rotation_x((77.0f32 / 250.).atan());
    for (a, b) in [(-1986., -324.), (704., 2115.)] {
        let mid = (a + b) * 0.5;
        let wall = |x, y| p(x, y, -2246. + y * (77. / 250.));
        t.plate(p(mid, 251., -2163.), p(b - a, 15., 44.), 4., Stone);
        t.oriented(wall(mid, 235.), p(b - a, 10., 19.), pitch, 2., Steel);
        t.oriented(wall(mid, 23.), p(b - a, 38., 11.), pitch, 3., Gunmetal);
        for end in [a + 11., b - 11.] {
            t.oriented(wall(end, 126.), p(21., 256., 25.), pitch, 5., Steel);
            for h in [34., 122., 218.] {
                let at = wall(end, h);
                t.rod(at - Vec3::Z * 16., at - Vec3::Z * 10., 4.6, Chrome);
            }
        }
        for j in -7..=7 {
            let x = 73.5 + 277. * j as f32;
            if x < a + 59. || x > b - 59. {
                continue;
            }
            let at = |y: f32, outward: f32| wall(x, y) - Vec3::Z * outward;
            t.oriented(at(194., 4.), p(97., 27., 19.), pitch, 4., Gasket);
            t.oriented(at(195., 15.), p(78., 10., 6.), pitch, 1., Amber);
            t.oriented(at(210., 12.), p(102., 6., 28.), pitch, 2., Steel);
            t.oriented(at(112., 0.), p(8., 140., 9.), pitch, 1., Gunmetal);
            for side in [-43., 43.] {
                let lid = at(194., 15.) + Vec3::X * side;
                t.rod(lid - Vec3::Z * 2., lid + Vec3::Z * 4., 2.6, Nickel);
            }
        }
    }
}

fn headquarters(t: &mut TrimMesh, top: f32, street: bool) {
    if street {
        planter(t);
    }
    // Keep the portal opening (-254..383) and both low planters clear.
    for (a, b) in [(-1857., -324.), (704., 1986.)] {
        let mid = (a + b) * 0.5;
        t.plate(p(mid, 250., -2045.), p(b - a, 14., 31.), 5., Stone);
        t.plate(p(mid, 241., -2030.), p(b - a, 7., 8.), 2., Gunmetal);
    }
    for x in [-495., 624.] {
        t.plate(p(x, 538., 1632.), p(44., 362., 49.), 9., Gunmetal);
        t.plate(p(x, 539., 1607.), p(11., 318., 8.), 2., Brass);
        t.plate(p(x, 389., 1630.), p(81., 55., 81.), 11., Steel);
    }
    for (a, b) in [(-1857., -495.), (624., 1986.)] {
        t.strip(p(a, 375., 1632.), p(b, 375., 1632.), 21., 21., Steel);
        for x in [a, (a + b) * 0.5, b] {
            t.strip(p(x, 376., 1632.), p(x, 716., 1096.), 21., 21., Gunmetal);
        }
    }
    t.plate(p(64., 716., 1096.), p(4092., 32., 43.), 8., Gunmetal);
    t.plate(p(64., 704., 1077.), p(4080., 8., 9.), 2., Amber);
    if top > 1000. {
        for x in [-1986., -625., 753., 2115.] {
            t.plate(p(x, 2699., 2227.), p(56., 2946., 57.), 10., Gunmetal);
        }
        for (a, b) in [(-1986., -625.), (753., 2115.)] {
            for y in [1228., 2191., 3181., 4171.] {
                t.plate(p((a + b) * 0.5, y, 2227.), p(b - a, 37., 57.), 10., Steel);
            }
        }
    }
}

fn tower(t: &mut TrimMesh, points: Vec<Vec3>) {
    // BUILD1..4 are *two* facades at right angles, BUILD5 has three.
    // Make the visible edges from their floor contacts, never close a box.
    let mut floor: Vec<_> = points.iter().copied().filter(|q| q.y <= 2.).collect();
    floor.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.z.total_cmp(&b.z)));
    floor.dedup();
    let h = points.iter().map(|v| v.y).fold(0., f32::max);
    if h <= 1. {
        return;
    }
    for (i, &a) in floor.iter().enumerate() {
        t.plate(p(a.x, h * 0.5, a.z), p(32., h, 32.), 6., Gunmetal);
        for &b in &floor[i + 1..] {
            let length = a.distance(b);
            if !(720.0..780.0).contains(&length) {
                continue;
            }
            for r in [0.33, 0.67, 1.] {
                let y = h * r;
                t.strip(p(a.x, y, a.z), p(b.x, y, b.z), 55., 55., Gunmetal);
                t.strip(p(a.x, y - 28., a.z), p(b.x, y - 28., b.z), 59., 8., Steel);
            }
        }
    }
    if let Some(c) = floor.get(floor.len() / 2) {
        let tip = p(c.x, h + 331., c.z);
        t.rod(p(c.x, h, c.z), tip, 10., Steel);
        t.plate(tip, p(25., 32., 25.), 5., Red);
    }
}



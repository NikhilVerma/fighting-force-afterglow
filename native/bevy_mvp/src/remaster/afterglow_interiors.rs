//! Interior hardware on the moving source pieces. Dimensions below are
//! measurements in MODELS12, MODELS31 and MODELS41 after the Z reflection.
use super::{Metal::*, TrimMesh};
use bevy::math::{Vec3, vec3 as p};
use std::f32::consts::TAU;

pub(super) fn bench(t: &mut TrimMesh) {
    for z in [-172.5, 176.5] {
        t.plate(p(-0.5, 4., z), p(102., 8., 28.), 3., Gunmetal);
        t.plate(p(-0.5, 64., z), p(96., 10., 24.), 2., Steel);
        for x in [-38., 37.] {
            let pin = p(x, 6., z);
            t.rod(pin, pin + Vec3::Y * 5., 4., Nickel);
        }
    }
    for x in [-47., 46.] {
        t.plate(p(x, 72., 0.5), p(6., 14., 481.), 2., Steel);
        t.plate(p(x, 78., 0.5), p(7., 3., 479.), 1., Nickel);
    }
    for z in [-239., -119., 0., 120., 240.] {
        t.plate(p(-0.5, 78., z), p(98., 3., 5.), 1., Gasket);
    }
}

pub(super) fn table(t: &mut TrimMesh) {
    // The umbrella is square, centered seven units beyond the stem.
    let hub = p(0., 293., 7.);
    let corners = [
        (-100., -93.),
        (0., -93.),
        (101., -93.),
        (101., 7.),
        (101., 107.),
        (0., 107.),
        (-100., 107.),
        (-100., 7.),
    ];
    let rim = |i: usize| {
        let (x, z) = corners[i % 8];
        p(x, 259., z)
    };
    for i in 0..8 {
        let a = rim(i);
        let b = rim(i + 1);
        t.rod(a, hub, 2.2, Ivory);
        t.rod(a, b, 2.3, Crimson);
        t.rod(a - Vec3::Y * 17., b - Vec3::Y * 17., 2.4, Ivory);
        t.rod(
            a.lerp(hub, 0.22) - Vec3::Y * 5.,
            p(0., 221., 0.),
            1.75,
            Steel,
        );
    }
    t.rod(hub - Vec3::Y * 5., hub + Vec3::Y * 6., 10., Brass);
    t.rod(p(0., 133., 0.), p(0., 286., 0.), 5., Steel);
    t.rod(p(0., 136., 0.), p(0., 144., 0.), 17., Nickel);
    for i in 0..24 {
        let at = |i: i32| {
            let (s, c) = (TAU * i as f32 / 24.).sin_cos();
            p(c * 103.5, 131., s * 103.5 - 3.)
        };
        t.rod(at(i), at(i + 1), 6., Steel);
    }
    for x in [-69., 69.] {
        for z in [-67., 62.] {
            t.rod(p(x, 2., z), p(x, 127., z), 5., Nickel);
            t.rod(p(x, 0., z), p(x, 10., z), 7., Gasket);
        }
    }
}

pub(super) fn chair(t: &mut TrimMesh) {
    for s in [-1., 1.] {
        let foot = p(40., 1., s * 41.);
        let knee = p(27., 73., s * 36.);
        let seat = p(-46., 73., s * 36.);
        t.rod(foot, knee, 3., Steel);
        t.rod(knee, p(45., 157., s * 38.), 3.4, Nickel);
        t.rod(seat, knee, 4., Steel);
        t.rod(p(-46., 1., s * 40.), seat, 3., Nickel);
        t.rod(p(-46., 3., s * 40.), foot + Vec3::Y * 2., 3., Gasket);
    }
    t.rod(p(45., 158., -38.), p(45., 158., 38.), 4.5, Steel);
    t.plate(p(-46., 73., 0.), p(9., 9., 78.), 3., Brass);
}

pub(super) fn cart(t: &mut TrimMesh) {
    // The source cart carries two tall bottles and a small sunshade.
    let top = p(0., 385., -16.);
    let corner = |s: f32, d: f32| p(145.5 * s, 338., 146. * d - 17.);
    for s in [-1., 1.] {
        for d in [-1., 1.] {
            t.rod(corner(s, d), top, 2.6, Ivory);
            t.rod(corner(s, d) - 27. * Vec3::Y, corner(s, d), 3., Crimson);
        }
        for y in [0., 27.] {
            let drop = Vec3::Y * y;
            let metal = if y == 0. { Crimson } else { Ivory };
            t.rod(corner(s, -1.) - drop, corner(s, 1.) - drop, 3., metal);
            t.rod(corner(-1., s) - drop, corner(1., s) - drop, 3., metal);
        }
        let x = 13. + 58. * s;
        t.plate(p(x, 180., 0.), p(7., 10., 371.), 2., Nickel);
        t.plate(p(x, 119., -34.), p(6., 6., 301.), 2., Steel);
        for z in [-125., 112.] {
            t.plate(p(x, 121., z), p(8., 120., 9.), 2., Steel);
        }
        t.plate(p(13., 181., s * 183.), p(121., 12., 9.), 3., Steel);
    }
    t.rod(p(2., 184., -16.), top, 6., Nickel);
    t.rod(top - Vec3::Y * 6., top + Vec3::Y * 9., 13., Brass);
    // Distinct red and mustard caps, on the original bottle centers.
    for (x, z, paint) in [(30., -79.5, Crimson), (50., -107.5, Enamel)] {
        t.rod(p(x, 220., z), p(x, 228., z), 13., paint);
        t.rod(p(x, 228., z), p(x, 237., z), 4., Ivory);
    }
    t.plate(p(13., 182., 60.), p(105., 6., 95.), 2., Steel);
    for i in -4..=4 {
        let z = 60. + 9. * i as f32;
        t.plate(p(13., 186., z), p(90., 4., 5.), 1., Gunmetal);
    }
}

pub(super) fn awning(t: &mut TrimMesh) {
    for x in [-182., 182.] {
        t.rod(p(x, 4., -142.), p(x, 466., -142.), 7.5, Steel);
        t.plate(p(x, 10., -142.), p(28., 20., 28.), 4., Gunmetal);
        t.rod(p(x, 401., -142.), p(x, 578., 136.), 5., Nickel);
    }
    t.plate(p(0., 398., -146.), p(378., 14., 14.), 3., Gunmetal);
    t.plate(p(0., 391., -146.), p(361., 6., 9.), 2., Amber);
    for x in [-184., 0., 184.] {
        t.rod(p(x, 479., -146.), p(x, 588., 146.), 4., Ivory);
    }
}

// Extract the trim lines from each shop instead of assuming that all
// storefronts have the same depth or even run along the same world axis.
pub(super) fn lintels(t: &mut TrimMesh, points: impl Iterator<Item = Vec3>) {
    let mut row = Vec::new();
    for v in points.filter(|v| (v.y - 599.).abs() < 2.) {
        if !row.contains(&v) {
            row.push(v);
        }
    }
    for (i, &a) in row.iter().enumerate() {
        for &b in &row[i + 1..] {
            let d = (b - a).abs();
            if d.x.max(d.z) < 190. || d.x.min(d.z) > 2. {
                continue;
            }
            if row.iter().any(|q| {
                *q != a && *q != b && (q.distance(a) + q.distance(b) - a.distance(b)).abs() < 0.1
            }) {
                continue;
            }
            let lower = Vec3::Y * 199.;
            t.strip(a - Vec3::Y * 8., b - Vec3::Y * 8., 15., 14., Gunmetal);
            t.strip(a - lower, b - lower, 17., 18., Steel);
            t.strip(
                a - lower - 9. * Vec3::Y,
                b - lower - 9. * Vec3::Y,
                5.,
                15.,
                Cold,
            );
        }
    }
}

pub(super) fn frame(t: &mut TrimMesh, (lo, hi): (Vec3, Vec3)) {
    // METGATE1, its raised remnant, and the 12GATE2 door are flat panels
    // with masked openings. Stay on the outer rim, leaving holes intact.
    let size = hi - lo;
    let along_z = size.x < 1. && (size.z - 766.).abs() < 2.;
    let along_x = size.z < 1. && (size.x - 803.).abs() < 2.;
    if !(along_z || along_x) || size.y < 340. {
        return;
    }
    let span = if along_z {
        Vec3::Z * size.z
    } else {
        Vec3::X * size.x
    };
    let up = Vec3::Y * size.y;
    for side in [lo, lo + span] {
        t.strip(side, side + up, 22., 22., Gunmetal);
        for y in [34., size.y - 34.] {
            t.plate(side + Vec3::Y * y, p(29., 44., 29.), 5., Steel);
            t.plate(side + Vec3::Y * (y + 4.), p(31., 7., 31.), 2., Brass);
        }
    }
    t.strip(lo + up, hi, 24., 25., Steel);
    t.strip(lo + up - Vec3::Y * 12., hi - Vec3::Y * 12., 6., 17., Amber);
    // The original bottom edge defines the opening, including when the
    // shutter is raised. Place the full 17-unit section above that edge.
    let lip = lo + Vec3::Y * 8.5;
    t.strip(lip, lip + span, 12., 17., Gunmetal);
}

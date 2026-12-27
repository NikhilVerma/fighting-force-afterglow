//! Narrow sporting capitals with a clipped corner and an italic cut. Each
//! contour sits on a 10 by 12 drawing grid. Counters wind against the face.
//! The projector positions the lettering with the PC packet stream.

use super::{HudLetter, SCALE, WIDTH};
use ab_glyph_rasterizer::{Rasterizer, point};

type Contour = &'static [(u8, u8)];
#[rustfmt::skip]
fn contours(ascii:u8) -> &'static [Contour] {
    match ascii.to_ascii_uppercase() {
        b'A' => &[&[(0,12),(3,0),(7,0),(10,12),(7,12),(7,10),(3,10),(3,12)], &[(4,7),(6,7),(5,2)]],
        b'B' => &[&[(0,0),(8,0),(10,2),(10,5),(9,6),(10,7),(10,10),(8,12),(0,12)],&[(3,2),(3,5),(6,5),(7,4),(7,3),(6,2)],&[(3,7),(3,10),(6,10),(7,9),(7,8),(6,7)]],
        b'C' => &[&[(0,3),(3,0),(8,0),(10,2),(10,5),(7,5),(7,3),(4,3),(3,4),(3,9),(7,9),(7,7),(10,7),(10,10),(8,12),(2,12),(0,10)]],
        b'D' => &[&[(0,0),(7,0),(10,3),(10,9),(7,12),(0,12)],&[(3,3),(3,9),(6,9),(7,8),(7,4),(6,3)]],
        b'E' => &[&[(0,0),(10,0),(9,3),(3,3),(3,5),(8,5),(8,7),(3,7),(3,9),(10,9),(9,12),(0,12)]],
        b'F' => &[&[(0,0),(10,0),(9,3),(3,3),(3,5),(8,5),(8,8),(3,8),(3,12),(0,12)]],
        b'G' => &[&[(0,3),(3,0),(10,0),(9,3),(4,3),(3,4),(3,9),(7,9),(7,7),(5,7),(5,5),(10,5),(10,10),(8,12),(2,12),(0,10)]],
        b'H' => &[&[(0,0),(3,0),(3,5),(7,5),(7,0),(10,0),(10,12),(7,12),(7,8),(3,8),(3,12),(0,12)]],
        b'I' => &[&[(1,0),(9,0),(9,12),(1,12)]],
        b'J' => &[&[(4,0),(10,0),(10,9),(7,12),(2,12),(0,10),(0,7),(3,7),(3,9),(6,9),(7,8),(7,3),(4,3)]],
        b'K' => &[&[(0,0),(3,0),(3,5),(7,0),(10,0),(6,6),(10,12),(6,12),(3,7),(3,12),(0,12)]],
        b'L' => &[&[(0,0),(3,0),(3,9),(10,9),(9,12),(0,12)]],
        b'M' => &[&[(0,0),(3,0),(5,5),(7,0),(10,0),(10,12),(7,12),(7,6),(5,10),(3,6),(3,12),(0,12)]],
        b'N' => &[&[(0,0),(3,0),(7,7),(7,0),(10,0),(10,12),(7,12),(3,5),(3,12),(0,12)]],
        b'O' | b'0' => &[&[(0,3),(3,0),(8,0),(10,2),(10,9),(7,12),(2,12),(0,10)],&[(3,4),(3,9),(6,9),(7,8),(7,3),(4,3)]],
        b'P' => &[&[(0,0),(8,0),(10,2),(10,6),(8,8),(3,8),(3,12),(0,12)],&[(3,3),(3,5),(7,5),(7,3)]],
        b'Q' => &[&[(0,3),(3,0),(8,0),(10,2),(10,9),(9,10),(10,12),(7,12),(6,11),(2,11),(0,9)],&[(3,4),(3,8),(5,8),(4,6),(7,6),(7,3),(4,3)]],
        b'R' => &[&[(0,0),(8,0),(10,2),(10,6),(8,8),(10,12),(7,12),(5,8),(3,8),(3,12),(0,12)],&[(3,3),(3,5),(7,5),(7,3)]],
        b'S' | b'5' => &[&[(0,2),(2,0),(10,0),(9,3),(3,3),(3,5),(8,5),(10,7),(10,10),(8,12),(0,12),(1,9),(7,9),(7,7),(2,7),(0,5)]],
        b'T' => &[&[(0,0),(10,0),(10,3),(7,3),(7,12),(3,12),(3,3),(0,3)]],
        b'U' => &[&[(0,0),(3,0),(3,9),(6,9),(7,8),(7,0),(10,0),(10,9),(7,12),(2,12),(0,10)]],
        b'V' => &[&[(0,0),(3,0),(5,9),(7,0),(10,0),(7,12),(3,12)]],
        b'W' => &[&[(0,0),(2,0),(3,7),(4,2),(6,2),(7,7),(8,0),(10,0),(9,12),(6,12),(5,7),(4,12),(1,12)]],
        b'X' => &[&[(0,0),(4,0),(5,4),(7,0),(10,0),(7,6),(10,12),(6,12),(5,8),(3,12),(0,12),(3,6)]],
        b'Y' => &[&[(0,0),(3,0),(5,5),(7,0),(10,0),(7,8),(7,12),(3,12),(3,8)]],
        b'Z' => &[&[(0,0),(10,0),(10,3),(4,9),(10,9),(9,12),(0,12),(0,9),(6,3),(0,3)]],
        b'1' => &[&[(2,2),(5,0),(8,0),(8,9),(10,9),(10,12),(1,12),(1,9),(4,9),(4,4),(2,5)]],
        b'2' => &[&[(0,2),(2,0),(8,0),(10,2),(10,5),(8,7),(3,8),(3,9),(10,9),(9,12),(0,12),(0,7),(2,5),(7,4),(7,3),(0,3)]],
        b'3' => &[&[(0,0),(8,0),(10,2),(10,5),(9,6),(10,7),(10,10),(8,12),(0,12),(1,9),(7,9),(7,7),(3,7),(3,5),(7,5),(7,3),(0,3)]],
        b'4' => &[&[(1,0),(4,0),(3,6),(6,6),(6,2),(9,2),(9,6),(10,6),(10,9),(9,9),(9,12),(6,12),(6,9),(0,9)]],
        b'6' => &[&[(0,3),(3,0),(10,0),(9,3),(4,3),(3,4),(3,5),(8,5),(10,7),(10,10),(8,12),(2,12),(0,10)],&[(3,7),(3,9),(7,9),(7,7)]],
        b'7' => &[&[(0,0),(10,0),(10,3),(5,12),(1,12),(6,3),(0,3)]],
        b'8' => &[&[(0,2),(2,0),(8,0),(10,2),(10,5),(9,6),(10,7),(10,10),(8,12),(2,12),(0,10),(0,7),(1,6),(0,5)],&[(3,2),(3,5),(7,5),(7,2)],&[(3,7),(3,10),(7,10),(7,7)]],
        b'9' => &[&[(0,2),(2,0),(8,0),(10,2),(10,9),(7,12),(0,12),(1,9),(6,9),(7,8),(7,7),(2,7),(0,5)],&[(3,3),(3,5),(7,5),(7,3)]],
        _ => &[],
    }
}

// Coverage is linear and output is straight-alpha RGBA, as in SourceHudArt.
fn composite(dst: &mut [u8], fill: [f32; 3], opacity: f32) {
    let visible = opacity.clamp(0., 1.);
    let behind = dst[3] as f32 / 255. * (1. - visible);
    let coverage = visible + behind;
    if coverage > 0.0 {
        for c in 0..3 {
            dst[c] = ((fill[c] * visible + dst[c] as f32 * behind) / coverage).round() as u8;
        }
        dst[3] = (coverage * 255.).round() as u8;
    }
}

pub(super) fn paint(cells: &[HudLetter], pixels: &mut [u8]) {
    if cells.is_empty() {
        return;
    }
    let stride = WIDTH * SCALE;
    let scale = SCALE as f32;
    let height = pixels.len() / (stride * 4);
    // Accumulate one face mask first, so a neighboring letter can never
    // overwrite the slant of the previous one with its own drop shadow.
    let mut face = vec![0.0_f32; stride * height];
    let mut stamp = Rasterizer::new(1, 1);
    let mut baseline = vec![0.0_f32; height];
    let mut low = height;
    let mut high = 0;
    for &cell in cells {
        let size = if cell.ascii == b'x' { 0.73 } else { 1.0 };
        let body = 7.4 * size * scale;
        let width = (cell.advance as f32 - 1.35).max(2.0) * scale * size;
        let slope = body * 0.30;
        let left = cell.x * SCALE as i32;
        let top = cell.y * SCALE as i32 + ((1. - size) * scale * 5.).round() as i32;
        stamp.reset((width + slope + 2.0).ceil() as usize, body.ceil() as usize);
        let project = |(x, y): (u8, u8)| {
            let t = y as f32 / 12.;
            point(0.6 + width * (x as f32 / 10.) + slope * (1. - t), t * body)
        };
        for shape in contours(cell.ascii) {
            let mut prev = project(*shape.last().unwrap());
            for &corner in *shape {
                let next = project(corner);
                stamp.draw_line(prev, next);
                prev = next;
            }
        }
        stamp.for_each_pixel_2d(|x, y, coverage| {
            let ix = (left + x as i32) as usize;
            let iy = (top + y as i32) as usize;
            if coverage > 0.001 && ix < stride && iy < height {
                let mark = &mut face[iy * stride + ix];
                *mark = mark.max(coverage.min(1.));
                baseline[iy] = (y as f32 + 0.5) / body;
                low = low.min(iy);
                high = high.max(iy);
            }
        });
    }
    let shade = [12., 9., 25.];
    for y in low.saturating_sub(3)..(high + 9).min(height) {
        for x in 0..stride {
            let i = y * stride + x;
            let at = |dx: i32, dy: i32| {
                let u = (x as i32 + dx) as usize;
                let v = (y as i32 + dy) as usize;
                if u < stride && v < height {
                    face[v * stride + u]
                } else {
                    0.
                }
            };
            let core = face[i];
            let shadow = at(-2, -5).max(at(0, -4)).max(at(-1, -6));
            let outline = at(2, 0)
                .max(at(-2, 0))
                .max(at(0, 2))
                .max(at(0, -2))
                .max(at(0, -3));
            if shadow + outline + core < 0.001 {
                continue;
            }
            let dst = &mut pixels[4 * i..4 * i + 4];
            composite(dst, shade, (shadow * 0.84).max(outline * 0.92));
            if core > 0.0 {
                let h = baseline[y];
                let top = (core - at(0, -2)).max(0.);
                let bottom = (core - at(0, 2)).max(0.);
                let bevel = top * 52. - bottom * 51.;
                let gold = if h < 0.53 {
                    h * 0.81
                } else {
                    1.0 - (h - 0.53) * 1.48
                };
                composite(
                    dst,
                    [
                        255. + bevel - 38. * gold,
                        252. + bevel - 85. * gold,
                        222. + bevel - 111. * gold,
                    ],
                    core,
                );
            }
        }
    }
}


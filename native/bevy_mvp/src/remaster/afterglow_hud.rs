//! Use the source text and health packets (00444830, 00444e80, 004463c0 /
//! 00446720) for a higher-resolution projection. Keep the source handles
//! intact for classic mode and fall back to their contours for unknown art.

#[path = "afterglow_lettering.rs"]
mod lettering;

use crate::{
    cinematic_view_isolation::GameplayHudRoot,
    presentation::{
        SourceAmmoImage, SourceAmmoState, SourceGameOverImage, SourceHudImage, SourceHudState,
    },
    remaster_rendering::RemasterRenderingSettings,
    source_hud::{HudLetter, SourceHudArt, WIDTH},
};
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

pub(super) struct HudArtPlugin;

impl Plugin for HudArtPlugin {
    fn build(&self, app: &mut App) {
        // presentation::update_hud finishes the PC canvases in Update. Bind
        // them before Bevy measures UI images, in the very same display frame.
        app.add_systems(PostUpdate, bind.before(bevy::ui::UiSystems::Content));
    }
}

const SCALE: usize = 6;

#[derive(Default)]
struct Strip {
    source: Option<Handle<Image>>,
    display: Option<Handle<Image>>,
    previous: Vec<u8>,
}

#[derive(bevy::ecs::system::SystemParam)]
struct PrintedText<'w> {
    art: Option<Res<'w, SourceHudArt>>,
    player: Option<Res<'w, SourceHudState>>,
    ammo: Option<Res<'w, SourceAmmoState>>,
}

#[derive(Clone, Copy)]
enum Panel {
    Status,
    Weapon,
    Caption,
}

impl PrintedText<'_> {
    fn substrate(&self, panel: Panel, letters: &mut Vec<HudLetter>) -> Option<Vec<u8>> {
        let art = self.art.as_ref()?;
        let player = self.player.as_ref()?;
        if !player.solo() {
            return None;
        }
        match panel {
            Panel::Status => player.letter_layer(art, letters),
            Panel::Weapon => art
                .ammo_with_letters(self.ammo.as_ref()?.last_rendered?, Some(letters))
                .ok(),
            Panel::Caption => art.caption_with_letters(Some(letters)).ok(),
        }
    }
}

fn bind(
    print: PrintedText,
    settings: Res<RemasterRenderingSettings>,
    hud: Option<Res<SourceHudImage>>,
    ammo: Option<Res<SourceAmmoImage>>,
    caption: Option<Res<SourceGameOverImage>>,
    mut nodes: Query<&mut ImageNode, With<GameplayHudRoot>>,
    mut images: ResMut<Assets<Image>>,
    mut cache: Local<[Strip; 3]>,
) {
    let sources = [
        (Panel::Status, hud.as_ref().map(|s| &s.0)),
        (Panel::Weapon, ammo.as_ref().map(|s| &s.0)),
        (Panel::Caption, caption.as_ref().map(|s| &s.image)),
    ];
    for (strip, (panel, source)) in cache.iter_mut().zip(sources) {
        if !settings.stylized() && strip.source.is_none() {
            continue;
        }
        let previous = strip.display.clone();
        let original = strip.source.clone();
        let target = match source {
            Some(handle) if settings.stylized() => {
                strip.refresh(handle, &mut images, panel, &print)
            }
            _ => {
                *strip = Strip::default();
                source.or(original.as_ref()).cloned()
            }
        };
        let Some(target) = target else { continue };
        for mut node in &mut nodes {
            if node.image != target
                && [source, original.as_ref(), previous.as_ref()].contains(&Some(&node.image))
            {
                node.image = target.clone();
            }
        }
    }
}

impl Strip {
    fn refresh(
        &mut self,
        handle: &Handle<Image>,
        images: &mut ResMut<Assets<Image>>,
        panel: Panel,
        print: &PrintedText,
    ) -> Option<Handle<Image>> {
        let image = images.get(handle)?;
        let data = image.data.as_deref()?;
        let height = image.height() as usize;
        if image.texture_descriptor.format != TextureFormat::Rgba8UnormSrgb
            || image.width() as usize != WIDTH
            || height == 0
            || data.len() != WIDTH * height * 4
        {
            return Some(handle.clone());
        }
        if self.source.as_ref() != Some(handle)
            || self.previous.len() != data.len()
            || self.display.as_ref().is_some_and(|id| !images.contains(id))
        {
            self.source = Some(handle.clone());
            self.previous.clear();
            self.display = None;
        }
        // Paired HUD paint also submits identical buffers. Compare the small
        // strips directly so those writes don't trigger any redraw or upload.
        if self.previous != data {
            self.previous.clear();
            self.previous.extend_from_slice(data);
            if data.iter().all(|&byte| byte == 0) {
                self.display = None;
            } else {
                let mut cells = vec![];
                let substrate = print
                    .substrate(panel, &mut cells)
                    .filter(|base| base.len() == self.previous.len());
                let paint = |pixels: &mut [u8]| {
                    reconstruct(substrate.as_deref().unwrap_or(&self.previous), pixels);
                    if substrate.is_some() {
                        lettering::paint(&cells, pixels);
                    }
                };
                if let Some(id) = self.display.as_ref() {
                    let mut out = images.get_mut(id)?;
                    paint(out.data.as_mut()?);
                    return Some(id.clone());
                }
                let mut pixels = vec![0; self.previous.len() * SCALE * SCALE];
                paint(&mut pixels);
                let mut out = Image::new(
                    Extent3d {
                        width: (WIDTH * SCALE) as u32,
                        height: (height * SCALE) as u32,
                        depth_or_array_layers: 1,
                    },
                    TextureDimension::D2,
                    pixels,
                    TextureFormat::Rgba8UnormSrgb,
                    RenderAssetUsages::default(),
                );
                out.sampler = ImageSampler::linear();
                self.display = Some(images.add(out));
            }
        }
        Some(self.display.as_ref().unwrap_or(handle).clone())
    }
}

// Fit a short chamfer only where a staircase supports it. The original
// straight edges never shift, even next to a one-texel gap between letters.
#[derive(Clone, Copy)]
enum Contour {
    Flat(f32),
    Straight(Vec2),
    Corner {
        direction: Vec2,
        sign: f32,
        trim: f32,
    },
    Diagonal(bool),
}

impl Contour {
    fn trace(mask: [bool; 16]) -> Self {
        let corners = [5, 6, 9, 10];
        let [a, b, c, d] = corners.map(|i| mask[i]);
        let count = [a, b, c, d].into_iter().filter(|&v| v).count();
        if count == 0 {
            return Self::Flat(0.);
        }
        if count == 4 {
            return Self::Flat(1.);
        }
        if count == 2 {
            let sign = if a { 1. } else { -1. };
            if a == b {
                return Self::Straight(Vec2::Y * sign);
            }
            if a == c {
                return Self::Straight(Vec2::X * sign);
            }
            return Self::Diagonal(a);
        }

        let inside = count == 1;
        let i = corners.into_iter().find(|&i| mask[i] == inside).unwrap() as i32;
        let dx = if i % 4 == 1 { 1 } else { -1 };
        let dy = if i < 8 { 4 } else { -4 };
        let same = |offset: i32| mask[(i + offset) as usize] == inside;
        let trim = match (same(dx - dy), same(dy - dx)) {
            (true, true) => 0.50,
            (true, false) | (false, true) => 0.30,
            _ if same(-dx) && same(-dy) => 0.0,
            _ => 0.12,
        };
        Self::Corner {
            direction: Vec2::new(dx as f32, dy as f32 / 4.),
            sign: if inside { 1. } else { -1. },
            trim,
        }
    }

    fn coverage(self, p: Vec2) -> f32 {
        let delta = Vec2::splat(0.5) - p;
        let distance = match self {
            Self::Flat(value) => return value,
            Self::Straight(axis) => delta.dot(axis),
            Self::Corner {
                direction,
                sign,
                trim,
            } => {
                let q = delta * direction;
                let cut = (q.x + q.y - trim) * std::f32::consts::FRAC_1_SQRT_2;
                q.min_element().min(cut) * sign
            }
            Self::Diagonal(down) => {
                // Two touches across a corner support a fine join. Filling
                // the entire diagonal would close the narrow counters.
                let q = if down {
                    delta
                } else {
                    Vec2::new(delta.x, -delta.y)
                };
                let square = q.min_element().max((-q).min_element());
                square.max((0.20 - (q.x - q.y).abs()) * std::f32::consts::FRAC_1_SQRT_2)
            }
        };
        (0.5 + distance * SCALE as f32).clamp(0., 1.)
    }
}

type Pixel = [u8; 4];

// The source PC fill palettes in pc_hud_health have at least 127 levels
// between their brightest and darkest channels, even on the reverse bar.
// The sampled HAWK metal highlights reach 91. Keep the fill contiguous
// with the straight burgundy and silver edges from descriptor 118.
fn ramp([r, g, b, a]: Pixel) -> bool {
    a != 0 && r.max(g).max(b) - r.min(g).min(b) >= 96
}

fn rule(p: Pixel) -> bool {
    ramp(p) || matches!(p, [16, 0, 0, 255] | [58, 57, 58, 255])
}

// Separate the dark bronze bevel from the lighter lettering. Their join is
// just one texel at the A/W and x/2 boundaries of the original PC strip.
fn layer([r, g, b, a]: Pixel) -> u8 {
    match (a, r.max(g).max(b)) {
        (0, _) => 0,
        (_, 0..=24) => 1,
        (_, 25..=105) => 2,
        _ => 3,
    }
}

fn tint(pixel: Pixel) -> Vec3 {
    let [r, g, b, _] = pixel;
    let rgb = Vec3::new(r as f32, g as f32, b as f32);
    if layer(pixel) == 3 && !ramp(pixel) {
        // Lift midtones on the face, preserving the PC highlights and
        // the darker recessed edge without changing the stroke width.
        rgb * 0.67 + Vec3::new(84., 74., 60.)
    } else {
        rgb
    }
}

fn shade([a, b, c, d]: [Vec4; 4], p: Vec2) -> Vec3 {
    let color = a.lerp(b, p.x).lerp(c.lerp(d, p.x), p.y);
    color.truncate() / color.w.max(0.00001)
}

fn straight_sample(texels: [Pixel; 4], p: Vec2) -> Pixel {
    let row = if p.y < 0.5 { 0 } else { 2 };
    let (left, right) = (texels[row], texels[row + 1]);
    let sample = if p.x < 0.5 { left } else { right };
    let color = if ramp(left) && ramp(right) {
        tint(left).lerp(tint(right), p.x)
    } else {
        tint(sample)
    };
    [
        color.x.round() as u8,
        color.y.round() as u8,
        color.z.round() as u8,
        sample[3],
    ]
}

fn reconstruct(input: &[u8], output: &mut [u8]) {
    let src: &[Pixel] = bytemuck::cast_slice(input);
    let dst: &mut [Pixel] = bytemuck::cast_slice_mut(output);
    let height = src.len() / WIDTH;
    let stride = WIDTH * SCALE;
    dst.fill([0; 4]);
    let sample = |x: i32, y: i32| {
        let x = x.clamp(0, WIDTH as i32 - 1) as usize;
        let y = y.clamp(0, height as i32 - 1) as usize;
        src[y * WIDTH + x]
    };

    for y in -1..height as i32 {
        for x in -1..WIDTH as i32 {
            let texels = [
                sample(x, y),
                sample(x + 1, y),
                sample(x, y + 1),
                sample(x + 1, y + 1),
            ];
            if texels.iter().all(|p| p[3] == 0) {
                continue;
            }
            let ring: [Pixel; 16] =
                std::array::from_fn(|i| sample(x + (i % 4) as i32 - 1, y + (i / 4) as i32 - 1));
            let straight = texels.into_iter().any(rule) || ring[..4].iter().any(|&p| rule(p));
            let layers = ring.map(layer);
            let contours = [1, 2, 3].map(|level| Contour::trace(layers.map(|l| l >= level)));
            let colors = [1, 2, 3].map(|level| {
                texels.map(|p| {
                    if layer(p) == level {
                        tint(p).extend(1.)
                    } else {
                        Vec4::ZERO
                    }
                })
            });
            for v in 0..SCALE {
                let py = (y * SCALE as i32 + (v + SCALE / 2) as i32) as usize;
                if py >= height * SCALE {
                    continue;
                }
                for u in 0..SCALE {
                    let px = (x * SCALE as i32 + (u + SCALE / 2) as i32) as usize;
                    if px >= stride {
                        continue;
                    }
                    let p = (Vec2::new(u as f32, v as f32) + 0.5) / SCALE as f32;
                    if straight {
                        dst[py * stride + px] = straight_sample(texels, p);
                        continue;
                    }
                    let lit = contours[2].coverage(p);
                    let metal = contours[1].coverage(p).max(lit);
                    let alpha = contours[0].coverage(p).max(metal);
                    let rgb = if alpha > 0. {
                        (shade(colors[0], p) * (alpha - metal)
                            + shade(colors[1], p) * (metal - lit)
                            + shade(colors[2], p) * lit)
                            / alpha
                    } else {
                        // Extend the hue under the transparent edge for
                        // Bevy's final non-integer, straight-alpha sample.
                        shade(
                            texels.map(|s| {
                                if s[3] == 0 {
                                    Vec4::ZERO
                                } else {
                                    tint(s).extend(1.)
                                }
                            }),
                            p,
                        )
                    };
                    dst[py * stride + px] = [
                        rgb.x.round() as u8,
                        rgb.y.round() as u8,
                        rgb.z.round() as u8,
                        (255. * alpha).round() as u8,
                    ];
                }
            }
        }
    }
}



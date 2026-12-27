//! CPU admission for display-encoded translucent geometry on a Bevy view.
use bevy::{
    math::{Mat4, Vec2, Vec4},
    prelude::{Handle, Image},
};

#[derive(Clone, Copy, Debug)]
pub(crate) struct NativeReverseDepth(f32);

impl NativeReverseDepth {
    pub(crate) fn from_view_distance(
        view_distance: f32,
        clip_from_view: Mat4,
    ) -> Result<Self, &'static str> {
        if !(view_distance.is_finite() && view_distance > 0.0) {
            return Err("projected polygon has invalid positive view distance");
        }
        let clip = clip_from_view * Vec4::new(0.0, 0.0, -view_distance, 1.0);
        Self::new(clip.z / clip.w)
    }

    pub(crate) fn new(reverse_z: f32) -> Result<Self, &'static str> {
        if !(0.0..=1.0).contains(&reverse_z) {
            return Err("projected polygon is outside native depth range");
        }
        Ok(Self(reverse_z))
    }

    pub(crate) fn get(self) -> f32 {
        self.0
    }
}

/// Display-encoded RGB and linear opacity. Gradients interpolate these
/// encoded endpoint values directly in screen space.
#[derive(Clone, Copy, Debug)]
pub(crate) struct EncodedDiffuse(Vec4);

impl EncodedDiffuse {
    pub(crate) fn from_rgba8(bytes: [u8; 4]) -> Self {
        Self(Vec4::from_array(
            bytes.map(|channel| f32::from(channel) / 255.0),
        ))
    }

    pub(crate) fn white(alpha: f32) -> Self {
        Self(Vec4::new(1.0, 1.0, 1.0, alpha))
    }

    pub(crate) fn get(self) -> Vec4 {
        self.0
    }
}

/// Camera-local viewport UV is independent of this view's render-target rect.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ProjectedVertex {
    pub(crate) viewport_uv: Vec2,
    pub(crate) reverse_depth: NativeReverseDepth,
    pub(crate) reciprocal_w: f32,
    pub(crate) texture_uv: Vec2,
    pub(crate) diffuse: EncodedDiffuse,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PolygonSurface {
    Textured(Handle<Image>),
    Solid,
}

#[derive(Clone)]
pub(crate) struct ProjectedPolygon {
    pub(crate) fan: [ProjectedVertex; 4],
    pub(crate) surface: PolygonSurface,
    /// The common source painter key. Higher signed values are farther away.
    /// This is never sampled against the native camera depth buffer.
    pub(crate) order_depth: f32,
    /// Monotonic within a camera frame, including all admitted producers.
    /// Later submissions precede older ones when painter keys are equal.
    pub(crate) submission: u64,
}

/// Groups adjacent surfaces only after the global polygon ordering is fixed.
/// Grouping by texture first changes visible overlapping translucent draws.
pub(crate) fn prepare_order(rows: &mut [ProjectedPolygon]) -> Result<(), &'static str> {
    if rows.iter().any(|row| {
        !row.order_depth.is_finite()
            || row.fan.iter().any(|vertex| {
                !vertex.viewport_uv.is_finite()
                    || !vertex.texture_uv.is_finite()
                    || !vertex.reciprocal_w.is_finite()
                    || vertex.reciprocal_w <= 0.0
                    || !vertex.diffuse.0.is_finite()
                    || vertex.diffuse.0.min_element() < 0.0
                    || vertex.diffuse.0.max_element() > 1.0
            })
    }) {
        return Err("projected polygon has invalid geometry or color");
    }
    rows.sort_by(|left, right| {
        // D3D float comparisons treat both zero sign bits as equal.
        let depth = right.order_depth.partial_cmp(&left.order_depth).unwrap();
        depth.then_with(|| right.submission.cmp(&left.submission))
    });
    Ok(())
}



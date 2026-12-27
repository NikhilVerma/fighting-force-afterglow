//! Native camera representation of426DE0's explicit viewport. Source material
//! separately writes its screen-linear depth; a4x4 perspective matrix cannot
//! express both original XY/RHW and linear screen Z. No artificial source near.
use bevy::{
    camera::{CameraProjection, SubCameraView},
    math::Vec3A,
    prelude::*,
};
use fighting_force_pc_core::pc_model_vertices::ModelVertexView;
#[derive(Clone, Debug)]
pub(crate) struct SourcePerspectiveProjection {
    focal: [f32; 2],
    center: [f32; 2],
    bounds: [f32; 2],
    near: f32,
    far: f32,
    depth_scale: f32,
}
impl SourcePerspectiveProjection {
    pub(crate) fn from_view(v: ModelVertexView) -> Result<Self, String> {
        if !v.scale.iter().all(|x|x.is_finite()&&*x>0.)||!v.reciprocal_scale.is_finite()||v.reciprocal_scale<=0.{return Err("invalid source focal or reciprocal scale".into())}
        let p = Self {
            focal: [
                2. * v.scale[0] * v.reciprocal_scale / v.bounds[0],
                2. * v.scale[1] * v.reciprocal_scale / v.bounds[1],
            ],
            center: [
                2. * v.center[0] / v.bounds[0] - 1.,
                1. - 2. * v.center[1] / v.bounds[1],
            ],
            bounds: v.bounds,
            near: v.near,
            far: v.far,
            depth_scale: v.depth_scale,
        };
        p.validate()?;
        Ok(p)
    }
    pub(crate) fn validate(&self) -> Result<(), String> {
        if !self
            .focal
            .iter()
            .chain(self.bounds.iter())
            .all(|v| v.is_finite() && *v > 0.)
            || !self.center.iter().all(|v| v.is_finite())
            || !self.near.is_finite()
            || self.near < 0.
            || !self.far.is_finite()
            || self.far <= self.near
            || !self.depth_scale.is_finite()
            || self.depth_scale <= 0.
            || !(self.depth_scale * 256.).recip().is_finite()
            || (self.depth_scale * 256.).recip() <= 0.
        {
            return Err("invalid source perspective viewport".into());
        }
        Ok(())
    }
    pub(crate) fn source_depth_scale(&self) -> f32 {
        self.depth_scale
    }
    pub(crate) fn source_bounds(&self) -> [f32; 2] {
        self.bounds
    }
    pub(crate) fn source_near(&self) -> f32 {
        self.near
    }
    pub(crate) fn source_far(&self) -> f32 {
        self.far
    }
}
impl CameraProjection for SourcePerspectiveProjection {
    fn get_clip_from_view(&self) -> Mat4 {
        // Reference is derived from source depth normalization, not a near
        // clipping choice. CinematicMaterial MUST replace Z before raster.
        Mat4::from_cols(
            Vec4::new(self.focal[0], 0., 0., 0.),
            Vec4::new(0., self.focal[1], 0., 0.),
            Vec4::new(-self.center[0], -self.center[1], 0., -1.),
            Vec4::new(0., 0., (self.depth_scale * 256.).recip(), 0.),
        )
    }
    fn get_clip_from_view_for_sub(&self, s: &SubCameraView) -> Mat4 {
        let full = s.full_size.as_vec2();
        let size = s.size.as_vec2();
        let scale = full / size;
        let offset = Vec2::new(
            (full.x - 2. * s.offset.x - size.x) / size.x,
            (2. * s.offset.y + size.y - full.y) / size.y,
        );
        Mat4::from_cols(
            Vec4::new(scale.x, 0., 0., 0.),
            Vec4::new(0., scale.y, 0., 0.),
            Vec4::Z,
            Vec4::new(offset.x, offset.y, 0., 1.),
        ) * self.get_clip_from_view()
    }
    fn update(&mut self, width: f32, height: f32) {
        // Normalized source focal/center survive resize. Host publishes a new
        // source viewport for integer half-width/4256E0 changes each frame.
        if width.is_finite() && height.is_finite() && width > 0. && height > 0. {
            self.bounds = [width, height];
        }
    }
    fn far(&self) -> f32 {
        self.far / 256.
    }
    fn get_frustum_corners(&self, z_near: f32, z_far: f32) -> [Vec3A; 8] {
        let corner = |x: f32, y: f32, z: f32| {
            Vec3A::new(
                (x - self.center[0]) * (-z) / self.focal[0],
                (y - self.center[1]) * (-z) / self.focal[1],
                z,
            )
        };
        [
            corner(1., -1., z_near),
            corner(1., 1., z_near),
            corner(-1., 1., z_near),
            corner(-1., -1., z_near),
            corner(1., -1., z_far),
            corner(1., 1., z_far),
            corner(-1., 1., z_far),
            corner(-1., -1., z_far),
        ]
    }
}


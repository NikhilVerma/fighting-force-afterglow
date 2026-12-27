//! Source-distance projection; deliberately separate from raster depth bias.



use bevy::{
    asset::{AssetPath, embedded_asset, embedded_path},
    pbr::{ExtendedMaterial, MaterialExtension, MaterialPlugin},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};
pub(crate) type CinematicMaterial = ExtendedMaterial<StandardMaterial, SourceDistanceProjection>;
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct SourceDistanceProjection {
    /// Native metres. PC coordinates at this boundary use 256 units per metre.
    #[uniform(100)]
    pub distance_bias: Vec4,
    /// Encoded source RGB; W=1 only when original hardware fog is enabled.
    #[uniform(101)]
    pub fog_color: Vec4,
    ///Draw-constant encoded source character specularRGB, added before fog.
    #[uniform(102)]
    pub specular_rgb: Vec4,
}
impl SourceDistanceProjection {
    pub(crate) fn from_source_units(bias: i32) -> Self {
        Self {
            distance_bias: Vec4::new(bias as f32 / 256.0, 0., 0., 0.),
            fog_color: Vec4::ZERO,
            specular_rgb: Vec4::ZERO,
        }
    }
}
impl SourceDistanceProjection {
    ///423EA0 terrain emits fixed forward Z=0.99999 and unbiased RHW.
    ///W=1 marks the explicit constant-depth terrain mode; models leave it0.
    pub(crate) fn with_specular_rgb(mut self,rgb:u32)->Self {
        self.specular_rgb=Vec4::new(((rgb>>16)&255)as f32/255.,((rgb>>8)&255)as f32/255.,(rgb&255)as f32/255.,if rgb&0xffffff!=0{1.}else{0.});self
    }
    pub(crate) fn terrain_with_fog(color: Option<u32>) -> Self {
        let mut material = Self::from_source_units(0).with_fog(color);
        material.distance_bias.z = 1.0 - 0.99999_f32;
        material.distance_bias.w = 1.0;
        material
    }
    pub(crate) fn with_source_depth_scale(mut self, scale: Option<f32>) -> Self {
        self.distance_bias.y = scale.unwrap_or(0.) * 256.;
        self
    }
    pub(crate) fn with_fog(mut self, color: Option<u32>) -> Self {
        if let Some(color) = color {
            self.fog_color = Vec4::new(
                ((color >> 16) & 255) as f32 / 255.,
                ((color >> 8) & 255) as f32 / 255.,
                (color & 255) as f32 / 255.,
                1.,
            );
        }
        self
    }
}
impl MaterialExtension for SourceDistanceProjection {
    fn fragment_shader() -> ShaderRef {
        AssetPath::from(format!(
            "embedded://{}",
            embedded_path!("cinematic_fog_fragment.wesl").display()
        ))
        .into()
    }
    fn enable_oit() -> bool {
        false
    }

    fn vertex_shader() -> ShaderRef {
        AssetPath::from(format!(
            "embedded://{}",
            embedded_path!("cinematic_projection.wesl").display()
        ))
        .into()
    }
    // A forward-only source compositor: default prepass/shadow vertices would
    // disagree with the custom projected depth. Do not silently enable them.
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}
pub(crate) struct CinematicProjectionPlugin;
impl Plugin for CinematicProjectionPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "cinematic_projection.wesl");
        embedded_asset!(app, "cinematic_fog_fragment.wesl");
        app.add_plugins(MaterialPlugin::<CinematicMaterial>::default());
    }
}





//! Authored scene snapshot to ordered native model draws.
//! Camera-space source acceptance and world-space GPU transforms stay distinct.
use crate::{cinematic_assets::NativeCinematicAssets, cinematic_track::{CameraSample, ObjectSample}};
use fighting_force_pc_core::{
    pc_cinematic_model_draw::{self, ModelSink},
    pc_model_vertices::{ModelVertexView, PolygonPath},
    pc_model_vertices_mode1::{convert_model_hardware_fog, convert_model_with_color_mode, ModelColorMode},
    pc_scene_matrix::SceneMatrix,
    pc_scene_model_callbacks::{MatrixCommand, ModelSubmission, ObjectAngles},
};

pub(crate) struct SceneObject { pub model: i32, pub pose: ObjectSample }
/// Exact source render parameters, supplied by the prepared scene/view owner.
pub(crate) struct ProjectionPolicy {
    pub viewport: ModelVertexView,
    pub color_mode: ModelColorMode,
    pub hardware_fog: bool,
    pub shade_start: f32,
    pub shade_shift: u8,
}
pub(crate) struct ResolvedModel {
    pub model: i32,
    pub world_matrix: SceneMatrix,
    pub source_depth_bias: i32,
    /// Source diffuse ARGB per original MOD vertex. GPU expansion must retain
    /// the original vertex-index mapping when applying these colors.
    pub vertex_colors: Vec<u32>,
    /// Original specular ARGB: hardware fog visibility is its high byte.
    pub vertex_specular: Vec<u32>,
}
pub(crate) struct ResolvedFrame { pub draws: Vec<ResolvedModel>, pub light_after: u32 }

pub(crate) fn resolve(
    exe: &[u8], assets: &NativeCinematicAssets, camera: CameraSample,
    objects: &[SceneObject], draw_frame: i32, initial_light: u32,
    policy: &ProjectionPolicy,
) -> Result<ResolvedFrame, String> {
    let mut draws = Vec::new();
    let mut light = initial_light;
    for object in objects {
        //439990 terminates on a sentinel, and skips unloaded model pointers
        //before invoking their callback. An ending's hidden37 row is valid.
        if object.model < 0x37 { break; }
        if assets.models.geometry(object.model).is_none() { continue; }
        let binding = assets.cinematic.models()?.iter().find(|b| b.id == object.model)
            .ok_or_else(|| format!("cinematic model {:x} lacks a source draw binding", object.model))?;
        let base = SceneMatrix::stage_object(exe, [camera.yaw, camera.pitch],
            camera.position, object.pose.position, None).map_err(str::to_owned)?;
        let mut world_base = SceneMatrix::identity();
        world_base.translate(object.pose.position);
        world_base.rotate_x(exe, 0x8000).map_err(str::to_owned)?;
        let mut sink = FrameSink { models:&assets.models, policy, world_base, light, draws: &mut draws, exe };
        pc_cinematic_model_draw::draw(exe, binding.draw, object.model,
            ObjectAngles { y: object.pose.yaw, x: object.pose.pitch, z: object.pose.roll },
            draw_frame, base, &mut sink)?;
        light = sink.light;
    }
    Ok(ResolvedFrame { draws, light_after: light })
}
struct FrameSink<'a> {
    models: &'a fighting_force_pc_core::pc_stage_scene_resources::SceneModelCatalog, policy: &'a ProjectionPolicy,
    world_base: SceneMatrix, light: u32, draws: &'a mut Vec<ResolvedModel>, exe: &'a [u8],
}
impl ModelSink for FrameSink<'_> {
    fn light(&self) -> u32 { self.light }
    fn set_light(&mut self, value: u32) { self.light = value; }
    fn submit(&mut self, request: ModelSubmission, camera_matrix: SceneMatrix) -> Result<(), String> {
        let geometry = self.models.geometry(request.model_id)
            .ok_or_else(|| format!("cinematic callback requested unloaded model {:x}", request.model_id))?;
        let mut view = self.policy.viewport;
        view.matrix = camera_matrix.0;
        view.light = request.light as i32;
        let converted = if self.policy.hardware_fog {
            convert_model_hardware_fog(&geometry.vertices, view,
                self.policy.shade_start, self.policy.shade_shift, request.render_flags)
        } else {
            convert_model_with_color_mode(&geometry.vertices, view,
                self.policy.shade_start, self.policy.shade_shift, request.render_flags,
                self.policy.color_mode)
        };
        if converted.polygon_path == PolygonPath::Culled { return Ok(()); }
        //Same accepted-path boundary as the existing stage renderer. Aircraft
        //rotor observes this write synchronously through ModelSink::light.
        self.light = 100;
        let mut world_matrix = self.world_base;
        for command in request.matrix {
            match command {
                MatrixCommand::RotateX(a) => world_matrix.rotate_x(self.exe, a)?,
                MatrixCommand::RotateY(a) => world_matrix.rotate_y(self.exe, a)?,
                MatrixCommand::RotateZ(a) => world_matrix.rotate_z(self.exe, a)?,
                MatrixCommand::Translate(p) => world_matrix.translate(p),
            }
        }
        self.draws.push(ResolvedModel { model: request.model_id, world_matrix,
            source_depth_bias: request.render_flags,
            vertex_colors: converted.vertices.iter().map(|v| v.words[5] as u32).collect(),
            vertex_specular: converted.vertices.iter().map(|v| v.words[6] as u32).collect(),
        });
        Ok(())
    }
}

///441720 source render-copy rows prepared ONCE by the canonical fixed-step host.
///This function is pure and must never draw random words or update canonical rows.
#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_campaign(exe:&[u8],resources:crate::cinematic_render_resources::SceneRenderResources<'_>,
    camera:CameraSample,rows:&[fighting_force_pc_core::pc_scene_static_initializer::SourceSceneObject],
    draw_frame:i32,stage_state:i32,matrix_mode:i32,player0_xz:[i32;2],initial_light:u32,
    policy:&ProjectionPolicy)->Result<ResolvedFrame,String>{
    use fighting_force_pc_core::{pc_scene_model_callbacks::SceneCallbackContext,pc_scene_callback_inputs,pc_scene_visibility};
    resources.validate_identity()?;let mut draws=Vec::new();let mut light=initial_light;
    for row in rows {
        if row.model_id<0x37{break}
        if resources.models.geometry(row.model_id).is_none(){continue}
        let callback=crate::campaign_scene_draw_bindings::binding(row.model_id)?;
        let base=SceneMatrix::stage_object(exe,[camera.yaw,camera.pitch],camera.position,[row.position.x,row.position.y,row.position.z],None)?;
        let visible=pc_scene_visibility::visible(exe,base.0,matrix_mode)?;
        let depth=(f64::from(base.0[2][3])*65536.0).trunc();
        if !depth.is_finite()||depth<i64::MIN as f64||depth>=i64::MAX as f64{return Err("source model origin depth outside checked401BF0 conversion".into())}
        let context=SceneCallbackContext{stage_state,camera_heading:i32::from(camera.yaw),visible,
            camera_depth_fixed:(depth as i64)as i32,initial_light:light,
            animated_z_offset_fixed:pc_scene_callback_inputs::animated_z_offset_fixed(exe,row.initializer.at_1a as u16,draw_frame)?,
            facing_player_y_angle:pc_scene_callback_inputs::facing_player_y_angle(exe,row.position.x,row.position.z,player0_xz[0],player0_xz[1])?,
            final_car_vertical_fixed:0,final_car_turn:0};
        let mut world_base=SceneMatrix::identity();world_base.translate([row.position.x,row.position.y,row.position.z]);world_base.rotate_x(exe,0x8000)?;
        let mut sink=FrameSink{models:resources.models,policy,world_base,light,draws:&mut draws,exe};
        pc_cinematic_model_draw::draw_campaign(exe,callback,row.model_id,
            ObjectAngles{y:row.orientation.yaw as i16,x:row.orientation.pitch as i16,z:row.orientation.roll as i16},
            draw_frame,row.position.y,base,context,&mut sink)?;light=sink.light;
    }
    Ok(ResolvedFrame{draws,light_after:light})
}

///A source callback has already established both camera/world matrices (e.g44C950 shadow).
#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_pretransformed_model(exe:&[u8],resources:crate::cinematic_render_resources::SceneRenderResources<'_>,
    policy:&ProjectionPolicy,model:i32,camera_matrix:SceneMatrix,world_matrix:SceneMatrix,flags:i32,light:u32,
)->Result<Option<ResolvedModel>,String>{
    let mut draws=Vec::new();let mut sink=FrameSink{models:resources.models,policy,world_base:world_matrix,light,draws:&mut draws,exe};
    sink.submit(ModelSubmission{model_id:model,render_flags:flags,matrix:Vec::new(),light},camera_matrix)?;
    Ok(draws.pop())
}

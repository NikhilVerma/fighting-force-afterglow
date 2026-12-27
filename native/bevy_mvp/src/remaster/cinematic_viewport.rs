//! Verified428600 viewport and426DE0 input boundary in original PC units.
use fighting_force_pc_core::pc_model_vertices::ModelVertexView;
#[derive(Clone, Copy, Debug)]
pub(crate) struct OutputSize { pub width: i32, pub height: i32 }
#[derive(Clone, Copy, Debug)]
pub(crate) struct ProjectionConstants {
    pub near: f32, pub depth_scale: f32, pub reciprocal_scale: f32,
    pub width_factor: f64, pub height_factor: f64, pub focal_scale: f32,
}
impl ProjectionConstants {
    ///Only for supplied PC EXE SHA bf1bd02d...796fda3; caller validates identity.
    pub(crate) const SUPPLIED_PC: Self = Self {
        near: f32::from_bits(0), depth_scale: f32::from_bits(0x37800d56),
        reciprocal_scale: 1.0, width_factor: 0.003125,
        height_factor: 0.004166666666666667, focal_scale: 256.0,
    };
}
///Matrix and per-draw alpha are supplied by the actual source frame owner.
///Far is selected separately by44DD00 policy. center_shift is the explicit
///4256E0 per-frame adjustment; caller must not silently assume no screen shift.
pub(crate) fn view(size: OutputSize, c: ProjectionConstants,
    matrix: [[f32;4];3], far: f32, light: i32, center_shift: f32,
) -> Result<ModelVertexView, String> {
    if size.width<=0 || size.height<=0 { return Err("source viewport dimensions must be positive".into()); }
    if ![c.near,c.depth_scale,c.reciprocal_scale,c.focal_scale,far,center_shift].iter().all(|v|v.is_finite())
        || !c.width_factor.is_finite() || !c.height_factor.is_finite()
        || c.width_factor<=0.0 || c.height_factor<=0.0 || c.focal_scale<=0.0
        || c.depth_scale<=0.0 || c.reciprocal_scale<=0.0 || far<=c.near {
        return Err("invalid explicit source projection parameters".into());
    }
    //FILD width/height; FST bounds does not pop x87's extended value. Powers
    //of-two256 scaling preserves this double calculation for supplied EXE.
    let scale=[(f64::from(size.width)*c.width_factor*f64::from(c.focal_scale)) as f32,
        (f64::from(size.height)*c.height_factor*f64::from(c.focal_scale)) as f32];
    Ok(ModelVertexView { matrix,scale,
        center:[(size.width/2) as f32+center_shift,(size.height/2) as f32],
        bounds:[size.width as f32,size.height as f32],near:c.near,far,
        depth_scale:c.depth_scale,reciprocal_scale:c.reciprocal_scale,light })
}
///4256E0: (index&1)*32 / (18-index), added to initial half-width every frame.
pub(crate) fn horizontal_shift(index:i32)->Result<f32,String>{
    let denominator=18i32.checked_sub(index).ok_or("viewport shift overflow")?;
    if denominator==0{return Err("source viewport shift divides by zero".into());}
    Ok(((index&1)<<5) as f32/denominator as f32)
}


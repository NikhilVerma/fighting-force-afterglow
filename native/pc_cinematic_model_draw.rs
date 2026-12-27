//! Callback-local cinematic model submissions; caller owns camera and frame clock.
use crate::pc_scene_matrix::SceneMatrix;
use crate::pc_scene_model_callbacks::{MatrixCommand, ModelSubmission, ObjectAngles};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelDraw {
    Ordinary,
    Aircraft,
    RotatingObject,
    Zeng,
}
impl ModelDraw {
    pub fn from_callback_address(address: u32) -> Option<Self> {
        match address {
            0x4096e0 => Some(Self::Ordinary),
            0x44ba00 => Some(Self::Aircraft),
            0x44bab0 => Some(Self::RotatingObject),
            0x44cbe0 => Some(Self::Zeng),
            _ => None,
        }
    }
}
/// The renderer owns shared vertex light and reports its actual post-submit value.
/// 426DE0 resets it to decimal100 only when a polygon submission path succeeds.
pub trait ModelSink {
    fn light(&self) -> u32;
    fn set_light(&mut self, light: u32);
    fn submit(&mut self, request: ModelSubmission, matrix: SceneMatrix) -> Result<(), String>;
}
/// Ordered source callbacks4096E0,44BA00,44BAB0,44CBE0. No implicit light reset.
/// Aircraft's guard reads the incoming camera matrix Z, before local rotations.
pub fn draw(
    exe: &[u8],
    kind: ModelDraw,
    model: i32,
    angles: ObjectAngles,
    frame: i32,
    base: SceneMatrix,
    sink: &mut impl ModelSink,
) -> Result<(), String> {
    let mut commands = Vec::new();
    match kind {
        ModelDraw::Ordinary => {
            if angles.y != 0 {
                commands.push(MatrixCommand::RotateY(i32::from(angles.y)));
            }
            if angles.z != 0 {
                commands.push(MatrixCommand::RotateZ(i32::from(angles.z)));
            }
            if angles.x != 0 {
                commands.push(MatrixCommand::RotateX(i32::from(angles.x)));
            }
        }
        ModelDraw::Aircraft | ModelDraw::RotatingObject => {
            commands.push(MatrixCommand::RotateY(i32::from(angles.y)));
            commands.push(MatrixCommand::RotateX(i32::from(angles.x)));
            commands.push(MatrixCommand::RotateZ(if kind == ModelDraw::Aircraft {
                -i32::from(angles.z)
            } else {
                i32::from(angles.z)
            }));
        }
        ModelDraw::Zeng => {
            commands.push(MatrixCommand::RotateY(i32::from(angles.y)));
            sink.set_light(0x100);
        }
    }
    if kind == ModelDraw::Aircraft && !(base.0[2][3] > aircraft_near_depth(exe)?) {
        return Ok(());
    }
    let flags = if kind == ModelDraw::Aircraft { -256 } else { 0 };
    submit(exe, base, model, flags, &commands, sink)?;
    if kind == ModelDraw::Aircraft {
        commands.push(MatrixCommand::Translate([-0x300000, 0x280000, 0]));
        commands.push(MatrixCommand::RotateY(frame.wrapping_shl(12)));
        submit(exe, base, 0x234, flags, &commands, sink)?;
    }
    Ok(())
}
fn submit(
    exe: &[u8],
    base: SceneMatrix,
    model: i32,
    flags: i32,
    commands: &[MatrixCommand],
    sink: &mut impl ModelSink,
) -> Result<(), String> {
    let mut matrix = base;
    for command in commands {
        match *command {
            MatrixCommand::RotateX(a) => matrix.rotate_x(exe, a)?,
            MatrixCommand::RotateY(a) => matrix.rotate_y(exe, a)?,
            MatrixCommand::RotateZ(a) => matrix.rotate_z(exe, a)?,
            MatrixCommand::Translate(p) => matrix.translate(p),
        }
    }
    sink.submit(
        ModelSubmission {
            model_id: model,
            render_flags: flags,
            matrix: commands.to_vec(),
            light: sink.light(),
        },
        matrix,
    )
}
/// Immutable EXE constant used by44BA00; PE address translation stays at boundary.
pub fn aircraft_near_depth(exe: &[u8]) -> Result<f32, String> {
    let word = |at: usize| {
        exe.get(at..at + 4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
            .ok_or_else(|| "truncated PE".to_string())
    };
    let pe = word(0x3c)? as usize;
    let n = exe.get(pe + 6..pe + 8).ok_or("short PE")?;
    let count = u16::from_le_bytes(n.try_into().unwrap());
    let optional = u16::from_le_bytes(
        exe.get(pe + 20..pe + 22)
            .ok_or("short PE")?
            .try_into()
            .unwrap(),
    ) as usize;
    let rva = 0x45e9dc_u32
        .checked_sub(word(pe + 52)?)
        .ok_or("bad image base")?;
    for section in 0..usize::from(count) {
        let at = pe + 24 + optional + section * 40;
        let start = word(at + 12)?;
        let size = word(at + 8)?.max(word(at + 16)?);
        if rva >= start && rva < start + size {
            return Ok(f32::from_bits(word(
                (word(at + 20)? + rva - start) as usize,
            )?));
        }
    }
    Err("aircraft guard constant outside PE sections".into())
}

///Explicit campaign draw-address decoder; no ordinary fallback for an unknown callback.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum CampaignCallback { Basic(ModelDraw), Hq1,HeadingGate,Vehicle,Wheel,Jeep,Animated,PlayerFacing,IntroHelicopter }
impl CampaignCallback {
    pub fn from_address(address:u32)->Option<Self>{
        if let Some(draw)=ModelDraw::from_callback_address(address){return Some(Self::Basic(draw))}
        Some(match address {0x409600=>Self::Hq1,0x409690=>Self::HeadingGate,0x448eb0=>Self::Vehicle,
            0x40fbe0=>Self::Wheel,0x448ac0=>Self::Jeep,0x409e90=>Self::Animated,
            0x445d70=>Self::PlayerFacing,0x409d20=>Self::IntroHelicopter,_=>return None})
    }
}
///Callback matrices reuse the already recovered stage branches. Light is live:
///an accepted426DE0 submission resets100 before a sibling body/rotor/shadow.
#[allow(clippy::too_many_arguments)]
pub fn draw_campaign(exe:&[u8],callback:CampaignCallback,model:i32,angles:ObjectAngles,
    frame:i32,object_y_fixed:i32,base:SceneMatrix,context:crate::pc_scene_model_callbacks::SceneCallbackContext,
    sink:&mut impl ModelSink)->Result<(),String>{
    use crate::pc_scene_model_callbacks::{self,CallbackKind as K};
    if let CampaignCallback::Basic(kind)=callback{return draw(exe,kind,model,angles,frame,base,sink)}
    if callback==CampaignCallback::IntroHelicopter {
        let mut commands=vec![MatrixCommand::Translate([0,0x800000,0]),MatrixCommand::RotateY(i32::from(angles.y)),
            MatrixCommand::RotateZ(-i32::from(angles.z)),MatrixCommand::RotateX(i32::from(angles.x))];
        submit(exe,base,model,0,&commands,sink)?;
        commands.push(MatrixCommand::Translate([0,0x400000,0]));commands.push(MatrixCommand::RotateY(frame.wrapping_shl(12)));
        submit(exe,base,0x234,0,&commands,sink)?;
        return submit(exe,base,0x342,0,&[MatrixCommand::Translate([0,object_y_fixed,0]),MatrixCommand::RotateY(i32::from(angles.y))],sink)
    }
    let kind=match callback {CampaignCallback::Hq1=>K::Hq1,CampaignCallback::HeadingGate=>K::HeadingGate,
        CampaignCallback::Vehicle=>K::Vehicle,CampaignCallback::Wheel=>K::Wheel,CampaignCallback::Jeep=>K::Jeep,
        CampaignCallback::Animated=>K::Animated,CampaignCallback::PlayerFacing=>K::PlayerFacing,
        _=>return Err("unexpected campaign callback dispatch".into())};
    if context.visible&&callback==CampaignCallback::Vehicle {sink.set_light(200);}
    if context.visible&&callback==CampaignCallback::Jeep&&context.camera_depth_fixed>>16>0x2000 {
        let fade=((context.camera_depth_fixed>>16)-0x2000)>>7;
        sink.set_light(0x2c808080u32.wrapping_sub((fade.min(0x60)as u32).wrapping_mul(0x10101)));
    }
    //Core computes source branch/matrix/model choices. Its stored light values
    //are deliberately replaced by the shared sink's current post-submit light.
    for mut request in pc_scene_model_callbacks::submit_models(kind,model,angles,context) {
        request.light=sink.light();let mut matrix=base;
        for command in &request.matrix {match *command {
            MatrixCommand::RotateX(a)=>matrix.rotate_x(exe,a)?,MatrixCommand::RotateY(a)=>matrix.rotate_y(exe,a)?,
            MatrixCommand::RotateZ(a)=>matrix.rotate_z(exe,a)?,MatrixCommand::Translate(p)=>matrix.translate(p),
        }}
        sink.submit(request,matrix)?;
    }
    Ok(())
}

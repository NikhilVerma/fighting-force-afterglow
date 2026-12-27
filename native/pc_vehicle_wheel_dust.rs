//!41E770/41EF60 integer401220 samples, then explicit16.16 publication.
use crate::{pc_scene_matrix::SceneMatrix,pc_car_transition_effects::transformed_point};
pub fn points(exe:&[u8],position:[i32;3],heading:i16)->Result<[[i32;3];2],String>{points_with_depth(exe,position,heading,256)}
///41EF60 uses the same matrix/sample rule with literal local Z=-256.
pub fn points_with_depth(exe:&[u8],position:[i32;3],heading:i16,depth:i32)->Result<[[i32;3];2],String>{
 let mut matrix=SceneMatrix::identity();matrix.rotate_x(exe,0x8000).map_err(str::to_owned)?;matrix.rotate_y(exe,i32::from(heading)).map_err(str::to_owned)?;
 //Do NOT pre-shift these literals.1220 scales input1/65536 and output65536,
 //then truncates to integer; the CALLER shifts that result, losing fractions.
 Ok([128,-128].map(|x|{let local=transformed_point(&matrix,[x,0,depth]);[position[0].wrapping_add(local[0].wrapping_shl(16)),position[1].wrapping_add(0x30000),position[2].wrapping_add(local[2].wrapping_shl(16))]}))
}

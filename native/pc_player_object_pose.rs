//! Hawk's live attack joints at the PC pre-input pose boundary.
//!
//! 00440d40 calls 00427bc0 before 0044e970. The pose builder sees the ADT
//! angles decoded by the preceding 00438670 call, then 0043a720 reads joint
//! 2, 3, or 4 from the transformed 0x238-byte pose record.

use crate::pc_actor_animation::AnimationBinding;
use crate::pc_assets::AnimationClip;
use crate::pc_player_runtime::PcPlayerMovement;
use crate::pc_pose_joints;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoseView {
    pub camera_angles: [i16; 2],
    pub camera_position: [i32; 3],
    pub actor_y: i32,
    /// 00443680 writes -168 << 16 for Hawk into character height table.
    pub actor_height: i32,
    /// Pose +0 remains zero after the first-stage reset in this path.
    pub root_word: i32,
    /// Selects the real CRT startup precision or the connected Unicorn
    /// oracle's uninitialized x87 precision at this pose boundary.
    pub precision: X87Precision,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum X87Precision {
    ConnectedOracle24,
    CrtStartup53,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttackJoints {
    pub joint2: [i32; 3],
    pub joint3: [i32; 3],
    pub joint4: [i32; 3],
    pub joint5: [i32; 3],
}

/// Pose coordinates consumed by PC 00432330 through 00438fb0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeldItemJoints {
    pub left_hand: [i32; 3],
    pub right_hand: [i32; 3],
}

fn coordinate(pose: &[u8], at: usize) -> i32 {
    i32::from_le_bytes(pose[at..at + 4].try_into().unwrap())
}

/// Rebuild the pose that 00427bc0 writes before the current attack callback.
/// `next_frame - 1` is the frame decoded by the previous 00438670 call.
fn hawk_pose(
    exe: &[u8],
    ach: &[u8],
    clips: &[AnimationClip],
    bindings: &[AnimationBinding],
    player: &PcPlayerMovement,
    view: PoseView,
) -> Result<[u8; pc_pose_joints::POSE_BYTES], String> {
    let binding = bindings
        .iter()
        .find(|row| i32::from(row.slot) == player.animation.slot)
        .ok_or("PC player attack slot has no ADT binding")?;
    let clip = clips
        .get(binding.clip_index)
        .ok_or("PC player attack clip missing")?;
    let frame_index = match player.animation.next_frame {
        -1 => clip
            .frames
            .len()
            .checked_sub(1)
            .ok_or("empty PC attack clip")?,
        n if n > 0 => (n - 1) as usize,
        _ => return Err("PC player attack pose has no decoded ADT frame".into()),
    };
    let frame = clip
        .frames
        .get(frame_index)
        .ok_or("PC attack pose frame outside ADT")?;
    let actor_position = [player.x_fixed_16_16, view.actor_y, player.z_fixed_16_16];
    let pose = match view.precision {
        X87Precision::ConnectedOracle24 => pc_pose_joints::pose_in_game_view,
        X87Precision::CrtStartup53 => pc_pose_joints::pose_in_view,
    };
    pose(exe, ach, view.root_word, &frame.angles, view.camera_angles,
        actor_position, view.camera_position, view.actor_height,
        player.heading as i16, player.animation.roots[0],
        player.animation.field_20)
}

/// Full 0x238-byte pre-input pose at PC 00c68a40. `0043a750` reads its
/// right-hand matrix at +0x34; pass `&pose[0x30..]` to
/// `pc_special_joint_point::special_joint_world_point`.
pub fn hawk_pose_snapshot(
    exe: &[u8], ach: &[u8], clips: &[AnimationClip],
    bindings: &[AnimationBinding], player: &PcPlayerMovement, view: PoseView,
) -> Result<[u8; pc_pose_joints::POSE_BYTES], String> {
    hawk_pose(exe, ach, clips, bindings, player, view)
}

pub fn hawk_attack_joints(
    exe: &[u8],
    ach: &[u8],
    clips: &[AnimationClip],
    bindings: &[AnimationBinding],
    player: &PcPlayerMovement,
    view: PoseView,
) -> Result<AttackJoints, String> {
    let pose = hawk_pose(exe, ach, clips, bindings, player, view)?;
    Ok(AttackJoints {
        joint2: [
            coordinate(&pose, 0x10),
            coordinate(&pose, 0x20),
            coordinate(&pose, 0x30),
        ],
        joint3: [
            coordinate(&pose, 0x40),
            coordinate(&pose, 0x50),
            coordinate(&pose, 0x60),
        ],
        joint4: [
            coordinate(&pose, 0xc4),
            coordinate(&pose, 0xc8),
            coordinate(&pose, 0xcc),
        ],
        // 00438fb0 joint 5 reads the next three words at 00c68b10.
        joint5: [
            coordinate(&pose, 0xd0),
            coordinate(&pose, 0xd4),
            coordinate(&pose, 0xd8),
        ],
    })
}

pub fn hawk_held_item_joints(
    exe: &[u8], ach: &[u8], clips: &[AnimationClip],
    bindings: &[AnimationBinding], player: &PcPlayerMovement, view: PoseView,
) -> Result<HeldItemJoints, String> {
    let pose = hawk_pose(exe, ach, clips, bindings, player, view)?;
    Ok(HeldItemJoints {
        left_hand: [coordinate(&pose, 0x10), coordinate(&pose, 0x20), coordinate(&pose, 0x30)],
        right_hand: [coordinate(&pose, 0x40), coordinate(&pose, 0x50), coordinate(&pose, 0x60)],
    })
}

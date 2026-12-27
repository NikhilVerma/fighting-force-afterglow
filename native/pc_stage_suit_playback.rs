//! PC enemy ADT selection, pose and frame order for loaded character banks.
//!
//! `00440d40` calls `0042c560` enemy callbacks, then `0043b000` actor frame
//! advancement, then `0042cce0` stage scripting. The latter selects the
//! just-spawned actor's clip and calls `004488f0` once before returning.

use crate::pc_actor_separation::{
    separate_actor_with_events, SeparationEvent, SeparationReactionRequest,
};
use crate::pc_actor_spawn::{decide_animation, AnimationRequest, ACTOR_BYTES};
use crate::pc_assets::record;
use crate::pc_collision::{resolve_runtime_shapes_observed, RuntimeGeometry, RuntimeShape};
use crate::pc_movement::propose_root_motion;
use crate::pc_player_object_pose::X87Precision;
use crate::pc_pose_joints;
use crate::pc_spawn_item::ItemPool;
use crate::pc_special_joint_point::{special_joint_world_point_precision, SpecialJointPointInput};
use crate::pc_stage_control::ScriptStep;
use crate::pc_suit_runtime::{SuitAnimationResource, MAX_POSE_WORDS};

#[derive(Clone, Copy, PartialEq, Eq)]
enum AnimationBank {
    Stage11,
    Stage22,
}

pub struct StageSuitPlayback {
    bank: AnimationBank,
    precision: X87Precision,
    resource: SuitAnimationResource,
    big_male: Option<SuitAnimationResource>,
    poses: [[i16; MAX_POSE_WORDS]; 8],
    pose_lengths: [usize; 8],
    ach: [Vec<u8>; 3],
    big_black_ach: Vec<u8>,
    driver_ach: Vec<u8>,
}

/// Events reached inside one suit's PC `00438670` motion callback.
pub enum SuitMotionEvent<'a> {
    ObjectContact {
        slot: usize,
        record_index: usize,
        /// `00437ce0` local-0x20 point[3] for its oriented branch.
        /// 00437d79 stores proposed Z minus the actor's integer X here.
        oriented_point_tail: Option<i32>,
        actor: &'a mut [u8; ACTOR_BYTES],
    },
    SeparationReaction {
        actors: &'a mut [[u8; ACTOR_BYTES]; 8],
        request: SeparationReactionRequest,
    },
    /// The actor reached `00438950` after its `00438670` motion pass.
    AfterActor {
        slot: usize,
        reaction_stack_push: bool,
    },
}

fn character_type(record: &[u8; ACTOR_BYTES]) -> i16 {
    i16::from_le_bytes(record[0x34..0x36].try_into().unwrap())
}

impl StageSuitPlayback {
    pub fn from_chars11(exe: &[u8], chars11_wad: &[u8]) -> Result<Self, String> {
        Ok(Self {
            bank: AnimationBank::Stage11,
            precision: X87Precision::ConnectedOracle24,
            resource: SuitAnimationResource::from_chars11(exe, chars11_wad)?,
            big_male: Some(SuitAnimationResource::from_big_male(exe, chars11_wad)?),
            poses: [[0; MAX_POSE_WORDS]; 8],
            pose_lengths: [60; 8],
            ach: [
                record(chars11_wad, "SUIT.ACH")?.to_vec(),
                record(chars11_wad, "AFROSUIT.ACH")?.to_vec(),
                record(chars11_wad, "BALDSUIT.ACH")?.to_vec(),
            ],
            big_black_ach: record(chars11_wad, "BIGBLACK.ACH")?.to_vec(),
            driver_ach: Vec::new(),
        })
    }

    /// The same actor playback owner with PC `00440480`'s type-32 bank.
    pub fn from_chars22(exe: &[u8], chars22_wad: &[u8]) -> Result<Self, String> {
        Self::from_chars22_with_precision(exe, chars22_wad, X87Precision::CrtStartup53)
    }

    /// Connected x86 fixtures can supply their measured control word here.
    pub fn from_chars22_with_precision(
        exe: &[u8],
        chars22_wad: &[u8],
        precision: X87Precision,
    ) -> Result<Self, String> {
        Ok(Self {
            bank: AnimationBank::Stage22,
            precision,
            resource: SuitAnimationResource::from_driver(exe, chars22_wad)?,
            big_male: None,
            poses: [[0; MAX_POSE_WORDS]; 8],
            pose_lengths: [81; 8],
            ach: std::array::from_fn(|_| Vec::new()),
            big_black_ach: Vec::new(),
            driver_ach: record(chars22_wad, "DRIVER.ACH")?.to_vec(),
        })
    }

    fn animation_for<'a>(
        kind: i16,
        bank: AnimationBank,
        resource: &'a SuitAnimationResource,
        big_male: &'a Option<SuitAnimationResource>,
    ) -> Result<&'a SuitAnimationResource, String> {
        match (bank, kind) {
            (AnimationBank::Stage11, 5..=7) | (AnimationBank::Stage22, 32) => Ok(resource),
            (AnimationBank::Stage11, 31) => {
                big_male.as_ref().ok_or("PC BIGBLACK bank missing".into())
            }
            _ => Err(format!(
                "PC actor type {kind} lacks active animation resource"
            )),
        }
    }

    fn accepts(&self, kind: i16) -> bool {
        matches!(
            (self.bank, kind),
            (AnimationBank::Stage11, 5..=7 | 31) | (AnimationBank::Stage22, 32)
        )
    }

    /// PC `00427bc0` pre-input pose for an active enemy in this bank.
    pub fn attack_joint_in_view(
        &self,
        exe: &[u8],
        actor: &[u8; ACTOR_BYTES],
        actor_slot: usize,
        joint: i32,
        camera_angles: [i16; 2],
        camera_position: [i32; 3],
    ) -> Result<[i32; 3], String> {
        let pose =
            self.posed_record_in_view(exe, actor, actor_slot, camera_angles, camera_position)?;
        let (x, y, z) = match joint {
            1 => (0x10c, 0x110, 0x114),
            2 => (0x10, 0x20, 0x30),
            3 => (0x40, 0x50, 0x60),
            4 => (0xc4, 0xc8, 0xcc),
            5 => (0xd0, 0xd4, 0xd8),
            6 => (0xdc, 0xe0, 0xe4),
            7 => (0xe8, 0xec, 0xf0),
            8 => (0xf4, 0xf8, 0xfc),
            9 => (0x100, 0x104, 0x108),
            _ => return Err("PC live suit attack joint outside joined pose selectors".into()),
        };
        Ok([x, y, z].map(|at| i32::from_le_bytes(pose[at..at + 4].try_into().unwrap())))
    }

    /// PC `0043a750`: held weapon contact point from the same posed suit
    /// record used for `00438fb0` joint attacks.
    pub fn held_joint_in_view(
        &self,
        exe: &[u8],
        actor: &[u8; ACTOR_BYTES],
        actor_slot: usize,
        held_model: i32,
        selector: i32,
        camera_angles: [i16; 2],
        camera_position: [i32; 3],
    ) -> Result<[i32; 3], String> {
        let pose =
            self.posed_record_in_view(exe, actor, actor_slot, camera_angles, camera_position)?;
        // `00427bc0` writes the suit record at 00c68eb0, while
        // `0043a750` reads 00c68a70 + slot*0x238. For slot 2 that is
        // 00c68ee0: 0x30 bytes into the pose record.
        special_joint_world_point_precision(
            exe,
            SpecialJointPointInput {
                pose: &pose[0x30..],
                held_model,
                selector,
                camera_yaw: camera_angles[0],
                camera_pitch: camera_angles[1],
                camera_fixed: camera_position,
            },
            self.precision,
        )
    }

    /// Build the source pre-step pose record for an active enemy.
    pub fn posed_record_in_view(
        &self,
        exe: &[u8],
        actor: &[u8; ACTOR_BYTES],
        actor_slot: usize,
        camera_angles: [i16; 2],
        camera_position: [i32; 3],
    ) -> Result<[u8; pc_pose_joints::POSE_BYTES], String> {
        let kind = character_type(actor);
        let ach = match kind {
            5..=7 => &self.ach[(kind - 5) as usize],
            31 => &self.big_black_ach,
            32 if self.bank == AnimationBank::Stage22 => &self.driver_ach,
            _ => return Err("PC actor type outside active pose resource".into()),
        };
        let position = [
            i32::from_le_bytes(actor[0x28..0x2c].try_into().unwrap()),
            i32::from_le_bytes(actor[0x2c..0x30].try_into().unwrap()),
            i32::from_le_bytes(actor[0x30..0x34].try_into().unwrap()),
        ];
        let heading = i16::from_le_bytes(actor[0x38..0x3a].try_into().unwrap());
        let root = i32::from_le_bytes(actor[0x10..0x14].try_into().unwrap());
        let local_y = i32::from_le_bytes(actor[0x20..0x24].try_into().unwrap());
        let angles: Vec<[i16; 3]> = self.poses[actor_slot][..self.pose_lengths[actor_slot]]
            .chunks_exact(3)
            .map(|row| [row[0], row[1], row[2]])
            .collect();
        let pose = match self.precision {
            X87Precision::ConnectedOracle24 => pc_pose_joints::pose_in_game_view,
            X87Precision::CrtStartup53 => pc_pose_joints::pose_in_view,
        };
        pose(
            exe,
            ach,
            0,
            &angles,
            camera_angles,
            position,
            camera_position,
            match kind {
                31 => -164 << 16,
                32 => -176 << 16,
                _ => -168 << 16,
            },
            heading,
            root,
            local_y,
        )
    }

    pub fn pose(&self, actor_slot: usize) -> Option<&[i16]> {
        self.poses
            .get(actor_slot)
            .map(|pose| &pose[..self.pose_lengths[actor_slot]])
    }

    /// `00439a60` checks two descriptor slots before requesting the low
    /// health `0xea`/`0xeb` reaction. Stage-11 types 5..7 share the
    /// `GENMALE.ADT` binding table loaded by `004120d0`.
    pub fn has_low_health_reaction_pair(&self) -> bool {
        self.resource.has_slot(0xea) && self.resource.has_slot(0xeb)
    }

    /// Direct `00437a60` selection made by actor contact `00439a60`.
    pub fn select_hit_reaction(
        &mut self,
        actors: &mut [[u8; ACTOR_BYTES]; 8],
        actor_slot: usize,
        reaction: u16,
    ) -> Result<(), String> {
        let actor = actors
            .get_mut(actor_slot)
            .ok_or("PC hit actor outside array")?;
        Self::animation_for(
            character_type(actor),
            self.bank,
            &self.resource,
            &self.big_male,
        )?
        .select_record(
            actor,
            &mut self.poses[actor_slot][..self.pose_lengths[actor_slot]],
            reaction,
        )?;
        Ok(())
    }

    /// 0042cab0 clears a reused actor row before the first 0x45 animation
    /// selection. Reset the corresponding native pose cache at that point.
    pub fn prepare_reused_suit_slot(&mut self, slot: usize) -> Result<(), String> {
        let pose = self
            .poses
            .get_mut(slot)
            .ok_or("PC suit pose slot outside array")?;
        *pose = [0; MAX_POSE_WORDS];
        self.pose_lengths[slot] = if self.bank == AnimationBank::Stage22 {
            81
        } else {
            60
        };
        Ok(())
    }

    /// Apply a PC `0042d970` request from a suit callback or planner.
    /// Held-item IDs come from the same stage item pool used by 0042cce0.
    pub fn request_slot(
        &mut self,
        actors: &mut [[u8; ACTOR_BYTES]; 8],
        actor_slot: usize,
        requested_slot: i32,
        clock: i32,
        items: &ItemPool,
    ) -> Result<Option<i32>, String> {
        let actor = actors
            .get_mut(actor_slot)
            .ok_or("PC suit actor slot outside array")?;
        let kind = character_type(actor);
        let resource = Self::animation_for(kind, self.bank, &self.resource, &self.big_male)?;
        let held_model = |at: usize| -> Result<Option<i32>, String> {
            let index = actor[at];
            if index == 0xff {
                return Ok(None);
            }
            let row = items
                .records
                .get(index as usize)
                .ok_or("PC held-item alias points outside item pool")?;
            let model = i32::from_le_bytes(row[0..4].try_into().unwrap());
            if model == -1 {
                return Err("PC held-item alias points at a free item".into());
            }
            Ok(Some(model))
        };
        let primary_item_id = held_model(0x7d)?;
        let secondary_item_id = held_model(0x7e)?;
        let word = |at: usize| i32::from_le_bytes(actor[at..at + 4].try_into().unwrap());
        let decision = decide_animation(
            AnimationRequest {
                character_type: kind,
                primary_item_id,
                secondary_item_id,
                current_slot: word(0x0c),
                current_frame: word(0x04),
                base_slot: word(0xc8),
                alternate_slot: word(0xcc),
                turn_lock_kind: word(0xd4),
                turn_lock_expiry: word(0xd0),
            },
            requested_slot,
            clock,
            |slot| resource.has_slot(slot),
        );
        actor[0xd4..0xd8].copy_from_slice(&decision.turn_lock_kind.to_le_bytes());
        actor[0xd0..0xd4].copy_from_slice(&decision.turn_lock_expiry.to_le_bytes());
        if let Some(slot) = decision.selected_slot {
            let clip = u16::try_from(slot).map_err(|_| "negative PC suit animation slot")?;
            resource.select_record(
                actor,
                &mut self.poses[actor_slot][..self.pose_lengths[actor_slot]],
                clip,
            )?;
        }
        Ok(decision.selected_slot)
    }

    pub fn actor_types(actors: &[[u8; ACTOR_BYTES]; 8]) -> [i16; 8] {
        std::array::from_fn(|slot| character_type(&actors[slot]))
    }

    /// Actor part of `0043b000`, after enemy callbacks and before the
    /// stage camera/scheduler. Position and collision effects of `00438670`
    /// are owned by the motion subsystem; this writes its `004488f0` fields.
    pub fn advance_existing(&mut self, actors: &mut [[u8; ACTOR_BYTES]; 8]) -> Result<(), String> {
        for slot in 2..8 {
            // PC 0043b0a2-0043b0a9 marks any null animation pointer as
            // exhausted before deciding whether to call 00438670. Native
            // records derive bound clip pointers from the action table.
            let kind = character_type(&actors[slot]);
            if !self.accepts(kind) {
                continue;
            }
            let resource = Self::animation_for(kind, self.bank, &self.resource, &self.big_male)?;
            let action = i32::from_le_bytes(actors[slot][0x0c..0x10].try_into().unwrap());
            if actors[slot][0..4] == [0; 4]
                && u16::try_from(action)
                    .ok()
                    .is_some_and(|slot| resource.binding(slot).is_none())
            {
                actors[slot][0x04..0x08].copy_from_slice(&(-1i32).to_le_bytes());
            }
            let next_frame = i32::from_le_bytes(actors[slot][0x04..0x08].try_into().unwrap());
            if next_frame != -1 {
                resource.advance_record(
                    &mut actors[slot],
                    &mut self.poses[slot][..self.pose_lengths[slot]],
                )?;
            }
        }
        Ok(())
    }

    /// PC `00438670` suit frame update, including the previous ADT roots and
    /// the stage collision pass. This is called after `0042c560` callbacks.
    pub fn advance_existing_with_motion(
        &mut self,
        exe: &[u8],
        shapes: &[RuntimeShape],
        actors: &mut [[u8; ACTOR_BYTES]; 8],
    ) -> Result<(), String> {
        self.advance_existing_with_motion_and_contacts(exe, shapes, actors, |_, _, _| Ok(()))
    }

    /// Same PC motion pass with `00437ce0` object contacts delivered before
    /// the next collision record or suit is advanced.
    pub fn advance_existing_with_motion_and_contacts(
        &mut self,
        exe: &[u8],
        shapes: &[RuntimeShape],
        actors: &mut [[u8; ACTOR_BYTES]; 8],
        mut on_contact: impl FnMut(usize, usize, &mut [u8; ACTOR_BYTES]) -> Result<(), String>,
    ) -> Result<(), String> {
        self.advance_existing_with_motion_and_events(exe, shapes, actors, |_, event| match event {
            SuitMotionEvent::ObjectContact {
                slot,
                record_index,
                actor,
                ..
            } => on_contact(slot, record_index, actor),
            SuitMotionEvent::SeparationReaction { request, .. } => Err(format!(
                "PC separation hit reaction and RNG branch needs adapter: actor {} kind {}",
                request.actor_slot, request.actor_kind
            )),
            SuitMotionEvent::AfterActor { .. } => Ok(()),
        })
    }

    /// The PC motion callback reaches object contacts and separation
    /// reactions in one ordered stream; the world host owns their effects.
    pub fn advance_existing_with_motion_and_events(
        &mut self,
        exe: &[u8],
        shapes: &[RuntimeShape],
        actors: &mut [[u8; ACTOR_BYTES]; 8],
        mut on_event: impl FnMut(&mut Self, SuitMotionEvent<'_>) -> Result<(), String>,
    ) -> Result<(), String> {
        for slot in 2..8 {
            let actor = &mut actors[slot];
            let kind = character_type(actor);
            if !self.accepts(kind) {
                continue;
            }
            let resource = Self::animation_for(kind, self.bank, &self.resource, &self.big_male)?;
            let action = i32::from_le_bytes(actor[0x0c..0x10].try_into().unwrap());
            if actor[0..4] == [0; 4]
                && u16::try_from(action)
                    .ok()
                    .is_some_and(|slot| resource.binding(slot).is_none())
            {
                actor[0x04..0x08].copy_from_slice(&(-1i32).to_le_bytes());
            }
            let next_frame = i32::from_le_bytes(actor[0x04..0x08].try_into().unwrap());
            if next_frame == -1 {
                continue;
            }
            let word = |at: usize| i32::from_le_bytes(actor[at..at + 4].try_into().unwrap());
            let current_slot =
                u16::try_from(word(0x0c)).map_err(|_| "negative PC suit animation slot")?;
            let flags = if let Some((_, flags)) = resource.binding(current_slot) {
                flags
            } else if matches!(current_slot, 0x86..=0x88) && actor[0..4] == [0; 4] {
                // Original shared GENMALE entries are null, with zero
                // metadata flags in the executable's slot table.
                0
            } else {
                return Err(format!("active PC suit slot {current_slot:#x} is unbound"));
            };
            let heading = i16::from_le_bytes(actor[0x38..0x3a].try_into().unwrap());
            let x = word(0x28);
            let z = word(0x30);
            let lateral = word(0x14);
            let forward = word(0x18);
            let height = word(0x20);
            resource.advance_record(actor, &mut self.poses[slot][..self.pose_lengths[slot]])?;
            if flags & 1 != 0 {
                // 00438670 accumulates the previous forward ADT root in the
                // vertical coordinate, then still runs 00437ce0 at the
                // actor's current horizontal position. That collision pass
                // can move a stationary suit along nearby stage geometry.
                actor[0x20..0x24].copy_from_slice(&height.wrapping_add(forward).to_le_bytes());
                let resolved =
                    resolve_runtime_shapes_observed(exe, x, z, x, z, shapes, |record| {
                        on_event(
                            self,
                            SuitMotionEvent::ObjectContact {
                                slot,
                                record_index: record,
                                oriented_point_tail: matches!(
                                    &shapes[record].geometry,
                                    RuntimeGeometry::OrientedRectangle { .. }
                                )
                                .then_some(z.wrapping_sub(x >> 16)),
                                actor,
                            },
                        )
                    })?;
                actor[0x28..0x2c].copy_from_slice(&resolved.x_fixed_16_16.to_le_bytes());
                actor[0x30..0x34].copy_from_slice(&resolved.z_fixed_16_16.to_le_bytes());
            } else if let Some(proposal) =
                propose_root_motion(exe, flags, heading, lateral, forward, x, z)?
            {
                // 00438670 only calls 00437ce0 for this motion branch when
                // actor +0x50 is zero and the post-advance action is not
                // 0x82. The newly spawned stage-three suit at frame 5022
                // still has recovery counter 1 and skips terrain collision.
                let post_action = i32::from_le_bytes(actor[0x0c..0x10].try_into().unwrap());
                let (next_x, next_z) = if i16::from_le_bytes(actor[0x50..0x52].try_into().unwrap())
                    == 0
                    && post_action != 0x82
                {
                    let resolved = resolve_runtime_shapes_observed(
                        exe,
                        x,
                        z,
                        proposal.x_fixed_16_16,
                        proposal.z_fixed_16_16,
                        shapes,
                        |record| {
                            on_event(
                                self,
                                SuitMotionEvent::ObjectContact {
                                    slot,
                                    record_index: record,
                                    oriented_point_tail: matches!(
                                        &shapes[record].geometry,
                                        RuntimeGeometry::OrientedRectangle { .. }
                                    )
                                    .then_some(proposal.z_fixed_16_16.wrapping_sub(x >> 16)),
                                    actor,
                                },
                            )
                        },
                    )?;
                    (resolved.x_fixed_16_16, resolved.z_fixed_16_16)
                } else {
                    (proposal.x_fixed_16_16, proposal.z_fixed_16_16)
                };
                actor[0x28..0x2c].copy_from_slice(&next_x.to_le_bytes());
                actor[0x30..0x34].copy_from_slice(&next_z.to_le_bytes());
            }
            // `00438670` calls `00438950` after root motion for an unlinked
            // actor. Its recursive pair pushes are visible from frame 160.
            let reaction_stack_push =
                i16::from_le_bytes(actors[slot][0x50..0x52].try_into().unwrap()) == 0;
            if actors[slot][0x78] == 0xff {
                let mut depth = 0;
                // `00438950` may call `00437ce0` while pushing another
                // actor. Its object callback runs before the remaining
                // separation and reaction requests in this same actor pass.
                separate_actor_with_events(
                    exe,
                    actors,
                    slot,
                    shapes,
                    &mut depth,
                    &mut |actors, event| match event {
                        SeparationEvent::Reaction(request) => on_event(
                            self,
                            SuitMotionEvent::SeparationReaction { actors, request },
                        ),
                        SeparationEvent::ObjectContact {
                            actor_slot,
                            record_index,
                            oriented_point_tail,
                        } => on_event(
                            self,
                            SuitMotionEvent::ObjectContact {
                                slot: actor_slot,
                                record_index,
                                oriented_point_tail,
                                actor: &mut actors[actor_slot],
                            },
                        ),
                    },
                )?;
            }
            // `00438670` enters `00438950` at the end of this actor's motion.
            // Its `0043899a` push writes the byte offset only when `+0x50`
            // is zero; that reused stack dword later affects a car sound.
            on_event(
                self,
                SuitMotionEvent::AfterActor {
                    slot,
                    reaction_stack_push,
                },
            )?;
        }
        Ok(())
    }

    /// Animation effects inside the original `0042cce0` spawn. The stage
    /// allocator owns the actor record; this applies its two animation
    /// requests and the immediate first frame in PC order.
    pub fn after_scheduler(
        &mut self,
        step: ScriptStep,
        prior_types: [i16; 8],
        actors: &mut [[u8; ACTOR_BYTES]; 8],
    ) -> Result<Option<usize>, String> {
        let ScriptStep::Spawn(request) = step else {
            return Ok(None);
        };
        if !self.accepts(request.actor_type) {
            return Ok(None);
        }
        let slot = (2..8)
            .find(|&slot| {
                prior_types[slot] == -1 && character_type(&actors[slot]) == request.actor_type
            })
            .ok_or("new PC suit actor not found after stage scheduler")?;
        self.poses[slot] = [0; MAX_POSE_WORDS];
        self.pose_lengths[slot] = match request.actor_type {
            31 => 63,
            32 => 81,
            _ => 60,
        };
        let resource = Self::animation_for(
            request.actor_type,
            self.bank,
            &self.resource,
            &self.big_male,
        )?;
        resource.select_record(
            &mut actors[slot],
            &mut self.poses[slot][..self.pose_lengths[slot]],
            0x45,
        )?;
        let requested = u16::try_from(request.post_allocation[5])
            .map_err(|_| "negative PC suit spawn animation slot")?;
        resource.select_record(
            &mut actors[slot],
            &mut self.poses[slot][..self.pose_lengths[slot]],
            requested,
        )?;
        resource.advance_record(
            &mut actors[slot],
            &mut self.poses[slot][..self.pose_lengths[slot]],
        )?;
        Ok(Some(slot))
    }
}

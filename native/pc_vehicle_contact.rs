//! Shared moving-vehicle/actor contact 00409210 and PC collision record adapters.
//! Oriented geometry, ordered reactions and direct writes share one typed owner.

use crate::pc_collision_math::{angle_and_distance, cos, sin};
use crate::{pc_assets, pc_level_data, pc_stage_vehicle::VehicleCollisionProbe};

pub const COLLISION_RECORD_BYTES: usize = 24;
pub const ACTOR_BYTES: usize = 0xf4;
const DEFINITIONS_VA: u32 = 0x0046_f1c8;

fn short(row: &[u8], at: usize) -> i16 {
    i16::from_le_bytes(row[at..at + 2].try_into().unwrap())
}
fn put_short(row: &mut [u8], at: usize, value: i16) {
    row[at..at + 2].copy_from_slice(&value.to_le_bytes());
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VehicleReactionCall {
    ClearHands,
    Damage { attacker: i32, base_damage: i32 },
    SelectAnimation(u16),
    RequestImpactSound,
    BuildPose,
    SeparateActor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VehicleReactionResult {
    pub actor_slot: usize,
    pub push_steps: usize,
}

/// Compatibility adapter for existing Stage 11 type17 hosts. They already
/// reset their shared separation depth in the SeparateActor callback.
/// Other campaigns should pass their actual globals to the context-aware API.
pub fn react_vehicle_contact(
    exe: &[u8],
    actors: &mut [[u8; ACTOR_BYTES]; 8],
    record: &[u8; COLLISION_RECORD_BYTES],
    probe: VehicleCollisionProbe,
    mut on_call: impl FnMut(
        &mut [[u8; ACTOR_BYTES]; 8],
        usize,
        VehicleReactionCall,
    ) -> Result<(), String>,
) -> Result<Option<VehicleReactionResult>, String> {
    let mut context = ContactContext {
        stage_index: 0,
        separation_depth: 0,
        last_angle_distance: 0,
    };
    react_vehicle_contact_with_context(
        exe,
        actors,
        record,
        probe,
        &mut context,
        |actors, _context, slot, call| on_call(actors, slot, call),
    )
}

/// Raw PC adapter around the shared typed algorithm. All unrelated actor bytes
/// survive; synchronous shared callees can mutate the complete actor records.
pub fn react_vehicle_contact_with_context(
    exe: &[u8],
    actors: &mut [[u8; ACTOR_BYTES]; 8],
    record: &[u8; COLLISION_RECORD_BYTES],
    probe: VehicleCollisionProbe,
    context: &mut ContactContext,
    mut on_call: impl FnMut(
        &mut [[u8; ACTOR_BYTES]; 8],
        &mut ContactContext,
        usize,
        VehicleReactionCall,
    ) -> Result<(), String>,
) -> Result<Option<VehicleReactionResult>, String> {
    let mut typed = std::array::from_fn(|slot| ContactActor::from_pc_bytes(&actors[slot]).unwrap());
    let vehicle = VehicleFootprint {
        position: [probe.x, probe.z],
        heading: probe.steering,
        half_extent: [short(record, 0), short(record, 2)],
    };
    let outcome = contact_vehicle_actors(
        exe,
        &mut typed,
        vehicle,
        context,
        |typed, context, slot, call| {
            for (actor, row) in typed.iter().zip(actors.iter_mut()) {
                actor.write_pc_fields(row)?;
            }
            let result = on_call(actors, context, slot, call);
            for (actor, row) in typed.iter_mut().zip(actors.iter()) {
                *actor = ContactActor::from_pc_bytes(row)?;
            }
            result
        },
    );
    for (actor, row) in typed.iter().zip(actors.iter_mut()) {
        actor.write_pc_fields(row)?;
    }
    outcome
}

/// PC `00418cc0` calls `004313c0` with the model-0x42 definition. `00412120`
/// aliases model 0x42 to `VAN2BOD.MOD`; the collider is derived from that
/// model's transformed vertices rather than a stage-specific size constant.
pub fn build_vehicle_collision_record(
    exe: &[u8],
    models_wad: &[u8],
    prior: [u8; COLLISION_RECORD_BYTES],
) -> Result<[u8; COLLISION_RECORD_BYTES], String> {
    let offset = pc_level_data::pe_offset(exe, DEFINITIONS_VA)?;
    let definition = (0..1024)
        .find_map(|index| {
            let row = exe.get(offset + index * 6..offset + (index + 1) * 6)?;
            let id = i16::from_le_bytes([row[0], row[1]]);
            if id == -1 {
                return None;
            }
            (id == 0x42).then_some(row)
        })
        .ok_or("PC collision table lacks model 0x42")?;
    let model = pc_assets::model(pc_assets::record(models_wad, "VAN2BOD.MOD")?)?;
    if model.vertices.is_empty() {
        return Err("empty vehicle collision model".into());
    }
    let margin = definition[4] as i8 as i32;
    let min_x = model
        .vertices
        .iter()
        .map(|v| i32::from(v[0]))
        .min()
        .unwrap();
    let max_x = model
        .vertices
        .iter()
        .map(|v| i32::from(v[0]))
        .max()
        .unwrap();
    let min_z = model
        .vertices
        .iter()
        .map(|v| i32::from(v[2]))
        .min()
        .unwrap();
    let max_z = model
        .vertices
        .iter()
        .map(|v| i32::from(v[2]))
        .max()
        .unwrap();
    let min_x = (min_x - margin).min(-0x40);
    let max_x = (max_x + margin).max(0x40);
    let min_z = (min_z - margin).min(-0x40);
    let max_z = (max_z + margin).max(0x40);
    let code = definition[3] as i8;
    if !matches!(code, 10 | 11 | 12 | 13 | 21) {
        return Err(format!(
            "PC model 0x42 collision code {code} is not oriented"
        ));
    }
    let mut record = prior;
    put_short(&mut record, 0, ((max_x - min_x) >> 1) as i16);
    put_short(&mut record, 2, ((max_z - min_z) >> 1) as i16);
    put_short(&mut record, 10, 1);
    put_short(&mut record, 12, code as i16);
    put_short(&mut record, 14, 0x42);
    put_short(
        &mut record,
        16,
        (definition[2] as i8 as i16).wrapping_sub(1),
    );
    put_short(&mut record, 18, definition[5] as i8 as i16);
    Ok(record)
}

/// Returns the first actor that enters the vehicle footprint, before PC
/// `00409210` applies knockback, health, sound, animation and root movement.
/// A `Some` result requires the caller to run that reaction chain.
pub fn select_vehicle_contact(
    exe: &[u8],
    actors: &[[u8; ACTOR_BYTES]; 8],
    record: &[u8; COLLISION_RECORD_BYTES],
    probe: VehicleCollisionProbe,
) -> Result<Option<usize>, String> {
    let typed = std::array::from_fn(|slot| ContactActor::from_pc_bytes(&actors[slot]).unwrap());
    let mut last_distance = 0;
    select_contact_actor(
        exe,
        &typed,
        VehicleFootprint {
            position: [probe.x, probe.z],
            heading: probe.steering,
            half_extent: [short(record, 0), short(record, 2)],
        },
        &mut last_distance,
    )
    .map(|hit| hit.map(|(slot, _toward)| slot))
}

fn select_contact_actor(
    exe: &[u8],
    actors: &[ContactActor; 8],
    vehicle: VehicleFootprint,
    last_distance: &mut i32,
) -> Result<Option<(usize, i16)>, String> {
    let half = vehicle.half_extent.map(i32::from);
    for (slot, a) in actors.iter().enumerate() {
        if matches!(a.kind, -1 | 17) || a.health <= 0 || a.action == 0x93 || a.movement_lock != 0 {
            continue;
        }
        let (p, toward) = local_point(exe, a, vehicle, last_distance)?;
        if -half[0] < p[0] && p[0] < half[0] && -half[1] < p[1] && p[1] < half[1] {
            return Ok(Some((slot, toward)));
        }
    }
    Ok(None)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VehicleFootprint {
    /// Signed 16.16 source X/Z; collision tests discard fractions only at the
    /// same arithmetic shifts as the PC, after the directional inset.
    pub position: [i32; 2],
    pub heading: i16,
    /// First two signed shorts of the 24-byte oriented control record.
    pub half_extent: [i16; 2],
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ContactActor {
    pub kind: i16,
    pub health: i16,
    pub action: i32,
    pub movement_lock: i16,
    pub position: [i32; 2],
    pub heading: i16,
    pub desired_heading: i16,
    pub contact_target: i8,
    pub damage_accumulator: i16,
    pub attacker: i8,
}
impl Default for ContactActor {
    fn default() -> Self {
        Self {
            kind: -1,
            health: 0,
            action: 0,
            movement_lock: 0,
            position: [0; 2],
            heading: 0,
            desired_heading: 0,
            contact_target: 0,
            damage_accumulator: 0,
            attacker: 0,
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ContactContext {
    /// PC 00c5a6b8. Index 18 overrides the physical reaction heading to zero,
    /// while preserving the side-derived desired heading.
    pub stage_index: i32,
    /// PC 00c5a6b4, reset immediately before shared actor separation.
    pub separation_depth: i32,
    /// PC 00c7504c, written by the shared angle/distance helper.
    pub last_angle_distance: i32,
}
fn local_point(
    exe: &[u8],
    actor: &ContactActor,
    vehicle: VehicleFootprint,
    last_distance: &mut i32,
) -> Result<([i32; 2], i16), String> {
    let toward = angle_and_distance(
        exe,
        actor.position[0] >> 16,
        actor.position[1] >> 16,
        vehicle.position[0] >> 16,
        vehicle.position[1] >> 16,
    )?;
    *last_distance = toward.approximate_distance;
    let toward = toward.angle_index;
    let x = (actor.position[0].wrapping_add(sin(exe, toward)?.wrapping_mul(16)) >> 16)
        .wrapping_sub(vehicle.position[0] >> 16);
    let z = (actor.position[1].wrapping_sub(cos(exe, toward)?.wrapping_mul(16)) >> 16)
        .wrapping_sub(vehicle.position[1] >> 16);
    let angle = ((i32::from(vehicle.heading) >> 5) & 0x7ff) as usize;
    let s = sin(exe, angle)?;
    let c = cos(exe, angle)?;
    Ok((
        [
            c.wrapping_mul(x).wrapping_add(s.wrapping_mul(z)) >> 15,
            c.wrapping_mul(z).wrapping_sub(s.wrapping_mul(x)) >> 15,
        ],
        toward as i16,
    ))
}

/// Runs the first eligible strict-interior contact in source actor slot order.
/// The callback executes each shared callee synchronously against mutable
/// actor/context state. Its writes are observed by later calls and pushes.
/// No-contact scans all 8 slots; one contact returns without testing later slots.
pub fn contact_vehicle_actors(
    exe: &[u8],
    actors: &mut [ContactActor; 8],
    vehicle: VehicleFootprint,
    context: &mut ContactContext,
    mut call: impl FnMut(
        &mut [ContactActor; 8],
        &mut ContactContext,
        usize,
        VehicleReactionCall,
    ) -> Result<(), String>,
) -> Result<Option<VehicleReactionResult>, String> {
    struct ArrayHost<'a,F>{actors:&'a mut[ContactActor;8],call:F}
    impl<F> VehicleContactHost for ArrayHost<'_,F> where F:FnMut(&mut[ContactActor;8],&mut ContactContext,usize,VehicleReactionCall)->Result<(),String>{
        fn actor(&mut self,slot:usize)->Result<Option<ContactActor>,String>{Ok(Some(self.actors[slot]))}
        fn prepare_reaction(&mut self,slot:usize,heading:i16,desired:i16)->Result<(),String>{
            let actor=&mut self.actors[slot];actor.heading=heading;actor.desired_heading=desired;
            actor.contact_target= -1;actor.damage_accumulator=0;Ok(())
        }
        fn clear_credit(&mut self,slot:usize)->Result<(),String>{self.actors[slot].attacker= -1;Ok(())}
        fn set_position(&mut self,slot:usize,position:[i32;2])->Result<(),String>{self.actors[slot].position=position;Ok(())}
        fn call(&mut self,context:&mut ContactContext,slot:usize,call:VehicleReactionCall)->Result<(),String>{(self.call)(self.actors,context,slot,call)}
    }
    contact_vehicle_live(exe,vehicle,context,&mut ArrayHost{actors,call})
}

/// Actual owners are borrowed anew after every synchronous source callee.
/// Returned actor values are read projections only; no copied actor is written
/// back after a callback and no transaction/rollback hides partial mutations.
pub trait VehicleContactHost{
    fn actor(&mut self,slot:usize)->Result<Option<ContactActor>,String>;
    fn prepare_reaction(&mut self,slot:usize,heading:i16,desired:i16)->Result<(),String>;
    fn clear_credit(&mut self,slot:usize)->Result<(),String>;
    fn set_position(&mut self,slot:usize,position:[i32;2])->Result<(),String>;
    fn call(&mut self,context:&mut ContactContext,slot:usize,call:VehicleReactionCall)->Result<(),String>;
}
pub fn contact_vehicle_live(exe:&[u8],vehicle:VehicleFootprint,context:&mut ContactContext,host:&mut impl VehicleContactHost)->Result<Option<VehicleReactionResult>,String>{
    let half=vehicle.half_extent.map(i32::from);
    let mut selected=None;
    for slot in 0..8{
        let Some(actor)=host.actor(slot)? else{continue};
        if matches!(actor.kind,-1|17)||actor.health<=0||actor.action==0x93||actor.movement_lock!=0{continue}
        let(point,toward)=local_point(exe,&actor,vehicle,&mut context.last_angle_distance)?;
        if -half[0]<point[0]&&point[0]<half[0]&&-half[1]<point[1]&&point[1]<half[1]{selected=Some((slot,toward));break}
    }
    let Some((slot,toward))=selected else{return Ok(None)};
    let side=toward.wrapping_mul(32).wrapping_sub(vehicle.heading);
    let desired=((i32::from(vehicle.heading)+if side<=0{-0x4000}else{0x4000})>>5)as i16;
    let heading=if context.stage_index==18{0}else{desired}&0x7ff;
    host.prepare_reaction(slot,heading,desired)?;
    host.call(context,slot,VehicleReactionCall::ClearHands)?;
    host.call(context,slot,VehicleReactionCall::Damage{attacker: -1,base_damage: -100})?;
    host.clear_credit(slot)?;
    host.call(context,slot,VehicleReactionCall::SelectAnimation(0x93))?;
    host.call(context,slot,VehicleReactionCall::RequestImpactSound)?;
    host.call(context,slot,VehicleReactionCall::BuildPose)?;
    context.separation_depth=0;
    host.call(context,slot,VehicleReactionCall::SeparateActor)?;
    for step in 1..=10_000{
        let actor=host.actor(slot)?.ok_or("vehicle victim vanished during synchronous call")?;
        let angle=usize::try_from(actor.heading).map_err(|_|"negative reaction heading after shared call")?;
        let pushed=[actor.position[0].wrapping_sub(sin(exe,angle)?.wrapping_mul(128)),actor.position[1].wrapping_add(cos(exe,angle)?.wrapping_mul(128))];
        host.set_position(slot,pushed)?;
        let actor=host.actor(slot)?.ok_or("vehicle victim vanished after push")?;
        if actor.position!=pushed{return Err(format!("vehicle push owner did not publish: slot={slot} expected={pushed:?} actual={:?}",actor.position))}
        let(point,_)=local_point(exe,&actor,vehicle,&mut context.last_angle_distance)?;
        if point[0]< -half[0]||point[0]>half[0]||point[1]< -half[1]||point[1]>half[1]{return Ok(Some(VehicleReactionResult{actor_slot:slot,push_steps:step}))}
    }
    let actor=host.actor(slot)?.ok_or("vehicle victim vanished at push limit")?;
    let(point,_)=local_point(exe,&actor,vehicle,&mut context.last_angle_distance)?;
    Err(format!("PC vehicle push exceeded 10000 steps: slot={slot}, heading={}, position={:?}, local={point:?}, vehicle={vehicle:?}",actor.heading,actor.position))
}

/// PC record adapter. Only fields used or directly written by 00409210 are
/// exposed. Shared callees own all other actor fields.
impl ContactActor {
    pub fn from_pc_bytes(row: &[u8]) -> Result<Self, String> {
        if row.len() < 0xf4 {
            return Err("short PC actor record".into());
        }
        let s = |at| i16::from_le_bytes(row[at..at + 2].try_into().unwrap());
        let i = |at| i32::from_le_bytes(row[at..at + 4].try_into().unwrap());
        Ok(Self {
            kind: s(0x34),
            health: s(0x42),
            action: i(0x0c),
            movement_lock: s(0x50),
            position: [i(0x28), i(0x30)],
            heading: s(0x38),
            desired_heading: s(0x3e),
            contact_target: row[0x78] as i8,
            damage_accumulator: s(0x4a),
            attacker: row[0x81] as i8,
        })
    }
    pub fn write_pc_fields(&self, row: &mut [u8]) -> Result<(), String> {
        if row.len() < 0xf4 {
            return Err("short PC actor record".into());
        }
        for (at, v) in [
            (0x34, self.kind),
            (0x42, self.health),
            (0x50, self.movement_lock),
            (0x38, self.heading),
            (0x3e, self.desired_heading),
            (0x4a, self.damage_accumulator),
        ] {
            row[at..at + 2].copy_from_slice(&v.to_le_bytes());
        }
        for (at, v) in [
            (0x0c, self.action),
            (0x28, self.position[0]),
            (0x30, self.position[1]),
        ] {
            row[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        row[0x78] = self.contact_target as u8;
        row[0x81] = self.attacker as u8;
        Ok(())
    }
}

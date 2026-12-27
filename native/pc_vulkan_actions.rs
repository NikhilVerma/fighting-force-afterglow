//! Vulkan animation completion decisions from PC 00420110 / 00403680 / 00403b80–00403d60.
//! Action selection and target planning are host requests, not emulated pointers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Completion {
    PlanWhenFinished,
    ClearContactWhenFinished,
    PlanNow,
    AimBeforeVolley,
    StartCharge,
    ContinueCharge,
}
#[derive(Clone, Copy)]
pub struct ActionState {
    pub finished: bool,
    pub flags: u32,
    pub next_attack_tick: i32,
    pub has_player_target: bool,
}
#[derive(Clone, Copy)]
pub struct TargetGeometry {
    pub turn: i16,
    pub distance: i32,
}
#[derive(Debug, PartialEq, Eq)]
pub enum ActionRequest {
    Plan,
    Select(i32),
    Sound { id: i32, volume: i32, pitch: i32 },
}
pub fn tick(
    behavior: Completion,
    state: &mut ActionState,
    now: i32,
    mut target: impl FnMut() -> TargetGeometry,
    mut emit: impl FnMut(ActionRequest),
) {
    match behavior {
        Completion::PlanWhenFinished if state.finished => emit(ActionRequest::Plan),
        Completion::ClearContactWhenFinished if state.finished => state.flags &= !1,
        Completion::PlanNow => emit(ActionRequest::Plan),
        Completion::AimBeforeVolley => {
            let aligned = if state.next_attack_tick <= now && state.has_player_target {
                let g = target();
                g.turn > -0x800 && g.turn < 0x800 && g.distance < 0x501
            } else {
                false
            };
            if state.finished {
                emit(ActionRequest::Select(if aligned { 0x10f } else { 0x110 }));
            }
        }
        Completion::StartCharge if state.finished => {
            emit(ActionRequest::Select(0x112));
            emit(ActionRequest::Sound {
                id: 0xbc,
                volume: 255,
                pitch: 0x1000,
            });
        }
        Completion::ContinueCharge if state.finished => emit(ActionRequest::Select(0x113)),
        _ => {}
    }
}

/// Source 0042cce0 selects Vulkan's table, initialized by 00420110.
/// None identifies a dedicated handler rather than generic completion;
/// `handler_for_slot` names that owner. Never fall back to ordinary AI.
pub fn completion_for_slot(slot: u16) -> Option<Completion> {
    if slot > 0x120 {
        return None;
    }
    Some(match slot {
        0 | 1 => Completion::ClearContactWhenFinished,
        0x39..=0x3c | 0x76 | 0x10f | 0x113 => return None,
        0x45 | 0x52 => Completion::PlanNow,
        0x10e => Completion::AimBeforeVolley,
        0x111 => Completion::StartCharge,
        0x112 => Completion::ContinueCharge,
        _ => Completion::PlanWhenFinished,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RayShot {
    pub model: i32,
    pub position: [i32; 3],
    pub heading: i16,
    pub owner: i16,
}
/// PC 00403740: test the centre ray, then left and right, stopping at
/// the first hit. This is hitscan model 499, not a spawned missile.
pub fn fire_fan(
    owner: i16,
    position: [i32; 3],
    heading: i16,
    mut ray: impl FnMut(RayShot) -> bool,
) -> bool {
    for offset in [0i16, -0x180, 0x180] {
        let shot = RayShot {
            model: 499,
            position: [position[0], position[1].wrapping_sub(0x400000), position[2]],
            heading: heading.wrapping_add(offset).wrapping_mul(32),
            owner,
        };
        if ray(shot) {
            return true;
        }
    }
    false
}
#[derive(Clone, Copy)]
pub struct ChargeState {
    pub position: [i32; 3],
    pub heading: i16,
    pub finished: bool,
    pub has_player_target: bool,
}
#[derive(Clone, Copy)]
pub struct ChargeAim {
    pub heading: i16,
    pub distance: i32,
    pub sine: i16,
    pub cosine: i16,
}
#[derive(Debug, PartialEq, Eq)]
pub enum ChargeRequest {
    MuteLoop,
    Select(i32),
}
/// PC 00403c10. A targeted charge moves on every tick, even the final
/// animation tick, before deciding whether to continue or recover.
pub fn charge_tick(
    state: &mut ChargeState,
    mut aim: impl FnMut() -> ChargeAim,
    mut emit: impl FnMut(ChargeRequest),
) {
    if state.has_player_target {
        let g = aim();
        state.heading = g.heading;
        state.position[0] = state.position[0].wrapping_add(i32::from(g.sine) * 32);
        state.position[2] = state.position[2].wrapping_add(i32::from(g.cosine) * -32);
        if state.finished {
            if g.distance < 448 {
                emit(ChargeRequest::MuteLoop);
                emit(ChargeRequest::Select(0x114));
            } else {
                emit(ChargeRequest::Select(0x113));
            }
        }
    } else if state.finished {
        emit(ChargeRequest::Select(0x114));
    }
}

#[derive(Clone, Copy)]
pub struct VolleyState {
    pub frame_events: u32,
    pub flags: u32,
    pub hit_count: i32,
    pub finished: bool,
    pub has_player_target: bool,
}
/// Services preserve synchronous source callback ordering. Local beam points
/// are transformed by the host using the actor's current pose.
pub trait VolleyHost {
    fn beam(&mut self, effect: i32, first: [i32; 3], second: [i32; 3]);
    fn sound(&mut self, id: i32, volume: i32, pitch: i32);
    fn fire_fan(&mut self) -> bool;
    fn consume_random(&mut self);
    fn turn_to_target(&mut self) -> i16;
    fn select(&mut self, action: i32);
}
/// PC 00403840. The counter counts successful ray fans, not animation ticks.
pub fn volley_tick(state: &mut VolleyState, host: &mut impl VolleyHost) {
    for (bit, effect, x, z) in [
        (0x2000, 0x6c, 0, 0xe0000),
        (0x4000, 0x6a, -0xd0000, -0x70000),
        (0x8000, 0x6b, 0xd0000, -0x70000),
    ] {
        if state.frame_events & bit == 0 {
            continue;
        }
        if state.flags & 2 == 0 {
            host.beam(effect, [x, -0xc00000, z], [x, -0x600000, z]);
        }
        host.sound(0x18, 128, 0x1800);
        state.hit_count = state.hit_count.wrapping_add(i32::from(host.fire_fan()));
    }
    if state.hit_count < 6 {
        if !state.finished {
            return;
        }
        // The original consumes RNG even though the result is unused.
        host.consume_random();
        if state.has_player_target {
            let turn = host.turn_to_target();
            if turn > -0x800 && turn < 0x800 {
                host.select(0x10f);
                return;
            }
        }
    } else {
        state.hit_count = 0;
    }
    host.select(0x110);
}

/// PC 004035e0: hit-reaction chain, entered only after the current clip ends.
/// The caller resolves the source animation slot before invoking this helper.
pub fn recover_hit(finished: bool, current: i32, mut emit: impl FnMut(ActionRequest)) {
    if !finished {
        return;
    }
    match current {
        0x39 | 0x3b => emit(ActionRequest::Select(0x3c)),
        0x3c => emit(ActionRequest::Select(0x3a)),
        0x3a => emit(ActionRequest::Plan),
        _ => {}
    }
}

/// Complete source action-table ownership, without executable addresses in
/// gameplay callers. A null result means the slot is outside the PC table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionHandler {
    Completion(Completion),
    HitRecovery,
    Volley,
    MovingCharge,
    NoOp,
}
pub fn handler_for_slot(slot: u16) -> Option<ActionHandler> {
    Some(match slot {
        0x39..=0x3c => ActionHandler::HitRecovery,
        0x76 => ActionHandler::NoOp,
        0x10f => ActionHandler::Volley,
        0x113 => ActionHandler::MovingCharge,
        _ => ActionHandler::Completion(completion_for_slot(slot)?),
    })
}

///0041cac0, installed for event1000 on Vulkan's LAUNCH1..4. Allocators,
/// actor-local point conversion and synchronous area damage stay with the host.
pub trait ChargeFrameHost {
    type Error;
    fn events(&self) -> u32;
    fn flags(&self) -> u32;
    fn mark_contact(&mut self);
    fn blast(&mut self, model: i32, position: [i32; 3], owner: i16) -> Result<Option<usize>, Self::Error>;
    fn sound(&mut self, id: i32, volume: i32, pitch: i32);
    fn shake(&mut self, duration: i32);
    fn splash(&mut self, position: [i32; 2], blast: Option<usize>) -> Result<(), Self::Error>;
    fn transform(&mut self, local: [i32; 3]) -> Result<[i32; 3], Self::Error>;
    fn trail(&mut self, model: i32, position: [i32; 3], delta: [i32; 3]) -> Result<(), Self::Error>;
}
pub fn charge_frame_event<H: ChargeFrameHost>(
    owner: i16, position: [i32; 2], host: &mut H,
) -> Result<(), H::Error> {
    if host.events() & 0x800 != 0 {
        let blast = host.blast(0x25c, [position[0], 0, position[1]], owner)?;
        host.sound(0x13, 0x80, 0x1800);
        host.shake(16);
        host.splash(position, blast)?;
    }
    // Source rereads events after the area callback, rather than retaining
    // the initial event word across synchronous damage/reaction services.
    let events = host.events();
    if events & 0x2000 != 0 { host.mark_contact(); }
    if events & 0x4000 != 0 && host.flags() & 2 == 0 {
        let first = host.transform([0x400000, 0, 0])?;
        let first_end = host.transform([0x440000, 0x400000, 0])?;
        let second = host.transform([-0x800000, 0, 0])?;
        let second_end = host.transform([-0x840000, 0x400000, 0])?;
        host.trail(0x36d, first, std::array::from_fn(|axis| first_end[axis].wrapping_sub(first[axis])))?;
        host.trail(0x36d, second, std::array::from_fn(|axis| second_end[axis].wrapping_sub(second[axis])))?;
    }
    Ok(())
}

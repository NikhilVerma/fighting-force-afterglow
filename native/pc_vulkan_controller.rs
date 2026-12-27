//! Vulkan's outer update order (PC 004032a0), with synchronous typed services.
#[derive(Clone, Debug)]
pub struct ActorState {
    pub health: i16,
    pub action: i32,
    pub flags: u32,
    pub finished: bool,
    pub grace: i16,
    pub hit_mask: u16,
    pub event_count: i16,
    pub events: u32,
    pub death_age: i8,
    pub partner: Option<u8>,
    pub active: bool,
    pub present: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioState {
    pub engine: i32,
    pub contact: i32,
    pub charge: i32,
    pub intensity: i32,
}
pub trait AudioHost {
    fn play(&mut self, id: i32, volume: i32, pitch: i32) -> i32;
    fn pitch(&mut self, channel: i32, pitch: i32);
    fn volume(&mut self, channel: i32, volume: i32);
}
pub trait Host: AudioHost {
    fn close_contact(&mut self, state: &mut ActorState);
    fn contact_effect(&mut self, state: &mut ActorState);
    fn unlink_partner(&mut self, slot: u8);
    fn begin_death(&mut self, state: &mut ActorState);
    fn restart_animation(&mut self, state: &mut ActorState);
    fn plan(&mut self, state: &mut ActorState);
    fn hit(&mut self, state: &mut ActorState, selector: u8) -> bool;
    fn hit_feedback(&mut self, state: &mut ActorState);
    fn secondary_hit(&mut self, state: &mut ActorState) -> bool;
    fn random(&mut self) -> u32;
    fn animation_event(&mut self, state: &mut ActorState);
    fn defensive_response(&mut self, state: &mut ActorState) -> bool;
    fn action(&mut self, state: &mut ActorState);
}
pub fn tick(state: &mut ActorState, audio: &mut AudioState, host: &mut impl Host) {
    if state.health > 0 {
        host.close_contact(state);
    }
    update_engine_audio(state.action, audio, host);
    let volume = if state.flags & 1 != 0 {
        host.contact_effect(state);
        state.flags &= !1;
        255
    } else {
        0
    };
    host.volume(audio.contact, volume);
    if state.death_age != 0 {
        state.death_age = state.death_age.wrapping_add(1);
        if state.death_age > 60 {
            state.active = false;
            state.present = false;
        }
        return;
    }
    if state.health <= 0 {
        if let Some(partner) = state.partner.take() {
            host.unlink_partner(partner);
        }
        host.begin_death(state);
        return;
    }
    if state.grace > 0 {
        if state.finished {
            host.restart_animation(state);
        }
        state.grace = state.grace.wrapping_sub(1);
        if state.grace == 0 {
            host.plan(state);
        }
        return;
    }
    let events = state.events;
    if events & 0x800 != 0 {
        state.hit_mask = 0;
    }
    for selector in 1..=9 {
        if events & (1 << (selector - 1)) != 0 && host.hit(state, selector) {
            host.hit_feedback(state);
        }
    }
    if events & 0x400 != 0 && host.secondary_hit(state) {
        let sound = (host.random() & 1) as i32 + 0x22;
        host.play(sound, 255, 0x1800);
    }
    if events & 0x1000 != 0 {
        host.animation_event(state);
        state.event_count = state.event_count.wrapping_add(1);
    }
    if !host.defensive_response(state) {
        host.action(state);
    }
}

/// Source engine initialization and modulation; contact effects remain between
/// this prefix and the controller's contact-channel volume write.
pub fn update_engine_audio(action: i32, audio: &mut AudioState, host: &mut impl AudioHost) {
    if audio.engine == -1 {
        audio.engine = host.play(0xb6, 0, 0x1600);
        audio.contact = host.play(0xb9, 255, 0x1800);
        audio.charge = host.play(0xbd, 0, 0x1900);
    }
    let change = if matches!(action, 0x10e | 0x10f) {
        if audio.intensity < 248 {
            8
        } else {
            0
        }
    } else if audio.intensity > 0 {
        -8
    } else {
        0
    };
    if change != 0 {
        audio.intensity = audio.intensity.wrapping_add(change);
        host.pitch(
            audio.engine,
            audio.intensity.wrapping_mul(4).wrapping_add(0x1400),
        );
        host.volume(audio.engine, audio.intensity);
    }
}

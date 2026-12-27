//! Vulkan target planning from PC 00403d70. Shared target choice and pathing
//! remain synchronous services so their state changes are visible immediately.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    None,
    Player,
    Partner,
    Item,
    Other,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Approach {
    Player,
    ArmedPlayer,
    Partner,
    Item,
}
pub trait PlannerHost {
    fn sound(&mut self, id: i32, volume: i32, pitch: i32);
    fn current_action(&mut self) -> i32;
    fn refresh_target(&mut self) -> Target;
    fn navigate(&mut self, approach: Approach) -> bool;
    fn default_action(&self) -> i32;
    fn finished(&self) -> bool;
    fn select(&mut self, action: i32);
    /// Effective right-hand model, falling back to left when absent/retired.
    fn held_model(&self) -> Option<i32>;
    fn target_item_model(&self) -> i32;
    fn player_distance(&mut self) -> i32;
    fn finish_attack(&mut self);
}
fn fallback(current: i32, host: &mut impl PlannerHost) {
    let action = host.default_action();
    if current != action || host.finished() {
        host.select(action);
    }
}
pub fn plan(footstep_event: bool, host: &mut impl PlannerHost) {
    if footstep_event {
        host.sound(0x11, 240, 0x1800);
    }
    let current = host.current_action();
    match host.refresh_target() {
        Target::None | Target::Other => fallback(current, host),
        Target::Partner => {
            if !host.navigate(Approach::Partner) {
                fallback(current, host);
            }
        }
        Target::Item => {
            if host.navigate(Approach::Item) {
                return;
            }
            let model = host.target_item_model();
            let action = if model >= 0x20a {
                0x79
            } else if matches!(model, 0x1fa..=0x1fd) {
                0x7b
            } else if matches!(model, 0x203 | 0x1f8) {
                0x7e
            } else {
                0x76
            };
            host.select(action);
        }
        Target::Player => {
            let navigating = if host.held_model().is_some() {
                host.navigate(Approach::ArmedPlayer)
            } else {
                let moving = host.navigate(Approach::Player);
                // Source remeasures after navigation, even when navigation succeeds.
                let distance = host.player_distance();
                if distance >= 0x501 {
                    host.select(0x111);
                    true
                } else if distance > 0x280 {
                    host.select(0x10e);
                    host.sound(0xb4, 192, 0x1800);
                    true
                } else {
                    moving
                }
            };
            if !navigating {
                host.finish_attack();
            }
        }
    }
}

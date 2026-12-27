//! Physical devices have explicit session owners. Effective action queues
//! remain owned by PlayerIntents; disconnects never reassign another pad.
use bevy::prelude::*;
use crate::user_settings::controls::{Action, Bindings, Key, Layout, Pad};

#[path = "player_input_routing/steering.rs"]
mod steering;
pub(crate) use steering::SteeringMemory;
pub(super) use steering::route_with_steering;
use steering::Directions;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct PlayerSlot(u8);
impl PlayerSlot {
    pub(crate) const FIRST: Self = Self(0);
    pub(crate) fn new(slot:u8)->Result<Self,&'static str>{
        if slot<2{Ok(Self(slot))}else{Err("player input slot must be 0 or 1")}
    }
    pub(crate) fn index(self)->usize{usize::from(self.0)}
}
///Remaster platform policy, separate from source controller/action timing.
///Absent/default means the existing Solo keyboard+all-pads aggregate.
#[derive(Resource, Clone, Debug, Default)]
pub(crate) struct InputAssignments { mode:AssignmentMode }
#[derive(Clone,Debug,Default)]
enum AssignmentMode {
    #[default]
    Solo,
    Paired { keyboard: Option<PlayerSlot>, pads: Vec<(Entity, PlayerSlot)> },
}
impl InputAssignments {
    pub(crate) fn paired(keyboard:Option<PlayerSlot>, pads:Vec<(Entity,PlayerSlot)>)->Result<Self,&'static str>{
        let mut present=[false;2];
        if let Some(owner)=keyboard{present[owner.index()]=true;}
        let mut devices=std::collections::HashSet::new();
        for (device,owner) in &pads{
            if !devices.insert(*device){return Err("gamepad assigned more than once");}
            present[owner.index()]=true;
        }
        if !present.into_iter().all(|p|p){return Err("each player needs an assigned input device");}
        Ok(Self{mode:AssignmentMode::Paired{keyboard,pads}})
    }
    pub(crate) fn devices(&self) -> Option<[crate::local_coop::Device; 2]> {
        use crate::local_coop::Device;
        let AssignmentMode::Paired { keyboard, pads } = &self.mode else { return None };
        let mut devices = [None; 2];
        if let Some(owner) = keyboard { devices[owner.index()] = Some(Device::Keyboard); }
        for &(pad, owner) in pads { devices[owner.index()] = Some(Device::Pad(pad)); }
        Some([devices[0]?, devices[1]?])
    }
    pub(crate) fn player_count(&self)->usize{match &self.mode{AssignmentMode::Solo=>1,AssignmentMode::Paired{..}=>2}}
    pub(super) fn keyboard_owner(&self)->Option<PlayerSlot>{match &self.mode{AssignmentMode::Solo=>Some(PlayerSlot::FIRST),AssignmentMode::Paired{keyboard,..}=>*keyboard}}
    pub(super) fn pad_owner(&self,device:Entity)->Option<PlayerSlot>{match &self.mode{
        AssignmentMode::Solo=>Some(PlayerSlot::FIRST),AssignmentMode::Paired{pads,..}=>pads.iter().find(|(id,_)|*id==device).map(|(_,owner)|*owner)}}
    pub(crate) fn diagnostic(&self)->serde_json::Value{match &self.mode{
        AssignmentMode::Solo=>serde_json::json!({"mode":"solo_aggregate","keyboard_player":0,"all_gamepads_player":0}),
        AssignmentMode::Paired{keyboard,pads}=>serde_json::json!({"mode":"explicit_pair","keyboard_player":keyboard.map(PlayerSlot::index),
            "gamepads":pads.iter().map(|(id,owner)|serde_json::json!({"entity":format!("{id:?}"),"player":owner.index()})).collect::<Vec<_>>()})}}
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct PhysicalButtons {
    pub punch: bool,
    pub kick: bool,
    pub grab: bool,
    pub backfist: bool,
    pub jump: bool,
    pub sprint: bool,
    pub run_pressed: bool,
    pub primary_held: bool,
    pub kick_held: bool,
    pub jump_held: bool,
    pub camera_distance_held: bool,
    pub interact: bool,
}
impl PhysicalButtons {
    fn merge(&mut self, other: Self) {
        self.punch |= other.punch;
        self.kick |= other.kick;
        self.grab |= other.grab;
        self.backfist |= other.backfist;
        self.jump |= other.jump;
        self.sprint |= other.sprint;
        self.run_pressed |= other.run_pressed;
        self.primary_held |= other.primary_held;
        self.kick_held |= other.kick_held;
        self.jump_held |= other.jump_held;
        self.camera_distance_held |= other.camera_distance_held;
        self.interact |= other.interact;
    }
}
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum DeviceKind {
    Keyboard,
    Gamepad(Option<Entity>),
}
#[derive(Clone, Copy, Debug)]
pub(super) struct DeviceSample {
    owner: PlayerSlot,
    kind: DeviceKind,
    analog: Vec2,
    digital: Directions,
    buttons: PhysicalButtons,
}
impl DeviceSample {
    

    pub(super) fn mapped_keyboard(owner: PlayerSlot, keys: &ButtonInput<KeyCode>, layout: &Layout<Key>) -> Self {
        let held = |action| layout.get(action).held(keys);
        let edge = |action| layout.get(action).edge(keys);
        Self {
            owner,
            kind: DeviceKind::Keyboard,
            analog: Vec2::ZERO,
            digital: Directions::sample(held, edge),
            buttons: PhysicalButtons::sample(held, edge),
        }
    }

    

    pub(super) fn mapped_gamepad(owner: PlayerSlot, pad: &Gamepad, zone: f32, layout: &Layout<Pad>) -> Self {
        let stick = pad.left_stick();
        let magnitude = stick.length();
        let analog = if magnitude > zone {
            stick.normalize_or_zero() * ((magnitude - zone) / (1.0 - zone)).min(1.0)
        } else { Vec2::ZERO };
        let held = |action| {
            let button = layout.get(action).physical();
            pad.pressed(button) || (action == Action::Run
                && matches!(button, GamepadButton::LeftTrigger2 | GamepadButton::RightTrigger2)
                && pad.get(button).unwrap_or_default() > 0.3)
        };
        let edge = |action| pad.just_pressed(layout.get(action).physical());
        Self {
            owner,
            kind: DeviceKind::Gamepad(None),
            analog,
            digital: Directions::sample(held, edge),
            buttons: PhysicalButtons::sample(held, edge),
        }
    }

    pub(super) fn on_pad(mut self, entity: Entity) -> Self {
        debug_assert!(matches!(self.kind, DeviceKind::Gamepad(_)));
        self.kind = DeviceKind::Gamepad(Some(entity));
        self
    }
}

impl PhysicalButtons {
    fn sample(held: impl Fn(Action) -> bool, edge: impl Fn(Action) -> bool) -> Self {
        Self {
            punch: edge(Action::Punch),
            kick: edge(Action::Kick),
            grab: edge(Action::Special),
            backfist: edge(Action::Rear),
            jump: edge(Action::Jump),
            sprint: held(Action::Run),
            run_pressed: edge(Action::Run),
            primary_held: held(Action::Punch),
            kick_held: held(Action::Kick),
            jump_held: held(Action::Jump),
            camera_distance_held: held(Action::Distance),
            interact: edge(Action::Interact),
        }
    }
}

/// The hints use the same committed layout as the input reader. No joystick
/// drift can change which button is shown to the keyboard player in co-op.
#[derive(Resource, Default)]
pub(crate) struct InputLegend {
    pub(super) bindings: Bindings,
    pub(super) pads: [bool; 2],
}
impl InputLegend {
    pub(crate) fn label(&self, player: PlayerSlot, action: Action) -> &'static str {
        if self.pads[player.index()] { self.bindings.pads[player.index()].get(action).label() }
        else { self.bindings.keyboard.get(action).label() }
    }

    pub(crate) fn help(&self, player: PlayerSlot) -> String {
        self.help_with_interact(player, false)
    }

    pub(crate) fn help_with_interact(&self, player: PlayerSlot, separate: bool) -> String {
        use Action::*;
        let button = |action| self.label(player, action);
        let (move_keys, pause) = if self.pads[player.index()] {
            ("Left stick".into(), "Start")
        } else {
            ([Forward, Left, Back, Right].map(button).join(" "), "Esc")
        };
        let primary = if separate {
            format!("{} punch  {} pick up", button(Punch), button(Interact))
        } else {
            format!("{} punch/pickup", button(Punch))
        };
        format!("{move_keys} move  {} run  {} jump  {primary}  {} kick  {} grab/rear  {pause} pause",
            button(Run), button(Jump), button(Kick), button(Special))
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct PhysicalFrame {pub movement:Vec2,pub buttons:PhysicalButtons}
pub(super) struct RoutedFrames([PhysicalFrame;2]);
impl RoutedFrames{pub(super) fn frame(&self,slot:PlayerSlot)->PhysicalFrame{self.0[slot.index()]}}
pub(super) fn route(samples:impl IntoIterator<Item=DeviceSample>)->RoutedFrames{
    combine(samples, |sample| (sample.analog, sample.digital.axis()))
}

fn combine(
    samples: impl IntoIterator<Item = DeviceSample>,
    mut movement: impl FnMut(&DeviceSample) -> (Vec2, Vec2),
) -> RoutedFrames {
    let mut keys = [Vec2::ZERO; 2];
    let mut pads = [Vec2::ZERO; 2];
    let mut frames = [PhysicalFrame::default(); 2];
    for sample in samples {
        let i = sample.owner.index();
        let (analog, digital) = movement(&sample);
        match sample.kind {
            DeviceKind::Keyboard => keys[i] += digital.normalize_or_zero(),
            // Preserve the original addition order for classic controls.
            DeviceKind::Gamepad(_) => {
                pads[i] += analog;
                pads[i] += digital;
            }
        }
        frames[i].buttons.merge(sample.buttons);
    }
    for i in 0..2 {
        frames[i].movement = (keys[i] + pads[i]).clamp_length_max(1.0);
    }
    RoutedFrames(frames)
}



//! Player preferences at the physical input boundary. The game and its moves
//! still receive actions. Menu navigation and system shortcuts stay available
//! even after the player reassigns every gameplay button.
use bevy::prelude::{ButtonInput, GamepadButton, KeyCode};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Forward,
    Left,
    Back,
    Right,
    Run,
    Punch,
    Kick,
    Special,
    Rear,
    Jump,
    Distance,
    // Saved layouts are positional. Append new actions after the old slots.
    Interact,
}

impl Action {
    pub const ALL: [Self; 12] = [
        Self::Forward,
        Self::Left,
        Self::Back,
        Self::Right,
        Self::Run,
        Self::Punch,
        Self::Kick,
        Self::Special,
        Self::Rear,
        Self::Jump,
        Self::Distance,
        Self::Interact,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Forward => "Move up",
            Self::Left => "Move left",
            Self::Back => "Move down",
            Self::Right => "Move right",
            Self::Run => "Run",
            Self::Punch => "Punch / pick up",
            Self::Kick => "Kick",
            Self::Special => "Grab / rear attack",
            Self::Rear => "Rear attack / chain",
            Self::Jump => "Jump / throw bulky item",
            Self::Distance => "Hold distant camera",
            Self::Interact => "Interact",
        }
    }

    pub fn display_label(self, separate_interact: bool) -> &'static str {
        if self == Self::Punch && separate_interact {
            "Punch"
        } else {
            self.label()
        }
    }
}

// Keep the saved names independent of platform key numbers and unstable
// device-specific Other(...) buttons. Unknown/reserved inputs cannot load.
macro_rules! buttons {
    ($name:ident, $physical:ident, $($button:ident => $label:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        pub(crate) enum $name { $($button),+ }

        impl $name {
            pub fn capture(button: $physical) -> Option<Self> {
                match button { $($physical::$button => Some(Self::$button),)+ _ => None }
            }
            pub fn physical(self) -> $physical {
                match self { $(Self::$button => $physical::$button,)+ }
            }
            pub fn label(self) -> &'static str {
                match self { $(Self::$button => $label,)+ }
            }
        }
    };
}
buttons!(Key, KeyCode,
    KeyA=>"A", KeyB=>"B", KeyC=>"C", KeyD=>"D", KeyE=>"E", KeyF=>"F",
    KeyH=>"H", KeyI=>"I", KeyJ=>"J", KeyK=>"K", KeyL=>"L", KeyM=>"M",
    KeyN=>"N", KeyO=>"O", KeyP=>"P", KeyQ=>"Q", KeyR=>"R", KeyS=>"S",
    KeyT=>"T", KeyU=>"U", KeyV=>"V", KeyW=>"W", KeyX=>"X", KeyY=>"Y", KeyZ=>"Z",
    Digit0=>"0", Digit1=>"1", Digit2=>"2", Digit3=>"3", Digit4=>"4",
    Digit5=>"5", Digit6=>"6", Digit7=>"7", Digit8=>"8", Digit9=>"9",
    ArrowUp=>"Up", ArrowDown=>"Down", ArrowLeft=>"Left", ArrowRight=>"Right",
    Numpad0=>"Num 0", Numpad1=>"Num 1", Numpad2=>"Num 2", Numpad3=>"Num 3",
    Numpad4=>"Num 4", Numpad5=>"Num 5", Numpad6=>"Num 6", Numpad7=>"Num 7",
    Numpad8=>"Num 8", Numpad9=>"Num 9", NumpadAdd=>"Num +", NumpadSubtract=>"Num −",
    NumpadMultiply=>"Num ×", NumpadDivide=>"Num ÷", NumpadDecimal=>"Num .",
    Space=>"Space", ShiftLeft=>"Shift", Backspace=>"Backspace", Delete=>"Delete",
    Semicolon=>";", Comma=>",", Period=>".", Slash=>"/", Backslash=>"\\",
    Quote=>"'", Minus=>"-", Equal=>"=", BracketLeft=>"[", BracketRight=>"]",
    Home=>"Home", End=>"End", PageDown=>"Page Down", PageUp=>"Page Up",
);
impl Key {
    pub fn from_code(code: KeyCode) -> Option<Key> {
        Self::capture(if code == KeyCode::ShiftRight {
            KeyCode::ShiftLeft
        } else {
            code
        })
    }

    pub fn held(self, input: &ButtonInput<KeyCode>) -> bool {
        input.pressed(self.physical())
            || self == Self::ShiftLeft && input.pressed(KeyCode::ShiftRight)
    }

    pub fn edge(self, input: &ButtonInput<KeyCode>) -> bool {
        input.just_pressed(self.physical())
            || self == Self::ShiftLeft && input.just_pressed(KeyCode::ShiftRight)
    }
}

buttons!(Pad, GamepadButton,
    North=>"Y / North", South=>"A / South", West=>"X / West", East=>"B / East",
    DPadUp=>"D-pad up", DPadDown=>"D-pad down", DPadLeft=>"D-pad left", DPadRight=>"D-pad right",
    LeftTrigger=>"LB", RightTrigger=>"RB", LeftTrigger2=>"LT", RightTrigger2=>"RT",
    LeftThumb=>"Left stick (L3)", RightThumb=>"Right stick (R3)", Select=>"Select", C=>"C", Z=>"Z",
);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub(crate) struct Layout<Button>([Button; Action::ALL.len()]);

impl<'de, Button: Copy + Eq + Deserialize<'de>> Deserialize<'de> for Layout<Button>
where
    Self: Default,
{
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // Earlier settings stored exactly eleven buttons on each device.
        // Keep all of them, even when the player has already claimed E or RB.
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Saved<Button> {
            Current([Button; Action::ALL.len()]),
            Previous([Button; Action::Interact as usize]),
        }
        match Saved::<Button>::deserialize(deserializer)? {
            Saved::Current(buttons) => Ok(Self(buttons)),
            Saved::Previous(old) => {
                let mut layout = Self::default();
                // Try Interact first. Twelve unique defaults always leave at
                // least one free button against the eleven saved bindings.
                let available = layout
                    .0
                    .into_iter()
                    .rev()
                    .find(|key| !old.contains(key))
                    .ok_or_else(|| serde::de::Error::custom("no free Interact binding"))?;
                layout.0[..old.len()].copy_from_slice(&old);
                layout.0[Action::Interact as usize] = available;
                Ok(layout)
            }
        }
    }
}

impl<Button: Copy + Eq> Layout<Button> {
    pub fn get(&self, action: Action) -> Button {
        self.0[action as usize]
    }

    /// Switching an occupied button preserves a complete, one-to-one layout.
    pub fn assign(&mut self, action: Action, button: Button) -> Option<Action> {
        let previous = self.get(action);
        if previous == button {
            return None;
        }
        let conflict = Action::ALL
            .into_iter()
            .find(|&other| self.get(other) == button);
        if let Some(other) = conflict {
            self.0[other as usize] = previous;
        }
        self.0[action as usize] = button;
        conflict
    }

    fn unique(&self) -> bool {
        self.0
            .iter()
            .enumerate()
            .all(|(i, button)| !self.0[..i].contains(button))
    }
}

impl Default for Layout<Key> {
    fn default() -> Self {
        use Key::*;
        Self([
            KeyW, KeyA, KeyS, KeyD, ShiftLeft, KeyJ, KeyK, KeyL, KeyI, Space, KeyC, KeyE,
        ])
    }
}
impl Default for Layout<Pad> {
    fn default() -> Self {
        use Pad::*;
        Self([
            DPadUp,
            DPadLeft,
            DPadDown,
            DPadRight,
            RightTrigger2,
            West,
            North,
            East,
            LeftTrigger,
            South,
            RightThumb,
            RightTrigger,
        ])
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Bindings {
    pub keyboard: Layout<Key>,
    /// Player-relative, never keyed by a transient OS or Bevy device ID.
    pub pads: [Layout<Pad>; 2],
}
impl Bindings {
    pub fn validate(&self) -> Result<(), String> {
        if !self.keyboard.unique() || self.pads.iter().any(|pad| !pad.unique()) {
            return Err("Choose a different button for each action on the same device".into());
        }
        Ok(())
    }
}



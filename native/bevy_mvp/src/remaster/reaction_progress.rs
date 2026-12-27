//! One ordinary-reaction clock. Null selections have no decoded ADT frame;
//! their exhaustion is written at the owning actor's ordered late prepass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReactionProgress {
    /// Existing native one-based decoded cursor. This bounded migration keeps
    /// bound animation timing; it does not turn it into a new source decoder.
    Animated { decoded_frame: usize },
    /// Accepted37A60 with a null bank entry: source next_frame=0.
    NullSelected,
    ///43B000 has visited this actor's slot and observed that null entry.
    NullExhausted,
}
impl ReactionProgress {
    /// The caller must resolve the actual character bank at selection time.
    pub fn for_binding(bound: bool) -> Self {
        if bound { Self::Animated { decoded_frame: 1 } } else { Self::NullSelected }
    }
    pub fn animated_frame(self) -> Option<usize> {
        match self { Self::Animated { decoded_frame } => Some(decoded_frame), _ => None }
    }
    /// Null0/-1 is exact source state. Bound cursor conversion deliberately
    /// retains the pre-existing native progression convention.
    pub fn source_next_frame(self, bound_length: Option<usize>) -> Result<i32, String> {
        match (self, bound_length) {
            (Self::NullSelected, None) => Ok(0),
            (Self::NullExhausted, None) => Ok(-1),
            (Self::Animated { decoded_frame }, Some(length)) if length > 0 => {
                if decoded_frame == 0 { return Err("animated reaction cursor must be one-based".into()); }
                if decoded_frame >= length { Ok(-1) } else {
                    i32::try_from(decoded_frame).map_err(|_| "reaction cursor exceeds source integer".into())
                }
            }
            (Self::Animated { .. }, None) => Err("animated reaction clock has a null bank binding".into()),
            (Self::Animated { .. }, Some(_)) => Err("animated reaction bank has zero frames".into()),
            (_, Some(_)) => Err("null reaction clock has a bound animation".into()),
        }
    }
    /// Call only at this actor's actual43B000 prepass, not at frame start,
    /// controller entry, or after all actors have already moved.
    pub fn mark_null_exhausted_at_prepass(&mut self) -> bool {
        if *self == Self::NullSelected { *self = Self::NullExhausted; true } else { false }
    }
    pub fn advance_animated(&mut self) -> Result<(), String> {
        match self {
            Self::Animated { decoded_frame } => {
                *decoded_frame = decoded_frame.checked_add(1).ok_or("reaction cursor overflow")?;
                Ok(())
            }
            _ => Err("cannot decode or advance a null reaction".into()),
        }
    }
    pub fn set_animated_frame(&mut self, frame: usize) -> Result<(), String> {
        if frame == 0 { return Err("animated reaction cursor must be one-based".into()); }
        match self {
            Self::Animated { decoded_frame } => { *decoded_frame = frame; Ok(()) }
            _ => Err("cannot install an animated cursor into a null reaction".into()),
        }
    }
}


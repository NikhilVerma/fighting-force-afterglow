//!Complete terminal session values. No profile file or absolute render frame is restored.
use super::*;
use crate::post_game_flow::{PostGameDisplay, PostGamePhase};
use bevy::{
    reflect::{structs::DynamicStruct, FromReflect, PartialReflect, ReflectRef, Typed},
    time::Stopwatch,
};
use fighting_force_pc_core::{
    pc_high_scores::{NameEntry, ROW_BYTES, ROW_COUNT, TABLE_BYTES},
    pc_score_name_entry::{ScoreNameEntry, ScoreNameEntryCheckpoint},
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::time::Duration;

fn required_option<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    Option::<T>::deserialize(d)
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DurationValue {
    seconds: u64,
    nanoseconds: u32,
}
impl From<Duration> for DurationValue {
    fn from(v: Duration) -> Self {
        Self {
            seconds: v.as_secs(),
            nanoseconds: v.subsec_nanos(),
        }
    }
}
impl DurationValue {
    fn restore(&self) -> Result<Duration, String> {
        if self.nanoseconds >= 1_000_000_000 {
            return Err("saved timer nanoseconds are not canonical".into());
        }
        Ok(Duration::new(self.seconds, self.nanoseconds))
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ModeValue {
    Once,
    Repeating,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TimerValue {
    version: u32,
    elapsed: DurationValue,
    duration: DurationValue,
    mode: ModeValue,
    paused: bool,
    finished: bool,
    times_finished_this_tick: u32,
}
fn timer_layout(timer: &Timer) -> Result<(), String> {
    let ReflectRef::Struct(fields) = timer.reflect_ref() else {
        return Err("Timer reflection is not a struct".into());
    };
    let names = [
        "stopwatch",
        "duration",
        "mode",
        "finished",
        "times_finished_this_tick",
    ];
    if fields.field_len() != names.len() || names.iter().any(|name| fields.field(name).is_none()) {
        return Err("Timer reflection schema differs from the Bevy0.20 checkpoint adapter".into());
    }
    let Some(stopwatch) = fields.field("stopwatch") else {
        return Err("Timer stopwatch field absent".into());
    };
    let ReflectRef::Struct(fields) = stopwatch.reflect_ref() else {
        return Err("Timer stopwatch reflection is not a struct".into());
    };
    if fields.field_len() != 2
        || fields.field("elapsed").is_none()
        || fields.field("is_paused").is_none()
    {
        return Err(
            "Stopwatch reflection schema differs from the Bevy0.20 checkpoint adapter".into(),
        );
    }
    Ok(())
}
impl TimerValue {
    fn capture(timer: &Timer) -> Result<Self, String> {
        timer_layout(timer)?;
        Ok(Self {
            version: 1,
            elapsed: timer.elapsed().into(),
            duration: timer.duration().into(),
            mode: match timer.mode() {
                TimerMode::Once => ModeValue::Once,
                TimerMode::Repeating => ModeValue::Repeating,
            },
            paused: timer.is_paused(),
            finished: timer.is_finished(),
            times_finished_this_tick: timer.times_finished_this_tick(),
        })
    }
    fn restore(&self) -> Result<Timer, String> {
        if self.version != 1 {
            return Err("unsupported timer checkpoint version".into());
        }
        timer_layout(&Timer::default())?;
        let mut stopwatch = Stopwatch::new();
        stopwatch.set_elapsed(self.elapsed.restore()?);
        if self.paused {
            stopwatch.pause();
        }
        let mut value = DynamicStruct::default();
        value.set_represented_type(Some(Timer::type_info()));
        value.insert("stopwatch", stopwatch);
        value.insert("duration", self.duration.restore()?);
        value.insert(
            "mode",
            match self.mode {
                ModeValue::Once => TimerMode::Once,
                ModeValue::Repeating => TimerMode::Repeating,
            },
        );
        value.insert("finished", self.finished);
        value.insert("times_finished_this_tick", self.times_finished_this_tick);
        let timer = Timer::from_reflect(&value)
            .ok_or("Timer could not be reconstructed through FromReflect")?;
        if TimerValue::capture(&timer)? != *self {
            return Err("reconstructed timer differs from its complete checkpoint value".into());
        }
        Ok(timer)
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RowValue {
    score: u32,
    name: [u8; 4],
    marker: u32,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ScoresValue {
    rows: [RowValue; ROW_COUNT],
}
impl From<&HighScores> for ScoresValue {
    fn from(v: &HighScores) -> Self {
        Self {
            rows: (*v.rows()).map(|v| RowValue {
                score: v.score,
                name: v.name,
                marker: v.marker,
            }),
        }
    }
}
impl ScoresValue {
    fn restore(&self) -> Result<HighScores, String> {
        let mut bytes = [0u8; TABLE_BYTES];
        for (i, v) in self.rows.iter().enumerate() {
            let at = i * ROW_BYTES;
            bytes[at..at + 4].copy_from_slice(&v.score.to_le_bytes());
            bytes[at + 4..at + 8].copy_from_slice(&v.name);
            bytes[at + 8..at + 12].copy_from_slice(&v.marker.to_le_bytes());
        }
        HighScores::from_bytes(&bytes)
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestValue {
    pc_player: u8,
    rank: u64,
    score: u32,
}
impl RequestValue {
    fn capture(v: NameEntry) -> Result<Self, String> {
        Ok(Self {
            pc_player: v.pc_player,
            rank: u64::try_from(v.rank).map_err(|_| "score rank exceeds disk index")?,
            score: v.score,
        })
    }
    fn restore(self) -> Result<NameEntry, String> {
        let rank = usize::try_from(self.rank).map_err(|_| "score rank exceeds host index")?;
        if rank >= ROW_COUNT || self.pc_player > 2 {
            return Err("saved score request rank/player is invalid".into());
        }
        Ok(NameEntry {
            pc_player: self.pc_player,
            rank,
            score: self.score,
        })
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct EditorValue {
    name: [u8; 4],
    position: u64,
    selector: i32,
    previous_input: u32,
    pressed_input: u32,
    finished: bool,
    rejected_delete: bool,
    placeholder: [u8; 4],
}
impl EditorValue {
    fn capture(v: &ScoreNameEntry) -> Result<Self, String> {
        let v = v.checkpoint_value();
        Ok(Self {
            name: v.name,
            position: u64::try_from(v.position)
                .map_err(|_| "score editor position exceeds disk index")?,
            selector: v.selector,
            previous_input: v.previous_input,
            pressed_input: v.pressed_input,
            finished: v.finished,
            rejected_delete: v.rejected_delete,
            placeholder: v.placeholder,
        })
    }
    fn restore(self) -> Result<ScoreNameEntry, String> {
        ScoreNameEntry::from_checkpoint_value(ScoreNameEntryCheckpoint {
            name: self.name,
            position: usize::try_from(self.position)
                .map_err(|_| "score editor position exceeds host index")?,
            selector: self.selector,
            previous_input: self.previous_input,
            pressed_input: self.pressed_input,
            finished: self.finished,
            rejected_delete: self.rejected_delete,
            placeholder: self.placeholder,
        })
    }
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum PhaseValue {
    Inactive,
    NameEntry {
        request: RequestValue,
        editor: EditorValue,
    },
    NameHold {
        request: RequestValue,
        preview: [u8; 4],
        name: [u8; 4],
        remaining: u8,
    },
    ClearHold {
        remaining: u8,
    },
    ReturnToMenu,
}
impl PhaseValue {
    fn capture(v: &PostGamePhase) -> Result<Self, String> {
        Ok(match v {
            PostGamePhase::Inactive => Self::Inactive,
            PostGamePhase::NameEntry { request, editor } => Self::NameEntry {
                request: RequestValue::capture(*request)?,
                editor: EditorValue::capture(editor)?,
            },
            PostGamePhase::NameHold {
                request,
                preview,
                name,
                remaining,
            } => Self::NameHold {
                request: RequestValue::capture(*request)?,
                preview: *preview,
                name: *name,
                remaining: *remaining,
            },
            PostGamePhase::ClearHold { remaining } => Self::ClearHold {
                remaining: *remaining,
            },
            PostGamePhase::ReturnToMenu => Self::ReturnToMenu,
        })
    }
    fn restore(self) -> Result<PostGamePhase, String> {
        Ok(match self {
            Self::Inactive => PostGamePhase::Inactive,
            Self::NameEntry { request, editor } => PostGamePhase::NameEntry {
                request: request.restore()?,
                editor: editor.restore()?,
            },
            Self::NameHold {
                request,
                preview,
                name,
                remaining,
            } => {
                if remaining == 0 {
                    return Err("saved name hold has zero remaining frames".into());
                }
                PostGamePhase::NameHold {
                    request: request.restore()?,
                    preview,
                    name,
                    remaining,
                }
            }
            Self::ClearHold { remaining } => {
                if remaining == 0 {
                    return Err("saved clear hold has zero remaining frames".into());
                }
                PostGamePhase::ClearHold { remaining }
            }
            Self::ReturnToMenu => PostGamePhase::ReturnToMenu,
        })
    }
}
#[derive(Serialize, Deserialize)]
#[serde(
    remote = "PostGameDisplay",
    tag = "kind",
    rename_all = "snake_case",
    deny_unknown_fields
)]
enum DisplayValue {
    Clear,
    NameEntry {
        pc_player: u8,
        score: u32,
        preview_name: [u8; 4],
    },
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionValue {
    version: u32,
    scores: ScoresValue,
    phase: PhaseValue,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    next_score: Option<crate::post_game_flow::PendingScore>,
    cadence: TimerValue,
    #[serde(with = "DisplayValue")]
    display: PostGameDisplay,
    final_clear_pending: bool,
    #[serde(deserialize_with = "required_option")]
    scores_before: Option<ScoresValue>,
    source_input: u32,
    source_edges: u32,
    presented_frames: u64,
    submitted_score: u32,
    submitted_marker: u32,
    #[serde(deserialize_with = "required_option")]
    submitted_rank: Option<u64>,
}
impl Serialize for PostGameSession {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        SessionValue {
            version: if self.flow.next_score.is_some() { 2 } else { 1 },
            next_score: self.flow.next_score,
            scores: ScoresValue::from(&self.flow.scores),
            phase: PhaseValue::capture(&self.flow.phase).map_err(serde::ser::Error::custom)?,
            cadence: TimerValue::capture(&self.cadence).map_err(serde::ser::Error::custom)?,
            display: self.display.clone(),
            final_clear_pending: self.final_clear_pending,
            scores_before: self.scores_before.as_ref().map(ScoresValue::from),
            source_input: self.source_input,
            source_edges: self.source_edges,
            presented_frames: self.presented_frames,
            submitted_score: self.submitted_score,
            submitted_marker: self.submitted_marker,
            submitted_rank: self
                .submitted_rank
                .map(u64::try_from)
                .transpose()
                .map_err(serde::ser::Error::custom)?,
        }
        .serialize(s)
    }
}
impl<'de> Deserialize<'de> for PostGameSession {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = SessionValue::deserialize(d)?;
        if !matches!((v.version, v.next_score.is_some()), (1, false) | (2, true)) {
            return Err(serde::de::Error::custom(
                "unsupported terminal checkpoint version",
            ));
        }
        let submitted_rank = v
            .submitted_rank
            .map(usize::try_from)
            .transpose()
            .map_err(serde::de::Error::custom)?;
        if submitted_rank.is_some_and(|rank| rank >= ROW_COUNT) {
            return Err(serde::de::Error::custom(
                "saved submitted rank exceeds score table",
            ));
        }
        let saved = Self {
            flow: PostGameFlow {
                next_score: v.next_score,
                scores: v.scores.restore().map_err(serde::de::Error::custom)?,
                phase: v.phase.restore().map_err(serde::de::Error::custom)?,
            },
            cadence: v.cadence.restore().map_err(serde::de::Error::custom)?,
            display: v.display,
            final_clear_pending: v.final_clear_pending,
            scores_before: v
                .scores_before
                .map(|v| v.restore())
                .transpose()
                .map_err(serde::de::Error::custom)?,
            source_input: v.source_input,
            source_edges: v.source_edges,
            presented_frames: v.presented_frames,
            submitted_score: v.submitted_score,
            submitted_marker: v.submitted_marker,
            submitted_rank,
        };
        if let Some(next) = saved.flow.next_score {
            let current = saved.flow.request().ok_or_else(|| serde::de::Error::custom("queued score without active name entry"))?;
            let order = match current.pc_player {
                1 => [current.score, next.score],
                2 => [next.score, current.score],
                _ => return Err(serde::de::Error::custom("solo editor has a queued score")),
            };
            if HighScores::submission_order(order, false)[1] != (next.pc_player, next.score)
                || next.marker != saved.submitted_marker || current.score != saved.submitted_score
            {
                return Err(serde::de::Error::custom("invalid co-op name-entry order"));
            }
        }
        if saved.flow.phase == PostGamePhase::Inactive {
            return Err(serde::de::Error::custom(
                "saved terminal session is inactive",
            ));
        }
        Ok(saved)
    }
}
impl PostGameSession {
    pub(super) fn validate_checkpoint_source(&self, exe: &[u8]) -> Result<(), String> {
        if let PostGamePhase::NameEntry { editor, .. } = &self.flow.phase {
            if editor.checkpoint_value().placeholder != HighScores::original_placeholder(exe)? {
                return Err("saved score editor placeholder differs from source executable".into());
            }
        }
        Ok(())
    }
}



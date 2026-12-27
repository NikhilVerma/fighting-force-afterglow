//! Stage63 incoming-bike camera selection from00408410 before004043d0.
//! Shared camera targeting, smoothing and stage-boundary effects are separate.
use crate::pc_collision_math::{approximate_distance, enemy_angle_and_distance};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CameraItem {
    pub model: i32,
    pub position: [i32; 2],
}
impl Default for CameraItem {
    fn default() -> Self {
        Self {
            model: -1,
            position: [0, 0],
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HoverBikeTracking {
    pub timer: i32,
    pub selected_slot: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackingStep {
    pub heading: i16,
    ///00430f60 writes this only when the retained bike is followed.
    pub angle_distance: Option<i32>,
}
impl HoverBikeTracking {
    pub fn tick_stage63(
        &mut self,
        exe: &[u8],
        focus: [i32; 2],
        items: &[CameraItem; 64],
    ) -> Result<TrackingStep, String> {
        let default_heading = focus[0].wrapping_neg().wrapping_shr(13) as i16;
        self.track_nearby(exe, focus, items, default_heading)
    }

    /// Shared 64-slot scan, retaining the last eligible item for sixty ticks.
    /// The stage supplies its own fallback heading when no item is retained.
    pub fn track_nearby(
        &mut self, exe: &[u8], focus: [i32; 2], items: &[CameraItem; 64],
        default_heading: i16,
    ) -> Result<TrackingStep, String> {
        if self.selected_slot >= items.len() {
            return Err("retained camera item slot outside pool".into());
        }
        let mut heading = default_heading;
        if self.timer > 0 {
            self.timer -= 1;
        }
        for (slot, item) in items.iter().enumerate() {
            if matches!(item.model, 0x1cc | 0x1ce)
                && approximate_distance(
                    item.position[0] >> 16,
                    item.position[1] >> 16,
                    focus[0] >> 16,
                    focus[1] >> 16,
                ) < 0x7fff
            {
                self.timer = 60;
                self.selected_slot = slot;
            }
        }
        let mut angle_distance = None;
        if self.timer > 0 {
            let item = items[self.selected_slot];
            let bearing = enemy_angle_and_distance(
                exe,
                item.position[0] >> 16,
                item.position[1] >> 16,
                focus[0] >> 16,
                focus[1] >> 16,
            )?;
            heading = bearing.angle_u16 as i16;
            angle_distance = Some(bearing.approximate_distance);
        }
        Ok(TrackingStep {
            heading,
            angle_distance,
        })
    }
}

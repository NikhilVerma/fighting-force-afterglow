//! Stage 22's three MPD barrier records, selected by PC `00431ba0` and
//! opened during the PC presentation callback `00449ad0`.

use crate::pc_level_data::StageMap;

/// The PC stores pointers to these rows at `00c6f980`, `00c6f984`, and
/// `00c6f988`. Their geometry remains owned by the shared map collision code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stage22CollisionGates {
    initial: Vec<i16>,
    active: Vec<i16>,
    special_rows: [usize; 3],
}

impl Stage22CollisionGates {
    pub fn from_map(map: &StageMap) -> Result<Self, String> {
        let special = map
            .collision_records
            .iter()
            .enumerate()
            .filter_map(|(index, row)| (row.type_code == 37).then_some(index))
            .collect::<Vec<_>>();
        let special_rows: [usize; 3] = special.try_into().map_err(|_| {
            "Stage 22 source map must bind exactly three type-37 barriers".to_owned()
        })?;
        let initial = map
            .collision_records
            .iter()
            .map(|row| row.initial_collision_gate)
            .collect::<Vec<_>>();
        if special_rows.iter().any(|&index| initial[index] != 2) {
            return Err("Stage 22 barrier's original collision gate is not two".into());
        }
        Ok(Self {
            active: initial.clone(),
            initial,
            special_rows,
        })
    }

    ///Complete value boundary; immutable MPD identity is checked by the loader.
    pub fn checkpoint_parts(&self) -> (&[i16], &[i16], [usize; 3]) {
        (&self.initial, &self.active, self.special_rows)
    }

    pub fn from_checkpoint_parts(initial: Vec<i16>, active: Vec<i16>, special_rows: [usize; 3]) -> Result<Self, String> {
        if initial.len() != active.len()
            || special_rows.iter().any(|&index| index >= initial.len())
            || special_rows[0] == special_rows[1] || special_rows[0] == special_rows[2] || special_rows[1] == special_rows[2]
        { return Err("saved Stage22 gate dimensions or row identity are invalid".into()); }
        if special_rows.iter().any(|&index| initial[index] != 2) {
            return Err("saved Stage22 initial barrier is not two".into());
        }
        Ok(Self { initial, active, special_rows })
    }

    pub fn gates(&self) -> &[i16] {
        &self.active
    }

    pub fn special_rows(&self) -> [usize; 3] {
        self.special_rows
    }

    pub fn reset(&mut self) {
        self.active.clone_from(&self.initial);
    }

    /// `00449ad0` runs through `00425880(1)` during presentation. Once the
    /// source condition holds, it clears all three gates persistently.
    pub fn advance_presentation(&mut self, stage_state: i32, completion_flag: i32) {
        if stage_state != 0 && completion_flag == 0 {
            for &index in &self.special_rows {
                self.active[index] = 0;
            }
        }
    }
}

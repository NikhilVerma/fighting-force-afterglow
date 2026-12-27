//! Original PC high-score table and insertion boundary at `0044d820`.
//!
//! The table is data, not a menu. The caller supplies names from the
//! `0044d200` name-entry interaction and owns persistent storage.

use crate::pc_level_data::pe_offset;

pub const ROW_COUNT: usize = 10;
pub const ROW_BYTES: usize = 12;
pub const TABLE_BYTES: usize = ROW_COUNT * ROW_BYTES;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HighScoreRow {
    pub score: u32,
    /// Three entered characters plus the original NUL terminator.
    pub name: [u8; 4],
    /// `0044d820` writes `(00c5a6c8 != 0)` for a newly inserted row.
    pub marker: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NameEntry {
    /// `0044d200` argument: zero for solo; one/two for two-player mode.
    pub pc_player: u8,
    pub rank: usize,
    pub score: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HighScores {
    rows: [HighScoreRow; ROW_COUNT],
}

impl HighScores {
    /// `0046f458..0046f4cf` is the source's default top-ten table.
    pub fn from_exe(exe: &[u8]) -> Result<Self, String> {
        let at = pe_offset(exe, 0x0046_f458)?;
        let bytes = exe.get(at..at + TABLE_BYTES)
            .ok_or("short original PC high-score table")?;
        Self::from_bytes(bytes)
    }

    /// `0046efcc` is the four-byte `"???\0"` placeholder copied before
    /// `0044d200` edits a qualifying row's name.
    pub fn original_placeholder(exe: &[u8]) -> Result<[u8; 4], String> {
        let at = pe_offset(exe, 0x0046_efcc)?;
        exe.get(at..at + 4)
            .ok_or("short original PC high-score placeholder")?
            .try_into()
            .map_err(|_| "short original PC high-score placeholder".into())
    }

    /// PC registry value `High Scores` is exactly 0x78 bytes; this also
    /// permits a Mac save adapter without changing the ranking rules.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != TABLE_BYTES {
            return Err(format!("PC high-score table requires {TABLE_BYTES} bytes"));
        }
        let rows = std::array::from_fn(|index| {
            let row = &bytes[index * ROW_BYTES..(index + 1) * ROW_BYTES];
            HighScoreRow {
                score: u32::from_le_bytes(row[..4].try_into().unwrap()),
                name: row[4..8].try_into().unwrap(),
                marker: u32::from_le_bytes(row[8..12].try_into().unwrap()),
            }
        });
        Ok(Self { rows })
    }

    pub fn rows(&self) -> &[HighScoreRow; ROW_COUNT] { &self.rows }

    pub fn bytes(&self) -> [u8; TABLE_BYTES] {
        let mut out = [0; TABLE_BYTES];
        for (index, row) in self.rows.iter().enumerate() {
            let at = index * ROW_BYTES;
            out[at..at + 4].copy_from_slice(&row.score.to_le_bytes());
            out[at + 4..at + 8].copy_from_slice(&row.name);
            out[at + 8..at + 12].copy_from_slice(&row.marker.to_le_bytes());
        }
        out
    }

    /// Insert one score before the first strictly smaller existing score.
    /// Return the original name-entry request when it enters the top ten.
    pub fn submit(
        &mut self,
        pc_player: u8,
        score: u32,
        marker: u32,
        default_name: [u8; 4],
    ) -> Option<NameEntry> {
        let rank = self.rows.iter().position(|row| row.score < score)?;
        for index in (rank + 1..ROW_COUNT).rev() {
            self.rows[index] = self.rows[index - 1];
        }
        self.rows[rank] = HighScoreRow {
            score,
            name: default_name,
            marker: u32::from(marker != 0),
        };
        Some(NameEntry { pc_player, rank, score })
    }

    /// PC 0044D820 compares signed scores to choose the first editor. Ties
    /// go to P2. Each insertion itself still compares unsigned table entries.
    pub fn submission_order(scores: [u32; 2], solo: bool) -> [(u8, u32); 2] {
        if solo {
            [(0_u8, scores[0]), (u8::MAX, 0)]
        } else if (scores[1] as i32) < (scores[0] as i32) {
            [(1, scores[0]), (2, scores[1])]
        } else {
            [(2, scores[1]), (1, scores[0])]
        }
    }

    /// `0044d820` invokes name entry immediately after each qualifying
    /// insert. Preserve that order because player two can shift player one.
    pub fn after_game_over(
        &mut self,
        scores: [u32; 2],
        solo: bool,
        marker: u32,
        default_name: [u8; 4],
        mut enter_name: impl FnMut(NameEntry) -> [u8; 4],
    ) -> Vec<NameEntry> {
        let order = Self::submission_order(scores, solo);
        let mut requests = Vec::new();
        for (player, score) in order {
            if player == u8::MAX { continue; }
            if let Some(request) = self.submit(player, score, marker, default_name) {
                self.rows[request.rank].name = enter_name(request);
                requests.push(request);
            }
        }
        requests
    }
}

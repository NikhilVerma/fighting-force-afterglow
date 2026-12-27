//! Player attack eligibility history from PC `00441f70` / `00441f60`.
//!
//! `00437a60` calls the recorder only when the new animation's metadata
//! contains a nonzero category in bits 3..6. Enemy `00435270` later reads
//! the resulting enabled byte by target actor slot. The 16-byte history and
//! predicted next category belong to player state, not enemy AI.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayerAttackHistory {
    pub history: [u8; 16],
    pub predicted_category: u8,
    pub enabled: bool,
}

impl PlayerAttackHistory {
    /// PC `00441f70`: shift the category history, compare the prediction,
    /// then search prior 4-, 3-, 2-, and 1-byte suffixes for a successor.
    pub fn select_category(&mut self, category: u8) {
        if category == 0 {
            return;
        }
        self.history.copy_within(1..16, 0);
        self.history[15] = category;
        self.enabled = self.predicted_category == category;
        for suffix_len in (1..=4).rev() {
            let suffix_start = 16 - suffix_len;
            for earlier_start in (0..suffix_start).rev() {
                if self.history[earlier_start..earlier_start + suffix_len]
                    == self.history[suffix_start..16]
                {
                    self.predicted_category = self.history[earlier_start + suffix_len];
                    return;
                }
            }
        }
    }

    pub fn select_animation_metadata(&mut self, metadata_flags: u16) {
        self.select_category(((metadata_flags & 0x78) >> 3) as u8);
    }
}

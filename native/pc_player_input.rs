//! PC controller-state helpers from FFORCE.EXE 004488b0, 00449580, 004495d0.

/// 004488b0 uses an arithmetic right shift before indexing the controller
/// table. The player loop supplies the device selector from 0046f040.
pub fn controller_word(controller_table: &[u32], device_selector: i32) -> Option<u32> {
    let index = usize::try_from(device_selector >> 1).ok()?;
    controller_table.get(index).copied()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerButtons {
    /// Runtime bytes at 00c71850 + player index * 6.
    pub counters: [u8; 6],
}

impl PlayerButtons {
    /// 00449580 first decrements all nonzero counters, then refreshes four.
    pub fn tick_action_counters(&mut self, input: u32) {
        for counter in &mut self.counters {
            if *counter != 0 {
                *counter -= 1;
            }
        }
        if input & 0x20 != 0 {
            self.counters[2] = 12;
        }
        if input & 0x40 != 0 {
            self.counters[0] = 12;
        }
        if input & 0x80 != 0 {
            self.counters[1] = 12;
        }
        if input & 0x100 != 0 {
            self.counters[3] = 12;
        }
    }

    /// 004495d0 sets two sticky bits. Their later reset is handled elsewhere.
    pub fn latch_action_bits(&mut self, input: u32) {
        if input & 0x200 != 0 {
            self.counters[4] = 1;
        }
        if input & 0x400 != 0 {
            self.counters[5] = 1;
        }
    }
}

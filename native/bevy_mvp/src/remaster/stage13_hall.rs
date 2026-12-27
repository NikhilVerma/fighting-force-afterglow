//! Stage-index-two moving-hall control from PC 00432680 and 0043b770.
//!
//! This is the stage callback's control state. Mesh and sound effects consume
//! its outputs separately; script opcode 6/7 changes are explicit inputs.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HallInputs {
    /// PC global stage frame `00c5b560`.
    pub frame: u64,
    /// Script spawn records still queued in `00c5a6e4`.
    pub queued_spawns: usize,
    /// A live actor's Z exceeds `0x02000000` in 16.16 source coordinates.
    pub live_actor_beyond_z_gate: bool,
}

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct HallSound{pub id:i32,pub volume:i32,pub pitch:i32}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HallStep {
    pub script_locked: bool,
    pub floor_y_fixed: i32,
    pub loop_frequency: i32,
    pub sounds:[Option<HallSound>;2],
    pub endpoint_disabled: bool,
}

#[derive(Clone, Debug, Eq, PartialEq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stage13Hall {
    /// `00c5a6d0`, travel within one 0x1000-unit cycle.
    travel: i32,
    /// `00c5a6d4`, platform velocity.
    velocity: i32,
    /// `00c5a6d8`, increments on each travel wrap.
    phase: i32,
    /// `00c5a6dc`, lock/unlock substate.
    mode: i32,
    /// `00c63e80`, 32-frame hold timer.
    timer: i32,
    /// `00c66230`, cleared by script opcode 7.
    opening_route: bool,
    /// `00c5b56c`, gates script interpretation.
    script_locked: bool,
}

impl Stage13Hall {
    /// PC 00432680 initializes these fields for campaign stage index two.
    pub fn source_initial() -> Self {
        Self {
            travel: 0,
            velocity: 0,
            phase: 0,
            mode: 2,
            timer: 0x20,
            opening_route: true,
            script_locked: true,
        }
    }

    /// PC 0042cce0 opcode 6 sets only the script lock before ordinary event
    /// header and spawn processing. The hall callback owns its release.
    pub fn install_op6_lock(&mut self) { self.lock_script(); }
    ///Common42CCE0 lock write, also used by the final opcode2 header.
    pub fn lock_script(&mut self){self.script_locked=true;}

    /// PC 0042cce0 opcode 7 changes the later hall endpoint branch.
    pub fn install_op7_endpoint(&mut self) {
        self.opening_route = false;
    }

    pub fn script_locked(&self) -> bool {
        self.script_locked
    }

    pub fn phase(&self) -> i32 {
        self.phase
    }

    ///Only this source branch scans the live eight-slot actor registry.
    pub fn needs_actor_gate(&self,frame:u64)->bool{self.phase&1==0&&self.travel==0&&self.mode==2&&(frame as i32)>0x3c}
    ///44C7C0's presentation input, the existing hold field (not a new clock).
    pub fn surface_offset(&self)->i32{self.timer}
    /// One PC 0043b770 stage callback, before 0042cce0's script step.
    pub fn advance(&mut self, input: HallInputs) -> HallStep {
        let mut endpoint_disabled = false;
        let mut sounds=[None;2];
        if self.phase & 1 == 0 {
            if self.travel == 0 {
                match self.mode {
                    0 => {
                        self.velocity = 0;
                        self.script_locked = true;
                        if self.timer==0{sounds=[Some(HallSound{id:0x7d,volume:0xff,pitch:0x1700}),Some(HallSound{id:0xeb,volume:0xff,pitch:0x1800})];}
                        if (self.phase & 2 != 0 || (input.frame as i32) > 0x3c)
                            && {
                                self.timer += 1;
                                self.timer == 0x20
                            }
                        {
                            self.script_locked = false;
                            self.mode = 1;
                        }
                    }
                    1 => {
                        self.script_locked = false;
                        if input.queued_spawns > 0 {
                            self.mode = 2;
                        }
                    }
                    2 if (input.frame as i32) > 0x3c => {
                        if self.timer==0x1e{sounds[0]=Some(HallSound{id:0x7d,volume:0xff,pitch:0x1700});}
                        if self.opening_route {
                            if !input.live_actor_beyond_z_gate && self.timer > 0 {
                                self.timer -= 1;
                            }
                            if self.script_locked {
                                if self.timer > 0 {self.timer-=1;}
                                //43B90B guards this transition too: an
                                //unlocked timer0 waits for the next opcode6.
                                if self.timer==0{self.mode=0;self.travel+=1;}
                            }
                        } else {
                            endpoint_disabled = true;
                        }
                    }
                    _ => {}
                }
            }
            if self.travel > 0 && self.velocity < 0x40 {
                self.velocity += 1;
            }
        } else if self.travel > 0x800 && self.velocity > 1 {
            self.velocity -= 1;
        }
        self.travel += self.velocity;
        if self.travel > 0xfff {
            self.travel -= 0x1000;
            self.phase += 1;
        }
        // 0043b770 writes this height into four stage object pairs. Keep the
        // exact integer expression here, independent of Bevy world units.
        let numerator = self.travel * 0x600;
        let rounded = (numerator + ((numerator >> 31) & 0xfff)) >> 12;
        let floor_y_fixed = (rounded - 0xe10) * 0x8000;
        HallStep {
            script_locked: self.script_locked,
            floor_y_fixed,
            loop_frequency: self.velocity * 4 + 0x1400,
            sounds,
            endpoint_disabled,
        }
    }
}



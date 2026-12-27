//! PC `00411750`: model-0x241 casing from the selected actor joint (Smasher3; others2).
//! The16-row ring overwrites old casings; its motion does not add a timeout.
//! This ring is distinct from the stage item and impact-particle pools.

use crate::pc_rng_stream::{DrawSource, RandomWordSource};

pub const EFFECT_COUNT: usize = 16;
pub const EFFECT_BYTES: usize = 36;

///Semantic411750 inputs. Native gameplay supplies the already sampled
///selected kind-specific joint point; source record offsets remain only in the compatibility adapter.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct ShotCasingInput{pub actor_kind:i16,pub heading:u16,pub event_count:i16}

///411850 has no event-count guard: every authored1000 emits one shell.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct ShotgunCasingInput{pub actor_kind:i16,pub heading:u16}

#[derive(Clone, Debug)]
pub struct PlayerActionEffects {
    pub records: [[u8; EFFECT_BYTES]; EFFECT_COUNT],
    pub next_index: usize,
}

impl Default for PlayerActionEffects {
    fn default() -> Self {
        let mut records = [[0; EFFECT_BYTES]; EFFECT_COUNT];
        for record in &mut records {
            record[0..4].copy_from_slice(&(-1_i32).to_le_bytes());
        }
        Self {
            records,
            next_index: 0,
        }
    }
}

impl PlayerActionEffects {
    ///411850 uses the same overwrite ring as411750, but writes model242
    ///on EVERY event. Caller supplies joint3 for kind2 and joint2 otherwise.
    pub fn spawn_242_typed(&mut self,input:ShotgunCasingInput,joint:[i32;3],
        source:&mut dyn RandomWordSource)->Result<usize,String>{
        self.next_index=(self.next_index+1)&0xf;
        let row=&mut self.records[self.next_index];*row=[0;EFFECT_BYTES];
        row[..4].copy_from_slice(&0x242i32.to_le_bytes());
        for(at,value)in[(4,joint[0]),(8,joint[1].wrapping_sub(0x100000)),(12,joint[2])]{row[at..at+4].copy_from_slice(&value.to_le_bytes());}
        let side=if input.actor_kind==2{-0x240i16}else{0x240};
        let angle=(input.heading as i16).wrapping_sub((source.draw(DrawSource::PlayerShotEffectAngle)?&0x7f)as i16).wrapping_add(side).wrapping_mul(0x20);
        row[16..18].copy_from_slice(&angle.to_le_bytes());
        let vertical=((source.draw(DrawSource::PlayerShotEffectLifetime)?&7)+0x20)as u16;
        row[32..34].copy_from_slice(&vertical.to_le_bytes());
        let speed=((source.draw(DrawSource::PlayerShotEffectSpeed)?&7)+0x40)as u16;
        row[24..26].copy_from_slice(&speed.to_le_bytes());
        Ok(self.next_index)
    }
    /// Raw compatibility for original-executable probes and legacy oracle
    /// adapters. Native gameplay calls spawn_241_typed with named inputs.
    pub fn spawn_241(
        &mut self,
        actor: &[u8; 0xf4],
        joint: [i32; 3],
        source: &mut dyn RandomWordSource,
    ) -> Result<bool, String> {
        self.spawn_241_typed(ShotCasingInput{
            actor_kind:i16::from_le_bytes(actor[0x34..0x36].try_into().unwrap()),
            heading:u16::from_le_bytes(actor[0x38..0x3a].try_into().unwrap()),
            event_count:i16::from_le_bytes(actor[0x54..0x56].try_into().unwrap()),
        },joint,source)
    }
    pub fn spawn_241_typed(&mut self,input:ShotCasingInput,joint:[i32;3],
        source:&mut dyn RandomWordSource)->Result<bool,String>{
        if input.event_count!=0{return Ok(false)}
        self.next_index = (self.next_index + 1) & 0xf;
        let row = &mut self.records[self.next_index];
        *row = [0; EFFECT_BYTES];
        row[0..4].copy_from_slice(&0x241_u32.to_le_bytes());
        for (at, value) in [
            (4, joint[0]),
            (8, joint[1].wrapping_sub(0x100000)),
            (12, joint[2]),
        ] {
            row[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        let facing=input.heading as i16;
        let angle = facing
            .wrapping_sub((source.draw(DrawSource::PlayerShotEffectAngle)? & 0x7f) as i16)
            .wrapping_add(if input.actor_kind==2 {-0x240} else {0x240})
            .wrapping_mul(0x20);
        row[16..18].copy_from_slice(&angle.to_le_bytes());
        let vertical_speed = ((source.draw(DrawSource::PlayerShotEffectLifetime)? & 7) + 0x20) as u16;
        row[32..34].copy_from_slice(&vertical_speed.to_le_bytes());
        let speed = ((source.draw(DrawSource::PlayerShotEffectSpeed)? & 7) + 0x40) as u16;
        row[24..26].copy_from_slice(&speed.to_le_bytes());
        Ok(true)
    }
}

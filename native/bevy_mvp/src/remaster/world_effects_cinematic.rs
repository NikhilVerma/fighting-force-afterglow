//!Child of world_effects: narrow access to its canonical111-row pool.
use super::{CombatWords, WorldEffects};
impl WorldEffects {
    pub(crate) fn cinematic_island_blast(
        &mut self,
        model: i32,
        position: [i32; 3],
    ) -> Result<Option<usize>, String> {
        if !matches!(model, 0x37b | 0x37c | 0x37d | 0x25a | 0x25b) {
            return Err("unsupported Island blast callback".into());
        }
        Ok(crate::island_pool_effects::blast(
            &mut self.pool.records,
            model,
            position,
        ))
    }
    pub(crate) fn cinematic_island_wreck(
        &mut self,
        exe: &[u8],
        model: i32,
        position: [i32; 3],
        combat: &mut crate::enemy_combat::CombatDirector,
    ) -> Result<Option<usize>, String> {
        crate::island_pool_effects::wreck(
            exe,
            &mut self.pool.records,
            model,
            position,
            &mut CombatWords(combat),
        )
    }
}

impl WorldEffects {
    pub(crate) fn cinematic_pool_snapshot(&self)->Result<Vec<crate::cinematic_pools::EffectSnapshot>,String>{
        if self.tables.is_none(){return Err("C9 effect tables have not been prepared".into());}
        let mut out=Vec::new();
        for (slot,row) in self.pool.records.iter().enumerate(){
            let model=i32::from_le_bytes(row[..4].try_into().unwrap());if model<0{continue;}
            let age=i16::from_le_bytes(row[22..24].try_into().unwrap());
            crate::cinematic_callback_closure::validate_effect(model,age)?;
            let draw_callback=fighting_force_pc_core::pc_effect_registry::draw_address(model)?;
            out.push(crate::cinematic_pools::EffectSnapshot{slot,model,
                position:[4,8,12].map(|a|i32::from_le_bytes(row[a..a+4].try_into().unwrap())),
                angles:[16,18,20].map(|a|i16::from_le_bytes(row[a..a+2].try_into().unwrap())),
                age:i16::from_le_bytes(row[22..24].try_into().unwrap()),draw_callback});
        }
        Ok(out)
    }
}

impl WorldEffects {
    ///Integrity tie to the existing GameSnapshot's canonical current pool.
    ///Digest only; raw record bytes are never deserialized from session JSON.
    pub(crate) fn cinematic_state_digest(&self)->Result<String,String>{
        self.cinematic_pool_snapshot()?;
        let mut digest=blake3::Hasher::new();for row in &self.pool.records{digest.update(row);}
        Ok(digest.finalize().to_hex().to_string())
    }
}



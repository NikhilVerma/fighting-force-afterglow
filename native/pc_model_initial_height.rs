//! Model-relative initial height selected by PC 00431ba0, not terrain height.
//!
//! The source reads i16[00c745c0 + model*2] after 0041a590/00406690/004206c0
//! initialize their tables. Keep that layout and signed 16.16 conversion here.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModelInitialHeight(i16);

/// `0041a590` initializes 0x399 model dispatch entries. The adjacent height
/// table occupies the same model-id range; its BSS entries begin at zero.
pub const MODEL_COUNT: usize = 0x399;



#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModelInitialHeights {
    
}

impl ModelInitialHeights {
    #[cfg(feature = "owner-data")]
    pub const fn from_pc_initializers() -> Self {
        Self {}
    }

    

    pub fn height(&self, model_id: i16) -> Option<ModelInitialHeight> {
        let index = usize::try_from(model_id).ok()?;
        #[cfg(feature = "owner-data")]
        let units = &crate::pc_local_catalog::get().ok()?.rules.heights;
        
        units.get(index).copied().map(ModelInitialHeight)
    }
}

pub const PC_INITIAL_HEIGHTS: ModelInitialHeights = ModelInitialHeights::from_pc_initializers();

impl ModelInitialHeight {
    pub const fn from_integer_units(units: i16) -> Self {
        Self(units)
    }

    pub const fn integer_units(self) -> i16 {
        self.0
    }

    pub const fn fixed_16_16(self) -> i32 {
        (self.0 as i32) << 16
    }
}

/// Recovered Stage 21 moving-object entries, verified through the original
/// initialization functions and MPD loader. Unknown IDs remain unresolved.
pub const fn stage21_moving_object_height(model_id: i16) -> Option<ModelInitialHeight> {
    let units = match model_id {
        0xa0 | 0xa6 | 0xa8 => 0,
        // 004207bb: MOV word ptr [00c74b1e],0xfb80.
        0x2af => -1152,
        _ => return None,
    };
    Some(ModelInitialHeight::from_integer_units(units))
}

/// All distinct IDs in the supplied Stage 21 MPD, including dynamic-pool
/// crates/bins. Verified by original 0041a590/00406690/004206c0/00431ba0 execution.
pub const STAGE21_PLACED_MODELS: [i16; 27] = [
    0x95, 0x96, 0x99, 0x9a, 0x9b, 0x9c, 0x9d, 0x9e, 0x9f,
    0xa0, 0xa1, 0xa2, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9,
    0xaa, 0xab, 0xac, 0xad, 0xaf, 0x217, 0x218, 0x219, 0x2af,
];

/// Source-checked initial height for every placed Stage 21 model. Unknown
/// models return None so future content cannot silently inherit a zero guess.
/// Dynamic placements explicitly receive Y=0 in 00431ba0; their initialized
/// height-table entries are also zero, although that path does not read them.
pub fn stage21_object_height(model_id: i16) -> Option<ModelInitialHeight> {
    if !STAGE21_PLACED_MODELS.contains(&model_id) {
        return None;
    }
    PC_INITIAL_HEIGHTS.height(model_id)
}

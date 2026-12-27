//! The first 256 texture descriptors from PC 00429d40(STG11.PBL, STG11.MPD).
//!
//! Original constants at 0045e8e8..0045e920 are 1/256, 0, -0.5, -31,
//! -32, and 256. The function visits an 8x8 grid of 32-pixel atlas cells,
//! writes four UV orientations per cell, and sets page 0x10.

use crate::pc_actor_packets::ActorDescriptor;

pub const TERRAIN_DESCRIPTOR_COUNT: usize = 256;

pub fn terrain_descriptors() -> [ActorDescriptor; TERRAIN_DESCRIPTOR_COUNT] {
    std::array::from_fn(|index| {
        let tile = index / 4;
        let orientation = index % 4;
        let x = ((tile % 8) * 32) as f32;
        let y = ((tile / 8) * 32) as f32;
        let lo_u = (x + 0.5) * (1.0 / 256.0);
        let hi_u = (x + 31.0) * (1.0 / 256.0);
        let lo_v = (y + 0.5) * (1.0 / 256.0);
        let hi_v = (y + 31.0) * (1.0 / 256.0);
        ActorDescriptor {
            uv_bounds: [
                if orientation & 1 == 0 { lo_u } else { hi_u },
                if orientation & 1 == 0 { hi_u } else { lo_u },
                if orientation & 2 == 0 { lo_v } else { hi_v },
                if orientation & 2 == 0 { hi_v } else { lo_v },
            ],
            flags: 0,
            page: 0x10,
        }
    })
}

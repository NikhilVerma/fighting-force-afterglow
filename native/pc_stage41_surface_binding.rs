//! Semantic PDT descriptor binding for subway surface animation, PC 0044c740.
//!
//! 00c6d1cc is group 70's base at 00c6d140 + 70*2, not a mesh slot.
//! The animation changes the first descriptor of OBJECT.PDT records136..139.
use crate::pc_character_texture_pages::Descriptor;

pub const SUBWAY_SURFACE_GROUP: u8 = 70;
pub const SUBWAY_SURFACE_RECORDS: [usize; 4] = [0x88, 0x89, 0x8a, 0x8b];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SubwaySurfaceBinding {
    /// Index in the PDT-only descriptor table, before terrain descriptors.
    pub descriptor_group_base: usize,
    pub descriptor_indices: [usize; 4],
}

impl SubwaySurfaceBinding {
    pub fn new(descriptor_group_base: usize) -> Result<Self, String> {
        let mut descriptor_indices = [0; 4];
        for (out, record) in descriptor_indices.iter_mut().zip(SUBWAY_SURFACE_RECORDS) {
            *out = descriptor_group_base
                .checked_add(record * 2)
                .ok_or("PDT descriptor index overflow")?;
        }
        Ok(Self {
            descriptor_group_base,
            descriptor_indices,
        })
    }

    /// Recover original packing row offsets from the unanimated normal-mode
    /// loader output: top=(page_y+1)/256. Call once at resource load, before
    /// applying any animation. These are page-local pixels, not mesh geometry.
    pub fn packed_offsets(self, descriptors: &[Descriptor]) -> Result<[i16; 4], String> {
        let mut offsets = [0; 4];
        for (out, index) in offsets.iter_mut().zip(self.descriptor_indices) {
            let descriptor = descriptors
                .get(index)
                .ok_or("subway source descriptor missing")?;
            let offset = descriptor.bounds[2] * 256.0 - 1.0;
            if !offset.is_finite() || offset.fract() != 0.0 || !(0.0..=255.0).contains(&offset) {
                return Err(
                    "subway source descriptor is not an unanimated normal-mode placement".into(),
                );
            }
            *out = offset as i16;
        }
        Ok(offsets)
    }

    /// One 0044c740 write set. Validate every destination before mutation.
    /// Preserve U bounds, page/dimensions/flags and the flipped descriptors.
    pub fn apply(self, descriptors: &mut [Descriptor], spans: [[f32; 2]; 4]) -> Result<(), String> {
        if self
            .descriptor_indices
            .iter()
            .any(|&index| index >= descriptors.len())
        {
            return Err("subway animated descriptor missing".into());
        }
        for (index, [near, far]) in self.descriptor_indices.into_iter().zip(spans) {
            descriptors[index].bounds[2] = near;
            descriptors[index].bounds[3] = far;
        }
        Ok(())
    }

    /// The native scene table prefixes source PDT descriptors with terrain.
    /// Returns which animated strip a textured face descriptor consumes.
    pub fn strip_for_native_descriptor(self, index: usize, terrain_prefix: usize) -> Option<usize> {
        let source = index.checked_sub(terrain_prefix)?;
        self.descriptor_indices
            .iter()
            .position(|&candidate| candidate == source)
    }
}

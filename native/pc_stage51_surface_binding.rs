//! Semantic descriptor ownership for Stage51 doors, PC0044cb00.
use crate::pc_character_texture_pages::Descriptor;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DoorSurfaceBinding {
    pub descriptor_group_base: usize,
    first: usize,
    second: usize,
}
impl DoorSurfaceBinding {
    /// STAGE51.PDT group20, records144..149 copied to records152..157.
    pub fn new(descriptor_group_base: usize) -> Result<Self, String> {
        let first = descriptor_group_base
            .checked_add(288)
            .ok_or("door descriptor base overflow")?;
        let second = descriptor_group_base
            .checked_add(304)
            .ok_or("door descriptor base overflow")?;
        second
            .checked_add(12)
            .ok_or("door descriptor end overflow")?;
        Ok(Self {
            descriptor_group_base,
            first,
            second,
        })
    }
    pub fn descriptor_window(self) -> std::ops::Range<usize> {
        self.first..self.second + 12
    }
    /// 0044cb00 copies six normal/flipped pairs. Both windows read the
    /// same uploaded strips even as their live sampling bounds move.
    pub fn image_aliases(self) -> impl Iterator<Item = (usize, usize)> {
        (self.first..self.first + 12).zip(self.second..self.second + 12)
    }
    /// Call before animation. Normal-mode loader top=(packed_y+1)/256.
    pub fn packed_offsets(self, descriptors: &[Descriptor]) -> Result<[i16; 6], String> {
        let mut out = [0; 6];
        for (row, value) in out.iter_mut().enumerate() {
            let d = descriptors
                .get(self.first + row * 2)
                .ok_or("door source descriptor missing")?;
            let y = d.bounds[2] * 256.0 - 1.0;
            if !y.is_finite() || y.fract() != 0.0 || !(0.0..=255.0).contains(&y) {
                return Err("door descriptor is not an unanimated normal-mode placement".into());
            }
            *value = y as i16;
        }
        Ok(out)
    }
    pub fn apply(
        self,
        descriptors: &mut [Descriptor],
        offsets: [i16; 6],
        counters: [i32; 2],
        half_resolution: bool,
    ) -> Result<(), String> {
        if self.second + 12 > descriptors.len() {
            return Err("door destination descriptors missing".into());
        }
        descriptors.copy_within(self.first..self.first + 12, self.second);
        let spans = crate::pc_stage51_door_textures::door_spans(offsets, counters, half_resolution);
        for (destination, rows) in [self.first, self.second].into_iter().zip(spans) {
            for (row, [near, far]) in rows.into_iter().enumerate() {
                descriptors[destination + row * 2].bounds[2] = near;
                descriptors[destination + row * 2].bounds[3] = far;
            }
        }
        Ok(())
    }
}

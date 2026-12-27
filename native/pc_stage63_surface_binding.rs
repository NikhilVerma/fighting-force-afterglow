//! Aircraft-deck descriptor strips written by0044c840 from0043b770.
use crate::pc_character_texture_pages::Descriptor;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AircraftSurfaceBinding {
    pub base: usize,
}
impl AircraftSurfaceBinding {
    pub fn new(base: usize) -> Result<Self, String> {
        base.checked_add(204)
            .ok_or("aircraft descriptor range overflow")?;
        Ok(Self { base })
    }
    pub fn indices(self) -> [usize; 8] {
        [
            self.base + 184,
            self.base + 185,
            self.base + 186,
            self.base + 187,
            self.base + 200,
            self.base + 201,
            self.base + 202,
            self.base + 203,
        ]
    }
    /// 0044c840 redirects both orientations of the second window to the
    /// first window's page and U range. Destination metadata stays local.
    pub fn image_aliases(self) -> impl Iterator<Item = (usize, usize)> {
        (self.base + 184..self.base + 188).zip(self.base + 200..self.base + 204)
    }
    pub fn packed_offsets(self, descriptors: &[Descriptor]) -> Result<[i16; 2], String> {
        let mut offsets = [0; 2];
        for (row, out) in offsets.iter_mut().enumerate() {
            let d = descriptors
                .get(self.base + 184 + row * 2)
                .ok_or("aircraft strip descriptor absent")?;
            let y = d.bounds[2] * 256.0 - 1.0;
            if !y.is_finite() || y.fract() != 0.0 || !(0.0..=255.0).contains(&y) {
                return Err("aircraft strip is not an unanimated packed descriptor".into());
            }
            *out = y as i16;
        }
        Ok(offsets)
    }
    pub fn apply(
        self,
        descriptors: &mut [Descriptor],
        offsets: [i16; 2],
        counter: i32,
        alternate: bool,
    ) -> Result<(), String> {
        if self.indices().iter().any(|&i| i >= descriptors.len()) {
            return Err("aircraft descriptor range absent".into());
        }
        let counter = if alternate { counter >> 1 } else { counter };
        let span = if alternate {
            15.0 / 256.0
        } else {
            31.0 / 256.0
        };
        for (row, offset) in offsets.into_iter().enumerate() {
            let near = (f64::from(offset) + f64::from(counter)) as f32 * (1.0 / 256.0);
            for flip in 0..2 {
                let first = self.base + 184 + row * 2 + flip;
                let second = self.base + 200 + row * 2 + flip;
                descriptors[first].bounds[2] = near;
                descriptors[first].bounds[3] = near + span;
                let source = descriptors[first];
                descriptors[second].bounds = [
                    source.bounds[0],
                    source.bounds[1],
                    near + span,
                    near + span + span,
                ];
                descriptors[second].page = source.page;
            }
        }
        Ok(())
    }
}

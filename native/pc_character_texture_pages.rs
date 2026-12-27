//! Bounded PC RGB555 PDT page placement and descriptor construction.
//!
//! Translates the normal-resolution path of FFORCE.EXE 004292b0. The PC
//! texture groups share one allocator, so keep this struct across groups.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Descriptor {
    /// U min/max then V min/max, as four f32 values written by 004292b0.
    pub bounds: [f32; 4],
    pub size: [u16; 2],
    pub flags: u16,
    pub page: u16,
}

pub struct TexturePages {
    // Page storage belongs to the atlas. Keep both grids off the stack
    // while a prepared fighter bank moves through stage loading.
    occupied: Box<[u8]>,
    // 004292b0 writes fourteen 256x256 little-endian source-word pages at
    // 00611da8 before 00428f60 sends them to Direct3D.
    pixels: Vec<u16>,
    pub descriptors: Vec<Descriptor>,
    // 004292b0 keeps the last page placement across PDT group boundaries.
    placement: Option<((u16, u16, u16), u16, u16)>,
}

impl Default for TexturePages {
    fn default() -> Self {
        Self {
            occupied: vec![0; 14 * 32 * 32].into_boxed_slice(),
            pixels: vec![0; 14 * 256 * 256],
            descriptors: Vec::new(),
            placement: None,
        }
    }
}

fn word(bytes: &[u8], at: usize) -> Result<u16, String> {
    let bytes: [u8; 2] = bytes
        .get(at..at + 2)
        .ok_or("short PDT")?
        .try_into()
        .map_err(|_| "short PDT")?;
    Ok(u16::from_le_bytes(bytes))
}

impl TexturePages {
    /// Source words exactly as packed by 004292b0; these are not GPU pixels.
    pub fn source_page(&self, page: usize) -> Option<&[u16]> {
        (page < 14).then(|| &self.pixels[page * 256 * 256..(page + 1) * 256 * 256])
    }

    fn place(&mut self, width: u16, height: u16) -> Result<(u16, u16, u16), String> {
        let across = usize::from(width).div_ceil(8);
        let down = usize::from(height).div_ceil(8);
        if across == 0 || down == 0 || across > 32 || down > 32 {
            return Err("PDT size exceeds PC texture page".into());
        }
        for page in 0..14 {
            for y in 0..=32 - down {
                for x in 0..=32 - across {
                    // PC 004292b0 checks `local_44` (width in tiles) on
                    // both fit-probe axes. Its mark loop below uses the
                    // actual height. A mathematically rectangular fit
                    // changes joined first-stage packing at FXSPRITE.PDT
                    // record 88 (32x16), so retain this executable quirk.
                    let fits = (y..y + across).all(|row| {
                        (x..x + across)
                            .all(|col| self.occupied.get(page * 1024 + row * 32 + col) == Some(&0))
                    });
                    if fits {
                        for row in y..y + down {
                            for col in x..x + across {
                                self.occupied[page * 1024 + row * 32 + col] = 1;
                            }
                        }
                        return Ok(((x * 8) as u16, (y * 8) as u16, page as u16));
                    }
                }
            }
        }
        Err("PC texture pages exhausted".into())
    }

    /// Append one PDT group's descriptors. This covers the PC's mode=0 page
    /// path; 004292b0 has a separate reduced-resolution mode not used here.
    /// Small 8x8 records have only a 32-byte header and reuse the last image
    /// placement, as the PC branch at 0042944c/00429716 does.
    pub fn append_normal_group(&mut self, pdt: &[u8], color_key: bool) -> Result<usize, String> {
        self.append_normal_group_with_prefix(pdt, &[], color_key)
    }

    /// The PC's transparency scan for a header-only first record reaches
    /// before its PDT pointer. The loader must supply those preceding bytes
    /// from the same original allocation when that case occurs.
    pub fn append_normal_group_with_prefix(
        &mut self,
        pdt: &[u8],
        prefix: &[u8],
        color_key: bool,
    ) -> Result<usize, String> {
        self.append_group(pdt, prefix, color_key, None)
    }

    /// Stage and group identity select PC 004292b0's atlas exceptions here,
    /// before gameplay or scene renderers see the descriptors.
    pub fn append_normal_group_for_stage(
        &mut self,
        pdt: &[u8],
        prefix: &[u8],
        color_key: bool,
        group: u8,
        stage_index: i32,
    ) -> Result<usize, String> {
        self.append_group(pdt, prefix, color_key, Some((group, stage_index)))
    }

    fn append_group(
        &mut self,
        pdt: &[u8],
        prefix: &[u8],
        color_key: bool,
        context: Option<(u8, i32)>,
    ) -> Result<usize, String> {
        let base = self.descriptors.len();
        let mut at = 0usize;
        let mut placement = self.placement;
        while at < pdt.len() {
            if self.descriptors.len() + 2 > 0x3000 || pdt.len() - at < 32 {
                return Err("PDT record or descriptor limit exceeded".into());
            }
            let width = word(pdt, at)?;
            let height = word(pdt, at + 2)?;
            let source_flags = u16::from(pdt[at + 4] & 3);
            let pixels = usize::from(width)
                .checked_mul(usize::from(height))
                .and_then(|count| count.checked_mul(2))
                .ok_or("PDT pixel count overflow")?;
            let has_pixels = width > 8 || height > 8;
            let next = at
                .checked_add(32)
                .and_then(|n| n.checked_add(if has_pixels { pixels } else { 0 }))
                .ok_or("PDT size overflow")?;
            if next > pdt.len() {
                return Err("truncated PDT image".into());
            }
            if has_pixels {
                placement = Some((self.place(width, height)?, width, height));
            }
            let ((page_x, page_y, page), page_width, page_height) =
                placement.ok_or("small PDT record before a placed image")?;
            if has_pixels {
                let source = &pdt[at + 32..next];
                for row in 0..usize::from(height) {
                    let start = usize::from(page) * 256 * 256
                        + (usize::from(page_y) + row) * 256
                        + usize::from(page_x);
                    for column in 0..usize::from(width) {
                        let at = (row * usize::from(width) + column) * 2;
                        self.pixels[start + column] =
                            u16::from_le_bytes([source[at], source[at + 1]]);
                    }
                }
            }
            // 004297b7 scans from the current header end minus width*height
            // pixels. For a header-only 8x8 record this reaches into preceding
            // bytes, which supplies its transparency marker.
            let scan_end = at + 32;
            let scan_start = if has_pixels {
                scan_end as isize
            } else {
                scan_end as isize - pixels as isize
            };
            if scan_start < 0 && (-scan_start) as usize > prefix.len() {
                return Err("PDT transparency scan requires preceding bytes".into());
            }
            let transparent = (0..pixels).step_by(2).any(|offset| {
                let source = scan_start + offset as isize;
                let bytes = if source < 0 {
                    prefix.get(
                        (prefix.len() as isize + source) as usize
                            ..(prefix.len() as isize + source + 2) as usize,
                    )
                } else {
                    pdt.get(source as usize..source as usize + 2)
                };
                bytes
                    .map(|pair| u16::from_le_bytes([pair[0], pair[1]]) == 0)
                    .unwrap_or(false)
            });
            let mut flags = source_flags;
            if transparent {
                flags = if flags == 0 { 8 } else { flags | 0x10 };
            }
            if transparent && color_key {
                flags |= 1;
            }
            let scale = 1.0f64 / 256.0;
            let left = ((f64::from(page_x) + 1.0) * scale) as f32;
            let right = ((f64::from(page_x) + f64::from(page_width) - 1.0) * scale) as f32;
            let top = ((f64::from(page_y) + 1.0) * scale) as f32;
            let bottom = ((f64::from(page_y) + f64::from(page_height) - 1.0) * scale) as f32;
            let size = [page_width, page_height];
            let source_index = (self.descriptors.len() - base) / 2;
            let first_bottom =
                if context == Some((0x46, 0)) && (source_index == 6 || source_index == 7) {
                    top + 31.0 / 256.0
                } else if context == Some((8, 1)) && source_index == 0x3e {
                    // 004292b0's group-8 branch stores the original STAGE12
                    // record-62 atlas row and shortens only descriptor one.
                    top + 31.0 / 256.0
                } else if matches!(context, Some((9, _)))
                    && (0x28..=0x2b).contains(&source_index) {
                    // 004298c3: STAGE13's four scrolling strips show 31 of
                    // their 64 rows. 0044c7c0 later moves that window. The
                    // flipped descriptor stays full.
                    top + 31.0 / 256.0
                } else if matches!(context, Some((0x46, 12 | 13)))
                    && (0x88..=0x8b).contains(&source_index) {
                    // 004292b0 shortens only the normal first descriptor of
                    // the four subway animation strips; its flip stays full.
                    top + 31.0 / 256.0
                } else if matches!(context, Some((20, _)))
                    && (0x90..0x96).contains(&source_index) {
                    // 004298e5: Stage51's six door strips reserve 31
                    // texels in descriptor one; the flipped span stays full.
                    top + 31.0 / 256.0
                } else if matches!(context, Some((23, _)))
                    && matches!(source_index, 0x5c | 0x5d) {
                    // 0042990d selects both Stage63 animated surface strips.
                    top + 31.0 / 256.0
                } else {
                    bottom
                };
            self.descriptors.push(Descriptor {
                bounds: [left, right, top, first_bottom],
                size,
                flags,
                page,
            });
            self.descriptors.push(Descriptor {
                bounds: [right, left, top, bottom],
                size,
                flags,
                page,
            });
            at = next;
        }
        self.placement = placement;
        Ok(base)
    }
}



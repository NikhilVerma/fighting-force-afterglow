//! PC software model matrix used by 00443990 before 00426de0.
//!
//! Reads the original signed sine/cosine lookup tables from FFORCE.EXE.
//! World and camera positions remain signed 16.16 at this boundary.

#[derive(Clone, Copy, Debug)]
pub struct SceneMatrix(pub [[f32; 4]; 3]);

fn table_word(exe: &[u8], va: usize, index: usize) -> Result<f32, &'static str> {
    // PE .rdata starts at RVA 0x6000, raw file offset 0x5e00 in this supplied
    // executable. Resolve via section headers rather than hard-coding it.
    let pe = u32(exe, 0x3c)? as usize;
    let count = u16(exe, pe + 6)? as usize;
    let optional = u16(exe, pe + 20)? as usize;
    let image_base = u32(exe, pe + 24 + 28)? as usize;
    let address = va + index * 2;
    let rva = address
        .checked_sub(image_base)
        .ok_or("table before image")?;
    for section in 0..count {
        let at = pe + 24 + optional + section * 40;
        let virtual_size = u32(exe, at + 8)? as usize;
        let section_rva = u32(exe, at + 12)? as usize;
        let raw_size = u32(exe, at + 16)? as usize;
        let raw_at = u32(exe, at + 20)? as usize;
        if rva >= section_rva && rva + 2 <= section_rva + virtual_size.max(raw_size) {
            let offset = raw_at + rva - section_rva;
            let bytes: [u8; 2] = exe
                .get(offset..offset + 2)
                .ok_or("truncated trigonometry table")?
                .try_into()
                .unwrap();
            return Ok(i16::from_le_bytes(bytes) as f32 * (1.0 / 32768.0));
        }
    }
    Err("trigonometry table not in image")
}

fn u16(bytes: &[u8], at: usize) -> Result<u16, &'static str> {
    Ok(u16::from_le_bytes(
        bytes
            .get(at..at + 2)
            .ok_or("short PE header")?
            .try_into()
            .unwrap(),
    ))
}

fn u32(bytes: &[u8], at: usize) -> Result<u32, &'static str> {
    Ok(u32::from_le_bytes(
        bytes
            .get(at..at + 4)
            .ok_or("short PE header")?
            .try_into()
            .unwrap(),
    ))
}

impl SceneMatrix {
    pub fn transform_fixed(&self, local: [i32; 3]) -> [i32; 3] {
        // The controlled and live Unicorn routes enter 00401220 with x87 24-bit
        // precision. Each operation rounds to f32 before __ftol truncates.
        let point = local.map(|value| value as f32 * (1.0 / 65536.0));
        std::array::from_fn(|axis| {
            let row = self.0[axis];
            let x = row[0] * point[0];
            let z = row[2] * point[2];
            let y = row[1] * point[1];
            (((x + z) + y + row[3]) * 65536.0) as i32
        })
    }

    pub fn identity() -> Self {
        Self([
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ])
    }

    fn sine_cosine(exe: &[u8], angle: i32) -> Result<(f32, f32), &'static str> {
        // 004013f0/004014f0 multiply by 1/32 then call 004535d0,
        // whose x87 conversion truncates toward zero for negative angles.
        let index = ((angle / 32) & 0x7ff) as usize;
        Ok((
            table_word(exe, 0x00467f50, index)?,
            table_word(exe, 0x00468350, index)?,
        ))
    }

    /// 004014f0, called by camera pitch setup and the scene's 0x8000 X turn.
    pub fn rotate_x(&mut self, exe: &[u8], angle: i32) -> Result<(), &'static str> {
        let (sine, cosine) = Self::sine_cosine(exe, angle)?;
        for row in &mut self.0 {
            let y = row[1];
            let z = row[2];
            row[2] = y * -sine + z * cosine;
            row[1] = y * cosine + z * sine;
        }
        Ok(())
    }

    /// 004013f0, called by camera heading and jeep object heading.
    pub fn rotate_y(&mut self, exe: &[u8], angle: i32) -> Result<(), &'static str> {
        let (sine, cosine) = Self::sine_cosine(exe, angle)?;
        for row in &mut self.0 {
            let x = row[0];
            let z = row[2];
            row[0] = x * cosine - z * sine;
            row[2] = x * sine + z * cosine;
        }
        Ok(())
    }

    /// 004012f0, called by00401ce0. Same shared table and post-multiply path.
    pub fn rotate_z(&mut self,exe:&[u8],angle:i32)->Result<(),&'static str>{
        let(sine,cosine)=Self::sine_cosine(exe,angle)?;
        for row in &mut self.0{let x=row[0];let y=row[1];row[0]=y*sine+x*cosine;row[1]=y*cosine-x*sine;}
        Ok(())
    }

    /// 004015f0; PC converts fixed XYZ once, then post-multiplies the active
    /// basis and adds the previous translation.
    pub fn translate(&mut self, xyz_fixed: [i32; 3]) {
        // 004015f0 uses x87 FILD before FMUL. Keep the fixed fractional
        // bits through the multiply/accumulate, then round once at FSTP f32.
        let xyz = xyz_fixed.map(|v| v as f64 * (1.0 / 65536.0));
        for row in &mut self.0 {
            row[3] = ((row[0] as f64 * xyz[0] + row[1] as f64 * xyz[1])
                + row[2] as f64 * xyz[2]
                + row[3] as f64) as f32;
        }
    }

    /// 00402330 -> 004018e0, then 00443990 matrix push, translation, X turn.
    pub fn stage_object(
        exe: &[u8],
        camera_angles: [i16; 2],
        camera_fixed: [i32; 3],
        object_fixed: [i32; 3],
        object_y: Option<i16>,
    ) -> Result<Self, &'static str> {
        let mut matrix = Self::identity();
        matrix.rotate_x(exe, camera_angles[1] as i32)?;
        matrix.rotate_y(exe, camera_angles[0] as i32)?;
        matrix.translate(std::array::from_fn(|i| {
            object_fixed[i].wrapping_sub(camera_fixed[i])
        }));
        matrix.rotate_x(exe, 0x8000)?;
        if let Some(angle) = object_y {
            matrix.rotate_y(exe, angle as i32)?;
        }
        Ok(matrix)
    }
}

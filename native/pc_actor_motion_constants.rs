//! Immutable executable constants at the PC asset boundary.
///435790 clamps its signed-byte velocity against this original dword.
pub fn airborne_terminal_speed(executable:&[u8])->Result<i8,String>{
    let at=crate::pc_level_data::pe_offset(executable,0x46e2c0)?;
    let bytes=executable.get(at..at+4).ok_or("short source airborne terminal velocity")?;
    i8::try_from(i32::from_le_bytes(bytes.try_into().unwrap()))
        .map_err(|_|"source airborne terminal velocity is outside signed byte".into())
}

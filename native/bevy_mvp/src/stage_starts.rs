//! Static reads from the authenticated PC image. No PC code is executed.
pub(super) type Starts = [(i16, i16, i16); 25];

fn take<const N: usize>(bytes: &mut &[u8]) -> Result<[u8; N], String> {
    let (head, tail) = bytes.split_first_chunk().ok_or("short stage initializer")?;
    *bytes = tail;
    Ok(*head)
}

/// 0041a590 writes three parallel arrays, sometimes setting several stages
/// out of order. 00440a40 indexes each at twice the current campaign slot.
pub(super) fn read(exe: &[u8]) -> Result<Starts, String> {
    const TEXT: usize = 0x400c00; // .text VA minus raw file offset
    let mut regs = [None; 8];
    // Last immediate register definitions before the stage stores.
    for (va, opcode) in [
        (0x41adaf, 0xbb),
        (0x41adbe, 0xbd),
        (0x41afcf, 0xbe),
        (0x41b7c8, 0xb8),
    ] {
        let mut load = exe.get(va - TEXT..).ok_or("missing stage register")?;
        if take::<1>(&mut load)? != [opcode] {
            return Err(format!("unexpected register load at {va:#x}"));
        }
        regs[usize::from(opcode - 0xb8)] = Some(i32::from_le_bytes(take(&mut load)?) as i16);
    }
    if exe.get(0x41afd4 - TEXT..0x41afd6 - TEXT) != Some(&[0x33, 0xd2]) {
        return Err("missing stage register clear".into());
    }
    regs[2] = Some(0); // XOR EDX,EDX

    let mut code = exe
        .get(0x41b8d1 - TEXT..0x41c0d5 - TEXT)
        .ok_or("missing stage stores")?;
    let mut rows = [[None; 3]; 25];
    while !code.is_empty() {
        match take::<1>(&mut code)?[0] {
            0x66 => {
                let source = match take::<1>(&mut code)?[0] {
                    0xa3 => Some(0), // AX
                    0x89 => {
                        let [mode] = take(&mut code)?;
                        if mode & 0xc7 != 5 {
                            return Err("indirect stage store".into());
                        }
                        Some(usize::from(mode >> 3))
                    }
                    0xc7 if take::<1>(&mut code)? == [5] => None,
                    _ => return Err("unknown stage store".into()),
                };
                let address = u32::from_le_bytes(take(&mut code)?);
                let value = match source {
                    Some(reg) => regs[reg].ok_or("unset stage register")?,
                    None => i16::from_le_bytes(take(&mut code)?),
                };
                let (field, base) = match address {
                    0xc6e920..=0xc6e950 => (0, 0xc6e920),
                    0xc6e980..=0xc6e9b0 => (1, 0xc6e980),
                    0xc6ea00..=0xc6ea30 => (2, 0xc6ea00),
                    _ => return Err("stage store outside start tables".into()),
                };
                let row = &mut rows[((address - base) / 2) as usize];
                if address % 2 != 0 || row[field].replace(value).is_some() {
                    return Err("unaligned or duplicate stage store".into());
                }
            }
            op @ 0xb8..=0xbf => {
                regs[usize::from(op - 0xb8)] = Some(i32::from_le_bytes(take(&mut code)?) as i16);
            }
            op @ 0x5d..=0x5f => regs[usize::from(op - 0x58)] = None,
            // Unrelated 32-bit directory stores.
            0xc7 if take::<1>(&mut code)? == [5] => {
                take::<8>(&mut code)?;
            }
            0x89 if take::<1>(&mut code)?[0] & 0xc7 == 5 => {
                take::<4>(&mut code)?;
            }
            0xa3 => {
                take::<4>(&mut code)?;
            }
            _ => return Err("unknown stage initializer instruction".into()),
        }
    }
    let mut starts = [(0, 0, 0); 25];
    for (start, [x, z, heading]) in starts.iter_mut().zip(rows) {
        *start = (
            x.ok_or("missing X")?,
            z.ok_or("missing Z")?,
            heading.ok_or("missing heading")?,
        );
    }
    Ok(starts)
}

/// 0042fe92 selects a .data pointer by campaign index. Keep the remaster's
/// title case and possessive punctuation, omitting the shared level suffix.
pub(super) fn selector_name(exe: &[u8], index: usize) -> Option<String> {
    if index >= 25 {
        return None;
    }
    let ptr = u32::from_le_bytes(*exe.get(0x69fb8 + index * 4..)?.first_chunk()?);
    let offset = ptr.checked_sub(0x460000)? as usize;
    let bytes = exe.get(0x5dc00..0x70000)?.get(offset..)?;
    let end = bytes.iter().take(64).position(|&b| b == 0)?;
    let label = std::str::from_utf8(&bytes[..end])
        .ok()?
        .strip_suffix(" LEVEL")?;
    if label.is_empty() || !label.is_ascii() {
        return None;
    }
    let mut title = String::new();
    for (word_index, word) in label.split_whitespace().enumerate() {
        if word_index > 0 {
            title.push(' ');
        }
        title.push(word.chars().next()?);
        title.push_str(&word[1..].to_ascii_lowercase());
        if index == 4 && word_index == 0 && title.ends_with('s') {
            title.insert(title.len() - 1, '’');
        }
    }
    Some(title)
}

//!Normal startup effect update/draw identity. Distinct from C71900 items.
pub const EFFECT_CALLBACK_SLOTS: usize = 0x399;
fn entries() -> Result<&'static [(u16, u32, u32)], String> {
    #[cfg(feature = "owner-data")]
    let rows = crate::pc_local_catalog::get()?.rules.effects.as_slice();
    
    Ok(rows)
}
/// Initialized registry identities; callers must still check draw capability.
pub fn registered_models() -> impl Iterator<Item = i32> {
    entries().into_iter().flatten().map(|row| i32::from(row.0))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FragmentKind {
    Glass,
    Vehicle,
    Wreck,
    Wall,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectUpdate {
    Timed { last_visible_age: i16 },
    Fragment(FragmentKind),
    Other(u32),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectDraw {
    Mesh,
    FragmentMesh,
    ExplosionSprite,
    GiantExplosionSprite,
    Other(u32),
}
fn entry(model: i32) -> Result<Option<&'static (u16, u32, u32)>, String> {
    let index = u16::try_from(model).map_err(|_| "effect model is negative or overflows table")?;
    if usize::from(index) >= EFFECT_CALLBACK_SLOTS {
        return Err("effect model outside actual921-slot registry".into());
    }
    let entries = entries()?;
    Ok(entries
        .binary_search_by_key(&index, |r| r.0)
        .ok()
        .map(|i| &entries[i]))
}
pub fn update_address(model: i32) -> Result<Option<u32>, String> {
    Ok(entry(model)?.and_then(|r| (r.1 != 0).then_some(r.1)))
}
pub fn draw_address(model: i32) -> Result<u32, String> {
    Ok(entry(model)?
        .and_then(|r| (r.2 != 0).then_some(r.2))
        .unwrap_or(0x449070))
}
pub fn update(model: i32) -> Result<Option<EffectUpdate>, String> {
    Ok(update_address(model)?.map(|a| match a {
        0x40a050 => EffectUpdate::Timed {
            last_visible_age: 35,
        },
        0x40a070 => EffectUpdate::Timed {
            last_visible_age: 17,
        },
        0x40a090 => EffectUpdate::Timed {
            last_visible_age: 31,
        },
        0x40a0b0 => EffectUpdate::Timed {
            last_visible_age: 15,
        },
        0x40b6e0 => EffectUpdate::Fragment(FragmentKind::Glass),
        0x40d840 => EffectUpdate::Fragment(FragmentKind::Wreck),
        0x40d960 => EffectUpdate::Fragment(FragmentKind::Vehicle),
        0x40da80 => EffectUpdate::Fragment(FragmentKind::Wall),
        _ => EffectUpdate::Other(a),
    }))
}
pub fn draw(model: i32) -> Result<EffectDraw, String> {
    Ok(match draw_address(model)? {
        0x449070 => EffectDraw::Mesh,
        0x445b00 => EffectDraw::FragmentMesh,
        0x4459e0 => EffectDraw::ExplosionSprite,
        0x44b910 => EffectDraw::GiantExplosionSprite,
        a => EffectDraw::Other(a),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExplosionStyle {
    pub ordinal: i32,
    pub size: u16,
    pub light: u32,
}
/// 00443840 clears the fourth word for an in-bounds point. 004459E0
/// overwrites it for three sizes and passes it through for wall fragments.
/// 00445060 then emits four identical corners for the zero-sized packet.
pub fn explosion_style(model: i32, age: i16) -> Result<ExplosionStyle, String> {
    let age = i32::from(age);
    match draw(model)? {
        EffectDraw::GiantExplosionSprite => Ok(ExplosionStyle {
            ordinal: 0x4a + (age >> 2),
            size: 0x1000,
            light: 200,
        }),
        EffectDraw::ExplosionSprite => Ok(ExplosionStyle {
            ordinal: 0x4a + (age >> 1),
            size: match model {
                0x37c => 0x800,
                0x37d => 0x400,
                0x37e => 0x100,
                0x37f => 0,
                _ => return Err("source explosion callback has no verified size".into()),
            },
            light: ((-age * 8) & 0x7f) as u32,
        }),
        _ => Err("model is not a source explosion billboard".into()),
    }
}

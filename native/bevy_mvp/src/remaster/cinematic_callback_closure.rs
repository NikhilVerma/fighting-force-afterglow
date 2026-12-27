//!Source callback closure for all authored C1/C3/C5/C6/C7/C8/C9/C11 scenes.
//!Roots are timeline allocations; children come from callback bodies, not MOD names.
use fighting_force_pc_core::{
    pc_effect_registry as effects, pc_effect_sprite::EffectSpriteStyle,
    pc_item_update_registry as items,
};
use std::{collections::BTreeSet, sync::OnceLock};
const EFFECT_ROOTS: &[i32] = &[
    0x37b, 0x37c, 0x37d, 0x25a, 0x25b, 0x382, 0x383, 0x384, 0x385,
];
const ITEM_ROOTS: &[i32] = &[0x23f, 0x240, 0x1c0];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Draw {
    Mesh,
    Sprite,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Update {
    Timed(i16),
    Fragment,
    FallingSmoke,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Effect {
    pub model: i32,
    pub update: Update,
    pub callback: u32,
    pub draw: Draw,
}
#[derive(Clone, Debug)]
pub(crate) struct Closure {
    pub effects: Vec<Effect>,
    pub items: Vec<i32>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Node {
    Effect(i32),
    Item(i32),
}
fn effect(model: i32) -> Result<Effect, String> {
    let update = match effects::update_address(model)? {
        Some(0x40a050) => Update::Timed(35),
        Some(0x40a070) => Update::Timed(17),
        Some(0x40a090) => Update::Timed(31),
        Some(0x40a0b0) => Update::Timed(15),
        Some(0x40d840 | 0x40d960) => Update::Fragment,
        Some(0x40a200) => Update::FallingSmoke,
        other => {
            return Err(format!(
                "authored effect{model:x} has unadmitted update{other:?}"
            ));
        }
    };
    let callback = effects::draw_address(model)?;
    let draw = match (model, callback) {
        (0x25a, 0x44b840) | (0x25b, 0x445bb0) | (0x382..=0x385, 0x449070) => Draw::Mesh,
        (0x37b, 0x44b910) | (0x37c | 0x37d | 0x37e, 0x4459e0) | (0x25d, 0x445c80) => Draw::Sprite,
        _ => {
            return Err(format!(
                "authored effect{model:x} has unadmitted draw{callback:x}"
            ));
        }
    };
    Ok(Effect {
        model,
        update,
        callback,
        draw,
    })
}
fn recover() -> Result<Closure, String> {
    let mut queue = EFFECT_ROOTS
        .iter()
        .copied()
        .map(Node::Effect)
        .chain(ITEM_ROOTS.iter().copied().map(Node::Item))
        .collect::<Vec<_>>();
    let mut seen = BTreeSet::new();
    while let Some(node) = queue.pop() {
        if !seen.insert(node) {
            continue;
        }
        match node {
            Node::Effect(model) => match effect(model)?.update {
                //Both registered40D840 and entry40D960: even airborne trail→25D;
                //ground crossing→37E. Each child has its own registry-selected update.
                Update::Fragment => queue.extend([Node::Effect(0x25d), Node::Effect(0x37e)]),
                Update::Timed(_) | Update::FallingSmoke => {}
            },
            Node::Item(model) => match items::callback_address(model)? {
                Some(0x40d1e0) => queue.push(Node::Item(0x23f)), //1C0 smoke every64 sourceage.
                Some(0x40a200 | 0x409fb0) => {}                  //23F/240 do not allocate children.
                other => {
                    return Err(format!(
                        "authored item{model:x} has unadmitted update{other:?}"
                    ));
                }
            },
        }
    }
    let mut result = Closure {
        effects: Vec::new(),
        items: Vec::new(),
    };
    for node in seen {
        match node {
            Node::Effect(m) => result.effects.push(effect(m)?),
            Node::Item(m) => result.items.push(m),
        }
    }
    Ok(result)
}
pub(crate) fn closure() -> Result<&'static Closure, String> {
    static VALUE: OnceLock<Result<Closure, String>> = OnceLock::new();
    VALUE.get_or_init(recover).as_ref().map_err(Clone::clone)
}
pub(crate) fn effect_spec(model: i32) -> Result<Effect, String> {
    closure()?
        .effects
        .iter()
        .find(|e| e.model == model)
        .copied()
        .ok_or_else(|| format!("effect{model:x} outside complete authored callback closure"))
}
pub(crate) fn validate_effect(model: i32, age: i16) -> Result<(), String> {
    match effect_spec(model)?.update {
        Update::Timed(last) if !(0..=last).contains(&age) => {
            Err("authored timed effect age outside source live range".into())
        }
        Update::FallingSmoke if !(0..16).contains(&age) => {
            Err("authored falling smoke age outside source live range".into())
        }
        _ => Ok(()),
    }
}
pub(crate) fn sprite_supported(model: i32) -> Result<bool, String> {
    if matches!(model, 0x23f | 0x240) {
        return Ok(true);
    }
    Ok(effect_spec(model)?.draw == Draw::Sprite)
}
///445C80 differs from49110's23F size growth. The source writes its size into
///the projected point's fourth word before445060; ordinal49,light max(50-2age,0).
pub(crate) fn rising_smoke_style(age: i16) -> Result<EffectSpriteStyle, String> {
    validate_effect(0x25d, age)?;
    let puff = fighting_force_pc_core::pc_smoke_style::style(0x25d, age)
        .ok_or("wreck smoke outside its draw lifetime")?;
    Ok(EffectSpriteStyle {
        ordinal: puff.ordinal,
        size: f64::from(puff.size),
        light: puff.light as u32,
    })
}


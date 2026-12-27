//! Enemy held-weapon choices recovered from PC `00434040` and `00434580`.
//!
//! The caller supplies its current target bearing and owned hand items. The
//! decision is independent of actor records, animation storage, and Bevy.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandWeapon {
    pub model: i32,
    pub uses: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeaponAction {
    Melee,
    PistolWindup,
    RocketLaunch,
    LeftHandLaunch,
    Exhausted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeaponDecision {
    pub action: WeaponAction,
    pub right: Option<HandWeapon>,
    pub left: Option<HandWeapon>,
    pub cooldown_until: i32,
}

/// The PC target-turn helper has already returned its signed pre-turn error.
pub fn choose(
    tick: i32,
    cooldown_until: i32,
    facing_error: i16,
    mut right: Option<HandWeapon>,
    mut left: Option<HandWeapon>,
) -> WeaponDecision {
    let mut result = WeaponDecision {
        action: WeaponAction::Melee,
        right,
        left,
        cooldown_until,
    };
    if !(-0x1000..=0x1000).contains(&facing_error) {
        result.cooldown_until = tick.wrapping_add(5);
        return result;
    }
    if cooldown_until > tick || facing_error <= -0x800 || facing_error >= 0x800 {
        return result;
    }
    if let Some(weapon) = &mut right {
        if (0x1f3..=0x1f7).contains(&weapon.model) {
            if weapon.uses <= 0 {
                result.action = WeaponAction::Exhausted;
            } else {
                weapon.uses -= 1;
                result.action = WeaponAction::PistolWindup;
            }
            result.right = right;
            return result;
        }
        if (0x1fa..=0x1fd).contains(&weapon.model) {
            if weapon.uses <= 0 {
                result.action = WeaponAction::Exhausted;
            } else {
                weapon.uses -= 1;
                result.action = WeaponAction::RocketLaunch;
                result.cooldown_until = tick.wrapping_add(0x96);
            }
            result.right = right;
            return result;
        }
    }
    if let Some(weapon) = &mut left {
        if weapon.model == 0x203 {
            if weapon.uses <= 0 {
                result.action = WeaponAction::Exhausted;
            } else {
                weapon.uses -= 1;
                result.action = WeaponAction::LeftHandLaunch;
                result.cooldown_until = tick.wrapping_add(0x96);
            }
        }
    }
    result.left = left;
    result
}

/// `00434580` fires at the end of GUNIN and selects SHOOT1 for its follow-up.
pub fn complete_pistol_windup(tick: i32, clip_ended: bool) -> Option<i32> {
    clip_ended.then(|| tick.wrapping_add(0x78))
}



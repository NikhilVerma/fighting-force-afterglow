//! The two appearances share an actor identity, not a controller lifetime.
//! PC00418f00 installs00418d80 for type14;00418d80 delegates immediately
//! to ordinary00433780 outside campaign index4. No combat state is copied.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ZengController {
    /// Stage15 opening route; its owner also performs clock630 departure.
    TimedDeparture,
    /// Shared enemy targeting, combat, event, damage and death services.
    OrdinaryCombat,
}

/// `campaign_index` is StageId::campaign_index(), not the printed stage name.
/// In particular Stage73 is index24, and must stay alive past clock630.
pub(crate) const fn controller(campaign_index: usize) -> ZengController {
    if campaign_index == 4 { ZengController::TimedDeparture }
    else { ZengController::OrdinaryCombat }
}

/// One boundary for the generic AI exclusion and dedicated route admission.
/// Health/reaction gates still belong to their existing gameplay owners.
pub(crate) const fn owns_departure(campaign_index: usize) -> bool {
    matches!(controller(campaign_index), ZengController::TimedDeparture)
}



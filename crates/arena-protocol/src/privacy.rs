//! What a recipient is not sent: others' cooldowns (ADR 0109) and units
//! hidden by stealth (ADR 0112).

use super::*;

/// Leaves out of `fighter` what only its own player is sent (ADR 0109,
/// protocol 31): every cooldown but the attack spell's, and the buffered
/// cast. The attack's cooldown stays because every client plays a fighter's
/// cast clip when it starts (`arena-client`'s `character_animation`); no
/// other part of any client shows another unit's cooldowns or held cast.
pub fn conceal(fighter: &mut Combatant) {
    conceal_cooldowns(&mut fighter.cooldowns);
    fighter.buffered_cast = None;
    // What the rules remember is never sent (ADR 0114).
    fighter.ledger = arena_sim::procs::Ledger::default();
}

pub(super) fn conceal_cooldowns(cooldowns: &mut [u32]) {
    let attack = SpellId::attack().index();
    for (index, ticks) in cooldowns.iter_mut().enumerate() {
        if index != attack {
            *ticks = 0;
        }
    }
}

/// Whether `cooldowns` and `buffered` hold nothing [`conceal`] leaves out.
pub(super) fn is_concealed(cooldowns: &[u32], buffered: bool) -> bool {
    let attack = SpellId::attack().index();
    !buffered
        && cooldowns
            .iter()
            .enumerate()
            .all(|(index, &ticks)| ticks == 0 || index == attack)
}

/// Reduces `fighter` to its hidden form (ADR 0112): what an enemy beyond
/// its stealth's detection radius is sent. It keeps its class, health,
/// resources, diminishing returns, resource timing, summon state, its
/// own areas (placed where everyone saw them), its ground anchors
/// (everyone sees them, ADR 0117), its wall (it stops everyone, ADR 0232)
/// and its stat points (ADR 0168); where it is, where it
/// faces, how it moves, what it casts, its timers, its auras and its
/// weapon's aim are gone. Idempotent.
pub fn hide(fighter: &mut Combatant) {
    fighter.position = Position { x: 0, z: 0 };
    fighter.height = 0;
    fighter.vertical_velocity = 0;
    fighter.momentum = Position { x: 0, z: 0 };
    fighter.gcd_remaining = 0;
    fighter.lockouts = Lockouts::EMPTY;
    fighter.cooldowns.iter_mut().for_each(|ticks| *ticks = 0);
    fighter.active_cast = None;
    fighter.buffered_cast = None;
    fighter.facing = 0;
    fighter.auras = Auras::EMPTY;
    fighter.swing_remaining = 0;
    fighter.engaged = None;
    fighter.motion = None;
}

/// Clears `units`' bits in every area's holders and entrants (ADR 0112).
/// The bits say which units a zone holds and which have entered it this
/// cast, so a hidden unit's would place it inside that zone's bounds; and
/// the shared hash takes every stealthed unit so, whoever it is hidden
/// from, for one hash across seats.
pub(super) fn clear_area_bits(fighters: &mut [Combatant], units: u64) {
    if units == 0 {
        return;
    }
    for fighter in fighters {
        for area in &mut fighter.areas {
            area.holders &= !units;
            area.entered &= !units;
        }
    }
}

/// Takes off `auras` every link (ADR 0113) cast by a unit of `casters` (a
/// bitset by actor): the tether to a hidden unit, and its leash count,
/// would tell where it is.
pub(super) fn drop_links_of(auras: &mut Auras, casters: u64) {
    if casters == 0 {
        return;
    }
    auras.remove_where(|aura| {
        aura.caster < 64
            && casters & (1 << aura.caster) != 0
            && arena_sim::links::link_of(aura).is_some()
    });
}

/// The units of `fighters` the shared hash takes in hidden form: every
/// stealthed one (ADR 0112), as a bitset by actor.
pub(super) fn stealthed_units(fighters: &[Combatant]) -> u64 {
    fighters
        .iter()
        .enumerate()
        .filter(|(index, fighter)| *index < 64 && arena_sim::stealth::is_stealthed(&fighter.auras))
        .fold(0, |bits, (index, _)| bits | 1 << index)
}

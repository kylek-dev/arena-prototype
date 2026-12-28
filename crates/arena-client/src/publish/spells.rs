//! The action bar's part of the page's state: each spell's timers, costs and
//! whether it can be cast.

#[cfg(test)]
mod tests;

use arena_sim::TICKS_PER_SECOND;
use arena_sim::arena::{Arena, Combatant};
use arena_sim::spells::{Attack, GcdType, SpellId};
use bevy::prelude::*;

use crate::practice::feedback::{FACING_FEEDBACK, INVALID_POINT_FEEDBACK};
use crate::targeting::resolve_cast_target;

/// The action bar's status for the local player (actor 0) casting `spell`.
pub(crate) fn spell_status(arena: &Arena, spell: SpellId, target: Option<usize>) -> &'static str {
    // A ground spell (ADR 0101) is judged as if cast where the player
    // stands: "Ready" means everything but the point, which aiming shows.
    let check = if spell.targets_ground() {
        arena.can_cast_at(0, spell, arena.fighters()[0].position)
    } else {
        let resolved = resolve_cast_target(arena, spell, target);
        let Some(target) = resolved else {
            return "Select a target";
        };
        arena.can_cast(0, spell, Some(target))
    };
    match check {
        Ok(()) => "Ready",
        Err(arena_sim::arena::Rejection::OutOfRange) => "Out of range",
        Err(arena_sim::arena::Rejection::Cooldown) => "On cooldown",
        Err(arena_sim::arena::Rejection::GlobalCooldown) => "Global cooldown",
        Err(arena_sim::arena::Rejection::AlreadyCasting) => "Casting",
        Err(arena_sim::arena::Rejection::NotEnoughResource) => "Not enough resource",
        Err(arena_sim::arena::Rejection::Silenced) => "Locked out",
        Err(arena_sim::arena::Rejection::Stunned) => "Crowd controlled",
        Err(arena_sim::arena::Rejection::Disarmed) => "Disarmed",
        Err(arena_sim::arena::Rejection::NotInKit) => "Not your class's spell",
        Err(arena_sim::arena::Rejection::Moving) => "Stand still to cast",
        Err(arena_sim::arena::Rejection::LineOfSight) => "Line of sight blocked",
        Err(arena_sim::arena::Rejection::NotFacing) => FACING_FEEDBACK,
        Err(arena_sim::arena::Rejection::InvalidPoint) => INVALID_POINT_FEEDBACK,
        Err(arena_sim::arena::Rejection::InvalidTarget) => "Invalid target",
        Err(arena_sim::arena::Rejection::Untargetable) => "Cannot be targeted",
        Err(arena_sim::arena::Rejection::CannotAct) => "Can't act now",
        Err(arena_sim::arena::Rejection::Rooted) => "Rooted",
        // A ground spell's point is the reticle's business, judged where
        // the player stands here: never too close on the bar.
        Err(arena_sim::arena::Rejection::TooClose) if spell.targets_ground() => "Ready",
        Err(arena_sim::arena::Rejection::TooClose) => "Too close",
        // A spell that needs the caster's summons (ADR 0110).
        Err(arena_sim::arena::Rejection::NoSummons) => "No summons",
        // A spell relayed through the caster's companion (ADR 0111).
        Err(arena_sim::arena::Rejection::NoCompanion) => "No companion",
        Err(arena_sim::arena::Rejection::NoBond) => "No bond",
        // A spell that needs one of the caster's ground anchors (ADR 0117).
        Err(arena_sim::arena::Rejection::NoAnchor) => "No Tear in reach",
        // Before the round only friendly spells (ADR 0119).
        Err(arena_sim::arena::Rejection::Preparation) => "After the gates open",
        Err(arena_sim::arena::Rejection::NoSwings) => "No weapon attacks here",
        // The player is down while teammates may fight on: not the round's end.
        Err(arena_sim::arena::Rejection::InvalidActor) => "You are defeated",
        Err(_) => "Round complete",
    }
}

/// The action bar's status for the local player (actor 0) attacking
/// `target` (ADR 0125): its basic spell's status for a caster, the
/// engagement's for a weapon.
pub(crate) fn attack_status(arena: &Arena, target: usize) -> &'static str {
    match arena.fighters()[0].class_kit().attack {
        Some(Attack::Spell(spell)) => spell_status(arena, spell, Some(target)),
        Some(Attack::Weapon) => match arena.can_attack(0, target) {
            Ok(()) => "Ready",
            Err(arena_sim::arena::Rejection::InvalidTarget) => "Select an enemy",
            Err(arena_sim::arena::Rejection::Untargetable) => "Cannot be targeted",
            Err(arena_sim::arena::Rejection::Preparation) => "After the gates open",
            Err(arena_sim::arena::Rejection::NoSwings) => "No weapon attacks here",
            Err(arena_sim::arena::Rejection::InvalidActor) => "You are defeated",
            Err(_) => "Round complete",
        },
        None => "Not your class's spell",
    }
}

/// Remaining and full duration of the timer gating `spell` on the action bar.
/// While the global cooldown outlasts the spell's own cooldown, the GCD is the
/// timer shown, so its full length (not the spell's cooldown) scales the sweep;
/// otherwise every button would sweep a different fraction of the same GCD.
/// A `free` cast (ADR 0114: Shadeslip to the unit under the player's Shade
/// Pact) neither waits for its cooldown nor starts it, so none shows: the
/// slot is ready (the user's report of 2026-12-16).
fn effective_cooldown(
    player: &Combatant,
    spell: SpellId,
    spell_cooldown_ticks: u32,
    uses_gcd: bool,
    free: bool,
) -> (u32, u32) {
    let raw_cd = if free {
        0
    } else {
        player.cooldown_remaining(spell)
    };
    if uses_gcd && player.gcd_remaining > raw_cd {
        // With the player's own stat points (ADR 0168).
        let gcd_ticks = player.gcd_ticks();
        (player.gcd_remaining, gcd_ticks.max(player.gcd_remaining))
    } else {
        (raw_cd, spell_cooldown_ticks)
    }
}

/// The ticks until the next charge of `spell` comes back and one charge's
/// cooldown (ADR 0114), while any is still coming back; `None` for a spell
/// without charges or with all of them held.
fn recharge_ticks(player: &Combatant, spell: SpellId) -> Option<(u32, u32)> {
    let def = player.spell(spell);
    let per = spell.spell().cooldown_ticks.max(1);
    let debt = player.cooldowns_owed(spell);
    (def.charges > 0 && debt > 0).then(|| match debt % per {
        0 => (per, per),
        next => (next, per),
    })
}

/// The action bar's spells as last published, and the state they were
/// worked out from. Their statuses run every cast check, so they are worked
/// out again only when that state changes (a sim tick, a new target or tick
/// rate), not on every drawn frame.
#[derive(Default)]
pub(crate) struct SpellsJson {
    pub(crate) from: Option<(Arena, Option<usize>, u64)>,
    pub(crate) json: String,
}

impl SpellsJson {
    /// Appends the spells for `arena`, `selected` and `rate` to `out`,
    /// writing them afresh only when one of those changed since last time.
    pub(crate) fn write(
        &mut self,
        out: &mut String,
        arena: &Arena,
        selected: Option<usize>,
        rate: f64,
    ) {
        let current = self.from.as_ref().is_some_and(|(from, picked, bits)| {
            *picked == selected && *bits == rate.to_bits() && from == arena
        });
        if !current {
            self.json.clear();
            write_spells_json(&mut self.json, arena, selected, rate);
            self.from = Some((arena.clone(), selected, rate.to_bits()));
        }
        out.push_str(&self.json);
    }
}

/// The player's own spells for the action bar and spellbook (ADR 0109):
/// those of its kit, keyed by data id. A spell the kit lacks is left out;
/// the page reads its absence as "Not your class's spell".
pub(crate) fn write_spells_json(
    json: &mut String,
    arena: &Arena,
    selected: Option<usize>,
    rate: f64,
) {
    use std::fmt::Write;
    let player = &arena.fighters()[0];
    let tps = TICKS_PER_SECOND as f64;
    for (idx, &spell) in player.kit().iter().enumerate() {
        if idx > 0 {
            json.push(',');
        }
        // As the player casts it now (ADR 0114): its modifiers change its
        // cost, cast time and cooldown, and so do its stat points the cast
        // time (ADR 0168, `Combatant::cast_ticks`).
        let def = player.spell(spell);
        let modified = arena_sim::procs::modifiers_of(&player.auras, spell)
            .next()
            .is_some();
        // A proc ready to spend (the user's request of 2026-12-21): a
        // modifier its next cast uses up (`consume`, the only kind a proc
        // may give, ADR 0114 amended), so the slot glows.
        let proc_ready =
            arena_sim::procs::modifiers_of(&player.auras, spell).any(|modify| modify.consume);
        let cost: u32 = def.resource_costs.iter().map(|cost| cost.amount).sum();
        // Free at the target it would go to (ADR 0114), as the rules say.
        let free = !spell.targets_ground()
            && arena.is_free_cast(0, spell, resolve_cast_target(arena, spell, selected));
        let (effective_cd, max_cd_ticks) = effective_cooldown(
            player,
            spell,
            def.cooldown_ticks,
            !matches!(def.gcd, GcdType::OffGcd),
            free,
        );
        let status = spell_status(arena, spell, selected);
        // A toggle in its own stealth (ADR 0146): a press leaves the
        // stealth, so its slot shows no cooldown, only whether the stealth
        // has lasted long enough (`status`). The page marks the slot from
        // the player's auras.
        let effective_cd = if player.toggles_off(0, spell) {
            0
        } else {
            effective_cd
        };
        // Out of it, a toggle only ever waits its toggle cooldown (ADR 0146
        // amended), so its sweep is drawn against that, not its usual
        // cooldown (the Veil's is 0 out of combat: the sweep stayed dark).
        let max_cd_ticks = match def.toggle {
            Some(toggle) if effective_cd > 0 && effective_cd <= toggle.cooldown_ticks => {
                toggle.cooldown_ticks
            }
            _ => max_cd_ticks,
        };
        // The lock on the spell's school, if one stops it (ADR 0107): the
        // action bar greys the school's spells with this timer.
        let lockout = player.lockouts.against(&def);
        let _ = write!(
            json,
            r#""{}":{{"cooldown":{:.3},"maxCooldown":{:.3},"lockout":{:.3},"status":"{}","cost":{},"range":{},"castTime":{:.2},"power":{}}}"#,
            spell.key(),
            effective_cd as f64 / rate,
            max_cd_ticks as f64 / rate,
            lockout as f64 / rate,
            status,
            cost,
            def.range / 1000,
            player.cast_ticks(spell) as f64 / tps,
            spell_power(&def),
        );
        // Charges held (ADR 0114), and a modifier at work, only when so.
        json.pop();
        if def.charges > 0 {
            let held = player.charges(spell);
            let _ = write!(json, r#","charges":{},"maxCharges":{}"#, held, def.charges);
            // A charge coming back while one is still held (the user's
            // request of 2026-12-21): the time to the next, against one
            // charge's cooldown, so the slot sweeps while still usable.
            if let Some((next, per)) = recharge_ticks(player, spell)
                && held > 0
            {
                let _ = write!(
                    json,
                    r#","recharge":{:.3},"maxRecharge":{:.3}"#,
                    next as f64 / rate,
                    per as f64 / rate
                );
            }
        }
        if modified {
            json.push_str(r#","modified":true"#);
        }
        if proc_ready {
            json.push_str(r#","proc":true"#);
        }
        json.push('}');
    }
}

/// The damage or healing a spell deals in all (over time included), for the
/// action bar's tooltip; `0` for spells that do neither. A `Conditional`
/// counts its larger branch, a scaled amount its cap (ADR 0098).
fn spell_power(def: &arena_sim::spells::Spell) -> u32 {
    def.power()
}

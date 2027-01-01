//! The first rule that can be used, and the action it makes.

use super::*;

/// Whether `index` stands within `spell`'s range of the bot (and beyond
/// its minimum), as the server measures it (ADR 0111): an `Always`
/// relay's from its companion in control, a `Fallback` one's from the bot
/// or, past that, from the companion within the relay's own range.
pub(super) fn in_range(view: &View<'_>, spell: SpellId, index: usize) -> bool {
    let def = spell.spell();
    let from_me = || {
        let distance = view.distance_squared(index);
        distance <= i64::from(def.range).pow(2) && distance >= i64::from(def.min_range).pow(2)
    };
    let Some(relay) = def.relay else {
        return from_me();
    };
    let companion = arena_sim::arena::relay_companion(view.fighters, view.actor, relay);
    let from_companion = |range: u32| {
        companion.is_some_and(|companion| {
            companion == index
                || view.fighters[companion]
                    .position
                    .distance_squared(view.fighters[index].position)
                    <= i64::from(range).pow(2)
        })
    };
    match relay.mode {
        _ if index == view.actor => from_me(),
        arena_sim::data::RelayMode::Always => from_companion(u32::from(def.range)),
        arena_sim::data::RelayMode::Fallback => from_me() || from_companion(relay.range),
    }
}

/// How near the bot closes on the target it chases for a `close_in` rule
/// (millimetres): 80% of the ability's range of the first such rule whose
/// ability is usable, whose own cast conditions and `when` hold for the
/// target, and which only its range keeps from firing (the target beyond
/// it, in sight). `None` when no such rule waits: the bot keeps its usual
/// distance. Draws nothing (a rule's chance is not rolled).
pub fn close_in_reach(rules: &[Rule], view: &View<'_>) -> Option<u32> {
    let me = view.me();
    let target = view.target?;
    rules.iter().find_map(|rule| {
        let ability = rule.ability.filter(|_| rule.close_in)?;
        let def = ability.spell();
        let waits = usable(me, ability)
            && !in_range(view, ability, target)
            && view.distance_squared(target) >= i64::from(def.min_range).pow(2)
            && in_sight(view, ability, target)
            && def.conditions.iter().all(|condition| {
                holds_in(
                    condition,
                    unit_view(view.actor, me),
                    Some(unit_view(target, &view.fighters[target])),
                    Some(view.fighters),
                )
            })
            && rule
                .when
                .iter()
                .all(|condition| holds(condition, view, Some(ability), Some(target)));
        waits.then(|| u32::from(def.range) * 4 / 5)
    })
}

/// What the first rule that fires asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// Use an ability.
    Act(CastAction),
    /// A hold: nothing this tick, not even the attack input.
    Hold,
}

/// The action of the first rule of `rules` that fires, `None` for none or
/// a hold ([`pick`]).
pub fn choose(rules: &[Rule], view: &View<'_>, rng: &mut Rng) -> Option<CastAction> {
    match pick(rules, view, rng)? {
        Choice::Act(action) => Some(action),
        Choice::Hold => None,
    }
}

/// The first rule of `rules` that fires: a hold whose conditions all hold,
/// or an ability usable with a target in range and in sight that passes the ability's
/// own cast conditions, every rule condition met and its chance rolled.
/// `rng` is drawn only for a rule with a chance below 100 that got that
/// far.
pub fn pick(rules: &[Rule], view: &View<'_>, rng: &mut Rng) -> Option<Choice> {
    let me = view.me();
    for rule in rules {
        let Some(ability) = rule.ability else {
            if rule
                .when
                .iter()
                .all(|condition| holds(condition, view, None, view.target))
            {
                return Some(Choice::Hold);
            }
            continue;
        };
        // An `Always` relay needs its companion standing in control (and
        // on a self ability within its range): refused otherwise. A toggle
        // in its own stealth (ADR 0146: the Veil) would end it, never cast
        // it again: a rule never presses it then.
        if !usable(me, ability)
            || me.toggles_off(view.actor, ability)
            || arena_sim::arena::companion_refusal(view.fighters, view.actor, ability).is_some()
        {
            continue;
        }
        let def = ability.spell();
        // An ability aimed at the bond partner (Threadwalk) goes to it
        // whatever the cast names, so the partner is its one candidate,
        // in range and in sight as the server judges it (ADR 0113).
        let candidates = if def.bond_partner {
            view.bond_partner().into_iter().collect()
        } else {
            view.candidates(rule.on)
        };
        for candidate in candidates {
            let at_other = rule.on != On::Me;
            // Out of range or out of sight the server would refuse it
            // every tick (a timed cast standing for it never walks back
            // into sight), so the rule passes to the next candidate.
            if at_other
                && !(in_range(view, ability, candidate) && in_sight(view, ability, candidate))
            {
                continue;
            }
            let subject = if at_other {
                Some(candidate)
            } else {
                view.target
            };
            let gate_target = if at_other {
                Some(unit_view(candidate, &view.fighters[candidate]))
            } else {
                Some(unit_view(view.actor, me))
            };
            if !def.conditions.iter().all(|condition| {
                holds_in(
                    condition,
                    unit_view(view.actor, me),
                    gate_target,
                    Some(view.fighters),
                )
            }) {
                continue;
            }
            if !rule
                .when
                .iter()
                .all(|condition| holds(condition, view, Some(ability), subject))
            {
                continue;
            }
            if rule.chance_percent < 100 && rng.unit() >= f64::from(rule.chance_percent) / 100.0 {
                break;
            }
            return Some(Choice::Act(action(ability, def.target, candidate, view)));
        }
    }
    None
}

fn action(spell: SpellId, target: SpellTarget, candidate: usize, view: &View<'_>) -> CastAction {
    match target {
        SpellTarget::Ground => CastAction::CastAt {
            spell,
            point: Position {
                x: view.fighters[candidate].position.x,
                z: view.fighters[candidate].position.z,
            },
            turn: 0,
        },
        _ => CastAction::Cast {
            spell,
            target: Some(candidate),
        },
    }
}

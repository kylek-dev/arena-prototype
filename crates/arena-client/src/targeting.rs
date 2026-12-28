//! Which unit is selected, which one a cast goes at, and the units' tags.

#[cfg(test)]
mod tests;

use arena_sim::arena::Arena;
use arena_sim::spells::{SpellId, SpellTarget};
use bevy::prelude::*;

use crate::controls::Input;
use crate::practice::Practice;

// Both buttons use the same rendered-unit/pillar picker. A right-click on a
// unit is the page's interact (ADR 0146: target it, and attack an enemy);
// a right-click miss does nothing.
pub(crate) fn update_world_clicks(
    practice: &mut Practice,
    input: &Input,
    pick: impl Fn(Vec2) -> Option<usize>,
) -> Option<usize> {
    if let Some(cursor) = input.click {
        practice.selected = pick(cursor);
        practice.feedback = match practice.selected {
            Some(0) => "Player selected",
            Some(1) => "Opponent selected",
            _ => "Target cleared",
        };
    }
    if input.reset {
        None
    } else {
        input.focus_click.and_then(pick)
    }
}
// Explicit frame intents resolve opponent, player, then clear; canvas picking
// follows them. Selection is presentation intent, never permission to deal damage.
pub(crate) fn update_selection(practice: &mut Practice, input: &Input) {
    if input.select {
        practice.selected = Some(1);
        practice.feedback = "Opponent selected";
    }
    if input.select_player {
        practice.selected = Some(0);
        practice.feedback = "Player selected";
    }
    if let Some(actor) = input
        .select_actor
        .filter(|actor| *actor < practice.arena.fighters().len() && practice.can_pick(*actor))
    {
        practice.selected = Some(actor);
    }
    if input.clear {
        practice.selected = None;
        practice.feedback = "Target cleared";
    }
}

pub(crate) fn resolve_cast_target(
    arena: &Arena,
    spell: SpellId,
    selected: Option<usize>,
) -> Option<usize> {
    // A spell at the bond partner (ADR 0113) goes where the rules aim it,
    // whoever is selected.
    if spell.definition().bond_partner {
        return Some(0);
    }
    match spell.definition().target {
        // Friendly spells auto-self-cast when targeting an enemy or nobody:
        // friends are the player's team (actor parity in a match, the
        // slot's team in a hub world).
        SpellTarget::Friendly => match selected {
            Some(actor) if arena.team(actor).is_some() && arena.team(actor) == arena.team(0) => {
                Some(actor)
            }
            _ => Some(0),
        },
        // "Friendly (not self)" (ADR 0100) goes to a selected friend; with
        // none it is sent at the player, so the server's refusal names why.
        SpellTarget::FriendlyNotSelf => match selected {
            Some(actor)
                if actor != 0
                    && arena.team(actor).is_some()
                    && arena.team(actor) == arena.team(0) =>
            {
                Some(actor)
            }
            _ => Some(0),
        },
        // Self buffs (Quicken, Fervor) go to the player whoever is
        // selected; the rules aim them at the caster anyway. `None` would
        // read as "no target" and the press would never be sent.
        SpellTarget::SelfTarget | SpellTarget::NoTarget => Some(0),
        SpellTarget::Enemy | SpellTarget::EnemyOrFriendly => selected,
        // Either side but the player (ADR 0106): with the player selected
        // it is sent anyway, so the server's refusal names why.
        SpellTarget::EnemyOrFriendlyNotSelf => selected,
        // Ground spells are cast at a point (ADR 0101), never at a unit.
        SpellTarget::Ground => None,
    }
}

/// Where a cast that names `actor` goes (input field 26, rites), the
/// selection left alone: a spell at the bond partner, a self-only spell
/// and a ground spell are aimed as [`resolve_cast_target`] aims them (the
/// rules aim the first two; a ground spell is cast at a point), every
/// other spell at exactly `actor`, whatever its side: the rules refuse a
/// wrong one and the refusal is reported.
fn resolve_explicit_target(arena: &Arena, spell: SpellId, actor: usize) -> Option<usize> {
    let definition = spell.definition();
    if definition.bond_partner
        || matches!(
            definition.target,
            SpellTarget::SelfTarget | SpellTarget::NoTarget | SpellTarget::Ground
        )
    {
        return resolve_cast_target(arena, spell, None);
    }
    Some(actor)
}

/// The unit this tick's cast press goes at: the one it names (rites), or
/// as the selection aims it.
pub(crate) fn cast_press_target(
    practice: &Practice,
    spell: SpellId,
    named: Option<usize>,
) -> Option<usize> {
    match named {
        Some(actor) => resolve_explicit_target(&practice.arena, spell, actor),
        None => resolve_cast_target(&practice.arena, spell, practice.selected),
    }
}

/// Whether `actor` is someone to draw and list: always in a match; in a hub
/// world, unless the slot is vacant.
pub(crate) fn actor_present(arena: &Arena, actor: usize) -> bool {
    // A summon that is gone (ADR 0110) leaves no body.
    let gone = arena
        .fighters()
        .get(actor)
        .is_some_and(|fighter| fighter.unit.is_some() && fighter.health == 0);
    !gone
        && arena
            .slots()
            .get(actor)
            .is_none_or(|slot| slot.occupant != arena_sim::arena::Occupant::Vacant)
}

/// Whether `actor` may be picked, by a click or the page: present. A
/// standing summon or companion may be (ADR 0111: it has a tag, a plate
/// and a frame); a cast at an untargetable one (a shade) is still refused.
pub(crate) fn actor_selectable(arena: &Arena, actor: usize) -> bool {
    actor_present(arena, actor) && actor < arena.fighters().len()
}

/// Each local actor's unit tag for the page: in a match by parity (local
/// `2k` is `Team{k}`, `2k + 1` is `Opponent{k + 1}`); in a hub world by
/// team, counting the players and healing dummies (`Team1`, `Team2`, …)
/// and the training enemies (`Opponent1`, …) in local order, pets as
/// `Summon{actor}`, and empty for a vacant slot or a gone pet.
pub(crate) fn unit_tags(arena: &Arena) -> Vec<String> {
    if arena.slots().is_empty() {
        // A match's summons are `Summon{actor}` (ADR 0111): the page lists
        // them apart from the players, and one gone has no tag.
        return arena
            .fighters()
            .iter()
            .enumerate()
            .map(|(actor, fighter)| match fighter.unit {
                Some(_) if fighter.health == 0 => String::new(),
                Some(_) => format!("Summon{actor}"),
                None => unit_tag_string(actor),
            })
            .collect();
    }
    let (mut friends, mut enemies) = (0, 0);
    (0..arena.fighters().len())
        .map(|actor| match (actor, arena.team(actor)) {
            (0, _) => "Player".to_owned(),
            // A hub world's pets (ADR 0110 amended) are tagged as a
            // match's: the page lists them apart from the players.
            (_, Some(_)) if arena.slots()[actor].occupant == arena_sim::arena::Occupant::Summon => {
                if actor_present(arena, actor) {
                    format!("Summon{actor}")
                } else {
                    String::new()
                }
            }
            (_, Some(0)) => {
                friends += 1;
                format!("Team{friends}")
            }
            (_, Some(_)) => {
                enemies += 1;
                format!("Opponent{enemies}")
            }
            (_, None) => String::new(),
        })
        .collect()
}

pub(crate) fn unit_tag_string(actor: usize) -> String {
    if actor == 0 {
        "Player".into()
    } else if actor.is_multiple_of(2) {
        format!("Team{}", actor / 2)
    } else {
        format!("Opponent{}", actor / 2 + 1)
    }
}

pub(crate) fn unit_tag_str(actor: usize) -> &'static str {
    match actor {
        0 => "Player",
        1 => "Opponent1",
        2 => "Team1",
        3 => "Opponent2",
        4 => "Team2",
        5 => "Opponent3",
        _ => "Opponent3",
    }
}

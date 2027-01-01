//! The arena's zone step (phase 4z, ADR 0102): telegraphs count down and
//! act, zones update who holds their slots and fire their rules, and the
//! areas this tick's casts put down join their casters. Everything reads
//! the pre-damage state ([`Before`]) and queues into this tick's
//! [`Outcome`], as casts do; only a zone's inside auras are kept full or
//! taken off directly, as 4c takes off broken controls.
//!
//! See [`crate::zones`] for the timing.

use super::{
    ArenaEvent, AuraRemoval, Before, Combatant, Outcome, Source, area_presence, area_units,
    on_side, queue_effects_on, refuses_aura, untargetable_enemy, wall_step,
};
use crate::area::{Placement, facing_direction};
use crate::auras::Aura;
use crate::spells::{Spell, SpellId};
use crate::zones::{GroundArea, MAX_FIGHTER_AREAS, SlotOrder, Stage, Trigger, Zone, ZoneRule};

/// Advances every fighter's areas one tick, by caster then in the order
/// they landed: a telegraph whose delay ends acts and becomes its zone or
/// ends; a zone updates its slots and fires its rules, and ends after its
/// last tick.
pub(super) fn step(fighters: &mut [Combatant], before: Before, out: &mut Outcome) {
    for owner in 0..fighters.len() {
        let mut index = 0;
        while index < fighters[owner].areas.len() {
            let mut area = fighters[owner].areas[index];
            // An area centred on a unit follows it (ADR 0111). Once the
            // unit has fallen, one relayed through a companion carries on
            // around its caster (Pack Oath: on the keeper if the hound is
            // dead); any other ends unacted (a Ghoul's bloom).
            if let Some(anchor) = area.anchor {
                let standing = |at: usize| before.pre_combat.get(at).filter(|unit| unit.health > 0);
                let follows = standing(anchor).map(|_| anchor).or_else(|| {
                    (area.spell.spell().relay.is_some() && standing(owner).is_some())
                        .then_some(owner)
                });
                match follows {
                    Some(at) => {
                        area.anchor = Some(at);
                        area.centre = before.pre_combat[at].position;
                    }
                    None => {
                        let gone = fighters[owner].areas.remove(index);
                        release_all(fighters, owner, &gone, out.events);
                        continue;
                    }
                }
            }
            area.remaining_ticks = area.remaining_ticks.saturating_sub(1);
            let lasts = match area.stage {
                Stage::Telegraph if area.remaining_ticks == 0 => {
                    resolve(owner, &mut area, before, out)
                }
                Stage::Telegraph => true,
                Stage::Zone => update_zone(fighters, owner, &mut area, before, out),
            };
            if lasts {
                fighters[owner].areas[index] = area;
                index += 1;
            } else {
                fighters[owner].areas.remove(index);
            }
        }
    }
}

/// Adds the areas this tick's casts put down to their casters' (`placed`,
/// in cast order). A caster's earlier area of the same spell is replaced:
/// it ends without its `End` rules, its inside auras taken off (and any
/// its holders were to get this tick dropped). A caster
/// holding [`MAX_FIGHTER_AREAS`] already (only a test fixture's kit may
/// hold more lingering abilities, ADR 0111) loses its oldest the same way.
pub(super) fn place(
    fighters: &mut [Combatant],
    placed: Vec<(usize, GroundArea)>,
    out: &mut Outcome,
) {
    for (owner, area) in placed {
        let old = fighters[owner]
            .areas
            .iter()
            .position(|held| held.spell == area.spell)
            .or_else(|| (fighters[owner].areas.len() >= MAX_FIGHTER_AREAS).then_some(0));
        if let Some(index) = old {
            let gone = fighters[owner].areas.remove(index);
            // Nor does an inside aura its zone queued this tick land.
            let leaves = inside_leaves(gone.spell, false);
            out.applications.retain(|(_, aura)| {
                !(aura.spell == gone.spell && aura.caster == owner && leaves.contains(&aura.effect))
            });
            release_all(fighters, owner, &gone, out.events);
        }
        fighters[owner].areas.push(area);
    }
}

/// Ends every area `owner` holds without its `End` rules (a hub respawn
/// resetting the fighter): each zone's holders lose its inside auras.
pub(super) fn drop_all(fighters: &mut [Combatant], owner: usize, events: &mut Vec<ArenaEvent>) {
    for area in std::mem::take(&mut fighters[owner].areas) {
        release_all(fighters, owner, &area, events);
    }
}

/// Every holder of `area` (a zone) lets go of its inside auras.
fn release_all(
    fighters: &mut [Combatant],
    owner: usize,
    area: &GroundArea,
    events: &mut Vec<ArenaEvent>,
) {
    if area.stage == Stage::Zone {
        for unit in units(area.holders) {
            release_inside_auras(fighters, owner, area.spell, unit, events);
        }
        // The unit it sits on lets go of its `on_anchor` auras too.
        if let Some(anchor) = area.anchor.filter(|&anchor| anchor != owner) {
            release_inside_auras(fighters, owner, area.spell, anchor, events);
        }
    }
}

/// Where a fixed area lies: its centre (a cone's or line's apex too) and
/// its aim; no unit comes first.
fn placement(owner: usize, area: &GroundArea) -> Placement {
    Placement {
        origin: area.centre,
        centre: area.centre,
        direction: facing_direction(area.aim),
        first: None,
        // An area around a unit never picks it (ADR 0111); one carried on
        // around its caster picks the caster as before.
        excluded: area.anchor.filter(|&anchor| anchor != owner),
    }
}

/// A telegraph whose delay ended: its effects reach the units its area
/// picks now; it becomes its zone, or ends (`false`).
fn resolve(owner: usize, area: &mut GroundArea, before: Before, out: &mut Outcome) -> bool {
    // A knockback or pull `Centre` is the area's (ADR 0106).
    let before = Before {
        anchor: Some(area.centre),
        ..before
    };
    let spell = area.spell;
    let def = spell.spell();
    let Some(shape) = def.area.as_ref() else {
        return false;
    };
    out.events.push(ArenaEvent::AreaResolved {
        actor: owner,
        spell,
    });
    // A burst around a summon spends it (ADR 0111: Carrion Bloom).
    if let (Some(anchor), Some(true)) = (area.anchor, super::around_summon(spell)) {
        out.queued.consumed.push(anchor);
    }
    wall_step::strike_area(
        owner,
        (spell, shape),
        (&def.effects, 0),
        &[placement(owner, area)],
        before,
        out,
    );
    for target in area_units(
        owner,
        shape,
        &placement(owner, area),
        usize::from(shape.max_targets),
        before.pre_combat,
        (before.slots, before.layout),
    ) {
        queue_effects_on(
            owner,
            spell,
            (&def.effects, 0),
            target,
            Source::Spell(spell),
            before,
            out,
        );
    }
    match &shape.zone {
        Some(zone) => {
            area.stage = Stage::Zone;
            area.remaining_ticks = zone.duration_ticks;
            true
        }
        None => false,
    }
}

/// Who holds a zone's slots this tick (ADR 0102): of the units `inside`
/// (in area order), at most `cap` by [`SlotOrder`], `Nearest` the first
/// ones, `FirstIn` those that held one (`held`) and then the first others
/// into the free slots. `side_of` splits the cap (a `per_side` zone: its
/// owner's allies `true`, ADR 0102 amended); `false` for all keeps one cap.
pub(super) fn pick_holders(
    order: SlotOrder,
    inside: &[usize],
    cap: usize,
    held: impl Fn(usize) -> bool,
    side_of: impl Fn(usize) -> bool,
) -> Vec<usize> {
    match order {
        SlotOrder::Nearest => {
            let mut taken = [0usize; 2];
            inside
                .iter()
                .copied()
                .filter(|&unit| {
                    let count = &mut taken[usize::from(side_of(unit))];
                    *count < cap && {
                        *count += 1;
                        true
                    }
                })
                .collect()
        }
        SlotOrder::FirstIn => {
            let mut free = [cap; 2];
            for &unit in inside.iter().filter(|&&unit| held(unit)) {
                let count = &mut free[usize::from(side_of(unit))];
                *count = count.saturating_sub(1);
            }
            inside
                .iter()
                .copied()
                .filter(|&unit| {
                    let count = &mut free[usize::from(side_of(unit))];
                    held(unit)
                        || (*count > 0 && {
                            *count -= 1;
                            true
                        })
                })
                .collect()
        }
    }
}

/// One tick of a zone: who holds its slots now (units of its side inside
/// it and in sight of its centre, at most its cap, or its cap a side with
/// `per_side`, [`SlotOrder`]), then
/// its rules: `Leave` on living units that lost a slot, `Enter` and
/// `FirstEnter` on those that took one, `Inside` auras on every holder,
/// `Tick` when due, and on its last tick `End`. An untargetable enemy
/// (ADR 0104) keeps its presence and slot, but no rule reaches it while it
/// is: turning untargetable inside is no leaving, and turning back no
/// entering. `false` once it ends.
fn update_zone(
    fighters: &mut [Combatant],
    owner: usize,
    area: &mut GroundArea,
    before: Before,
    out: &mut Outcome,
) -> bool {
    // A knockback or pull `Centre` is the zone's (ADR 0106).
    let before = Before {
        anchor: Some(area.centre),
        ..before
    };
    let spell = area.spell;
    let def = spell.spell();
    let Some((shape, zone)) = def
        .area
        .as_ref()
        .and_then(|shape| Some((shape, shape.zone.as_ref()?)))
    else {
        return false;
    };
    let ending = area.remaining_ticks == 0;
    let mut inside = area_presence(
        owner,
        shape,
        &placement(owner, area),
        usize::MAX,
        before.pre_combat,
        (before.slots, before.layout),
        true,
    );
    // Lifeprice (ADR 0113 amended): a zone its caster paid health for
    // gives that caster no place, so its slots go to allies, unless it
    // `heals_caster` (Crimson Font since 2026-12-21).
    if def.health_cost > 0 && !def.heals_caster {
        inside.retain(|&unit| unit != owner);
    }
    let reached = |unit: usize| !untargetable_enemy(before.slots, before.pre_combat, owner, unit);
    let cap = usize::from(shape.max_targets);
    // With `per_side` the cap is each side's (Bent Haven): a unit counts
    // against its own side's slots only; otherwise one count for all.
    let side_of =
        |unit: usize| zone.per_side && super::friendly(before.slots, owner, unit) == Some(true);
    let holders = pick_holders(zone.slots, &inside, cap, |unit| area.holds(unit), side_of);
    let held = bits(&holders);
    // Those who lost their slot (in actor order): the living leave.
    for unit in units(area.holders & !held) {
        if before.pre_combat[unit].health == 0 {
            continue;
        }
        if reached(unit) {
            fire(owner, spell, zone, Trigger::Leave, unit, before, out);
        }
        release_inside_auras(fighters, owner, spell, unit, out.events);
    }
    for &unit in &holders {
        let reaches = reached(unit);
        if !area.holds(unit) {
            if reaches {
                fire(owner, spell, zone, Trigger::Enter, unit, before, out);
            }
            if area.entered & (1 << unit) == 0 {
                area.entered |= 1 << unit;
                if reaches {
                    fire(owner, spell, zone, Trigger::FirstEnter, unit, before, out);
                }
            }
        }
        if !ending && reaches {
            keep_inside_auras(fighters, owner, def, (zone, false), unit, before, out);
        }
    }
    // The unit the zone sits on (a relayed ring's companion, never its
    // caster) bears its `on_anchor` auras while it stands under it (Pack
    // Oath's hound, ADR 0111 amended); a ring carried on around its caster
    // gives them to no one.
    let anchor = area.anchor.filter(|&anchor| {
        anchor != owner
            && before
                .pre_combat
                .get(anchor)
                .is_some_and(|unit| unit.health > 0)
    });
    if let Some(anchor) = anchor
        && !ending
        && reached(anchor)
    {
        keep_inside_auras(fighters, owner, def, (zone, true), anchor, before, out);
    }
    if zone.interval_ticks > 0 && area.remaining_ticks.is_multiple_of(zone.interval_ticks) {
        for rule in zone
            .rules
            .iter()
            .filter(|rule| rule.when == Trigger::Tick && rule.affects != crate::area::Side::Allies)
        {
            wall_step::strike_area(
                owner,
                (spell, shape),
                (&rule.effects, rule.first_leaf),
                &[placement(owner, area)],
                before,
                out,
            );
        }
        for &unit in holders.iter().filter(|&&unit| reached(unit)) {
            fire(owner, spell, zone, Trigger::Tick, unit, before, out);
        }
    }
    area.holders = held;
    if !ending {
        return true;
    }
    for &unit in &holders {
        if reached(unit) {
            fire(owner, spell, zone, Trigger::End, unit, before, out);
        }
        release_inside_auras(fighters, owner, spell, unit, out.events);
    }
    if let Some(anchor) = area.anchor.filter(|&anchor| anchor != owner) {
        release_inside_auras(fighters, owner, spell, anchor, out.events);
    }
    false
}

/// Queues the effects of `zone`'s rules for `when` on `unit`, each rule
/// only on its side. `Tick` hits and heals are periodic, the others the
/// spell's own.
fn fire(
    owner: usize,
    spell: SpellId,
    zone: &Zone,
    when: Trigger,
    unit: usize,
    before: Before,
    out: &mut Outcome,
) {
    let source = if when == Trigger::Tick {
        Source::Periodic(spell)
    } else {
        Source::Spell(spell)
    };
    for rule in rules_for((zone, false), when, owner, unit, before) {
        queue_effects_on(
            owner,
            spell,
            (&rule.effects, rule.first_leaf),
            unit,
            source,
            before,
            out,
        );
    }
}

/// `zone`'s rules for `when` that reach `unit` (its side as `owner` sees
/// it): those for the zone's anchor when `on_anchor`, else those for its
/// slot holders.
fn rules_for<'z>(
    (zone, on_anchor): (&'z Zone, bool),
    when: Trigger,
    owner: usize,
    unit: usize,
    before: Before<'z>,
) -> impl Iterator<Item = &'z ZoneRule> {
    zone.rules.iter().filter(move |rule| {
        rule.when == when
            && rule.on_anchor == on_anchor
            && on_side(before.slots, owner, unit, rule.affects)
    })
}

/// Keeps `unit`'s inside auras of the zone from running out: one it holds
/// starts over quietly once half its time has gone (so a snapshot delta
/// sends it about twice an aura's length, not every tick); one it lacks is
/// queued to land in 4c (an `AuraApplied`). An aura its immunity refuses
/// (ADR 0104) is neither kept nor queued: one it held runs out.
fn keep_inside_auras(
    fighters: &mut [Combatant],
    owner: usize,
    def: &Spell,
    zone: (&Zone, bool),
    unit: usize,
    before: Before,
    out: &mut Outcome,
) {
    for rule in rules_for(zone, Trigger::Inside, owner, unit, before) {
        for (offset, effect) in rule.effects.iter().enumerate() {
            let Some(duration) = effect.aura_duration() else {
                continue;
            };
            let leaf = (rule.first_leaf + offset) as u8;
            if crate::auras::aura_spec(def.id, leaf)
                .is_some_and(|spec| refuses_aura(before, owner, unit, spec))
            {
                continue;
            }
            if !fighters[unit]
                .auras
                .top_up(def.id, leaf, owner, duration, duration / 2 + 1)
            {
                out.applications.push((
                    unit,
                    Aura {
                        spell: def.id,
                        effect: leaf,
                        caster: owner,
                        remaining_ticks: duration,
                        // A zone holds no shields (validation, ADR 0103).
                        amount: 0,
                    },
                ));
            }
        }
    }
}

/// The effect numbers of `spell`'s zone's `Inside` rules: the lingering
/// ones when `linger`, else the others. Whatever side each rule has.
fn inside_leaves(spell: SpellId, linger: bool) -> Vec<u8> {
    spell
        .spell()
        .area
        .as_ref()
        .and_then(|shape| shape.zone.as_ref())
        .map(|zone| {
            zone.rules
                .iter()
                .filter(|rule| rule.when == Trigger::Inside && rule.linger == linger)
                .flat_map(|rule| {
                    (rule.first_leaf..rule.first_leaf + rule.effects.len()).map(|l| l as u8)
                })
                .collect()
        })
        .unwrap_or_default()
}

/// `unit` lets go of `owner`'s inside auras of `spell`'s zone as it
/// leaves, or the zone ends: non-lingering ones are taken off (an
/// `AuraRemoved`, `Expired`); lingering ones start over at their full time,
/// quietly, and run it out. Whatever side `unit` is on now.
fn release_inside_auras(
    fighters: &mut [Combatant],
    owner: usize,
    spell: SpellId,
    unit: usize,
    events: &mut Vec<ArenaEvent>,
) {
    if unit >= fighters.len() {
        return;
    }
    let def = spell.spell();
    let lingering = inside_leaves(spell, true);
    for leaf in lingering {
        if let Some(duration) = def
            .leaves()
            .get(usize::from(leaf))
            .and_then(|effect| effect.aura_duration())
        {
            fighters[unit]
                .auras
                .top_up(spell, leaf, owner, duration, u32::MAX);
        }
    }
    let leaves = inside_leaves(spell, false);
    if leaves.is_empty() {
        return;
    }
    let mut removed = Vec::new();
    fighters[unit].auras.remove_where(|aura| {
        let ours = aura.spell == spell && aura.caster == owner && leaves.contains(&aura.effect);
        if ours {
            removed.push(*aura);
        }
        ours
    });
    for aura in removed {
        events.push(ArenaEvent::AuraRemoved {
            actor: owner,
            target: unit,
            spell: aura.spell,
            effect: aura.effect,
            reason: AuraRemoval::Expired,
        });
    }
}

/// One bit per actor in `actors`.
fn bits(actors: &[usize]) -> u64 {
    actors
        .iter()
        .filter(|&&actor| actor < 64)
        .fold(0, |acc, &actor| acc | (1 << actor))
}

/// The actors whose bits are set, in order.
fn units(bits: u64) -> impl Iterator<Item = usize> {
    (0..64).filter(move |&actor| bits & (1 << actor) != 0)
}

//! Who a spell reaches: sides, sight, stealth, area picks, anchors, and the
//! bounded lag compensation of a target.

use super::*;

/// What `actor` sees of `target`. `slots` are a hub world's (empty for a
/// match, whose teams are actor parity); a vacant slot cannot be targeted.
pub(super) fn target_context<'a>(
    fighters: &'a [Combatant],
    slots: &[Slot],
    layout: &Layout,
    actor: usize,
    target: usize,
) -> Option<TargetContext<'a>> {
    let attacker = fighters.get(actor)?;
    let defender = fighters.get(target)?;
    let is_friendly = friendly(slots, actor, target)?;
    Some(TargetContext {
        id: target,
        is_friendly,
        health: defender.health,
        max_health: defender.max_health(),
        distance_squared: attacker.position.distance_squared(defender.position) as u64,
        has_line_of_sight: actor == target
            || layout.line_of_sight(attacker.position, defender.position),
        faced: actor == target || faces(attacker, defender.position),
        is_stunned: defender.auras.controls().has(Control::Stun),
        // An enemy's untargetable immunity refuses the cast (ADR 0104);
        // an untargetable unit refuses its allies' too (ADR 0111); a
        // stealthed enemy beyond its detection radius is unseen (ADR 0112).
        untargetable: (!is_friendly
            && (defender.untargetable() || crate::stealth::hidden_from(attacker, defender)))
            || defender.untargetable_by_all(),
        auras: &defender.auras,
    })
}

/// What `actor` sees of `target` for `spell` (ADR 0111): through its
/// companion when the spell is relayed there (distance and sight from the
/// companion), else [`target_context`].
pub(super) fn relayed_context<'a>(
    fighters: &'a [Combatant],
    (slots, layout): (&[Slot], &Layout),
    actor: usize,
    target: usize,
    spell: SpellId,
) -> Option<TargetContext<'a>> {
    let present = target_context(fighters, slots, layout, actor, target)?;
    let Some(via) = relay_via(fighters, layout, actor, target, spell) else {
        return Some(present);
    };
    let from = fighters[via].position;
    let to = fighters[target].position;
    Some(TargetContext {
        distance_squared: from.distance_squared(to).unsigned_abs(),
        has_line_of_sight: via == target || from == to || layout.line_of_sight(from, to),
        ..present
    })
}

/// Whether `actor`'s `spell` at `target` passes the line of sight the
/// cast is checked by (ADR 0111): an area around one of its summons is the
/// summon's to reach ([`summon_area_context`]: always), a relayed spell is
/// seen from the companion it goes through ([`relay_via`]), any other from
/// the caster ([`target_context`]). For bots, which never aim what the
/// server would refuse for sight.
pub fn sees_for(
    fighters: &[Combatant],
    layout: &Layout,
    actor: usize,
    target: usize,
    spell: SpellId,
) -> bool {
    if around_summon(spell).is_some() || actor == target || target >= fighters.len() {
        return true;
    }
    let to = fighters[target].position;
    let via = relay_via(fighters, layout, actor, target, spell).unwrap_or(actor);
    let from = fighters[via].position;
    via == target || from == to || layout.line_of_sight(from, to)
}

/// What `actor` sees of `target` for an area around one of its summons
/// (ADR 0111: Carrion Bloom): the ability's range and sight are the
/// summon's to reach ([`area_anchor`], within range of the caster), so the
/// target counts as in range and sight; the rest (side, targetable) as
/// [`target_context`].
pub(super) fn summon_area_context<'a>(
    fighters: &'a [Combatant],
    (slots, layout): (&[Slot], &Layout),
    actor: usize,
    target: usize,
) -> Option<TargetContext<'a>> {
    let present = target_context(fighters, slots, layout, actor, target)?;
    Some(TargetContext {
        distance_squared: 0,
        has_line_of_sight: true,
        faced: true,
        ..present
    })
}

/// The unit `actor`'s `spell` (at `target`) centres its area on (ADR 0111):
/// for an area around a summon, the caster's living one of its kind
/// nearest the target within the ability's range of the caster; for a
/// relayed area around the caster, its companion in control. `None`
/// otherwise (an area around a summon with none is refused,
/// `NoSummons`).
pub(super) fn area_anchor(
    fighters: &[Combatant],
    actor: usize,
    spell: SpellId,
    target: Option<usize>,
) -> Option<usize> {
    use crate::area::{Centre, Shape};
    let def = spell.spell();
    match def.area.as_ref()?.shape {
        Shape::Circle {
            centre: Centre::Summon { kind, .. },
            ..
        } => {
            let at = fighters.get(target?)?.position;
            let me = fighters[actor].position;
            let range = u64::from(def.range).pow(2);
            fighters
                .iter()
                .enumerate()
                .filter(|(_, fighter)| {
                    fighter.health > 0
                        && fighter
                            .unit
                            .is_some_and(|unit| unit.owner == actor && unit.kind == kind)
                        && me.distance_squared(fighter.position).unsigned_abs() <= range
                })
                .min_by_key(|&(unit, fighter)| (at.distance_squared(fighter.position), unit))
                .map(|(unit, _)| unit)
        }
        Shape::Circle {
            centre: Centre::Caster,
            ..
        } => relay_companion(fighters, actor, def.relay?),
        _ => None,
    }
}

/// Whether `spell`'s area is centred on a summon (ADR 0111).
/// The places among `actor`'s anchors that `spell`'s `anchor` rule finds
/// (ADR 0117) as `fighters` stand: measured from the caster or from
/// `target`; none without a rule, or measured from a target it lacks.
pub(super) fn found_anchors(
    fighters: &[Combatant],
    actor: usize,
    spell: SpellId,
    target: Option<usize>,
    taken: &[(usize, crate::anchors::Anchor)],
) -> Vec<usize> {
    use crate::anchors::AnchorFrom;
    let Some(rule) = spell.spell().anchor else {
        return Vec::new();
    };
    let from = match rule.from {
        AnchorFrom::Caster => fighters[actor].position,
        AnchorFrom::Target => match target.and_then(|target| fighters.get(target)) {
            Some(unit) => unit.position,
            None => return Vec::new(),
        },
    };
    let mine: Vec<crate::anchors::Anchor> = taken
        .iter()
        .filter(|(owner, _)| *owner == actor)
        .map(|(_, anchor)| *anchor)
        .collect();
    crate::anchors::find(&fighters[actor].anchors, &rule, from, &mine)
}

/// `NoAnchor` when `spell` needs one of `actor`'s anchors (a `required`
/// rule, ADR 0117) and finds none not `taken` by an earlier cast this
/// tick. A rule measured from a target the cast lacks is left to the
/// target checks.
pub(super) fn anchor_refusal(
    fighters: &[Combatant],
    actor: usize,
    spell: SpellId,
    target: Option<usize>,
    taken: &[(usize, crate::anchors::Anchor)],
) -> Option<Rejection> {
    let rule = spell.spell().anchor?;
    if rule.from == crate::anchors::AnchorFrom::Target
        && target.is_none_or(|target| target >= fighters.len())
    {
        return None;
    }
    (rule.required && found_anchors(fighters, actor, spell, target, taken).is_empty())
        .then_some(Rejection::NoAnchor)
}

/// The newest of the anchors `spell` finds for `actor` (ADR 0117) not
/// `taken` by an earlier cast this tick, as `(owner, anchor)`.
pub(super) fn newest_anchor(
    fighters: &[Combatant],
    actor: usize,
    spell: SpellId,
    target: Option<usize>,
    taken: &[(usize, crate::anchors::Anchor)],
) -> Option<(usize, crate::anchors::Anchor)> {
    found_anchors(fighters, actor, spell, target, taken)
        .last()
        .map(|&index| (actor, fighters[actor].anchors[index]))
}

pub(super) fn around_summon(spell: SpellId) -> Option<bool> {
    use crate::area::{Centre, Shape};
    match spell.spell().area.as_ref()?.shape {
        Shape::Circle {
            centre: Centre::Summon { consume, .. },
            ..
        } => Some(consume),
        _ => None,
    }
}

/// What a caster standing at `from` sees of the ground `point` (ADR 0101):
/// its distance, whether the map's line of sight reaches it, and whether
/// it is open floor (where a body could stand: inside the floor, a room or
/// an area, clear of pillars and blocks, `Layout::walkable`).
pub(super) fn ground_context(layout: &Layout, from: Position, point: Position) -> GroundContext {
    GroundContext {
        point,
        distance_squared: from.distance_squared(point).unsigned_abs(),
        has_line_of_sight: from == point || layout.line_of_sight(from, point),
        on_floor: layout.walkable(point),
    }
}

/// Whether `a` and `b` are enemies: teams by actor parity in a match (no
/// `slots`), by the slots' teams in a hub world (ADR 0112's per-viewer
/// hiding reads it).
pub fn enemies(slots: &[Slot], a: usize, b: usize) -> bool {
    friendly(slots, a, b) == Some(false)
}

/// Whether `target` is on `actor`'s team: actor parity in a match (no
/// `slots`), the slots' teams in a hub world, where a vacant slot is on no
/// team (`None`).
pub(super) fn friendly(slots: &[Slot], actor: usize, target: usize) -> Option<bool> {
    if slots.is_empty() {
        Some(actor % 2 == target % 2)
    } else {
        let team = slots.get(target)?.team()?;
        Some(slots.get(actor)?.team() == Some(team))
    }
}

/// Whether an area's `filter` holds for `unit`, `IsCastTarget` meaning
/// `cast_target` (ADR 0115) in any part of an `Any` or `All`.
fn filter_holds(
    filter: &crate::spells::SpellCondition,
    caster: UnitView<'_>,
    unit: UnitView<'_>,
    roster: &[Combatant],
    cast_target: Option<usize>,
) -> bool {
    use crate::spells::SpellCondition;
    match filter {
        SpellCondition::IsCastTarget => cast_target == Some(unit.id),
        SpellCondition::Any(inner) => inner
            .iter()
            .any(|filter| filter_holds(filter, caster, unit, roster, cast_target)),
        SpellCondition::All(inner) => inner
            .iter()
            .all(|filter| filter_holds(filter, caster, unit, roster, cast_target)),
        other => conditions::holds_in(other, caster, Some(unit), Some(roster)),
    }
}

/// Whether an area's filters name the cast's target (ADR 0115).
fn names_cast_target(area: &crate::area::Area) -> bool {
    use crate::spells::SpellCondition;
    fn names(filter: &SpellCondition) -> bool {
        match filter {
            SpellCondition::IsCastTarget => true,
            SpellCondition::Any(inner) | SpellCondition::All(inner) => inner.iter().any(names),
            _ => false,
        }
    }
    area.filters.iter().any(names)
}

/// The units of `area` (cast by `actor`) that may be picked: living, on
/// its side, not an untargetable enemy unless `untargetable` (ADR 0104: it
/// takes no cap place; an immune unit does, and takes nothing; a zone keeps
/// an untargetable unit's presence and slot), and passing its filters,
/// against the pre-damage state, `cast_target` being the unit its
/// `IsCastTarget` filters name (ADR 0115).
fn area_candidates(
    actor: usize,
    area: &crate::area::Area,
    pre_combat: &[Combatant],
    slots: &[Slot],
    (untargetable, cast_target): (bool, Option<usize>),
) -> Vec<crate::area::Candidate> {
    use crate::area::Candidate;
    let view = |unit: usize| UnitView {
        id: unit,
        health: pre_combat[unit].health,
        max_health: pre_combat[unit].max_health(),
        auras: &pre_combat[unit].auras,
        resources: conditions::ResourcesView::Fighter(&pre_combat[unit]),
    };
    (0..pre_combat.len())
        .filter(|&unit| {
            on_side(slots, actor, unit, area.affects)
                && pre_combat[unit].health > 0
                && (untargetable || !untargetable_enemy(slots, pre_combat, actor, unit))
                && !pre_combat[unit].untargetable_by_all()
                && area.filters.iter().all(|filter| {
                    filter_holds(filter, view(actor), view(unit), pre_combat, cast_target)
                })
        })
        .map(|unit| Candidate {
            actor: unit,
            position: pre_combat[unit].position,
            health: pre_combat[unit].health,
            max_health: pre_combat[unit].max_health(),
        })
        .collect()
}

/// Whether `unit` is an enemy of `actor` that no enemy may target (ADR
/// 0104), against the pre-damage state.
pub(crate) fn untargetable_enemy(
    slots: &[Slot],
    pre_combat: &[Combatant],
    actor: usize,
    unit: usize,
) -> bool {
    friendly(slots, actor, unit) == Some(false) && pre_combat[unit].untargetable()
}

/// Whether `unit` is on `side` as `actor` sees it (a vacant hub slot is on
/// no side).
pub(super) fn on_side(slots: &[Slot], actor: usize, unit: usize, side: crate::area::Side) -> bool {
    use crate::area::Side;
    friendly(slots, actor, unit).is_some_and(|ally| match side {
        Side::Enemies => !ally,
        Side::Allies => ally,
        Side::Both => true,
    })
}

/// The units `actor`'s `area` placed `at` picks, at most `max`, in the
/// order its effects apply (ADR 0100), in sight by the map. Untargetable
/// enemies are passed by.
pub(super) fn area_units(
    actor: usize,
    area: &crate::area::Area,
    at: &crate::area::Placement,
    max: usize,
    pre_combat: &[Combatant],
    world: (&[Slot], &Layout),
) -> Vec<usize> {
    area_presence(actor, area, at, max, pre_combat, world, false)
}

/// As [`area_units`], counting untargetable enemies too when
/// `untargetable`: a zone's presence (ADR 0104), where such a unit keeps
/// its slot and only its effects are skipped.
pub(super) fn area_presence(
    actor: usize,
    area: &crate::area::Area,
    at: &crate::area::Placement,
    max: usize,
    pre_combat: &[Combatant],
    (slots, layout): (&[Slot], &Layout),
    untargetable: bool,
) -> Vec<usize> {
    // The unit placed first is the cast's target where its filters name it
    // (ADR 0115, `cast_placement`).
    let candidates = area_candidates(actor, area, pre_combat, slots, (untargetable, at.first));
    crate::area::select_up_to(
        area,
        at,
        &candidates,
        |from, to| from == to || layout.line_of_sight(from, to),
        max,
    )
}

/// Where `prepared`'s area lies as it resolves (ADR 0100): placed at the
/// caster, the target or the ground point and aimed by the caster's facing
/// or toward the target.
pub(super) fn cast_placement(
    actor: usize,
    prepared: &PreparedCast,
    pre_combat: &[Combatant],
    anchor: Option<usize>,
) -> Option<crate::area::Placement> {
    use crate::area::{self, Aim, Centre, Placement, Shape};
    let area = prepared.spell.area.as_ref()?;
    let caster = &pre_combat[actor];
    let target = prepared.target_id.map(|target| pre_combat[target].position);
    let facing = area::facing_direction(caster.facing);
    let (centre, first) = match area.shape {
        Shape::Circle {
            centre: Centre::Target,
            ..
        }
        | Shape::Chain { .. } => (target.unwrap_or(caster.position), prepared.target_id),
        // A ground circle at the cast's point (ADR 0101); no unit first.
        Shape::Circle {
            centre: Centre::Point,
            ..
        } => (prepared.point.unwrap_or(caster.position), None),
        // Around a summon, or a relayed circle around its companion (ADR
        // 0111).
        Shape::Circle {
            centre: Centre::Summon { .. } | Centre::Caster,
            ..
        } => (
            anchor.map_or(caster.position, |unit| pre_combat[unit].position),
            None,
        ),
        _ => (caster.position, None),
    };
    // An area whose filters name the cast's target puts it first, so the
    // cap never leaves it out for nearer units (ADR 0115: Millwheel).
    let first = first.or(prepared.target_id.filter(|_| names_cast_target(area)));
    let direction = match area.shape {
        Shape::Cone {
            aim: Aim::Target, ..
        }
        | Shape::Line {
            aim: Aim::Target, ..
        } => target
            .and_then(|target| area::direction_to(caster.position, target))
            .unwrap_or(facing),
        _ => facing,
    };
    Some(Placement {
        origin: caster.position,
        centre,
        direction,
        first,
        // An area around a unit never picks that unit (ADR 0111).
        excluded: anchor,
    })
}

/// Who `prepared`'s effects reach, in the order they apply: its target,
/// or with an area (ADR 0100) every unit the area picks from the living
/// units of the side it affects that pass its filters, placed at the
/// caster or the target and aimed by the caster's facing or toward the
/// target, against the same pre-damage state as every effect of the tick.
pub(super) fn spell_targets(
    actor: usize,
    prepared: &PreparedCast,
    pre_combat: &[Combatant],
    world: (&[Slot], &Layout),
    anchor: Option<usize>,
) -> Vec<usize> {
    let (Some(area), Some(at)) = (
        prepared.spell.area.as_ref(),
        cast_placement(actor, prepared, pre_combat, anchor),
    ) else {
        return prepared.target_id.into_iter().collect();
    };
    area_units(
        actor,
        area,
        &at,
        usize::from(area.max_targets),
        pre_combat,
        world,
    )
}

/// The telegraph or zone `prepared`'s area leaves when it lands (ADR
/// 0102), its place fixed now: a circle's centre (the caster, the target
/// or the ground point), a cone's or line's apex at the caster and its aim
/// as a binary angle. `None` for an area that acts once and is gone.
pub(super) fn landed_area(
    actor: usize,
    prepared: &PreparedCast,
    pre_combat: &[Combatant],
    anchor: Option<usize>,
) -> Option<GroundArea> {
    use crate::area::{Aim, Shape};
    use crate::zones::Stage;
    let area = prepared.spell.area.as_ref().filter(|area| area.lingers())?;
    let at = cast_placement(actor, prepared, pre_combat, anchor)?;
    let caster = &pre_combat[actor];
    let aim = match area.shape {
        Shape::Cone { aim, .. } | Shape::Line { aim, .. } => match aim {
            Aim::Facing => caster.facing,
            Aim::Target => prepared
                .target_id
                .map(|target| pre_combat[target].position)
                .filter(|&target| target != caster.position)
                .map_or(caster.facing, |target| {
                    // Facing θ looks along (−sin θ, −cos θ).
                    binary_atan2(
                        i64::from(caster.position.x) - i64::from(target.x),
                        i64::from(caster.position.z) - i64::from(target.z),
                    )
                }),
        },
        _ => 0,
    };
    let centre = match area.shape {
        Shape::Circle { .. } => at.centre,
        _ => at.origin,
    };
    let (stage, remaining_ticks) = match (area.delay_ticks, &area.zone) {
        (0, Some(zone)) => (Stage::Zone, zone.duration_ticks),
        (delay, _) => (Stage::Telegraph, delay),
    };
    Some(GroundArea {
        spell: prepared.spell.id,
        centre,
        aim,
        stage,
        remaining_ticks,
        holders: 0,
        entered: 0,
        // It follows the unit it is centred on (ADR 0111).
        anchor,
    })
}

/// Validates target geometry for cast starts, checking present-tick `pre_combat`
/// first and falling back to at most two bounded server-recorded target
/// positions (`clamped` and `clamped - 1` ticks ago, matching a client's
/// `[floor(view_tick), ceil(view_tick)]` interpolation bracket).
///
/// Both range and line of sight must hold simultaneously at the same historical
/// tick from the caster's present authoritative position; target health/liveness
/// and team identity always stay strictly present-tick.
#[allow(clippy::too_many_arguments)]
pub(super) fn target_context_with_lag_comp<'a>(
    fighters: &'a [Combatant],
    slots: &[Slot],
    history: &PositionHistory,
    layout: &Layout,
    actor: usize,
    target: usize,
    (spell_range, must_face): (u16, bool),
    rewind_ticks: u8,
) -> Option<TargetContext<'a>> {
    let present = target_context(fighters, slots, layout, actor, target)?;
    if rewind_ticks == 0 || actor == target || present.health == 0 {
        return Some(present);
    }
    let range_sq = u64::from(spell_range).pow(2);
    if present.distance_squared <= range_sq
        && present.has_line_of_sight
        && (present.faced || !must_face)
    {
        return Some(present);
    }
    let attacker = fighters[actor].position;
    let clamped = rewind_ticks.min(MAX_LAG_COMP_TICKS);
    let candidates = if clamped > 1 {
        [Some(clamped), Some(clamped - 1)]
    } else {
        [Some(clamped), None]
    };
    for ticks_ago in candidates.into_iter().flatten() {
        let Some(hist_pos) = history.position(ticks_ago, target) else {
            continue;
        };
        let dist_sq = attacker.distance_squared(hist_pos) as u64;
        let faced = faces(&fighters[actor], hist_pos);
        if dist_sq <= range_sq && layout.line_of_sight(attacker, hist_pos) && (faced || !must_face)
        {
            return Some(TargetContext {
                distance_squared: dist_sq,
                has_line_of_sight: true,
                faced,
                ..present
            });
        }
    }
    Some(present)
}

/// Whether `actor` stands behind `target` (ADR 0112): in its rear half by
/// where both stood and where it faced as the tick began. Never itself.
pub(super) fn behind_target(pre_combat: &[Combatant], actor: usize, target: usize) -> bool {
    actor != target
        && match (pre_combat.get(actor), pre_combat.get(target)) {
            (Some(me), Some(them)) => crate::area::behind(them.position, them.facing, me.position),
            _ => false,
        }
}

/// Whether `unit` is hidden from `observer` (ADR 0112): an enemy of it,
/// stealthed and farther than its detection radius.
pub(super) fn hidden_from(
    slots: &[Slot],
    fighters: &[Combatant],
    observer: usize,
    unit: usize,
) -> bool {
    friendly(slots, observer, unit) == Some(false)
        && match (fighters.get(observer), fighters.get(unit)) {
            (Some(observer), Some(unit)) => crate::stealth::hidden_from(observer, unit),
            _ => false,
        }
}

/// Drops every enemy's aim at `unit` as it enters stealth (ADR 0112),
/// near or far: their engagements with it, and their summons' focus on it
/// and orders to attack or hold it. Their casts at it fail as they would
/// complete (`stealth::veiled_since`).
pub(super) fn drop_enemy_aims(fighters: &mut [Combatant], slots: &[Slot], unit: usize) {
    for (other, fighter) in fighters.iter_mut().enumerate() {
        if friendly(slots, other, unit) != Some(false) {
            continue;
        }
        if fighter.engaged.is_some_and(|engaged| engaged.actor == unit) {
            fighter.engaged = None;
        }
        if let Some(state) = &mut fighter.unit {
            if state.focus == Some(unit) {
                state.focus = None;
            }
            // A mirror keeps the unit it repeats blows on (ADR 0111).
            if state.kind.unit().mirror.is_none()
                && matches!(
                    state.order,
                    crate::summons::Order::Attack { target } | crate::summons::Order::Hold { target }
                        if target == unit
                )
            {
                state.order = crate::summons::Order::Free;
                state.order_until = 0;
                state.swing_percent = 0;
            }
        }
    }
}

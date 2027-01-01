//! What the tick's casts queue ([`Outcome`], [`Queued`]) and how each spell
//! effect is put there, against the state before the tick's damage.

use super::*;

/// What one tick's combat reads: the state before any damage, the world,
/// the rolls, and who is still casting after 4a.
#[derive(Clone, Copy)]
pub(super) struct Before<'a> {
    pub(super) pre_combat: &'a [Combatant],
    pub(super) slots: &'a [Slot],
    pub(super) layout: &'a Layout,
    pub(super) rolls: Rolls,
    pub(super) still_casting: &'a [bool; MAX_ROSTER],
    /// The centre of the area the effects come from (ADR 0106: what a
    /// knockback or pull `Centre` means), if any.
    pub(super) anchor: Option<Position>,
    /// What the finisher being resolved spent (ADR 0108); 0 otherwise.
    pub(super) spent: u32,
    /// How many summons the cast being resolved consumed (ADR 0110); 0
    /// otherwise.
    pub(super) consumed: u32,
    /// Whether the cast being resolved is an ambush (ADR 0112): its damage
    /// gains its caster's `AmbushDamage`.
    pub(super) ambush: bool,
    /// A splash's share (ADR 0114): only its damage effects act, at this
    /// percent of their amounts; 0 for no splash.
    pub(super) percent: u32,
    /// The amount of the event that fired the proc being resolved (ADR
    /// 0114: what a `Trigger` shield takes its share of); 0 otherwise.
    pub(super) trigger: u32,
    /// Whether a proc fired the effects being resolved (ADR 0114): its
    /// spell's modifiers do not change them.
    pub(super) fired: bool,
    /// The unit the cast being resolved names (ADR 0115 as amended: what a
    /// `Conditional`'s `IsCastTarget` tests); `None` for effects no cast
    /// at a unit resolves (zones, telegraphs, channels, procs).
    pub(super) cast_target: Option<usize>,
    /// How long the timed cast being resolved took, ticks (0 for an
    /// instant one): a `consume` modifier younger than it landed mid-cast,
    /// so it neither empowers the cast nor is spent by it (the user's
    /// report of 2026-12-21: Arterial Surge and a Vein Hook under way).
    pub(super) cast_ticks: u32,
}

/// What one tick's combat queues to apply together in 4c, and its events.
/// Hits are only events until 4c drains shields and sums what reaches
/// health (ADR 0103).
pub(super) struct Outcome<'a> {
    pub(super) queued: &'a mut Queued,
    pub(super) heals: &'a mut Vec<QueuedHeal>,
    pub(super) interrupts: &'a mut [Option<Interrupter>; MAX_ROSTER],
    pub(super) applications: &'a mut Vec<(usize, Aura)>,
    pub(super) events: &'a mut Vec<ArenaEvent>,
}

/// A heal one tick's effects queued for 4c (ADR 0103): `actor`'s `amount`
/// on `target`, its healer's healing-done percent `done` (its receivers'
/// healing-taken apply as it lands). Healing past full on the target
/// flows across its bond, and with `echoes` the healer's echoing links copy
/// it (ADR 0113); a leech's heal does not echo.
#[derive(Clone, Copy, Debug)]
pub(super) struct QueuedHeal {
    pub(super) actor: usize,
    pub(super) target: usize,
    pub(super) amount: u32,
    pub(super) done: i32,
    pub(super) source: Source,
    pub(super) echoes: bool,
    /// It struck critically (ADR 0168): `amount` already holds that.
    pub(super) critical: bool,
}

/// The rest of what one tick's effects queue for 4c (ADR 0103), each in the
/// order queued.
#[derive(Default)]
pub(super) struct Queued {
    /// `(actor, spell, leaf, target)`: a `Purge` or a `BreakShields`
    /// (`spell`'s leaf number `leaf`) to land on the target (ADR 0105), in
    /// the order queued: a break before a purge of the same spell leaves
    /// the purge no shield to take.
    pub(super) purges: Vec<(usize, SpellId, usize, usize)>,
    /// `(target, caster, spell)`: the caster's auras of `spell` on the
    /// target to start over.
    pub(super) refreshes: Vec<(usize, usize, SpellId)>,
    /// `(unit, resource, amount)`: a resource to gain.
    pub(super) gains: Vec<(usize, crate::classes::Resource, u32)>,
    /// `(actor, target, spell)`: a weapon effect that struck (ADR 0108).
    pub(super) blows: Vec<crate::resources::Blow>,
    /// `(actor, spell, target, what)`: crowd control, slows or damage over
    /// time to take off the target (ADR 0104), or a cleanse's harmful
    /// auras (ADR 0105).
    pub(super) cleanses: Vec<(usize, SpellId, usize, Removal)>,
    /// Knockbacks, pulls, the caster's own moves, teleports and swaps
    /// (ADR 0106), applied in this order after this tick's auras.
    pub(super) moves: Vec<QueuedMove>,
    /// Summons to raise (ADR 0110), after this tick's moves.
    pub(super) summons: Vec<QueuedSummon>,
    /// Orders to give summons (ADR 0110), after they rise.
    pub(super) commands: Vec<QueuedCommand>,
    /// Summons an area spends as it acts (ADR 0111: the unit a telegraph
    /// around a summon was centred on), with those the casts spent.
    pub(super) consumed: Vec<usize>,
    /// `(actor, target, spell, mode)`: health swaps (ADR 0113), after this
    /// tick's damage and healing.
    pub(super) swaps: Vec<(usize, usize, SpellId, crate::data::SwapMode)>,
    /// `(unit, spell, leaf)`: a `ReduceCooldown` (`spell`'s leaf number
    /// `leaf`) on the unit's cooldowns (ADR 0114), after this tick's
    /// auras.
    pub(super) cooldowns: Vec<(usize, SpellId, usize)>,
    /// The damage categories (as bits) of each `Hit` this tick sent, in
    /// event order (ADR 0114: a proc's category filter reads the blow's
    /// own leaf).
    pub(super) hit_categories: Vec<u16>,
    /// `(actor, target, spell, effects)`: the actor's auras of `spell` a
    /// consume takes off the target (ADR 0116), after this tick's auras;
    /// `effects` the bits of the effects it counted.
    pub(super) consumes: Vec<(usize, usize, SpellId, u64)>,
    /// Anchors this tick's casts open, flare or use up (ADR 0117), landed
    /// in 4z after the anchor step.
    pub(super) anchors: Vec<anchor_step::Queued>,
    /// Walls this tick's casts raised and the blows on those standing (ADR
    /// 0232), landed after the swings.
    pub(super) walls: Vec<(usize, crate::walls::Wall)>,
    pub(super) wall_blows: Vec<wall_step::WallBlow>,
    /// `(owner, anchor as the tick began)` for each anchor a cast this tick
    /// found and used (ADR 0117): it serves no later cast this tick.
    pub(super) taken_anchors: Vec<(usize, crate::anchors::Anchor)>,
}

/// A move one tick's effects queued (ADR 0106): `actor`'s `spell` moves
/// `unit` (the caster itself for its own moves and swaps).
#[derive(Clone, Copy, Debug)]
pub(super) struct QueuedMove {
    pub(super) actor: usize,
    pub(super) spell: SpellId,
    pub(super) unit: usize,
    pub(super) what: Moving,
}

/// What a removal effect takes off its target (ADR 0104, ADR 0105).
#[derive(Clone, Copy, Debug)]
pub(super) enum Removal {
    /// Crowd control of the kinds in `controls` (a [`crate::auras::Controls`]
    /// set), and slows with `slows`.
    Controls {
        controls: crate::auras::Controls,
        slows: bool,
    },
    /// Damage over time, all or one category's.
    Periodic(Option<crate::spells::DamageCategory>),
    /// A `Cleanse` effect (ADR 0105): its rule, and its leaf number among
    /// its spell's leaves (its `on_each` effects follow it).
    Dispel {
        rule: crate::dispel::CleanseRule,
        leaf: usize,
    },
}

impl Removal {
    /// Whether it takes `aura` off (a `Dispel` picks with its own rule).
    pub(super) fn takes(self, aura: &Aura) -> bool {
        let Some(spec) = aura.spec() else {
            return false;
        };
        match (self, spec.effect) {
            (Self::Controls { controls, .. }, AuraEffect::Control(control)) => {
                controls.has(control)
            }
            (Self::Controls { slows, .. }, AuraEffect::MovementSpeed(change)) => {
                slows && change < 0
            }
            (Self::Dispel { rule, .. }, _) => rule.takes(aura),
            (Self::Periodic(category), AuraEffect::DamageOverTime { .. }) => {
                category.is_none_or(|category| {
                    aura.spell
                        .spell()
                        .leaves()
                        .get(usize::from(aura.effect))
                        .is_some_and(|effect| {
                            matches!(effect, SpellEffect::DamageOverTime { categories, .. }
                                if categories.contains(&category))
                        })
                })
            }
            _ => false,
        }
    }
}

/// Whether `unit` refuses `caster`'s aura `spec` (ADR 0104): an enemy's
/// harmful aura its immunity refuses, by the state before this tick's
/// damage.
pub(super) fn refuses_aura(
    before: Before,
    caster: usize,
    unit: usize,
    spec: crate::auras::AuraSpec,
) -> bool {
    friendly(before.slots, caster, unit) == Some(false)
        && before.pre_combat[unit].auras.immunity().refuses(spec)
}

/// Whether `unit` refuses every harmful effect from `actor` (ADR 0104):
/// `actor` is an enemy and `unit` is immune to harmful effects.
fn refuses_harm(before: Before, actor: usize, unit: usize) -> bool {
    friendly(before.slots, actor, unit) == Some(false)
        && before.pre_combat[unit].auras.immunity().harmful
}

/// Queues what `actor`'s resolved cast does (ADR 0064, ADR 0098) to each
/// unit it reaches ([`spell_targets`]: its target, or each unit its area
/// picks, ADR 0100). A telegraphed or zone area (ADR 0102) is also put
/// down in `placed`; a telegraphed one does nothing more until its delay
/// ends.
pub(super) fn queue_spell_effects(
    actor: usize,
    prepared: &PreparedCast,
    before: Before,
    out: &mut Outcome,
    placed: &mut Vec<(usize, GroundArea)>,
) {
    // The caster's own move (ADR 0106) acts once, whoever the area picks,
    // and before a telegraph waits: a leap lands under its marker.
    if let Some(effect) = prepared.spell.caster_move() {
        queue_caster_move(actor, prepared, effect, before, out);
    }
    // An anchor it opens (ADR 0117), once per cast, whoever its area
    // picks.
    if let Some(&SpellEffect::OpenAnchor { kind, at }) = prepared
        .spell
        .effects
        .iter()
        .find(|effect| matches!(effect, SpellEffect::OpenAnchor { .. }))
    {
        use crate::anchors::AnchorAt;
        let place = match at {
            AnchorAt::Point => prepared.point,
            AnchorAt::Caster => Some(before.pre_combat[actor].position),
            AnchorAt::Target => prepared
                .target_id
                .map(|target| before.pre_combat[target].position),
        };
        if let Some(at) = place {
            out.queued.anchors.push(anchor_step::Queued::Open {
                owner: actor,
                spell: prepared.spell.id,
                kind,
                at,
            });
        }
    }
    // A wall it raises (ADR 0232), once per cast.
    if crate::walls::rule_of(prepared.spell.id).is_some()
        && let Some(point) = prepared.point
    {
        wall_step::raise(
            actor,
            prepared.spell.id,
            (point, prepared.turn),
            before,
            out,
        );
    }
    // An area around the caster's anchors (ADR 0117) acts around each it
    // finds, or with a delay makes them flare; nothing else of it acts.
    if let Some(area) = prepared.spell.area.as_ref()
        && area.around_anchors()
    {
        let spell = prepared.spell.id;
        let mine = &before.pre_combat[actor].anchors;
        let found: Vec<crate::anchors::Anchor> = found_anchors(
            before.pre_combat,
            actor,
            spell,
            prepared.target_id,
            &out.queued.taken_anchors,
        )
        .into_iter()
        .map(|index| mine[index])
        .collect();
        // Each serves one cast this tick.
        out.queued
            .taken_anchors
            .extend(found.iter().map(|&anchor| (actor, anchor)));
        let consume = prepared.spell.anchor.is_some_and(|rule| rule.consume);
        if area.delay_ticks > 0 {
            for &anchor in &found {
                out.queued.anchors.push(anchor_step::Queued::Flare {
                    owner: actor,
                    spell,
                    anchor,
                });
            }
            return;
        }
        let centres: Vec<Position> = found.iter().map(|anchor| anchor.centre).collect();
        anchor_step::act_around(
            actor,
            spell,
            &prepared.spell.effects,
            &centres,
            Before {
                spent: prepared.spent,
                consumed: prepared.consumed,
                ..before
            },
            out,
        );
        if consume {
            for anchor in found {
                out.queued.anchors.push(anchor_step::Queued::Consume {
                    owner: actor,
                    spell,
                    anchor,
                });
            }
        }
        return;
    }
    // The unit its area is centred on, if any (ADR 0111).
    let unit = area_anchor(
        before.pre_combat,
        actor,
        prepared.spell.id,
        prepared.target_id,
    );
    // A knockback or pull `Centre` is the area's.
    let before = Before {
        anchor: cast_placement(actor, prepared, before.pre_combat, unit).map(|at| at.centre),
        spent: prepared.spent,
        consumed: prepared.consumed,
        cast_target: prepared.target_id,
        ..before
    };
    if let Some(area) = landed_area(actor, prepared, before.pre_combat, unit) {
        placed.push((actor, area));
        if area.stage == crate::zones::Stage::Telegraph {
            return;
        }
    }
    let spell = prepared.spell.id;
    // Its area strikes the enemy walls it reaches (ADR 0232).
    if let (Some(area), Some(at)) = (
        prepared.spell.area.as_ref(),
        cast_placement(actor, prepared, before.pre_combat, unit),
    ) {
        wall_step::strike_area(
            actor,
            (spell, area),
            (&prepared.spell.effects, 0),
            &[at],
            before,
            out,
        );
    }
    let first_summon = out.queued.summons.len();
    let mut reached = spell_targets(
        actor,
        prepared,
        before.pre_combat,
        (before.slots, before.layout),
        unit,
    );
    // A spell that shares (ADR 0110) does to the caster's living summons
    // what it does to the caster.
    if let Some(uses) = prepared.spell.summons
        && uses.share
        && reached.contains(&actor)
    {
        reached.extend((0..before.pre_combat.len()).filter(|&unit| {
            let fighter = &before.pre_combat[unit];
            fighter.health > 0
                && fighter
                    .unit
                    .is_some_and(|state| state.owner == actor && state.kind == uses.summon)
        }));
    }
    for target in reached {
        queue_effects_on(
            actor,
            spell,
            (&prepared.spell.effects, 0),
            target,
            Source::Spell(spell),
            before,
            out,
        );
    }
    // A splash of a single-target cast at an enemy (ADR 0114).
    if prepared.spell.area.is_none()
        && let Some(target) = prepared.target_id
    {
        proc_step::queue_splash(actor, spell, &prepared.spell.effects, target, before, out);
        queue_zone_share(actor, prepared, target, before, out);
        queue_spent_hits(actor, prepared, target, before, out);
    }
    // An area summon's minimum (ADR 0110: Reaper's Crescent's two), the
    // extras beside the first unit picked.
    let raised = &mut out.queued.summons[first_summon..];
    if let Some(first) = raised.first() {
        let total: u32 = raised
            .iter()
            .filter(|queued| queued.kind == first.kind)
            .map(|queued| queued.count)
            .sum();
        let missing = first.min_total.saturating_sub(total);
        raised[0].count += missing;
    }
}

/// `zone_share` (ADR 0231): `actor`'s cast at an enemy in its own zone
/// repeats its damage, at the share, on the others holding a place in that
/// zone, nearest to the target first. In two such zones each reaches once.
fn queue_zone_share(
    actor: usize,
    prepared: &PreparedCast,
    target: usize,
    before: Before,
    out: &mut Outcome,
) {
    let pre = before.pre_combat;
    let Some(share) = prepared.spell.zone_share else {
        return;
    };
    if friendly(before.slots, actor, target) != Some(false) {
        return;
    }
    let at = pre[target].position;
    let mut near: Vec<(u64, usize)> = (0..pre.len())
        .filter(|&unit| {
            unit != target
                && pre[unit].health > 0
                && friendly(before.slots, actor, unit) == Some(false)
                && !pre[unit].untargetable()
                && pre[actor]
                    .areas
                    .iter()
                    .any(|area| area.spell == share.zone && area.holds(target) && area.holds(unit))
        })
        .map(|unit| (at.distance_squared(pre[unit].position).unsigned_abs(), unit))
        .collect();
    near.sort_unstable();
    for (_, unit) in near.into_iter().take(usize::from(share.max_targets)) {
        queue_effects_on(
            actor,
            prepared.spell.id,
            (&prepared.spell.effects, 0),
            unit,
            Source::Spell(prepared.spell.id),
            Before {
                percent: share.percent,
                ..before
            },
            out,
        );
    }
}

/// `on_spent` (ADR 0231): what `actor`'s cast at the enemy `target` paid of
/// a resource hits it once more for each of `actor`'s auras on it that
/// answers that resource, as a blow of the aura's ability.
fn queue_spent_hits(
    actor: usize,
    prepared: &PreparedCast,
    target: usize,
    before: Before,
    out: &mut Outcome,
) {
    if friendly(before.slots, actor, target) != Some(false) {
        return;
    }
    let mut answered = Vec::new();
    for aura in before.pre_combat[target].auras.iter() {
        if aura.caster != actor || answered.contains(&aura.spell) {
            continue;
        }
        let Some(rule) = &aura.spell.spell().on_spent else {
            continue;
        };
        answered.push(aura.spell);
        let costs = prepared
            .spell
            .resource_costs
            .iter()
            .filter(|cost| cost.resource == rule.resource)
            .fold(0u32, |sum, cost| sum.saturating_add(cost.amount));
        let all = match prepared.spell.spend_all {
            Some((resource, _)) if resource == rule.resource => prepared.spent,
            _ => 0,
        };
        let points = costs.saturating_add(all);
        if points == 0 {
            continue;
        }
        queue_effects_on(
            actor,
            aura.spell,
            // Past its own effects, so it rolls apart from them.
            (&rule.effects, crate::auras::MAX_SPELL_EFFECTS),
            target,
            Source::Spell(aura.spell),
            Before {
                percent: points.saturating_mul(100),
                spent: 0,
                ambush: false,
                fired: true,
                ..before
            },
            out,
        );
    }
}

/// Queues one tick of `actor`'s channel (ADR 0115): its effects for a
/// pulse, then when `complete` its `on_complete` effects, on the units its
/// area picks now (placed around the caster where it stands, or where it
/// stood as the channel began, the cast's point, when its pulses do not
/// follow) or on its target alone without an area, against the same
/// pre-damage state as every effect of the tick.
pub(super) fn queue_channel_effects(
    actor: usize,
    prepared: &PreparedCast,
    (pulse, complete): (bool, bool),
    before: Before,
    out: &mut Outcome,
) {
    use crate::area::{Centre, Shape};
    let Some(channel) = prepared.spell.id.spell().channel.as_ref() else {
        return;
    };
    let mut placed = prepared.clone();
    if !channel.follow
        && let Some(area) = placed.spell.area.as_mut()
        && let Shape::Circle { centre, .. } = &mut area.shape
    {
        *centre = Centre::Point;
    }
    let before = Before {
        anchor: cast_placement(actor, &placed, before.pre_combat, None).map(|at| at.centre),
        ..before
    };
    let spell = placed.spell.id;
    let reached = spell_targets(
        actor,
        &placed,
        before.pre_combat,
        (before.slots, before.layout),
        None,
    );
    if pulse {
        if let (Some(area), Some(at)) = (
            placed.spell.area.as_ref(),
            cast_placement(actor, &placed, before.pre_combat, None),
        ) {
            wall_step::strike_area(
                actor,
                (spell, area),
                (&placed.spell.effects, 0),
                &[at],
                before,
                out,
            );
        }
        for &target in &reached {
            queue_effects_on(
                actor,
                spell,
                (&placed.spell.effects, 0),
                target,
                Source::Spell(spell),
                before,
                out,
            );
        }
    }
    if complete {
        let first = placed.spell.completion_leaf();
        for &target in &reached {
            queue_effects_on(
                actor,
                spell,
                (&channel.on_complete, first),
                target,
                Source::Spell(spell),
                before,
                out,
            );
        }
    }
}

/// Queues `effects` of `actor`'s `spell` (numbered from `first_leaf` among
/// its leaves) on `target`: every effect in order, each `Conditional`
/// deciding its branch for that unit against the pre-damage state, auras
/// queued to land in 4c, and damage after count scaling, the caster's
/// passives, auras, and critical strikes and resilience when the data
/// enables them. Hits and heals carry `source`.
pub(super) fn queue_effects_on(
    actor: usize,
    spell: SpellId,
    (effects, first_leaf): (&[SpellEffect], usize),
    target: usize,
    source: Source,
    before: Before,
    out: &mut Outcome,
) {
    let pre_combat = before.pre_combat;
    let caster = &pre_combat[actor];
    let view = |unit: usize| UnitView {
        id: unit,
        health: pre_combat[unit].health,
        max_health: pre_combat[unit].max_health(),
        auras: &pre_combat[unit].auras,
        resources: conditions::ResourcesView::Fighter(&pre_combat[unit]),
    };
    let bearer = &pre_combat[target];
    // Resolve the leaves to apply, each with its aura index.
    let mut resolved: Vec<(usize, &SpellEffect)> = Vec::new();
    let mut leaf = first_leaf;
    for effect in effects {
        match effect {
            SpellEffect::Conditional {
                condition,
                effects,
                otherwise,
            } => {
                // `Empowered` reads the spell being resolved (ADR 0114),
                // `IsCastTarget` the unit its cast names (ADR 0115, amended).
                let holds = if matches!(condition, crate::spells::SpellCondition::Empowered) {
                    crate::procs::empowered_through(&caster.auras, spell, before.cast_ticks)
                } else if matches!(condition, crate::spells::SpellCondition::IsCastTarget) {
                    before.cast_target == Some(target)
                } else if let crate::spells::SpellCondition::CastTargetHasAura(aura) = condition {
                    before.cast_target.is_some_and(|named| {
                        conditions::has_aura(&pre_combat[named].auras, *aura, Some(actor))
                    })
                } else {
                    conditions::holds_in(
                        condition,
                        view(actor),
                        Some(view(target)),
                        Some(pre_combat),
                    )
                };
                let first = leaf;
                let second = leaf + effects.len();
                let (start, taken) = if holds {
                    (first, effects)
                } else {
                    (second, otherwise)
                };
                resolved.extend(taken.iter().enumerate().map(|(i, e)| (start + i, e)));
                leaf = second + otherwise.len();
            }
            other => {
                resolved.push((leaf, other));
                // A shield's trigger effects follow it (ADR 0103).
                leaf += other.with_triggers().len();
            }
        }
    }
    let scaled = |amount: u32, scale: &Option<crate::spells::AmountScale>| {
        scale.as_ref().map_or(amount, |scale| {
            scale.amount(
                amount,
                conditions::count_own_auras(&bearer.auras, &scale.auras, actor),
            )
        })
    };
    let def = spell.spell();
    // The caster's modifiers of this spell change its direct amounts (ADR
    // 0114), and a splash deals its share; neither reaches what a proc
    // fires (its source is no cast of the spell).
    let modified = if !before.fired && matches!(source, Source::Spell(of) if of == spell) {
        crate::procs::amount_percent(&caster.auras, spell, before.cast_ticks)
    } else {
        0
    };
    for (index, effect) in resolved {
        let leaf = def.leaf(index);
        // What a finisher adds for what it spent (ADR 0108).
        let bonus = leaf.per_spent.saturating_mul(before.spent);
        // A splash copy deals only damage (ADR 0114).
        if before.percent > 0 && !matches!(effect, SpellEffect::Damage { .. }) {
            continue;
        }
        // A stance cast again comes off (ADR 0231).
        if matches!(effect, SpellEffect::Stance { .. })
            && conditions::has_aura(&bearer.auras, spell, Some(actor))
        {
            out.queued
                .consumes
                .push((actor, target, spell, 1u64 << (index % 64)));
            continue;
        }
        if let Some(duration) = effect.aura_duration() {
            // A shield holds its amount, scaled against the state before
            // this tick's damage (ADR 0103); its cap applies as it lands.
            // A finisher's damage over time holds its pulse, and its
            // crowd control lasts longer (ADR 0108).
            let mut duration = duration;
            let amount = match effect {
                SpellEffect::Shield { amount, scale, .. } => {
                    let bonus = scale.map_or(0, |scale| {
                        // `PerSummon` counts the summons the cast consumed
                        // (ADR 0110).
                        scale.bonus(
                            (caster.health, caster.max_health()),
                            bearer.max_health(),
                            before.consumed,
                            before.trigger,
                        )
                    });
                    let modified =
                        modified.saturating_add(crate::levels::shield_percent(&caster.auras));
                    crate::procs::scaled(amount.saturating_add(bonus), modified)
                        .min(crate::data::MAX_AMOUNT)
                }
                // An ambush's damage over time holds its pulse raised by
                // the caster's ambush bonus (ADR 0112, the user's decision
                // 1 for the Nightblade: every Veil-breaking ability deals
                // more, Hollow Rend's wound too).
                SpellEffect::DamageOverTime { .. } if leaf.per_spent > 0 || before.ambush => {
                    let base = crate::auras::aura_spec(spell, index as u8).map_or(0, |spec| {
                        match spec.effect {
                            AuraEffect::DamageOverTime { per_pulse, .. } => per_pulse,
                            _ => 0,
                        }
                    });
                    let pulse = base.saturating_add(bonus);
                    let pulse = if before.ambush {
                        crate::auras::rated(pulse, caster.class_kit().ambush_percent as i32)
                    } else {
                        pulse
                    };
                    pulse.min(crate::data::MAX_AMOUNT)
                }
                SpellEffect::CrowdControl { .. } if leaf.has_steps() => {
                    duration = duration.saturating_add(leaf.step_ticks(before.spent)).min(
                        crate::auras::aura_spec(spell, index as u8)
                            .map_or(duration, |spec| spec.longest_ticks),
                    );
                    0
                }
                // Stealth drawn in combat lasts its combat time (ADR
                // 0112), and holds the time it was put on with.
                SpellEffect::Stealth { combat_ticks, .. } => {
                    if caster.tempo.in_combat() {
                        duration = (*combat_ticks).min(duration);
                    }
                    duration
                }
                _ => 0,
            };
            // Lands in 4c, after this tick's damage (ADR 0064).
            out.applications.push((
                target,
                Aura {
                    spell,
                    effect: index as u8,
                    caster: actor,
                    remaining_ticks: duration,
                    amount,
                },
            ));
            // A guard's mark lands with its order (below).
            if !matches!(effect, SpellEffect::CommandSummons { .. }) {
                continue;
            }
        }
        match effect {
            SpellEffect::Damage {
                amount,
                categories,
                scale,
            } => {
                // An immune target or a parry facing a weapon blow takes
                // nothing (ADR 0104); an effect in a school of its own
                // that is not physical is no weapon blow (ADR 0107); an
                // ambush of a class whose ambushes go unparried is parried
                // by none (`AmbushUnparried`).
                let parriable = leaf.weapon
                    && !(before.ambush && before.pre_combat[actor].class_kit().ambush_unparried);
                if let Some(event) = blow_outcome(before, (actor, target), categories, parriable)
                    .event(actor, target, source)
                {
                    out.events.push(event);
                    continue;
                }
                // Passives join the damage-done auras that count this blow,
                // the total clamped to `modifier_limits` (ADR 0098, ADR
                // 0103); then crits and resilience. 4c drains shields and
                // caps what reaches health.
                // An ambush deals its caster's ambush bonus more (ADR 0112).
                let ambush = if before.ambush {
                    caster.class_kit().ambush_percent as i32
                } else {
                    0
                };
                // Links and guards move part of it (ADR 0113).
                let (dealt, damage) = land_blow(
                    pre_combat,
                    before.rolls.tick,
                    Landing {
                        dealer: actor,
                        taker: target,
                        spell: Some(spell),
                        extra: ambush,
                        settled: 0,
                        categories,
                        amount: {
                            let amount = crate::procs::scaled(
                                scaled(*amount, scale).saturating_add(bonus),
                                modified,
                            );
                            match before.percent {
                                0 => amount,
                                share => crate::links::percent_of(amount, share),
                            }
                        },
                        source,
                        roll: Some(Roll::Spell(before.rolls, spell, index)),
                        spare: None,
                        modified: false,
                        zero_hits: true,
                    },
                    out.events,
                    &mut out.queued.hit_categories,
                );
                // Leech (ADR 0113, M54): the caster heals for a share of
                // what the blow dealt after reductions.
                if leaf.leech_percent > 0 {
                    let leech = crate::links::percent_of(dealt, leaf.leech_percent);
                    if leech > 0 {
                        out.heals.push(QueuedHeal {
                            actor,
                            target: actor,
                            amount: leech,
                            done: healing_done(pre_combat, actor),
                            source,
                            echoes: false,
                            critical: false,
                        });
                    }
                }
                // The caster's mirrors standing by the target repeat a
                // mirrored ability's blow at their share, as their own
                // damage categories (ADR 0111, M42, amended: Umbral
                // Double's Shadow copies), which an immunity may refuse.
                // An area's copy is on the unit its cast names only
                // (Twilight Reel's main target, the user's decision 4).
                let named = before.cast_target.is_none_or(|named| named == target);
                for (mirror, share, copied) in
                    mirrors_of(pre_combat, actor, target, spell).filter(|_| named)
                {
                    let copy = (u64::from(damage) * u64::from(share) / 100) as u32;
                    if copy > 0 && bearer.auras.immunity().refuses_damage(copied) {
                        out.events.push(ArenaEvent::Immune {
                            actor: mirror,
                            target,
                            source,
                        });
                    } else if copy > 0 {
                        land_blow(
                            pre_combat,
                            before.rolls.tick,
                            Landing {
                                dealer: mirror,
                                taker: target,
                                spell: Some(spell),
                                extra: 0,
                                settled: 0,
                                categories: copied,
                                amount: copy,
                                source,
                                roll: None,
                                spare: None,
                                modified: true,
                                zero_hits: false,
                            },
                            out.events,
                            &mut out.queued.hit_categories,
                        );
                    }
                }
                // A weapon effect that landed is a weapon blow (ADR 0108).
                if leaf.weapon {
                    out.queued.blows.push((actor, target, spell));
                }
            }
            SpellEffect::Heal { amount, scale } => {
                // A direct heal strikes critically by its healer's build
                // (ADR 0168), itself healed or another.
                let rules = crate::data::CombatData::embedded().rules();
                let (amount, critical) = before.rolls.heal(
                    rules,
                    crate::procs::scaled(scaled(*amount, scale).saturating_add(bonus), modified),
                    (actor, target),
                    spell,
                    index,
                    caster.stats.crit_permille(rules),
                );
                out.heals.push(QueuedHeal {
                    actor,
                    target,
                    amount,
                    done: healing_done(pre_combat, actor),
                    source,
                    echoes: true,
                    critical,
                });
            }
            // An enemy immune to harmful effects refuses an interrupt of its
            // cast or a strip, and an enemy's refresh does nothing to it
            // (ADR 0104); one immune to interrupts, only those (ADR 0231).
            SpellEffect::Interrupt { .. }
                if before.still_casting[target]
                    && friendly(before.slots, actor, target) == Some(false)
                    && before.pre_combat[target]
                        .auras
                        .immunity()
                        .refuses_interrupts() =>
            {
                out.events.push(ArenaEvent::Immune {
                    actor,
                    target,
                    source,
                });
            }
            SpellEffect::Purge { .. } | SpellEffect::BreakShields
                if refuses_harm(before, actor, target) =>
            {
                out.events.push(ArenaEvent::Immune {
                    actor,
                    target,
                    source,
                });
            }
            SpellEffect::RefreshAura { .. } if refuses_harm(before, actor, target) => {}
            SpellEffect::Interrupt { lockout_ticks } if before.still_casting[target] => {
                let lockout_ticks = *lockout_ticks;
                // The first interrupter is credited; the longest lockout
                // holds.
                match &mut out.interrupts[target] {
                    Some(existing) => {
                        existing.lockout_ticks = existing.lockout_ticks.max(lockout_ticks);
                    }
                    slot @ None => {
                        *slot = Some(Interrupter {
                            actor,
                            spell,
                            lockout_ticks,
                        });
                    }
                }
            }
            SpellEffect::Purge { .. } | SpellEffect::BreakShields => {
                out.queued.purges.push((actor, spell, index, target));
            }
            SpellEffect::Cleanse { rule, .. } => {
                out.queued.cleanses.push((
                    actor,
                    spell,
                    target,
                    Removal::Dispel {
                        rule: *rule,
                        leaf: index,
                    },
                ));
            }
            // A pulse at once (ADR 0231), as 4p's.
            SpellEffect::TickAura { spell: of } => {
                for aura in bearer
                    .auras
                    .iter()
                    .filter(|aura| aura.caster == actor && aura.spell == *of)
                {
                    if !bearer.auras.pauses(aura) {
                        aura_step::pulse_damage(
                            pre_combat,
                            before.rolls.tick,
                            target,
                            aura,
                            out.events,
                            &mut out.queued.hit_categories,
                        );
                    }
                }
            }
            SpellEffect::RefreshAura { spell: of } => {
                out.queued.refreshes.push((target, actor, *of));
            }
            // Another spell's aura, as that spell lands it (ADR 0118).
            SpellEffect::ApplyAura { spell: of, effect } => {
                if let Some(spec) = crate::auras::aura_spec(*of, *effect) {
                    out.applications.push((
                        target,
                        Aura {
                            spell: *of,
                            effect: *effect,
                            caster: actor,
                            remaining_ticks: spec.duration_ticks,
                            amount: 0,
                        },
                    ));
                }
            }
            // Health swaps land in 4c (ADR 0113).
            SpellEffect::SwapHealth { mode } if target != actor => {
                out.queued.swaps.push((actor, target, spell, *mode));
            }
            // Summons rise and orders land in 4c (ADR 0110).
            SpellEffect::Summon {
                summon,
                count,
                at,
                cost,
                min_total,
            } => {
                let (place, facing) = match at {
                    crate::data::SummonAt::Caster => (caster.position, caster.facing),
                    crate::data::SummonAt::Target => (bearer.position, bearer.facing),
                    crate::data::SummonAt::Point => {
                        (before.anchor.unwrap_or(caster.position), caster.facing)
                    }
                };
                let bound = (*at == crate::data::SummonAt::Target).then_some(target);
                out.queued.summons.push(QueuedSummon {
                    owner: actor,
                    spell,
                    kind: *summon,
                    count: *count,
                    place,
                    facing,
                    cost: *cost,
                    min_total: *min_total,
                    bound,
                });
            }
            SpellEffect::CommandSummons {
                summon,
                order,
                duration_ticks,
                swing_percent,
                max,
                within_mm,
                ..
            } => {
                use crate::data::OrderKind;
                use crate::summons::Order;
                let enemy = friendly(before.slots, actor, target) == Some(false);
                out.queued.commands.push(QueuedCommand {
                    owner: actor,
                    kind: *summon,
                    order: match order {
                        OrderKind::Attack => Order::Attack { target },
                        OrderKind::Guard => Order::Guard { ally: target },
                        OrderKind::Hold => Order::Hold { target },
                        // Harry an enemy, guard an ally, heel on the caster
                        // (ADR 0111).
                        OrderKind::ByTarget if target == actor => Order::Free,
                        OrderKind::ByTarget if enemy => Order::Attack { target },
                        OrderKind::ByTarget => Order::Guard { ally: target },
                    },
                    at: bearer.position,
                    ticks: *duration_ticks,
                    swing_percent: *swing_percent,
                    max: *max,
                    within: *within_mm,
                });
            }
            // An ability's gain is its caster's (ADR 0108), once per unit it
            // reaches; a trigger's goes to its recipient, which validation
            // makes the caster too.
            SpellEffect::GainResource { resource, amount } => {
                out.queued.gains.push((actor, *resource, *amount));
            }
            SpellEffect::RemoveControls { controls, slows } => {
                let controls = controls
                    .iter()
                    .fold(crate::auras::Controls::NONE, |set, &control| {
                        set.with_control(control)
                    });
                out.queued.cleanses.push((
                    actor,
                    spell,
                    target,
                    Removal::Controls {
                        controls,
                        slows: *slows,
                    },
                ));
            }
            SpellEffect::RemovePeriodicDamage { category } => {
                out.queued
                    .cleanses
                    .push((actor, spell, target, Removal::Periodic(*category)));
            }
            // A consume (ADR 0116, M61): the caster's auras of `of` on the
            // target go in 4c, and what their pulses had left lands now as
            // one blow of this spell, at `percent`, its categories the
            // first damage over time's of `of`; the blow takes the
            // caster's and the target's modifiers as it lands, as a pulse
            // would. Nothing without them; an immune target keeps them.
            SpellEffect::ConsumeAura { spell: of, percent } => {
                let mut counted = 0u64;
                let mut left = 0u64;
                for aura in bearer
                    .auras
                    .iter()
                    .filter(|aura| aura.caster == actor && aura.spell == *of)
                {
                    counted |= 1u64 << (aura.effect % 64);
                    left += u64::from(aura.remaining_damage());
                }
                if counted == 0 {
                    continue;
                }
                let pulses = of.spell().leaves().into_iter().find_map(|leaf| match leaf {
                    SpellEffect::DamageOverTime { categories, .. } => Some(&categories[..]),
                    _ => None,
                });
                // A mark holds no damage (ADR 0231): the blow that uses it
                // up is this spell's own, and one that does not land (an
                // immunity, a parry) leaves it.
                let Some(categories) = pulses else {
                    let blow = def.leaves().into_iter().find_map(|leaf| match leaf {
                        SpellEffect::Damage { categories, .. } => Some(&categories[..]),
                        _ => None,
                    });
                    if blow_outcome(
                        before,
                        (actor, target),
                        blow.unwrap_or(&[]),
                        blow.is_some() && leaf.weapon,
                    ) == Blocked::Lands
                    {
                        out.queued.consumes.push((actor, target, *of, counted));
                    }
                    continue;
                };
                let amount = crate::procs::scaled(
                    (left * u64::from(*percent) / 100).min(u64::from(crate::data::MAX_AMOUNT))
                        as u32,
                    modified,
                );
                if amount > 0
                    && let Some(event) = blow_outcome(before, (actor, target), categories, false)
                        .event(actor, target, source)
                {
                    out.events.push(event);
                    continue;
                }
                out.queued.consumes.push((actor, target, *of, counted));
                if amount == 0 {
                    continue;
                }
                land_blow(
                    pre_combat,
                    before.rolls.tick,
                    Landing {
                        dealer: actor,
                        taker: target,
                        spell: Some(spell),
                        extra: 0,
                        settled: 0,
                        categories,
                        amount,
                        source,
                        roll: Some(Roll::Spell(before.rolls, spell, index)),
                        spare: None,
                        modified: false,
                        zero_hits: true,
                    },
                    out.events,
                    &mut out.queued.hit_categories,
                );
            }
            // Cooldown changes land in 4c (ADR 0114).
            SpellEffect::ReduceCooldown { .. } => {
                out.queued.cooldowns.push((target, spell, index));
            }
            // Moves of another unit (ADR 0106); the caster's own are
            // `queue_caster_move`'s.
            SpellEffect::Knockback { .. }
            | SpellEffect::Pull { .. }
            | SpellEffect::TeleportTarget { .. }
                if target != actor =>
            {
                if let Some(what) = forced_move(
                    actor,
                    spell,
                    effect,
                    target,
                    before,
                    &out.queued.taken_anchors,
                ) {
                    // The anchor it lands on serves one cast this tick
                    // (ADR 0117).
                    if let Moving::Teleport {
                        used: Some(used), ..
                    } = what
                    {
                        out.queued.taken_anchors.push(used);
                    }
                    out.queued.moves.push(QueuedMove {
                        actor,
                        spell,
                        unit: target,
                        what,
                    });
                }
            }
            _ => {}
        }
    }
}

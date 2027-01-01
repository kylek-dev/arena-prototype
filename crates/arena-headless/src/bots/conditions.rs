//! Whether a rule's conditions hold, seen from the bot ([`View`]).

use super::*;

/// What the rules may read when one bot decides: the authoritative state
/// as the tick began, whom it chases and how long it has lost control.
#[derive(Clone, Copy, Debug)]
pub struct View<'a> {
    pub actor: usize,
    pub tick: u64,
    pub fighters: &'a [Combatant],
    /// The enemy the bot chases, if any.
    pub target: Option<usize>,
    /// Ticks since the bot first saw itself lose control, while it has.
    pub lost_control_ticks: Option<u64>,
    /// The map, for line of sight: a rule never aims at a unit a pillar
    /// hides ([`pick`]). `None`: everyone is in sight.
    pub sight: Option<&'a arena_sim::map::Layout>,
}

impl View<'_> {
    pub(super) fn me(&self) -> &Combatant {
        &self.fighters[self.actor]
    }

    /// The bot's bond partner (ADR 0113), as the server finds it.
    pub fn bond_partner(&self) -> Option<usize> {
        arena_sim::links::bond_partner(self.fighters, self.actor)
    }

    /// Whether the bot may aim at `index`: a standing enemy it can see
    /// that enemies may target (ADR 0104, ADR 0112).
    pub fn targetable(&self, index: usize) -> bool {
        let me = self.me();
        self.fighters.get(index).is_some_and(|fighter| {
            index % 2 != self.actor % 2
                && fighter.health > 0
                && !fighter.untargetable()
                && !arena_sim::stealth::hidden_from(me, fighter)
        })
    }

    /// The bot's living summons of `kind`.
    fn owned(&self, kind: SummonId) -> impl Iterator<Item = usize> + '_ {
        (0..self.fighters.len()).filter(move |&index| {
            let fighter = &self.fighters[index];
            fighter.health > 0
                && fighter
                    .unit
                    .is_some_and(|unit| unit.owner == self.actor && unit.kind == kind)
        })
    }

    /// The bot's standing companion (ADR 0111), if any.
    pub(super) fn companion(&self) -> Option<usize> {
        (0..self.fighters.len()).find(|&index| {
            let fighter = &self.fighters[index];
            fighter.health > 0
                && fighter
                    .unit
                    .is_some_and(|unit| unit.owner == self.actor && unit.kind.unit().is_companion())
        })
    }

    /// Whether the bot's companion stands under `order`, at `subject` for
    /// a guard or a harry; `None` with no companion standing.
    fn companion_order(&self, order: CompanionOrderData, subject: Option<usize>) -> Option<bool> {
        use arena_sim::summons::Order;
        let companion = self.companion()?;
        let unit = self.fighters[companion].unit?;
        Some(match (order, unit.order_at(self.tick)) {
            (CompanionOrderData::Heel, Order::Free) => true,
            (CompanionOrderData::Guard, Order::Guard { ally }) => Some(ally) == subject,
            (CompanionOrderData::Harry, Order::Attack { target }) => Some(target) == subject,
            _ => false,
        })
    }

    /// Where the bot's idle anchors of `kind` stand (a flaring one is
    /// already spent).
    pub(super) fn anchors(&self, kind: AnchorKind) -> impl Iterator<Item = Position> + '_ {
        self.me()
            .anchors
            .iter()
            .filter(move |anchor| anchor.kind == kind && anchor.flare.is_none())
            .map(|anchor| anchor.centre)
    }

    pub(super) fn distance_squared(&self, index: usize) -> i64 {
        self.me()
            .position
            .distance_squared(self.fighters[index].position)
    }

    /// The enemies a rule's `on` names, in the order they are tried.
    pub(super) fn candidates(&self, on: On) -> Vec<usize> {
        let enemies = || (0..self.fighters.len()).filter(|&index| self.targetable(index));
        let nearest = |mut list: Vec<usize>| {
            list.sort_by_key(|&index| (self.distance_squared(index), index));
            list
        };
        match on {
            On::Me => vec![self.actor],
            On::Target => self.target.into_iter().collect(),
            On::AnyEnemy => enemies().collect(),
            On::OtherEnemy => nearest(
                enemies()
                    .filter(|&index| {
                        Some(index) != self.target && self.fighters[index].unit.is_none()
                    })
                    .collect(),
            ),
            On::EnemyUnit => nearest(
                enemies()
                    .filter(|&index| self.fighters[index].unit.is_some())
                    .collect(),
            ),
            On::Ally => {
                let mut allies: Vec<usize> = (0..self.fighters.len())
                    .filter(|&index| {
                        let ally = &self.fighters[index];
                        index != self.actor
                            && index % 2 == self.actor % 2
                            && ally.health > 0
                            && ally.unit.is_none()
                    })
                    .collect();
                allies.sort_by_key(|&index| {
                    let ally = &self.fighters[index];
                    let share =
                        u64::from(ally.health) * 1_000 / u64::from(ally.max_health().max(1));
                    (share, self.distance_squared(index), index)
                });
                allies
            }
        }
    }
}

/// Whether the bot could use `spell` now, judged from its own state alone:
/// in its kit, off cooldown, affordable (a spender's least spend too), off
/// the global cooldown unless it ignores it, not stopped by a control, a
/// lockout or its own motion, and for a timed cast that must stand still,
/// on the ground and not being thrown (a knockback or pull counts as
/// moving).
pub fn usable(me: &Combatant, spell: SpellId) -> bool {
    let def = me.spell(spell);
    me.knows(spell)
        && me.cooldown_remaining(spell) == 0
        && def
            .resource_costs
            .iter()
            .all(|cost| me.resource(cost.resource) >= cost.amount)
        && def
            .spend_all
            .is_none_or(|(resource, least)| me.resource(resource) >= least)
        // A health cost the bot cannot pay and live (ADR 0108: refused).
        && (def.health_cost == 0 || def.health_cost < me.health)
        && (def.gcd == arena_sim::spells::GcdType::OffGcd || me.gcd_remaining == 0)
        && !me.auras.controls().against(spell).blocks(spell)
        && !me.lockouts.blocks(spell.spell())
        && me.movement_gate(spell).is_ok()
        && (def.cast_ticks == 0
            || def.can_cast_while_moving
            || (me.height == 0 && me.motion.is_none()))
}

pub(super) fn unit_view(index: usize, fighter: &Combatant) -> UnitView<'_> {
    UnitView {
        id: index,
        health: fighter.health,
        max_health: fighter.max_health(),
        auras: &fighter.auras,
        resources: arena_sim::conditions::ResourcesView::Fighter(fighter),
    }
}

pub(super) fn below(health: u32, max: u32, percent: u32) -> bool {
    u64::from(health) * 100 < u64::from(max) * u64::from(percent)
}

fn above(health: u32, max: u32, percent: u32) -> bool {
    u64::from(health) * 100 > u64::from(max) * u64::from(percent)
}

/// The cleanse rule of `ability`, if it cleanses.
pub(super) fn cleanse_of(ability: SpellId) -> Option<&'static arena_sim::dispel::CleanseRule> {
    ability
        .spell()
        .leaves()
        .into_iter()
        .find_map(|effect| match effect {
            arena_sim::spells::SpellEffect::Cleanse { rule, .. } => Some(rule),
            _ => None,
        })
}

pub(super) fn purge_of(ability: SpellId) -> Option<&'static arena_sim::dispel::PurgeRule> {
    ability
        .spell()
        .leaves()
        .into_iter()
        .find_map(|effect| match effect {
            arena_sim::spells::SpellEffect::Purge { rule, .. } => Some(rule),
            _ => None,
        })
}

/// Whether `fighter` bears a buff `ability`'s purge takes (ADR 0105).
fn purgeable(fighter: &Combatant, ability: SpellId) -> bool {
    purge_of(ability).is_some_and(|rule| !rule.pick(&fighter.auras, |_| 0).is_empty())
}

/// Whether `fighter` bears an effect one of `ability`'s cleanses takes, by
/// their own types and categories (ADR 0105): Purging Salts' second
/// cleanse takes a root or slow.
fn afflicted(fighter: &Combatant, ability: SpellId) -> bool {
    ability
        .spell()
        .leaves()
        .into_iter()
        .filter_map(|effect| match effect {
            arena_sim::spells::SpellEffect::Cleanse { rule, .. } => Some(rule),
            _ => None,
        })
        .any(|rule| fighter.auras.iter().any(|aura| rule.takes(aura)))
}

/// Whether an immunity could refuse any of what `ability` does to an
/// enemy: damage, a debuff or a move ([`immune_to`]).
pub(super) fn refusable(ability: SpellId) -> bool {
    use arena_sim::spells::SpellEffect;
    ability
        .spell()
        .leaves()
        .into_iter()
        .enumerate()
        .any(|(index, effect)| {
            matches!(
                effect,
                SpellEffect::Damage { .. }
                    | SpellEffect::DamageOverTime { .. }
                    | SpellEffect::Knockback { .. }
                    | SpellEffect::Pull { .. }
                    | SpellEffect::TeleportTarget { .. }
            ) || u8::try_from(index)
                .ok()
                .and_then(|index| arena_sim::auras::aura_spec(ability, index))
                .is_some_and(|spec| spec.polarity == arena_sim::spells::Polarity::Debuff)
        })
}

/// Whether `fighter`'s immunities refuse any of what `ability` does to it:
/// its damage, a debuff it leaves or a move (ADR 0104, ADR 0106).
fn immune_to(fighter: &Combatant, ability: SpellId) -> bool {
    use arena_sim::spells::SpellEffect;
    let immunity = fighter.auras.immunity();
    ability
        .spell()
        .leaves()
        .into_iter()
        .enumerate()
        .any(|(index, effect)| {
            let refused = match effect {
                SpellEffect::Damage { categories, .. }
                | SpellEffect::DamageOverTime { categories, .. } => {
                    immunity.refuses_damage(categories)
                }
                SpellEffect::Knockback { .. }
                | SpellEffect::Pull { .. }
                | SpellEffect::TeleportTarget { .. } => immunity.refuses_displacement(),
                _ => false,
            };
            refused
                || u8::try_from(index)
                    .ok()
                    .and_then(|index| arena_sim::auras::aura_spec(ability, index))
                    .is_some_and(|spec| immunity.refuses(spec))
        })
}

fn own_aura(fighter: &Combatant, spell: SpellId, caster: Option<usize>) -> bool {
    arena_sim::conditions::has_aura(&fighter.auras, spell, caster)
}

/// Whether `condition` holds for the bot with the rule's target `subject`.
pub fn holds(
    condition: &Condition,
    view: &View<'_>,
    ability: Option<SpellId>,
    subject: Option<usize>,
) -> bool {
    let me = view.me();
    let them = subject.and_then(|index| view.fighters.get(index));
    let target = |test: &dyn Fn(&Combatant) -> bool| them.is_some_and(test);
    let within = |index: usize, mm: u32| view.distance_squared(index) <= i64::from(mm).pow(2);
    match condition {
        Condition::ResourceAtLeast(resource, amount) => me.resource(*resource) >= *amount,
        Condition::ResourceBelow(resource, amount) => me.resource(*resource) < *amount,
        Condition::HealthBelow(percent) => below(me.health, me.max_health(), *percent),
        Condition::HealthAbove(percent) => above(me.health, me.max_health(), *percent),
        Condition::TargetHealthBelow(percent) => {
            target(&|them| below(them.health, them.max_health(), *percent))
        }
        Condition::TargetHealthAbove(percent) => {
            target(&|them| above(them.health, them.max_health(), *percent))
        }
        Condition::TargetCasting { ticks } => target(&|them| {
            them.active_cast
                .is_some_and(|cast| cast.total_ticks.saturating_sub(cast.remaining_ticks) >= *ticks)
        }),
        Condition::TargetWithin { mm } => subject.is_some_and(|index| within(index, *mm)),
        Condition::TargetBeyond { mm } => subject.is_some_and(|index| !within(index, *mm)),
        Condition::HasAura(spell) => own_aura(me, *spell, None),
        Condition::LacksAura(spell) => !own_aura(me, *spell, None),
        Condition::TargetHasAura { spell, own } => {
            target(&|them| own_aura(them, *spell, own.then_some(view.actor)))
        }
        Condition::TargetLacksAura { spell, own } => {
            target(&|them| !own_aura(them, *spell, own.then_some(view.actor)))
        }
        Condition::TargetControlled(control) => target(&|them| them.auras.controls().has(*control)),
        Condition::TargetLostControl => target(&|them| them.auras.controls().lost_control()),
        Condition::TargetFree => target(&|them| !them.auras.controls().lost_control()),
        Condition::TargetShielded => target(&|them| {
            them.auras.iter().any(|aura| {
                aura.spec()
                    .is_some_and(|spec| matches!(spec.effect, AuraEffect::Shield))
            })
        }),
        Condition::TargetSnared => target(&|them| them.auras.snared()),
        Condition::Afflicted => ability.is_some_and(|ability| afflicted(me, ability)),
        Condition::TargetAfflicted => {
            ability.is_some_and(|ability| target(&|them| afflicted(them, ability)))
        }
        Condition::TargetPurgeable => {
            ability.is_some_and(|ability| target(&|them| purgeable(them, ability)))
        }
        Condition::TargetRenewable => ability.is_some_and(|ability| {
            let renew = ability.spell().renew.as_ref();
            renew.is_some_and(|renew| {
                target(&|them| {
                    them.auras.iter().any(|aura| {
                        aura.spell == ability
                            && aura.caster == view.actor
                            && aura.remaining_ticks <= renew.within_ticks
                    })
                })
            })
        }),
        Condition::TargetNotImmune => {
            ability.is_some_and(|ability| target(&|them| !immune_to(them, ability)))
        }
        Condition::Snared => {
            me.auras.controls().has(Control::Root)
                || me.auras.iter().any(|aura| {
                    aura.spec().is_some_and(
                        |spec| matches!(spec.effect, AuraEffect::MovementSpeed(p) if p < 0),
                    )
                })
        }
        Condition::LostControlFor { ticks } => {
            view.lost_control_ticks.is_some_and(|held| held >= *ticks)
        }
        Condition::ChargesAtLeast(count) => {
            ability.is_some_and(|ability| me.charges(ability) >= *count)
        }
        Condition::Ready(spell) => me.knows(*spell) && me.cooldown_remaining(*spell) == 0,
        Condition::Cooling(spell) => me.knows(*spell) && me.cooldown_remaining(*spell) > 0,
        Condition::EnemiesWithin {
            within_mm,
            at_least,
            marked_with,
            around,
        } => {
            // Around the bot, or the companion its area sits on (none
            // standing: nobody is near it).
            let centre = match around {
                Some(kind) => match view.owned(*kind).next() {
                    Some(unit) => view.fighters[unit].position,
                    None => return false,
                },
                None => me.position,
            };
            let near = |index: usize| {
                centre.distance_squared(view.fighters[index].position)
                    <= i64::from(*within_mm).pow(2)
            };
            let counted = (0..view.fighters.len())
                .filter(|&index| view.targetable(index) && near(index))
                .filter(|&index| {
                    marked_with.is_empty()
                        || Some(index) == subject
                        || marked_with
                            .iter()
                            .any(|&spell| own_aura(&view.fighters[index], spell, Some(view.actor)))
                })
                .count();
            counted >= *at_least as usize
        }
        Condition::EnemyUnitWithin { within_mm } => (0..view.fighters.len()).any(|index| {
            view.targetable(index)
                && view.fighters[index].unit.is_some()
                && within(index, *within_mm)
        }),
        Condition::SummonsAtLeast { kind, count } => view.owned(*kind).count() >= *count as usize,
        Condition::SummonNearTarget { kind, within_mm } => them.is_some_and(|them| {
            view.owned(*kind).any(|unit| {
                view.fighters[unit].position.distance_squared(them.position)
                    <= i64::from(*within_mm).pow(2)
            })
        }),
        Condition::AnchorsAtLeast { kind, count } => view.anchors(*kind).count() >= *count as usize,
        Condition::AnchorsBelow { kind, count } => view.anchors(*kind).count() < *count as usize,
        Condition::EnemyNearAnchor {
            kind,
            within_mm,
            at_least,
        } => {
            let near = (0..view.fighters.len())
                .filter(|&index| view.targetable(index))
                .filter(|&index| {
                    let at = view.fighters[index].position;
                    view.anchors(*kind)
                        .any(|anchor| anchor.distance_squared(at) <= i64::from(*within_mm).pow(2))
                })
                .count();
            near >= *at_least as usize
        }
        Condition::AnchorNearTarget { kind, within_mm } => them.is_some_and(|them| {
            view.anchors(*kind).any(|anchor| {
                anchor.distance_squared(them.position) <= i64::from(*within_mm).pow(2)
            })
        }),
        Condition::CompanionOrder(order) => view.companion_order(*order, subject) == Some(true),
        Condition::CompanionOrderNot(order) => view.companion_order(*order, subject) == Some(false),
        Condition::NoFreeEnemyWithin { within_mm } => !(0..view.fighters.len()).any(|index| {
            let enemy = &view.fighters[index];
            index % 2 != view.actor % 2
                && enemy.health > 0
                && enemy.unit.is_none()
                && !enemy.auras.controls().lost_control()
                && within(index, *within_mm)
        }),
        Condition::InCombat => me.tempo.in_combat(),
        Condition::OutOfCombat => !me.tempo.in_combat(),
        Condition::HasBond => view.bond_partner().is_some(),
        Condition::LacksBond => view.bond_partner().is_none(),
        Condition::PartnerBeyond { mm } => view
            .bond_partner()
            .is_some_and(|partner| !within(partner, *mm)),
        Condition::OnBeat => ability.is_some_and(|ability| on_beat(me, ability)),
        Condition::TargetDrAllows { at_least_percent } => ability
            .is_some_and(|ability| target(&|them| dr_allows(them, ability, *at_least_percent))),
    }
}

/// The crowd controls `ability` leaves on its target.
pub(super) fn controls_of(ability: SpellId) -> impl Iterator<Item = Control> {
    ability
        .spell()
        .leaves()
        .into_iter()
        .filter_map(|effect| match effect {
            arena_sim::spells::SpellEffect::CrowdControl { control, .. } => Some(*control),
            _ => None,
        })
}

/// Whether each crowd control `ability` leaves would land on `them` at
/// `at_least_percent` of its duration or more under their diminishing
/// returns (ADR 0098).
fn dr_allows(them: &Combatant, ability: SpellId, at_least_percent: u32) -> bool {
    use arena_sim::diminishing::DrOutcome;
    let rules = &CombatData::embedded().rules().diminishing_returns;
    controls_of(ability).all(|control| {
        matches!(
            them.diminishing.outcome(rules.kinds.of(control), rules),
            DrOutcome::Lands(percent) if percent >= at_least_percent
        )
    })
}

/// Whether `spell`, used now, would complete on `me`'s beat (ADR 0108):
/// a spell on the global cooldown with a school, while a beat of another
/// school runs with more ticks left than its cast takes.
fn on_beat(me: &Combatant, spell: SpellId) -> bool {
    let def = spell.spell();
    def.gcd != arena_sim::spells::GcdType::OffGcd
        && def.school.is_some_and(|school| {
            me.tempo
                .beat
                .is_some_and(|beat| beat.school != school && beat.ticks_left > def.cast_ticks)
        })
}

/// Whether `spell` at `index` passes the server's line of sight (always
/// without a map): from the bot, or from the companion a relayed spell
/// goes through; an area around one of its summons (Carrion Bloom) is the
/// summon's to reach ([`arena_sim::arena::sees_for`]).
pub(super) fn in_sight(view: &View<'_>, spell: SpellId, index: usize) -> bool {
    view.sight.is_none_or(|layout| {
        arena_sim::arena::sees_for(view.fighters, layout, view.actor, index, spell)
    })
}

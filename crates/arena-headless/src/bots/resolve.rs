//! The files checked and resolved against the combat data into
//! [`BotData`].

use super::*;

/// A resolved rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    /// The ability it uses; `None` for a hold.
    pub ability: Option<SpellId>,
    pub on: On,
    pub when: Vec<Condition>,
    /// 1 to 100.
    pub chance_percent: u32,
    /// Close in to 80% of the ability's range when only range keeps the
    /// rule from firing ([`close_in_reach`]).
    pub close_in: bool,
}

/// A resolved condition: ids as [`SpellId`]s, times in ticks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Condition {
    ResourceAtLeast(Resource, u32),
    ResourceBelow(Resource, u32),
    HealthBelow(u32),
    HealthAbove(u32),
    TargetHealthBelow(u32),
    TargetHealthAbove(u32),
    TargetCasting {
        ticks: u32,
    },
    TargetWithin {
        mm: u32,
    },
    TargetBeyond {
        mm: u32,
    },
    HasAura(SpellId),
    LacksAura(SpellId),
    TargetHasAura {
        spell: SpellId,
        own: bool,
    },
    TargetLacksAura {
        spell: SpellId,
        own: bool,
    },
    TargetControlled(Control),
    TargetLostControl,
    TargetFree,
    TargetShielded,
    TargetSnared,
    Afflicted,
    TargetAfflicted,
    TargetPurgeable,
    TargetRenewable,
    TargetNotImmune,
    Snared,
    LostControlFor {
        ticks: u64,
    },
    ChargesAtLeast(u32),
    Ready(SpellId),
    Cooling(SpellId),
    EnemiesWithin {
        within_mm: u32,
        at_least: u32,
        marked_with: Vec<SpellId>,
        /// Counted around the bot's companion of this kind, not the bot:
        /// `range_of` an area the companion carries (Bristling Howl).
        around: Option<SummonId>,
    },
    EnemyUnitWithin {
        within_mm: u32,
    },
    SummonsAtLeast {
        kind: SummonId,
        count: u32,
    },
    SummonNearTarget {
        kind: SummonId,
        within_mm: u32,
    },
    AnchorsAtLeast {
        kind: AnchorKind,
        count: u32,
    },
    AnchorsBelow {
        kind: AnchorKind,
        count: u32,
    },
    EnemyNearAnchor {
        kind: AnchorKind,
        within_mm: u32,
        at_least: u32,
    },
    AnchorNearTarget {
        kind: AnchorKind,
        within_mm: u32,
    },
    CompanionOrder(CompanionOrderData),
    CompanionOrderNot(CompanionOrderData),
    NoFreeEnemyWithin {
        within_mm: u32,
    },
    InCombat,
    OutOfCombat,
    HasBond,
    LacksBond,
    PartnerBeyond {
        mm: u32,
    },
    OnBeat,
    TargetDrAllows {
        at_least_percent: u32,
    },
}

/// Every class's resolved list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BotData {
    lists: BTreeMap<Class, Vec<Rule>>,
    /// Each list's `search_arrive_mm`.
    search_arrive_mm: BTreeMap<Class, u32>,
}

/// Milliseconds to the nearest tick: bot reaction times need not be whole
/// ticks (667 ms is 20 ticks at 30 Hz).
/// How far `spell` reaches: its range, or for one with none (a `Self`
/// area) its area's radius (a circle's or cone's) or length (a line's).
pub(super) fn reach_of(spell: SpellId) -> u32 {
    let spell = spell.spell();
    // A relayed self area's range is how far its companion may stand (ADR
    // 0111: Bristling Howl's 40 m); its reach is the area's, around the
    // companion ([`carried_by`]).
    if spell.range > 0 && carried_by(spell).is_none() {
        return u32::from(spell.range);
    }
    match spell.area.as_ref().map(|area| area.shape) {
        Some(
            arena_sim::area::Shape::Circle { radius, .. }
            | arena_sim::area::Shape::Cone { radius, .. },
        ) => radius,
        Some(arena_sim::area::Shape::Line { length, .. }) => length,
        _ => 0,
    }
}

/// The companion a `Self` ability's area sits on (ADR 0111): an `Always`
/// relay's unit.
fn carried_by(spell: &arena_sim::spells::Spell) -> Option<SummonId> {
    spell
        .relay
        .filter(|relay| {
            relay.mode == arena_sim::data::RelayMode::Always
                && spell.target == SpellTarget::SelfTarget
                && spell.area.is_some()
        })
        .map(|relay| relay.summon)
}

pub fn ms_to_ticks(ms: u32) -> u32 {
    ((u64::from(ms) * TICKS_PER_SECOND + 500) / 1_000) as u32
}

impl BotData {
    /// The embedded bot files, validated against the embedded combat data.
    ///
    /// # Panics
    ///
    /// If they are invalid: `cargo test` checks them.
    pub fn embedded() -> &'static Self {
        static DATA: OnceLock<BotData> = OnceLock::new();
        DATA.get_or_init(|| {
            Self::from_sources(&BOT_FILES).unwrap_or_else(|errors| {
                panic!("invalid embedded bot data:\n{}", errors.join("\n"))
            })
        })
    }

    /// Parses and validates bot files against the embedded combat data.
    /// Every error names its file, rule and field.
    pub fn from_sources(sources: &[Source<'_>]) -> Result<Self, Vec<String>> {
        let mut errors = Vec::new();
        let mut lists = BTreeMap::new();
        let mut search_arrive_mm = BTreeMap::new();
        for source in sources {
            let file = match toml::from_str::<BotFile>(source.text) {
                Ok(file) => file,
                Err(error) => {
                    errors.push(format!("{}: {}", source.path, error.to_string().trim_end()));
                    continue;
                }
            };
            let Some(class) = Class::from_id(&file.class) else {
                errors.push(format!("{}: unknown class `{}`", source.path, file.class));
                continue;
            };
            if lists.contains_key(&class) {
                errors.push(format!(
                    "{}: class `{}` has a bot list already",
                    source.path, file.class
                ));
                continue;
            }
            if !class_kit(class).playable {
                errors.push(format!(
                    "{}: class `{}` cannot be played yet (`playable = false`); its bots wait for its kit",
                    source.path, file.class
                ));
                continue;
            }
            let rules = resolve_list(class, &file, source.path, &mut errors);
            if !(1..=MAX_DISTANCE_MM).contains(&file.search_arrive_mm) {
                errors.push(format!(
                    "{}: `search_arrive_mm` is {}, must be 1 to {MAX_DISTANCE_MM}",
                    source.path, file.search_arrive_mm
                ));
            }
            lists.insert(class, rules);
            search_arrive_mm.insert(class, file.search_arrive_mm);
        }
        let data = Self {
            lists,
            search_arrive_mm,
        };
        // Every class a seat may play has a list, its own or an included
        // class's.
        for class in Class::ALL {
            if class_kit(class).playable && data.rules_for(class).is_empty() {
                errors.push(format!(
                    "class `{}` is playable but has no bot list (add assets/data/bots/{}.toml)",
                    class.id(),
                    class.id()
                ));
            }
        }
        if errors.is_empty() {
            Ok(data)
        } else {
            Err(errors)
        }
    }

    /// The class whose list `class` plays: its own, else the first
    /// included class's.
    fn list_of(&self, class: Class) -> Option<Class> {
        if self.lists.contains_key(&class) {
            return Some(class);
        }
        CombatData::embedded()
            .class_of(class)
            .and_then(|file| file.includes.first())
            .and_then(|id| Class::from_id(id))
            .filter(|included| self.lists.contains_key(included))
    }

    /// `class`'s rules: its own list, else the first included class's.
    pub fn rules_for(&self, class: Class) -> &[Rule] {
        self.list_of(class)
            .and_then(|list| self.lists.get(&list))
            .map_or(&[], Vec::as_slice)
    }

    /// How near the middle of the floor `class`'s bots stop when nobody is
    /// in sight (its list's `search_arrive_mm`); `None` without a list.
    pub fn search_arrive_mm(&self, class: Class) -> Option<u32> {
        self.list_of(class)
            .and_then(|list| self.search_arrive_mm.get(&list).copied())
    }
}

fn resolve_list(class: Class, file: &BotFile, path: &str, errors: &mut Vec<String>) -> Vec<Rule> {
    let kit = class_kit(class);
    if file.rules.is_empty() {
        errors.push(format!("{path}: `rules` is empty"));
    }
    if file.rules.len() > MAX_RULES {
        errors.push(format!(
            "{path}: {} rules, at most {MAX_RULES}",
            file.rules.len()
        ));
    }
    let in_kit = |id: &str, at: &str, field: &str, errors: &mut Vec<String>| -> Option<SpellId> {
        match SpellId::from_key(id) {
            None => {
                errors.push(format!("{at}: `{field}`: unknown ability `{id}`"));
                None
            }
            Some(spell) if !kit.knows(spell) => {
                errors.push(format!(
                    "{at}: `{field}`: `{id}` is not in the `{}` kit",
                    class.id()
                ));
                None
            }
            Some(spell) => Some(spell),
        }
    };
    let known = |id: &str, at: &str, field: &str, errors: &mut Vec<String>| -> Option<SpellId> {
        let spell = SpellId::from_key(id);
        if spell.is_none() {
            errors.push(format!("{at}: `{field}`: unknown ability `{id}`"));
        }
        spell
    };
    let mut rules = Vec::new();
    for (index, data) in file.rules.iter().enumerate() {
        let name = data.ability.as_deref().unwrap_or("hold");
        let at = format!("{path}: rule {} (`{name}`)", index + 1);
        let (ability, on) = match (&data.ability, data.hold) {
            (Some(_), true) | (None, false) => {
                errors.push(format!("{at}: exactly one of `ability` and `hold = true`"));
                continue;
            }
            (None, true) => {
                if data.on.is_some() || data.chance_percent.is_some() {
                    errors.push(format!("{at}: a hold takes no `on` or `chance_percent`"));
                }
                (None, On::Me)
            }
            (Some(id), false) => {
                let Some(ability) = in_kit(id, &at, "ability", errors) else {
                    continue;
                };
                let on = resolve_on(ability, data.on, &at, errors);
                (Some(ability), on)
            }
        };
        if data.close_in && (ability.is_none() || on != On::Target) {
            errors.push(format!(
                "{at}: `close_in` needs an ability aimed at the target (`on = \"Target\"`)"
            ));
        }
        let chance_percent = data.chance_percent.unwrap_or(100);
        if !(1..=100).contains(&chance_percent) {
            errors.push(format!(
                "{at}: `chance_percent` is {chance_percent}, must be 1 to 100"
            ));
        }
        if data.when.len() > MAX_CONDITIONS {
            errors.push(format!(
                "{at}: {} conditions, at most {MAX_CONDITIONS}",
                data.when.len()
            ));
        }
        let mut when = Vec::new();
        for (number, condition) in data.when.iter().enumerate() {
            let at = format!("{at}, condition {}", number + 1);
            if let Some(condition) =
                resolve_condition(class, ability, condition, &at, errors, &in_kit, &known)
            {
                when.push(condition);
            }
        }
        rules.push(Rule {
            ability,
            on,
            when,
            chance_percent,
            close_in: data.close_in,
        });
    }
    rules
}

/// Whom a rule of `ability` aims at: `on` as written, or the default for
/// the ability's target; an error if it does not fit.
fn resolve_on(ability: SpellId, on: Option<On>, at: &str, errors: &mut Vec<String>) -> On {
    let target = ability.spell().target;
    // An ability aimed at the bond partner (Threadwalk) is used on it
    // alone: `Ally`, whose candidate is the partner ([`pick`]).
    if ability.spell().bond_partner {
        let on = on.unwrap_or(On::Ally);
        if on != On::Ally {
            errors.push(format!(
                "{at}: `on = {on:?}` does not fit an ability aimed at the bond partner (`Ally`)"
            ));
        }
        return on;
    }
    let aims_at_self = matches!(
        target,
        SpellTarget::SelfTarget | SpellTarget::Friendly | SpellTarget::NoTarget
    );
    let on = on.unwrap_or(if aims_at_self { On::Me } else { On::Target });
    let fits = match on {
        // A ground ability on oneself lands at the bot's feet.
        On::Me => {
            aims_at_self || matches!(target, SpellTarget::EnemyOrFriendly | SpellTarget::Ground)
        }
        On::Ally => matches!(
            target,
            SpellTarget::Friendly
                | SpellTarget::FriendlyNotSelf
                | SpellTarget::Ground
                | SpellTarget::EnemyOrFriendly
                | SpellTarget::EnemyOrFriendlyNotSelf
        ),
        _ => matches!(
            target,
            SpellTarget::Enemy
                | SpellTarget::Ground
                | SpellTarget::EnemyOrFriendly
                | SpellTarget::EnemyOrFriendlyNotSelf
        ),
    };
    if !fits {
        errors.push(format!(
            "{at}: `on = {on:?}` does not fit an ability aimed at {target:?}"
        ));
    }
    on
}

type Lookup<'a> = dyn Fn(&str, &str, &str, &mut Vec<String>) -> Option<SpellId> + 'a;

fn resolve_condition(
    class: Class,
    ability: Option<SpellId>,
    data: &ConditionData,
    at: &str,
    errors: &mut Vec<String>,
    in_kit: &Lookup<'_>,
    known: &Lookup<'_>,
) -> Option<Condition> {
    let percent = |value: u32, low: u32, high: u32, errors: &mut Vec<String>| {
        if !(low..=high).contains(&value) {
            errors.push(format!(
                "{at}: `percent` is {value}, must be {low} to {high}"
            ));
        }
        value
    };
    let resource = |id: &str, amount: u32, errors: &mut Vec<String>| -> Option<(Resource, u32)> {
        let Some(resource) = Resource::from_name(id) else {
            errors.push(format!("{at}: `resource`: unknown resource `{id}`"));
            return None;
        };
        let Some(kit) = class_kit(class).resource(resource) else {
            errors.push(format!(
                "{at}: `resource`: the `{}` class has no {id}",
                class.id()
            ));
            return None;
        };
        if amount == 0 || amount > kit.max {
            errors.push(format!(
                "{at}: `amount` is {amount}, must be 1 to {id}'s maximum {}",
                kit.max
            ));
        }
        Some((resource, amount))
    };
    let distance =
        |mm: Option<u32>, range_of: &Option<String>, errors: &mut Vec<String>| match (mm, range_of)
        {
            (Some(mm), None) => {
                if !(1..=MAX_DISTANCE_MM).contains(&mm) {
                    errors.push(format!(
                        "{at}: `mm` is {mm}, must be 1 to {MAX_DISTANCE_MM}"
                    ));
                }
                Some(mm)
            }
            (None, Some(id)) => {
                known(id, at, "range_of", errors).map(|spell| u32::from(spell.spell().range))
            }
            _ => {
                errors.push(format!("{at}: exactly one of `mm` and `range_of`"));
                None
            }
        };
    let wait = |ms: u32, errors: &mut Vec<String>| {
        if ms > MAX_WAIT_MS {
            errors.push(format!(
                "{at}: `at_least_ms` is {ms}, at most {MAX_WAIT_MS}"
            ));
        }
        ms_to_ticks(ms)
    };
    let within = |mm: u32, errors: &mut Vec<String>| {
        if !(1..=MAX_DISTANCE_MM).contains(&mm) {
            errors.push(format!(
                "{at}: `within_mm` is {mm}, must be 1 to {MAX_DISTANCE_MM}"
            ));
        }
        mm
    };
    Some(match data {
        ConditionData::ResourceAtLeast {
            resource: id,
            amount,
        } => {
            let (resource, amount) = resource(id, *amount, errors)?;
            Condition::ResourceAtLeast(resource, amount)
        }
        ConditionData::ResourceBelow {
            resource: id,
            amount,
        } => {
            let (resource, amount) = resource(id, *amount, errors)?;
            Condition::ResourceBelow(resource, amount)
        }
        ConditionData::HealthBelow { percent: p } => {
            Condition::HealthBelow(percent(*p, 1, 100, errors))
        }
        ConditionData::HealthAbove { percent: p } => {
            Condition::HealthAbove(percent(*p, 0, 99, errors))
        }
        ConditionData::TargetHealthBelow { percent: p } => {
            Condition::TargetHealthBelow(percent(*p, 1, 100, errors))
        }
        ConditionData::TargetHealthAbove { percent: p } => {
            Condition::TargetHealthAbove(percent(*p, 0, 99, errors))
        }
        ConditionData::TargetCasting { at_least_ms } => Condition::TargetCasting {
            ticks: wait(*at_least_ms, errors),
        },
        ConditionData::TargetWithin { mm, range_of } => Condition::TargetWithin {
            mm: distance(*mm, range_of, errors)?,
        },
        ConditionData::TargetBeyond { mm, range_of } => Condition::TargetBeyond {
            mm: distance(*mm, range_of, errors)?,
        },
        ConditionData::HasAura { ability } => {
            Condition::HasAura(known(ability, at, "ability", errors)?)
        }
        ConditionData::LacksAura { ability } => {
            Condition::LacksAura(known(ability, at, "ability", errors)?)
        }
        ConditionData::TargetHasAura { ability, own } => Condition::TargetHasAura {
            spell: known(ability, at, "ability", errors)?,
            own: *own,
        },
        ConditionData::TargetLacksAura { ability, own } => Condition::TargetLacksAura {
            spell: known(ability, at, "ability", errors)?,
            own: *own,
        },
        ConditionData::TargetControlled { control } => Condition::TargetControlled(*control),
        ConditionData::TargetLostControl => Condition::TargetLostControl,
        ConditionData::TargetFree => Condition::TargetFree,
        ConditionData::TargetShielded => Condition::TargetShielded,
        ConditionData::TargetSnared => Condition::TargetSnared,
        ConditionData::Afflicted | ConditionData::TargetAfflicted => {
            if ability.and_then(cleanse_of).is_none() {
                errors.push(format!(
                    "{at}: `Afflicted` and `TargetAfflicted` need a rule whose ability cleanses"
                ));
            }
            if matches!(data, ConditionData::Afflicted) {
                Condition::Afflicted
            } else {
                Condition::TargetAfflicted
            }
        }
        ConditionData::TargetPurgeable => {
            if ability.and_then(purge_of).is_none() {
                errors.push(format!(
                    "{at}: `TargetPurgeable` needs a rule whose ability purges"
                ));
            }
            Condition::TargetPurgeable
        }
        ConditionData::TargetRenewable => {
            if !ability.is_some_and(|ability| ability.spell().renew.is_some()) {
                errors.push(format!(
                    "{at}: `TargetRenewable` needs a rule whose ability has a `renew`"
                ));
            }
            Condition::TargetRenewable
        }
        ConditionData::TargetNotImmune => {
            if !ability.is_some_and(refusable) {
                errors.push(format!(
                    "{at}: `TargetNotImmune` needs a rule whose ability harms its target"
                ));
            }
            Condition::TargetNotImmune
        }
        ConditionData::Snared => Condition::Snared,
        ConditionData::LostControlFor { at_least_ms } => {
            if *at_least_ms == 0 {
                errors.push(format!("{at}: `at_least_ms` must be above 0"));
            }
            Condition::LostControlFor {
                ticks: u64::from(wait(*at_least_ms, errors)),
            }
        }
        ConditionData::ChargesAtLeast { count } => {
            let charges = ability.map_or(0, |ability| ability.spell().charges);
            if *count == 0 || *count > charges {
                errors.push(format!(
                    "{at}: `count` is {count}, must be 1 to the ability's {charges} charges"
                ));
            }
            Condition::ChargesAtLeast(*count)
        }
        ConditionData::Ready { ability } => {
            Condition::Ready(in_kit(ability, at, "ability", errors)?)
        }
        ConditionData::Cooling { ability } => {
            Condition::Cooling(in_kit(ability, at, "ability", errors)?)
        }
        ConditionData::EnemiesWithin {
            within_mm,
            range_of,
            at_least,
            marked_with,
        } => {
            let (reach, around) = match (within_mm, range_of) {
                (Some(mm), None) => (within(*mm, errors), None),
                (None, Some(id)) => known(id, at, "range_of", errors).map_or((0, None), |spell| {
                    (reach_of(spell), carried_by(spell.spell()))
                }),
                _ => {
                    errors.push(format!("{at}: exactly one of `within_mm` and `range_of`"));
                    (0, None)
                }
            };
            if !(1..=MAX_ENEMIES).contains(at_least) {
                errors.push(format!(
                    "{at}: `at_least` is {at_least}, must be 1 to {MAX_ENEMIES}"
                ));
            }
            let marked: Vec<SpellId> = marked_with
                .iter()
                .filter_map(|id| known(id, at, "marked_with", errors))
                .collect();
            Condition::EnemiesWithin {
                within_mm: reach,
                at_least: *at_least,
                marked_with: marked,
                around,
            }
        }
        ConditionData::EnemyUnitWithin { within_mm } => Condition::EnemyUnitWithin {
            within_mm: within(*within_mm, errors),
        },
        ConditionData::SummonsAtLeast { unit, count } => {
            let kind = own_unit(class, unit, at, errors)?;
            let most = most_units(kind);
            if *count == 0 || *count > most {
                errors.push(format!(
                    "{at}: `count` is {count}, must be 1 to the {} most `{unit}` can be ({most})",
                    class.id()
                ));
            }
            Condition::SummonsAtLeast {
                kind,
                count: *count,
            }
        }
        ConditionData::SummonNearTarget { unit, within_mm } => Condition::SummonNearTarget {
            kind: own_unit(class, unit, at, errors)?,
            within_mm: within(*within_mm, errors),
        },
        ConditionData::AnchorsAtLeast { anchor, count } => {
            let kind = own_anchor(class, anchor, at, errors)?;
            anchor_count(kind, *count, anchor, at, errors);
            Condition::AnchorsAtLeast {
                kind,
                count: *count,
            }
        }
        ConditionData::AnchorsBelow { anchor, count } => {
            let kind = own_anchor(class, anchor, at, errors)?;
            anchor_count(kind, *count, anchor, at, errors);
            Condition::AnchorsBelow {
                kind,
                count: *count,
            }
        }
        ConditionData::EnemyNearAnchor {
            anchor,
            within_mm,
            at_least,
        } => {
            if !(1..=MAX_ENEMIES).contains(at_least) {
                errors.push(format!(
                    "{at}: `at_least` is {at_least}, must be 1 to {MAX_ENEMIES}"
                ));
            }
            Condition::EnemyNearAnchor {
                kind: own_anchor(class, anchor, at, errors)?,
                within_mm: within(*within_mm, errors),
                at_least: *at_least,
            }
        }
        ConditionData::AnchorNearTarget { anchor, within_mm } => Condition::AnchorNearTarget {
            kind: own_anchor(class, anchor, at, errors)?,
            within_mm: within(*within_mm, errors),
        },
        ConditionData::CompanionOrder { order } | ConditionData::CompanionOrderNot { order } => {
            let has_companion = CombatData::embedded()
                .class_of(class)
                .is_some_and(|file| file.units.iter().any(|unit| unit.companion.is_some()));
            if !has_companion {
                errors.push(format!("{at}: the `{}` class has no companion", class.id()));
            }
            if matches!(data, ConditionData::CompanionOrder { .. }) {
                Condition::CompanionOrder(*order)
            } else {
                Condition::CompanionOrderNot(*order)
            }
        }
        ConditionData::NoFreeEnemyWithin { within_mm } => Condition::NoFreeEnemyWithin {
            within_mm: within(*within_mm, errors),
        },
        ConditionData::InCombat => Condition::InCombat,
        ConditionData::OutOfCombat => Condition::OutOfCombat,
        ConditionData::HasBond => Condition::HasBond,
        ConditionData::LacksBond => Condition::LacksBond,
        ConditionData::OnBeat => {
            let keeps = ability.is_some_and(|ability| {
                let def = ability.spell();
                def.school.is_some()
                    && def.gcd != arena_sim::spells::GcdType::OffGcd
                    && arena_sim::spells::class_kit(class).beat_window > 0
            });
            if !keeps {
                errors.push(format!(
                    "{at}: `OnBeat` needs a rule whose ability keeps the beat (on the global cooldown, with a school, in a class with a beat)"
                ));
            }
            Condition::OnBeat
        }
        ConditionData::TargetDrAllows { at_least_percent } => {
            if !ability.is_some_and(|ability| controls_of(ability).next().is_some()) {
                errors.push(format!(
                    "{at}: `TargetDrAllows` needs a rule whose ability leaves a crowd control"
                ));
            }
            Condition::TargetDrAllows {
                at_least_percent: percent(*at_least_percent, 1, 100, errors),
            }
        }
        ConditionData::PartnerBeyond { mm } => Condition::PartnerBeyond {
            mm: distance(Some(*mm), &None, errors)?,
        },
    })
}

/// The anchor kind `id` of `class`'s own `[[anchors]]`, or an error.
fn own_anchor(class: Class, id: &str, at: &str, errors: &mut Vec<String>) -> Option<AnchorKind> {
    let own = CombatData::embedded()
        .class_of(class)
        .is_some_and(|file| file.anchors.iter().any(|anchor| anchor.id == id));
    match AnchorKind::named(id) {
        Some(kind) if own => Some(kind),
        Some(_) => {
            errors.push(format!(
                "{at}: `anchor`: `{id}` is not an anchor of the `{}` class",
                class.id()
            ));
            None
        }
        None => {
            errors.push(format!("{at}: `anchor`: unknown anchor `{id}`"));
            None
        }
    }
}

/// Checks an anchor count: 1 to the most of `kind` one owner can hold.
fn anchor_count(kind: AnchorKind, count: u32, id: &str, at: &str, errors: &mut Vec<String>) {
    let most = kind.kit().max_cap();
    if count == 0 || count as usize > most {
        errors.push(format!(
            "{at}: `count` is {count}, must be 1 to the most `{id}` anchors one owner holds ({most})"
        ));
    }
}

/// The unit `id` of `class`'s own `[[units]]`, or an error.
fn own_unit(class: Class, id: &str, at: &str, errors: &mut Vec<String>) -> Option<SummonId> {
    let own = CombatData::embedded()
        .class_of(class)
        .is_some_and(|file| file.units.iter().any(|unit| unit.id == id));
    match SummonId::named(id) {
        Some(kind) if own => Some(kind),
        Some(_) => {
            errors.push(format!(
                "{at}: `unit`: `{id}` is not a unit of the `{}` class",
                class.id()
            ));
            None
        }
        None => {
            errors.push(format!("{at}: `unit`: unknown unit `{id}`"));
            None
        }
    }
}

/// The most of `kind` one owner can have: its cap with every raise.
fn most_units(kind: SummonId) -> u32 {
    let unit = kind.unit();
    unit.cap + unit.cap_raised_by.iter().map(|(_, add)| add).sum::<u32>()
}

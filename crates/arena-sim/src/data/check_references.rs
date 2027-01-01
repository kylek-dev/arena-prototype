//! Checks that every name in the data (an ability, a unit, a resource)
//! means something, across all classes.

use super::*;

/// Checks the ability ids that conditions, count scaling and passives name
/// (ADR 0098): each is defined, a named aura is one its ability leaves, and
/// a passive's ability is in its class's kit. Also checks the passives'
/// own values, ids and the one-`GlobalCooldown` rule.
pub(super) fn validate_references(
    classes: &[(&str, ClassData)],
    (combat_path, shared): (&str, &[AbilityData]),
    spells: &[(Option<usize>, usize)],
    keys: &BTreeMap<String, SpellId>,
    kits: &[Vec<SpellId>],
    rules: Option<&CombatRules>,
    errors: &mut Vec<String>,
) {
    let ability_of = |id: &str| {
        keys.get(id).map(|spell| match spells[spell.index()] {
            (Some(class), ability) => &classes[class].1.abilities[ability],
            (None, ability) => &shared[ability],
        })
    };
    let aura = |id: &String, at: &str, field: &str, errors: &mut Vec<String>| match ability_of(id) {
        None => errors.push(format!(
            "{at}: `{field}` names `{id}`, which no class file defines"
        )),
        Some(ability) if !ability.leaves_aura() => errors.push(format!(
            "{at}: `{field}` names `{id}`, which leaves no aura"
        )),
        Some(_) => {}
    };
    let every = classes
        .iter()
        .flat_map(|(path, class)| {
            class.abilities.iter().map(move |ability| {
                (
                    format!("{path}: class `{}` ability `{}`", class.id, ability.id),
                    ability,
                )
            })
        })
        .chain(shared.iter().map(|ability| {
            (
                format!("{combat_path}: shared ability `{}`", ability.id),
                ability,
            )
        }));
    {
        for (at, ability) in every {
            let mut named = Vec::new();
            for condition in ability
                .conditions
                .iter()
                .chain(ability.area.iter().flat_map(|area| &area.filters))
            {
                condition_abilities(condition, &mut named);
            }
            for effect in &ability.effects {
                if let EffectData::Conditional { condition, .. } = effect {
                    condition_abilities(condition, &mut named);
                }
            }
            for effect in ability.leaves() {
                if let EffectData::RefreshAura { ability } = effect {
                    named.push(ability);
                }
            }
            for id in named {
                aura(id, &at, "ability", errors);
            }
            // A damage modifier's exempt ability exists.
            for effect in ability.leaves() {
                if let EffectData::DamageDone {
                    except_ability: Some(id),
                    ..
                } = effect
                    && ability_of(id).is_none()
                {
                    errors.push(format!(
                        "{at}: `except_ability` names `{id}`, which no class file defines"
                    ));
                }
            }
            // The zone damage is shared in lies on the ground (ADR 0231).
            if let Some(share) = &ability.zone_share
                && ability_of(&share.zone)
                    .is_none_or(|other| other.area.as_ref().is_none_or(|area| area.zone.is_none()))
            {
                errors.push(format!(
                    "{at}: `zone_share.zone` names `{}`, which leaves no ground zone",
                    share.zone
                ));
            }
            for effect in ability.leaves() {
                if let EffectData::TickAura { ability: id } = effect
                    && ability_of(id).is_none_or(|other| {
                        other.passive
                            || !other
                                .leaves()
                                .iter()
                                .any(|leaf| matches!(leaf, EffectData::DamageOverTime { .. }))
                    })
                {
                    errors.push(format!(
                        "{at}: `TickAura` names `{id}`, which deals no damage over time"
                    ));
                }
            }
            // What a stance shows while it is off is never cast (ADR 0231).
            for effect in ability.leaves() {
                if let EffectData::Stance { rest: Some(id) } = effect
                    && ability_of(id).is_none_or(|other| !other.passive)
                {
                    errors.push(format!(
                        "{at}: `Stance` rests in `{id}`, which is no passive ability of its class"
                    ));
                }
            }
            // What a consume takes deals damage over time (ADR 0116).
            for effect in ability.leaves() {
                if let EffectData::ConsumeAura { ability: id, .. } = effect {
                    match ability_of(id) {
                        None => errors.push(format!(
                            "{at}: `ability` names `{id}`, which no class file defines"
                        )),
                        Some(other)
                            if !other
                                .leaves()
                                .iter()
                                .any(|leaf| leaf.leaves_debuff() && leaf.lasts()) =>
                        {
                            errors.push(format!(
                                "{at}: `ConsumeAura` names `{id}`, which leaves no debuff"
                            ));
                        }
                        Some(_) => {}
                    }
                }
            }
            // Another ability's aura (ADR 0118): in a zone rule (Fume
            // Flask) or among the ability's own effects, a `Conditional`'s
            // branches included (amended for Hollow Rend giving Gloomscar),
            // never in a channel's completion, a proc or a trigger; a plain
            // lasting effect of it (damage or healing over time, a slow or
            // a modifier; not a finisher's), harmful only toward enemies
            // and helpful only toward friends.
            let is_apply = |effect: &&EffectData| matches!(effect, EffectData::ApplyAura { .. });
            let own: Vec<&EffectData> = ability
                .effects
                .iter()
                .flat_map(|effect| match effect {
                    EffectData::Conditional {
                        then, otherwise, ..
                    } => then.iter().chain(otherwise).collect::<Vec<_>>(),
                    other => vec![other],
                })
                .filter(is_apply)
                .collect();
            let placed = ability
                .effects
                .iter()
                .chain(ability.completion_effects())
                .flat_map(EffectData::leaves)
                .filter(is_apply)
                .count();
            // A proc's own (never one that deals damage over time).
            let fired = ability
                .effects
                .iter()
                .filter_map(|effect| match effect {
                    EffectData::Proc { effects, .. } => Some(effects),
                    _ => None,
                })
                .flatten()
                .filter(is_apply)
                .filter(|effect| match effect {
                    EffectData::ApplyAura { ability, effect } => ability_of(ability)
                        .and_then(|other| other.leaves().get(usize::from(*effect)).copied())
                        .is_none_or(|leaf| !matches!(leaf, EffectData::DamageOverTime { .. })),
                    _ => false,
                })
                .count();
            if placed > own.len() + fired {
                errors.push(format!(
                    "{at}: `ApplyAura` lands only from the ability's own effects, a ground zone's rule or a proc (there no damage over time)"
                ));
            }
            if !own.is_empty() && ability.area.is_none() && either_side(ability.target_type) {
                errors.push(format!(
                    "{at}: `ApplyAura` is not for an ability that targets an enemy or a friend"
                ));
            }
            let own_enemies = match &ability.area {
                Some(area) => area.affects == Side::Enemies,
                None => ability.target_type == TargetType::Enemy,
            };
            let given = ability
                .area
                .iter()
                .flat_map(|area| area.zone.iter().map(move |zone| (area, zone)))
                .flat_map(|(area, zone)| {
                    zone.rules.iter().flat_map(move |rule| {
                        let enemies = rule.affects.unwrap_or(area.affects) == Side::Enemies;
                        rule.effects.iter().map(move |effect| (effect, enemies))
                    })
                })
                .chain(own.iter().map(|effect| (*effect, own_enemies)))
                // A proc's reach its bearer or a friend unless it answers
                // the event's other unit, a renewal's its caster.
                .chain(ability.leaves().into_iter().flat_map(|effect| {
                    let (fired, enemies): (&[EffectData], bool) = match effect {
                        EffectData::Proc {
                            effects, to, on, ..
                        } => (
                            effects,
                            *to == ProcRecipient::Other && *on != ProcTrigger::OnAllyLow,
                        ),
                        _ => (&[], false),
                    };
                    fired.iter().map(move |effect| (effect, enemies))
                }))
                .chain(ability.rewards().into_iter().map(|effect| (effect, false)));
            for (effect, at_enemies) in given {
                let EffectData::ApplyAura {
                    ability: ref id,
                    effect: index,
                } = *effect
                else {
                    continue;
                };
                let Some(other) = ability_of(id) else {
                    errors.push(format!(
                        "{at}: `ApplyAura` names `{id}`, which no class file defines"
                    ));
                    continue;
                };
                let leaves = other.leaves();
                match leaves.get(usize::from(index)).copied() {
                    Some(
                        leaf @ (EffectData::DamageOverTime { .. }
                        | EffectData::HealOverTime { .. }
                        | EffectData::MovementSpeed { .. }
                        | EffectData::DamageDone { .. }
                        | EffectData::DamageTaken { .. }
                        | EffectData::HealingDone { .. }
                        | EffectData::HealingTaken { .. }
                        | EffectData::ResourceRates { .. }
                        | EffectData::Mark { .. }
                        | EffectData::ModifyAbilities {
                            cooldown_ms: None, ..
                        }),
                    ) if leaf.per_spent() == 0 => {
                        if leaf.leaves_debuff() != at_enemies {
                            errors.push(format!(
                                "{at}: `ApplyAura` gives `{id}` effect {index}, which {}",
                                if leaf.leaves_debuff() {
                                    "harms: it reaches enemies only"
                                } else {
                                    "helps: it reaches friends only"
                                }
                            ));
                        }
                    }
                    _ => errors.push(format!(
                        "{at}: `ApplyAura` names `{id}` effect {index}, which is no damage or healing over time, slow, mark or modifier (of abilities without `cooldown_ms`) of it (counted from 0 among its effects)"
                    )),
                }
            }
            // The abilities ADR 0114's rules name: any class's (or a shared
            // one), and for `while_aura`, `unless_aura` and `free_at_aura`
            // one that leaves an aura.
            let exists = |id: &String, field: &str, errors: &mut Vec<String>| {
                if !keys.contains_key(id.as_str()) {
                    errors.push(format!(
                        "{at}: `{field}` names `{id}`, which no class file defines"
                    ));
                }
            };
            for effect in ability.leaves() {
                match effect {
                    EffectData::Proc {
                        abilities,
                        while_aura,
                        unless_aura,
                        ..
                    } => {
                        for id in abilities {
                            exists(id, "abilities", errors);
                        }
                        for id in while_aura.iter().chain(unless_aura) {
                            aura(id, &at, "while_aura", errors);
                        }
                    }
                    EffectData::Levels {
                        top, gain, lose, ..
                    } => {
                        for change in top {
                            exists(&change.ability, "top", errors);
                            if let Some(id) = bearing(change.splash.as_ref()) {
                                aura(id, &at, "splash.bearing", errors);
                            }
                        }
                        for gain in gain {
                            match gain {
                                LevelGainData::Kept { abilities, .. } => {
                                    for id in abilities {
                                        aura(id, &at, "abilities", errors);
                                    }
                                }
                                LevelGainData::Vented { abilities, .. }
                                | LevelGainData::Used { abilities } => {
                                    for id in abilities {
                                        exists(id, "abilities", errors);
                                    }
                                }
                            }
                        }
                        for loss in lose {
                            if let LevelLossData::RanOut { abilities, .. } = loss {
                                for id in abilities {
                                    aura(id, &at, "abilities", errors);
                                }
                            }
                        }
                    }
                    EffectData::ModifyAbilities {
                        abilities,
                        tags,
                        cooldown_ms,
                        spread,
                        each,
                        splash,
                        ..
                    } => {
                        for id in bearing(splash.as_ref()).into_iter().chain(
                            each.iter()
                                .filter_map(|change| bearing(change.splash.as_ref())),
                        ) {
                            aura(id, &at, "splash.bearing", errors);
                        }
                        for id in abilities {
                            exists(id, "abilities", errors);
                        }
                        for change in each {
                            exists(&change.ability, "each", errors);
                        }
                        let mut every = classes
                            .iter()
                            .flat_map(|(_, class)| &class.abilities)
                            .chain(shared);
                        // One that only turns on `Empowered` branches
                        // names an ability with one (ADR 0114, M56:
                        // Roar of the Stands and Vaulting Strike).
                        if (!abilities.is_empty() || !tags.is_empty())
                            && !modifies_directly(effect)
                            && !ability_empowers(ability)
                            && !every.clone().any(|other| {
                                ability_empowers(other)
                                    && (abilities.contains(&other.id)
                                        || other.tags.iter().any(|tag| tags.contains(tag)))
                            })
                        {
                            errors.push(format!(
                                "{at}: a `ModifyAbilities` changes nothing: give `instant`, `amount_percent`, `cost_percent`, `cooldown_ms`, `splash`, `pay_health_in` or `spread`, or name abilities with an `Empowered` condition"
                            ));
                        }
                        // A spread change names a spreading ability (ADR
                        // 0116).
                        if spread.is_some()
                            && !every.clone().any(|other| {
                                other.spread.is_some()
                                    && (abilities.contains(&other.id)
                                        || other.tags.iter().any(|tag| tags.contains(tag)))
                            })
                        {
                            errors.push(format!(
                                "{at}: `spread` changes abilities that spread: name one with `spread`"
                            ));
                        }
                        for tag in tags {
                            if !every.clone().any(|other| other.tags.contains(tag)) {
                                errors.push(format!(
                                    "{at}: `tags` names `{tag}`, which no ability carries"
                                ));
                            }
                        }
                        // A cooldown change leaves abilities with charges
                        // alone (their charges recharge by their own
                        // cooldown): naming one is an error.
                        if cooldown_ms.is_some()
                            && let Some(charged) = every.find(|other| {
                                other.charges.is_some_and(|charges| charges > 0)
                                    && (abilities.contains(&other.id)
                                        || other.tags.iter().any(|tag| tags.contains(tag)))
                            })
                        {
                            errors.push(format!(
                                "{at}: `cooldown_ms` names `{}`, which has charges: a cooldown change leaves charges alone",
                                charged.id
                            ));
                        }
                    }
                    EffectData::ReduceCooldown { abilities, .. } => {
                        for id in abilities {
                            exists(id, "abilities", errors);
                        }
                    }
                    _ => {}
                }
            }
            if let Some(shared_cooldown) = &ability.shared_cooldown {
                for id in &shared_cooldown.abilities {
                    exists(id, "shared_cooldown.abilities", errors);
                }
            }
            if let Some(id) = &ability.free_at_aura {
                aura(id, &at, "free_at_aura", errors);
            }
            for effect in ability.leaves() {
                let (EffectData::Damage {
                    amount,
                    scale: Some(scale),
                    ..
                }
                | EffectData::Heal {
                    amount,
                    scale: Some(scale),
                    ..
                }) = effect
                else {
                    continue;
                };
                let at = format!("{at} `scale`");
                if scale.percent > 0 {
                    check_range(scale.percent, 1, 1_000, &at, "percent", errors);
                    if scale.per_aura > 0 {
                        errors.push(format!("{at}: give `per_aura` or `percent`, not both"));
                    }
                } else {
                    check_range(scale.per_aura, 1, MAX_AMOUNT, &at, "per_aura", errors);
                }
                if let Some(max) = scale.max {
                    check_range(max, *amount, MAX_AMOUNT, &at, "max", errors);
                }
                if scale.auras.is_empty() {
                    errors.push(format!("{at}: `auras` is empty"));
                }
                for (index, id) in scale.auras.iter().enumerate() {
                    if scale.auras[..index].contains(id) {
                        errors.push(format!("{at}: `auras` names `{id}` twice"));
                    }
                    aura(id, &at, "auras", errors);
                }
            }
        }
    }
    let max_damage = rules.map_or(1_000, |rules| {
        rules.modifier_limits.max_damage_percent.max(1) as u32
    });
    let mut ids: BTreeMap<&str, &str> = BTreeMap::new();
    for (index, (path, class)) in classes.iter().enumerate() {
        let at = format!("{path}: class `{}`", class.id);
        // The abilities gain rules name (ADR 0108): any class's, or a
        // shared one; `while_aura` and `unless_aura` one that leaves an
        // aura.
        let gain_names = |gain: &GainData, at: &str, errors: &mut Vec<String>| {
            for id in &gain.abilities {
                if !keys.contains_key(id.as_str()) {
                    errors.push(format!(
                        "{at}: `abilities` names `{id}`, which no class file defines"
                    ));
                }
            }
            // A cap names an ability the rule counts (ADR 0113).
            for cap in &gain.caps {
                if !keys.contains_key(cap.ability.as_str()) {
                    errors.push(format!(
                        "{at}: `caps` names `{}`, which no class file defines",
                        cap.ability
                    ));
                } else if !gain.abilities.is_empty() && !gain.abilities.contains(&cap.ability) {
                    errors.push(format!(
                        "{at}: `caps` names `{}`, which the rule's `abilities` leave out",
                        cap.ability
                    ));
                }
            }
            if let Some(id) = &gain.while_aura {
                aura(id, at, "while_aura", errors);
            }
            if let Some(id) = &gain.from_aura {
                aura(id, at, "from_aura", errors);
            }
            if let Some(id) = &gain.unless_aura {
                aura(id, at, "unless_aura", errors);
                if gain.while_aura.as_ref() == Some(id) {
                    errors.push(format!(
                        "{at}: `while_aura` and `unless_aura` both name `{id}`: it never fires"
                    ));
                }
            }
        };
        for resource in &class.resources {
            for gain in &resource.gains {
                gain_names(
                    gain,
                    &format!("{at} resource `{}` gain `{:?}`", resource.id, gain.trigger),
                    errors,
                );
            }
        }
        for passive in &class.passives {
            let at = format!("{at} passive `{}`", passive.id);
            if passive.id.trim().is_empty() {
                errors.push(format!("{at}: `id` is empty"));
            } else if let Some(other) = ids.insert(&passive.id, path) {
                errors.push(format!("{at}: `id` is defined twice (also in {other})"));
            }
            if passive.name.trim().is_empty() {
                errors.push(format!("{at}: `name` is empty"));
            }
            if let Some(text) = &passive.text {
                if text.trim().is_empty() {
                    errors.push(format!("{at}: `text` is empty"));
                }
                if text.len() > crate::tooltip::MAX_TOOLTIP_CHARS {
                    errors.push(format!(
                        "{at}: `text` is longer than {} bytes",
                        crate::tooltip::MAX_TOOLTIP_CHARS
                    ));
                }
                if text.contains(['{', '}']) {
                    errors.push(format!("{at}: `text` has no placeholders to fill"));
                }
            }
            // A kit rule (the Wildkeeper's Through the Hound: the `relay` of
            // four heals) lists none; every other passive one to four.
            if passive.kit_rule {
                if !passive.effects.is_empty() {
                    errors.push(format!("{at}: a `kit_rule` passive lists no `effects`"));
                }
            } else if passive.effects.is_empty()
                || passive.effects.len() > crate::auras::MAX_SPELL_EFFECTS
            {
                errors.push(format!(
                    "{at}: `effects` must list 1 to {} (none only with `kit_rule = true`)",
                    crate::auras::MAX_SPELL_EFFECTS
                ));
            }
            for effect in &passive.effects {
                let in_kit = |id: &String, errors: &mut Vec<String>| match keys.get(id.as_str()) {
                    Some(spell) if kits[index].contains(spell) => {}
                    _ => errors.push(format!(
                        "{at}: `ability` `{id}` is not in class `{}`'s kit",
                        class.id
                    )),
                };
                match effect {
                    PassiveEffectData::SpellDamage { ability, percent } => {
                        in_kit(ability, errors);
                        check_range(*percent, 1, max_damage, &at, "percent", errors);
                    }
                    PassiveEffectData::CategoryDamage { percent, .. } => {
                        check_range(*percent, 1, max_damage, &at, "percent", errors);
                    }
                    PassiveEffectData::AmbushDamage { percent } => {
                        check_range(*percent, 1, max_damage, &at, "percent", errors);
                    }
                    PassiveEffectData::AmbushUnparried => {}
                    PassiveEffectData::TargetAurasDamage { auras, percent, .. } => {
                        check_range(*percent, 1, max_damage, &at, "percent", errors);
                        if auras.is_empty() {
                            errors.push(format!("{at}: `auras` is empty"));
                        }
                        for (place, ability) in auras.iter().enumerate() {
                            if auras[..place].contains(ability) {
                                errors.push(format!("{at}: `auras` names `{ability}` twice"));
                            }
                            in_kit(ability, errors);
                            if ability_of(ability).is_some_and(|data| !data.leaves_aura()) {
                                errors.push(format!(
                                    "{at}: `auras` names `{ability}`, which leaves no aura"
                                ));
                            }
                        }
                    }
                    PassiveEffectData::CastWhileMoving { ability } => in_kit(ability, errors),
                    PassiveEffectData::GlobalCooldown { percent } => {
                        check_range(*percent, 50, 200, &at, "percent", errors);
                        if *percent == 100 {
                            errors.push(format!("{at}: `percent` 100 changes nothing"));
                        }
                    }
                    PassiveEffectData::HealingDone {
                        percent,
                        missing_health,
                        ..
                    } => {
                        validate_healing_done(*percent, missing_health.as_ref(), rules, &at, errors)
                    }
                    // A passive ability of the kit whose procs have no
                    // duration (ADR 0114).
                    PassiveEffectData::Proc { ability } => {
                        in_kit(ability, errors);
                        match ability_of(ability) {
                            Some(data) if !data.passive => errors.push(format!(
                                "{at}: `ability` `{ability}` is not a `passive` ability"
                            )),
                            Some(data)
                                if !data.effects.iter().any(|effect| {
                                    matches!(
                                        effect,
                                        EffectData::Proc {
                                            duration_ms: None,
                                            ..
                                        }
                                    )
                                }) =>
                            {
                                errors.push(format!(
                                    "{at}: `ability` `{ability}` has no `Proc` without `duration_ms`"
                                ))
                            }
                            _ => {}
                        }
                    }
                    // A passive ability of the kit that is a counter; the
                    // resources it follows are the class's (ADR 0231).
                    PassiveEffectData::Levels { ability } => {
                        in_kit(ability, errors);
                        let Some(data) = ability_of(ability) else {
                            continue;
                        };
                        let Some(EffectData::Levels { gain, lose, .. }) = data.effects.first()
                        else {
                            errors.push(format!(
                                "{at}: `ability` `{ability}` has no `Levels` effect"
                            ));
                            continue;
                        };
                        let gains = gain.iter().filter_map(|gain| match gain {
                            LevelGainData::Vented {
                                resource, at_least, ..
                            } => Some((resource, *at_least)),
                            _ => None,
                        });
                        let losses = lose.iter().filter_map(|loss| match loss {
                            LevelLossData::Reached {
                                resource, at_least, ..
                            } => Some((resource, *at_least)),
                            _ => None,
                        });
                        for (resource, at_least) in gains.chain(losses) {
                            match class.resources.iter().find(|held| held.id == *resource) {
                                Some(held) => {
                                    check_range(at_least, 1, held.max, &at, "at_least", errors)
                                }
                                None => errors.push(format!(
                                    "{at}: `resource` `{resource}` is not a resource of class `{}`",
                                    class.id
                                )),
                            }
                        }
                    }
                    PassiveEffectData::ResourceGain { resource, gain } => {
                        match class.resources.iter().find(|held| held.id == *resource) {
                            Some(held) => validate_gain(class, held, gain, &at, errors),
                            None => errors.push(format!(
                                "{at}: `resource` `{resource}` is not a resource of class `{}`",
                                class.id
                            )),
                        }
                        gain_names(gain, &at, errors);
                    }
                    PassiveEffectData::ResourcePower {
                        resource,
                        every,
                        damage_done,
                        damage_taken,
                        while_aura,
                        unless_aura,
                    } => {
                        for (id, field) in
                            [(while_aura, "while_aura"), (unless_aura, "unless_aura")]
                        {
                            if let Some(id) = id {
                                aura(id, &at, field, errors);
                            }
                        }
                        let Some(held) = class.resources.iter().find(|held| held.id == *resource)
                        else {
                            errors.push(format!(
                                "{at}: `resource` `{resource}` is not a resource of class `{}`",
                                class.id
                            ));
                            continue;
                        };
                        check_range(*every, 1, held.max, &at, "every", errors);
                        if *damage_done == 0 && *damage_taken == 0 {
                            errors.push(format!(
                                "{at}: changes nothing: give `damage_done` or `damage_taken`"
                            ));
                        }
                        // All of it together stays within the limits, so
                        // the passive alone is never clamped.
                        let steps = i64::from(held.max / (*every).max(1));
                        let min =
                            rules.map_or(-100, |rules| rules.modifier_limits.min_damage_percent);
                        let max =
                            rules.map_or(1_000, |rules| rules.modifier_limits.max_damage_percent);
                        for (field, percent) in
                            [("damage_done", damage_done), ("damage_taken", damage_taken)]
                        {
                            let full = i64::from(*percent) * steps;
                            if !(i64::from(min)..=i64::from(max)).contains(&full) {
                                errors.push(format!(
                                    "{at}: `{field}` is {full}% at a full `{resource}`, must be {min} to {max}"
                                ));
                            }
                        }
                    }
                    // Checked with the units (ADR 0111).
                    PassiveEffectData::Companion { .. } => {}
                    PassiveEffectData::Threshold {
                        resource,
                        at_least,
                        ability,
                        unless_aura,
                    } => {
                        if let Some(id) = unless_aura {
                            aura(id, &at, "unless_aura", errors);
                        }
                        match class.resources.iter().find(|held| held.id == *resource) {
                            Some(held) => {
                                check_range(*at_least, 1, held.max, &at, "at_least", errors)
                            }
                            None => errors.push(format!(
                                "{at}: `resource` `{resource}` is not a resource of class `{}`",
                                class.id
                            )),
                        }
                        in_kit(ability, errors);
                        if ability_of(ability).is_some_and(|data| !data.passive) {
                            errors.push(format!(
                                "{at}: `ability` `{ability}` is not a `passive` ability"
                            ));
                        }
                    }
                }
            }
        }
        // One per-second cap per resource (ADR 0114): its window counts
        // that rule's gains.
        for resource in &class.resources {
            let capped = resource
                .gains
                .iter()
                .chain(
                    class
                        .passives
                        .iter()
                        .flat_map(|passive| &passive.effects)
                        .filter_map(|effect| match effect {
                            PassiveEffectData::ResourceGain { resource: of, gain }
                                if *of == resource.id =>
                            {
                                Some(gain)
                            }
                            _ => None,
                        }),
                )
                .filter(|gain| gain.per_second.is_some())
                .count();
            if capped > 1 {
                errors.push(format!(
                    "{at}: resource `{}` has {capped} gain rules with `per_second`; one at most",
                    resource.id
                ));
            }
        }
        let gcd_passives = class
            .includes
            .iter()
            .filter(|_| class.takes_included_passives())
            .filter_map(|id| classes.iter().find(|(_, other)| other.id == *id))
            .map(|(_, other)| other)
            .chain(std::iter::once(class))
            .flat_map(|class| &class.passives)
            .flat_map(|passive| &passive.effects)
            .filter(|effect| matches!(effect, PassiveEffectData::GlobalCooldown { .. }))
            .count();
        if gcd_passives > 1 {
            errors.push(format!(
                "{at}: {gcd_passives} `GlobalCooldown` passives; a class may have one, its includes counted"
            ));
        }
    }
}

/// The aura a splash asks of whom it reaches, if it asks for one.
fn bearing(splash: Option<&SplashData>) -> Option<&String> {
    splash?.bearing.as_ref()
}

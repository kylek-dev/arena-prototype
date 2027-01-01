//! Checks of an ability: its numbers, area, zone, spread and channel.

use super::*;

/// Gives every ability its [`SpellId`] (ADR 0093): the class files in
/// order, then each file's abilities in order, from 0, then the shared
/// abilities of `combat.toml` (ADR 0104). Every id is defined exactly once,
/// and there are at most [`MAX_SPELLS`].
#[allow(clippy::type_complexity)]
pub(super) fn index_spells(
    classes: &[(&str, ClassData)],
    (combat_path, shared): (&str, &[AbilityData]),
    errors: &mut Vec<String>,
) -> Option<(Vec<(Option<usize>, usize)>, BTreeMap<String, SpellId>)> {
    let mut spells: Vec<(Option<usize>, usize)> = Vec::new();
    let mut keys: BTreeMap<String, SpellId> = BTreeMap::new();
    let before = errors.len();
    let owned = classes
        .iter()
        .enumerate()
        .flat_map(|(class_index, (path, class))| {
            class
                .abilities
                .iter()
                .enumerate()
                .map(move |(index, ability)| {
                    (
                        format!("{path}: class `{}` ability `{}`", class.id, ability.id),
                        Some(class_index),
                        index,
                        ability,
                    )
                })
        });
    let common = shared.iter().enumerate().map(|(index, ability)| {
        (
            format!("{combat_path}: shared ability `{}`", ability.id),
            None,
            index,
            ability,
        )
    });
    for (at, owner, ability_index, ability) in owned.chain(common) {
        if ability.id.trim().is_empty() {
            errors.push(format!("{at}: `id` is empty"));
            continue;
        }
        if let Some(other) = keys.get(&ability.id) {
            let other_path = spells[other.index()]
                .0
                .map_or(combat_path, |class| classes[class].0);
            errors.push(format!(
                "{at}: `id` is defined twice (also in {other_path})"
            ));
            continue;
        }
        if spells.len() == MAX_SPELLS {
            errors.push(format!(
                "{at}: more than {MAX_SPELLS} abilities in all the class files"
            ));
            continue;
        }
        keys.insert(ability.id.clone(), SpellId::new(spells.len() as u16));
        spells.push((owner, ability_index));
    }
    (errors.len() == before).then_some((spells, keys))
}

/// Checks one ability of `class`, or a shared ability (`None`, ADR 0104);
/// `at` names it in errors.
pub(super) fn validate_ability(
    class: Option<&ClassData>,
    ability: &AbilityData,
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    let at = at.to_owned();
    if ability.name.trim().is_empty() {
        errors.push(format!("{at}: `name` is empty"));
    }
    // Its tooltip template (ADR 0121): every placeholder known and filled
    // by this ability's data.
    if let Some(template) = &ability.tooltip {
        for error in crate::tooltip::check(template, ability, class) {
            errors.push(format!("{at}: `tooltip`: {error}"));
        }
    }
    // Its spell visual (ADR 0122): a registry key in the icon id's form;
    // the client checks that its registry has it.
    if let Some(vfx) = ability.vfx_id.as_deref()
        && !is_vfx_id(vfx)
    {
        errors.push(format!(
            "{at}: `vfx_id` `{vfx}` must be lowercase letters and digits in words joined by single hyphens, starting with a letter, at most {MAX_VFX_ID_CHARS} characters"
        ));
    }
    check_cost(class, ability, &at, errors);
    check_time(ability.cast_time_ms, false, &at, "cast_time_ms", errors);
    check_time(ability.cooldown_ms, false, &at, "cooldown_ms", errors);
    match (ability.gcd, ability.gcd_ms) {
        (Gcd::Custom, Some(ms)) => {
            check_time(ms, true, &at, "gcd_ms", errors);
            if let Some(base) = rules.map(|rules| rules.gcd_ms)
                && ms > base.saturating_mul(2)
            {
                errors.push(format!(
                    "{at}: `gcd_ms` {ms} ms is more than twice the global cooldown ({base} ms)"
                ));
            }
        }
        (Gcd::Custom, None) => errors.push(format!("{at}: `gcd = \"Custom\"` needs `gcd_ms`")),
        (_, Some(_)) => errors.push(format!("{at}: `gcd_ms` is only for `gcd = \"Custom\"`")),
        _ => {}
    }
    // Out of combat an ability with a combat cooldown may be free (ADR
    // 0112: Draw the Veil).
    if ability.gcd == Gcd::Off
        && ability.cooldown_ms == 0
        && ability.cast_time_ms == 0
        && !ability.passive
        && ability.combat_cooldown_ms.is_none()
    {
        errors.push(format!(
            "{at}: `cooldown_ms` is 0 on an instant off the global cooldown, so it could fire every tick"
        ));
    }
    // Stealth rules of the ability itself (ADR 0112).
    if let Some(ms) = ability.combat_cooldown_ms {
        check_time(ms, true, &at, "combat_cooldown_ms", errors);
        if ability.cast_time_ms > 0 {
            errors.push(format!(
                "{at}: `combat_cooldown_ms` is for an instant ability"
            ));
        }
    }
    if ability.instant_in_stealth && ability.cast_time_ms == 0 {
        errors.push(format!(
            "{at}: `instant_in_stealth` is for a timed ability (`cast_time_ms` above 0)"
        ));
    }
    if (ability.keeps_stealth
        || ability.instant_in_stealth
        || ability.combat_cooldown_ms.is_some()
        || ability.toggle.is_some())
        && ability.passive
    {
        errors.push(format!("{at}: a passive ability has no stealth rules"));
    }
    // A toggle (ADR 0146): an instant `Self` stealth with a plain cooldown.
    if let Some(toggle) = &ability.toggle {
        check_time(toggle.after_ms, false, &at, "toggle.after_ms", errors);
        check_time(toggle.cooldown_ms, true, &at, "toggle.cooldown_ms", errors);
        let stealth = ability
            .effects
            .iter()
            .any(|effect| matches!(effect, EffectData::Stealth { .. }));
        if !stealth || ability.target_type != TargetType::SelfTarget {
            errors.push(format!(
                "{at}: `toggle` is for a `Self` ability with a `Stealth` effect"
            ));
        }
        if ability.cast_time_ms > 0 || ability.charges.is_some() || ability.channel.is_some() {
            errors.push(format!(
                "{at}: `toggle` is for an instant ability without charges"
            ));
        }
        if let Some(icon) = toggle.icon_id.as_deref()
            && !is_icon_id(icon)
        {
            errors.push(format!(
                "{at}: `toggle.icon_id` `{icon}` must be lowercase letters and digits in words joined by single hyphens, starting with a letter, at most {MAX_ICON_ID_CHARS} characters"
            ));
        }
    }
    // What does not stop it (ADR 0104), each named once; the type itself
    // admits only what stops casts.
    for (index, hindrance) in ability.usable_while.iter().enumerate() {
        if ability.usable_while[..index].contains(hindrance) {
            errors.push(format!("{at}: `usable_while` names `{hindrance:?}` twice"));
        }
    }
    // Its school (ADR 0107): one of the rules' list, or "None". Only an
    // ability with a school can be locked out, so only one names `Lockout`.
    if ability.school == NO_SCHOOL {
        if ability.usable_while.contains(&Hindrance::Lockout) {
            errors.push(format!(
                "{at}: `usable_while` names `Lockout` on an ability with no school, which no lockout stops"
            ));
        }
    } else if let Some(rules) = rules
        && !rules
            .schools
            .iter()
            .any(|school| school.id == ability.school)
    {
        let known: Vec<_> = rules
            .schools
            .iter()
            .map(|school| school.id.as_str())
            .collect();
        errors.push(format!(
            "{at}: `school` `{}` is not a school of combat.toml (one of {}, or \"{NO_SCHOOL}\")",
            ability.school,
            known.join(", ")
        ));
    }
    // A `Self` ability with an `Always` relay reaches its companion within
    // its range (ADR 0111: Trade Ground's 40 m).
    let companion_range = ability
        .relay
        .as_ref()
        .is_some_and(|relay| relay.mode == RelayMode::Always);
    if ability.target_type == TargetType::SelfTarget {
        if ability.range_mm != 0 && !companion_range {
            errors.push(format!("{at}: `range_mm` must be 0 for a `Self` ability"));
        }
    } else {
        check_range(ability.range_mm, 1, MAX_RANGE_MM, &at, "range_mm", errors);
    }
    if ability.must_face && ability.target_type != TargetType::Enemy {
        errors.push(format!("{at}: `must_face` needs an `Enemy` target"));
    }
    if ability.min_range_mm != 0 {
        if ability.target_type == TargetType::SelfTarget {
            errors.push(format!("{at}: `min_range_mm` needs a target or a point"));
        } else if ability.min_range_mm >= ability.range_mm {
            errors.push(format!(
                "{at}: `min_range_mm` is {}, must be below `range_mm` ({})",
                ability.min_range_mm, ability.range_mm
            ));
        }
    }
    let leaves = ability.leaves().len();
    let zone = ability
        .area
        .as_ref()
        .is_some_and(|area| area.zone.is_some());
    if ability.effects.is_empty() && !zone {
        errors.push(format!("{at}: `effects` is empty"));
    } else if leaves > crate::auras::MAX_SPELL_EFFECTS {
        errors.push(format!(
            "{at}: `effects` lists {leaves}, at most {} are allowed (a `Conditional` counts the effects of its branches, and a zone's rules count theirs)",
            crate::auras::MAX_SPELL_EFFECTS
        ));
    }
    for (index, condition) in ability.conditions.iter().enumerate() {
        let at = format!("{at} condition {}", index + 1);
        validate_condition(condition, &at, 1, errors);
        // A ground cast has no unit target for a cast gate to read
        // (ADR 0101); its area's filters read each unit instead.
        if ability.target_type == TargetType::Ground && reads_target(condition) {
            errors.push(format!(
                "{at}: a `Ground` ability has no target to test; test the units with `area.filters`"
            ));
        }
    }
    // A condition on a resource reads one of the caster's class.
    let mut named = Vec::new();
    for condition in ability
        .conditions
        .iter()
        .chain(ability.area.iter().flat_map(|area| &area.filters))
        .chain(
            ability
                .effects
                .iter()
                .chain(ability.completion_effects())
                .filter_map(|effect| match effect {
                    EffectData::Conditional { condition, .. } => Some(condition),
                    _ => None,
                }),
        )
    {
        condition_resources(condition, &mut named);
    }
    for resource in named {
        if !holds_resource(class, resource) {
            errors.push(format!(
                "{at}: a `CasterResource` condition names `{resource}`, which is not a resource of the ability's class"
            ));
        }
    }
    match &ability.area {
        Some(area) => validate_area(ability, area, rules, &at, errors),
        None if ability.target_type == TargetType::Ground => errors.push(format!(
            "{at}: a `Ground` ability needs an `area` with shape `AtPoint` (the units at the point it is cast at)"
        )),
        None => {}
    }
    validate_dispel_types(ability, rules, &at, errors);
    // One move of the caster (or of its target, for a teleport or a swap)
    // per ability (ADR 0106).
    if ability
        .effects
        .iter()
        .filter(|effect| {
            effect.moves_caster() || matches!(effect, EffectData::TeleportTarget { .. })
        })
        .count()
        > 1
    {
        errors.push(format!(
            "{at}: at most one `Charge`, `Leap`, `Dash`, `Teleport`, `TeleportTarget` or `Swap` per ability"
        ));
    }
    validate_resource_rules(class, ability, rules, &at, errors);
    validate_ability_rules(ability, &at, errors);
    validate_channel(class, ability, rules, &at, errors);
    validate_spread(ability, rules, &at, errors);
    validate_renew(ability, &at, errors);
    validate_shared_hits(class, ability, rules, &at, errors);
    for effect in ability.rewards() {
        if let EffectData::GainResource { resource, .. } = effect
            && !holds_resource(class, resource)
        {
            errors.push(format!(
                "{at}: `resource` `{resource}` is not a resource of the ability's class"
            ));
        }
    }
    let side = ability.area.as_ref().map(|area| area.affects);
    for (index, effect) in ability.effects.iter().enumerate() {
        let at = format!("{at} effect {}", index + 1);
        validate_effect(effect, ability, side, rules, &at, errors);
        // An ability's own gain (ADR 0108) is its caster's: a resource of
        // its class (a shield's and a dispel's triggers check theirs).
        if !matches!(
            effect,
            EffectData::Shield { .. } | EffectData::Cleanse { .. } | EffectData::Purge { .. }
        ) {
            for leaf in effect.leaves() {
                let EffectData::GainResource { resource, .. } = leaf else {
                    continue;
                };
                match class {
                    Some(class) if !class.resources.iter().any(|held| held.id == *resource) => {
                        errors.push(format!(
                            "{at}: `GainResource` `resource` `{resource}` is not a resource of class `{}`",
                            class.id
                        ));
                    }
                    Some(_) => {}
                    None => errors.push(format!(
                        "{at}: a shared ability has no class, so no resource to gain"
                    )),
                }
            }
        }
        if let EffectData::Shield {
            on_depleted,
            on_removed,
            ..
        } = effect
        {
            for (field, trigger) in [("on_depleted", on_depleted), ("on_removed", on_removed)] {
                if let Some(trigger) = trigger {
                    validate_trigger(
                        class,
                        ability,
                        trigger,
                        rules,
                        &format!("{at} `{field}`"),
                        errors,
                    );
                }
            }
        }
        if let EffectData::Proc { .. } = effect {
            validate_proc(ability, effect, rules, &at, errors);
        }
        // A shield sized by a proc's event sits in a proc (ADR 0114).
        if !matches!(effect, EffectData::Proc { .. })
            && effect.leaves().iter().any(|leaf| {
                matches!(
                    leaf,
                    EffectData::Shield {
                        scale: Some(ShieldScaleData::Trigger { .. }),
                        ..
                    }
                )
            })
        {
            errors.push(format!(
                "{at}: a shield with `scale.type = \"Trigger\"` belongs in a `Proc`"
            ));
        }
        // A cooldown change reaches its caster's own abilities: on a `Self`
        // ability (or in a proc).
        if effect
            .leaves()
            .iter()
            .any(|leaf| matches!(leaf, EffectData::ReduceCooldown { .. }))
            && !matches!(effect, EffectData::Proc { .. })
            && (ability.target_type != TargetType::SelfTarget || ability.area.is_some())
        {
            errors.push(format!(
                "{at}: a `ReduceCooldown` is on a `Self` ability without an area, or in a `Proc`"
            ));
        }
        if let EffectData::Cleanse { on_each, .. } | EffectData::Purge { on_each, .. } = effect {
            let purge = matches!(effect, EffectData::Purge { .. });
            for (index, trigger) in on_each.iter().enumerate() {
                let at = format!("{at} `on_each` {}", index + 1);
                if purge && trigger.to == Recipient::Bearer {
                    errors.push(format!(
                        "{at}: a purge's `on_each` goes to its `Caster` (the bearer is an enemy)"
                    ));
                }
                validate_each(class, ability, trigger, rules, &at, errors);
            }
        }
        if let EffectData::Conditional {
            condition,
            then,
            otherwise,
        } = effect
        {
            match condition {
                ConditionData::Empowered => {}
                // The unit the cast names (ADR 0115, amended for Twilight
                // Reel): an area's main target, on an ability cast at a
                // unit whose effects act as it lands.
                ConditionData::IsCastTarget | ConditionData::CastTargetHasAura { .. } => {
                    if matches!(
                        ability.target_type,
                        TargetType::SelfTarget | TargetType::Ground
                    ) || ability.lingers()
                        || ability.channel.is_some()
                    {
                        errors.push(format!(
                            "{at} `condition`: `{}` needs an ability cast at a unit, acting as it lands (no telegraph, zone or channel)",
                            if matches!(condition, ConditionData::IsCastTarget) {
                                "IsCastTarget"
                            } else {
                                "CastTargetHasAura"
                            }
                        ));
                    }
                }
                _ => validate_condition(condition, &format!("{at} `condition`"), 1, errors),
            }
            if then.is_empty() {
                errors.push(format!("{at}: `then` is empty"));
            }
            for (branch, effects) in [("then", then), ("else", otherwise)] {
                for (index, inner) in effects.iter().enumerate() {
                    let at = format!("{at} `{branch}` effect {}", index + 1);
                    match inner {
                        EffectData::Conditional { .. } => errors.push(format!(
                            "{at}: a `Conditional` cannot hold another; combine the conditions with `All` or `Any`"
                        )),
                        EffectData::Interrupt { .. } => errors.push(format!(
                            "{at}: an `Interrupt` cannot be conditional"
                        )),
                        EffectData::Shield {
                            on_depleted: None,
                            on_removed: None,
                            ..
                        } => {}
                        EffectData::Shield { .. } => errors.push(format!(
                            "{at}: a `Shield` with `on_depleted` or `on_removed` cannot be conditional"
                        )),
                        EffectData::Immunity { .. }
                        | EffectData::Parry { .. }
                        | EffectData::Stealth { .. }
                        | EffectData::Link { .. }
                        | EffectData::SwapHealth { .. } => errors.push(format!(
                            "{at}: an `Immunity`, `Parry`, `Stealth`, `Link` or `SwapHealth` cannot be conditional"
                        )),
                        EffectData::Cleanse { .. }
                        | EffectData::Purge { .. }
                        | EffectData::BreakShields => errors.push(format!(
                            "{at}: a `Cleanse`, `Purge` or `BreakShields` cannot be conditional"
                        )),
                        EffectData::Proc { .. } | EffectData::ModifyAbilities { .. } => errors
                            .push(format!(
                                "{at}: a `Proc` or `ModifyAbilities` cannot be conditional"
                            )),
                        inner if inner.moves() => errors.push(format!(
                            "{at}: a movement effect (ADR 0106) cannot be conditional"
                        )),
                        _ => validate_effect(inner, ability, side, rules, &at, errors),
                    }
                }
            }
        }
    }
}

/// Checks a finisher's crowd control steps (ADR 0108): only on a
/// finisher, at most [`MAX_SPENT_STEPS`], each spending more than the
/// last (above the finisher's minimum, within its resource) and adding
/// more time (at most [`MAX_RESOURCE_WAIT_MS`]).
pub(super) fn validate_spent_steps(
    class: Option<&ClassData>,
    ability: &AbilityData,
    steps: &[SpentStep],
    at: &str,
    errors: &mut Vec<String>,
) {
    if steps.is_empty() {
        return;
    }
    let Some(spend) = &ability.spend_all else {
        errors.push(format!(
            "{at}: `per_spent_steps` needs a finisher (`spend_all`)"
        ));
        return;
    };
    if steps.len() > MAX_SPENT_STEPS {
        errors.push(format!(
            "{at}: `per_spent_steps` holds {} steps, more than {MAX_SPENT_STEPS}",
            steps.len()
        ));
    }
    let most = class
        .and_then(|class| {
            class
                .resources
                .iter()
                .find(|held| held.id == spend.resource)
        })
        .map_or(u32::MAX, |held| held.max);
    let mut last = (spend.min, 0);
    for step in steps {
        if step.at_least <= last.0 || step.at_least > most {
            errors.push(format!(
                "{at}: `per_spent_steps` `at_least` {} is not above {} and at most {most}",
                step.at_least, last.0
            ));
        }
        if step.add_ms <= last.1 {
            errors.push(format!(
                "{at}: `per_spent_steps` `add_ms` {} is not more than {}",
                step.add_ms, last.1
            ));
        }
        check_wait(step.add_ms, at, "per_spent_steps.add_ms", errors);
        last = (step.at_least, step.add_ms);
    }
}

/// Checks an ability's area (ADR 0100): its shape's sizes, shapes that need
/// a target, a chain's side, the target cap against `area_caps` for what
/// the ability does, the cooldown of area damage, and its filters.
fn validate_area(
    ability: &AbilityData,
    area: &AreaData,
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    let at = format!("{at} `area`");
    // Which side an area picks is fixed in the data; a two-sided ability
    // (ADR 0106) is single target.
    if either_side(ability.target_type) {
        errors.push(format!(
            "{at}: an ability that targets an enemy or a friend has no area"
        ));
    }
    let size = |value: u32, field: &str, errors: &mut Vec<String>| {
        check_range(
            value,
            1,
            MAX_RANGE_MM,
            &at,
            &format!("shape.{field}"),
            errors,
        );
    };
    let needs_target = |what: &str, errors: &mut Vec<String>| {
        if ability.target_type == TargetType::SelfTarget {
            errors.push(format!(
                "{at}: {what} needs a target; a `Self` ability uses `AroundCaster` or `aim = \"Facing\"`"
            ));
        }
    };
    // A ground cast names a point, not a unit (ADR 0101): its area is the
    // circle at that point, and only it is placed there.
    let ground = ability.target_type == TargetType::Ground;
    match area.shape {
        ShapeData::AtPoint { radius_mm } => {
            size(radius_mm, "radius_mm", errors);
            if !ground {
                errors.push(format!(
                    "{at}: `AtPoint` is only for `target_type = \"Ground\"`"
                ));
            }
        }
        _ if ground => errors.push(format!(
            "{at}: a `Ground` ability's shape is `AtPoint` (around the point it is cast at)"
        )),
        ShapeData::AroundCaster { radius_mm } => size(radius_mm, "radius_mm", errors),
        ShapeData::AroundTarget { radius_mm } => {
            size(radius_mm, "radius_mm", errors);
            needs_target("`AroundTarget`", errors);
        }
        // Around the caster's summon nearest the target (ADR 0111): the
        // unit is checked with the units.
        ShapeData::AroundSummon { radius_mm, .. } => {
            size(radius_mm, "radius_mm", errors);
            needs_target("`AroundSummon`", errors);
        }
        // Around the anchors the ability finds (ADR 0117): checked with
        // the anchors.
        ShapeData::AroundAnchors { radius_mm } => size(radius_mm, "radius_mm", errors),
        ShapeData::Cone {
            radius_mm,
            angle_degrees,
            aim,
        } => {
            size(radius_mm, "radius_mm", errors);
            check_range(angle_degrees, 1, 180, &at, "shape.angle_degrees", errors);
            if aim == Aim::Target {
                needs_target("`aim = \"Target\"`", errors);
            }
        }
        ShapeData::Line {
            length_mm,
            width_mm,
            aim,
        } => {
            size(length_mm, "length_mm", errors);
            size(width_mm, "width_mm", errors);
            if aim == Aim::Target {
                needs_target("`aim = \"Target\"`", errors);
            }
        }
        ShapeData::Chain { jump_radius_mm } => {
            size(jump_radius_mm, "jump_radius_mm", errors);
            needs_target("`Chain`", errors);
            let side = if ability.target_type == TargetType::Enemy {
                Side::Enemies
            } else {
                Side::Allies
            };
            if ability.target_type != TargetType::SelfTarget && area.affects != side {
                errors.push(format!(
                    "{at}: a `Chain` starts at its target, so `affects` must be `{side:?}` for this target type"
                ));
            }
            if area.order != Order::Nearest {
                errors.push(format!(
                    "{at}: a `Chain` always jumps to the nearest unit; `order` must be `Nearest`"
                ));
            }
        }
    }
    // The global caps by what the ability does to the units it picks
    // (TEMPLATE.md "Area effects"): damage, crowd control (interrupts and
    // slows count; a slow reaches only enemies, `validate_effect`) and
    // healing; an area doing none of these is capped by the roster alone,
    // allies and enemies together for `Both`.
    let leaves = ability.leaves();
    let damages = leaves.iter().any(|effect| {
        matches!(
            effect,
            EffectData::Damage { .. } | EffectData::DamageOverTime { .. }
        )
    });
    let controls = leaves.iter().any(|effect| match effect {
        EffectData::ApplyCC { .. }
        | EffectData::Interrupt { .. }
        | EffectData::Knockback { .. }
        | EffectData::Pull { .. } => true,
        EffectData::MovementSpeed { percent, .. } => *percent < 0,
        _ => false,
    });
    let heals = leaves.iter().any(|effect| {
        matches!(
            effect,
            EffectData::Heal { .. } | EffectData::HealOverTime { .. } | EffectData::Shield { .. }
        )
    });
    let mut cap = (crate::arena::MAX_ROSTER as u32, "the roster size");
    if let Some(caps) = rules.map(|rules| &rules.area_caps) {
        for (applies, limit, field) in [
            (damages, caps.damage, "`area_caps.damage`"),
            (controls, caps.crowd_control, "`area_caps.crowd_control`"),
            (heals, caps.heal, "`area_caps.heal`"),
        ] {
            if applies && u32::from(limit) < cap.0 {
                cap = (u32::from(limit), field);
            }
        }
        if damages && area.max_targets > 1 && ability.cooldown_ms < caps.min_damage_cooldown_ms {
            errors.push(format!(
                "{at}: area damage needs `cooldown_ms` of at least {} (`area_caps.min_damage_cooldown_ms`: no spammable area damage), not {}",
                caps.min_damage_cooldown_ms, ability.cooldown_ms
            ));
        }
    }
    if area.max_targets == 0 || area.max_targets > cap.0 {
        errors.push(format!(
            "{at}: `max_targets` is {}, must be 1 to {} ({})",
            area.max_targets, cap.0, cap.1
        ));
    }
    for (index, filter) in area.filters.iter().enumerate() {
        let at = format!("{at} filter {}", index + 1);
        validate_filter(filter, &at, 1, errors);
        // The cast's target (ADR 0115): an ability cast at a unit, its
        // area acting as it lands.
        if names_cast_target(filter) {
            if matches!(
                ability.target_type,
                TargetType::SelfTarget | TargetType::Ground
            ) {
                errors.push(format!(
                    "{at}: `IsCastTarget` needs an ability cast at a unit, not `{:?}`",
                    ability.target_type
                ));
            }
            if ability.lingers() {
                errors.push(format!(
                    "{at}: `IsCastTarget` is not for a telegraph or zone"
                ));
            }
        }
    }
    validate_lingering(ability, area, rules, &at, errors);
}

/// Longest telegraph delay (ADR 0102): long enough for any warning, short
/// enough that a marker is about what happens next.
pub const MAX_DELAY_MS: u32 = 10_000;
/// Longest ground zone (ADR 0102).
pub const MAX_ZONE_MS: u32 = 60_000;

/// Checks an area's telegraph and zone (ADR 0102): whole-tick times within
/// their limits, a warning inside the delay, shapes with a fixed place (no
/// chain; a zone is a circle), and each zone rule's trigger, side and
/// effects.
fn validate_lingering(
    ability: &AbilityData,
    area: &AreaData,
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    use crate::zones::Trigger;
    if area.delay_ms > 0 {
        check_time(area.delay_ms, true, at, "delay_ms", errors);
        check_range(area.delay_ms, 1, MAX_DELAY_MS, at, "delay_ms", errors);
    }
    if area.warn_ms > 0 {
        check_time(area.warn_ms, true, at, "warn_ms", errors);
        if area.warn_ms > area.delay_ms {
            errors.push(format!(
                "{at}: `warn_ms` {} is longer than `delay_ms` {} (the warning is the end of the delay)",
                area.warn_ms, area.delay_ms
            ));
        }
    }
    let lingers = area.delay_ms > 0 || area.zone.is_some();
    if lingers && matches!(area.shape, ShapeData::Chain { .. }) {
        errors.push(format!(
            "{at}: a `Chain` has no fixed place, so it cannot be telegraphed or leave a zone"
        ));
    }
    let Some(zone) = &area.zone else {
        return;
    };
    let at = format!("{at} `zone`");
    check_time(zone.duration_ms, true, &at, "duration_ms", errors);
    check_range(zone.duration_ms, 1, MAX_ZONE_MS, &at, "duration_ms", errors);
    if !matches!(
        area.shape,
        ShapeData::AroundCaster { .. }
            | ShapeData::AroundTarget { .. }
            | ShapeData::AtPoint { .. }
            | ShapeData::AroundSummon { .. }
    ) {
        errors.push(format!(
            "{at}: a zone is a circle: its area's shape must be `AroundCaster`, `AroundTarget`, `AtPoint` or `AroundSummon`"
        ));
    }
    let ticks = zone.rules.iter().any(|rule| rule.when == Trigger::Tick);
    if ticks {
        check_time(zone.interval_ms, true, &at, "interval_ms", errors);
        if zone.interval_ms > 0 && !zone.duration_ms.is_multiple_of(zone.interval_ms) {
            errors.push(format!(
                "{at}: `duration_ms` {} is not a whole number of `interval_ms` {}",
                zone.duration_ms, zone.interval_ms
            ));
        }
    } else if zone.interval_ms != 0 {
        errors.push(format!(
            "{at}: `interval_ms` is only for a zone with a `Tick` rule"
        ));
    }
    if zone.rules.is_empty() {
        errors.push(format!("{at}: `rules` is empty"));
    }
    if zone.per_side && area.affects != Side::Both {
        errors.push(format!(
            "{at}: `per_side` caps allies and enemies apart, so it needs `affects = \"Both\"`"
        ));
    }
    for (index, rule) in zone.rules.iter().enumerate() {
        let at = format!("{at} rule {}", index + 1);
        let side = match rule.affects {
            None => area.affects,
            Some(side) if side == area.affects || area.affects == Side::Both => side,
            Some(side) => {
                errors.push(format!(
                    "{at}: `affects` `{side:?}` is outside the area's `{:?}`",
                    area.affects
                ));
                side
            }
        };
        if rule.linger && rule.when != Trigger::Inside {
            errors.push(format!("{at}: `linger` is only for an `Inside` rule"));
        }
        if rule.on_anchor {
            if rule.when != Trigger::Inside || rule.linger {
                errors.push(format!(
                    "{at}: `on_anchor` is only for an `Inside` rule that does not linger"
                ));
            }
            let centred_on_unit = match &area.shape {
                ShapeData::AroundSummon { .. } => true,
                ShapeData::AroundCaster { .. } => ability.relay.is_some(),
                _ => false,
            };
            if !centred_on_unit {
                errors.push(format!(
                    "{at}: `on_anchor` needs a zone centred on a unit: an `AroundSummon` shape, or `AroundCaster` with a `relay`"
                ));
            }
        }
        if rule.effects.is_empty() {
            errors.push(format!("{at}: `effects` is empty"));
        }
        for (index, effect) in rule.effects.iter().enumerate() {
            let at = format!("{at} effect {}", index + 1);
            match effect {
                EffectData::Conditional { .. }
                | EffectData::Interrupt { .. }
                | EffectData::Shield { .. }
                | EffectData::GainResource { .. }
                | EffectData::Immunity { .. }
                | EffectData::Parry { .. }
                | EffectData::Stealth { .. }
                | EffectData::Link { .. }
                | EffectData::SwapHealth { .. }
                | EffectData::Cleanse { .. }
                | EffectData::Purge { .. }
                | EffectData::BreakShields
                | EffectData::Charge { .. }
                | EffectData::Leap { .. }
                | EffectData::Dash { .. }
                | EffectData::Teleport { .. }
                | EffectData::TeleportTarget { .. }
                | EffectData::Swap { .. }
                | EffectData::TickAura { .. }
                | EffectData::ConsumeAura { .. } => {
                    errors.push(format!(
                        "{at}: a zone rule holds plain effects (no `Conditional`, `Interrupt`, `Shield`, `GainResource`, `Immunity`, `Parry`, `Cleanse`, `Purge`, `BreakShields`, `ConsumeAura`, `TickAura`, or a move of the caster or teleport; `Knockback` and `Pull` are allowed)"
                    ));
                    continue;
                }
                EffectData::MovementSpeed { .. }
                | EffectData::DamageDone { .. }
                | EffectData::DamageTaken { .. }
                | EffectData::HealingDone { .. }
                | EffectData::HealingTaken { .. } => {}
                _ if rule.when == Trigger::Inside => errors.push(format!(
                    "{at}: an `Inside` rule holds auras that modify (`MovementSpeed`, `DamageDone`, `DamageTaken`, `HealingDone`, `HealingTaken`); apply other effects on `Enter`, `FirstEnter` or `Tick`"
                )),
                _ => {}
            }
            validate_effect(effect, ability, Some(side), rules, &at, errors);
        }
    }
}

/// Checks an ability's tags, charges, shared cooldown, kill refund and
/// free cast (ADR 0114, M56 and M58).
fn validate_ability_rules(ability: &AbilityData, at: &str, errors: &mut Vec<String>) {
    if ability.tags.len() > MAX_TAGS {
        errors.push(format!("{at}: `tags` lists more than {MAX_TAGS}"));
    }
    for (index, tag) in ability.tags.iter().enumerate() {
        if tag.is_empty() || !tag.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
            errors.push(format!("{at}: tag `{tag}` is not a lowercase word"));
        }
        if ability.tags[..index].contains(tag) {
            errors.push(format!("{at}: `tags` names `{tag}` twice"));
        }
    }
    let active = !ability.passive;
    if let Some(charges) = ability.charges {
        check_range(charges, 2, MAX_CHARGES, at, "charges", errors);
        if ability.cooldown_ms == 0 || ability.combat_cooldown_ms.is_some() || !active {
            errors.push(format!(
                "{at}: `charges` recharge over `cooldown_ms` (above 0, without `combat_cooldown_ms`)"
            ));
        }
    }
    if let Some(shared) = &ability.shared_cooldown {
        check_time(shared.ms, true, at, "shared_cooldown.ms", errors);
        if shared.abilities.is_empty() {
            errors.push(format!("{at}: `shared_cooldown.abilities` is empty"));
        }
        if shared.abilities.contains(&ability.id) {
            errors.push(format!("{at}: `shared_cooldown` names the ability itself"));
        }
    }
    if let Some(refund) = ability.refund_on_kill {
        check_range(
            refund.within_ms,
            1,
            MAX_DELAY_MS,
            at,
            "refund_on_kill.within_ms",
            errors,
        );
        if ability.target_type != TargetType::Enemy
            || ability.resource == "None"
            || ability.resource_cost == 0
        {
            errors.push(format!(
                "{at}: `refund_on_kill` gives back a resource cost of an ability cast at an `Enemy`"
            ));
        }
    }
    if ability.free_at_aura.is_some()
        && (ability.cast_time_ms > 0
            || ability.cooldown_ms == 0
            || !targets_unit(ability.target_type)
            || ability.target_type == TargetType::SelfTarget
            || ability.charges.is_some())
    {
        errors.push(format!(
            "{at}: `free_at_aura` is for an instant ability with a cooldown (no charges) cast at a unit"
        ));
    }
}

/// Checks a spreading strain (ADR 0116, M60): whole-tick pulse and copy
/// cap, a reach, a host cap from 2 to `area_caps.damage` (spreading is area
/// damage), and an ability that leaves debuffs on enemies, none of them
/// crowd control (each jump would count toward diminishing returns).
fn validate_spread(
    ability: &AbilityData,
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    let Some(spread) = &ability.spread else {
        return;
    };
    check_time(spread.every_ms, true, at, "spread.every_ms", errors);
    check_range(
        spread.radius_mm,
        1,
        MAX_RANGE_MM,
        at,
        "spread.radius_mm",
        errors,
    );
    let cap = rules.map_or(crate::arena::MAX_ROSTER as u32, |rules| {
        u32::from(rules.area_caps.damage)
    });
    check_range(
        spread.max_hosts,
        2,
        cap.max(2),
        at,
        "spread.max_hosts",
        errors,
    );
    if let Some(ms) = spread.copy_max_ms {
        check_time(ms, true, at, "spread.copy_max_ms", errors);
    }
    let leaves = ability.leaves();
    let on_enemies = match &ability.area {
        Some(area) => area.affects == Side::Enemies,
        None => ability.target_type == TargetType::Enemy,
    };
    if ability.passive || !on_enemies || !leaves.iter().any(|effect| effect.leaves_debuff()) {
        errors.push(format!(
            "{at}: `spread` is for a cast ability that leaves debuffs on enemies (`target_type = \"Enemy\"` or an area on `Enemies`)"
        ));
    }
    if leaves
        .iter()
        .any(|effect| matches!(effect, EffectData::ApplyCC { .. }))
    {
        errors.push(format!(
            "{at}: a spreading ability leaves no crowd control (each jump would count toward diminishing returns)"
        ));
    }
}

/// Whether `class` holds `resource`; a shared ability has no class, so
/// none.
pub(super) fn holds_resource(class: Option<&ClassData>, resource: &str) -> bool {
    class.is_some_and(|class| class.resources.iter().any(|held| held.id == resource))
}

/// Checks `on_spent` and `zone_share` (ADR 0231); the zone they name in
/// [`validate_references`].
fn validate_shared_hits(
    class: Option<&ClassData>,
    ability: &AbilityData,
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    if let Some(rule) = &ability.on_spent {
        check_range(rule.damage, 1, MAX_AMOUNT, at, "on_spent.damage", errors);
        if !holds_resource(class, &rule.resource) {
            errors.push(format!(
                "{at}: `on_spent.resource` `{}` is not a resource of the ability's class",
                rule.resource
            ));
        }
        if ability.target_type != TargetType::Enemy || !ability.leaves_aura() {
            errors.push(format!(
                "{at}: `on_spent` is for an `Enemy` ability that leaves an aura"
            ));
        }
    }
    if let Some(share) = &ability.zone_share {
        let most = rules.map_or(MAX_UNIT_CAP, |rules| rules.area_caps.damage.into());
        check_range(share.percent, 1, 100, at, "zone_share.percent", errors);
        check_range(
            share.max_targets,
            1,
            most,
            at,
            "zone_share.max_targets",
            errors,
        );
        let damages = ability
            .leaves()
            .iter()
            .any(|effect| matches!(effect, EffectData::Damage { .. }));
        if ability.target_type != TargetType::Enemy
            || ability.area.is_some()
            || ability.channel.is_some()
            || !damages
        {
            errors.push(format!(
                "{at}: `zone_share` is for an `Enemy` ability with `Damage`, without an area or channel"
            ));
        }
    }
}

/// Checks a renewal: a window shorter than every aura it renews, on an
/// ability whose cast itself leaves one, and a reward of gains and buffs.
fn validate_renew(ability: &AbilityData, at: &str, errors: &mut Vec<String>) {
    let Some(renew) = &ability.renew else {
        return;
    };
    check_time(renew.within_ms, true, at, "renew.within_ms", errors);
    let renewed: Vec<u32> = ability
        .leaves()
        .into_iter()
        .filter_map(EffectData::renewed_ms)
        .collect();
    if renewed.is_empty() {
        errors.push(format!(
            "{at}: `renew` needs an effect that lasts and can be renewed (damage or healing over time, a slow or a modifier)"
        ));
    }
    if renewed.iter().any(|&ms| ms <= renew.within_ms) {
        errors.push(format!(
            "{at}: `renew.within_ms` must be below the aura's `duration_ms`, or every recast renews it"
        ));
    }
    if ability.passive
        || ability.channel.is_some()
        || ability.spread.is_some()
        || ability
            .area
            .as_ref()
            .is_some_and(|area| area.delay_ms > 0 || area.zone.is_some())
    {
        errors.push(format!(
            "{at}: `renew` is for an ability whose cast lands its auras at once (no passive, channel, `spread`, telegraph or zone)"
        ));
    }
    check_rewards(&renew.effects, at, "renew.effects", errors);
}

/// Checks what a rule rewards its caster with (`field`: a renewal's
/// `effects`, a mark's `on_dispel`): gains and buffs, few enough. Their
/// resources are the class's ([`validate_ability`]), their auras checked
/// in [`validate_references`].
pub(super) fn check_rewards(
    effects: &[EffectData],
    at: &str,
    field: &str,
    errors: &mut Vec<String>,
) {
    if effects.len() > crate::auras::MAX_SPELL_EFFECTS {
        errors.push(format!("{at}: `{field}` lists too many"));
    }
    for (index, effect) in effects.iter().enumerate() {
        let at = format!("{at} `{field}` {}", index + 1);
        match effect {
            EffectData::GainResource { amount, .. } => {
                check_range(*amount, 1, MAX_AMOUNT, &at, "amount", errors);
            }
            EffectData::ApplyAura { .. } => {}
            _ => errors.push(format!("{at}: only `GainResource` or `ApplyAura`")),
        }
    }
}

/// Checks a channel (ADR 0115, M59): its pulses and moving, what a
/// channel cannot be, and its `on_complete` effects as its others.
fn validate_channel(
    class: Option<&ClassData>,
    ability: &AbilityData,
    rules: Option<&CombatRules>,
    at: &str,
    errors: &mut Vec<String>,
) {
    let Some(channel) = &ability.channel else {
        return;
    };
    check_range(
        channel.pulses,
        1,
        MAX_CHANNEL_PULSES,
        at,
        "channel.pulses",
        errors,
    );
    if ability.cast_time_ms == 0 || ability.passive {
        errors.push(format!(
            "{at}: a `channel` lasts its `cast_time_ms`, which must be above 0 (and it is cast, not passive)"
        ));
    } else if channel.pulses > ticks(ability.cast_time_ms) {
        errors.push(format!(
            "{at}: `channel.pulses` {} is more than one a tick over `cast_time_ms`",
            channel.pulses
        ));
    }
    if let Some(percent) = channel.move_percent {
        check_range(percent, 1, 100, at, "channel.move_percent", errors);
        if !ability.cast_while_moving {
            errors.push(format!(
                "{at}: `channel.move_percent` is for a channel with `cast_while_moving = true`"
            ));
        }
    }
    if !channel.follow
        && !ability
            .area
            .as_ref()
            .is_some_and(|area| matches!(area.shape, ShapeData::AroundCaster { .. }))
    {
        errors.push(format!(
            "{at}: `channel.follow = false` is for an area around the caster"
        ));
    }
    if ability.spend_all.is_some()
        || ability.summons.is_some()
        || ability.relay.is_some()
        || ability.instant_in_stealth
    {
        errors.push(format!(
            "{at}: a channel is not a finisher (`spend_all`), needs or spends no `summons`, is not relayed and is never `instant_in_stealth`"
        ));
    }
    match &ability.area {
        Some(area)
            if area.delay_ms > 0
                || area.zone.is_some()
                || matches!(area.shape, ShapeData::AroundSummon { .. }) =>
        {
            errors.push(format!(
                "{at}: a channel's area acts at each pulse: no telegraph, zone or area around a summon"
            ));
        }
        None if ability.target_type != TargetType::SelfTarget => errors.push(format!(
            "{at}: a channel at a unit or a point needs an `area` (its pulses reach the units the area picks)"
        )),
        _ => {}
    }
    if ability
        .effects
        .iter()
        .chain(&channel.on_complete)
        .flat_map(EffectData::leaves)
        .any(|leaf| {
            leaf.moves_caster()
                || matches!(
                    leaf,
                    EffectData::TeleportTarget { .. } | EffectData::Summon { .. }
                )
        })
    {
        errors.push(format!(
            "{at}: a channel holds no move of the caster, `TeleportTarget`, `Swap` or `Summon`"
        ));
    }
    let side = ability.area.as_ref().map(|area| area.affects);
    for (index, effect) in channel.on_complete.iter().enumerate() {
        let at = format!("{at} `on_complete` {}", index + 1);
        validate_effect(effect, ability, side, rules, &at, errors);
        match effect {
            EffectData::Proc { .. } => validate_proc(ability, effect, rules, &at, errors),
            EffectData::Shield {
                on_depleted,
                on_removed,
                ..
            } => {
                for trigger in [on_depleted, on_removed].into_iter().flatten() {
                    validate_trigger(class, ability, trigger, rules, &at, errors);
                }
            }
            EffectData::Cleanse { on_each, .. } | EffectData::Purge { on_each, .. } => {
                for trigger in on_each {
                    validate_each(class, ability, trigger, rules, &at, errors);
                }
            }
            _ => {}
        }
        for leaf in effect.leaves() {
            if let EffectData::GainResource { resource, .. } = leaf
                && !class
                    .is_some_and(|class| class.resources.iter().any(|held| held.id == *resource))
            {
                errors.push(format!(
                    "{at}: `GainResource` `resource` `{resource}` is not a resource of the ability's class"
                ));
            }
        }
    }
}

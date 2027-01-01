//! Checks of a class: its guide, resources, gains, costs, weapon and kit.

use super::*;

/// Most a gain rule's `every_percent` may be: a share of a health pool.
const MAX_GAIN_PERCENT: u32 = 100;

/// Checks one gain rule (ADR 0108) of `resource` in `class`: its amount,
/// and the fields its trigger takes and needs. The abilities it names are
/// checked by `validate_references`.
pub(super) fn validate_gain(
    class: &ClassData,
    resource: &ResourceData,
    gain: &GainData,
    at: &str,
    errors: &mut Vec<String>,
) {
    use GainTrigger as T;
    let at = format!("{at} gain `{:?}`", gain.trigger);
    check_range(gain.amount, 1, resource.max, &at, "amount", errors);
    if gain.trigger == T::OnSwing && class.auto_attack.weapon == Weapon::None {
        errors.push(format!(
            "{at}: `OnSwing` needs a weapon: class `{}` has no auto attacks",
            class.id
        ));
    }
    let field =
        |present: bool, allowed: bool, needed: bool, name: &str, errors: &mut Vec<String>| {
            if present && !allowed {
                errors.push(format!("{at}: `{name}` does not apply to this trigger"));
            } else if !present && needed {
                errors.push(format!("{at}: this trigger needs `{name}`"));
            }
        };
    let percent_needed = matches!(gain.trigger, T::OnHealthLost | T::OnAllyDamagedNearby);
    field(
        gain.every_percent.is_some(),
        percent_needed || gain.trigger == T::OnDamageTaken,
        percent_needed,
        "every_percent",
        errors,
    );
    if let Some(percent) = gain.every_percent {
        check_range(percent, 1, MAX_GAIN_PERCENT, &at, "every_percent", errors);
    }
    let nearby = gain.trigger == T::OnAllyDamagedNearby;
    field(gain.range_mm.is_some(), nearby, nearby, "range_mm", errors);
    if let Some(range) = gain.range_mm {
        check_range(range, 1, MAX_RANGE_MM, &at, "range_mm", errors);
    }
    field(
        gain.every_pulse.is_some(),
        matches!(gain.trigger, T::OnDotTick | T::OnHealTick),
        false,
        "every_pulse",
        errors,
    );
    if let Some(every) = gain.every_pulse {
        check_range(every, 2, MAX_GAIN_PERCENT, &at, "every_pulse", errors);
    }
    let bearing = gain.trigger == T::OnBearing;
    field(
        gain.every_ms.is_some(),
        bearing,
        bearing,
        "every_ms",
        errors,
    );
    if let Some(ms) = gain.every_ms {
        check_time(ms, true, &at, "every_ms", errors);
    }
    if bearing && gain.abilities.is_empty() {
        errors.push(format!("{at}: `OnBearing` needs `abilities`"));
    }
    let beat = gain.trigger == T::OnBeat;
    field(gain.window_ms.is_some(), beat, beat, "window_ms", errors);
    if let Some(ms) = gain.window_ms {
        check_wait(ms, &at, "window_ms", errors);
    }
    field(
        gain.max_per_cast.is_some(),
        matches!(
            gain.trigger,
            T::OnHit
                | T::OnControlLanded
                | T::OnInterrupt
                | T::OnUnitMoved
                | T::OnDispel
                | T::OnZoneTick
        ),
        false,
        "max_per_cast",
        errors,
    );
    if let Some(max) = gain.max_per_cast {
        check_range(max, gain.amount, resource.max, &at, "max_per_cast", errors);
    }
    // Caps per source (ADR 0113): health lost to one ability.
    field(
        !gain.caps.is_empty(),
        gain.trigger == T::OnHealthLost,
        false,
        "caps",
        errors,
    );
    for (index, cap) in gain.caps.iter().enumerate() {
        check_range(cap.max, 1, resource.max, &at, "caps.max", errors);
        if gain.caps[..index]
            .iter()
            .any(|other| other.ability == cap.ability)
        {
            errors.push(format!("{at}: `caps` names `{}` twice", cap.ability));
        }
    }
    // Swings, hurt allies and pets name no spell of their own to filter
    // by.
    field(
        !gain.abilities.is_empty(),
        !matches!(
            gain.trigger,
            T::OnSwing | T::OnSwingTaken | T::OnAllyDamagedNearby | T::OnPetHit | T::OnPetDeath
        ),
        false,
        "abilities",
        errors,
    );
    // ADR 0114: a per-second cap, and blows from a marked dealer.
    if let Some(cap) = gain.per_second {
        check_range(
            cap,
            gain.amount.min(resource.max),
            resource.max,
            &at,
            "per_second",
            errors,
        );
    }
    field(
        gain.from_aura.is_some(),
        matches!(
            gain.trigger,
            T::OnDamageTaken | T::OnSwingTaken | T::OnWeaponBlowTaken
        ),
        false,
        "from_aura",
        errors,
    );
}

/// A class's guide (ADR 0124): every part within its length, no blank
/// points, and every part filled on a playable class. Only a playable
/// class may say its text was checked against its kit.
fn validate_guide(class: &ClassData, at: &str, errors: &mut Vec<String>) {
    let guide = &class.guide;
    for (name, text) in guide.texts() {
        if text.trim().is_empty() {
            if class.playable {
                errors.push(format!(
                    "{at}: `guide.{name}` is empty (a playable class's guide is complete)"
                ));
            }
        } else if text.chars().count() > MAX_GUIDE_TEXT_CHARS {
            errors.push(format!(
                "{at}: `guide.{name}` is longer than {MAX_GUIDE_TEXT_CHARS} characters"
            ));
        }
    }
    for (name, points) in guide.lists() {
        if points.is_empty() && class.playable {
            errors.push(format!(
                "{at}: `guide.{name}` is empty (a playable class's guide is complete)"
            ));
        }
        if points.len() > MAX_GUIDE_POINTS {
            errors.push(format!(
                "{at}: `guide.{name}` lists {}, at most {MAX_GUIDE_POINTS} are allowed",
                points.len()
            ));
        }
        for point in points {
            if point.trim().is_empty() {
                errors.push(format!("{at}: `guide.{name}` has an empty point"));
            } else if point.chars().count() > MAX_GUIDE_POINT_CHARS {
                errors.push(format!(
                    "{at}: `guide.{name}` has a point longer than {MAX_GUIDE_POINT_CHARS} characters"
                ));
            }
        }
    }
    if guide.checked && !class.playable {
        errors.push(format!(
            "{at}: `guide.checked`: a class without a built kit (`playable = false`) cannot have its guide checked against it"
        ));
    }
}

pub(super) fn validate_class(class: &ClassData, path: &str, errors: &mut Vec<String>) {
    let at = format!("{path}: class `{}`", class.id);
    if Class::from_id(&class.id).is_none() {
        let ids: Vec<_> = Class::ALL.iter().map(|class| class.id()).collect();
        errors.push(format!(
            "{at}: `id` is not a class of the roster ({})",
            ids.join(", ")
        ));
    }
    if class.name.trim().is_empty() {
        errors.push(format!("{at}: `name` is empty"));
    }
    if class.summary.trim().is_empty() {
        errors.push(format!("{at}: `summary` is empty"));
    } else if class.summary.chars().count() > MAX_SUMMARY_CHARS {
        errors.push(format!(
            "{at}: `summary` is longer than {MAX_SUMMARY_CHARS} characters"
        ));
    }
    validate_guide(class, &at, errors);
    if arena_palette::by_id(&class.colour).is_none() {
        errors.push(format!(
            "{at}: `colour` `{}` is not a swatch in docs/palette.json",
            class.colour
        ));
    }
    check_range(class.health_pool, 1, MAX_AMOUNT, &at, "health_pool", errors);
    if class.resources.is_empty() {
        errors.push(format!("{at}: `resources` is empty"));
    } else if class.resources.len() > MAX_RESOURCES {
        errors.push(format!(
            "{at}: `resources` lists {}, at most {MAX_RESOURCES} are allowed",
            class.resources.len()
        ));
    }
    for (index, resource) in class.resources.iter().enumerate() {
        let at = format!("{at} resource `{}`", resource.id);
        if Resource::from_name(&resource.id).is_none() {
            let known: Vec<_> = Resource::ALL.iter().map(|r| r.name()).collect();
            errors.push(format!(
                "{at}: `id` is not a resource ({})",
                known.join(", ")
            ));
        }
        if class.resources[..index]
            .iter()
            .any(|other| other.id == resource.id)
        {
            errors.push(format!("{at}: listed twice"));
        }
        check_range(resource.max, 1, MAX_AMOUNT, &at, "max", errors);
        if resource.start > resource.max {
            errors.push(format!(
                "{at}: `start` {} is above `max` {}",
                resource.start, resource.max
            ));
        }
        let decay = resource.decay.map(|decay| Rate {
            amount: decay.amount,
            every_ms: decay.every_ms,
        });
        for (field, rate) in [
            ("regen", resource.regen),
            ("regen_out_of_combat", resource.regen_out_of_combat),
            ("decay", decay),
        ] {
            if let Some(rate) = rate {
                check_range(
                    rate.amount,
                    1,
                    resource.max,
                    &at,
                    &format!("{field}.amount"),
                    errors,
                );
                check_time(
                    rate.every_ms,
                    true,
                    &at,
                    &format!("{field}.every_ms"),
                    errors,
                );
            }
        }
        if let Some(decay) = resource.decay {
            let waits = matches!(
                decay.when,
                DecayWhen::NoGain
                    | DecayWhen::NoDamageDealt
                    | DecayWhen::NoBlowDealt
                    | DecayWhen::NoSpellCompleted
            );
            match decay.after_ms {
                Some(ms) if waits => check_wait(ms, &at, "decay.after_ms", errors),
                None if waits => errors.push(format!(
                    "{at}: `decay.when = \"{:?}\"` needs `decay.after_ms`",
                    decay.when
                )),
                Some(_) => errors.push(format!(
                    "{at}: `decay.after_ms` is only for `when` `NoGain`, `NoDamageDealt`, `NoBlowDealt` or `NoSpellCompleted` (`OutOfCombat` waits `resources.out_of_combat_ms`)"
                )),
                None => {}
            }
        }
        for gain in &resource.gains {
            validate_gain(class, resource, gain, &at, errors);
        }
    }
    let attack = &class.auto_attack;
    match attack.weapon {
        Weapon::None => {
            if attack.swing_ms.is_some() || attack.damage.is_some() {
                errors.push(format!(
                    "{at}: `auto_attack` has no weapon, so it takes no `swing_ms` or `damage`"
                ));
            }
        }
        Weapon::OneHanded | Weapon::TwoHanded => {
            if class.role != Role::Melee {
                errors.push(format!(
                    "{at}: `auto_attack.weapon`: only melee classes auto attack (ADR 0091)"
                ));
            }
            match attack.swing_ms {
                Some(ms) => check_time(ms, true, &at, "auto_attack.swing_ms", errors),
                None => errors.push(format!("{at}: `auto_attack.swing_ms` is missing")),
            }
            match attack.damage {
                Some(damage) => {
                    check_range(damage, 1, MAX_AMOUNT, &at, "auto_attack.damage", errors)
                }
                None => errors.push(format!("{at}: `auto_attack.damage` is missing")),
            }
        }
    }
    if class.fixture && !class.playable {
        errors.push(format!(
            "{at}: `fixture`: a test fixture is a class a seat may play; it cannot say `playable = false`"
        ));
    }
    if class.custom_only && !class.playable {
        errors.push(format!(
            "{at}: `custom_only`: a class kept for custom matches is one a seat may play; it cannot say `playable = false`"
        ));
    }
    if class.custom_only && class.fixture {
        errors.push(format!(
            "{at}: `custom_only`: a test fixture is never offered, so it needs no `custom_only`"
        ));
    }
    if class.abilities.is_empty() && class.includes.is_empty() && class.playable {
        errors.push(format!(
            "{at}: `abilities` is empty; a class without a kit says `playable = false`"
        ));
    }
}

/// Checks that `class` can pay for `ability` (its own or an included one):
/// `None` costs nothing, any other `resource` is one of the class's, and the
/// cost fits within its maximum.
pub(super) fn check_cost(
    class: Option<&ClassData>,
    ability: &AbilityData,
    at: &str,
    errors: &mut Vec<String>,
) {
    if ability.resource == "None" {
        if ability.resource_cost != 0 {
            errors.push(format!(
                "{at}: `resource_cost` must be 0 with `resource = \"None\"`"
            ));
        }
        return;
    }
    // A shared ability (ADR 0104) belongs to every class: it costs nothing.
    let Some(class) = class else {
        errors.push(format!(
            "{at}: a shared ability costs nothing: `resource = \"None\"`"
        ));
        return;
    };
    match class
        .resources
        .iter()
        .find(|resource| resource.id == ability.resource)
    {
        None => errors.push(format!(
            "{at}: `resource` `{}` is not a resource of class `{}`",
            ability.resource, class.id
        )),
        Some(resource) => check_range(
            ability.resource_cost,
            1,
            resource.max,
            at,
            "resource_cost",
            errors,
        ),
    }
}

/// Checks a class's `attack` (ADR 0125, the user's decision 2026-12-13):
/// required on a playable class; exactly one of `weapon = true` and
/// `spell`; a class with a weapon attacks with it, a class without one
/// with a spell of its kit that is cast at an enemy unit.
fn check_attack(
    class: &ClassData,
    kit: &[SpellId],
    keys: &BTreeMap<String, SpellId>,
    target_of: impl Fn(SpellId) -> TargetType,
    at: &str,
    errors: &mut Vec<String>,
) {
    let Some(attack) = &class.attack else {
        if class.playable {
            errors.push(format!(
                "{at}: a playable class needs `attack` (`{{ weapon = true }}` with a weapon, else `{{ spell = \"...\" }}`, ADR 0125)"
            ));
        }
        return;
    };
    let armed = class.auto_attack.weapon != Weapon::None;
    match (attack.weapon, attack.spell.as_deref()) {
        (true, Some(_)) | (false, None) => errors.push(format!(
            "{at}: `attack` takes exactly one of `weapon = true` and `spell`"
        )),
        (true, None) if !armed => errors.push(format!(
            "{at}: `attack.weapon`: the class has no weapon (`auto_attack.weapon = \"none\"`)"
        )),
        (true, None) => {}
        (false, Some(_)) if armed => errors.push(format!(
            "{at}: `attack.spell`: a class with a weapon attacks with it (`attack = {{ weapon = true }}`, ADR 0125)"
        )),
        (false, Some(id)) => match keys.get(id) {
            None => errors.push(format!(
                "{at}: `attack.spell` names `{id}`, which no class file defines"
            )),
            Some(spell) if !kit.contains(spell) => errors.push(format!(
                "{at}: `attack.spell` names `{id}`, which is not in the class's kit"
            )),
            Some(&spell) if target_of(spell) != TargetType::Enemy => errors.push(format!(
                "{at}: `attack.spell` names `{id}`, which does not target an enemy (`target_type = \"Enemy\"`)"
            )),
            Some(_) => {}
        },
    }
    if let Some(icon) = attack.icon_id.as_deref() {
        if !attack.weapon {
            errors.push(format!(
                "{at}: `attack.icon_id` only goes with `weapon = true` (a basic spell's icon is its own)"
            ));
        } else if !is_icon_id(icon) {
            errors.push(format!(
                "{at}: `attack.icon_id` `{icon}` must be lowercase letters and digits in words joined by single hyphens, starting with a letter, at most {MAX_ICON_ID_CHARS} characters"
            ));
        }
    }
}

/// Builds every class's kit (ADR 0095): the abilities of the classes it
/// `includes`, in order (only those carrying one of its `include_tags`,
/// when it names some), then its own, then for a playable class the shared
/// abilities (ADR 0104). An included class must be another
/// class of the data that includes nobody itself, named once, and the
/// including class must be able to pay for its abilities. A playable class
/// says what its attack input does ([`check_attack`]), and the default
/// class ([`Class::DEFAULT`]) must be defined, playable and attack with a
/// spell.
pub(super) fn build_kits(
    classes: &[(&str, ClassData)],
    shared: &[AbilityData],
    spells: &[(Option<usize>, usize)],
    keys: &BTreeMap<String, SpellId>,
    class_paths: &str,
    errors: &mut Vec<String>,
) -> Vec<Vec<SpellId>> {
    let position = |id: &str| classes.iter().position(|(_, class)| class.id == id);
    let def = |spell: &SpellId| match spells[spell.index()] {
        (Some(owner), index) => &classes[owner].1.abilities[index],
        (None, index) => &shared[index],
    };
    let owned_by = |owner: Option<usize>| {
        spells
            .iter()
            .enumerate()
            .filter(move |(_, (by, _))| *by == owner)
            .map(|(spell, _)| SpellId::new(spell as u16))
    };
    let mut kits = Vec::with_capacity(classes.len());
    for (path, class) in classes {
        let at = format!("{path}: class `{}`", class.id);
        let mut kit = Vec::new();
        for (index, included) in class.includes.iter().enumerate() {
            if class.includes[..index].contains(included) {
                errors.push(format!("{at}: `includes` names `{included}` twice"));
                continue;
            }
            if *included == class.id {
                errors.push(format!("{at}: `includes` names the class itself"));
                continue;
            }
            let Some(other) = position(included) else {
                errors.push(format!(
                    "{at}: `includes` names `{included}`, which no class file defines"
                ));
                continue;
            };
            let (other_path, other_class) = &classes[other];
            if !other_class.includes.is_empty() {
                errors.push(format!(
                    "{at}: `includes` names `{included}`, which includes other classes itself ({other_path})"
                ));
                continue;
            }
            for ability in other_class
                .abilities
                .iter()
                .filter(|ability| class.takes_included(ability))
            {
                let at = format!("{at}: included ability `{}`", ability.id);
                check_cost(Some(class), ability, &at, errors);
            }
            kit.extend(owned_by(Some(other)).filter(|spell| class.takes_included(def(spell))));
        }
        for (index, tag) in class.include_tags.iter().enumerate() {
            if class.includes.is_empty() {
                errors.push(format!("{at}: `include_tags` without `includes`"));
                break;
            }
            if class.include_tags[..index].contains(tag) {
                errors.push(format!("{at}: `include_tags` names `{tag}` twice"));
                continue;
            }
            let carried = class.includes.iter().any(|id| {
                classes.iter().any(|(_, other)| {
                    other.id == *id
                        && other
                            .abilities
                            .iter()
                            .any(|ability| ability.tags.contains(tag))
                })
            });
            if !carried {
                errors.push(format!(
                    "{at}: `include_tags` names `{tag}`, which no included ability carries"
                ));
            }
        }
        if let Some(own) = position(&class.id) {
            kit.extend(owned_by(Some(own)));
        }
        // Every playable class has the shared abilities, last (ADR 0104).
        if class.playable {
            kit.extend(owned_by(None));
        }
        // Each lingering ability holds at most one marker or zone per
        // fighter (ADR 0102), so this bounds a fighter's areas. A test
        // fixture may hold more (ADR 0111): past the bound its fighter's
        // oldest area gives way to a new one.
        let lingering = kit.iter().filter(|spell| def(spell).lingers()).count();
        if lingering > crate::zones::MAX_FIGHTER_AREAS && !class.fixture {
            errors.push(format!(
                "{at}: the kit has {lingering} telegraphed or zone abilities counting `includes`, more than {}",
                crate::zones::MAX_FIGHTER_AREAS
            ));
        }
        // At most one team zone a kit (TEMPLATE.md).
        let team_zones = kit.iter().filter(|spell| def(spell).team_zone()).count();
        if team_zones > 1 {
            errors.push(format!(
                "{at}: the kit has {team_zones} team zones (allies inside take less damage) counting `includes`, more than 1"
            ));
        }
        // A test fixture holds the mechanic fixtures (ADR 0104).
        let (most, why) = if class.fixture {
            (MAX_FIXTURE_KIT_ABILITIES, "a test fixture's limit")
        } else {
            (MAX_KIT_ABILITIES, "TEMPLATE.md's category maxima")
        };
        if kit.len() > most {
            errors.push(format!(
                "{at}: the kit has {} abilities counting `includes` and shared abilities, more than {most} ({why})",
                kit.len()
            ));
        }
        check_attack(
            class,
            &kit,
            keys,
            |spell| def(&spell).target_type,
            &at,
            errors,
        );
        kits.push(kit);
    }
    let default = Class::DEFAULT.id();
    match classes.iter().find(|(_, class)| class.id == default) {
        None => errors.push(format!(
            "{class_paths}: no class file defines class `{default}`, which a seat given no class plays"
        )),
        Some((path, class)) if !class.playable => errors.push(format!(
            "{path}: class `{default}`: the default class must be playable"
        )),
        // The default class's basic spell is the rules' shorthand attack
        // (`SpellId::attack`, ADR 0125).
        Some((path, class))
            if class
                .attack
                .as_ref()
                .is_some_and(|attack| attack.spell.is_none()) =>
        {
            errors.push(format!(
                "{path}: class `{default}`: the default class attacks with a spell (`attack = {{ spell = \"...\" }}`)"
            ))
        }
        Some((path, class)) if class.fixture => errors.push(format!(
            "{path}: class `{default}`: the default class cannot be a test fixture"
        )),
        Some(_) => {}
    }
    // Players and bots who choose nothing play this one (slice 4.1). A
    // data set without its file (a loader test's) seats no players.
    let player = Class::PLAYER_DEFAULT.id();
    match classes.iter().find(|(_, class)| class.id == player) {
        None => {}
        Some((path, class)) if !class.playable || class.fixture || class.custom_only => {
            errors.push(format!(
                "{path}: class `{player}`: the player default class must be offered (playable, not `fixture`, not `custom_only`)"
            ))
        }
        Some(_) => {}
    }
    kits
}

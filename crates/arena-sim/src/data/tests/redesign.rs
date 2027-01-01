//! The class redesign's rules (ADR 0231): what the loader takes and what
//! it refuses.

use super::*;

/// An ability cast at an enemy, `more` its further fields.
fn enemy_ability(effects: &str, more: &str) -> String {
    self_ability(effects, more)
        .replace("target_type = \"Self\"", "target_type = \"Enemy\"")
        .replace("range_mm = 0", "range_mm = 30_000")
}

/// Loads `ability` beside the fixtures; it must be refused with `words`.
#[track_caller]
fn refused(ability: &str, words: &str) {
    match with_ability(ability) {
        Ok(_) => panic!("loaded, but should say: {words}"),
        Err(errors) => assert_error(&errors, &[words]),
    }
}

const WOUND: &str = r#"[{ type = "DamageOverTime", amount = 2, duration_ms = 6_000, tick_interval_ms = 1_000, categories = ["Shadow"] }]"#;

#[test]
fn renewals_load_and_bad_ones_are_rejected() {
    let renew = |rule: &str| enemy_ability(WOUND, &format!("renew = {rule}\n"));
    with_ability(&renew(
        r#"{ within_ms = 3_000, effects = [{ type = "GainResource", resource = "Mana", amount = 1 }] }"#,
    ))
    .expect("a renewal loads");
    refused(&renew("{ within_ms = 6_000 }"), "must be below the aura's");
    refused(
        &renew(
            r#"{ within_ms = 3_000, effects = [{ type = "GainResource", resource = "Souls", amount = 1 }] }"#,
        ),
        "is not a resource of the ability's class",
    );
    refused(
        &renew(r#"{ within_ms = 3_000, effects = [{ type = "Heal", amount = 1 }] }"#),
        "only `GainResource` or `ApplyAura`",
    );
    refused(
        &renew(
            r#"{ within_ms = 3_000, effects = [{ type = "ApplyAura", ability = "blight", effect = 0 }] }"#,
        ),
        "which harms: it reaches enemies only",
    );
    refused(
        &enemy_ability(
            r#"[{ type = "ApplyCC", category = "Stun", duration_ms = 6_000 }]"#,
            "renew = { within_ms = 3_000 }\n",
        ),
        "can be renewed",
    );
}

#[test]
fn choices_load_and_bad_ones_are_rejected() {
    let choice = |each: &str, more: &str| {
        self_ability(
            &format!(
                r#"[{{ type = "ModifyAbilities", duration_ms = 8_000{more}, each = [{each}] }}]"#
            ),
            "",
        )
    };
    let free = r#"{ ability = "blight", cost_percent = -100 }"#;
    with_ability(&choice(free, ", consume = true")).expect("a choice loads");
    refused(&choice(&format!("{free}, {free}"), ""), "named twice");
    refused(&choice(r#"{ ability = "blight" }"#, ""), "changes nothing");
    refused(
        &choice(r#"{ ability = "nothing", instant = true }"#, ""),
        "names `nothing`",
    );
    refused(
        &choice(free, ", instant = true"),
        "names every ability and change itself",
    );
    refused(
        &choice(r#"{ ability = "blight", cost_percent = -101 }"#, ""),
        "`cost_percent` must be -100 to 100",
    );
    // A proc's chance.
    let proc = |on: &str, chance: u32| {
        self_ability(
            &format!(
                r#"[{{ type = "Proc", duration_ms = 8_000, on = "{on}", chance_percent = {chance}, effects = [{{ type = "GainResource", resource = "Mana", amount = 1 }}] }}]"#
            ),
            "",
        )
    };
    with_ability(&proc("OnDamageDealt", 15)).expect("a chance loads");
    refused(
        &proc("OnDamageDealt", 0),
        "`chance_percent` is 0, must be 1 to 100",
    );
    refused(&proc("OnExpire", 50), "`OnExpire` always fires");
}

#[test]
fn a_resource_condition_names_one_of_its_class() {
    let gated =
        |condition: &str| enemy_ability(AREA_DAMAGE, &format!("conditions = [{condition}]\n"));
    with_ability(&gated(
        r#"{ type = "CasterResource", resource = "Mana", at_least = 60 }"#,
    ))
    .expect("a minimum loads");
    refused(
        &gated(r#"{ type = "CasterResource", resource = "Souls", at_least = 1 }"#),
        "is not a resource of the ability's class",
    );
    refused(
        &gated(r#"{ type = "CasterResource", resource = "Mana" }"#),
        "`at_least` is 0",
    );
    refused(
        &gated(r#"{ type = "CasterResource", resource = "Mana", at_least = 5, at_most = 4 }"#),
        "`at_most` is 4",
    );
}

#[test]
fn marks_load_and_bad_ones_are_rejected() {
    let mark = |fields: &str| {
        enemy_ability(
            &format!(r#"[{{ type = "Mark", duration_ms = 8_000{fields} }}]"#),
            "",
        )
    };
    with_ability(&mark("")).expect("a plain mark loads");
    with_ability(&mark(
        r#", amount = 1_500, percent = 20, categories = ["Shadow"], on_dispel = [{ type = "GainResource", resource = "Mana", amount = 1 }]"#,
    ))
    .expect("a delayed curse loads");
    refused(
        &mark(", amount = 10"),
        "names its `categories`, and only then",
    );
    refused(
        &mark(r#", categories = ["Shadow"]"#),
        "names its `categories`, and only then",
    );
    refused(
        &mark(r#", percent = 101, categories = ["Shadow"]"#),
        "`percent` is 101",
    );
    refused(
        &mark(r#", on_dispel = [{ type = "Heal", amount = 1 }]"#),
        "only `GainResource` or `ApplyAura`",
    );
    refused(
        &mark(r#", on_dispel = [{ type = "GainResource", resource = "Souls", amount = 1 }]"#),
        "is not a resource of the ability's class",
    );
    refused(
        &self_ability(r#"[{ type = "Mark", duration_ms = 8_000 }]"#, ""),
        "Mark",
    );
}

#[test]
fn stances_health_shares_and_floors_are_checked() {
    with_ability(&self_ability(r#"[{ type = "Stance" }]"#, "")).expect("a stance loads");
    refused(
        &self_ability(r#"[{ type = "Stance", rest = "test_vent" }]"#, ""),
        "`Stance` rests in `test_vent`, which is no passive ability",
    );
    refused(
        &enemy_ability(r#"[{ type = "Stance" }]"#, ""),
        "a `Stance` needs a `Self` ability",
    );
    let share = WOUND.replace("amount = 2", "amount = 0, health_percent = 1");
    refused(
        &enemy_ability(&share, ""),
        "`health_percent` is for a `passive` ability's",
    );
    with_ability(&self_ability(
        r#"[{ type = "ResourceRates", resource = "Mana", duration_ms = 6_000, min_held = 80 }]"#,
        "",
    ))
    .expect("a floor loads");
}

/// The shipped files with one edit to the melee fixture; they must be
/// refused.
fn melee_with(from: &str, to: &str) -> Vec<String> {
    let path = "assets/data/classes/test_melee.toml";
    let edited = edit(
        include_str!("../../../../../assets/data/classes/test_melee.toml"),
        from,
        to,
    );
    let classes: Vec<Source<'_>> = CLASSES
        .iter()
        .map(|source| Source {
            path: source.path,
            text: if source.path == path {
                &edited
            } else {
                source.text
            },
        })
        .collect();
    CombatData::from_sources(COMBAT, &classes).expect_err(to)
}

#[test]
fn resource_powers_are_checked() {
    let power = r#"{ type = "ResourcePower", resource = "Momentum", every = 10, damage_done = 3, while_aura = "test_coldeye" }"#;
    for (from, to, words) in [
        ("\"Momentum\"", "\"Souls\"", "is not a resource of class"),
        ("every = 10", "every = 0", "`every` is 0"),
        ("damage_done = 3, ", "", "changes nothing"),
        (
            "damage_done = 3",
            "damage_done = -11",
            "at a full `Momentum`",
        ),
        ("test_coldeye", "test_strike", "while_aura"),
    ] {
        assert_error(&melee_with(power, &power.replace(from, to)), &[words]);
    }
}

#[test]
fn percent_scales_extra_pulses_and_bearing_gains_are_checked() {
    let scaled = |scale: &str| {
        enemy_ability(
            &format!(
                r#"[{{ type = "Damage", amount = 1_000, categories = ["Shadow"], scale = {{ {scale} }} }}]"#
            ),
            "",
        )
    };
    with_ability(&scaled(r#"percent = 25, auras = ["blight"]"#)).expect("a percent loads");
    refused(
        &scaled(r#"percent = 25, per_aura = 1, auras = ["blight"]"#),
        "`per_aura` or `percent`, not both",
    );
    refused(&scaled(r#"auras = ["blight"]"#), "`per_aura` is 0");
    with_ability(&enemy_ability(
        r#"[{ type = "TickAura", ability = "blight" }]"#,
        "",
    ))
    .expect("an extra pulse loads");
    refused(
        &enemy_ability(r#"[{ type = "TickAura", ability = "hobble" }]"#, ""),
        "deals no damage over time",
    );
    let gain = r#"trigger = "OnBearing", amount = 3, every_ms = 8_000, abilities = ["test_rot"]"#;
    for (from, to, words) in [
        (", every_ms = 8_000", "", "needs `every_ms`"),
        (
            r#", abilities = ["test_rot"]"#,
            "",
            "`OnBearing` needs `abilities`",
        ),
    ] {
        assert_error(&melee_with(gain, &gain.replace(from, to)), &[words]);
    }
}

#[test]
fn counters_load_and_bad_ones_are_rejected() {
    let counter = |rule: &str| {
        self_ability(
            &format!(r#"[{{ type = "Levels", {rule} }}]"#),
            "passive = true\n",
        )
        .replace("gcd = \"Normal\"", "gcd = \"Off\"")
    };
    let used = r#"gain = [{ on = "Used", abilities = ["rift_bolt"] }]"#;
    with_ability(&counter(&format!(
        "max = 2, damage_done_percent = [5, 10], {used}"
    )))
    .expect("a counter loads");
    refused(
        &self_ability(
            &format!(r#"[{{ type = "Levels", max = 1, shield_percent = [5], {used} }}]"#),
            "",
        ),
        "the only effect of a `passive` ability",
    );
    refused(
        &counter(&format!("max = 2, damage_done_percent = [5], {used}")),
        "must have one for each of 2 levels",
    );
    refused(&counter(&format!("max = 2, {used}")), "changes nothing");
    refused(
        &counter("max = 1, shield_percent = [5], gain = []"),
        "`gain` is empty",
    );
    refused(
        &counter(
            r#"max = 1, shield_percent = [5], gain = [{ on = "Kept", abilities = ["rift_bolt"], every_ms = 1_000 }]"#,
        ),
        "leaves no aura",
    );
    refused(
        &counter(&format!(
            r#"max = 1, shield_percent = [5], {used}, lose = [{{ on = "Interrupted", levels = 2 }}]"#
        )),
        "`levels`",
    );
    let errors = melee_with(
        r#"resource = "Energy", at_least = 81, abilities = ["test_vent""#,
        r#"resource = "Souls", at_least = 81, abilities = ["test_vent""#,
    );
    assert_error(&errors, &["`Souls` is not a resource of class"]);
}

#[test]
fn procs_for_low_allies_load_and_bad_ones_are_rejected() {
    let proc = |rule: &str, to: &str, effect: &str| {
        self_ability(
            &format!(
                r#"[{{ type = "Proc", duration_ms = 9_000, on = "OnAllyLow", {rule}{to}, effects = [{effect}] }}]"#
            ),
            "",
        )
    };
    let gain = r#"{ type = "GainResource", resource = "Mana", amount = 1 }"#;
    let both = "below_percent = 35, range_mm = 9_000";
    with_ability(&proc(both, "", gain)).expect("the trigger loads");
    refused(
        &proc("range_mm = 9_000", "", gain),
        "`below_percent` goes with `OnAllyLow`",
    );
    refused(
        &proc("below_percent = 35", "", gain),
        "`range_mm` goes with",
    );
    // The other unit is a friend: nothing harmful.
    refused(
        &proc(
            both,
            r#", to = "Other""#,
            r#"{ type = "DamageTaken", percent = 10, duration_ms = 5_000 }"#,
        ),
        "immunity_probe",
    );
}

#[test]
fn slows_on_running_away_load_and_bad_ones_are_rejected() {
    let slow = |percent: i32, degrees: u32| {
        enemy_ability(
            &format!(
                r#"[{{ type = "MovementSpeed", percent = {percent}, duration_ms = 5_000, fleeing_degrees = {degrees} }}]"#
            ),
            "",
        )
    };
    with_ability(&slow(-40, 120)).expect("the slow loads");
    refused(&slow(-40, 360), "`fleeing_degrees`");
    refused(&slow(40, 120), "`fleeing_degrees` is for a slow");
}

#[test]
fn hits_that_hits_add_load_and_bad_ones_are_rejected() {
    let gnaw = |rule: &str| enemy_ability(WOUND, &format!("on_spent = {{ {rule} }}\n"));
    with_ability(&gnaw(
        r#"resource = "Mana", damage = 9, categories = ["Shadow"]"#,
    ))
    .expect("the rule loads");
    refused(
        &gnaw(r#"resource = "Souls", damage = 9, categories = ["Shadow"]"#),
        "is not a resource of the ability's class",
    );
    let blow = r#"[{ type = "Damage", amount = 9, categories = ["Shadow"] }]"#;
    refused(
        &enemy_ability(
            blow,
            "on_spent = { resource = \"Mana\", damage = 9, categories = [\"Shadow\"] }\n",
        ),
        "that leaves an aura",
    );
    let share = |effects: &str, zone: &str, most: u32| {
        enemy_ability(
            effects,
            &format!("zone_share = {{ zone = \"{zone}\", percent = 50, max_targets = {most} }}\n"),
        )
    };
    refused(&share(blow, "rift_bolt", 3), "which leaves no ground zone");
    refused(&share(blow, "rift_bolt", 9), "`zone_share.max_targets`");
    refused(&share(WOUND, "rift_bolt", 3), "with `Damage`");
}

/// Being moved may have steps and a window of its own; today's data keeps
/// the general ones.
#[test]
fn displacement_steps_load_and_bad_ones_are_rejected() {
    use crate::diminishing::DrKind;
    const WINDOW: &str = "reset_window_ms = 20_000\n";
    let with = |own: &str| format!("{WINDOW}displacement = {own}\n");
    let own = with("{ steps_percent = [100, 0], reset_window_ms = 15_000 }");
    let data = load(&edit(FIXTURE_COMBAT, WINDOW, &own), FIXTURE_CLASSES).expect("own steps load");
    let dr = &data.rules().diminishing_returns;
    assert_eq!(dr.of(DrKind::Displacement), (&[100, 0][..], 15_000));
    assert_eq!(dr.of(DrKind::Stun), (&dr.steps_percent[..], 20_000));
    for (own, words) in [
        (
            "{ steps_percent = [100, 50], reset_window_ms = 15_000 }",
            "must end at 0",
        ),
        (
            "{ steps_percent = [], reset_window_ms = 15_000 }",
            "must list percentages",
        ),
        (
            "{ steps_percent = [100, 0], reset_window_ms = 0 }",
            "must be above 0",
        ),
    ] {
        let errors = with_rules(WINDOW, &with(own));
        assert_error(&errors, &["`diminishing_returns.displacement.", words]);
    }
    let live = &CombatData::embedded().rules().diminishing_returns;
    assert_eq!(live.displacement, None, "switched on with the new kits");
    assert_eq!(
        live.of(DrKind::Displacement),
        (&live.steps_percent[..], live.reset_window_ms)
    );
}

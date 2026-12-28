//! The shared rules: resources, schools, crits, stats, gains, preparation.

use super::*;

#[test]
fn resource_rules_are_checked() {
    assert_error(
        &with_class(PD, "start = 100", "start = 101"),
        &[
            FIXTURE_PATHS[PD],
            "resource `Mana`",
            "`start` 101 is above `max` 100",
        ],
    );
    assert_error(
        &with_class(PD, "max = 100", "max = 0"),
        &[FIXTURE_PATHS[PD], "resource `Mana`", "`max`"],
    );
    assert_error(
        &with_class(
            PD,
            "regen = { amount = 1, every_ms = 100 }",
            "regen = { amount = 1, every_ms = 0 }",
        ),
        &[FIXTURE_PATHS[PD], "resource `Mana`", "`regen.every_ms`"],
    );
    assert_error(
        &with_class(PD, "id = \"Mana\"", "id = \"Mojo\""),
        &[FIXTURE_PATHS[PD], "resource `Mojo`", "not a resource"],
    );
    // An ability cost must name a resource of its own class (and of the
    // classes that include it; see `costs_name_a_resource_of_their_class`).
    assert_error(
        &with_class(TEST, "id = \"Mana\"", "id = \"Toxicity\""),
        &[
            FIXTURE_PATHS[TEST],
            "ability `blight`",
            "`resource` `Mana` is not a resource of class `test`",
        ],
    );
    assert_error(
        &with_class(
            PD,
            "resource = \"Mana\"\nresource_cost = 40",
            "resource = \"None\"\nresource_cost = 40",
        ),
        &[
            FIXTURE_PATHS[PD],
            "ability `mend`",
            "`resource_cost` must be 0",
        ],
    );
    assert_error(
        &with_class(
            PD,
            "weapon = \"none\"",
            "weapon = \"two_handed\"\nswing_ms = 3_000\ndamage = 9",
        ),
        &[FIXTURE_PATHS[PD], "only melee classes auto attack"],
    );
}

#[test]
fn crit_resilience_and_dr_kinds_are_checked() {
    assert_error(
        &with_rules("chance_percent = 24", "chance_percent = 101"),
        &["`crit.chance_percent` is 101, must be 0 to 100"],
    );
    assert_error(
        &with_rules("root = \"Root\"", "root = \"Displacement\""),
        &[
            "`diminishing_returns.kinds`",
            "Root cannot count as Displacement",
        ],
    );
    assert_error(
        &with_rules("root = \"Root\"\n", ""),
        &["missing field `root`"],
    );
    // At most 255 steps (applications are counted in a byte).
    let steps = |count: usize| {
        let mut steps = vec!["100"; count - 1];
        steps.push("0");
        format!("steps_percent = [{}]", steps.join(", "))
    };
    assert_error(
        &with_rules("steps_percent = [100, 50, 0]", &steps(256)),
        &["`diminishing_returns.steps_percent` lists more than 255 steps"],
    );
    load(
        &edit(FIXTURE_COMBAT, "steps_percent = [100, 50, 0]", &steps(255)),
        FIXTURE_CLASSES,
    )
    .expect("255 steps load");
    // Sharing a kind is data: fear and incapacitate on one counter load.
    let shared = edit(FIXTURE_COMBAT, "fear = \"Fear\"", "fear = \"Incapacitate\"");
    let data = load(&shared, FIXTURE_CLASSES).expect("controls may share a kind");
    assert_eq!(
        data.rules().diminishing_returns.kinds.of(Control::Fear),
        DrKind::Incapacitate
    );
    // Crits and resilience are off in the fixture, as in matches before.
    let rules = fixture().rules().clone();
    assert!(!rules.crit.enabled && !rules.resilience.enabled);
}

/// `[stats]` (ADR 0168): absent it gives no points; present, its default
/// build fits the budget and no stat's points run past what the rules bear.
#[test]
fn stat_points_are_optional_and_checked() {
    use crate::stats::StatPoints;
    let none = fixture().rules().clone();
    assert_eq!(none.stats, StatRules::default());
    assert!(StatPoints::NONE.is_valid_under(&none));
    let one = StatPoints {
        crit: 1,
        ..StatPoints::NONE
    };
    assert!(!one.is_valid_under(&none), "nothing to spend");

    const STATS: &str = "[stats]
points = 30
cast_speed_permille = 5
crit_permille = 10
defense_permille = 5
ruin_permille = 5
default_build = { cast_speed = 9, crit = 10, defense = 10, ruin = 1 }

[resilience]";
    let with = |from: &str, to: &str| {
        load(
            &edit(FIXTURE_COMBAT, "[resilience]", &edit(STATS, from, to)),
            FIXTURE_CLASSES,
        )
    };
    let rules = with("points = 30", "points = 30").unwrap().rules().clone();
    let build = rules.stats.default_build;
    assert_eq!(build.total(), 30);
    assert_eq!(
        (
            build.cast_speed_permille(&rules),
            build.crit_permille(&rules),
            build.defense_permille(&rules),
            build.ruin_permille(&rules)
        ),
        (45, 100, 50, 5)
    );
    assert!(build.is_valid_under(&rules) && one.is_valid_under(&rules));
    let over = StatPoints { crit: 11, ..build };
    assert!(!over.is_valid_under(&rules));
    // A default build may leave points unspent.
    with("defense = 10,", "defense = 0,").expect("an unspent default loads");

    for (from, to, part) in [
        ("points = 30", "points = 256", "`stats.points` is 256"),
        (
            "points = 30",
            "points = 29",
            "`stats.default_build` spends 30 of 29",
        ),
        (
            "cast_speed_permille = 5",
            "cast_speed_permille = 34",
            "`stats.cast_speed_permille` is 34",
        ),
        (
            "\ncrit_permille = 10",
            "\ncrit_permille = 34",
            "`stats.crit_permille` is 34",
        ),
        (
            "defense_permille = 5",
            "defense_permille = 31",
            "`stats.defense_permille` is 31",
        ),
        (
            "\nruin_permille = 5",
            "\nruin_permille = 34",
            "`stats.ruin_permille` is 34",
        ),
        ("crit = 10", "mastery = 10", "mastery"),
        ("ruin_permille = 5\n", "", "ruin_permille"),
        ("defense_permille = 5\n", "", "defense_permille"),
    ] {
        assert_error(&with(from, to).expect_err(part), &[part]);
    }
}

/// Schools (ADR 0107): the rules' list names them in order, every ability
/// names one or "None", and a `physical` school's abilities are physical
/// or martial for dispels.
#[test]
fn schools_are_read_in_order_and_named_by_every_ability() {
    use crate::schools::School;
    let data = fixture();
    let ids: Vec<_> = data.rules().schools.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["Martial", "Alchemy", "Nature"]);
    assert!(data.rules().schools[0].physical);
    assert!(!data.rules().schools[1].physical);
    assert_eq!(data.school("Alchemy"), Some(School::new(1)));
    assert_eq!(data.school("None"), None);
    assert_eq!(data.school("Frost"), None);
    let kit = fixture_kit();
    let school = |key: &str| kit.spells[data.spell_id(key).unwrap().index()].school;
    assert_eq!(school("rift_bolt"), Some(School::new(1)));
    assert_eq!(school("mend"), Some(School::new(2)));
    assert_eq!(school("haft_strike"), Some(School::new(0)));
    // "None": a schoolless ability.
    let none = area_ability("Enemy", 0, AREA_DAMAGE, "").replace("\"Alchemy\"", "\"None\"");
    let data: &'static CombatData = Box::leak(Box::new(with_ability(&none).unwrap()));
    let kit = ArenaKit::from_data(data);
    assert_eq!(
        kit.spells[data.spell_id("area_probe").unwrap().index()].school,
        None
    );
}

/// The loader refuses an ability without a school or naming one the rules
/// lack, `Lockout` on a schoolless ability, and a bad school list.
#[test]
fn schools_are_checked() {
    // Missing: the field is required.
    let missing = area_ability("Enemy", 0, AREA_DAMAGE, "").replace("school = \"Alchemy\"\n", "");
    assert_error(
        &with_ability(&missing).expect_err("no school"),
        &["missing field `school`"],
    );
    let unknown = area_ability("Enemy", 0, AREA_DAMAGE, "").replace("\"Alchemy\"", "\"Frost\"");
    assert_error(
        &with_ability(&unknown).expect_err("an unknown school"),
        &[
            "area_probe",
            "`school` `Frost` is not a school of combat.toml",
            "Martial, Alchemy, Nature",
        ],
    );
    // Only an ability with a school can be locked out.
    let schoolless = area_ability("Enemy", 0, AREA_DAMAGE, "")
        .replace("\"Alchemy\"\n", "\"None\"\nusable_while = [\"Lockout\"]\n");
    assert_error(
        &with_ability(&schoolless).expect_err("Lockout without a school"),
        &["area_probe", "names `Lockout` on an ability with no school"],
    );
    let locked = area_ability("Enemy", 0, AREA_DAMAGE, "").replace(
        "\"Alchemy\"\n",
        "\"Alchemy\"\nusable_while = [\"Lockout\"]\n",
    );
    with_ability(&locked).unwrap();
    // The list: no "None", one capitalised word each, each once.
    for (to, error) in [
        (
            "id = \"None\"",
            "must be one capitalised word, not \"None\"",
        ),
        ("id = \"nature\"", "must be one capitalised word"),
        ("id = \"Two Words\"", "must be one capitalised word"),
        (
            "id = \"Alchemy\"\n\n[[schools]]\nid = \"Alchemy\"",
            "`id` is used twice",
        ),
    ] {
        let errors = with_rules("id = \"Nature\"", to);
        assert_error(&errors, &["combat.toml", error]);
    }
    let mut many = FIXTURE_COMBAT.to_owned();
    for n in 0..crate::schools::MAX_SCHOOLS {
        many.push_str(&format!(
            "\n[[schools]]\nid = \"Extra{}\"\n",
            char::from(b'A' + n as u8)
        ));
    }
    assert_error(
        &load(&many, FIXTURE_CLASSES).expect_err("too many schools"),
        &["`schools` lists 19, at most 16 are allowed"],
    );
}

/// A `physical` school makes its abilities physical or martial for
/// dispels (ADR 0105, ADR 0107): a damage-free Martial control is `None`
/// or `Bleed`, never `Magic`; the same control of a spell school may be
/// `Magic`.
#[test]
fn a_physical_schools_effects_are_never_dispellable() {
    let shout = |school: &str, dispel: &str| {
        area_ability("Enemy", 0, AREA_STUN, "")
            .replace("\"Alchemy\"", &format!("\"{school}\""))
            .replace("dispel = \"Magic\"", &format!("dispel = \"{dispel}\""))
    };
    assert_error(
        &with_ability(&shout("Martial", "Magic")).expect_err("a martial Magic stun"),
        &[
            "area_probe",
            "a physical or martial ability's effects are never dispellable",
        ],
    );
    with_ability(&shout("Martial", "None")).unwrap();
    with_ability(&shout("Alchemy", "Magic")).unwrap();
    let data = fixture();
    let martial = data.ability(data.spell_id("clout").unwrap());
    assert!(is_martial(martial, Some(data.rules())));
    assert!(!is_martial(martial, None));
}

/// A `DamageTaken` effect's own `school` (ADR 0107, amended for the
/// Sunwarden's Crucible Blow) makes it a spell's effect inside a martial
/// ability: a Magic debuff after a Martial blow is valid with a spell
/// school named on the effect, refused without it.
#[test]
fn a_damage_taken_effect_of_its_own_spell_school_may_be_magic() {
    let blow = |school: &str| {
        let effects = format!(
            "[{{ type = \"Damage\", amount = 10, categories = [\"Physical\"] }}, \
             {{ type = \"DamageTaken\", percent = 10, duration_ms = 1_000{school}, dispel = \"Magic\" }}]"
        );
        area_ability("Enemy", 0, "EFFECTS", "")
            .replace("\"Alchemy\"", "\"Martial\"")
            .replace("dispel = \"Magic\"\neffects", "dispel = \"None\"\neffects")
            .replace("EFFECTS", &effects)
    };
    assert_error(
        &with_ability(&blow("")).expect_err("a martial Magic debuff"),
        &[
            "area_probe",
            "a physical or martial ability's effects are never dispellable",
        ],
    );
    with_ability(&blow(", school = \"Alchemy\"")).unwrap();
}

/// The damage categories Radiant, Arcane and Water (ADR 0107) read like
/// the others; a name the rules lack is refused.
#[test]
fn radiant_arcane_and_water_are_damage_categories() {
    use crate::spells::DamageCategory;
    for (name, category) in [
        ("Radiant", DamageCategory::Radiant),
        ("Arcane", DamageCategory::Arcane),
        ("Water", DamageCategory::Water),
    ] {
        let effects = format!("[{{ type = \"Damage\", amount = 10, categories = [\"{name}\"] }}]");
        let data: &'static CombatData = Box::leak(Box::new(
            with_ability(&area_ability("Enemy", 0, &effects, "")).unwrap(),
        ));
        let kit = ArenaKit::from_data(data);
        let probe = &kit.spells[data.spell_id("area_probe").unwrap().index()];
        assert!(matches!(
            &probe.effects[0],
            SpellEffect::Damage { categories, .. } if categories == &[category]
        ));
    }
    let frost = r#"[{ type = "Damage", amount = 10, categories = ["Frost"] }]"#;
    assert_error(
        &with_ability(&area_ability("Enemy", 0, frost, "")).expect_err("no Frost category"),
        &["unknown variant `Frost`"],
    );
}

/// A synthetic class of every resource rule (ADR 0108), valid as written.
const RESOURCE_PROBE: &str = r#"id = "riftcaller"
name = "Riftcaller"
role = "caster"
playable = false
colour = "sky-5"
health_pool = 30_000
summary = "synthetic"

[guide]
role = "synthetic"

[[resources]]
id = "Flux"
max = 100
start = 0
decay = { amount = 5, every_ms = 1_000, when = "NoGain", after_ms = 6_000 }
gains = [
  { trigger = "OnHealthLost", amount = 1, every_percent = 1 },
  { trigger = "OnBeat", amount = 8, window_ms = 3_000 },
  { trigger = "OnSpellCompleted", amount = 1, unless_aura = "probe_rates" },
  { trigger = "OnSpellCompleted", amount = 2, while_aura = "probe_rates" },
]

[[passives]]
id = "probe_brim"
name = "Probe Brim"
effects = [
  { type = "Threshold", resource = "Flux", at_least = 80, ability = "probe_held" },
  { type = "ResourceGain", resource = "Flux", gain = { trigger = "OnHit", amount = 2, abilities = ["probe_finish"], max_per_cast = 6 } },
]

[auto_attack]
weapon = "none"

[[abilities]]
id = "probe_finish"
name = "Probe Finish"
target_type = "Enemy"
resource = "None"
resource_cost = 0
spend_all = { resource = "Flux", min = 20 }
cast_time_ms = 0
cooldown_ms = 1_000
gcd = "Normal"
range_mm = 6_000
cast_while_moving = true
school = "Alchemy"
effects = [
  { type = "Damage", amount = 0, per_spent = 10, categories = ["Shadow"] },
  { type = "ApplyCC", category = "Stun", duration_ms = 1_000, dispel = "None", per_spent_steps = [{ at_least = 40, add_ms = 1_000 }, { at_least = 70, add_ms = 2_000 }] },
]

[[abilities]]
id = "probe_pay"
name = "Probe Pay"
target_type = "Friendly"
resource = "None"
resource_cost = 0
health_cost = 1_000
cast_time_ms = 0
cooldown_ms = 1_000
gcd = "Normal"
range_mm = 6_000
cast_while_moving = true
school = "Alchemy"
effects = [{ type = "Heal", amount = 100 }]

[[abilities]]
id = "probe_held"
name = "Probe Held"
target_type = "Self"
resource = "None"
resource_cost = 0
cast_time_ms = 0
cooldown_ms = 0
gcd = "Off"
range_mm = 0
cast_while_moving = true
school = "None"
passive = true
dispel = "None"
effects = [
  { type = "DamageDone", percent = 10, duration_ms = 1_000 },
  { type = "DamageOverTime", amount = 10, duration_ms = 1_000, tick_interval_ms = 1_000, categories = ["Shadow"], non_lethal = true },
]

[[abilities]]
id = "probe_rates"
name = "Probe Rates"
target_type = "Self"
resource = "None"
resource_cost = 0
cast_time_ms = 0
cooldown_ms = 1_000
gcd = "Normal"
range_mm = 0
cast_while_moving = true
school = "Alchemy"
dispel = "Magic"
effects = [{ type = "ResourceRates", resource = "Flux", duration_ms = 5_000, gain_percent = 50 }]
"#;

/// Every resource rule (ADR 0108) loads into the kit, and each bad value is
/// refused with its place.
#[test]
fn resource_systems_load_and_are_checked() {
    let data = load_with_extra(RESOURCE_PROBE).expect("the probe is valid");
    let probe = data.class("riftcaller").unwrap();
    assert_eq!(probe.resources[0].gains.len(), 4);
    let rates = data.spell_id("probe_rates");
    let finish = data.spell_id("probe_finish").unwrap();
    let kit = ArenaKit::from_data(Box::leak(Box::new(data)));
    let gains = &kit.class(crate::classes::Class::Riftcaller).gains;
    assert!(
        gains
            .iter()
            .any(|gain| gain.unless_aura == rates && gain.while_aura.is_none())
    );
    assert!(
        gains
            .iter()
            .any(|gain| gain.while_aura == rates && gain.unless_aura.is_none())
    );
    let stun = kit.spells[finish.index()].leaf(1);
    assert!(stun.has_steps());
    assert_eq!(
        (
            stun.step_ticks(39),
            stun.step_ticks(40),
            stun.step_ticks(69),
            stun.step_ticks(100)
        ),
        (0, 30, 30, 60)
    );
    let bad = |from: &str, to: &str, parts: &[&str]| {
        let errors = load_with_extra(&edit(RESOURCE_PROBE, from, to))
            .expect_err("the edit must be rejected");
        let mut expected = vec!["riftcaller.toml"];
        expected.extend_from_slice(parts);
        assert_error(&errors, &expected);
    };
    // Decay waits.
    bad(
        ", when = \"NoGain\", after_ms = 6_000",
        ", when = \"NoGain\"",
        &["resource `Flux`", "needs `decay.after_ms`"],
    );
    bad(
        ", when = \"NoGain\", after_ms = 6_000",
        ", after_ms = 6_000",
        &["`decay.after_ms` is only for"],
    );
    bad(
        ", when = \"NoGain\", after_ms = 6_000",
        ", when = \"OutOfCombat\", after_ms = 6_000",
        &["`decay.after_ms` is only for"],
    );
    // Gain rules.
    bad(
        "amount = 1, every_percent = 1 }",
        "amount = 1 }",
        &["gain `OnHealthLost`", "needs `every_percent`"],
    );
    bad(
        "amount = 8, window_ms = 3_000 }",
        "amount = 8 }",
        &["gain `OnBeat`", "needs `window_ms`"],
    );
    bad(
        "window_ms = 3_000",
        "window_ms = 60_100",
        &["`window_ms` 60100 ms is longer than 60000 ms"],
    );
    bad(
        "after_ms = 6_000",
        "after_ms = 90_000",
        &["`decay.after_ms` 90000 ms is longer than 60000 ms"],
    );
    bad(
        "trigger = \"OnBeat\"",
        "trigger = \"OnStrainJump\"",
        &["gain `OnStrainJump`", "`window_ms` does not apply"],
    );
    bad(
        "trigger = \"OnBeat\", amount = 8",
        "trigger = \"OnSwing\", amount = 8",
        &["needs a weapon"],
    );
    bad(
        "amount = 2, abilities = [\"probe_finish\"]",
        "amount = 2, abilities = [\"nothing\"]",
        &["`nothing`"],
    );
    bad("max_per_cast = 6", "max_per_cast = 1", &["`max_per_cast`"]);
    bad(
        "unless_aura = \"probe_rates\"",
        "unless_aura = \"probe_pay\"",
        &["`unless_aura` names `probe_pay`, which leaves no aura"],
    );
    bad(
        "unless_aura = \"probe_rates\"",
        "unless_aura = \"nothing\"",
        &["`unless_aura` names `nothing`"],
    );
    bad(
        "amount = 2, while_aura = \"probe_rates\"",
        "amount = 2, while_aura = \"probe_rates\", unless_aura = \"probe_rates\"",
        &["both name `probe_rates`"],
    );
    // A finisher's crowd control steps.
    bad(
        "at_least = 40, add_ms",
        "at_least = 20, add_ms",
        &["ability `probe_finish`", "`at_least` 20 is not above 20"],
    );
    bad(
        "at_least = 70, add_ms",
        "at_least = 101, add_ms",
        &["`at_least` 101 is not above 40 and at most 100"],
    );
    bad(
        "at_least = 70, add_ms = 2_000",
        "at_least = 70, add_ms = 1_000",
        &["`add_ms` 1000 is not more than 1000"],
    );
    bad(
        "at_least = 70, add_ms = 2_000",
        "at_least = 70, add_ms = 2_050",
        &["`per_spent_steps.add_ms` 2050 ms is not a whole number of ticks"],
    );
    bad(
        "add_ms = 2_000 }]",
        "add_ms = 2_000 }, { at_least = 80, add_ms = 3_000 }, { at_least = 90, add_ms = 4_000 }, { at_least = 100, add_ms = 5_000 }]",
        &["holds 5 steps, more than 4"],
    );
    bad(
        "{ at_least = 40, add_ms = 1_000 }",
        "{ at_least = 40, add_ms = 1_000, per_point = 1 }",
        &["unknown field `per_point`"],
    );
    // Thresholds.
    bad("at_least = 80", "at_least = 101", &["at_least"]);
    bad(
        "ability = \"probe_held\"",
        "ability = \"probe_rates\"",
        &["is not a `passive` ability"],
    );
    // Finishers and health costs.
    bad(
        "min = 20",
        "min = 0",
        &["ability `probe_finish`", "spend_all.min"],
    );
    bad(
        "resource = \"Flux\", min = 20",
        "resource = \"Mana\", min = 20",
        &["`spend_all.resource` `Mana`"],
    );
    bad(
        "spend_all = { resource = \"Flux\", min = 20 }\n",
        "",
        &["ability `probe_finish`", "needs a finisher"],
    );
    bad(
        "health_cost = 1_000",
        "health_cost = 30_000",
        &["ability `probe_pay`", "health_cost"],
    );
    bad(
        "per_spent = 10, categories = [\"Shadow\"] }",
        "per_spent = 10, categories = [\"Shadow\"], school = \"Song\" }",
        &["`school` `Song`"],
    );
    // Passive abilities and their pulse.
    bad(
        "passive = true",
        "passive = false",
        &["ability `probe_held`"],
    );
    bad(", non_lethal = true", "", &["ability `probe_held`"]);
    bad(
        "cooldown_ms = 0\ngcd = \"Off\"",
        "cooldown_ms = 0\ngcd = \"Normal\"",
        &["a `passive` ability is"],
    );
    // Rate auras.
    bad(
        "gain_percent = 50",
        "gain_percent = 300",
        &["`gain_percent` is 300"],
    );
    bad(
        "gain_percent = 50",
        "gain_percent = 0",
        &["changes nothing"],
    );
}

/// The global resource rules and the school flags decided 2026-12-12.
#[test]
fn resource_rules_and_school_flags_are_checked() {
    assert_error(
        &with_rules("min_rate_percent = -100", "min_rate_percent = 10"),
        &["`resources.min_rate_percent` is 10"],
    );
    assert_error(
        &with_rules("max_rate_percent = 200", "max_rate_percent = 5_000"),
        &["`resources.max_rate_percent` is 5000"],
    );
    // A school no interrupt locks: `usable_while = ["Lockout"]` is
    // pointless there.
    let rules = edit(
        FIXTURE_COMBAT,
        "id = \"Martial\"\nphysical = true\n",
        "id = \"Martial\"\nphysical = true\nlockable = false\nsilence_exempt = true\n",
    );
    let data = load(&rules, FIXTURE_CLASSES).expect("the flags load");
    let martial = data
        .rules()
        .schools
        .iter()
        .find(|school| school.id == "Martial")
        .unwrap();
    assert!(!martial.lockable && martial.silence_exempt);
    let test = edit(
        FIXTURE_CLASSES[TEST],
        "id = \"haft_strike\"",
        "id = \"haft_strike\"\nusable_while = [\"Lockout\"]",
    );
    assert_error(
        &load(&rules, [FIXTURE_CLASSES[PD], &test]).expect_err("Lockout on Martial"),
        &[
            "ability `haft_strike`",
            "no interrupt locks school `Martial`",
        ],
    );
}

/// A gain's per-source caps (ADR 0113): only on health lost, each of an
/// ability the rule counts, once, within the resource.
#[test]
fn gain_caps_are_checked() {
    let bad = |from: &str, to: &str, parts: &[&str]| {
        let errors = load_with_extra(&edit(RESOURCE_PROBE, from, to))
            .expect_err("the edit must be rejected");
        assert_error(&errors, parts);
    };
    let lost = "{ trigger = \"OnHealthLost\", amount = 1, every_percent = 1 }";
    let capped = |caps: &str| {
        format!(
            "{{ trigger = \"OnHealthLost\", amount = 1, every_percent = 1, abilities = [\"probe_pay\"], caps = [{caps}] }}"
        )
    };
    assert!(
        load_with_extra(&edit(
            RESOURCE_PROBE,
            lost,
            &capped("{ ability = \"probe_pay\", max = 30 }")
        ))
        .is_ok()
    );
    bad(
        lost,
        &capped("{ ability = \"probe_held\", max = 30 }"),
        &["`caps` names `probe_held`, which the rule's `abilities` leave out"],
    );
    bad(
        lost,
        &capped("{ ability = \"probe_pay\", max = 0 }"),
        &["caps.max"],
    );
    bad(
        lost,
        &capped("{ ability = \"probe_pay\", max = 10 }, { ability = \"probe_pay\", max = 20 }"),
        &["`caps` names `probe_pay` twice"],
    );
    bad(
        lost,
        &capped("{ ability = \"nowhere\", max = 10 }"),
        &["`caps` names `nowhere`, which no class file defines"],
    );
    bad(
        "{ trigger = \"OnBeat\", amount = 8, window_ms = 3_000 }",
        "{ trigger = \"OnBeat\", amount = 8, window_ms = 3_000, caps = [{ ability = \"probe_pay\", max = 10 }] }",
        &["caps"],
    );
}

/// The preparation phase (ADR 0119): the fixture's 15 s in ticks, and a
/// length past a minute or not in whole ticks refused.
#[test]
fn the_preparation_phase_reads_and_validates() {
    let data = fixture();
    assert_eq!(data.rules().round.preparation_ms, 15_000);
    assert_eq!(
        data.rules().round.preparation_ticks(),
        15 * crate::TICKS_PER_SECOND
    );
    assert_error(
        &with_rules("preparation_ms = 15_000", "preparation_ms = 60_100"),
        &["round.preparation_ms"],
    );
    assert_error(
        &with_rules("preparation_ms = 15_000", "preparation_ms = 15_050"),
        &["round.preparation_ms", "whole number of ticks"],
    );
    let none = load(
        &edit(
            FIXTURE_COMBAT,
            "preparation_ms = 15_000",
            "preparation_ms = 0",
        ),
        FIXTURE_CLASSES,
    )
    .expect("no phase is valid");
    assert_eq!(none.rules().round.preparation_ticks(), 0);
    // Long buffs only carry into the round (the user's decision
    // 2026-12-13): a minute, in whole ticks, at most ten.
    assert_eq!(data.rules().round.preparation_carry_min_ms, 60_000);
    assert_eq!(
        data.rules().round.carry_min_ticks(),
        60 * crate::TICKS_PER_SECOND as u32
    );
    assert_error(
        &with_rules(
            "preparation_carry_min_ms = 60_000",
            "preparation_carry_min_ms = 600_100",
        ),
        &["round.preparation_carry_min_ms"],
    );
    assert_error(
        &with_rules(
            "preparation_carry_min_ms = 60_000",
            "preparation_carry_min_ms = 60_010",
        ),
        &["round.preparation_carry_min_ms", "whole number of ticks"],
    );
}

/// A healing dummy's wait at full (ADR 0075 amended 2026-12-15): read in
/// whole ticks, positive and at most a minute.
#[test]
fn the_healing_dummy_reset_is_read_and_checked() {
    let data = fixture();
    assert_eq!(data.rules().hub.healing_dummy_reset_ms, 1_000);
    assert_eq!(
        data.rules().hub.healing_dummy_reset_ticks(),
        crate::TICKS_PER_SECOND
    );
    for bad in ["0", "1_010", "60_100"] {
        assert_error(
            &with_rules(
                "healing_dummy_reset_ms = 1_000",
                &format!("healing_dummy_reset_ms = {bad}"),
            ),
            &["hub.healing_dummy_reset_ms"],
        );
    }
}

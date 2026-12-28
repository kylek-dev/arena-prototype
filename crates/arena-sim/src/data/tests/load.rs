//! Reading the files: the shipped data, ids, unknown and missing fields,
//! limits, includes, kits, costs and icons.

use super::*;

#[test]
fn shipped_files_load_and_validate() {
    let data = CombatData::from_sources(COMBAT, &CLASSES).unwrap();
    assert_eq!(&data, CombatData::embedded());
    // Every class of the rules has its file, in wire order.
    let ids: Vec<_> = data
        .classes()
        .iter()
        .map(|class| class.id.as_str())
        .collect();
    let all: Vec<_> = Class::ALL.iter().map(|class| class.id()).collect();
    assert_eq!(ids, all);
    for (source, class) in CLASSES.iter().zip(Class::ALL) {
        assert_eq!(
            source.path,
            format!("assets/data/classes/{}.toml", class.id())
        );
    }
    // Every ability is one spell, found by its id.
    for spell in data.spell_ids() {
        assert_eq!(data.spell_id(&data.ability(spell).id), Some(spell));
        assert_eq!(SpellId::from_key(spell.key()), Some(spell));
    }
    assert_eq!(SpellId::from_key("nope"), None);
    assert!(data.is_playable(Class::DEFAULT));
    assert_eq!(
        data.classes()
            .iter()
            .map(|class| class.abilities.len())
            .sum::<usize>()
            + data.rules().shared_abilities.len(),
        data.spell_count()
    );
    assert_eq!(data.spell_count(), SpellId::count());
}

/// Spell indices are the class files in order, then each file's abilities
/// in the order written (ADR 0093): the fixture's are the old enum's.
#[test]
fn spell_indices_follow_the_order_of_the_files() {
    let data = fixture();
    let keys: Vec<_> = data
        .spell_ids()
        .map(|id| data.ability(id).id.as_str())
        .collect();
    assert_eq!(
        keys,
        [
            "pulse",
            "rift_bolt",
            "quell",
            "mend",
            "haft_strike",
            "blight",
            "wellspring",
            "clout",
            "slumber",
            "dread",
            "hush",
            "thornbind",
            "wrench",
            "hobble",
            "quicken",
            "fervor",
            "mark_of_ruin",
            "bulwark",
        ]
    );
    for (index, id) in data.spell_ids().enumerate() {
        assert_eq!(id.index(), index);
        assert_eq!(data.spell_id(keys[index]), Some(id));
    }
    assert_eq!(data.spell_id("nope"), None);
}

/// No 32-spell limit (ADR 0093): 40 abilities load, each with its own
/// index, and a kit is built for every one.
#[test]
fn more_than_32_abilities_load() {
    let data = load_with_extra(&class_with_abilities(22)).expect("40 abilities are valid");
    assert_eq!(data.spell_count(), 40);
    let extra = data.spell_id("extra_21").unwrap();
    assert_eq!(extra.index(), 39);
    assert_eq!(data.owner(extra).unwrap().id, "riftcaller");
    assert_eq!(data.ability(extra).effects.len(), 1);
    let data: &'static CombatData = Box::leak(Box::new(data));
    let kit = ArenaKit::from_data(data);
    assert_eq!(kit.spells.len(), 40);
    assert_eq!(kit.ids.len(), 40);
    assert_eq!(kit.spells[39].id, extra);
    assert_eq!(kit.spells[39].damage(), 22);
}

#[test]
fn more_than_max_spells_abilities_are_rejected() {
    let errors =
        load_with_extra(&class_with_abilities(MAX_SPELLS)).expect_err("too many abilities");
    assert_error(
        &errors,
        &[
            "riftcaller.toml",
            &format!("more than {MAX_SPELLS} abilities"),
        ],
    );
}

#[test]
fn version_is_stable_and_follows_the_content() {
    // The shipped files: two loads agree with the embedded data.
    let shipped = || CombatData::from_sources(COMBAT, &CLASSES).unwrap();
    let first = shipped().version();
    assert_eq!(first, shipped().version());
    assert_eq!(first, CombatData::embedded().version());
    assert_eq!(
        CombatData::embedded().version_hex(),
        format!("{first:016x}")
    );

    // Any edit changes it, a comment included.
    let base = fixture().version();
    assert_eq!(base, fixture().version());
    let tuned = edit(FIXTURE_CLASSES[PD], "amount = 25", "amount = 26");
    let changed = load(FIXTURE_COMBAT, [&tuned, FIXTURE_CLASSES[TEST]]).unwrap();
    assert_ne!(changed.version(), base);
    let comment = format!("{FIXTURE_COMBAT}\n# a comment\n");
    assert_ne!(load(&comment, FIXTURE_CLASSES).unwrap().version(), base);
}

#[test]
fn malformed_toml_is_rejected() {
    let errors = with_rules("gcd_ms = 1_150", "gcd_ms = = 1_150");
    assert_error(&errors, &[COMBAT.path, "line"]);
    let errors = with_class(PD, "[auto_attack]", "[auto_attack");
    assert_error(&errors, &[FIXTURE_PATHS[PD]]);
}

#[test]
fn unknown_fields_are_rejected() {
    assert_error(
        &with_rules(
            "cast_buffer_ms = 400",
            "cast_buffer_ms = 400\nspell_queue = 1",
        ),
        &[COMBAT.path, "spell_queue"],
    );
    assert_error(
        &with_class(
            PD,
            "id = \"rift_bolt\"",
            "id = \"rift_bolt\"\nschool = \"Shadow\"",
        ),
        &[FIXTURE_PATHS[PD], "school"],
    );
    // In an effect too.
    assert_error(
        &with_class(
            PD,
            "{ type = \"Heal\", amount = 30 }",
            "{ type = \"Heal\", amount = 30, crit = true }",
        ),
        &[FIXTURE_PATHS[PD], "crit"],
    );
}

#[test]
fn unknown_kinds_are_rejected() {
    assert_error(
        &with_class(
            PD,
            "{ type = \"Heal\", amount = 30 }",
            "{ type = \"Absorb\", amount = 30 }",
        ),
        &[FIXTURE_PATHS[PD], "Absorb"],
    );
    assert_error(
        &with_class(
            TEST,
            "target_type = \"Self\"\nresource = \"Mana\"\nresource_cost = 10\ncast_time_ms = 0\ncooldown_ms = 12_000",
            "target_type = \"Ground\"\nresource = \"Mana\"\nresource_cost = 10\ncast_time_ms = 0\ncooldown_ms = 12_000",
        ),
        &[FIXTURE_PATHS[TEST], "Ground"],
    );
    assert_error(
        &with_class(TEST, "category = \"Stun\"", "category = \"Sleep\""),
        &[FIXTURE_PATHS[TEST], "Sleep"],
    );
    assert_error(
        &with_class(PD, "role = \"caster\"", "role = \"tank\""),
        &[FIXTURE_PATHS[PD], "tank"],
    );
}

#[test]
fn spell_ids_are_unique_and_include_the_attack() {
    // Any id is a spell now (ADR 0093); renaming one keeps its index.
    let renamed = edit(FIXTURE_CLASSES[PD], "\nid = \"quell\"", "\nid = \"quelll\"");
    let data = load(FIXTURE_COMBAT, [&renamed, FIXTURE_CLASSES[TEST]]).unwrap();
    assert_eq!(data.spell_id("quelll").map(SpellId::index), Some(2));
    assert_eq!(data.spell_id("quell"), None);
    // A class's basic spell must exist (ADR 0125).
    let errors = with_class(PD, "\nid = \"pulse\"", "\nid = \"pulsar\"");
    assert_error(
        &errors,
        &["`attack.spell` names `pulse`, which no class file defines"],
    );
    // An empty id.
    assert_error(
        &with_class(PD, "\nid = \"mend\"", "\nid = \" \""),
        &[FIXTURE_PATHS[PD], "`id` is empty"],
    );
    // A duplicate.
    let errors = with_class(TEST, "id = \"hush\"", "id = \"mend\"");
    assert_error(
        &errors,
        &[
            FIXTURE_PATHS[TEST],
            "`mend`",
            "defined twice",
            FIXTURE_PATHS[PD],
        ],
    );
}

#[test]
fn missing_fields_are_rejected() {
    assert_error(
        &with_class(
            PD,
            "cast_time_ms = 1_500\ncooldown_ms = 3_000",
            "cooldown_ms = 3_000",
        ),
        &[FIXTURE_PATHS[PD], "cast_time_ms"],
    );
    assert_error(
        &with_rules(
            "[area_caps]\n# Most enemies one area damage ability hits.\ndamage = 3\n",
            "[area_caps]\n",
        ),
        &[COMBAT.path, "damage"],
    );
}

#[test]
fn negative_and_zero_values_are_rejected_where_forbidden() {
    // Negative where only counts make sense: the parser refuses them.
    assert_error(
        &with_class(PD, "resource_cost = 35", "resource_cost = -35"),
        &[FIXTURE_PATHS[PD], "-35"],
    );
    assert_error(
        &with_class(PD, "health_pool = 100", "health_pool = 0"),
        &[FIXTURE_PATHS[PD], "class `plaguedoctor`", "`health_pool`"],
    );
    assert_error(
        &with_class(
            TEST,
            "category = \"Stun\", duration_ms = 2_000",
            "category = \"Stun\", duration_ms = 0",
        ),
        &[
            FIXTURE_PATHS[TEST],
            "ability `clout` effect 1",
            "`duration_ms` must be above 0",
        ],
    );
    assert_error(
        &with_class(
            TEST,
            "tick_interval_ms = 1_000, categories",
            "tick_interval_ms = 0, categories",
        ),
        &[
            FIXTURE_PATHS[TEST],
            "ability `blight`",
            "`tick_interval_ms`",
        ],
    );
    assert_error(
        &with_class(PD, "amount = 40", "amount = 0"),
        &[
            FIXTURE_PATHS[PD],
            "ability `rift_bolt` effect 1",
            "`amount`",
        ],
    );
    assert_error(
        &with_class(TEST, "percent = -50", "percent = 0"),
        &[FIXTURE_PATHS[TEST], "ability `hobble`", "`percent`"],
    );
    assert_error(
        &with_rules("gcd_ms = 1_150", "gcd_ms = 0"),
        &[COMBAT.path, "`gcd_ms` is 0"],
    );
}

#[test]
fn values_out_of_range_are_rejected() {
    assert_error(
        &with_class(
            PD,
            "cast_time_ms = 1_500\ncooldown_ms = 2_000",
            "cast_time_ms = 1_550\ncooldown_ms = 2_000",
        ),
        &[
            FIXTURE_PATHS[PD],
            "ability `rift_bolt`",
            "`cast_time_ms`",
            "whole number of ticks",
        ],
    );
    assert_error(
        &with_class(
            TEST,
            "duration_ms = 6_000, tick_interval_ms = 1_000, categories",
            "duration_ms = 6_500, tick_interval_ms = 1_000, categories",
        ),
        &[FIXTURE_PATHS[TEST], "ability `blight`", "`duration_ms`"],
    );
    assert_error(
        &with_class(
            TEST,
            "range_mm = 0\ncast_while_moving = true\nschool = \"Alchemy\"\ndispel = \"Magic\"\neffects = [{ type = \"DamageDone\"",
            "range_mm = 5_000\ncast_while_moving = true\nschool = \"Alchemy\"\ndispel = \"Magic\"\neffects = [{ type = \"DamageDone\"",
        ),
        &[
            FIXTURE_PATHS[TEST],
            "ability `fervor`",
            "`range_mm` must be 0",
        ],
    );
    assert_error(
        &with_class(PD, "range_mm = 8_000", "range_mm = 0"),
        &[FIXTURE_PATHS[PD], "ability `quell`", "`range_mm`"],
    );
    assert_error(
        &with_class(
            PD,
            "gcd = \"Off\"\nrange_mm = 8_000",
            "gcd = \"Off\"\ngcd_ms = 500\nrange_mm = 8_000",
        ),
        &[FIXTURE_PATHS[PD], "ability `quell`", "`gcd_ms` is only for"],
    );
    assert_error(
        &with_class(PD, "cooldown_ms = 6_000", "cooldown_ms = 0"),
        &[FIXTURE_PATHS[PD], "ability `quell`", "every tick"],
    );
    assert_error(
        &with_class(PD, "resource_cost = 40", "resource_cost = 101"),
        &[FIXTURE_PATHS[PD], "ability `mend`", "`resource_cost`"],
    );
    assert_error(
        &with_rules(
            "steps_percent = [100, 50, 0]",
            "steps_percent = [100, 50, 75, 0]",
        ),
        &[COMBAT.path, "steps_percent"],
    );
    assert_error(
        &with_class(
            PD,
            "{ type = \"Heal\", amount = 30 }",
            "{ type = \"Damage\", amount = 30, categories = [\"Shadow\"] }",
        ),
        &[
            FIXTURE_PATHS[PD],
            "ability `mend` effect 1",
            "needs `target_type = \"Enemy\"`",
        ],
    );
}

#[test]
fn class_ids_and_colours_are_checked() {
    assert_error(
        &with_class(PD, "colour = \"ochre-1\"", "colour = \"#c3af32\""),
        &[
            FIXTURE_PATHS[PD],
            "class `plaguedoctor`",
            "`colour`",
            "docs/palette.json",
        ],
    );
    assert_error(
        &with_class(TEST, "id = \"test\"", "id = \"plaguedoctor\""),
        &[FIXTURE_PATHS[TEST], "class `plaguedoctor`", "used twice"],
    );
    // The default class's kit includes the PlagueDoctor's.
    assert_error(
        &with_class(PD, "id = \"plaguedoctor\"", "id = \"necromancer\""),
        &["`includes` names `plaguedoctor`, which no class file defines"],
    );
    assert_error(
        &with_class(TEST, "id = \"test\"", "id = \"paladin\""),
        &[
            FIXTURE_PATHS[TEST],
            "class `paladin`",
            "not a class of the roster",
        ],
    );
}

/// One edit per validated rule that the tests above do not cover, each with
/// the words its error must contain.
#[test]
fn every_rule_rejects_its_bad_value() {
    let rules: &[(&str, &str, &[&str])] = &[
        (
            "cast_buffer_ms = 400",
            "cast_buffer_ms = 9_000",
            &["`cast_buffer_ms`", "255 ticks"],
        ),
        (
            "steps_percent = [100, 50, 0]",
            "steps_percent = []",
            &["`diminishing_returns.steps_percent`"],
        ),
        (
            "steps_percent = [100, 50, 0]",
            "steps_percent = [150, 50, 0]",
            &["`diminishing_returns.steps_percent`"],
        ),
        (
            "steps_percent = [100, 50, 0]",
            "steps_percent = [100, 50]",
            &["must end at 0"],
        ),
        (
            "reset_window_ms = 20_000",
            "reset_window_ms = 0",
            &["`diminishing_returns.reset_window_ms` must be above 0"],
        ),
        (
            "damage_percent = 150",
            "damage_percent = 90",
            &["`crit.damage_percent` is 90"],
        ),
        (
            "reduction_percent = 30",
            "reduction_percent = 101",
            &["`resilience.reduction_percent` is 101"],
        ),
        (
            "proc_chance_percent = 30",
            "proc_chance_percent = 101",
            &["`resilience.proc_chance_percent` is 101"],
        ),
        (
            "melee_reach_mm = 2_000",
            "melee_reach_mm = 0",
            &["`melee_reach_mm` is 0"],
        ),
        (
            "melee_reach_mm = 2_000",
            "melee_reach_mm = 2_000\nmelee_arc_degrees = 181",
            &["`melee_arc_degrees` is 181"],
        ),
        (
            "melee_reach_mm = 2_000",
            "melee_reach_mm = 2_000\nbackward_percent = 0",
            &["`backward_percent` is 0"],
        ),
        (
            "melee_reach_mm = 2_000",
            "melee_reach_mm = 2_000\nbackward_arc_degrees = 181",
            &["`backward_arc_degrees` is 181"],
        ),
        (
            "step_percent = 5",
            "step_percent = 0",
            &["`haste.step_percent` is 0"],
        ),
        (
            "step_ms = 50",
            "step_ms = 2_000",
            &["`haste.step_ms` is 2000"],
        ),
        (
            "min_speed_percent = 30",
            "min_speed_percent = 150",
            &["`modifier_limits.min_speed_percent`"],
        ),
        (
            "max_speed_percent = 200",
            "max_speed_percent = 50",
            &["`modifier_limits.max_speed_percent`"],
        ),
        (
            "min_damage_percent = -90",
            "min_damage_percent = 10",
            &["`modifier_limits.min_damage_percent`"],
        ),
        (
            "max_damage_percent = 200",
            "max_damage_percent = -5",
            &["`modifier_limits.max_damage_percent`"],
        ),
    ];
    for &(from, to, parts) in rules {
        let mut expected = vec![COMBAT.path];
        expected.extend_from_slice(parts);
        assert_error(&with_rules(from, to), &expected);
    }

    let pulse = "effects = [{ type = \"Damage\", amount = 25, categories = [\"Shadow\"] }]";
    let nine_effects = format!(
        "effects = [{}]",
        ["{ type = \"Damage\", amount = 25, categories = [\"Shadow\"] }"; 9].join(", ")
    );
    let classes: &[(usize, &str, &str, &[&str])] = &[
        (
            PD,
            "regen = { amount = 1, every_ms = 100 }",
            "regen = { amount = 1, every_ms = 100 }\ndecay = { amount = 0, every_ms = 100 }",
            &["resource `Mana`", "`decay.amount`"],
        ),
        (
            PD,
            "regen = { amount = 1, every_ms = 100 }",
            "regen = { amount = 1, every_ms = 100 }\ndecay = { amount = 1, every_ms = 50 }",
            &["resource `Mana`", "`decay.every_ms`"],
        ),
        (
            PD,
            "gains = []",
            "gains = [{ trigger = \"OnHit\", amount = 0 }]",
            &["resource `Mana`", "gain `OnHit`", "`amount` is 0"],
        ),
        (
            PD,
            "[auto_attack]",
            "[[resources]]\nid = \"Mana\"\nmax = 50\nstart = 50\ngains = []\n\n[auto_attack]",
            &["resource `Mana`", "listed twice"],
        ),
        (
            PD,
            "gcd = \"Off\"",
            "gcd = \"Custom\"",
            &["ability `quell`", "needs `gcd_ms`"],
        ),
        (
            PD,
            "gcd = \"Off\"",
            "gcd = \"Custom\"\ngcd_ms = 3_000",
            &["ability `quell`", "more than twice"],
        ),
        (
            PD,
            "cooldown_ms = 6_000",
            "cooldown_ms = 600_100",
            &["ability `quell`", "`cooldown_ms`", "longer than"],
        ),
        (
            PD,
            "weapon = \"none\"",
            "weapon = \"one_handed\"\ndamage = 300",
            &["`auto_attack.swing_ms` is missing"],
        ),
        (
            PD,
            "weapon = \"none\"",
            "weapon = \"one_handed\"\nswing_ms = 1_000",
            &["`auto_attack.damage` is missing"],
        ),
        (
            PD,
            "weapon = \"none\"",
            "weapon = \"none\"\nswing_ms = 1_000",
            &["no weapon"],
        ),
        // Swings grant resources only to a class that swings (ADR 0099).
        (
            PD,
            "gains = []",
            "gains = [{ trigger = \"OnSwing\", amount = 4 }]",
            &["resource `Mana`", "`OnSwing` needs a weapon"],
        ),
        // A test fixture is a class a seat may play, and not the default.
        (
            PD,
            "role = \"caster\"",
            "role = \"caster\"\nplayable = false\nfixture = true",
            &["class `plaguedoctor`", "`fixture`", "`playable = false`"],
        ),
        (
            TEST,
            "role = \"caster\"",
            "role = \"caster\"\nfixture = true",
            &["class `test`", "cannot be a test fixture"],
        ),
        // A custom-only class is one a seat may play, and no fixture
        // (slice 4.1).
        (
            PD,
            "role = \"caster\"",
            "role = \"caster\"\nplayable = false\ncustom_only = true",
            &[
                "class `plaguedoctor`",
                "`custom_only`",
                "`playable = false`",
            ],
        ),
        (
            TEST,
            "role = \"caster\"",
            "role = \"caster\"\ncustom_only = true\nfixture = true",
            &["class `test`", "`custom_only`", "needs no `custom_only`"],
        ),
        // The weapon tag is a boolean.
        (
            PD,
            "\nid = \"quell\"",
            "\nid = \"quell\"\nweapon = \"yes\"",
            &["weapon", "boolean"],
        ),
        (
            PD,
            "amount = 25, categories = [\"Shadow\"]",
            "amount = 25, categories = [\"Shadow\", \"Shadow\"]",
            &["one or two different"],
        ),
        (
            PD,
            "amount = 25, categories = [\"Shadow\"]",
            "amount = 25, categories = [\"Shadow\", \"Poison\", \"Blood\"]",
            &["one or two different"],
        ),
        (
            PD,
            "amount = 25, categories = [\"Shadow\"]",
            "amount = 25, categories = []",
            &["one or two different"],
        ),
        (
            PD,
            "name = \"PlagueDoctor\"",
            "name = \" \"",
            &["class `plaguedoctor`", "`name` is empty"],
        ),
        (
            PD,
            "opener = \"A synthetic opener.\"",
            "opener = \" \"",
            &["class `plaguedoctor`", "`guide.opener` is empty"],
        ),
        (
            PD,
            "summary = \"A synthetic class summary.\"",
            "summary = \" \"",
            &["class `plaguedoctor`", "`summary` is empty"],
        ),
        (
            PD,
            "name = \"Rift Bolt\"",
            "name = \"\"",
            &["ability `rift_bolt`", "`name` is empty"],
        ),
        (
            PD,
            "target_type = \"Friendly\"",
            "target_type = \"Enemy\"",
            &["ability `mend` effect 1", "Heal cannot target an `Enemy`"],
        ),
        (
            PD,
            pulse,
            &nine_effects,
            &["ability `pulse`", "`effects` lists 9, at most 8"],
        ),
        (
            TEST,
            "amount = 5, duration_ms = 6_000, tick_interval_ms = 1_000 }",
            // 700,000 × 6 pulses is past `MAX_AMOUNT` (4,000,000).
            "amount = 700_000, duration_ms = 6_000, tick_interval_ms = 1_000 }",
            &["ability `wellspring` effect 1", "in all"],
        ),
        (
            PD,
            "health_pool = 100",
            "health_pool = 4_000_001",
            &["class `plaguedoctor`", "`health_pool` is 4000001"],
        ),
        (
            PD,
            "max = 100",
            "max = 4_000_001",
            &["resource `Mana`", "`max` is 4000001"],
        ),
        (
            PD,
            pulse,
            "effects = [{ type = \"Damage\", amount = 4_000_001, categories = [\"Shadow\"] }]",
            &["ability `pulse` effect 1", "`amount` is 4000001"],
        ),
        (
            PD,
            "[auto_attack]",
            "[[resources]]\nid = \"Toxicity\"\nmax = 100\nstart = 0\ngains = []\n\n\
             [[resources]]\nid = \"Energy\"\nmax = 100\nstart = 0\ngains = []\n\n\
             [[resources]]\nid = \"Dread\"\nmax = 100\nstart = 0\ngains = []\n\n\
             [[resources]]\nid = \"Rage\"\nmax = 100\nstart = 0\ngains = []\n\n[auto_attack]",
            &["class `plaguedoctor`", "`resources` lists 5, at most 4"],
        ),
        (
            TEST,
            "percent = -50",
            "percent = -80",
            &["ability `hobble` effect 1", "must be -70 to 100"],
        ),
        (
            TEST,
            "percent = 25",
            "percent = 250",
            &["ability `fervor` effect 1", "must be -90 to 200"],
        ),
    ];
    for &(class, from, to, parts) in classes {
        let mut expected = vec![FIXTURE_PATHS[class]];
        expected.extend_from_slice(parts);
        assert_error(&with_class(class, from, to), &expected);
    }
}

/// A class with no resources or no abilities.
#[test]
fn empty_lists_are_rejected() {
    let pd = FIXTURE_CLASSES[PD];
    // The first table: the guide (ADR 0124), then the resources.
    let first_table = pd.find("[guide]").unwrap();
    let (top, tables) = pd.split_at(first_table);
    // No abilities: keep the resources and auto attack, drop every ability.
    let no_abilities = format!(
        "{top}abilities = []\n\n{}",
        &tables[..tables.find("[[abilities]]").unwrap()]
    );
    let errors = load(FIXTURE_COMBAT, [&no_abilities, FIXTURE_CLASSES[TEST]]).unwrap_err();
    assert_error(
        &errors,
        &[
            FIXTURE_PATHS[PD],
            "class `plaguedoctor`",
            "`abilities` is empty",
        ],
    );
    // No resources.
    let no_resources = format!(
        "{top}resources = []\n\n{}{}",
        &tables[..tables.find("[[resources]]").unwrap()],
        &tables[tables.find("[auto_attack]").unwrap()..]
    );
    let errors = load(FIXTURE_COMBAT, [&no_resources, FIXTURE_CLASSES[TEST]]).unwrap_err();
    assert_error(
        &errors,
        &[
            FIXTURE_PATHS[PD],
            "class `plaguedoctor`",
            "`resources` is empty",
        ],
    );
}

const TEST_INCLUDES: &str = "includes = [\"plaguedoctor\"]";

/// Every shipped class loads (ADR 0095): the roster's classes without a kit
/// yet are not playable and know nothing; the PlagueDoctor knows the shared
/// four-spell kit; the default test class knows every spell, the shared
/// kit first, so a default fighter knows what every fighter knew before.
#[test]
fn shipped_classes_have_their_kits() {
    let data = CombatData::embedded();
    for class in Class::ALL {
        let file = data.class_of(class).expect("every class has a file");
        // Pools differ by class, a balance lever (decided 2026-12-12):
        // each is its file's own.
        assert!(file.health_pool > 0, "{class:?}");
        assert!(!file.resources.is_empty(), "{class:?}");
        // The Gladiator, the Nightblade, the Sunwarden, the Necromancer,
        // the PlagueDoctor, the Riftcaller, the Wildkeeper, the Bloodbinder and
        // the Tidesinger since their
        // bots play their kits (Phase 3c, ADR 0126).
        let playable = matches!(
            class,
            Class::Gladiator
                | Class::Nightblade
                | Class::Sunwarden
                | Class::Necromancer
                | Class::Riftcaller
                | Class::Bloodbinder
                | Class::Tidesinger
                | Class::PlagueDoctor
                | Class::Wildkeeper
                | Class::Test
                | Class::TestMelee
        );
        assert_eq!(data.is_playable(class), playable, "{class:?}");
        assert_eq!(file.playable, playable, "{class:?}");
        // The test fixture is kept from players and bots (ADR 0099), and
        // the test class from everything but custom matches (slice 4.1).
        assert_eq!(file.fixture, class == Class::TestMelee, "{class:?}");
        assert_eq!(file.custom_only, class == Class::Test, "{class:?}");
        assert_eq!(
            data.is_custom_only(class),
            class == Class::Test,
            "{class:?}"
        );
        assert_eq!(
            data.is_offered(class),
            playable && class.on_roster(),
            "{class:?}"
        );
        assert_eq!(
            data.is_offered_in_custom(class),
            playable && class != Class::TestMelee,
            "{class:?}"
        );
        // Players and bots who choose nothing play an offered class.
        assert!(data.is_offered(Class::PLAYER_DEFAULT));
        if !playable {
            // A kit built ahead of play (Phase 3a) is its own abilities,
            // without the shared ones; the others' are empty.
            assert_eq!(data.kit_of(class).len(), file.abilities.len(), "{class:?}");
        }
    }
    // Every playable kit closes with the shared Break Free (ADR 0104), the
    // last spell of all.
    let break_free = SpellId::named("break_free");
    assert_eq!(break_free.index(), data.spell_count() - 1);
    assert_eq!(data.owner(break_free), None);
    assert_eq!(data.shared().collect::<Vec<_>>(), [break_free]);
    for class in Class::ALL {
        assert_eq!(
            data.kit_of(class).last() == Some(&break_free),
            data.is_playable(class),
            "{class:?}"
        );
    }
    // The shared 4-spell kit is the test class's since the PlagueDoctor's
    // own kit replaced it (its Phase 3 slice 1): the PlagueDoctor's kit is
    // its own abilities, then Break Free.
    let shared = ["pulse", "rift_bolt", "quell", "mend", "break_free"].map(SpellId::named);
    let plaguedoctor = data
        .class_of(Class::PlagueDoctor)
        .unwrap()
        .abilities
        .iter()
        .map(|ability| SpellId::named(&ability.id))
        .chain([break_free])
        .collect::<Vec<_>>();
    assert_eq!(data.kit_of(Class::PlagueDoctor), plaguedoctor);
    assert_eq!(data.kit_of(Class::Test)[..4], shared[..4]);
    // The test class knows every spell but the melee fixture's own (its sap
    // and the area fixtures, ADR 0099 and ADR 0100), which come last before
    // the shared Break Free.
    let sap = SpellId::named("test_melee_sap");
    let own = data
        .class_of(Class::TestMelee)
        .unwrap()
        .abilities
        .iter()
        .map(|ability| SpellId::named(&ability.id))
        .collect::<Vec<_>>();
    assert_eq!(own[0], sap);
    assert_eq!(
        own.last().map(|spell| spell.index()),
        Some(data.spell_count() - 2)
    );
    // Every spell but the melee fixture's own and the roster kits built
    // in Phase 3 (their own classes' alone).
    let every: Vec<_> = data
        .spell_ids()
        .filter(|spell| !own.contains(spell))
        .filter(|&spell| data.owner(spell).is_none_or(|class| class.id == "test"))
        .collect();
    assert_eq!(data.kit_of(Class::Test), every);
    // No area ability reaches the default test class (ADR 0100): the
    // area fixtures are the melee fixture's, the rest a roster kit's.
    for spell in data.spell_ids() {
        let ability = data.ability(spell);
        if ability.area.is_some() {
            let class = data.owner(spell).expect("an area ability has a class");
            assert!(!every.contains(&spell), "{}", ability.id);
            if class.id == "test_melee" {
                assert!(ability.id.starts_with("test_"), "{}", ability.id);
            }
        }
    }
    assert_eq!(data.kit("test"), Some(every.as_slice()));
    assert_eq!(data.kit("paladin"), None);
    // Melee classes carry their weapons (ADR 0099), the test fixture too.
    for class in [
        Class::Gladiator,
        Class::Nightblade,
        Class::Sunwarden,
        Class::TestMelee,
    ] {
        let file = data.class_of(class).unwrap();
        assert_eq!(file.role, Role::Melee);
        assert_ne!(file.auto_attack.weapon, Weapon::None, "{class:?}");
    }
    let resources = |class: Class| -> Vec<&str> {
        data.class_of(class)
            .unwrap()
            .resources
            .iter()
            .map(|r| r.id.as_str())
            .collect()
    };
    assert_eq!(resources(Class::Nightblade), ["Energy", "Dread"]);
    assert_eq!(resources(Class::Necromancer), ["Suffering", "Souls"]);
    assert_eq!(resources(Class::Sunwarden), ["Zeal"]);
    assert_eq!(resources(Class::Riftcaller), ["Flux"]);
    assert_eq!(resources(Class::Tidesinger), ["Cadence"]);
    assert_eq!(resources(Class::Test), resources(Class::PlagueDoctor));
    // The melee fixture's kit is the shared kit alone of the test class
    // (`include_tags`, not its test spells), then its sap and the area
    // fixtures, then Break Free; it pays in Mana.
    let melee = data.kit_of(Class::TestMelee);
    assert_eq!(melee[..4], shared[..4]);
    assert_eq!(melee[4..melee.len() - 1], own);
    assert_eq!(melee.last(), Some(&break_free));
    assert_eq!(resources(Class::TestMelee)[0], "Mana");
}

/// A kit opens with the abilities of the classes it includes, defined once
/// in their own files (ADR 0095).
#[test]
fn includes_share_abilities_by_reference() {
    let data = fixture();
    let shared: Vec<_> = (0..4).map(SpellId::new).collect();
    assert_eq!(data.kit_of(Class::PlagueDoctor), shared);
    let test = data.kit_of(Class::Test);
    assert_eq!(test.len(), data.spell_count());
    assert_eq!(&test[..4], shared.as_slice());
    // Each included ability is still defined once, by its own class.
    assert_eq!(data.owner(test[0]).unwrap().id, "plaguedoctor");
    // Without the include the test class lacks its basic spell, so its
    // attack input has nothing to cast (ADR 0125).
    let errors = load_edited(None, Some((TEST_INCLUDES, ""))).unwrap_err();
    assert_error(
        &errors,
        &[
            FIXTURE_PATHS[TEST],
            "class `test`",
            "`attack.spell` names `pulse`, which is not in the class's kit",
        ],
    );
}

#[test]
fn bad_includes_are_rejected() {
    for (to, message) in [
        (
            "includes = [\"paladin\"]",
            "names `paladin`, which no class file defines",
        ),
        ("includes = [\"test\"]", "names the class itself"),
        (
            "includes = [\"plaguedoctor\", \"plaguedoctor\"]",
            "names `plaguedoctor` twice",
        ),
        (
            "includes = [\"plaguedoctor\"]\ninclude_tags = [\"nobody_has_it\"]",
            "`include_tags` names `nobody_has_it`, which no included ability carries",
        ),
        (
            "include_tags = [\"shared_kit\"]",
            "`include_tags` without `includes`",
        ),
    ] {
        let errors = load_edited(None, Some((TEST_INCLUDES, to))).unwrap_err();
        assert_error(&errors, &[FIXTURE_PATHS[TEST], "class `test`", message]);
    }
    // One level only: an included class includes nobody.
    let errors = load_edited(
        Some((
            "role = \"caster\"",
            "role = \"caster\"\nincludes = [\"test\"]",
        )),
        None,
    )
    .unwrap_err();
    assert_error(
        &errors,
        &["class `test`", "which includes other classes itself"],
    );
}

/// The default class must exist and be playable; a playable class needs
/// abilities and the attack; only `playable = false` may have no kit, and
/// such a class may still define abilities.
#[test]
fn playable_rules_are_checked() {
    let errors = load_edited(
        None,
        Some(("role = \"caster\"", "role = \"caster\"\nplayable = false")),
    )
    .unwrap_err();
    assert_error(
        &errors,
        &[FIXTURE_PATHS[TEST], "the default class must be playable"],
    );
    let errors = load_edited(None, Some(("id = \"test\"", "id = \"gladiator\""))).unwrap_err();
    assert_error(&errors, &["no class file defines class `test`"]);
    // A non-playable class may have no abilities.
    let pd = FIXTURE_CLASSES[PD];
    // The first table: the guide (ADR 0124), then the resources.
    let first_table = pd.find("[guide]").unwrap();
    let (top, tables) = pd.split_at(first_table);
    let tables = &tables[..tables.find("[[abilities]]").unwrap()];
    let bare = format!("{top}playable = false\nabilities = []\n\n{tables}")
        .replace("id = \"plaguedoctor\"", "id = \"riftcaller\"")
        .replace("attack = { spell = \"pulse\" }\n", "");
    let data = CombatData::from_sources(
        Source {
            path: COMBAT.path,
            text: FIXTURE_COMBAT,
        },
        &[
            Source {
                path: FIXTURE_PATHS[PD],
                text: FIXTURE_CLASSES[PD],
            },
            Source {
                path: FIXTURE_PATHS[TEST],
                text: FIXTURE_CLASSES[TEST],
            },
            Source {
                path: "assets/data/classes/riftcaller.toml",
                text: &bare,
            },
        ],
    )
    .expect("a class without a kit loads when it is not playable");
    assert!(!data.is_playable(Class::Riftcaller));
    assert!(data.kit_of(Class::Riftcaller).is_empty());
    assert!(data.is_playable(Class::PlagueDoctor));
    assert!(
        !data.is_playable(Class::Gladiator),
        "absent classes are not playable"
    );
    let kit = ArenaKit::from_data(Box::leak(Box::new(data)));
    assert!(!kit.class(Class::Riftcaller).playable);
    assert!(!kit.class(Class::Gladiator).playable);
    assert_eq!(kit.class(Class::Gladiator).max_health, 0);
    // A playable class with an empty kit is refused.
    let playable_bare = bare.replace("playable = false\n", "");
    let errors = CombatData::from_sources(
        Source {
            path: COMBAT.path,
            text: FIXTURE_COMBAT,
        },
        &[
            Source {
                path: FIXTURE_PATHS[PD],
                text: FIXTURE_CLASSES[PD],
            },
            Source {
                path: FIXTURE_PATHS[TEST],
                text: FIXTURE_CLASSES[TEST],
            },
            Source {
                path: "assets/data/classes/riftcaller.toml",
                text: &playable_bare,
            },
        ],
    )
    .unwrap_err();
    assert_error(
        &errors,
        &[
            "riftcaller.toml",
            "`abilities` is empty",
            "playable = false",
        ],
    );
}

/// A cost names a resource of the class that defines the ability, and of
/// every class that includes it (slice 0.5 lifts 0.2's Mana-only rule).
#[test]
fn costs_name_a_resource_of_their_class() {
    let toxic =
        "[[resources]]\nid = \"Toxicity\"\nmax = 100\nstart = 0\ngains = []\n\n[auto_attack]";
    let mend_in_toxicity = (
        "resource = \"Mana\"\nresource_cost = 40",
        "resource = \"Toxicity\"\nresource_cost = 40",
    );
    // A resource the class lacks.
    let errors = load_edited(Some(mend_in_toxicity), None).unwrap_err();
    assert_error(
        &errors,
        &[
            FIXTURE_PATHS[PD],
            "ability `mend`",
            "`Toxicity` is not a resource of class `plaguedoctor`",
        ],
    );
    // Its own second resource is fine for the class, but the test class
    // that includes it cannot pay.
    let pd = edit(
        &edit(FIXTURE_CLASSES[PD], mend_in_toxicity.0, mend_in_toxicity.1),
        "[auto_attack]",
        toxic,
    );
    let errors = load(FIXTURE_COMBAT, [&pd, FIXTURE_CLASSES[TEST]]).unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:#?}");
    assert_error(
        &errors,
        &[
            FIXTURE_PATHS[TEST],
            "included ability `mend`",
            "not a resource of class `test`",
        ],
    );
    // Once the includer has it too, it loads and the spell costs Toxicity.
    let test = edit(FIXTURE_CLASSES[TEST], "[auto_attack]", toxic);
    let data: &'static CombatData = Box::leak(Box::new(
        load(FIXTURE_COMBAT, [&pd, &test]).expect("both can pay"),
    ));
    let kit = ArenaKit::from_data(data);
    let mend = &kit.spells[data.spell_id("mend").unwrap().index()];
    assert_eq!(mend.cost(Resource::Toxicity), 40);
    assert_eq!(mend.cost(Resource::Mana), 0);
    assert_eq!(mend.class, Some(Class::PlagueDoctor));
}

#[test]
fn a_spell_visual_id_is_a_short_slug_any_ability_may_share() {
    let mut texts = FIXTURE_CLASSES.map(str::to_owned);
    texts[PD] = edit(
        &texts[PD],
        "id = \"rift_bolt\"\nname = \"Rift Bolt\"\n",
        "id = \"rift_bolt\"\nname = \"Rift Bolt\"\nvfx_id = \"rift-bolt\"\n",
    );
    texts[PD] = edit(
        &texts[PD],
        "id = \"quell\"\nname = \"Quell\"\n",
        "id = \"quell\"\nname = \"Quell\"\nvfx_id = \"rift-bolt\"\n",
    );
    let data = load(FIXTURE_COMBAT, [&texts[PD], &texts[TEST]]).expect("shared visual ids load");
    let rift_bolt = data.spell_id("rift_bolt").unwrap();
    assert_eq!(data.ability(rift_bolt).vfx_id.as_deref(), Some("rift-bolt"));
    let mend = data.spell_id("mend").unwrap();
    assert_eq!(
        data.ability(mend).vfx_id,
        None,
        "no key: the school's default"
    );
    for bad in [
        "Fireworks",
        "rift_bolt",
        "-bolt",
        "bolt-",
        "two--hyphens",
        "9lives",
    ] {
        assert_error(
            &with_class(
                PD,
                "id = \"rift_bolt\"\nname = \"Rift Bolt\"\n",
                &format!("id = \"rift_bolt\"\nname = \"Rift Bolt\"\nvfx_id = \"{bad}\"\n"),
            ),
            &[FIXTURE_PATHS[PD], "vfx_id", bad],
        );
    }
    let long = "a".repeat(MAX_VFX_ID_CHARS + 1);
    assert_error(
        &with_class(
            PD,
            "id = \"rift_bolt\"\nname = \"Rift Bolt\"\n",
            &format!("id = \"rift_bolt\"\nname = \"Rift Bolt\"\nvfx_id = \"{long}\"\n"),
        ),
        &[FIXTURE_PATHS[PD], "vfx_id"],
    );
    // The old single key is gone (slice 2.3 replaced it).
    assert_error(
        &with_class(
            PD,
            "id = \"rift_bolt\"\nname = \"Rift Bolt\"\n",
            "id = \"rift_bolt\"\nname = \"Rift Bolt\"\nvfx = \"lightning\"\n",
        ),
        &[FIXTURE_PATHS[PD], "vfx"],
    );
}

/// A kit holds at most `MAX_KIT_ABILITIES`, included classes' abilities
/// counted (ADR 0100): one more is refused.
#[test]
fn kits_hold_at_most_the_template_maximum() {
    let filler = |count: usize| -> String {
        (0..count)
            .map(|index| {
                format!(
                    "\n[[abilities]]\nid = \"filler_{index}\"\nname = \"Filler {index}\"\ntarget_type = \"Enemy\"\nresource = \"None\"\nresource_cost = 0\ncast_time_ms = 0\ncooldown_ms = 0\ngcd = \"Normal\"\nrange_mm = 20_000\ncast_while_moving = true\nschool = \"Alchemy\"\neffects = {AREA_DAMAGE}\n"
                )
            })
            .collect()
    };
    let room = MAX_KIT_ABILITIES - fixture().kit("test").unwrap().len();
    let full = with_ability(&filler(room)).unwrap();
    assert_eq!(full.kit("test").unwrap().len(), MAX_KIT_ABILITIES);
    let errors = with_ability(&filler(room + 1)).expect_err("one too many");
    assert_error(
        &errors,
        &[
            "class `test`",
            &format!(
                "the kit has {} abilities counting `includes` and shared abilities, more than {MAX_KIT_ABILITIES}",
                MAX_KIT_ABILITIES + 1
            ),
        ],
    );
}

/// Shared abilities (ADR 0104) take the next spell ids after every class's,
/// close every playable kit (none other), have no class, and cost nothing.
#[test]
fn shared_abilities_close_every_playable_kit() {
    let shared = "\n[[shared_abilities]]\nid = \"unbind\"\nname = \"Unbind\"\nicon_id = \"unbind\"\ntarget_type = \"Self\"\nresource = \"None\"\nresource_cost = 0\ncast_time_ms = 0\ncooldown_ms = 120_000\ngcd = \"Off\"\nrange_mm = 0\ncast_while_moving = true\nschool = \"Alchemy\"\nusable_while = [\"Stun\", \"Incapacitate\", \"Fear\"]\neffects = [{ type = \"RemoveControls\", controls = [\"Stun\", \"Incapacitate\", \"Fear\"] }]\n";
    let combat = format!("{FIXTURE_COMBAT}{shared}");
    let data = load(&combat, FIXTURE_CLASSES).unwrap();
    let before = fixture();
    let unbind = data.spell_id("unbind").unwrap();
    assert_eq!(unbind.index(), before.spell_count());
    assert_eq!(data.owner(unbind), None);
    assert_eq!(data.ability(unbind).name, "Unbind");
    assert_eq!(data.shared().collect::<Vec<_>>(), [unbind]);
    for class in [Class::PlagueDoctor, Class::Test] {
        let mut expected = before.kit_of(class).to_vec();
        expected.push(unbind);
        assert_eq!(data.kit_of(class), expected, "{class:?}");
    }
    // Paying a class resource is refused: a shared ability has none.
    let paid = combat.replacen(
        "resource = \"None\"\nresource_cost = 0\ncast_time_ms = 0\ncooldown_ms = 120_000",
        "resource = \"Mana\"\nresource_cost = 10\ncast_time_ms = 0\ncooldown_ms = 120_000",
        1,
    );
    assert_error(
        &load(&paid, FIXTURE_CLASSES).expect_err("a shared cost"),
        &["shared ability `unbind`", "a shared ability costs nothing"],
    );
    // Its id is unique among every class's.
    let twice = combat.replacen("id = \"unbind\"", "id = \"pulse\"", 1);
    assert_error(
        &load(&twice, FIXTURE_CLASSES).expect_err("a duplicate id"),
        &["shared ability `pulse`", "defined twice"],
    );
}

/// Icon ids (ADR 0120): read as written, required on a playable roster
/// class's abilities and on shared ones, optional on the test classes',
/// well formed and one ability's alone.
#[test]
fn icon_ids_are_checked() {
    let data = fixture();
    let pulse = data.ability(data.spell_id("pulse").unwrap());
    assert_eq!(pulse.icon_id.as_deref(), Some("pulse"));
    // The test class's own abilities need none.
    let blight = data.ability(data.spell_id("blight").unwrap());
    assert_eq!(blight.icon_id, None);
    // A playable roster class's ability must name one.
    assert_error(
        &with_class(PD, "icon_id = \"quell\"\n", ""),
        &["ability `quell`", "`icon_id` is missing"],
    );
    // A test class may give one; then it is checked like any.
    let named = edit(
        FIXTURE_CLASSES[TEST],
        "id = \"blight\"\nname = \"Blight\"\n",
        "id = \"blight\"\nname = \"Blight\"\nicon_id = \"blight\"\n",
    );
    let data = load(FIXTURE_COMBAT, [FIXTURE_CLASSES[PD], &named]).unwrap();
    let blight = data.ability(data.spell_id("blight").unwrap());
    assert_eq!(blight.icon_id.as_deref(), Some("blight"));
    let taken = named.replacen("icon_id = \"blight\"", "icon_id = \"mend\"", 1);
    assert_error(
        &load(FIXTURE_COMBAT, [FIXTURE_CLASSES[PD], &taken]).expect_err("a shared icon"),
        &[
            "ability `blight`",
            "`icon_id` `mend` is already the icon of",
            "ability `mend`",
        ],
    );
    for bad in [
        "Pulse",
        "rift_bolt",
        "-pulse",
        "pulse-",
        "rift--bolt",
        "9lives",
        "",
    ] {
        assert!(!is_icon_id(bad), "{bad:?}");
        assert_error(
            &with_class(PD, "icon_id = \"pulse\"", &format!("icon_id = \"{bad}\"")),
            &["ability `pulse`", "lowercase letters and digits"],
        );
    }
    assert!(!is_icon_id(&"a".repeat(MAX_ICON_ID_CHARS + 1)));
    for good in [
        "pulse",
        "rift-bolt",
        "a1-b2",
        &"a".repeat(MAX_ICON_ID_CHARS),
    ] {
        assert!(is_icon_id(good), "{good:?}");
    }
}

/// Passive and emblem icons (ADR 0120, amended in Phase 3 step d): a
/// passive of a playable roster class names its icon, a test class's may;
/// a class's emblem is optional; both are well formed, and every icon of
/// the data (abilities', passives', weapon attacks' and emblems') is one
/// thing's alone.
#[test]
fn passive_and_emblem_icons_are_checked() {
    let at = "[auto_attack]";
    let passive = |icon: &str| {
        edit(
            FIXTURE_CLASSES[PD],
            at,
            &format!(
                "[[passives]]\nid = \"steady_hands\"\nname = \"Steady Hands\"\n{icon}effects = [{{ type = \"CategoryDamage\", category = \"Arcane\", percent = 5 }}]\n\n{at}"
            ),
        )
    };
    let named = passive("icon_id = \"steady-hands\"\n");
    let data = load(FIXTURE_COMBAT, [&named, FIXTURE_CLASSES[TEST]]).unwrap();
    let file = data.class_of(Class::PlagueDoctor).unwrap();
    assert_eq!(file.passives[0].icon_id.as_deref(), Some("steady-hands"));
    assert_eq!(file.emblem, None, "an emblem is optional");
    // A playable roster class's passive must name one.
    let errors = load(FIXTURE_COMBAT, [&passive(""), FIXTURE_CLASSES[TEST]]).unwrap_err();
    assert_error(&errors, &["passive `steady_hands`", "`icon_id` is missing"]);
    // Well formed, and not another thing's icon.
    let errors = load(
        FIXTURE_COMBAT,
        [
            &passive("icon_id = \"Steady_Hands\"\n"),
            FIXTURE_CLASSES[TEST],
        ],
    )
    .unwrap_err();
    assert_error(
        &errors,
        &["passive `steady_hands`", "lowercase letters and digits"],
    );
    let errors = load(
        FIXTURE_COMBAT,
        [&passive("icon_id = \"mend\"\n"), FIXTURE_CLASSES[TEST]],
    )
    .unwrap_err();
    assert_error(
        &errors,
        &[
            "passive `steady_hands`",
            "`icon_id` `mend` is already the icon of",
            "ability `mend`",
        ],
    );
    // An emblem: read as written, checked like any icon.
    let colour = "colour = \"ochre-1\"\n";
    let emblem = |id: &str| edit(&named, colour, &format!("{colour}emblem = \"{id}\"\n"));
    let data = load(
        FIXTURE_COMBAT,
        [&emblem("plague-mask"), FIXTURE_CLASSES[TEST]],
    )
    .unwrap();
    assert_eq!(
        data.class_of(Class::PlagueDoctor)
            .unwrap()
            .emblem
            .as_deref(),
        Some("plague-mask")
    );
    let errors = load(
        FIXTURE_COMBAT,
        [&emblem("Plague Mask"), FIXTURE_CLASSES[TEST]],
    )
    .unwrap_err();
    assert_error(
        &errors,
        &[
            "class `plaguedoctor` emblem",
            "`emblem` `Plague Mask` must be",
        ],
    );
    let errors = load(
        FIXTURE_COMBAT,
        [&emblem("steady-hands"), FIXTURE_CLASSES[TEST]],
    )
    .unwrap_err();
    assert_error(
        &errors,
        &[
            "class `plaguedoctor` emblem",
            "`emblem` `steady-hands` is already the icon of",
            "passive `steady_hands`",
        ],
    );
}

/// The attack input of a class (ADR 0125, the user's decision 2026-12-13):
/// a playable class says what it does, a class with a weapon attacks with
/// it, a class without one names a spell of its kit cast at an enemy, and
/// the default class attacks with a spell.
#[test]
fn attack_input_rules_are_checked() {
    let attack = "attack = { spell = \"pulse\" }";
    // Required on a playable class.
    assert_error(
        &with_class(PD, &format!("{attack}\n"), ""),
        &[FIXTURE_PATHS[PD], "a playable class needs `attack`"],
    );
    // Exactly one of the two.
    for both in [
        "attack = { weapon = true, spell = \"pulse\" }",
        "attack = {}",
    ] {
        assert_error(
            &with_class(PD, attack, both),
            &[
                FIXTURE_PATHS[PD],
                "exactly one of `weapon = true` and `spell`",
            ],
        );
    }
    // A weapon attack needs a weapon.
    assert_error(
        &with_class(PD, attack, "attack = { weapon = true }"),
        &[
            FIXTURE_PATHS[PD],
            "`attack.weapon`: the class has no weapon",
        ],
    );
    // A spell that is not cast at an enemy.
    assert_error(
        &with_class(PD, attack, "attack = { spell = \"mend\" }"),
        &[FIXTURE_PATHS[PD], "`mend`, which does not target an enemy"],
    );
    // Unknown fields are refused.
    assert!(
        with_class(PD, attack, "attack = { swing = true }")
            .iter()
            .any(|error| error.contains("swing"))
    );
    // A class with a weapon attacks with it, never a spell.
    let armed = |attack_line: &str| {
        edit(
            &edit(
                &edit(FIXTURE_CLASSES[PD], "role = \"caster\"", "role = \"melee\""),
                "[auto_attack]\nweapon = \"none\"",
                "[auto_attack]\nweapon = \"one_handed\"\nswing_ms = 2_000\ndamage = 3",
            ),
            attack,
            attack_line,
        )
    };
    let errors = load(FIXTURE_COMBAT, [&armed(attack), FIXTURE_CLASSES[TEST]]).unwrap_err();
    assert_error(
        &errors,
        &[FIXTURE_PATHS[PD], "a class with a weapon attacks with it"],
    );
    // A weapon attack may name its painted icon, in the icon form; a
    // spell attack may not.
    let errors = load(
        FIXTURE_COMBAT,
        [
            &armed("attack = { weapon = true, icon_id = \"Big_Sword\" }"),
            FIXTURE_CLASSES[TEST],
        ],
    )
    .unwrap_err();
    assert_error(
        &errors,
        &[FIXTURE_PATHS[PD], "`attack.icon_id` `Big_Sword` must be"],
    );
    assert_error(
        &with_class(
            PD,
            attack,
            "attack = { spell = \"pulse\", icon_id = \"pulse-art\" }",
        ),
        &[
            FIXTURE_PATHS[PD],
            "`attack.icon_id` only goes with `weapon = true`",
        ],
    );
    let data = load(
        FIXTURE_COMBAT,
        [
            &armed("attack = { weapon = true, icon_id = \"greatsword-swing\" }"),
            FIXTURE_CLASSES[TEST],
        ],
    )
    .unwrap();
    let kit = ArenaKit::from_data(Box::leak(Box::new(data)));
    assert_eq!(kit.class(Class::PlagueDoctor).attack, Some(Attack::Weapon));
    assert_eq!(
        kit.class(Class::Test).attack,
        Some(Attack::Spell(kit.attack))
    );
    // The default class attacks with a spell: the rules' shorthand attack.
    let default_armed = edit(
        &edit(
            &edit(
                FIXTURE_CLASSES[TEST],
                "role = \"caster\"",
                "role = \"melee\"",
            ),
            "[auto_attack]\nweapon = \"none\"",
            "[auto_attack]\nweapon = \"one_handed\"\nswing_ms = 2_000\ndamage = 3",
        ),
        attack,
        "attack = { weapon = true }",
    );
    let errors = load(FIXTURE_COMBAT, [FIXTURE_CLASSES[PD], &default_armed]).unwrap_err();
    assert_error(
        &errors,
        &[
            FIXTURE_PATHS[TEST],
            "the default class attacks with a spell",
        ],
    );
    // The shipped classes: the Gladiator swings, the test class casts
    // Pulse and the PlagueDoctor Bile Needle.
    let shipped = CombatData::embedded();
    let attack_of = |class: Class| {
        let file = shipped.class_of(class).unwrap();
        (file.attack.clone(), file.auto_attack.weapon)
    };
    assert_eq!(
        attack_of(Class::Gladiator).0.map(|attack| attack.weapon),
        Some(true)
    );
    for (class, spell) in [(Class::PlagueDoctor, "bile_needle"), (Class::Test, "pulse")] {
        assert_eq!(
            attack_of(class)
                .0
                .and_then(|attack| attack.spell)
                .as_deref(),
            Some(spell),
            "{class:?}"
        );
    }
}

/// `range_mm = "melee"` reads as the rules' `melee_reach_mm`, whatever it
/// is (the user's decision 2026-12-14: one number tunes every melee
/// ability's reach); any other word is an error naming both forms.
#[test]
fn a_melee_range_reads_as_the_rules_melee_reach() {
    let probe = edit(
        &area_ability("Enemy", 0, AREA_DAMAGE, ""),
        "range_mm = 20000",
        "range_mm = \"melee\"",
    );
    let test = format!("{}{probe}", FIXTURE_CLASSES[TEST]);
    let range = |data: &CombatData| {
        data.classes()
            .iter()
            .flat_map(|class| &class.abilities)
            .find(|ability| ability.id == "area_probe")
            .map(|ability| ability.range_mm)
    };
    let data = load(FIXTURE_COMBAT, [FIXTURE_CLASSES[PD], &test]).unwrap();
    assert_eq!(range(&data), Some(data.rules().melee_reach_mm));
    let rules = edit(
        FIXTURE_COMBAT,
        "melee_reach_mm = 2_000",
        "melee_reach_mm = 3_500",
    );
    let data = load(&rules, [FIXTURE_CLASSES[PD], &test]).unwrap();
    assert_eq!(range(&data), Some(3_500));
    for (bad, says) in [("\"far\"", "\"far\""), ("-5", "-5"), ("2.5", "2.5")] {
        let bad = edit(&test, "range_mm = \"melee\"", &format!("range_mm = {bad}"));
        let errors = load(FIXTURE_COMBAT, [FIXTURE_CLASSES[PD], &bad]).unwrap_err();
        assert_error(&errors, &["whole number of millimetres", "\"melee\"", says]);
    }
}

/// `must_face` (ADR 0167) follows a melee range at an enemy, may be set on
/// another enemy ability and is refused on any other target.
#[test]
fn must_face_follows_melee_and_needs_an_enemy() {
    let faced = |target: &str, extra: &str, range: &str| {
        let probe = edit(
            &area_ability(target, 0, AREA_DAMAGE, ""),
            "range_mm = 20000",
            &format!("range_mm = {range}{extra}"),
        );
        let test = format!("{}{probe}", FIXTURE_CLASSES[TEST]);
        load(FIXTURE_COMBAT, [FIXTURE_CLASSES[PD], &test]).map(|data| {
            data.classes()
                .iter()
                .flat_map(|class| &class.abilities)
                .find(|ability| ability.id == "area_probe")
                .unwrap()
                .must_face
        })
    };
    assert_eq!(faced("Enemy", "", "20000"), Ok(false));
    assert_eq!(faced("Enemy", "", "\"melee\""), Ok(true));
    assert_eq!(faced("Enemy", "\nmust_face = true", "20000"), Ok(true));
    let errors = faced("Ground", "\nmust_face = true", "20000").unwrap_err();
    assert_error(&errors, &["`must_face` needs an `Enemy` target"]);
}

/// A passive may hold no modifier only when marked a `kit_rule` (Through
/// the Hound, whose rule lives on the abilities that relay): an empty list
/// without the flag, or the flag with effects, is refused.
#[test]
fn a_passive_is_empty_only_as_a_kit_rule() {
    let data = wildkeeper_with("id = \"through_the_hound\"", "id = \"through_the_hound\"")
        .expect("a kit rule loads");
    let passive = &data.class("wildkeeper").unwrap().passives[1];
    assert!(passive.kit_rule && passive.effects.is_empty());
    let errors = wildkeeper_with("kit_rule = true\n", "").unwrap_err();
    assert_error(
        &errors,
        &[
            "through_the_hound",
            "`effects` must list 1 to",
            "`kit_rule = true`",
        ],
    );
    let errors = wildkeeper_with(
        "kit_rule = true\neffects = []",
        "kit_rule = true\neffects = [{ type = \"Companion\", unit = \"rootbound_hound\" }]",
    )
    .unwrap_err();
    assert_error(
        &errors,
        &[
            "through_the_hound",
            "a `kit_rule` passive lists no `effects`",
        ],
    );
}

/// Every interrupt costs nothing and is off the global cooldown (the user's
/// request of 2026-12-21): the data refuses one with a cost or on the GCD.
#[test]
fn an_interrupt_is_free_and_off_the_global_cooldown() {
    let interrupt = r#"[{ type = "Interrupt", lockout_ms = 2_000 }]"#;
    with_ability(&area_ability("Enemy", 0, interrupt, "")).unwrap();
    for (from, to) in [
        (
            "resource = \"None\"\nresource_cost = 0",
            "resource = \"Mana\"\nresource_cost = 5",
        ),
        ("gcd = \"Off\"", "gcd = \"Normal\""),
        ("cast_time_ms = 0", "cast_time_ms = 0\nhealth_cost = 1"),
    ] {
        let ability = area_ability("Enemy", 0, interrupt, "").replace(from, to);
        let errors = with_ability(&ability).expect_err(to);
        assert!(
            errors
                .iter()
                .any(|e| e.contains("an interrupt costs nothing")),
            "{to}: {errors:?}"
        );
    }
}

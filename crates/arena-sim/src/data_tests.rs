//! Loader tests. They read a frozen copy of the combat data as of slice 0.2
//! (`tests/fixtures/combat-data-0.2`), never the shipped files' numbers, so
//! retuning `assets/data` never breaks them.

use super::*;
use crate::spells::{
    ARENA_CLASS, ARENA_RESOURCE, ArenaKit, GcdType, ResourceAmount, Spell, SpellEffect, SpellTarget,
};

const PD: usize = 0;
const TEST: usize = 1;

/// The fixture's text: the rules file, then the class files.
const FIXTURE_COMBAT: &str = include_str!("../tests/fixtures/combat-data-0.2/combat.toml");
const FIXTURE_CLASSES: [&str; 2] = [
    include_str!("../tests/fixtures/combat-data-0.2/classes/plaguedoctor.toml"),
    include_str!("../tests/fixtures/combat-data-0.2/classes/test.toml"),
];

/// The fixture, parsed.
fn fixture() -> CombatData {
    load(FIXTURE_COMBAT, FIXTURE_CLASSES).expect("the fixture is valid")
}

/// The arena kit the fixture makes.
fn fixture_kit() -> ArenaKit {
    ArenaKit::from_data(Box::leak(Box::new(fixture())))
}

fn load(combat: &str, classes: [&str; 2]) -> Result<CombatData, Vec<String>> {
    CombatData::from_sources(
        Source {
            path: COMBAT.path,
            text: combat,
        },
        &[
            Source {
                path: CLASSES[PD].path,
                text: classes[PD],
            },
            Source {
                path: CLASSES[TEST].path,
                text: classes[TEST],
            },
        ],
    )
}

/// `text` with its one `from` replaced by `to`.
fn edit(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from:?} must occur once");
    text.replacen(from, to, 1)
}

/// The fixture with one edit to the rules file.
fn with_rules(from: &str, to: &str) -> Vec<String> {
    load(&edit(FIXTURE_COMBAT, from, to), FIXTURE_CLASSES).expect_err("the edit must be rejected")
}

/// The fixture with one edit to class file `class`.
fn with_class(class: usize, from: &str, to: &str) -> Vec<String> {
    let mut texts = FIXTURE_CLASSES.map(str::to_owned);
    texts[class] = edit(&texts[class], from, to);
    load(FIXTURE_COMBAT, [&texts[PD], &texts[TEST]]).expect_err("the edit must be rejected")
}

/// Asserts that one error mentions every one of `parts`.
#[track_caller]
fn assert_error(errors: &[String], parts: &[&str]) {
    assert!(
        errors
            .iter()
            .any(|error| parts.iter().all(|part| error.contains(part))),
        "no error mentions all of {parts:?}: {errors:#?}"
    );
}

#[test]
fn shipped_files_load_and_validate() {
    let data = load(COMBAT.text, [CLASSES[PD].text, CLASSES[TEST].text]).unwrap();
    assert_eq!(&data, CombatData::embedded());
    let ids: Vec<_> = data
        .classes()
        .iter()
        .map(|class| class.id.as_str())
        .collect();
    assert_eq!(ids, ["plaguedoctor", "test"]);
    // Every ability is one spell, found by its id.
    for spell in data.spell_ids() {
        assert_eq!(data.spell_id(&data.ability(spell).1.id), Some(spell));
        assert_eq!(SpellId::from_key(spell.key()), Some(spell));
    }
    assert_eq!(SpellId::from_key("nope"), None);
    assert!(data.class_of(ARENA_CLASS).is_some());
    assert_eq!(
        data.classes()
            .iter()
            .map(|class| class.abilities.len())
            .sum::<usize>(),
        data.spell_count()
    );
    assert_eq!(data.spell_count(), SpellId::count());
}

#[test]
fn fixture_class_reads_as_written() {
    let data = fixture();
    let pd = data.class_of(ARENA_CLASS).unwrap();
    assert_eq!(pd.colour, "ochre-1");
    assert_eq!(pd.role, Role::Caster);
    assert_eq!(pd.auto_attack.weapon, Weapon::None);
    assert_eq!(data.spell_count(), 18);
}

/// Spell indices are the class files in order, then each file's abilities
/// in the order written (ADR 0093): the fixture's are the old enum's.
#[test]
fn spell_indices_follow_the_order_of_the_files() {
    let data = fixture();
    let keys: Vec<_> = data
        .spell_ids()
        .map(|id| data.ability(id).1.id.as_str())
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

/// A synthetic third class file with `count` abilities `extra_0`, ...
fn class_with_abilities(count: usize) -> String {
    let mut text = String::from(
        "id = \"riftcaller\"\nname = \"Riftcaller\"\nrole = \"caster\"\ncolour = \"sky-5\"\n\
         health_pool = 100\nguide = \"synthetic\"\n\n[[resources]]\nid = \"Mana\"\nmax = 100\n\
         start = 100\ngains = []\n\n[auto_attack]\nweapon = \"none\"\n",
    );
    for n in 0..count {
        text.push_str(&format!(
            "\n[[abilities]]\nid = \"extra_{n}\"\nname = \"Extra {n}\"\ntarget_type = \"Enemy\"\n\
             resource = \"None\"\nresource_cost = 0\ncast_time_ms = 0\ncooldown_ms = 1_000\n\
             gcd = \"Normal\"\nrange_mm = 6_000\ncast_while_moving = true\n\
             effects = [{{ type = \"Damage\", amount = {}, categories = [\"Shadow\"] }}]\n",
            n + 1
        ));
    }
    text
}

/// The fixture plus a third class file of `extra` abilities.
fn load_with_extra(extra: &str) -> Result<CombatData, Vec<String>> {
    CombatData::from_sources(
        Source {
            path: COMBAT.path,
            text: FIXTURE_COMBAT,
        },
        &[
            Source {
                path: CLASSES[PD].path,
                text: FIXTURE_CLASSES[PD],
            },
            Source {
                path: CLASSES[TEST].path,
                text: FIXTURE_CLASSES[TEST],
            },
            Source {
                path: "assets/data/classes/riftcaller.toml",
                text: extra,
            },
        ],
    )
}

/// No 32-spell limit (ADR 0093): 40 abilities load, each with its own
/// index, and a kit is built for every one.
#[test]
fn more_than_32_abilities_load() {
    let data = load_with_extra(&class_with_abilities(22)).expect("40 abilities are valid");
    assert_eq!(data.spell_count(), 40);
    let extra = data.spell_id("extra_21").unwrap();
    assert_eq!(extra.index(), 39);
    assert_eq!(data.ability(extra).0.id, "riftcaller");
    assert_eq!(data.ability(extra).1.effects.len(), 1);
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

/// The fixture holds the numbers the code had before slice 0.2 (read from
/// `git show main:crates/arena-sim/src/...`), so these tests also prove the
/// conversion from data to the rules' ticks and shapes.
#[test]
fn fixture_rules_convert_like_the_old_constants() {
    let data = fixture();
    let rules = data.rules();
    // The constants these replaced: BASE_GCD_MS, the haste step,
    // MELEE_RANGE_MM, MAX_CAST_BUFFER_TICKS, the aura clamps,
    // CRIT_DAMAGE_PERCENTAGE, RESILIENCE_PERCENTAGE, RESILIENCE_PROC_CHANCE
    // and the diminishing-returns formula.
    assert_eq!(rules.gcd_ms, 1_150);
    assert_eq!(rules.melee_reach_mm, 2_000);
    assert_eq!(rules.cast_buffer_ticks(), 12);
    assert_eq!(
        rules.haste,
        HasteRules {
            step_percent: 5,
            step_ms: 50
        }
    );
    assert_eq!(
        rules.modifier_limits,
        ModifierLimits {
            min_speed_percent: 30,
            max_speed_percent: 200,
            min_damage_percent: -90,
            max_damage_percent: 200
        }
    );
    assert_eq!(rules.crit.damage_percent, 150);
    assert_eq!(rules.resilience.reduction_percent, 30);
    assert_eq!(rules.resilience.proc_chance_percent, 30);
    assert_eq!(rules.diminishing_returns.steps_percent, [100, 50, 0]);
    assert_eq!(rules.diminishing_returns.reset_window_ms, 20_000);
    assert_eq!(
        rules.area_caps,
        AreaCaps {
            damage: 3,
            crowd_control: 3,
            heal: 3
        }
    );
    // The diminishing-returns formula is unchanged: full, half (rounded
    // up), then nothing.
    let dr = |base, prior| crate::formulas::cc_duration_ticks(rules, base, prior);
    assert_eq!([dr(61, 0), dr(61, 1), dr(61, 2), dr(61, 9)], [61, 31, 0, 0]);
    assert_eq!(crate::formulas::gcd_ticks(rules, 23, 100), 29);
}

#[test]
fn fixture_kit_keeps_the_old_health_and_resource() {
    // The constants these replaced: MAX_HEALTH, MAX_RESOURCE,
    // RESOURCE_REGEN_INTERVAL and RESOURCE_REGEN_AMOUNT.
    let kit = fixture_kit();
    assert_eq!(kit.max_health, 100);
    assert_eq!(
        kit.resources,
        [crate::spells::ResourceKit {
            resource: ARENA_RESOURCE,
            max: 100,
            start: 100,
            regen: Some(crate::spells::Regen {
                every_ticks: 3,
                amount: 1
            }),
            decay: None,
        }]
    );
}

/// Every spell as `spells.rs` defined it before the data files (read from
/// `git show main:crates/arena-sim/src/spells.rs`), built from the fixture.
#[test]
fn fixture_spells_keep_their_old_values() {
    use crate::spells::{Control, DamageCategory};
    use SpellTarget::{Enemy, Friendly, SelfTarget};
    const S: u32 = 30;
    let data = fixture();
    let id = |key: &str| data.spell_id(key).expect("the fixture defines it");
    let spell = |id: SpellId,
                 name: &'static str,
                 target: SpellTarget,
                 (cost, cast_ticks, cooldown_ticks, range): (u32, u32, u32, u16),
                 gcd: GcdType,
                 effect: SpellEffect| Spell {
        target,
        resource_costs: vec![ResourceAmount {
            resource: ARENA_RESOURCE,
            amount: cost,
        }],
        cast_ticks,
        cooldown_ticks,
        gcd,
        range,
        can_cast_while_moving: cast_ticks == 0,
        effects: vec![effect],
        ..Spell::active(id, name, ARENA_CLASS)
    };
    let normal = GcdType::Normal;
    let damage = |amount, category| SpellEffect::Damage {
        amount,
        categories: vec![category],
    };
    let control = |control, duration_ticks| SpellEffect::CrowdControl {
        control,
        duration_ticks,
    };
    let expected = [
        spell(
            id("pulse"),
            "Pulse",
            Enemy,
            (10, 0, S, 6_000),
            normal,
            damage(25, DamageCategory::Shadow),
        ),
        spell(
            id("rift_bolt"),
            "Rift Bolt",
            Enemy,
            (35, S * 3 / 2, 2 * S, 12_000),
            normal,
            damage(40, DamageCategory::Shadow),
        ),
        spell(
            id("quell"),
            "Quell",
            Enemy,
            (15, 0, 6 * S, 8_000),
            GcdType::OffGcd,
            SpellEffect::Interrupt {
                lockout_ticks: 2 * S,
            },
        ),
        spell(
            id("mend"),
            "Mend",
            Friendly,
            (40, S * 3 / 2, 3 * S, 12_000),
            normal,
            SpellEffect::Heal { amount: 30 },
        ),
        spell(
            id("haft_strike"),
            "Haft Strike",
            Enemy,
            (5, 0, 0, 5_000),
            normal,
            damage(12, DamageCategory::Physical),
        ),
        spell(
            id("blight"),
            "Blight",
            Enemy,
            (15, 0, 0, 12_000),
            normal,
            SpellEffect::DamageOverTime {
                total_damage: 30,
                duration_ticks: 6 * S,
                tick_interval_ticks: S,
                categories: vec![DamageCategory::Poison],
            },
        ),
        spell(
            id("wellspring"),
            "Wellspring",
            Friendly,
            (20, 0, 0, 12_000),
            normal,
            SpellEffect::HealOverTime {
                total_heal: 30,
                duration_ticks: 6 * S,
                tick_interval_ticks: S,
            },
        ),
        spell(
            id("clout"),
            "Clout",
            Enemy,
            (15, 0, 10 * S, 6_000),
            normal,
            control(Control::Stun, 2 * S),
        ),
        spell(
            id("slumber"),
            "Slumber",
            Enemy,
            (20, S * 3 / 2, 12 * S, 12_000),
            normal,
            control(Control::Incapacitate, 6 * S),
        ),
        spell(
            id("dread"),
            "Dread",
            Enemy,
            (20, S * 3 / 2, 12 * S, 12_000),
            normal,
            control(Control::Fear, 4 * S),
        ),
        spell(
            id("hush"),
            "Hush",
            Enemy,
            (15, 0, 12 * S, 12_000),
            normal,
            control(Control::Silence, 3 * S),
        ),
        spell(
            id("thornbind"),
            "Thornbind",
            Enemy,
            (10, 0, 8 * S, 12_000),
            normal,
            control(Control::Root, 4 * S),
        ),
        spell(
            id("wrench"),
            "Wrench",
            Enemy,
            (10, 0, 15 * S, 6_000),
            normal,
            control(Control::Disarm, 5 * S),
        ),
        spell(
            id("hobble"),
            "Hobble",
            Enemy,
            (10, 0, 0, 12_000),
            normal,
            SpellEffect::MovementSpeed {
                percentage: -50,
                duration_ticks: 6 * S,
            },
        ),
        spell(
            id("quicken"),
            "Quicken",
            SelfTarget,
            (10, 0, 12 * S, 0),
            normal,
            SpellEffect::MovementSpeed {
                percentage: 40,
                duration_ticks: 6 * S,
            },
        ),
        spell(
            id("fervor"),
            "Fervor",
            SelfTarget,
            (10, 0, 20 * S, 0),
            normal,
            SpellEffect::DamageDone {
                percentage: 25,
                duration_ticks: 10 * S,
            },
        ),
        spell(
            id("mark_of_ruin"),
            "Mark of Ruin",
            Enemy,
            (10, 0, 10 * S, 12_000),
            normal,
            SpellEffect::DamageTaken {
                percentage: 20,
                duration_ticks: 8 * S,
            },
        ),
        spell(
            id("bulwark"),
            "Bulwark",
            Friendly,
            (15, 0, 20 * S, 12_000),
            normal,
            SpellEffect::DamageTaken {
                percentage: -30,
                duration_ticks: 6 * S,
            },
        ),
    ];
    let kit = fixture_kit();
    assert_eq!(kit.spells.len(), expected.len());
    for expected in expected {
        assert_eq!(
            kit.spells[expected.id.index()],
            expected,
            "{:?}",
            expected.id
        );
    }
    // The four-spell kit lives in the PlagueDoctor's file, the rest in the
    // test class's.
    for id in data.spell_ids() {
        let class = if id.index() < 4 {
            "plaguedoctor"
        } else {
            "test"
        };
        assert_eq!(data.ability(id).0.id, class, "{id:?}");
    }
}

#[test]
fn version_is_stable_and_follows_the_content() {
    // The shipped files: two loads agree with the embedded data.
    let shipped = [CLASSES[PD].text, CLASSES[TEST].text];
    let first = load(COMBAT.text, shipped).unwrap().version();
    assert_eq!(first, load(COMBAT.text, shipped).unwrap().version());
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
    assert_error(&errors, &[CLASSES[PD].path]);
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
        &[CLASSES[PD].path, "school"],
    );
    // In an effect too.
    assert_error(
        &with_class(
            PD,
            "{ type = \"Heal\", amount = 30 }",
            "{ type = \"Heal\", amount = 30, crit = true }",
        ),
        &[CLASSES[PD].path, "crit"],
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
        &[CLASSES[PD].path, "Absorb"],
    );
    assert_error(
        &with_class(
            TEST,
            "target_type = \"Self\"\nresource = \"Mana\"\nresource_cost = 10\ncast_time_ms = 0\ncooldown_ms = 12_000",
            "target_type = \"Ground\"\nresource = \"Mana\"\nresource_cost = 10\ncast_time_ms = 0\ncooldown_ms = 12_000",
        ),
        &[CLASSES[TEST].path, "Ground"],
    );
    assert_error(
        &with_class(TEST, "category = \"Stun\"", "category = \"Sleep\""),
        &[CLASSES[TEST].path, "Sleep"],
    );
    assert_error(
        &with_class(PD, "role = \"caster\"", "role = \"tank\""),
        &[CLASSES[PD].path, "tank"],
    );
}

#[test]
fn spell_ids_are_unique_and_include_the_attack() {
    // Any id is a spell now (ADR 0093); renaming one keeps its index.
    let renamed = edit(FIXTURE_CLASSES[PD], "id = \"quell\"", "id = \"quelll\"");
    let data = load(FIXTURE_COMBAT, [&renamed, FIXTURE_CLASSES[TEST]]).unwrap();
    assert_eq!(data.spell_id("quelll").map(SpellId::index), Some(2));
    assert_eq!(data.spell_id("quell"), None);
    // The rules' attack must exist.
    let errors = with_class(PD, "id = \"pulse\"", "id = \"pulsar\"");
    assert_error(
        &errors,
        &["no class file defines ability `pulse`", "the rules need"],
    );
    // An empty id.
    assert_error(
        &with_class(PD, "id = \"mend\"", "id = \" \""),
        &[CLASSES[PD].path, "`id` is empty"],
    );
    // A duplicate.
    let errors = with_class(TEST, "id = \"hush\"", "id = \"mend\"");
    assert_error(
        &errors,
        &[
            CLASSES[TEST].path,
            "`mend`",
            "defined twice",
            CLASSES[PD].path,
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
        &[CLASSES[PD].path, "cast_time_ms"],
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
        &[CLASSES[PD].path, "-35"],
    );
    assert_error(
        &with_class(PD, "health_pool = 100", "health_pool = 0"),
        &[CLASSES[PD].path, "class `plaguedoctor`", "`health_pool`"],
    );
    assert_error(
        &with_class(
            TEST,
            "category = \"Stun\", duration_ms = 2_000",
            "category = \"Stun\", duration_ms = 0",
        ),
        &[
            CLASSES[TEST].path,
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
        &[CLASSES[TEST].path, "ability `blight`", "`tick_interval_ms`"],
    );
    assert_error(
        &with_class(PD, "amount = 40", "amount = 0"),
        &[CLASSES[PD].path, "ability `rift_bolt` effect 1", "`amount`"],
    );
    assert_error(
        &with_class(TEST, "percent = -50", "percent = 0"),
        &[CLASSES[TEST].path, "ability `hobble`", "`percent`"],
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
            CLASSES[PD].path,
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
        &[CLASSES[TEST].path, "ability `blight`", "`duration_ms`"],
    );
    assert_error(
        &with_class(
            TEST,
            "range_mm = 0\ncast_while_moving = true\neffects = [{ type = \"DamageDone\"",
            "range_mm = 5_000\ncast_while_moving = true\neffects = [{ type = \"DamageDone\"",
        ),
        &[
            CLASSES[TEST].path,
            "ability `fervor`",
            "`range_mm` must be 0",
        ],
    );
    assert_error(
        &with_class(PD, "range_mm = 8_000", "range_mm = 0"),
        &[CLASSES[PD].path, "ability `quell`", "`range_mm`"],
    );
    assert_error(
        &with_class(
            PD,
            "gcd = \"Off\"\nrange_mm = 8_000",
            "gcd = \"Off\"\ngcd_ms = 500\nrange_mm = 8_000",
        ),
        &[CLASSES[PD].path, "ability `quell`", "`gcd_ms` is only for"],
    );
    assert_error(
        &with_class(PD, "cooldown_ms = 6_000", "cooldown_ms = 0"),
        &[CLASSES[PD].path, "ability `quell`", "every tick"],
    );
    assert_error(
        &with_class(PD, "resource_cost = 40", "resource_cost = 101"),
        &[CLASSES[PD].path, "ability `mend`", "`resource_cost`"],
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
            CLASSES[PD].path,
            "ability `mend` effect 1",
            "needs `target_type = \"Enemy\"`",
        ],
    );
}

#[test]
fn area_caps_must_be_at_least_one() {
    for cap in ["damage = 3", "crowd_control = 3", "heal = 3"] {
        let field = cap.split(' ').next().unwrap();
        assert_error(
            &with_rules(cap, &cap.replace('3', "0")),
            &[COMBAT.path, &format!("`area_caps.{field}`")],
        );
    }
}

#[test]
fn resource_rules_are_checked() {
    assert_error(
        &with_class(PD, "start = 100", "start = 101"),
        &[
            CLASSES[PD].path,
            "resource `Mana`",
            "`start` 101 is above `max` 100",
        ],
    );
    assert_error(
        &with_class(PD, "max = 100", "max = 0"),
        &[CLASSES[PD].path, "resource `Mana`", "`max`"],
    );
    assert_error(
        &with_class(
            PD,
            "regen = { amount = 1, every_ms = 100 }",
            "regen = { amount = 1, every_ms = 0 }",
        ),
        &[CLASSES[PD].path, "resource `Mana`", "`regen.every_ms`"],
    );
    assert_error(
        &with_class(PD, "id = \"Mana\"", "id = \"Mojo\""),
        &[CLASSES[PD].path, "resource `Mojo`", "not a resource"],
    );
    // An ability cost must name a resource of its own class.
    // An ability cost must name a resource of its own class.
    assert_error(
        &with_class(TEST, "id = \"Mana\"", "id = \"Toxicity\""),
        &[
            CLASSES[TEST].path,
            "ability `blight`",
            "`resource` `Mana` is not a resource of the class",
        ],
    );
    // Until per-player kits, every cost is Mana.
    assert_error(
        &with_class(
            PD,
            "resource = \"Mana\"\nresource_cost = 40",
            "resource = \"Toxicity\"\nresource_cost = 40",
        ),
        &[
            CLASSES[PD].path,
            "ability `mend`",
            "`Toxicity`",
            "slice 0.5",
        ],
    );
    assert_error(
        &with_class(
            PD,
            "resource = \"Mana\"\nresource_cost = 40",
            "resource = \"None\"\nresource_cost = 40",
        ),
        &[
            CLASSES[PD].path,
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
        &[CLASSES[PD].path, "only melee classes auto attack"],
    );
}

#[test]
fn class_ids_and_colours_are_checked() {
    assert_error(
        &with_class(PD, "colour = \"ochre-1\"", "colour = \"#c3af32\""),
        &[
            CLASSES[PD].path,
            "class `plaguedoctor`",
            "`colour`",
            "docs/palette.json",
        ],
    );
    assert_error(
        &with_class(TEST, "id = \"test\"", "id = \"plaguedoctor\""),
        &[CLASSES[TEST].path, "class `plaguedoctor`", "used twice"],
    );
    assert_error(
        &with_class(PD, "id = \"plaguedoctor\"", "id = \"necromancer\""),
        &["no class file defines class `plaguedoctor` with resource `Mana`"],
    );
    assert_error(
        &with_class(TEST, "id = \"test\"", "id = \"paladin\""),
        &[
            CLASSES[TEST].path,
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
    let five_effects = format!(
        "effects = [{}]",
        ["{ type = \"Damage\", amount = 25, categories = [\"Shadow\"] }"; 5].join(", ")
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
            &["resource `Mana`", "gains OnHit amount"],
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
            "guide = \"TODO(Phase 3): how the PlagueDoctor plays, from docs/classes/plaguedoctor.md.\"",
            "guide = \"\"",
            &["class `plaguedoctor`", "`guide` is empty"],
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
            &five_effects,
            &["ability `pulse`", "`effects` lists 5, at most 4"],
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
        let mut expected = vec![CLASSES[class].path];
        expected.extend_from_slice(parts);
        assert_error(&with_class(class, from, to), &expected);
    }
}

/// A class with no resources or no abilities.
#[test]
fn empty_lists_are_rejected() {
    let pd = FIXTURE_CLASSES[PD];
    let first_table = pd.find("[[resources]]").unwrap();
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
            CLASSES[PD].path,
            "class `plaguedoctor`",
            "`abilities` is empty",
        ],
    );
    // No resources.
    let no_resources = format!(
        "{top}resources = []\n\n{}",
        &tables[tables.find("[auto_attack]").unwrap()..]
    );
    let errors = load(FIXTURE_COMBAT, [&no_resources, FIXTURE_CLASSES[TEST]]).unwrap_err();
    assert_error(
        &errors,
        &[
            CLASSES[PD].path,
            "class `plaguedoctor`",
            "`resources` is empty",
        ],
    );
}

/// The fixture at the reference pool of 30,000 health (ADR 0094), with every
/// amount a percentage of it, and the Toxicity resource beside Mana.
fn scaled_fixture() -> CombatData {
    let mut texts = FIXTURE_CLASSES.map(str::to_owned);
    for (class, from, to) in [
        (PD, "health_pool = 100", "health_pool = 30_000"),
        // Pulse: 10% of the pool.
        (PD, "amount = 25,", "amount = 3_000,"),
        // Rift Bolt: 40%.
        (PD, "amount = 40,", "amount = 12_000,"),
        // Mend: 30%.
        (PD, "amount = 30 }", "amount = 9_000 }"),
        (
            PD,
            "[auto_attack]",
            "[[resources]]\nid = \"Toxicity\"\nmax = 100\nstart = 0\n\
             decay = { amount = 5, every_ms = 1_000 }\ngains = []\n\n[auto_attack]",
        ),
        (TEST, "health_pool = 100", "health_pool = 30_000"),
        // Blight: 1% a second for 6 s.
        (
            TEST,
            "amount = 5, duration_ms = 6_000, tick_interval_ms = 1_000, categories",
            "amount = 300, duration_ms = 6_000, tick_interval_ms = 1_000, categories",
        ),
    ] {
        texts[class] = edit(&texts[class], from, to);
    }
    let [pd, test] = texts;
    load(FIXTURE_COMBAT, [&pd, &test]).expect("the scaled fixture is valid")
}

/// Health and amounts at scale: the conversion from data keeps every
/// amount exactly, and damage, healing, modifiers and over-time pulses work
/// on 32-bit values (ADR 0094).
#[test]
fn thirty_thousand_health_with_percentage_amounts() {
    use crate::auras::{AuraEffect, modified_damage, spec_of};
    use crate::effects::{apply_damage, apply_heal};
    let data: &'static CombatData = Box::leak(Box::new(scaled_fixture()));
    let kit = ArenaKit::from_data(data);
    let pool = kit.max_health;
    assert_eq!(pool, 30_000);
    let spell = |key: &str| &kit.spells[data.spell_id(key).unwrap().index()];
    let hit = spell("pulse").damage();
    assert_eq!(hit, pool / 10, "a 10% hit is 3,000");
    assert_eq!(spell("rift_bolt").damage(), pool * 40 / 100);
    assert_eq!(spell("mend").heal(), pool * 30 / 100);

    // Ten 10% hits take a full pool; nine leave 10%.
    let mut health = pool;
    for _ in 0..9 {
        assert_eq!(apply_damage(&mut health, hit), hit);
    }
    assert_eq!(health, pool / 10);
    assert_eq!(apply_damage(&mut health, hit), hit);
    assert_eq!(health, 0);
    assert_eq!(apply_damage(&mut health, hit), 0, "nothing left to take");

    // A heal past the maximum clamps and reports what it restored.
    let mut health = pool - 1_000;
    assert_eq!(apply_heal(&mut health, pool, spell("mend").heal()), 1_000);
    assert_eq!(health, pool);
    let mut dead = 0;
    assert_eq!(apply_heal(&mut dead, pool, spell("mend").heal()), 0);

    // Modifiers at scale: +25% done and +20% taken.
    assert_eq!(modified_damage(hit, 25, 20), 4_500);
    assert_eq!(modified_damage(hit, -90, 0), 300);

    // Over time: 1% a pulse, 6% in all.
    let blight = &spell("blight").effects[0];
    let spec = spec_of(blight).unwrap();
    assert_eq!(
        spec.effect,
        AuraEffect::DamageOverTime {
            per_pulse: pool / 100,
            interval: 30
        }
    );

    // Several resources, each with its own numbers.
    assert_eq!(
        kit.resources
            .iter()
            .map(|r| (r.resource, r.max, r.start))
            .collect::<Vec<_>>(),
        [(ARENA_RESOURCE, 100, 100), (Resource::Toxicity, 100, 0)]
    );
    assert_eq!(kit.slot(Resource::Toxicity), Some(1));
    assert_eq!(
        kit.resource(Resource::Toxicity).unwrap().decay,
        Some(crate::spells::Regen {
            every_ticks: 30,
            amount: 5
        })
    );
    assert_eq!(kit.slot(Resource::Rage), None);
}

/// The largest values the data may hold load and convert exactly, and the
/// rules' arithmetic saturates or clamps at the edges of `u32`.
#[test]
fn amounts_up_to_the_limit_load_and_the_math_saturates() {
    use crate::auras::modified_damage;
    use crate::effects::{apply_damage, apply_heal, gain_resource};
    let max = MAX_AMOUNT.to_string();
    let mut pd = FIXTURE_CLASSES[PD].to_owned();
    pd = edit(&pd, "health_pool = 100", &format!("health_pool = {max}"));
    pd = edit(&pd, "amount = 25,", &format!("amount = {max},"));
    pd = edit(
        &pd,
        "max = 100\nstart = 100",
        &format!("max = {max}\nstart = {max}"),
    );
    let mut test = FIXTURE_CLASSES[TEST].to_owned();
    // Exactly the limit in all: 6 pulses.
    test = edit(
        &test,
        "amount = 5, duration_ms = 6_000, tick_interval_ms = 1_000 }",
        &format!(
            "amount = {}, duration_ms = 6_000, tick_interval_ms = 1_000 }}",
            MAX_AMOUNT / 6
        ),
    );
    let data: &'static CombatData = Box::leak(Box::new(
        load(FIXTURE_COMBAT, [&pd, &test]).expect("limits load"),
    ));
    let kit = ArenaKit::from_data(data);
    assert_eq!(kit.max_health, MAX_AMOUNT);
    assert_eq!(kit.resources[0].max, MAX_AMOUNT);
    assert_eq!(
        kit.spells[data.spell_id("pulse").unwrap().index()].damage(),
        MAX_AMOUNT
    );

    // Saturating and clamping edges of the rules' 32-bit arithmetic.
    let mut health = u32::MAX;
    assert_eq!(apply_damage(&mut health, u32::MAX - 1), u32::MAX - 1);
    assert_eq!(health, 1);
    assert_eq!(apply_damage(&mut health, u32::MAX), 1);
    assert_eq!(health, 0);
    let mut health = u32::MAX - 1;
    assert_eq!(apply_heal(&mut health, u32::MAX, u32::MAX), 1);
    assert_eq!(health, u32::MAX);
    assert_eq!(apply_heal(&mut health, u32::MAX, u32::MAX), 0);
    let mut resource = u32::MAX - 2;
    assert_eq!(gain_resource(&mut resource, u32::MAX, u32::MAX), 2);
    assert_eq!(resource, u32::MAX);
    assert_eq!(modified_damage(u32::MAX, 200, 200), u32::MAX);
    assert_eq!(modified_damage(MAX_AMOUNT, 200, 200), MAX_AMOUNT * 9);
    assert_eq!(MAX_AMOUNT.checked_mul(1_000), Some(4_000_000_000));
}

//! Loader tests. They read a frozen copy of the combat data as of slice 0.2
//! (`tests/fixtures/combat-data-0.2`, plus the test class's `includes` from
//! slice 0.5), never the shipped files' numbers, so retuning `assets/data`
//! never breaks them.

use super::*;
use crate::spells::{ArenaKit, Attack, GcdType, ResourceAmount, Spell, SpellEffect, SpellTarget};

const PD: usize = 0;
const TEST: usize = 1;
/// Where the fixture's class files would live in `assets/data`.
const FIXTURE_PATHS: [&str; 2] = [
    "assets/data/classes/plaguedoctor.toml",
    "assets/data/classes/test.toml",
];

/// The fixture's text: the rules file, then the class files.
const FIXTURE_COMBAT: &str = include_str!("../../tests/fixtures/combat-data-0.2/combat.toml");
const FIXTURE_CLASSES: [&str; 2] = [
    include_str!("../../tests/fixtures/combat-data-0.2/classes/plaguedoctor.toml"),
    include_str!("../../tests/fixtures/combat-data-0.2/classes/test.toml"),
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
                path: FIXTURE_PATHS[PD],
                text: classes[PD],
            },
            Source {
                path: FIXTURE_PATHS[TEST],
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

#[test]
fn fixture_class_reads_as_written() {
    let data = fixture();
    let pd = data.class_of(Class::PlagueDoctor).unwrap();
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

/// A synthetic third class file with `count` abilities `extra_0`, ...
fn class_with_abilities(count: usize) -> String {
    let mut text = String::from(
        "id = \"riftcaller\"\nname = \"Riftcaller\"\nrole = \"caster\"\nplayable = false\ncolour = \"sky-5\"\n\
         health_pool = 100\nsummary = \"synthetic\"\n\n[guide]\nrole = \"synthetic\"\n\n[[resources]]\nid = \"Mana\"\nmax = 100\n\
         start = 100\ngains = []\n\n[auto_attack]\nweapon = \"none\"\n",
    );
    for n in 0..count {
        text.push_str(&format!(
            "\n[[abilities]]\nid = \"extra_{n}\"\nname = \"Extra {n}\"\ntarget_type = \"Enemy\"\n\
             resource = \"None\"\nresource_cost = 0\ncast_time_ms = 0\ncooldown_ms = 1_000\n\
             gcd = \"Normal\"\nrange_mm = 6_000\ncast_while_moving = true\nschool = \"Alchemy\"\n\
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
                path: FIXTURE_PATHS[PD],
                text: FIXTURE_CLASSES[PD],
            },
            Source {
                path: FIXTURE_PATHS[TEST],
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
            max_damage_percent: 200,
            min_healing_percent: -90,
            max_healing_percent: 200,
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
            heal: 3,
            min_damage_cooldown_ms: 15_000,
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
    let kit = kit.class(Class::PlagueDoctor);
    assert_eq!(kit.max_health, 100);
    assert_eq!(
        kit.resources,
        [crate::spells::ResourceKit {
            resource: Resource::Mana,
            max: 100,
            start: 100,
            regen: Some(crate::spells::Regen {
                every_ticks: 3,
                amount: 1
            }),
            // The same out of combat unless the data says otherwise.
            regen_out_of_combat: Some(crate::spells::Regen {
                every_ticks: 3,
                amount: 1
            }),
            decay: None,
            decay_when: crate::data::DecayWhen::Always,
            decay_after: 0,
            on_swing: 0,
        }]
    );
}

/// The weapon tag (ADR 0099) replaced the rule that any Physical damage
/// makes a weapon blow; the fixture's tags give the old rule's answer for
/// every ability, so disarms and silences stop what they stopped before.
#[test]
fn the_weapon_tag_keeps_the_old_physical_rule_for_the_fixture() {
    let data = fixture();
    let kit = fixture_kit();
    for spell in data.spell_ids() {
        let ability = data.ability(spell);
        let physical = ability.leaves().into_iter().any(|effect| match effect {
            EffectData::Damage { categories, .. }
            | EffectData::DamageOverTime { categories, .. } => {
                categories.to_vec().contains(&DamageCategory::Physical)
            }
            _ => false,
        });
        assert_eq!(ability.weapon, physical, "{}", ability.id);
        assert_eq!(kit.spells[spell.index()].is_weapon_blow(), physical);
    }
    let weapon_blows: Vec<_> = data
        .spell_ids()
        .filter(|&spell| data.ability(spell).weapon)
        .map(|spell| data.ability(spell).id.as_str())
        .collect();
    assert_eq!(weapon_blows, ["haft_strike"]);
    // The tag alone decides: a Physical hit without it is no weapon blow.
    let untagged = load_edited(None, Some(("weapon = true\n", ""))).unwrap();
    let haft = untagged.spell_id("haft_strike").unwrap();
    assert!(!untagged.ability(haft).weapon);
}

/// Every spell as `spells.rs` defined it before the data files (read from
/// `git show main:crates/arena-sim/src/spells.rs`), built from the fixture.
#[test]
fn fixture_spells_keep_their_old_values() {
    use crate::dispel::DispelType;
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
            resource: Resource::Mana,
            amount: cost,
        }],
        cast_ticks,
        cooldown_ticks,
        gcd,
        range,
        can_cast_while_moving: cast_ticks == 0,
        effects: vec![effect],
        // The four-spell kit is the PlagueDoctor's, the rest the test class's.
        ..Spell::active(
            id,
            name,
            if id.index() < 4 {
                Class::PlagueDoctor
            } else {
                Class::Test
            },
        )
    };
    let normal = GcdType::Normal;
    let damage = |amount, category| SpellEffect::Damage {
        amount,
        categories: vec![category],
        scale: None,
    };
    let fixture = fixture();
    let control = |control, duration_ticks| SpellEffect::CrowdControl {
        control,
        duration_ticks,
        after_move: false,
        rules: fixture.rules().controls.default_rules(control),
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
        // Free since every interrupt is (2026-12-21).
        Spell {
            resource_costs: vec![],
            ..spell(
                id("quell"),
                "Quell",
                Enemy,
                (0, 0, 6 * S, 8_000),
                GcdType::OffGcd,
                SpellEffect::Interrupt {
                    lockout_ticks: 2 * S,
                },
            )
        },
        spell(
            id("mend"),
            "Mend",
            Friendly,
            (40, S * 3 / 2, 3 * S, 12_000),
            normal,
            SpellEffect::Heal {
                amount: 30,
                scale: None,
            },
        ),
        // A weapon blow: once by its Physical damage, now by its `weapon`
        // tag (ADR 0099).
        Spell {
            weapon: true,
            ..spell(
                id("haft_strike"),
                "Haft Strike",
                Enemy,
                (5, 0, 0, 5_000),
                normal,
                damage(12, DamageCategory::Physical),
            )
        },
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
                filter: crate::spells::DamageFilter::default(),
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
                filter: crate::spells::DamageFilter::default(),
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
                filter: crate::spells::DamageFilter::default(),
            },
        ),
    ];
    // Each debuff's dispel type (ADR 0105), as the fixture names it.
    let dispels = [
        ("blight", DispelType::Poison),
        ("clout", DispelType::Undispellable),
        ("slumber", DispelType::Magic),
        ("dread", DispelType::Magic),
        ("hush", DispelType::Magic),
        ("thornbind", DispelType::Magic),
        ("wrench", DispelType::Undispellable),
        ("hobble", DispelType::Undispellable),
        ("mark_of_ruin", DispelType::Curse),
        // Buffs (ADR 0105): `Magic` or `None`.
        ("wellspring", DispelType::Magic),
        ("quicken", DispelType::Magic),
        ("fervor", DispelType::Magic),
        ("bulwark", DispelType::Magic),
    ];
    let expected: Vec<Spell> = expected
        .into_iter()
        .map(|spell| {
            let dispel = dispels
                .iter()
                .find(|(key, _)| id(key) == spell.id)
                .map(|&(_, kind)| kind);
            Spell {
                dispel,
                // One effect each, of the ability's type.
                dispels: vec![dispel; spell.leaves().len()],
                // Each ability's school (ADR 0107), as the fixture names it.
                school: data.school_of(spell.id),
                // Every effect in its ability's school; none scales by a
                // finisher (ADR 0108).
                leaf_rules: vec![
                    crate::spells::LeafRules {
                        school: data.school_of(spell.id),
                        weapon: spell.weapon,
                        per_spent: 0,
                        steps: [(0, 0); crate::data::MAX_SPENT_STEPS],
                        non_lethal: false,
                        leech_percent: 0,
                    };
                    spell.leaves().len()
                ],
                ..spell
            }
        })
        .collect();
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
        assert_eq!(data.owner(id).unwrap().id, class, "{id:?}");
    }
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
    let arena = ArenaKit::from_data(data);
    let kit = arena.class(Class::PlagueDoctor);
    let pool = kit.max_health;
    assert_eq!(pool, 30_000);
    let spell = |key: &str| &arena.spells[data.spell_id(key).unwrap().index()];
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
        [(Resource::Mana, 100, 100), (Resource::Toxicity, 100, 0)]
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
    assert_eq!(kit.class(Class::PlagueDoctor).max_health, MAX_AMOUNT);
    assert_eq!(kit.class(Class::PlagueDoctor).resources[0].max, MAX_AMOUNT);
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

/// The fixture with one edit to each of its class files (`None` keeps it).
fn load_edited(
    pd: Option<(&str, &str)>,
    test: Option<(&str, &str)>,
) -> Result<CombatData, Vec<String>> {
    let pd = pd.map_or_else(
        || FIXTURE_CLASSES[PD].to_owned(),
        |(from, to)| edit(FIXTURE_CLASSES[PD], from, to),
    );
    let test = test.map_or_else(
        || FIXTURE_CLASSES[TEST].to_owned(),
        |(from, to)| edit(FIXTURE_CLASSES[TEST], from, to),
    );
    load(FIXTURE_COMBAT, [&pd, &test])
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

/// Slice 1.1 (ADR 0098): a gated two-branch ability, a count-scaled one, a
/// conditional heal and passives, appended to the fixture's test class.
const MECHANICS: &str = r#"
[[abilities]]
id = "verdict"
name = "Verdict"
target_type = "Enemy"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 12_000
cast_while_moving = true
school = "Alchemy"
dispel = "Magic"
conditions = [{ type = "Any", conditions = [{ type = "TargetHealthAbove", percent = 80 }, { type = "TargetHealthBelow", percent = 20 }] }]

[[abilities.effects]]
type = "Conditional"
condition = { type = "TargetHealthAbove", percent = 80 }
then = [{ type = "Damage", amount = 16, categories = ["Shadow"] }]
else = [{ type = "Damage", amount = 22, categories = ["Shadow"] }, { type = "ApplyCC", category = "Root", duration_ms = 1_000 }]

[[abilities]]
id = "mercy"
name = "Mercy"
target_type = "Enemy"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 12_000
cast_while_moving = true
school = "Alchemy"
effects = [{ type = "Damage", amount = 14, categories = ["Poison"], scale = { per_aura = 3, auras = ["blight", "hobble"], max = 19 } }]

[[abilities]]
id = "tend"
name = "Tend"
target_type = "Friendly"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 12_000
cast_while_moving = true
school = "Alchemy"

[[abilities.effects]]
type = "Conditional"
condition = { type = "TargetHasAura", ability = "wellspring", own = true }
then = [{ type = "Heal", amount = 8, scale = { per_aura = 2, auras = ["wellspring"], max = 10 } }]

[[passives]]
id = "keen"
name = "Keen"
effects = [
  { type = "SpellDamage", ability = "verdict", percent = 10 },
  { type = "CategoryDamage", category = "Poison", percent = 5 },
  { type = "CastWhileMoving", ability = "slumber" },
  { type = "GlobalCooldown", percent = 50 },
]
"#;

fn mechanics_texts() -> [String; 2] {
    [
        FIXTURE_CLASSES[PD].to_owned(),
        format!("{}{MECHANICS}", FIXTURE_CLASSES[TEST]),
    ]
}

fn load_mechanics() -> Result<CombatData, Vec<String>> {
    let [pd, test] = mechanics_texts();
    load(FIXTURE_COMBAT, [&pd, &test])
}

/// The mechanics fixture with one edit to its test class.
fn with_mechanics(from: &str, to: &str) -> Vec<String> {
    let [pd, test] = mechanics_texts();
    load(FIXTURE_COMBAT, [&pd, &edit(&test, from, to)]).expect_err("the edit must be rejected")
}

#[test]
fn conditions_scales_and_passives_load_into_the_rules() {
    use crate::spells::{AmountScale, Control, DamageCategory, SpellCondition};
    let data: &'static CombatData =
        Box::leak(Box::new(load_mechanics().expect("the mechanics load")));
    let kit = ArenaKit::from_data(data);
    let id = |key: &str| data.spell_id(key).unwrap();
    let verdict = &kit.spells[id("verdict").index()];
    assert_eq!(
        verdict.conditions,
        [SpellCondition::Any(vec![
            SpellCondition::TargetHealthAbove(80),
            SpellCondition::TargetHealthBelow(20),
        ])]
    );
    let damage = |amount| SpellEffect::Damage {
        amount,
        categories: vec![DamageCategory::Shadow],
        scale: None,
    };
    assert_eq!(
        verdict.effects,
        [SpellEffect::Conditional {
            condition: SpellCondition::TargetHealthAbove(80),
            effects: vec![damage(16)],
            otherwise: vec![
                damage(22),
                SpellEffect::CrowdControl {
                    control: Control::Root,
                    duration_ticks: 30,
                    after_move: false,
                    rules: data.rules().controls.default_rules(Control::Root),
                }
            ],
        }]
    );
    // Auras number the leaves: the root is the third.
    assert_eq!(verdict.leaves().len(), 3);
    assert!(verdict.applies_control(Control::Root));
    let mercy = &kit.spells[id("mercy").index()];
    let scale = AmountScale {
        per_aura: 3,
        auras: vec![id("blight"), id("hobble")],
        max: 19,
    };
    assert_eq!(
        mercy.effects,
        [SpellEffect::Damage {
            amount: 14,
            categories: vec![DamageCategory::Poison],
            scale: Some(scale.clone()),
        }]
    );
    assert_eq!(
        [0, 1, 2].map(|count| scale.amount(14, count)),
        [14, 17, 19],
        "capped at max"
    );
    let tend = &kit.spells[id("tend").index()];
    assert!(matches!(
        &tend.effects[0],
        SpellEffect::Conditional { condition: SpellCondition::TargetHasAura { own: true, .. }, otherwise, .. }
            if otherwise.is_empty()
    ));
    // Tooltip totals count the larger branch and a scale's cap.
    let spell = |name: &str| &kit.spells[id(name).index()];
    assert_eq!(spell("verdict").damage(), 22);
    assert_eq!(spell("verdict").power(), 22);
    assert_eq!(spell("mercy").damage(), 19);
    assert_eq!(spell("tend").heal(), 10);
    assert_eq!(spell("tend").damage(), 0);
    // Passives: the included PlagueDoctor has none, the test class its own.
    let passives = &kit.class(Class::Test).passives;
    assert_eq!(
        passives.damage_bonus_percent(id("verdict"), &[DamageCategory::Shadow]),
        10
    );
    assert_eq!(
        passives.damage_bonus_percent(id("mercy"), &[DamageCategory::Poison]),
        5
    );
    assert_eq!(
        passives.damage(id("verdict"), &[DamageCategory::Shadow], 200),
        220
    );
    assert_eq!(
        passives.damage(id("pulse"), &[DamageCategory::Shadow], 200),
        200
    );
    assert!(passives.casts_while_moving(id("slumber")));
    assert!(!passives.casts_while_moving(id("dread")));
    assert_eq!(passives.gcd_percent(), 50);
    assert_eq!(kit.class(Class::PlagueDoctor).passives.gcd_percent(), 100);
}

#[test]
fn bad_conditions_scales_and_passives_are_rejected() {
    let at = |ability: &str| format!("ability `{ability}`");
    let seven_damages = format!(
        "then = [{}]",
        ["{ type = \"Damage\", amount = 1, categories = [\"Shadow\"] }"; 7].join(", ")
    );
    let cases: &[(&str, &str, &[&str])] = &[
        (
            "percent = 80 }, { type = \"TargetHealthBelow\", percent = 20 }",
            "percent = 100 }, { type = \"TargetHealthBelow\", percent = 20 }",
            &["condition 1.1", "`percent` is 100, must be 1 to 99"],
        ),
        (
            "conditions = [{ type = \"Any\", conditions = [{ type = \"TargetHealthAbove\", percent = 80 }, { type = \"TargetHealthBelow\", percent = 20 }] }]",
            "conditions = [{ type = \"All\", conditions = [] }]",
            &["condition 1", "`conditions` is empty"],
        ),
        (
            "then = [{ type = \"Damage\", amount = 16, categories = [\"Shadow\"] }]",
            "then = []",
            &["`then` is empty"],
        ),
        (
            "then = [{ type = \"Damage\", amount = 16, categories = [\"Shadow\"] }]",
            "then = [{ type = \"Interrupt\", lockout_ms = 1_000 }]",
            &["`then` effect 1", "cannot be conditional"],
        ),
        (
            "then = [{ type = \"Damage\", amount = 16, categories = [\"Shadow\"] }]",
            "then = [{ type = \"Heal\", amount = 16 }]",
            &["`then` effect 1", "Heal cannot target an `Enemy`"],
        ),
        (
            "then = [{ type = \"Damage\", amount = 16, categories = [\"Shadow\"] }]",
            &seven_damages,
            &["`effects` lists 9, at most 8"],
        ),
        (
            "ability = \"wellspring\", own = true }",
            "ability = \"no_such\", own = true }",
            &["`ability` names `no_such`, which no class file defines"],
        ),
        (
            "ability = \"wellspring\", own = true }",
            "ability = \"pulse\", own = true }",
            &["`ability` names `pulse`, which leaves no aura"],
        ),
        (
            "auras = [\"blight\", \"hobble\"], max = 19",
            "auras = [\"blight\", \"blight\"], max = 19",
            &["`scale`", "`auras` names `blight` twice"],
        ),
        (
            "auras = [\"blight\", \"hobble\"], max = 19",
            "auras = [], max = 19",
            &["`scale`", "`auras` is empty"],
        ),
        (
            "auras = [\"blight\", \"hobble\"], max = 19",
            "auras = [\"blight\", \"hobble\"], max = 13",
            &["`scale`", "`max` is 13, must be 14 to"],
        ),
        (
            "per_aura = 3",
            "per_aura = 0",
            &["`scale`", "`per_aura` is 0"],
        ),
        (
            "{ type = \"CastWhileMoving\", ability = \"slumber\" }",
            "{ type = \"CastWhileMoving\", ability = \"no_such\" }",
            &["passive `keen`", "`no_such` is not in class `test`'s kit"],
        ),
        (
            "ability = \"verdict\", percent = 10 }",
            "ability = \"verdict\", percent = 0 }",
            &["passive `keen`", "`percent` is 0"],
        ),
        (
            "{ type = \"GlobalCooldown\", percent = 50 }",
            "{ type = \"GlobalCooldown\", percent = 100 }",
            &["passive `keen`", "`percent` 100 changes nothing"],
        ),
        (
            "{ type = \"GlobalCooldown\", percent = 50 },\n]",
            "{ type = \"GlobalCooldown\", percent = 50 },\n]\n\n[[passives]]\nid = \"keen\"\nname = \"Again\"\neffects = [{ type = \"GlobalCooldown\", percent = 60 }]",
            &["`id` is defined twice"],
        ),
        (
            "{ type = \"GlobalCooldown\", percent = 50 },\n]",
            "{ type = \"GlobalCooldown\", percent = 50 },\n]\n\n[[passives]]\nid = \"quick\"\nname = \"Quick\"\neffects = [{ type = \"GlobalCooldown\", percent = 60 }]",
            &["2 `GlobalCooldown` passives"],
        ),
    ];
    for &(from, to, parts) in cases {
        let mut expected = vec![FIXTURE_PATHS[TEST]];
        expected.extend_from_slice(parts);
        assert_error(&with_mechanics(from, to), &expected);
    }
    // A Conditional inside a Conditional.
    assert_error(
        &with_mechanics(
            "else = [{ type = \"Damage\", amount = 22, categories = [\"Shadow\"] }, ",
            "else = [{ type = \"Conditional\", condition = { type = \"TargetStunned\" }, then = [{ type = \"Damage\", amount = 1, categories = [\"Shadow\"] }] }, ",
        ),
        &[&at("verdict"), "cannot hold another"],
    );
    // An unknown condition type is a parse error.
    assert_error(
        &with_mechanics(
            "condition = { type = \"TargetHealthAbove\", percent = 80 }",
            "condition = { type = \"TargetIsBehind\" }",
        ),
        &[FIXTURE_PATHS[TEST], "TargetIsBehind"],
    );
}

/// `Any` and `All` nest three levels deep, with plain conditions at the
/// fourth (`MAX_CONDITION_DEPTH`); a fourth `Any` is refused. A passive's
/// percent above `max_damage_percent` is refused.
#[test]
fn condition_depth_and_passive_percent_limits_are_checked() {
    let gate = "conditions = [{ type = \"Any\", conditions = [{ type = \"TargetHealthAbove\", percent = 80 }, { type = \"TargetHealthBelow\", percent = 20 }] }]";
    let nest = |levels: usize| {
        let mut condition = "{ type = \"TargetStunned\" }".to_owned();
        for _ in 0..levels {
            condition = format!("{{ type = \"Any\", conditions = [{condition}] }}");
        }
        format!("conditions = [{condition}]")
    };
    let [pd, test] = mechanics_texts();
    load(FIXTURE_COMBAT, [&pd, &edit(&test, gate, &nest(3))]).expect("three levels of `Any` load");
    assert_error(
        &with_mechanics(gate, &nest(4)),
        &[
            FIXTURE_PATHS[TEST],
            "condition 1.1.1.1",
            "`Any` and `All` nest more than 3 levels deep",
        ],
    );
    // The fixture's `max_damage_percent` is 200.
    assert_error(
        &with_mechanics(
            "ability = \"verdict\", percent = 10 }",
            "ability = \"verdict\", percent = 201 }",
        ),
        &["passive `keen`", "`percent` is 201"],
    );
    let [pd, test] = mechanics_texts();
    load(
        FIXTURE_COMBAT,
        [
            &pd,
            &edit(
                &test,
                "ability = \"verdict\", percent = 10 }",
                "ability = \"verdict\", percent = 200 }",
            ),
        ],
    )
    .expect("the largest passive percent loads");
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

/// An ability for the fixture's test class (`target_type`, `cooldown_ms`,
/// `effects` and `area` as TOML values; `area` may be empty), ADR 0100.
fn area_ability(target: &str, cooldown_ms: u32, effects: &str, area: &str) -> String {
    let range = if target == "Self" { 0 } else { 20_000 };
    // An interrupt is always off the global cooldown.
    let gcd = if effects.contains("Interrupt") {
        "Off"
    } else {
        "Normal"
    };
    // Off the global cooldown an instant needs a cooldown of its own.
    let cooldown_ms = if gcd == "Off" && cooldown_ms == 0 {
        6_000
    } else {
        cooldown_ms
    };
    let area = if area.is_empty() {
        String::new()
    } else {
        format!("area = {area}\n")
    };
    format!(
        "\n[[abilities]]\nid = \"area_probe\"\nname = \"Area Probe\"\ntarget_type = \"{target}\"\nresource = \"None\"\nresource_cost = 0\ncast_time_ms = 0\ncooldown_ms = {cooldown_ms}\ngcd = \"{gcd}\"\nrange_mm = {range}\ncast_while_moving = true\nschool = \"Alchemy\"\ndispel = \"Magic\"\neffects = {effects}\n{area}"
    )
}

/// The fixture with `ability` added to the end of its test class.
fn with_ability(ability: &str) -> Result<CombatData, Vec<String>> {
    let test = format!("{}{ability}", FIXTURE_CLASSES[TEST]);
    load(FIXTURE_COMBAT, [FIXTURE_CLASSES[PD], &test])
}

const AREA_DAMAGE: &str = r#"[{ type = "Damage", amount = 10, categories = ["Shadow"] }]"#;
const AREA_STUN: &str = r#"[{ type = "ApplyCC", category = "Stun", duration_ms = 2_000 }]"#;
const AREA_HEAL: &str = r#"[{ type = "Heal", amount = 10 }]"#;

/// Every shape reads into the rules' area (ADR 0100): the circle around
/// the caster or the target, the cone with its half angle in binary units,
/// the line, the chain; the side, cap, order and filters as written.
#[test]
fn area_shapes_read_into_the_rules_area() {
    use crate::area::{Aim, Area, Centre, Order, Shape, Side};
    let cases = [
        (
            "Self",
            AREA_STUN,
            r#"{ shape = { type = "AroundCaster", radius_mm = 6_000 }, affects = "Enemies", max_targets = 3 }"#,
            Shape::Circle {
                centre: Centre::Caster,
                radius: 6_000,
            },
        ),
        (
            "Enemy",
            AREA_STUN,
            r#"{ shape = { type = "AroundTarget", radius_mm = 3_000 }, affects = "Enemies", max_targets = 2 }"#,
            Shape::Circle {
                centre: Centre::Target,
                radius: 3_000,
            },
        ),
        (
            "Self",
            AREA_STUN,
            r#"{ shape = { type = "Cone", radius_mm = 4_000, angle_degrees = 120, aim = "Facing" }, affects = "Enemies", max_targets = 3 }"#,
            Shape::Cone {
                radius: 4_000,
                half_angle: 10_923,
                aim: Aim::Facing,
            },
        ),
        (
            "Enemy",
            AREA_STUN,
            r#"{ shape = { type = "Line", length_mm = 18_000, width_mm = 4_000, aim = "Target" }, affects = "Enemies", max_targets = 1 }"#,
            Shape::Line {
                length: 18_000,
                width: 4_000,
                aim: Aim::Target,
            },
        ),
        (
            "Enemy",
            AREA_STUN,
            r#"{ shape = { type = "Chain", jump_radius_mm = 8_000 }, affects = "Enemies", max_targets = 3 }"#,
            Shape::Chain { jump_radius: 8_000 },
        ),
    ];
    for (target, effects, area, shape) in cases {
        let data = with_ability(&area_ability(target, 0, effects, area)).unwrap();
        let data: &'static CombatData = Box::leak(Box::new(data));
        let kit = ArenaKit::from_data(data);
        let probe = data.spell_id("area_probe").unwrap();
        let spell = &kit.spells[probe.index()];
        let max_targets = data.ability(probe).area.as_ref().unwrap().max_targets as u8;
        assert_eq!(
            spell.area,
            Some(Area {
                shape,
                affects: Side::Enemies,
                max_targets,
                order: Order::Nearest,
                filters: Vec::new(),
                delay_ticks: 0,
                warn_ticks: 0,
                zone: None,
            }),
            "{area}"
        );
    }
    // Lowest health first and a filter on the caster's own aura.
    let data = with_ability(&area_ability(
        "Self",
        0,
        AREA_HEAL,
        r#"{ shape = { type = "AroundCaster", radius_mm = 12_000 }, affects = "Allies", max_targets = 1, order = "LowestHealth", filters = [{ type = "TargetHasAura", ability = "wellspring", own = true }] }"#,
    ))
    .unwrap();
    let data: &'static CombatData = Box::leak(Box::new(data));
    let kit = ArenaKit::from_data(data);
    let spell = &kit.spells[data.spell_id("area_probe").unwrap().index()];
    let area = spell.area.as_ref().unwrap();
    assert_eq!(
        (area.affects, area.order),
        (Side::Allies, Order::LowestHealth)
    );
    assert_eq!(
        area.filters,
        [crate::spells::SpellCondition::TargetHasAura {
            spell: data.spell_id("wellspring").unwrap(),
            own: true,
        }]
    );
    // Abilities without an area stay single target.
    assert!(
        fixture_kit()
            .spells
            .iter()
            .all(|spell| spell.area.is_none())
    );
}

/// Target caps (TEMPLATE.md "Area effects"): area damage, area crowd
/// control (a slow of enemies counts) and area heals stop at their global
/// caps; an area doing none of these only at the roster size.
#[test]
fn area_caps_bound_max_targets_by_what_the_ability_does() {
    let around = |affects: &str, max: u32| {
        format!(
            r#"{{ shape = {{ type = "AroundCaster", radius_mm = 6_000 }}, affects = "{affects}", max_targets = {max} }}"#
        )
    };
    let over = [
        (AREA_DAMAGE, "Enemies", "`area_caps.damage`"),
        (AREA_STUN, "Enemies", "`area_caps.crowd_control`"),
        (
            r#"[{ type = "MovementSpeed", percent = -50, duration_ms = 4_000 }]"#,
            "Enemies",
            "`area_caps.crowd_control`",
        ),
        (AREA_HEAL, "Allies", "`area_caps.heal`"),
    ];
    for (effects, affects, cap) in over {
        // At the cap it loads; one more is refused, naming the cap.
        with_ability(&area_ability("Self", 15_000, effects, &around(affects, 3))).unwrap();
        let errors = with_ability(&area_ability("Self", 15_000, effects, &around(affects, 4)))
            .expect_err("over the cap");
        assert_error(
            &errors,
            &[
                "ability `area_probe` `area`",
                "`max_targets` is 4, must be 1 to 3",
                cap,
            ],
        );
    }
    // A cap of 0 is refused too.
    assert_error(
        &with_ability(&area_ability(
            "Self",
            15_000,
            AREA_STUN,
            &around("Enemies", 0),
        ))
        .expect_err("no targets"),
        &["`max_targets` is 0"],
    );
    // A buff for allies is not capped by the area caps, only the roster.
    let buff = r#"[{ type = "DamageDone", percent = 10, duration_ms = 4_000 }]"#;
    with_ability(&area_ability("Self", 0, buff, &around("Both", 6))).unwrap();
    assert_error(
        &with_ability(&area_ability("Self", 0, buff, &around("Allies", 65)))
            .expect_err("over the roster"),
        &["`max_targets` is 65, must be 1 to 64 (the roster size)"],
    );
    // The caps come from the rules file.
    let errors = load(
        &edit(FIXTURE_COMBAT, "crowd_control = 3", "crowd_control = 2"),
        [
            FIXTURE_CLASSES[PD],
            &format!(
                "{}{}",
                FIXTURE_CLASSES[TEST],
                area_ability("Self", 0, AREA_STUN, &around("Enemies", 3))
            ),
        ],
    )
    .expect_err("over the edited cap");
    assert_error(&errors, &["must be 1 to 2", "`area_caps.crowd_control`"]);
}

/// No spammable area damage: an ability that damages more than one enemy
/// needs `area_caps.min_damage_cooldown_ms`; one that damages a single
/// unit (a line hitting only the first) does not.
#[test]
fn area_damage_needs_the_minimum_cooldown() {
    let area = |max: u32| {
        format!(
            r#"{{ shape = {{ type = "Line", length_mm = 10_000, width_mm = 2_000, aim = "Facing" }}, affects = "Enemies", max_targets = {max} }}"#
        )
    };
    assert_error(
        &with_ability(&area_ability("Self", 14_900, AREA_DAMAGE, &area(2))).expect_err("spammable"),
        &[
            "ability `area_probe` `area`",
            "area damage needs `cooldown_ms` of at least 15000",
            "not 14900",
        ],
    );
    let dot = r#"[{ type = "DamageOverTime", amount = 5, duration_ms = 6_000, tick_interval_ms = 1_000, categories = ["Poison"] }]"#;
    assert_error(
        &with_ability(&area_ability("Self", 0, dot, &area(3))).expect_err("spammable"),
        &["area damage needs `cooldown_ms`"],
    );
    with_ability(&area_ability("Self", 15_000, AREA_DAMAGE, &area(3))).unwrap();
    with_ability(&area_ability("Self", 0, AREA_DAMAGE, &area(1))).unwrap();
    // Area crowd control without damage has no such floor.
    with_ability(&area_ability("Self", 0, AREA_STUN, &area(3))).unwrap();
    // The floor is data, in whole ticks.
    let errors = load(
        &edit(
            FIXTURE_COMBAT,
            "min_damage_cooldown_ms = 15_000",
            "min_damage_cooldown_ms = 15_050",
        ),
        FIXTURE_CLASSES,
    )
    .expect_err("not whole ticks");
    assert_error(
        &errors,
        &[COMBAT.path, "`area_caps.min_damage_cooldown_ms`", "whole"],
    );
}

/// Shapes check their sizes and what they need: a target for shapes placed
/// on it or aimed at it, a chain on its target's side, nearest first.
#[test]
fn area_shapes_are_checked() {
    let cases = [
        (
            "Self",
            r#"{ shape = { type = "AroundCaster", radius_mm = 0 }, affects = "Enemies", max_targets = 3 }"#,
            "`shape.radius_mm` is 0",
        ),
        (
            "Enemy",
            r#"{ shape = { type = "AroundTarget", radius_mm = 65_536 }, affects = "Enemies", max_targets = 3 }"#,
            "`shape.radius_mm` is 65536",
        ),
        (
            "Self",
            r#"{ shape = { type = "Cone", radius_mm = 4_000, angle_degrees = 0, aim = "Facing" }, affects = "Enemies", max_targets = 3 }"#,
            "`shape.angle_degrees` is 0, must be 1 to 180",
        ),
        (
            "Self",
            r#"{ shape = { type = "Cone", radius_mm = 4_000, angle_degrees = 181, aim = "Facing" }, affects = "Enemies", max_targets = 3 }"#,
            "`shape.angle_degrees` is 181",
        ),
        (
            "Self",
            r#"{ shape = { type = "Line", length_mm = 4_000, width_mm = 0, aim = "Facing" }, affects = "Enemies", max_targets = 3 }"#,
            "`shape.width_mm` is 0",
        ),
        (
            "Self",
            r#"{ shape = { type = "Chain", jump_radius_mm = 0 }, affects = "Enemies", max_targets = 3 }"#,
            "`shape.jump_radius_mm` is 0",
        ),
        (
            "Self",
            r#"{ shape = { type = "AroundTarget", radius_mm = 3_000 }, affects = "Enemies", max_targets = 3 }"#,
            "`AroundTarget` needs a target",
        ),
        (
            "Self",
            r#"{ shape = { type = "Cone", radius_mm = 4_000, angle_degrees = 90, aim = "Target" }, affects = "Enemies", max_targets = 3 }"#,
            "`aim = \"Target\"` needs a target",
        ),
        (
            "Self",
            r#"{ shape = { type = "Line", length_mm = 4_000, width_mm = 1_000, aim = "Target" }, affects = "Enemies", max_targets = 3 }"#,
            "`aim = \"Target\"` needs a target",
        ),
        (
            "Self",
            r#"{ shape = { type = "Chain", jump_radius_mm = 8_000 }, affects = "Enemies", max_targets = 3 }"#,
            "`Chain` needs a target",
        ),
        (
            "Friendly",
            r#"{ shape = { type = "Chain", jump_radius_mm = 8_000 }, affects = "Enemies", max_targets = 3 }"#,
            "a `Chain` starts at its target, so `affects` must be `Allies`",
        ),
        (
            "Enemy",
            r#"{ shape = { type = "Chain", jump_radius_mm = 8_000 }, affects = "Enemies", max_targets = 3, order = "LowestHealth" }"#,
            "`order` must be `Nearest`",
        ),
    ];
    for (target, area, message) in cases {
        let effects = if target == "Friendly" {
            r#"[{ type = "MovementSpeed", percent = 40, duration_ms = 4_000 }]"#
        } else {
            AREA_STUN
        };
        let errors = with_ability(&area_ability(target, 0, effects, area)).expect_err(area);
        assert_error(&errors, &["ability `area_probe` `area`", message]);
    }
    // Unknown fields and shapes are refused by the parser.
    for area in [
        r#"{ shape = { type = "AroundCaster", radius_mm = 6_000 }, affects = "Enemies", max_targets = 3, cleave = true }"#,
        r#"{ shape = { type = "AroundCaster", radius = 6_000 }, affects = "Enemies", max_targets = 3 }"#,
        r#"{ shape = { type = "Ring", radius_mm = 6_000 }, affects = "Enemies", max_targets = 3 }"#,
        r#"{ shape = { type = "AroundCaster", radius_mm = 6_000 }, affects = "Foes", max_targets = 3 }"#,
        r#"{ shape = { type = "AroundCaster", radius_mm = 6_000 }, affects = "Enemies" }"#,
    ] {
        assert_error(
            &with_ability(&area_ability("Self", 0, AREA_STUN, area)).expect_err(area),
            &[FIXTURE_PATHS[TEST]],
        );
    }
}

/// With an area the effects reach the units it picks, so its side, not the
/// target type, decides what may harm or heal (ADR 0100); a filter names
/// abilities that leave auras, like every condition.
#[test]
fn area_sides_and_filters_are_checked() {
    let around = |affects: &str| {
        format!(
            r#"{{ shape = {{ type = "AroundCaster", radius_mm = 6_000 }}, affects = "{affects}", max_targets = 3 }}"#
        )
    };
    // A `Self` ability may stun the enemies around the caster.
    with_ability(&area_ability("Self", 0, AREA_STUN, &around("Enemies"))).unwrap();
    // But harm only enemies and heal only allies.
    for (effects, affects, message) in [
        (
            AREA_STUN,
            "Allies",
            "ApplyCC needs `area.affects = \"Enemies\"`",
        ),
        (
            AREA_DAMAGE,
            "Both",
            "Damage needs `area.affects = \"Enemies\"`",
        ),
        (
            AREA_HEAL,
            "Enemies",
            "Heal needs `area.affects = \"Allies\"`",
        ),
        (AREA_HEAL, "Both", "Heal needs `area.affects = \"Allies\"`"),
    ] {
        let errors = with_ability(&area_ability("Self", 15_000, effects, &around(affects)))
            .expect_err(message);
        assert_error(&errors, &["ability `area_probe` effect 1", message]);
    }
    // Filters are conditions on each unit.
    let filtered = |filter: &str| {
        format!(
            r#"{{ shape = {{ type = "AroundCaster", radius_mm = 6_000 }}, affects = "Enemies", max_targets = 3, filters = [{filter}] }}"#
        )
    };
    with_ability(&area_ability(
        "Self",
        0,
        AREA_STUN,
        &filtered(r#"{ type = "TargetHasAura", ability = "blight", own = true }"#),
    ))
    .unwrap();
    for (filter, message) in [
        (
            r#"{ type = "TargetHasAura", ability = "no_such" }"#,
            "names `no_such`, which no class file defines",
        ),
        (
            r#"{ type = "TargetHasAura", ability = "haft_strike" }"#,
            "names `haft_strike`, which leaves no aura",
        ),
        (
            r#"{ type = "TargetHealthBelow", percent = 0 }"#,
            "`area` filter 1: `percent` is 0",
        ),
        (
            r#"{ type = "Any", conditions = [] }"#,
            "`conditions` is empty",
        ),
    ] {
        let errors =
            with_ability(&area_ability("Self", 0, AREA_STUN, &filtered(filter))).expect_err(filter);
        assert_error(&errors, &["ability `area_probe`", message]);
    }
}

/// "Friendly (not self)" (M12) reads as its own target type and is
/// helpful like `Friendly`: it may heal, never harm, and needs a range.
#[test]
fn friendly_not_self_is_a_helpful_target_type() {
    let data = with_ability(&area_ability("FriendlyNotSelf", 0, AREA_HEAL, "")).unwrap();
    let data: &'static CombatData = Box::leak(Box::new(data));
    let probe = data.spell_id("area_probe").unwrap();
    assert_eq!(data.ability(probe).target_type, TargetType::FriendlyNotSelf);
    assert_eq!(
        ArenaKit::from_data(data).spells[probe.index()].target,
        SpellTarget::FriendlyNotSelf
    );
    assert_error(
        &with_ability(&area_ability("FriendlyNotSelf", 0, AREA_DAMAGE, "")).expect_err("harmful"),
        &[
            "ability `area_probe` effect 1",
            "Damage needs `target_type = \"Enemy\"`",
        ],
    );
    let no_range = area_ability("FriendlyNotSelf", 0, AREA_HEAL, "")
        .replace("range_mm = 20000", "range_mm = 0");
    assert_error(
        &with_ability(&no_range).expect_err("no range"),
        &["ability `area_probe`", "`range_mm` is 0"],
    );
}

/// In an area, slows, less damage done and more damage taken are harmful:
/// they reach enemies only; their opposites may reach allies or everyone;
/// an interrupt and a slow count as crowd control for the cap (ADR 0100).
#[test]
fn area_debuffs_reach_enemies_and_interrupts_count_as_control() {
    let around = |affects: &str, max: u32| {
        format!(
            r#"{{ shape = {{ type = "AroundCaster", radius_mm = 6_000 }}, affects = "{affects}", max_targets = {max} }}"#
        )
    };
    let slow = r#"[{ type = "MovementSpeed", percent = -50, duration_ms = 2_000 }]"#;
    let weaken = r#"[{ type = "DamageDone", percent = -20, duration_ms = 2_000 }]"#;
    let expose = r#"[{ type = "DamageTaken", percent = 10, duration_ms = 2_000 }]"#;
    let haste = r#"[{ type = "MovementSpeed", percent = 30, duration_ms = 2_000 }]"#;
    let empower = r#"[{ type = "DamageDone", percent = 20, duration_ms = 2_000 }]"#;
    let shield = r#"[{ type = "DamageTaken", percent = -20, duration_ms = 2_000 }]"#;
    for (effects, message) in [
        (
            slow,
            "A slow (negative `MovementSpeed`) needs `area.affects = \"Enemies\"`",
        ),
        (
            weaken,
            "Less damage done (negative `DamageDone`) needs `area.affects = \"Enemies\"`",
        ),
        (
            expose,
            "More damage taken (positive `DamageTaken`) needs `area.affects = \"Enemies\"`",
        ),
    ] {
        with_ability(&area_ability("Self", 0, effects, &around("Enemies", 3))).unwrap();
        for side in ["Allies", "Both"] {
            let errors = with_ability(&area_ability("Self", 0, effects, &around(side, 3)))
                .expect_err(message);
            assert_error(&errors, &["ability `area_probe` effect 1", message]);
        }
    }
    // Buffs may reach allies or everyone, capped by the roster alone.
    for effects in [haste, empower, shield] {
        for side in ["Allies", "Both"] {
            with_ability(&area_ability("Self", 0, effects, &around(side, 10))).unwrap();
        }
    }
    // Without an area a single-target debuff keeps its target type.
    with_ability(&area_ability("Friendly", 0, slow, "")).unwrap();
    // An interrupt and a slow are capped as crowd control.
    let interrupt = r#"[{ type = "Interrupt", lockout_ms = 2_000 }]"#;
    for effects in [interrupt, slow] {
        with_ability(&area_ability("Self", 0, effects, &around("Enemies", 3))).unwrap();
        let errors = with_ability(&area_ability("Self", 0, effects, &around("Enemies", 4)))
            .expect_err("over the control cap");
        assert_error(
            &errors,
            &["`max_targets` is 4, must be 1 to 3 (`area_caps.crowd_control`)"],
        );
    }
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

/// Ground targets (ADR 0101): a `Ground` ability reads as a ground spell
/// whose `AtPoint` area is a circle at the cast's point; it needs that
/// area and no other shape, `AtPoint` is only for it, and its cast gates
/// cannot test a target it does not have (its filters test each unit).
#[test]
fn ground_targets_read_and_are_checked() {
    use crate::area::{Centre, Shape};
    let at_point = |radius: u32, affects: &str| {
        format!(
            r#"{{ shape = {{ type = "AtPoint", radius_mm = {radius} }}, affects = "{affects}", max_targets = 3 }}"#
        )
    };
    let data = with_ability(&area_ability(
        "Ground",
        15_000,
        AREA_DAMAGE,
        &at_point(5_000, "Enemies"),
    ))
    .unwrap();
    let data: &'static CombatData = Box::leak(Box::new(data));
    let kit = ArenaKit::from_data(data);
    let spell = &kit.spells[data.spell_id("area_probe").unwrap().index()];
    assert_eq!(spell.target, SpellTarget::Ground);
    assert_eq!(spell.range, 20_000);
    assert_eq!(
        spell.area.as_ref().unwrap().shape,
        Shape::Circle {
            centre: Centre::Point,
            radius: 5_000,
        }
    );
    // A ground heal for allies and a filtered slow load too.
    for (effects, area) in [
        (AREA_HEAL, at_point(6_000, "Allies")),
        (
            r#"[{ type = "MovementSpeed", percent = -50, duration_ms = 4_000 }]"#,
            r#"{ shape = { type = "AtPoint", radius_mm = 5_000 }, affects = "Enemies", max_targets = 3, filters = [{ type = "TargetHasAura", ability = "blight", own = true }] }"#.to_owned(),
        ),
    ] {
        with_ability(&area_ability("Ground", 0, effects, &area)).expect(&area);
    }
    let errors = |target: &str, cooldown: u32, effects: &str, area: &str| {
        with_ability(&area_ability(target, cooldown, effects, area)).expect_err(area)
    };
    // No area, another shape, or `AtPoint` on a unit target.
    assert_error(
        &errors("Ground", 15_000, AREA_DAMAGE, ""),
        &[
            "`area_probe`",
            "a `Ground` ability needs an `area` with shape `AtPoint`",
        ],
    );
    for shape in [
        r#"{ type = "AroundCaster", radius_mm = 5_000 }"#,
        r#"{ type = "AroundTarget", radius_mm = 5_000 }"#,
        r#"{ type = "Cone", radius_mm = 5_000, angle_degrees = 90, aim = "Facing" }"#,
        r#"{ type = "Line", length_mm = 5_000, width_mm = 1_000, aim = "Target" }"#,
        r#"{ type = "Chain", jump_radius_mm = 5_000 }"#,
    ] {
        let area = format!(r#"{{ shape = {shape}, affects = "Enemies", max_targets = 3 }}"#);
        assert_error(
            &errors("Ground", 15_000, AREA_DAMAGE, &area),
            &[
                "`area_probe` `area`",
                "a `Ground` ability's shape is `AtPoint`",
            ],
        );
    }
    for target in ["Enemy", "Self", "Friendly"] {
        let affects = if target == "Enemy" {
            "Enemies"
        } else {
            "Allies"
        };
        let effects = if target == "Enemy" {
            AREA_DAMAGE
        } else {
            AREA_HEAL
        };
        assert_error(
            &errors(target, 15_000, effects, &at_point(5_000, affects)),
            &[
                "`area_probe` `area`",
                "`AtPoint` is only for `target_type = \"Ground\"`",
            ],
        );
    }
    // The circle's size, the caps, the side and the damage cooldown floor
    // hold as for every area.
    assert_error(
        &errors("Ground", 15_000, AREA_DAMAGE, &at_point(0, "Enemies")),
        &["`shape.radius_mm` is 0"],
    );
    assert_error(
        &errors("Ground", 0, AREA_DAMAGE, &at_point(5_000, "Enemies")),
        &["area damage needs `cooldown_ms` of at least"],
    );
    assert_error(
        &errors("Ground", 15_000, AREA_DAMAGE, &at_point(5_000, "Allies")),
        &["Damage needs `area.affects = \"Enemies\"`"],
    );
    assert_error(
        &errors(
            "Ground",
            15_000,
            AREA_DAMAGE,
            r#"{ shape = { type = "AtPoint", radius_mm = 5_000 }, affects = "Enemies", max_targets = 4 }"#,
        ),
        &["`max_targets` is 4"],
    );
    // A range like every targeted ability.
    let no_range = area_ability("Ground", 15_000, AREA_DAMAGE, &at_point(5_000, "Enemies"))
        .replace("range_mm = 20000", "range_mm = 0");
    assert_error(
        &with_ability(&no_range).expect_err("no range"),
        &["`area_probe`", "`range_mm` is 0"],
    );
    // Cast gates on the caster only; one on a target, even nested, is refused.
    let gated = |condition: &str| {
        area_ability("Ground", 15_000, AREA_DAMAGE, &at_point(5_000, "Enemies")).replace(
            "effects = ",
            &format!("conditions = [{condition}]\neffects = "),
        )
    };
    with_ability(&gated(r#"{ type = "CasterHasAura", ability = "blight" }"#)).unwrap();
    for condition in [
        r#"{ type = "TargetStunned" }"#,
        r#"{ type = "Any", conditions = [{ type = "CasterHasAura", ability = "blight" }, { type = "TargetHealthBelow", percent = 50 }] }"#,
    ] {
        assert_error(
            &with_ability(&gated(condition)).expect_err(condition),
            &["`area_probe`", "a `Ground` ability has no target to test"],
        );
    }
}

/// A telegraph and a zone read into the rules' area (ADR 0102): delay and
/// warning in ticks, the zone's duration, interval and slots, each rule's
/// side (the area's unless narrowed), and its effects numbered after the
/// ability's own among the spell's leaves.
#[test]
fn telegraphs_and_zones_read_into_the_rules_area() {
    use crate::area::Side;
    use crate::zones::{SlotOrder, Trigger};
    let area = r#"{ shape = { type = "AroundCaster", radius_mm = 6_000 }, affects = "Both", max_targets = 3, delay_ms = 1_000, warn_ms = 300, zone = { duration_ms = 4_000, interval_ms = 1_000, slots = "FirstIn", rules = [{ when = "Inside", affects = "Enemies", linger = true, effects = [{ type = "MovementSpeed", percent = -30, duration_ms = 1_000 }] }, { when = "Tick", affects = "Allies", effects = [{ type = "Heal", amount = 10 }] }, { when = "End", affects = "Enemies", effects = [{ type = "Damage", amount = 10, categories = ["Shadow"] }, { type = "ApplyCC", category = "Root", duration_ms = 1_000 }] }] } }"#;
    let data = with_ability(&area_ability(
        "Self",
        15_000,
        r#"[{ type = "MovementSpeed", percent = 20, duration_ms = 2_000 }]"#,
        area,
    ))
    .unwrap();
    let data: &'static CombatData = Box::leak(Box::new(data));
    let kit = ArenaKit::from_data(data);
    let probe = data.spell_id("area_probe").unwrap();
    let spell = &kit.spells[probe.index()];
    let area = spell.area.as_ref().unwrap();
    assert_eq!((area.delay_ticks, area.warn_ticks), (30, 9));
    assert!(area.lingers());
    let zone = area.zone.as_ref().unwrap();
    assert_eq!(
        (zone.duration_ticks, zone.interval_ticks, zone.slots),
        (120, 30, SlotOrder::FirstIn)
    );
    let rules: Vec<_> = zone
        .rules
        .iter()
        .map(|rule| {
            (
                rule.when,
                rule.affects,
                rule.linger,
                rule.first_leaf,
                rule.effects.len(),
            )
        })
        .collect();
    assert_eq!(
        rules,
        [
            (Trigger::Inside, Side::Enemies, true, 1, 1),
            (Trigger::Tick, Side::Allies, false, 2, 1),
            (Trigger::End, Side::Enemies, false, 3, 2),
        ]
    );
    // The leaves: the ability's own effect, then each rule's in order.
    assert_eq!(spell.leaves().len(), 5);
    assert_eq!(spell.zone_rules().count(), 3);
    assert!(data.ability(probe).lingers());
    // A zone may land without effects of its own.
    let quiet = r#"{ shape = { type = "AroundCaster", radius_mm = 6_000 }, affects = "Allies", max_targets = 3, zone = { duration_ms = 2_000, rules = [{ when = "Enter", effects = [{ type = "Heal", amount = 10 }] }] } }"#;
    assert!(with_ability(&area_ability("Self", 0, "[]", quiet)).is_ok());
    // Without a zone, an ability still needs effects.
    let plain = r#"{ shape = { type = "AroundCaster", radius_mm = 6_000 }, affects = "Allies", max_targets = 3, delay_ms = 500 }"#;
    assert_error(
        &with_ability(&area_ability("Self", 0, "[]", plain)).unwrap_err(),
        &["`effects` is empty"],
    );
}

/// The loader refuses telegraphs and zones the rules cannot play (ADR
/// 0102), and counts what a zone does toward the area caps and the area
/// damage cooldown.
#[test]
fn telegraphs_and_zones_are_checked() {
    let circle = r#"shape = { type = "AroundCaster", radius_mm = 6_000 }"#;
    let slow = r#"{ type = "MovementSpeed", percent = -30, duration_ms = 1_000 }"#;
    let hit = r#"{ type = "Damage", amount = 10, categories = ["Shadow"] }"#;
    let cases: Vec<(String, &str)> = vec![
        (
            format!(r#"{{ {circle}, affects = "Enemies", max_targets = 3, delay_ms = 1_010 }}"#),
            "`delay_ms` 1010 ms is not a whole number of ticks",
        ),
        (
            format!(r#"{{ {circle}, affects = "Enemies", max_targets = 3, delay_ms = 10_100 }}"#),
            "`delay_ms` is 10100, must be 1 to 10000",
        ),
        (
            format!(
                r#"{{ {circle}, affects = "Enemies", max_targets = 3, delay_ms = 500, warn_ms = 600 }}"#
            ),
            "`warn_ms` 600 is longer than `delay_ms` 500",
        ),
        (
            format!(r#"{{ {circle}, affects = "Enemies", max_targets = 3, warn_ms = 300 }}"#),
            "`warn_ms` 300 is longer than `delay_ms` 0",
        ),
        (
            format!(
                r#"{{ shape = {{ type = "Cone", radius_mm = 4_000, angle_degrees = 90, aim = "Facing" }}, affects = "Enemies", max_targets = 3, zone = {{ duration_ms = 1_000, rules = [{{ when = "Inside", effects = [{slow}] }}] }} }}"#
            ),
            "a zone is a circle",
        ),
        (
            format!(
                r#"{{ {circle}, affects = "Enemies", max_targets = 3, zone = {{ duration_ms = 0, rules = [{{ when = "Inside", effects = [{slow}] }}] }} }}"#
            ),
            "`duration_ms` must be above 0",
        ),
        (
            format!(
                r#"{{ {circle}, affects = "Enemies", max_targets = 3, zone = {{ duration_ms = 61_000, rules = [{{ when = "Inside", effects = [{slow}] }}] }} }}"#
            ),
            "`duration_ms` is 61000, must be 1 to 60000",
        ),
        (
            format!(
                r#"{{ {circle}, affects = "Enemies", max_targets = 3, zone = {{ duration_ms = 1_000, rules = [{{ when = "Tick", effects = [{slow}] }}] }} }}"#
            ),
            "`interval_ms` must be above 0",
        ),
        (
            format!(
                r#"{{ {circle}, affects = "Enemies", max_targets = 3, zone = {{ duration_ms = 1_000, interval_ms = 300, rules = [{{ when = "Tick", effects = [{slow}] }}] }} }}"#
            ),
            "`duration_ms` 1000 is not a whole number of `interval_ms` 300",
        ),
        (
            format!(
                r#"{{ {circle}, affects = "Enemies", max_targets = 3, zone = {{ duration_ms = 1_000, interval_ms = 500, rules = [{{ when = "Inside", effects = [{slow}] }}] }} }}"#
            ),
            "`interval_ms` is only for a zone with a `Tick` rule",
        ),
        (
            format!(
                r#"{{ {circle}, affects = "Enemies", max_targets = 3, zone = {{ duration_ms = 1_000, rules = [] }} }}"#
            ),
            "`rules` is empty",
        ),
        (
            format!(
                r#"{{ {circle}, affects = "Enemies", max_targets = 3, zone = {{ duration_ms = 1_000, rules = [{{ when = "Enter", effects = [] }}] }} }}"#
            ),
            "rule 1: `effects` is empty",
        ),
        (
            format!(
                r#"{{ {circle}, affects = "Enemies", max_targets = 3, zone = {{ duration_ms = 1_000, rules = [{{ when = "Enter", linger = true, effects = [{slow}] }}] }} }}"#
            ),
            "`linger` is only for an `Inside` rule",
        ),
        (
            format!(
                r#"{{ {circle}, affects = "Enemies", max_targets = 3, zone = {{ duration_ms = 1_000, rules = [{{ when = "Inside", effects = [{{ type = "ApplyCC", category = "Root", duration_ms = 1_000 }}] }}] }} }}"#
            ),
            "an `Inside` rule holds auras that modify",
        ),
        (
            format!(
                r#"{{ {circle}, affects = "Enemies", max_targets = 3, zone = {{ duration_ms = 1_000, rules = [{{ when = "Enter", effects = [{{ type = "Interrupt", lockout_ms = 1_000 }}] }}] }} }}"#
            ),
            "a zone rule holds plain effects",
        ),
        (
            format!(
                r#"{{ {circle}, affects = "Enemies", max_targets = 3, zone = {{ duration_ms = 1_000, rules = [{{ when = "Enter", affects = "Allies", effects = [{slow}] }}] }} }}"#
            ),
            "`affects` `Allies` is outside the area's `Enemies`",
        ),
        (
            format!(
                r#"{{ {circle}, affects = "Both", max_targets = 3, zone = {{ duration_ms = 1_000, rules = [{{ when = "Inside", affects = "Allies", effects = [{slow}] }}] }} }}"#
            ),
            "A slow (negative `MovementSpeed`) needs `area.affects = \"Enemies\"`",
        ),
        (
            format!(
                r#"{{ {circle}, affects = "Both", max_targets = 3, zone = {{ duration_ms = 1_000, rules = [{{ when = "Tick", effects = [{{ type = "Heal", amount = 10 }}] }}] }} }}"#
            ),
            "Heal needs `area.affects = \"Allies\"`",
        ),
        (
            // A zone's slow is area crowd control (TEMPLATE.md), capped so.
            format!(
                r#"{{ {circle}, affects = "Enemies", max_targets = 4, zone = {{ duration_ms = 1_000, rules = [{{ when = "Inside", effects = [{slow}] }}] }} }}"#
            ),
            "`max_targets` is 4, must be 1 to 3 (`area_caps.crowd_control`)",
        ),
        (
            r#"{ shape = { type = "Chain", jump_radius_mm = 8_000 }, affects = "Enemies", max_targets = 3, delay_ms = 500 }"#
                .to_string(),
            "a `Chain` has no fixed place",
        ),
        (
            // A cap a side (Bent Haven) is for a zone of both sides.
            format!(
                r#"{{ {circle}, affects = "Enemies", max_targets = 3, zone = {{ duration_ms = 1_000, per_side = true, rules = [{{ when = "Inside", effects = [{slow}] }}] }} }}"#
            ),
            "`per_side` caps allies and enemies apart, so it needs `affects = \"Both\"`",
        ),
    ];
    for (area, message) in &cases {
        let target = if area.contains("Chain") {
            "Enemy"
        } else {
            "Self"
        };
        let errors = with_ability(&area_ability(target, 20_000, AREA_STUN, area)).expect_err(area);
        assert_error(&errors, &["ability `area_probe` `area`", message]);
    }
    // Zone damage is area damage: it needs the area damage cooldown.
    let ticking = format!(
        r#"{{ {circle}, affects = "Enemies", max_targets = 3, zone = {{ duration_ms = 1_000, interval_ms = 500, rules = [{{ when = "Tick", effects = [{hit}] }}] }} }}"#
    );
    assert_error(
        &with_ability(&area_ability("Self", 1_000, AREA_STUN, &ticking)).unwrap_err(),
        &["area damage needs `cooldown_ms` of at least"],
    );
    // Unknown fields, triggers and slot orders are refused by the parser.
    for zone in [
        r#"zone = { duration_ms = 1_000, rules = [], pulse = 1 }"#,
        r#"zone = { duration_ms = 1_000, rules = [{ when = "Always", effects = [] }] }"#,
        r#"zone = { duration_ms = 1_000, slots = "Random", rules = [] }"#,
    ] {
        let area = format!(r#"{{ {circle}, affects = "Enemies", max_targets = 3, {zone} }}"#);
        assert_error(
            &with_ability(&area_ability("Self", 20_000, AREA_STUN, &area)).unwrap_err(),
            &[FIXTURE_PATHS[TEST]],
        );
    }
    // A kit holds at most `MAX_FIGHTER_AREAS` telegraphed or zone abilities.
    let marked = format!(r#"{{ {circle}, affects = "Enemies", max_targets = 3, delay_ms = 500 }}"#);
    let many: String = (0..=crate::zones::MAX_FIGHTER_AREAS)
        .map(|index| {
            area_ability("Self", 20_000, AREA_STUN, &marked)
                .replace("area_probe", &format!("area_probe_{index}"))
        })
        .collect();
    assert_error(
        &with_ability(&many).unwrap_err(),
        &["telegraphed or zone abilities counting `includes`, more than 4"],
    );
    // At most one team zone (allies inside take less damage) a kit; a heal
    // zone, or a zone making enemies take more, is not one.
    let ward = |affects: &str, percent: i32| {
        format!(
            r#"{{ {circle}, affects = "{affects}", max_targets = 3, zone = {{ duration_ms = 1_000, rules = [{{ when = "Inside", effects = [{{ type = "DamageTaken", percent = {percent}, duration_ms = 1_000 }}] }}] }} }}"#
        )
    };
    let named = |name: &str, area: &str| {
        area_ability("Self", 20_000, "[]", area).replace("area_probe", name)
    };
    let heal = format!(
        r#"{{ {circle}, affects = "Allies", max_targets = 3, zone = {{ duration_ms = 1_000, interval_ms = 500, rules = [{{ when = "Tick", effects = [{{ type = "Heal", amount = 10 }}] }}] }} }}"#
    );
    let one = named("ward_a", &ward("Allies", -20)) + &named("font", &heal);
    assert!(with_ability(&(one.clone() + &named("hex", &ward("Enemies", 20)))).is_ok());
    for second in [ward("Allies", -10), ward("Both", -10)] {
        assert_error(
            &with_ability(&(one.clone() + &named("ward_b", &second))).unwrap_err(),
            &[
                "the kit has 2 team zones (allies inside take less damage) counting `includes`, more than 1",
            ],
        );
    }
}

/// Shield and modifier abilities (ADR 0103) added to the fixture's test
/// class: a shield with both triggers, a scaled shield, a strip, healing
/// modifiers, filtered damage modifiers, a refresh and a passive.
const SHIELDS: &str = r#"
[[abilities]]
id = "ward"
name = "Ward"
target_type = "Friendly"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 12_000
cast_while_moving = true
school = "Alchemy"
dispel = "Magic"

[[abilities.effects]]
type = "Shield"
amount = 20
duration_ms = 8_000
stack = "Add"
max_percent = 20
on_depleted = { to = "Caster", effects = [{ type = "GainResource", resource = "Mana", amount = 5 }] }
on_removed = { to = "Bearer", effects = [{ type = "MovementSpeed", percent = 30, duration_ms = 3_000 }, { type = "Heal", amount = 4 }] }

[[abilities]]
id = "hide"
name = "Hide"
target_type = "Self"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 0
cast_while_moving = true
school = "Alchemy"
dispel = "Magic"
effects = [
  { type = "HealingTaken", percent = -25, duration_ms = 6_000, spread_max_ms = 3_000, dispel = "None" },
  { type = "Shield", amount = 0, duration_ms = 8_000, scale = { type = "CasterMaxHealth", percent = 15 } },
  { type = "HealingDone", duration_ms = 6_000, missing_health = { every_percent = 4, percent = 1, max_percent = 20 } },
]

[[abilities]]
id = "breaker"
name = "Breaker"
target_type = "Enemy"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 12_000
cast_while_moving = true
school = "Alchemy"
dispel = "Curse"
effects = [
  { type = "Purge", types = ["Magic"], priority = ["Shields"], max = 1 },
  { type = "RefreshAura", ability = "blight" },
  { type = "DamageDone", percent = -30, duration_ms = 6_000, except_caster = true },
  { type = "DamageTaken", percent = 15, duration_ms = 6_000, category = "Pet" },
]

[[abilities]]
id = "mantle"
name = "Mantle"
target_type = "Self"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 0
cast_while_moving = true
school = "Alchemy"
dispel = "Magic"
effects = [{ type = "Shield", amount = 3, duration_ms = 12_000, max_percent = 34, scale = { type = "PerSummon", percent_per = 8, max_percent = 24 } }]

[[passives]]
id = "thin"
name = "Thin"
effects = [{ type = "HealingDone", percent = 5, missing_health = { every_percent = 4, percent = 1, max_percent = 20 } }]
"#;

fn shields_texts() -> [String; 2] {
    [
        FIXTURE_CLASSES[PD].to_owned(),
        format!("{}{SHIELDS}", FIXTURE_CLASSES[TEST]),
    ]
}

/// The shields fixture with one edit to its test class.
fn with_shields(from: &str, to: &str) -> Vec<String> {
    let [pd, test] = shields_texts();
    load(FIXTURE_COMBAT, [&pd, &edit(&test, from, to)]).expect_err("the edit must be rejected")
}

#[test]
fn shields_and_modifiers_load_into_the_rules() {
    use crate::data::{ConsumeOrder, Recipient};
    use crate::spells::{DamageCategory, DamageFilter, MissingHealth, ShieldScale, ShieldTrigger};
    let [pd, test] = shields_texts();
    let data: &'static CombatData = Box::leak(Box::new(
        load(FIXTURE_COMBAT, [&pd, &test]).expect("the shields load"),
    ));
    assert_eq!(data.rules().shields.max_absorb_percent, 50);
    assert_eq!(data.rules().shields.consume_order, ConsumeOrder::Oldest);
    let kit = ArenaKit::from_data(data);
    let id = |key: &str| data.spell_id(key).unwrap();
    let ward = &kit.spells[id("ward").index()];
    assert_eq!(
        ward.effects,
        [SpellEffect::Shield {
            amount: 20,
            duration_ticks: 240,
            scale: None,
            stack: crate::data::ShieldStack::Add,
            max_percent: Some(20),
            on_depleted: Some(ShieldTrigger {
                to: Recipient::Caster,
                effects: vec![SpellEffect::GainResource {
                    resource: crate::classes::Resource::Mana,
                    amount: 5,
                }],
            }),
            on_removed: Some(ShieldTrigger {
                to: Recipient::Bearer,
                effects: vec![
                    SpellEffect::MovementSpeed {
                        percentage: 30,
                        duration_ticks: 90,
                    },
                    SpellEffect::Heal {
                        amount: 4,
                        scale: None,
                    },
                ],
            }),
        }]
    );
    // A shield's trigger effects follow it among the leaves, depleted
    // first; their auras number from there.
    assert_eq!(ward.leaves().len(), 4);
    assert!(matches!(
        ward.leaves()[2],
        SpellEffect::MovementSpeed { .. }
    ));
    let hide = &kit.spells[id("hide").index()];
    assert_eq!(
        hide.effects[0],
        SpellEffect::HealingTaken {
            percentage: -25,
            duration_ticks: 180,
            spread_max_ticks: Some(90),
        }
    );
    assert!(matches!(
        hide.effects[1],
        SpellEffect::Shield {
            amount: 0,
            scale: Some(ShieldScale::CasterMaxHealth(15)),
            ..
        }
    ));
    let thin = MissingHealth {
        every_percent: 4,
        percent: 1,
        max_percent: 20,
    };
    assert_eq!(
        hide.effects[2],
        SpellEffect::HealingDone {
            percentage: 0,
            duration_ticks: 180,
            missing_health: Some(thin),
        }
    );
    let mantle = &kit.spells[id("mantle").index()];
    assert_eq!(
        mantle.effects,
        [SpellEffect::Shield {
            amount: 3,
            duration_ticks: 360,
            scale: Some(ShieldScale::PerSummon {
                percent_per: 8,
                max_percent: 24,
            }),
            stack: crate::data::ShieldStack::Replace,
            max_percent: Some(34),
            on_depleted: None,
            on_removed: None,
        }]
    );
    let breaker = &kit.spells[id("breaker").index()];
    assert_eq!(
        breaker.effects[0],
        SpellEffect::Purge {
            rule: crate::dispel::PurgeRule {
                types: crate::dispel::DispelType::Magic.bit(),
                tiers: [Some(crate::dispel::PurgeTier::Shields), None, None],
                max: Some(1),
                order: crate::dispel::RemovalOrder::Random,
            },
            on_each: Vec::new(),
        }
    );
    assert_eq!(
        breaker.effects[1],
        SpellEffect::RefreshAura {
            spell: id("blight")
        }
    );
    assert_eq!(
        breaker.effects[2],
        SpellEffect::DamageDone {
            percentage: -30,
            duration_ticks: 180,
            filter: DamageFilter {
                category: None,
                except_caster: true,
                except_spell: None,
            },
        }
    );
    assert_eq!(
        breaker.effects[3],
        SpellEffect::DamageTaken {
            percentage: 15,
            duration_ticks: 180,
            filter: DamageFilter {
                category: Some(DamageCategory::Pet),
                except_caster: false,
                except_spell: None,
            },
        }
    );
    // The passive: 5% plus 1% per 4% missing, at most 20% more.
    let passives = &kit.class(Class::Test).passives;
    assert_eq!(passives.healing_bonus_percent(100, 100, false), 5);
    assert_eq!(passives.healing_bonus_percent(50, 100, false), 5 + 12);
    assert_eq!(passives.healing_bonus_percent(1, 100, false), 5 + 20);
}

#[test]
fn bad_shields_and_modifiers_are_rejected() {
    let cases: &[(&str, &str, &[&str])] = &[
        // A shield of nothing, unscaled; a shield on an enemy.
        (
            "amount = 20\nduration_ms = 8_000",
            "amount = 0\nduration_ms = 8_000",
            &["ability `ward` effect 1", "`amount` is 0"],
        ),
        (
            "id = \"ward\"\nname = \"Ward\"\ntarget_type = \"Friendly\"",
            "id = \"ward\"\nname = \"Ward\"\ntarget_type = \"Enemy\"",
            &["ability `ward` effect 1", "Shield cannot target an `Enemy`"],
        ),
        // A shield's own cap and a per-summon scale out of range.
        (
            "max_percent = 34,",
            "max_percent = 0,",
            &["ability `mantle`", "`max_percent` is 0"],
        ),
        (
            "percent_per = 8, max_percent = 24",
            "percent_per = 8, max_percent = 4",
            &["ability `mantle`", "`scale.max_percent` is 4"],
        ),
        (
            "stack = \"Add\"",
            "stack = \"Merge\"",
            &["unknown variant `Merge`"],
        ),
        // A resource gain to the bearer, who may be of another class.
        (
            "on_depleted = { to = \"Caster\"",
            "on_depleted = { to = \"Bearer\"",
            &["`on_depleted` effect 1", "goes to the shield's `Caster`"],
        ),
        // A harmful trigger, an empty one, a resource the class lacks.
        (
            "{ type = \"MovementSpeed\", percent = 30, duration_ms = 3_000 }",
            "{ type = \"MovementSpeed\", percent = -30, duration_ms = 3_000 }",
            &["`on_removed` effect 1", "helpful effects"],
        ),
        (
            "effects = [{ type = \"GainResource\", resource = \"Mana\", amount = 5 }]",
            "effects = []",
            &["`on_depleted`", "`effects` is empty"],
        ),
        (
            "resource = \"Mana\", amount = 5",
            "resource = \"Energy\", amount = 5",
            &[
                "`on_depleted` effect 1",
                "`resource` `Energy` is not a resource",
            ],
        ),
        // An ability's resource gain (its caster's, ADR 0108) names a
        // resource of the class.
        (
            "{ type = \"Purge\", types = [\"Magic\"], priority = [\"Shields\"], max = 1 },",
            "{ type = \"Purge\", types = [\"Magic\"], priority = [\"Shields\"], max = 1 },\n  { type = \"GainResource\", resource = \"Energy\", amount = 5 },",
            &["ability `breaker`", "`Energy`"],
        ),
        // Scales and spreads out of range.
        (
            "scale = { type = \"CasterMaxHealth\", percent = 15 }",
            "scale = { type = \"CasterMaxHealth\", percent = 0 }",
            &["ability `hide`", "`scale.percent` is 0"],
        ),
        (
            "spread_max_ms = 3_000",
            "spread_max_ms = 9_000",
            &["ability `hide`", "`spread_max_ms` 9000 is longer"],
        ),
        (
            "percent = -25, duration_ms = 6_000",
            "percent = -95, duration_ms = 6_000",
            &["ability `hide`", "`percent` is -95"],
        ),
        // Healing done of 0 needs a missing-health bonus; its cap holds its
        // step.
        (
            "{ type = \"HealingDone\", duration_ms = 6_000, missing_health = { every_percent = 4, percent = 1, max_percent = 20 } }",
            "{ type = \"HealingDone\", duration_ms = 6_000 }",
            &["ability `hide`", "not 0 without `missing_health`"],
        ),
        (
            "{ type = \"HealingDone\", percent = 5, missing_health = { every_percent = 4, percent = 1, max_percent = 20 } }",
            "{ type = \"HealingDone\", percent = 5, missing_health = { every_percent = 0, percent = 1, max_percent = 20 } }",
            &["passive `thin`", "`missing_health.every_percent` is 0"],
        ),
        // A strip of an ally, too many at once; a refresh of nothing that
        // lasts.
        (
            "{ type = \"Purge\", types = [\"Magic\"], priority = [\"Shields\"], max = 1 }",
            "{ type = \"Purge\", types = [\"Magic\"], priority = [\"Shields\"], max = 17 }",
            &["ability `breaker`", "`max` is 17"],
        ),
        (
            "{ type = \"RefreshAura\", ability = \"blight\" }",
            "{ type = \"RefreshAura\", ability = \"pulse\" }",
            &["ability `breaker`", "names `pulse`, which leaves no aura"],
        ),
        // A shield cannot be conditional.
        (
            "effects = [\n  { type = \"HealingTaken\"",
            "effects = [\n  { type = \"Conditional\", condition = { type = \"TargetStunned\" }, then = [{ type = \"Shield\", amount = 5, duration_ms = 1_000 }] },\n  { type = \"HealingTaken\"",
            &["ability `hide`", "a `Shield` cannot be conditional"],
        ),
    ];
    for &(from, to, parts) in cases {
        assert_error(&with_shields(from, to), parts);
    }
    // The rules' shield and healing limits are checked too.
    assert_error(
        &with_rules("max_absorb_percent = 50", "max_absorb_percent = 0"),
        &["`shields.max_absorb_percent` is 0"],
    );
    assert_error(
        &with_rules("min_healing_percent = -90", "min_healing_percent = 5"),
        &["`modifier_limits.min_healing_percent`"],
    );
    assert_error(
        &with_rules("consume_order = \"Oldest\"", "consume_order = \"Biggest\""),
        &["unknown variant `Biggest`"],
    );
}

/// A self ability with `effects` (and the extra lines `more`), for the
/// immunity rules (ADR 0104).
fn self_ability(effects: &str, more: &str) -> String {
    format!(
        "\n[[abilities]]\nid = \"immunity_probe\"\nname = \"Immunity Probe\"\ntarget_type = \"Self\"\nresource = \"None\"\nresource_cost = 0\ncast_time_ms = 0\ncooldown_ms = 0\ngcd = \"Normal\"\nrange_mm = 0\ncast_while_moving = true\nschool = \"Alchemy\"\ndispel = \"Magic\"\n{more}effects = {effects}\n"
    )
}

/// Immunity, parry and removal effects (ADR 0104) read into the rules as
/// written; each refuses what makes no sense.
#[test]
fn immunity_parry_and_removal_effects_are_checked() {
    use crate::auras::Immunity;
    use crate::spells::{DamageCategory, Hindrance};
    let immunity = r#"[{ type = "Immunity", duration_ms = 4_000, to = ["Damage", "Control"], untargetable = true, pause_periodic = true, cannot_cast = true, cancel_on_recast = true }]"#;
    let data: &'static CombatData = Box::leak(Box::new(
        with_ability(&self_ability(
            immunity,
            "usable_while = [\"Stun\", \"Lockout\"]\n",
        ))
        .unwrap(),
    ));
    let kit = ArenaKit::from_data(data);
    let probe = &kit.spells[data.spell_id("immunity_probe").unwrap().index()];
    assert_eq!(probe.usable_while, [Hindrance::Stun, Hindrance::Lockout]);
    assert!(probe.cancels_on_recast());
    assert_eq!(
        probe.effects,
        [SpellEffect::Immunity {
            duration_ticks: 120,
            immunity: Immunity {
                damage: true,
                control: true,
                untargetable: true,
                pause_periodic: true,
                cannot_cast: true,
                cancel_on_recast: true,
                ..Immunity::default()
            },
        }]
    );
    let category = r#"[{ type = "Immunity", duration_ms = 4_000, category = "Poison" }]"#;
    let data = with_ability(&self_ability(category, "")).unwrap();
    let kit = ArenaKit::from_data(Box::leak(Box::new(data)));
    let probe = kit.spells.last().unwrap();
    assert!(matches!(
        probe.effects[0],
        SpellEffect::Immunity { immunity, .. }
            if immunity.categories == DamageCategory::Poison.bit()
                && immunity.refuses_damage(&[DamageCategory::Poison])
                && !immunity.refuses_damage(&[DamageCategory::Shadow])
    ));
    let cases: [(&str, &str, &str); 8] = [
        (
            r#"[{ type = "RemoveControls", controls = ["Stun"] }]"#,
            "usable_while = [\"Lockout\", \"Lockout\"]\n",
            "`usable_while` names `Lockout` twice",
        ),
        (
            r#"[{ type = "Immunity", duration_ms = 4_000 }]"#,
            "",
            "needs `to`, a `category` or `untargetable`",
        ),
        (
            r#"[{ type = "Immunity", duration_ms = 4_000, to = ["Damage"], category = "Poison" }]"#,
            "",
            "`category` narrows damage immunity",
        ),
        (
            r#"[{ type = "Immunity", duration_ms = 4_000, to = ["Damage", "Damage"] }]"#,
            "",
            "`to` names `Damage` twice",
        ),
        (
            r#"[{ type = "Parry", duration_ms = 4_000, arc_degrees = 0 }]"#,
            "",
            "`arc_degrees` is 0, must be 1 to 180",
        ),
        (
            r#"[{ type = "Parry", duration_ms = 4_000, arc_degrees = 200 }]"#,
            "",
            "`arc_degrees` is 200, must be 1 to 180",
        ),
        (
            r#"[{ type = "RemoveControls" }]"#,
            "",
            "needs `controls` or `slows = true`",
        ),
        (
            r#"[{ type = "RemoveControls", controls = ["Stun"] }]"#,
            "usable_while = [\"Stun\", \"Stun\"]\n",
            "`usable_while` names `Stun` twice",
        ),
    ];
    for (effects, more, error) in cases {
        let errors = with_ability(&self_ability(effects, more)).expect_err(error);
        assert_error(&errors, &["immunity_probe", error]);
    }
    // Only what stops a cast: a root never does.
    let errors = with_ability(&self_ability(
        r#"[{ type = "RemoveControls", controls = ["Stun"] }]"#,
        "usable_while = [\"Root\"]\n",
    ))
    .expect_err("a root never stops a cast");
    assert_error(&errors, &["unknown variant `Root`"]);
    // Buffs only: never on an enemy, and a recast that cancels is for a
    // self ability.
    for (effects, error) in [
        (immunity, "Immunity cannot target an `Enemy`"),
        (
            r#"[{ type = "Parry", duration_ms = 4_000, arc_degrees = 180 }]"#,
            "Parry cannot target an `Enemy`",
        ),
        (immunity, "`cancel_on_recast` is for a `Self` ability"),
    ] {
        let enemy = self_ability(effects, "")
            .replace("target_type = \"Self\"", "target_type = \"Enemy\"")
            .replace("range_mm = 0", "range_mm = 20_000");
        assert_error(&with_ability(&enemy).expect_err(error), &[error]);
    }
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

/// Dispel types, cleanses and purges (ADR 0105) read into the rules as
/// written; each refuses what makes no sense, and an ability leaving a
/// debuff must name its dispel type.
#[test]
fn dispels_read_and_are_checked() {
    use crate::dispel::{CleanseRule, DispelType, PurgeRule, PurgeTier, RemovalOrder};
    use crate::spells::{DamageCategory, ShieldTrigger};
    let cleanse = r#"[{ type = "Cleanse", types = ["Magic", "Bleed"], categories = ["Poison"], roots_and_slows = true, max = 3, order = "Oldest", on_each = [{ to = "Bearer", effects = [{ type = "Heal", amount = 9 }] }, { to = "Caster", effects = [{ type = "GainResource", resource = "Mana", amount = 5 }] }] }]"#;
    let data: &'static CombatData =
        Box::leak(Box::new(with_ability(&self_ability(cleanse, "")).unwrap()));
    let kit = ArenaKit::from_data(data);
    let probe = &kit.spells[data.spell_id("immunity_probe").unwrap().index()];
    assert_eq!(probe.dispel, Some(DispelType::Magic));
    assert_eq!(
        probe.effects,
        [SpellEffect::Cleanse {
            rule: CleanseRule {
                max: Some(3),
                types: DispelType::Magic.bit() | DispelType::Bleed.bit(),
                categories: DamageCategory::Poison.bit(),
                roots_and_slows: true,
                include_control: true,
                order: RemovalOrder::Oldest,
                transfer_percent: None,
                include_healing_reduction: false,
            },
            on_each: vec![
                ShieldTrigger {
                    to: Recipient::Bearer,
                    effects: vec![SpellEffect::Heal {
                        amount: 9,
                        scale: None
                    }],
                },
                ShieldTrigger {
                    to: Recipient::Caster,
                    effects: vec![SpellEffect::GainResource {
                        resource: Resource::Mana,
                        amount: 5
                    }],
                },
            ],
        }]
    );
    // Its per-removal effects follow it among the leaves.
    assert_eq!(probe.leaves().len(), 3);
    let purge = r#"[{ type = "Purge", types = ["Magic"], priority = ["Shields", "HealsOverTime", "Buffs"], max = 1 }]"#;
    let data: &'static CombatData = Box::leak(Box::new(
        with_ability(&area_ability("Enemy", 0, purge, "")).unwrap(),
    ));
    let kit = ArenaKit::from_data(data);
    let probe = &kit.spells[data.spell_id("area_probe").unwrap().index()];
    assert_eq!(
        probe.effects,
        [SpellEffect::Purge {
            rule: PurgeRule {
                types: DispelType::Magic.bit(),
                tiers: [
                    Some(PurgeTier::Shields),
                    Some(PurgeTier::HealsOverTime),
                    Some(PurgeTier::Buffs)
                ],
                max: Some(1),
                order: RemovalOrder::Random,
            },
            on_each: Vec::new(),
        }]
    );
    let transfer = r#"[{ type = "Cleanse", types = ["Magic"], include_control = false, max = 2, transfer_percent = 50 }]"#;
    let data = with_ability(&area_ability("FriendlyNotSelf", 0, transfer, "")).unwrap();
    let kit = ArenaKit::from_data(Box::leak(Box::new(data)));
    assert!(matches!(
        kit.spells.last().unwrap().effects[0],
        SpellEffect::Cleanse { rule, .. } if rule.transfer_percent == Some(50)
    ));
    // A transfer never moves crowd control: it must leave it.
    for (extra, case) in [
        ("", "control left in"),
        (
            ", include_control = false, roots_and_slows = true",
            "roots and slows",
        ),
    ] {
        let effects = format!(
            r#"[{{ type = "Cleanse", types = ["Magic"], max = 2, transfer_percent = 50{extra} }}]"#
        );
        assert_error(
            &with_ability(&area_ability("FriendlyNotSelf", 0, &effects, "")).expect_err(case),
            &[
                "area_probe",
                "a transfer never moves crowd control: `transfer_percent` needs `include_control = false` and no `roots_and_slows`",
            ],
        );
    }
    // A debuff without a dispel type is refused; `None` is a type.
    let slow = r#"[{ type = "MovementSpeed", percent = -50, duration_ms = 2_000 }]"#;
    let untyped = self_ability(slow, "").replace("dispel = \"Magic\"\n", "");
    assert_error(
        &with_ability(&untyped).expect_err("a debuff names its type"),
        &["immunity_probe", "`dispel` is missing"],
    );
    let none = self_ability(slow, "").replace("dispel = \"Magic\"", "dispel = \"None\"");
    let data = with_ability(&none).unwrap();
    assert_eq!(
        ArenaKit::from_data(Box::leak(Box::new(data)))
            .spells
            .last()
            .unwrap()
            .dispel,
        Some(DispelType::Undispellable)
    );
    // A buff names one too: `Magic` or `None`.
    let quicken = r#"[{ type = "MovementSpeed", percent = 30, duration_ms = 2_000 }]"#;
    assert_error(
        &with_ability(&self_ability(quicken, "").replace("dispel = \"Magic\"\n", ""))
            .expect_err("an untyped buff"),
        &["immunity_probe", "`dispel` is missing"],
    );
    assert_error(
        &with_ability(&self_ability(quicken, "").replace("\"Magic\"", "\"Poison\""))
            .expect_err("a Poison buff"),
        &[
            "immunity_probe",
            "a buff's `dispel` is `Magic` or `None`, not `Poison`",
        ],
    );
    let own = r#"[{ type = "MovementSpeed", percent = 30, duration_ms = 2_000, dispel = "None" }]"#;
    with_ability(&self_ability(own, "").replace("\"Magic\"", "\"Poison\"")).unwrap();
    assert_error(
        &with_ability(&self_ability(slow, "").replace("\"Magic\"", "\"Disease\""))
            .expect_err("an unknown type"),
        &["unknown variant `Disease`"],
    );
    // A transfer may move healing reduction (Shoulder the Wound); a plain
    // cleanse may not, any type or not.
    let shoulder = r#"[{ type = "Cleanse", types = ["Magic"], include_control = false, max = 2, transfer_percent = 50, include_healing_reduction = true }]"#;
    let data = with_ability(&area_ability("FriendlyNotSelf", 0, shoulder, "")).unwrap();
    let kit = ArenaKit::from_data(Box::leak(Box::new(data)));
    assert!(matches!(
        kit.spells.last().unwrap().effects[0],
        SpellEffect::Cleanse { rule, .. } if rule.include_healing_reduction
    ));
    let cases: [(&str, &str); 14] = [
        (
            r#"[{ type = "Cleanse", types = ["Magic", "Poison", "Curse", "Bleed"], include_healing_reduction = true }]"#,
            "`include_healing_reduction` is only for a transfer (`transfer_percent`): a healing reduction is never dispelled",
        ),
        (
            r#"[{ type = "Cleanse" }]"#,
            "needs `types`, `categories` or `roots_and_slows = true`",
        ),
        (
            r#"[{ type = "Cleanse", types = ["None"] }]"#,
            "`types` cannot name `None`",
        ),
        (
            r#"[{ type = "Cleanse", types = ["Magic", "Magic"] }]"#,
            "`types` names `Magic` twice",
        ),
        (
            r#"[{ type = "Cleanse", categories = ["Poison", "Poison"] }]"#,
            "`categories` names `Poison` twice",
        ),
        (
            r#"[{ type = "Cleanse", types = ["Magic"], max = 0 }]"#,
            "`max` is 0",
        ),
        (
            r#"[{ type = "Cleanse", types = ["Magic"], max = 17 }]"#,
            "`max` is 17",
        ),
        (
            r#"[{ type = "Cleanse", types = ["Magic"], transfer_percent = 50 }]"#,
            "`transfer_percent` is for a `FriendlyNotSelf` ability",
        ),
        (
            r#"[{ type = "Cleanse", types = ["Magic"], on_each = [{ to = "Bearer", effects = [{ type = "MovementSpeed", percent = 30, duration_ms = 1_000 }] }] }]"#,
            "an `on_each` holds a `Heal` (without `scale`) or a `GainResource`",
        ),
        (
            r#"[{ type = "Cleanse", types = ["Magic"], on_each = [{ to = "Bearer", effects = [{ type = "GainResource", resource = "Mana", amount = 5 }] }] }]"#,
            "an `on_each` `GainResource` goes to the dispel's `Caster`",
        ),
        (
            r#"[{ type = "Purge", types = ["Magic"], priority = ["Shields"] }]"#,
            "Purge needs `target_type = \"Enemy\"`",
        ),
        (
            r#"[{ type = "Conditional", condition = { type = "TargetStunned" }, then = [{ type = "Cleanse", types = ["Magic"] }] }]"#,
            "a `Cleanse`, `Purge` or `BreakShields` cannot be conditional",
        ),
        (
            r#"[{ type = "BreakShields" }]"#,
            "BreakShields needs `target_type = \"Enemy\"`",
        ),
        (
            r#"[{ type = "Conditional", condition = { type = "TargetStunned" }, then = [{ type = "BreakShields" }] }]"#,
            "a `Cleanse`, `Purge` or `BreakShields` cannot be conditional",
        ),
    ];
    for (effects, error) in cases {
        let errors = with_ability(&self_ability(effects, "")).expect_err(error);
        assert_error(&errors, &["immunity_probe", error]);
    }
    // A purge: its tiers listed once, at least one; its gains go to its
    // caster; never on a friend.
    for (effects, error) in [
        (
            r#"[{ type = "Purge", types = ["Magic"], priority = [] }]"#,
            "`priority` is empty",
        ),
        (
            r#"[{ type = "Purge", types = [], priority = ["Buffs"] }]"#,
            "`types` is empty",
        ),
        (
            r#"[{ type = "Purge", types = ["Poison"], priority = ["Buffs"] }]"#,
            "`types` cannot name `Poison`: a buff is `Magic` or `None`",
        ),
        (
            r#"[{ type = "Purge", types = ["Magic", "Magic"], priority = ["Buffs"] }]"#,
            "`types` names `Magic` twice",
        ),
        (
            r#"[{ type = "Purge", types = ["Magic"], priority = ["Buffs", "Buffs"] }]"#,
            "`priority` names `Buffs` twice",
        ),
        (
            r#"[{ type = "Purge", types = ["Magic"], priority = ["Buffs"], on_each = [{ to = "Bearer", effects = [{ type = "Heal", amount = 5 }] }] }]"#,
            "a purge's `on_each` goes to its `Caster`",
        ),
    ] {
        let errors = with_ability(&area_ability("Enemy", 0, effects, "")).expect_err(error);
        assert_error(&errors, &["area_probe", error]);
    }
    // Physical and martial effects are `None` or `Bleed`; a healing
    // reduction is `None`, on the effect when the ability says otherwise.
    let blow = r#"[{ type = "Damage", amount = 100, categories = ["Physical"] }, { type = "MovementSpeed", percent = -30, duration_ms = 2_000 }]"#;
    let martial = "a physical or martial ability's effects are never dispellable: `dispel` is `None` or `Bleed`, not `Magic`";
    assert_error(
        &with_ability(&area_ability("Enemy", 0, blow, "")).expect_err("a physical Magic slow"),
        &["area_probe", martial],
    );
    let weapon = area_ability(
        "Enemy",
        0,
        r#"[{ type = "Damage", amount = 100, categories = ["Shadow"] }, { type = "ApplyCC", category = "Stun", duration_ms = 1_000 }]"#,
        "",
    )
    .replace("cast_while_moving = true\n", "cast_while_moving = true\nweapon = true\n");
    assert_error(
        &with_ability(&weapon).expect_err("a weapon's Magic stun"),
        &["area_probe", martial],
    );
    for kind in ["None", "Bleed"] {
        with_ability(
            &area_ability("Enemy", 0, blow, "").replace("\"Magic\"", &format!("\"{kind}\"")),
        )
        .unwrap();
    }
    let own = r#"[{ type = "Damage", amount = 100, categories = ["Physical"] }, { type = "MovementSpeed", percent = -30, duration_ms = 2_000, dispel = "Poison" }]"#;
    assert_error(
        &with_ability(&area_ability("Enemy", 0, own, "").replace("\"Magic\"", "\"None\""))
            .expect_err("a physical effect's own Poison"),
        &["`area_probe` leaf 2", "not `Poison`"],
    );
    let cut = r#"[{ type = "HealingTaken", percent = -30, duration_ms = 2_000 }]"#;
    assert_error(
        &with_ability(&area_ability("Enemy", 0, cut, "")).expect_err("a Magic healing reduction"),
        &[
            "`area_probe` leaf 1",
            "a healing reduction is never dispellable",
        ],
    );
    let marked = r#"[{ type = "HealingTaken", percent = -30, duration_ms = 2_000, dispel = "None" }, { type = "DamageOverTime", amount = 300, duration_ms = 4_000, tick_interval_ms = 1_000, categories = ["Shadow"] }]"#;
    let data: &'static CombatData = Box::leak(Box::new(
        with_ability(&area_ability("Enemy", 0, marked, "")).unwrap(),
    ));
    let probe = ArenaKit::from_data(data).spells.last().unwrap().clone();
    assert_eq!(
        probe.dispels,
        [Some(DispelType::Undispellable), Some(DispelType::Magic)]
    );
    let own_cut =
        r#"[{ type = "HealingTaken", percent = -30, duration_ms = 2_000, dispel = "Curse" }]"#;
    assert_error(
        &with_ability(&area_ability("Enemy", 0, own_cut, "").replace("\"Magic\"", "\"None\""))
            .expect_err("a Curse healing reduction"),
        &["`area_probe` leaf 1", "not `Curse`"],
    );
    // Not in a zone's rules.
    let zone = r#"{ shape = { type = "AtPoint", radius_mm = 5_000 }, affects = "Allies", max_targets = 3, zone = { duration_ms = 2_000, interval_ms = 1_000, rules = [{ when = "Tick", effects = [{ type = "Cleanse", types = ["Magic"] }] }] } }"#;
    let errors =
        with_ability(&area_ability("Ground", 0, "[]", zone)).expect_err("no dispel in a zone rule");
    assert_error(&errors, &["area_probe", "a zone rule holds plain effects"]);
    // Nor a shield break.
    let zone = r#"{ shape = { type = "AtPoint", radius_mm = 5_000 }, affects = "Enemies", max_targets = 3, zone = { duration_ms = 2_000, interval_ms = 1_000, rules = [{ when = "Tick", effects = [{ type = "BreakShields" }] }] } }"#;
    let errors = with_ability(&area_ability("Ground", 0, "[]", zone))
        .expect_err("no shield break in a zone rule");
    assert_error(&errors, &["area_probe", "a zone rule holds plain effects"]);
}

/// Movement effects (ADR 0106) read into the rules as written (a speed as
/// a step per tick, a duration as ticks); each refuses what makes no
/// sense.
#[test]
fn movement_effects_read_and_are_checked() {
    use crate::arena::Displacement;
    use crate::forced::{KnockFrom, Pace, PullTo, SelfGoal, Standing, TeleportTo};
    let knock = r#"[{ type = "Knockback", from = "Caster", distance_mm = 6_000, speed_mm_per_s = 30_000 }]"#;
    let around = r#"{ shape = { type = "AroundCaster", radius_mm = 5_000 }, affects = "Enemies", max_targets = 3 }"#;
    let data = with_ability(&area_ability("Self", 0, knock, around)).unwrap();
    let kit = ArenaKit::from_data(Box::leak(Box::new(data)));
    assert_eq!(
        kit.spells.last().unwrap().effects,
        [SpellEffect::Knockback {
            distance_mm: 6_000,
            from: KnockFrom::Caster,
            pace: Pace::Step(1_000),
        }]
    );
    let pull = r#"[{ type = "Pull", to = "CasterFront", distance_mm = 20_000, stop_mm = 2_000, duration_ms = 300 }]"#;
    let data = with_ability(&area_ability("Enemy", 0, pull, "")).unwrap();
    let kit = ArenaKit::from_data(Box::leak(Box::new(data)));
    assert_eq!(
        kit.spells.last().unwrap().effects,
        [SpellEffect::Pull {
            to: PullTo::CasterFront,
            distance_mm: 20_000,
            stop_mm: 2_000,
            pace: Pace::Ticks(9),
        }]
    );
    let dash = r#"[{ type = "Dash", distance_mm = 10_000, standing = "Backward", duration_ms = 500, untargetable = true, blocked_by_root = false }]"#;
    let data = with_ability(&self_ability(dash, "")).unwrap();
    let kit = ArenaKit::from_data(Box::leak(Box::new(data)));
    let probe = kit.spells.last().unwrap();
    assert_eq!(
        probe.effects,
        [SpellEffect::SelfMove {
            kind: Displacement::Dash,
            goal: SelfGoal::Movement {
                distance_mm: 10_000,
                standing: Standing::Backward,
            },
            pace: Pace::Ticks(15),
            untargetable: true,
            blocked_by_root: false,
            companion: false,
        }]
    );
    assert!(!probe.blocked_by_root());
    assert!(probe.displaces(Displacement::Dash));
    assert!(!probe.displaces(Displacement::Leap));
    // A charge is stopped by a root unless it says otherwise; a teleport
    // is not unless it says so.
    let charge = r#"[{ type = "Charge", stop_mm = 1_500, speed_mm_per_s = 30_000 }]"#;
    let data = with_ability(&area_ability("Enemy", 0, charge, "")).unwrap();
    let kit = ArenaKit::from_data(Box::leak(Box::new(data)));
    assert!(kit.spells.last().unwrap().blocked_by_root());
    let behind = r#"[{ type = "Teleport", to = "BehindTarget", offset_mm = 1_500 }]"#;
    let data = with_ability(&area_ability("Enemy", 0, behind, "")).unwrap();
    let kit = ArenaKit::from_data(Box::leak(Box::new(data)));
    let probe = kit.spells.last().unwrap();
    assert!(!probe.blocked_by_root());
    assert_eq!(
        probe.effects,
        [SpellEffect::Teleport {
            to: TeleportTo::BehindTarget,
            distance_mm: 0,
            offset_mm: 1_500,
            blocked_by_root: false,
        }]
    );
    // Displacement immunity reads into the aura's immunity.
    let shelter = r#"[{ type = "Immunity", duration_ms = 4_000, to = ["Displacement"] }]"#;
    let data = with_ability(&self_ability(shelter, "")).unwrap();
    let kit = ArenaKit::from_data(Box::leak(Box::new(data)));
    assert!(matches!(
        kit.spells.last().unwrap().effects[0],
        SpellEffect::Immunity { immunity, .. } if immunity.displacement && !immunity.control
    ));
    let at_point = r#"{ shape = { type = "AtPoint", radius_mm = 2_000 }, affects = "Enemies", max_targets = 1 }"#;
    let cases: [(&str, &str, &str, &str); 18] = [
        (
            "Self",
            r#"[{ type = "Knockback", from = "Caster", distance_mm = 6_000, speed_mm_per_s = 30_000 }]"#,
            "",
            "never its caster",
        ),
        (
            "Enemy",
            r#"[{ type = "Knockback", from = "Centre", distance_mm = 6_000, speed_mm_per_s = 30_000 }]"#,
            "",
            "at the `Centre` needs an `area`",
        ),
        (
            "Enemy",
            r#"[{ type = "Knockback", from = "Caster", distance_mm = 6_000 }]"#,
            "",
            "exactly one of `speed_mm_per_s` and `duration_ms`",
        ),
        (
            "Enemy",
            r#"[{ type = "Knockback", from = "Caster", distance_mm = 6_000, speed_mm_per_s = 30_000, duration_ms = 300 }]"#,
            "",
            "exactly one of `speed_mm_per_s` and `duration_ms`",
        ),
        (
            "Enemy",
            r#"[{ type = "Knockback", from = "Caster", distance_mm = 6_000, speed_mm_per_s = 1_000 }]"#,
            "",
            "takes longer than",
        ),
        (
            "Enemy",
            r#"[{ type = "Pull", to = "Caster", distance_mm = 30_000, duration_ms = 100 }]"#,
            "",
            "is faster than",
        ),
        (
            "Enemy",
            r#"[{ type = "Pull", to = "Caster", distance_mm = 3_000, duration_ms = 4_000 }]"#,
            "",
            "`duration_ms`",
        ),
        (
            "Self",
            r#"[{ type = "Charge", speed_mm_per_s = 30_000 }]"#,
            "",
            "a `Charge` rushes to its target",
        ),
        (
            "Enemy",
            r#"[{ type = "Leap", to = "Point", duration_ms = 600 }]"#,
            "",
            "a `Leap` to a `Point` is a `Ground` ability",
        ),
        (
            "Enemy",
            r#"[{ type = "Dash", distance_mm = 5_000, duration_ms = 300 }]"#,
            "",
            "a `Dash` is a `Self` ability",
        ),
        (
            "Self",
            r#"[{ type = "Teleport", to = "BehindTarget", offset_mm = 1_500 }]"#,
            "",
            "is an ability with a unit target",
        ),
        (
            "Enemy",
            r#"[{ type = "TeleportTarget", offset_mm = 3_000 }]"#,
            at_point,
            "without an area",
        ),
        (
            "Enemy",
            r#"[{ type = "Charge", speed_mm_per_s = 30_000 }, { type = "Teleport", to = "BehindTarget" }]"#,
            "",
            "at most one `Charge`",
        ),
        (
            "Enemy",
            r#"[{ type = "Conditional", condition = { type = "TargetLostControl" }, then = [{ type = "Pull", to = "Caster", distance_mm = 3_000, duration_ms = 300 }] }]"#,
            "",
            "a movement effect (ADR 0106) cannot be conditional",
        ),
        // Two-sided targets (ADR 0106): nothing only harmful or only
        // helpful, and no area.
        (
            "EnemyOrFriendly",
            AREA_STUN,
            "",
            "ApplyCC needs `target_type = \"Enemy\"`",
        ),
        (
            "EnemyOrFriendlyNotSelf",
            AREA_HEAL,
            "",
            "cannot be on an ability that targets an enemy or a friend",
        ),
        (
            "EnemyOrFriendly",
            r#"[{ type = "Charge", speed_mm_per_s = 30_000 }]"#,
            r#"{ shape = { type = "AroundTarget", radius_mm = 5_000 }, affects = "Enemies", max_targets = 3 }"#,
            "an ability that targets an enemy or a friend has no area",
        ),
        // A root timed from a landing needs a move of its unit.
        (
            "Enemy",
            r#"[{ type = "ApplyCC", category = "Root", duration_ms = 1_000, after_move = true }]"#,
            "",
            "`after_move` needs a `Knockback` or `Pull` in the same ability",
        ),
    ];
    for (target, effects, area, error) in cases {
        assert_error(
            &with_ability(&area_ability(target, 0, effects, area)).expect_err(error),
            &["area_probe", error],
        );
    }
    // A minimum range (ADR 0106): read as written, below the range, never
    // on a `Self` ability.
    let charge = r#"[{ type = "Charge", speed_mm_per_s = 30_000 }]"#;
    let with_min = |min: u32| {
        area_ability("Enemy", 0, charge, "").replace(
            "range_mm = 20000\n",
            &format!("range_mm = 20000\nmin_range_mm = {min}\n"),
        )
    };
    let data = with_ability(&with_min(8_000)).unwrap();
    let kit = ArenaKit::from_data(Box::leak(Box::new(data)));
    assert_eq!(kit.spells.last().unwrap().min_range, 8_000);
    assert_error(
        &with_ability(&with_min(20_000)).expect_err("min at range"),
        &[
            "area_probe",
            "`min_range_mm` is 20000, must be below `range_mm` (20000)",
        ],
    );
    assert_error(
        &with_ability(&self_ability(
            r#"[{ type = "Heal", amount = 10 }]"#,
            "min_range_mm = 5_000\n",
        ))
        .expect_err("min on self"),
        &["immunity_probe", "`min_range_mm` needs a target or a point"],
    );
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

/// A unit and the abilities that raise, order and consume it (ADR 0110),
/// added to the fixture's test class.
const SUMMONS: &str = r#"
[[units]]
id = "thrall"
name = "Thrall"
health_percent = 20
damage_taken_percent = -10
speed_percent = 100
lifetime_ms = 20_000
cap = 3
cap_raised_by = [{ ability = "bulwark", add = 2 }]
leash_mm = 30_000
follow_mm = 3_000
model = "ghoul"
school = "Nature"
attack = { reach_mm = 2_000, swing_ms = 1_500, damage = 600, categories = ["Pet"] }

[[abilities]]
id = "raise"
name = "Raise"
target_type = "Self"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 0
cast_while_moving = true
school = "Nature"
dispel = "None"
effects = [{ type = "Summon", unit = "thrall", count = 2, cost = { resource = "Mana", amount = 5 } }]

[[abilities]]
id = "unleash"
name = "Unleash"
target_type = "Enemy"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 40_000
cast_while_moving = true
school = "Nature"
dispel = "None"
summons = { unit = "thrall", at_least = 1 }
effects = [
  { type = "CommandSummons", unit = "thrall", order = "Attack", duration_ms = 6_000, swing_percent = 50 },
  { type = "Conditional", condition = { type = "All", conditions = [{ type = "SummonWithin", unit = "thrall", within_mm = 3_000 }, { type = "CasterSummons", unit = "thrall", at_least = 2 }] }, then = [{ type = "Damage", amount = 100, categories = ["Physical"] }] },
]

[[abilities]]
id = "ossuary"
name = "Ossuary"
target_type = "Self"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 0
cast_while_moving = true
school = "Nature"
dispel = "Magic"
summons = { unit = "thrall", at_least = 1, consume_all = true }
effects = [{ type = "Shield", amount = 3, duration_ms = 12_000, scale = { type = "PerSummon", percent_per = 8, max_percent = 24 } }]
"#;

fn summons_texts() -> [String; 2] {
    [
        FIXTURE_CLASSES[PD].to_owned(),
        format!("{}{SUMMONS}", FIXTURE_CLASSES[TEST]),
    ]
}

/// The summons fixture with one edit to its test class.
fn with_summons(from: &str, to: &str) -> Vec<String> {
    let [pd, test] = summons_texts();
    load(FIXTURE_COMBAT, [&pd, &edit(&test, from, to)]).expect_err("the edit must be rejected")
}

#[test]
fn units_load_into_the_registry_and_their_uses_into_the_spells() {
    use crate::data::{OrderKind, SummonAt};
    use crate::spells::{SpellEffect, SummonId, SummonUse};
    let [pd, test] = summons_texts();
    let data: &'static CombatData = Box::leak(Box::new(
        load(FIXTURE_COMBAT, [&pd, &test]).expect("the summons load"),
    ));
    assert_eq!(data.units().len(), 1);
    assert_eq!(data.unit_index("thrall"), Some(0));
    let kit = ArenaKit::from_data(data);
    let thrall = &kit.units[0];
    assert_eq!(
        thrall.max_health,
        data.rules().summons.reference_health * 20 / 100
    );
    assert_eq!(thrall.damage_taken_percent, -10);
    assert_eq!(thrall.lifetime_ticks, 600);
    assert_eq!(thrall.swing_ticks, 45);
    assert_eq!(thrall.cap, 3);
    let id = |key: &str| data.spell_id(key).unwrap();
    assert_eq!(thrall.cap_raised_by, vec![(id("bulwark"), 2)]);
    let raise = &kit.spells[id("raise").index()];
    assert_eq!(
        raise.effects,
        vec![SpellEffect::Summon {
            summon: SummonId(0),
            count: 2,
            at: SummonAt::Caster,
            cost: Some(crate::spells::ResourceAmount {
                resource: crate::classes::Resource::Mana,
                amount: 5,
            }),
            min_total: 0,
        }]
    );
    let unleash = &kit.spells[id("unleash").index()];
    assert_eq!(
        unleash.summons,
        Some(SummonUse {
            summon: SummonId(0),
            at_least: 1,
            consume: 0,
            share: false,
        })
    );
    assert!(matches!(
        unleash.effects[0],
        SpellEffect::CommandSummons {
            order: OrderKind::Attack,
            duration_ticks: 180,
            swing_percent: 50,
            max: None,
            ..
        }
    ));
    let SpellEffect::Conditional { condition, .. } = &unleash.effects[1] else {
        panic!("{:?}", unleash.effects);
    };
    assert_eq!(
        *condition,
        crate::spells::SpellCondition::All(vec![
            crate::spells::SpellCondition::SummonWithin {
                summon: SummonId(0),
                within_mm: 3_000
            },
            crate::spells::SpellCondition::CasterSummons {
                summon: SummonId(0),
                at_least: 2,
                at_most: u32::MAX
            },
        ])
    );
    let ossuary = &kit.spells[id("ossuary").index()];
    assert_eq!(ossuary.summons.unwrap().consume, u32::MAX);
}

#[test]
fn impossible_units_and_summon_uses_are_rejected() {
    let at = |id: &str| format!("unit `{id}`");
    assert_error(
        &with_summons("health_percent = 20", "health_percent = 0"),
        &[&at("thrall"), "health_percent"],
    );
    assert_error(&with_summons("cap = 3", "cap = 0"), &[&at("thrall"), "cap"]);
    // A guard's mark (ADR 0110 amended) belongs to a timed `Guard` order.
    assert_error(
        &with_summons(
            r#"order = "Attack", duration_ms = 6_000, swing_percent = 50 }"#,
            r#"order = "Attack", duration_ms = 6_000, swing_percent = 50, mark = true }"#,
        ),
        &["`mark` is a timed `Guard` order's"],
    );
    assert_error(
        &with_summons("follow_mm = 3_000", "follow_mm = 40_000"),
        &[&at("thrall"), "follow_mm"],
    );
    assert_error(
        &with_summons(
            r#"cap_raised_by = [{ ability = "bulwark""#,
            r#"cap_raised_by = [{ ability = "nothing""#,
        ),
        &[&at("thrall"), "nothing"],
    );
    assert_error(
        &with_summons(
            r#"school = "Nature"
attack"#,
            r#"school = "Nowhere"
attack"#,
        ),
        &[&at("thrall"), "Nowhere"],
    );
    assert_error(
        &with_summons(
            r#"{ type = "Summon", unit = "thrall", count = 2,"#,
            r#"{ type = "Summon", unit = "ghost", count = 2,"#,
        ),
        &["`raise`", "ghost"],
    );
    assert_error(
        &with_summons(
            r#"order = "Attack", duration_ms = 6_000"#,
            r#"order = "Guard", duration_ms = 6_000"#,
        ),
        &["`unleash`", "Guard"],
    );
    assert_error(
        &with_summons(
            r#"summons = { unit = "thrall", at_least = 1, consume_all = true }"#,
            r#"summons = { unit = "thrall", at_least = 1, consume = 2, consume_all = true }"#,
        ),
        &["`ossuary`", "consume"],
    );
    // Summon conditions read the roster: not as a cast gate.
    assert_error(
        &with_summons(
            r#"summons = { unit = "thrall", at_least = 1 }
effects"#,
            r#"summons = { unit = "thrall", at_least = 1 }
conditions = [{ type = "CasterSummons", unit = "thrall", at_least = 2 }]
effects"#,
        ),
        &["`unleash`", "not cast gates"],
    );
    assert_error(
        &with_summons(r#""thrall", at_least = 2 }"#, r#""thrall" }"#),
        &["`unleash`", "`at_least` or `at_most`"],
    );
    assert_error(
        &with_summons(r#""thrall", within_mm"#, r#""ghost", within_mm"#),
        &["`unleash`", "ghost"],
    );
    assert_error(
        &with_summons(
            r#"resource = "Mana", amount = 5"#,
            r#"resource = "Rage", amount = 5"#,
        ),
        &["`raise`", "`cost.resource` `Rage`"],
    );
    assert_error(
        &with_summons("count = 2,", "count = 2, min_total = 2,"),
        &["`raise`", "min_total"],
    );
    assert_error(
        &with_summons(
            r#"summons = { unit = "thrall", at_least = 1 }"#,
            r#"summons = { unit = "thrall", at_least = 1, share = true }"#,
        ),
        &["`unleash`", "share"],
    );
    // A spell that counts or spends summons is instant: they are counted
    // as it is cast.
    let [pd, test] = summons_texts();
    let slow = test.replacen(
        r#"cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 40_000"#,
        r#"cast_time_ms = 1_500
cooldown_ms = 0
gcd = "Normal"
range_mm = 40_000"#,
        1,
    );
    assert_ne!(slow, test);
    assert_error(
        &load(FIXTURE_COMBAT, [&pd, &slow]).expect_err("a cast time is refused"),
        &["`unleash`", "instant"],
    );
}

/// A companion, a shade and the abilities that relay through, move with,
/// and centre areas on units (ADR 0111), added to the summons fixture.
const COMPANIONS: &str = r#"
[[units]]
id = "hound"
name = "Hound"
health_percent = 100
damage_taken_percent = -30
speed_percent = 100
lifetime_ms = 0
cap = 1
leash_mm = 40_000
follow_mm = 3_000
model = "hound"
school = "Nature"
attack = { reach_mm = 2_000, swing_ms = 2_000, damage = 600, categories = ["Pet"] }
companion = { regrow_ms = 25_000, area_taken_percent = -50 }

[[units]]
id = "shade"
name = "Shade"
health_percent = 10
speed_percent = 100
lifetime_ms = 8_000
cap = 1
leash_mm = 25_000
follow_mm = 0
model = "shade"
school = "Nature"
untargetable = true
attack = { reach_mm = 2_000, swing_ms = 1_000, damage = 1, categories = ["Shadow"] }
mirror = { percent = 40, abilities = ["haft_strike"], categories = ["Shadow"] }

[[abilities]]
id = "bowl"
name = "Bowl"
target_type = "Enemy"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 30_000
cast_while_moving = true
school = "Nature"
dispel = "None"
relay = { unit = "hound" }
effects = [{ type = "Leap", to = "Target", stop_mm = 1_000, speed_mm_per_s = 60_000, blocked_by_root = false, by = "Companion" }]

[[abilities]]
id = "mend_through"
name = "Mend Through"
target_type = "Friendly"
resource = "Mana"
resource_cost = 10
cast_time_ms = 1_000
cooldown_ms = 0
gcd = "Normal"
range_mm = 30_000
cast_while_moving = false
school = "Nature"
dispel = "None"
relay = { unit = "hound", mode = "Fallback", range_mm = 15_000 }
effects = [{ type = "Heal", amount = 100 }]

[[abilities]]
id = "send"
name = "Send"
target_type = "EnemyOrFriendly"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 40_000
cast_while_moving = true
school = "Nature"
dispel = "None"
effects = [{ type = "CommandSummons", unit = "hound", order = "ByTarget" }]

[[abilities]]
id = "trade"
name = "Trade"
target_type = "Self"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 40_000
cast_while_moving = true
school = "Nature"
dispel = "None"
relay = { unit = "hound" }
effects = [{ type = "Swap", with = "Companion" }]

[[abilities]]
id = "bloom"
name = "Bloom"
target_type = "Enemy"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 15_000
gcd = "Normal"
range_mm = 40_000
cast_while_moving = true
school = "Nature"
dispel = "None"
effects = [{ type = "Damage", amount = 100, categories = ["Shadow"] }]

[abilities.area]
shape = { type = "AroundSummon", unit = "thrall", radius_mm = 5_000, consume = true }
affects = "Enemies"
max_targets = 3

[[passives]]
id = "rootbound"
name = "Rootbound"
effects = [{ type = "Companion", unit = "hound" }]
"#;

fn companion_texts() -> [String; 2] {
    let [pd, test] = summons_texts();
    [pd, format!("{test}{COMPANIONS}")]
}

/// The companions fixture with one edit to its test class.
fn with_companions(from: &str, to: &str) -> Vec<String> {
    let [pd, test] = companion_texts();
    let edited = edit(&test, from, to);
    load(FIXTURE_COMBAT, [&pd, &edited]).expect_err("the edit must be rejected")
}

#[test]
fn companions_relays_mirrors_and_unit_areas_load_into_the_spells() {
    use crate::data::RelayMode;
    use crate::spells::{SpellEffect, SummonId};
    let [pd, test] = companion_texts();
    let data: &'static CombatData = Box::leak(Box::new(
        load(FIXTURE_COMBAT, [&pd, &test]).expect("the companions load"),
    ));
    let kit = ArenaKit::from_data(data);
    let hound = data.unit_index("hound").unwrap();
    let shade = data.unit_index("shade").unwrap();
    let hound_kit = &kit.units[hound];
    assert!(hound_kit.is_companion());
    let companion = hound_kit.companion.unwrap();
    assert_eq!(companion.regrow_ticks, 750);
    assert_eq!(companion.area_taken_percent, -50);
    let shade_kit = &kit.units[shade];
    assert!(shade_kit.untargetable);
    assert_eq!(shade_kit.mirror.as_ref().unwrap().percent, 40);
    let spell = |key: &str| &kit.spells[data.spell_id(key).unwrap().index()];
    // The class passive raises the hound as the round starts.
    assert_eq!(
        kit.class(Class::Test).companion,
        Some(SummonId(hound as u16))
    );
    let relay = spell("mend_through").relay.unwrap();
    assert_eq!(relay.mode, RelayMode::Fallback);
    assert_eq!(relay.range, 15_000);
    assert_eq!(relay.summon, SummonId(hound as u16));
    assert_eq!(spell("bowl").relay.unwrap().mode, RelayMode::Always);
    assert!(matches!(
        spell("bowl").effects[0],
        SpellEffect::SelfMove {
            companion: true,
            ..
        }
    ));
    assert!(matches!(
        spell("trade").effects[0],
        SpellEffect::Swap {
            companion: true,
            ..
        }
    ));
}

#[test]
fn impossible_companions_relays_and_mirrors_are_rejected() {
    let at = |id: &str| format!("unit `{id}`");
    assert_error(
        &with_companions("lifetime_ms = 0\ncap = 1", "lifetime_ms = 10_000\ncap = 1"),
        &[&at("hound"), "no lifetime"],
    );
    assert_error(
        &with_companions("area_taken_percent = -50", "area_taken_percent = -500"),
        &[&at("hound"), "area_taken_percent"],
    );
    assert_error(
        &with_companions(
            r#"abilities = ["haft_strike"]"#,
            r#"abilities = ["nothing"]"#,
        ),
        &[&at("shade"), "nothing"],
    );
    assert_error(
        &with_companions(
            r#"relay = { unit = "hound" }
effects = [{ type = "Leap""#,
            r#"relay = { unit = "thrall" }
effects = [{ type = "Leap""#,
        ),
        &["`bowl`", "not a `companion`"],
    );
    assert_error(
        &with_companions(
            r#"relay = { unit = "hound" }
effects = [{ type = "Leap""#,
            r#"effects = [{ type = "Leap""#,
        ),
        &["`bowl`", "needs the ability's `relay`"],
    );
    assert_error(
        &with_companions(
            r#"{ unit = "hound", mode = "Fallback", range_mm = 15_000 }"#,
            r#"{ unit = "hound", range_mm = 15_000 }"#,
        ),
        &["`mend_through`", "`relay.range_mm`"],
    );
    assert_error(
        &with_companions(
            r#"unit = "hound", order = "ByTarget""#,
            r#"unit = "thrall", order = "ByTarget""#,
        ),
        &["`send`", "ByTarget"],
    );
    assert_error(
        &with_companions(
            r#"type = "Companion", unit = "hound""#,
            r#"type = "Companion", unit = "thrall""#,
        ),
        &["`Companion` names `thrall`", "not a `companion`"],
    );
    assert_error(
        &with_companions(
            r#"type = "AroundSummon", unit = "thrall""#,
            r#"type = "AroundSummon", unit = "ghost""#,
        ),
        &["`bloom`", "ghost"],
    );
}

/// Stealth (ADR 0112) reads into the rules as written, the durations in
/// ticks and the radius, grace and slow kept; the loader refuses what makes
/// no sense.
#[test]
fn stealth_effects_and_their_ability_rules_are_checked() {
    let stealth = r#"[{ type = "Stealth", combat_duration_ms = 6_000, detection_mm = 2_500, grace_ms = 1_000, speed_percent = -15 }]"#;
    let data = with_ability(&self_ability(stealth, "combat_cooldown_ms = 120_000\n")).unwrap();
    let kit = ArenaKit::from_data(Box::leak(Box::new(data)));
    let probe = kit.spells.last().unwrap();
    assert_eq!(probe.combat_cooldown_ticks, Some(3_600));
    assert_eq!(
        probe.effects,
        [SpellEffect::Stealth {
            duration_ticks: crate::stealth::UNTIL_BROKEN_TICKS,
            combat_ticks: 180,
            rules: crate::stealth::Stealth {
                detection_mm: 2_500,
                grace_ticks: 30,
                speed_percent: -15,
            },
        }]
    );
    let cases: [(&str, &str, &str); 6] = [
        (
            r#"[{ type = "Stealth", duration_ms = 3_000, combat_duration_ms = 6_000, detection_mm = 2_500, grace_ms = 0 }]"#,
            "",
            "`combat_duration_ms` is longer than `duration_ms`",
        ),
        (
            r#"[{ type = "Stealth", combat_duration_ms = 6_000, detection_mm = 0, grace_ms = 0 }]"#,
            "",
            "detection_mm",
        ),
        (
            r#"[{ type = "Stealth", combat_duration_ms = 6_000, detection_mm = 2_500, grace_ms = 0, speed_percent = 10 }]"#,
            "",
            "`speed_percent` 10 must be from -90 to 0",
        ),
        (
            stealth,
            "keeps_stealth = true\ncombat_cooldown_ms = 0\n",
            "combat_cooldown_ms",
        ),
        (
            stealth,
            "instant_in_stealth = true\n",
            "`instant_in_stealth` is for a timed ability",
        ),
        (
            r#"[{ type = "Heal", amount = 10 }]"#,
            "conditions = [{ type = \"CasterBehind\" }]\n",
            "`CasterBehind` is not a cast gate",
        ),
    ];
    for (effects, more, error) in cases {
        let errors = with_ability(&self_ability(effects, more)).expect_err(error);
        assert_error(&errors, &["immunity_probe", error]);
    }
    // Only on its caster.
    let enemy = self_ability(stealth, "")
        .replace("target_type = \"Self\"", "target_type = \"Enemy\"")
        .replace("range_mm = 0", "range_mm = 20_000");
    let error = "`Stealth` is for a `Self` ability without an area";
    assert_error(&with_ability(&enemy).expect_err(error), &[error]);
}

/// A toggle and `no_cancel` (ADR 0146) read into the rules as written; a
/// toggle is only for an instant `Self` stealth, its cooldown above 0 and
/// its icon one the data already paints.
#[test]
fn toggles_and_no_cancel_are_checked() {
    let stealth = r#"[{ type = "Stealth", combat_duration_ms = 6_000, detection_mm = 2_500, grace_ms = 1_000 }]"#;
    let data = with_ability(&self_ability(
        stealth,
        "toggle = { after_ms = 1_000, cooldown_ms = 2_000, icon_id = \"pulse\" }\nno_cancel = true\n",
    ))
    .unwrap();
    let kit = ArenaKit::from_data(Box::leak(Box::new(data)));
    let probe = kit.spells.last().unwrap();
    assert_eq!(
        probe.toggle,
        Some(crate::spells::Toggle {
            after_ticks: 30,
            cooldown_ticks: 60,
        })
    );
    assert!(probe.no_cancel);
    let cases: [(&str, &str, &str); 4] = [
        (
            r#"[{ type = "Heal", amount = 10 }]"#,
            "toggle = { after_ms = 1_000, cooldown_ms = 2_000 }\n",
            "`toggle` is for a `Self` ability with a `Stealth` effect",
        ),
        (
            stealth,
            "toggle = { after_ms = 1_000, cooldown_ms = 0 }\n",
            "`toggle.cooldown_ms` must be above 0",
        ),
        (
            stealth,
            "toggle = { after_ms = 1_050, cooldown_ms = 2_000 }\n",
            "`toggle.after_ms` 1050 ms is not a whole number of ticks",
        ),
        (
            stealth,
            "toggle = { after_ms = 1_000, cooldown_ms = 2_000, icon_id = \"leave-the-veil\" }\n",
            "`toggle.icon_id` `leave-the-veil` is not an icon the data paints",
        ),
    ];
    for (effects, more, error) in cases {
        let errors = with_ability(&self_ability(effects, more)).expect_err(error);
        assert_error(&errors, &["immunity_probe", error]);
    }
}

/// Links, swaps, leech, the bond-partner target, per-source gain caps,
/// guard shares and the redirect cap (ADR 0113) read into the rules as
/// written; each refuses what makes no sense.
#[test]
fn link_swap_and_leech_effects_and_their_rules_are_checked() {
    use crate::data::RedirectStage;
    use crate::links::{Link, Redirect};
    let friend = |effects: &str| {
        self_ability(effects, "")
            .replace(
                "target_type = \"Self\"",
                "target_type = \"FriendlyNotSelf\"",
            )
            .replace("range_mm = 0", "range_mm = 40_000")
    };
    let enemy = |effects: &str| {
        self_ability(effects, "")
            .replace("target_type = \"Self\"", "target_type = \"Enemy\"")
            .replace("range_mm = 0", "range_mm = 20_000")
    };
    let bond = r#"[{ type = "Link", leash = { range_mm = 40_000, break_ms = 3_000 }, one_per_caster = true, redirect = { percent = 20 }, overheal = true }]"#;
    let data = with_ability(&friend(bond)).unwrap();
    let kit = ArenaKit::from_data(Box::leak(Box::new(data)));
    assert_eq!(
        kit.spells.last().unwrap().effects,
        [SpellEffect::Link {
            duration_ticks: crate::links::UNTIL_BROKEN_TICKS,
            rules: Link {
                leash: Some((40_000, 90)),
                one_per_caster: true,
                redirect: Some(Redirect {
                    percent: 20,
                    stage: RedirectStage::BeforeReductions,
                    to: crate::data::RedirectTo::Caster,
                }),
                overheal: true,
                ..Link::default()
            },
        }]
    );
    // Leech and the bond-partner target.
    let hook =
        enemy(r#"[{ type = "Damage", amount = 10, categories = ["Shadow"], leech_percent = 50 }]"#);
    let data = with_ability(&hook).unwrap();
    let kit = ArenaKit::from_data(Box::leak(Box::new(data)));
    assert_eq!(kit.spells.last().unwrap().leaf(0).leech_percent, 50);
    let walk = self_ability(
        r#"[{ type = "Teleport", to = "BesideTarget", offset_mm = 1_500 }]"#,
        "",
    )
    .replace("target_type = \"Self\"", "target_type = \"BondPartner\"")
    .replace("range_mm = 0", "range_mm = 35_000");
    let data = with_ability(&walk).unwrap();
    let kit = ArenaKit::from_data(Box::leak(Box::new(data)));
    let walk = kit.spells.last().unwrap();
    assert!(walk.bond_partner);
    assert_eq!(walk.target, crate::spells::SpellTarget::FriendlyNotSelf);
    // What each refuses.
    let cases: [(String, &str); 11] = [
        (
            self_ability(
                r#"[{ type = "Link", share = true, reach_mm = 10_000 }]"#,
                "",
            ),
            "lasts until broken",
        ),
        (
            self_ability(r#"[{ type = "Link", duration_ms = 6_000 }]"#, ""),
            "a `Link` does nothing",
        ),
        (
            self_ability(
                r#"[{ type = "Link", duration_ms = 6_000, share = true }]"#,
                "",
            ),
            "reach_mm",
        ),
        (
            self_ability(
                r#"[{ type = "Link", duration_ms = 6_000, overheal = true, reach_mm = 5_000 }]"#,
                "",
            ),
            "`reach_mm` is only for",
        ),
        (
            self_ability(
                r#"[{ type = "Link", duration_ms = 6_000, redirect = { percent = 20 } }]"#,
                "",
            ),
            "a redirect to the `Caster` needs a target other than the caster",
        ),
        (
            friend(r#"[{ type = "Link", duration_ms = 6_000, redirect = { percent = 0 } }]"#),
            "redirect.percent",
        ),
        (
            self_ability(
                r#"[{ type = "Link", duration_ms = 6_000, echo_percent = 101, reach_mm = 5_000 }]"#,
                "",
            ),
            "echo_percent",
        ),
        (
            self_ability(
                r#"[{ type = "Link", one_per_caster = true, overheal = true }]"#,
                "",
            ),
            "a `one_per_caster` link is on one friend",
        ),
        (
            enemy(r#"[{ type = "Link", duration_ms = 6_000, overheal = true }]"#),
            "Link cannot target an `Enemy`",
        ),
        (
            self_ability(r#"[{ type = "SwapHealth" }]"#, ""),
            "a `SwapHealth` trades with one friend",
        ),
        (
            enemy(
                r#"[{ type = "Damage", amount = 10, categories = ["Shadow"], leech_percent = 301 }]"#,
            ),
            "leech_percent",
        ),
    ];
    for (ability, error) in cases {
        let errors = with_ability(&ability).expect_err(error);
        assert_error(&errors, &["immunity_probe", error]);
    }
    let conditional = friend(
        r#"[{ type = "Conditional", condition = { type = "CasterBehind" }, then = [{ type = "SwapHealth" }] }]"#,
    );
    let error = "cannot be conditional";
    assert_error(&with_ability(&conditional).expect_err(error), &[error]);
    // The redirect cap.
    assert_error(
        &with_rules("max_redirect_percent = 80", "max_redirect_percent = 0"),
        &["links.max_redirect_percent"],
    );
    // A guard share.
    assert_error(
        &with_summons(
            "attack = { reach_mm = 2_000, swing_ms = 1_500, damage = 600, categories = [\"Pet\"] }",
            "attack = { reach_mm = 2_000, swing_ms = 1_500, damage = 600, categories = [\"Pet\"] }\nguard = { percent = 101, range_mm = 10_000 }",
        ),
        &["guard.percent"],
    );
    assert_error(
        &with_summons(
            "attack = { reach_mm = 2_000, swing_ms = 1_500, damage = 600, categories = [\"Pet\"] }",
            "attack = { reach_mm = 2_000, swing_ms = 1_500, damage = 600, categories = [\"Pet\"] }\nguard = { percent = 40, range_mm = 0 }",
        ),
        &["guard.range_mm"],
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

/// Procs, ability modifiers and cooldown rules (ADR 0114) read into the
/// rules; each refuses what makes no sense.
#[test]
fn procs_modifiers_and_cooldown_rules_are_checked() {
    let proc = r#"[{ type = "Proc", duration_ms = 6_000, on = "OnHitTaken", to = "Other", once_per_unit = true, cooldown_ms = 1_000, effects = [{ type = "MovementSpeed", percent = -20, duration_ms = 2_000 }] }]"#;
    let data: &'static CombatData =
        Box::leak(Box::new(with_ability(&self_ability(proc, "")).unwrap()));
    let kit = ArenaKit::from_data(data);
    let probe = &kit.spells[data.spell_id("immunity_probe").unwrap().index()];
    let crate::spells::SpellEffect::Proc {
        duration_ticks,
        rule,
    } = &probe.effects[0]
    else {
        panic!("a proc: {:?}", probe.effects);
    };
    assert_eq!(*duration_ticks, ticks(6_000));
    assert_eq!(rule.cooldown_ticks, ticks(1_000));
    assert!(rule.once_per_unit);
    // Its effect follows it among the leaves, with an aura of its own.
    assert_eq!(probe.leaves().len(), 2);
    let refused = |effects: &str, more: &str, parts: &[&str]| {
        let errors = with_ability(&self_ability(effects, more)).expect_err("refused");
        assert_error(&errors, parts);
    };
    // No damage, moves or nested procs in a proc.
    refused(
        r#"[{ type = "Proc", duration_ms = 6_000, on = "OnHitTaken", effects = [{ type = "Damage", amount = 10, categories = ["Shadow"] }] }]"#,
        "",
        &["no damage (direct or over time), moves, procs"],
    );
    // A `Trigger` shield needs a proc on blows.
    refused(
        r#"[{ type = "Proc", duration_ms = 6_000, on = "OnParry", effects = [{ type = "Shield", amount = 0, duration_ms = 2_000, scale = { type = "Trigger", percent = 50 } }] }]"#,
        "",
        &["`Trigger` shield needs a proc on blows"],
    );
    refused(
        r#"[{ type = "Shield", amount = 0, duration_ms = 2_000, scale = { type = "Trigger", percent = 50 } }]"#,
        "",
        &["belongs in a `Proc`"],
    );
    // A cast proc lasts; `OnExpire` fires on its bearer.
    refused(
        r#"[{ type = "Proc", on = "OnHitTaken", effects = [{ type = "Heal", amount = 10 }] }]"#,
        "",
        &["`duration_ms` on an ability that is cast"],
    );
    refused(
        r#"[{ type = "Proc", duration_ms = 6_000, on = "OnExpire", to = "Other", effects = [{ type = "Heal", amount = 10 }] }]"#,
        "",
        &["fires once, on its `Bearer`"],
    );
    // Pet filters on pet hits only; `range_mm` with the lowest ally only.
    refused(
        r#"[{ type = "Proc", duration_ms = 6_000, on = "OnHitTaken", order = "Attack", effects = [{ type = "Heal", amount = 10 }] }]"#,
        "",
        &["`units` and `order` are for `OnPetHit`"],
    );
    refused(
        r#"[{ type = "Proc", duration_ms = 6_000, on = "OnHitTaken", to = "LowestHealthAlly", effects = [{ type = "Heal", amount = 10 }] }]"#,
        "",
        &["`range_mm` goes with"],
    );
    // A modifier that changes nothing, or costs beyond halving to nothing.
    refused(
        r#"[{ type = "ModifyAbilities", duration_ms = 6_000 }]"#,
        "",
        &["changes nothing"],
    );
    // Naming abilities is a change only when one has an `Empowered`
    // branch (Roar of the Stands' Vaulting Strike loads with the data).
    refused(
        r#"[{ type = "ModifyAbilities", duration_ms = 6_000, abilities = ["pulse"] }]"#,
        "",
        &["changes nothing"],
    );
    refused(
        r#"[{ type = "ModifyAbilities", duration_ms = 6_000, cost_percent = -150 }]"#,
        "",
        &["`cost_percent` is -150"],
    );
    // `Empowered` is a `Conditional`'s own condition only.
    refused(
        r#"[{ type = "Heal", amount = 10 }]"#,
        "conditions = [{ type = \"Empowered\" }]\n",
        &["`Empowered` is only"],
    );
    // A cooldown change needs `by_ms` or `reset`.
    refused(
        r#"[{ type = "ReduceCooldown", abilities = ["immunity_probe"] }]"#,
        "",
        &["needs `by_ms` or `reset = true`"],
    );
    // Charges recharge over a cooldown; a free cast is instant with one.
    refused(
        r#"[{ type = "Heal", amount = 10 }]"#,
        "charges = 2\n",
        &["`charges` recharge"],
    );
    refused(
        r#"[{ type = "Heal", amount = 10 }]"#,
        "free_at_aura = \"immunity_probe\"\n",
        &["`free_at_aura` is for"],
    );
    refused(
        r#"[{ type = "Heal", amount = 10 }]"#,
        "refund_on_kill = { within_ms = 1_000 }\n",
        &["`refund_on_kill` gives back"],
    );
    refused(
        r#"[{ type = "Heal", amount = 10 }]"#,
        "shared_cooldown = { abilities = [\"immunity_probe\"], ms = 1_000 }\n",
        &["names the ability itself"],
    );
    refused(
        r#"[{ type = "Heal", amount = 10 }]"#,
        "tags = [\"Bad Tag\"]\n",
        &["not a lowercase word"],
    );
    // An aura's end teleports to the companion only within a range, and
    // fires no cooldown change or refresh; no proc deals damage over time.
    refused(
        r#"[{ type = "Proc", duration_ms = 6_000, on = "OnExpire", effects = [{ type = "Teleport", to = "Companion" }] }]"#,
        "",
        &["`OnExpire` teleport to the companion"],
    );
    refused(
        r#"[{ type = "Proc", duration_ms = 6_000, on = "OnExpire", effects = [{ type = "ReduceCooldown", abilities = ["immunity_probe"], reset = true }] }]"#,
        "",
        &["on `OnExpire` heals, gains, buffs"],
    );
    refused(
        r#"[{ type = "Proc", duration_ms = 6_000, on = "OnHitTaken", to = "Other", effects = [{ type = "DamageOverTime", amount = 100, duration_ms = 4_000, tick_interval_ms = 1_000, categories = ["Poison"] }] }]"#,
        "",
        &["no damage (direct or over time)"],
    );
    // A cooldown modifier may not name an ability with charges.
    refused(
        r#"[{ type = "ModifyAbilities", duration_ms = 6_000, abilities = ["immunity_probe"], cooldown_ms = 500 }]"#,
        "charges = 2\n",
        &["which has charges"],
    );
}

/// A channel (ADR 0115) reads into the rules' `Channel`, its `on_complete`
/// leaves after its own effects'; each rule refuses what makes no sense.
#[test]
fn channels_read_and_are_checked() {
    let channel = |effects: &str, more: &str, rules: &str| {
        self_ability(effects, more).replace("cast_time_ms = 0", "cast_time_ms = 3_000")
            + &format!("\n[abilities.channel]\n{rules}\n")
    };
    let heal = r#"[{ type = "Heal", amount = 10 }]"#;
    let around = "\n[abilities.area]\nshape = { type = \"AroundCaster\", radius_mm = 6_000 }\naffects = \"Allies\"\nmax_targets = 3\n";
    let cleanse = r#"on_complete = [{ type = "Cleanse", types = ["Magic"], max = 1 }]"#;
    let data: &'static CombatData = Box::leak(Box::new(
        with_ability(
            &(channel(
                heal,
                "",
                &format!("pulses = 4\nmove_percent = 70\nfollow = false\n{cleanse}"),
            ) + around),
        )
        .unwrap(),
    ));
    let kit = ArenaKit::from_data(data);
    let probe = &kit.spells[data.spell_id("immunity_probe").unwrap().index()];
    let rules = probe.channel.as_ref().expect("a channel");
    assert_eq!(
        (rules.pulses, rules.move_percent, rules.follow),
        (4, 70, false)
    );
    assert!(matches!(
        rules.on_complete.as_slice(),
        [SpellEffect::Cleanse { .. }]
    ));
    assert_eq!(probe.cast_ticks, ticks(3_000));
    // Its completion's leaf follows the heal's.
    assert_eq!(probe.leaves().len(), 2);
    assert_eq!(probe.completion_leaf(), 1);
    // Without `move_percent` it walks at full speed and follows.
    let plain: &'static CombatData = Box::leak(Box::new(
        with_ability(&channel(heal, "", "pulses = 2")).unwrap(),
    ));
    let plain_kit = ArenaKit::from_data(plain);
    let plain_rules = plain_kit.spells[plain.spell_id("immunity_probe").unwrap().index()]
        .channel
        .clone()
        .expect("a channel");
    assert_eq!((plain_rules.move_percent, plain_rules.follow), (100, true));
    let refused = |ability: String, parts: &[&str]| {
        let errors = with_ability(&ability).expect_err("refused");
        assert_error(&errors, parts);
    };
    refused(channel(heal, "", "pulses = 0"), &["`channel.pulses` is 0"]);
    refused(
        self_ability(heal, "") + "\n[abilities.channel]\npulses = 2\n",
        &["lasts its `cast_time_ms`"],
    );
    refused(
        channel(heal, "", "pulses = 20").replace("cast_time_ms = 3_000", "cast_time_ms = 500"),
        &["more than one a tick"],
    );
    refused(
        channel(heal, "", "pulses = 2\nmove_percent = 70")
            .replace("cast_while_moving = true", "cast_while_moving = false"),
        &["`channel.move_percent` is for a channel with `cast_while_moving = true`"],
    );
    refused(
        channel(heal, "", "pulses = 2\nmove_percent = 0"),
        &["`channel.move_percent` is 0"],
    );
    refused(
        channel(heal, "", "pulses = 2\nfollow = false"),
        &["`channel.follow = false` is for an area around the caster"],
    );
    refused(
        channel(heal, "instant_in_stealth = true\n", "pulses = 2"),
        &["never `instant_in_stealth`"],
    );
    refused(
        channel(heal, "", "pulses = 2")
            .replace("target_type = \"Self\"", "target_type = \"Friendly\"")
            .replace("range_mm = 0", "range_mm = 30_000"),
        &["a channel at a unit or a point needs an `area`"],
    );
}

/// `IsCastTarget` (ADR 0115) reads as an area filter of an ability cast at
/// a unit, in an `Any` too, and is refused anywhere else: a cast gate, a
/// `Self` ability's area, a telegraph.
#[test]
fn is_cast_target_is_only_an_area_filter_at_a_unit() {
    let area = |filters: &str, more: &str| {
        format!(
            "\n[abilities.area]\nshape = {{ type = \"AroundCaster\", radius_mm = 4_000 }}\naffects = \"Enemies\"\nmax_targets = 3\n{more}filters = [{filters}]\n"
        )
    };
    let damage = r#"[{ type = "Damage", amount = 10, categories = ["Shadow"] }]"#;
    let at_enemy = |more: &str, filters: &str, area_more: &str| {
        self_ability(damage, more)
            .replace("target_type = \"Self\"", "target_type = \"Enemy\"")
            .replace("range_mm = 0", "range_mm = 4_000")
            .replace("cooldown_ms = 0", "cooldown_ms = 20_000")
            + &area(filters, area_more)
    };
    let filter =
        r#"{ type = "Any", conditions = [{ type = "IsCastTarget" }, { type = "TargetStunned" }] }"#;
    let data: &'static CombatData =
        Box::leak(Box::new(with_ability(&at_enemy("", filter, "")).unwrap()));
    let kit = ArenaKit::from_data(data);
    let probe = &kit.spells[data.spell_id("immunity_probe").unwrap().index()];
    assert!(matches!(
        probe.area.as_ref().unwrap().filters.as_slice(),
        [crate::spells::SpellCondition::Any(inner)]
            if inner[0] == crate::spells::SpellCondition::IsCastTarget
    ));
    let refused = |ability: String, parts: &[&str]| {
        let errors = with_ability(&ability).expect_err("refused");
        assert_error(&errors, parts);
    };
    refused(
        at_enemy("conditions = [{ type = \"IsCastTarget\" }]\n", filter, ""),
        &["`IsCastTarget` is only in an area's `filters`"],
    );
    refused(
        self_ability(damage, "cooldown_ms = 20_000\n").replace("cooldown_ms = 0\n", "")
            + &area(filter, ""),
        &["`IsCastTarget` needs an ability cast at a unit"],
    );
    refused(
        at_enemy("", filter, "delay_ms = 1_000\nwarn_ms = 500\n"),
        &["`IsCastTarget` is not for a telegraph or zone"],
    );
    // A `Conditional`'s own condition (amended for Twilight Reel, Nightblade
    // step a): the cast's target takes `then`, every other unit `else`; on
    // an ability cast at a unit acting as it lands.
    let branch = r#"[{ type = "Conditional", condition = { type = "IsCastTarget" }, then = [{ type = "Damage", amount = 20, categories = ["Shadow"] }], else = [{ type = "Damage", amount = 10, categories = ["Shadow"] }] }]"#;
    let at_enemy_branch = |area_more: &str| {
        self_ability(branch, "")
            .replace("target_type = \"Self\"", "target_type = \"Enemy\"")
            .replace("range_mm = 0", "range_mm = 4_000")
            .replace("cooldown_ms = 0", "cooldown_ms = 20_000")
            + &format!(
                "\n[abilities.area]\nshape = {{ type = \"AroundTarget\", radius_mm = 4_000 }}\naffects = \"Enemies\"\nmax_targets = 3\n{area_more}"
            )
    };
    let data: &'static CombatData =
        Box::leak(Box::new(with_ability(&at_enemy_branch("")).unwrap()));
    let kit = ArenaKit::from_data(data);
    let probe = &kit.spells[data.spell_id("immunity_probe").unwrap().index()];
    assert!(matches!(
        &probe.effects[0],
        crate::spells::SpellEffect::Conditional {
            condition: crate::spells::SpellCondition::IsCastTarget,
            ..
        }
    ));
    let needs = "`IsCastTarget` needs an ability cast at a unit, acting as it lands";
    refused(
        self_ability(branch, "cooldown_ms = 20_000\n").replace("cooldown_ms = 0\n", "")
            + "\n[abilities.area]\nshape = { type = \"AroundCaster\", radius_mm = 4_000 }\naffects = \"Enemies\"\nmax_targets = 3\n",
        &[needs],
    );
    refused(at_enemy_branch("delay_ms = 1_000\n"), &[needs]);
    // Inside an `Any` it is still refused (it reads only on its own).
    refused(
        at_enemy_branch("").replace(
            "condition = { type = \"IsCastTarget\" }",
            "condition = { type = \"Any\", conditions = [{ type = \"IsCastTarget\" }] }",
        ),
        &["`IsCastTarget` is only in an area's `filters`"],
    );
}

/// A spreading strain, a consume and a modifier's spread change (ADR 0116)
/// read into the rules as written; each refuses what makes no sense.
#[test]
fn spreading_and_consumes_read_and_are_checked() {
    let dot = r#"{ type = "DamageOverTime", amount = 10, duration_ms = 6_000, tick_interval_ms = 1_000, categories = ["Poison"] }"#;
    let consume = r#"{ type = "ConsumeAura", ability = "immunity_probe", percent = 150 }"#;
    let at_enemy = |effects: &str, more: &str| {
        self_ability(effects, more)
            .replace("target_type = \"Self\"", "target_type = \"Enemy\"")
            .replace("range_mm = 0", "range_mm = 30_000")
            .replace("dispel = \"Magic\"", "dispel = \"Poison\"")
    };
    let spread = |rule: &str| format!("spread = {{ {rule} }}\n");
    let full = "every_ms = 3_000, radius_mm = 5_000, max_hosts = 3, copy_max_ms = 4_000";
    let data: &'static CombatData = Box::leak(Box::new(
        with_ability(&at_enemy(&format!("[{dot}, {consume}]"), &spread(full))).unwrap(),
    ));
    let kit = ArenaKit::from_data(data);
    let id = data.spell_id("immunity_probe").unwrap();
    let probe = &kit.spells[id.index()];
    assert_eq!(
        probe.spread,
        Some(crate::spells::Spread {
            every_ticks: ticks(3_000),
            radius_mm: 5_000,
            max_hosts: 3,
            copy_max_ticks: Some(ticks(4_000)),
        })
    );
    assert_eq!(
        probe.effects[1],
        SpellEffect::ConsumeAura {
            spell: id,
            percent: 150
        }
    );
    let refused = |ability: String, parts: &[&str]| {
        let errors = with_ability(&ability).expect_err("refused");
        assert_error(&errors, parts);
    };
    let strain = |rule: &str| at_enemy(&format!("[{dot}]"), &spread(rule));
    refused(
        strain("every_ms = 3_000, radius_mm = 5_000, max_hosts = 1"),
        &["`spread.max_hosts` is 1, must be 2 to 3"],
    );
    refused(
        strain("every_ms = 3_000, radius_mm = 5_000, max_hosts = 4"),
        &["`spread.max_hosts` is 4, must be 2 to 3"],
    );
    refused(
        strain("every_ms = 50, radius_mm = 5_000, max_hosts = 3"),
        &["`spread.every_ms` 50 ms is not a whole number of ticks"],
    );
    refused(
        strain("every_ms = 3_000, radius_mm = 0, max_hosts = 3"),
        &["`spread.radius_mm` is 0"],
    );
    refused(
        self_ability(
            r#"[{ type = "Heal", amount = 10 }]"#,
            &spread("every_ms = 3_000, radius_mm = 5_000, max_hosts = 3"),
        ),
        &["`spread` is for a cast ability that leaves debuffs on enemies"],
    );
    refused(
        at_enemy(
            &format!(r#"[{dot}, {{ type = "ApplyCC", category = "Root", duration_ms = 2_000 }}]"#),
            &spread("every_ms = 3_000, radius_mm = 5_000, max_hosts = 3"),
        ),
        &["a spreading ability leaves no crowd control"],
    );
    // Consumes.
    refused(
        at_enemy(&format!("[{dot}, {}]", consume.replace("150", "0")), ""),
        &["`percent` is 0, must be 1 to 500"],
    );
    refused(
        self_ability(&format!("[{consume}]"), ""),
        &["ConsumeAura needs `target_type = \"Enemy\"`"],
    );
    refused(
        at_enemy(
            &format!("[{}]", consume.replace("immunity_probe", "nothing")),
            "",
        ),
        &["`ability` names `nothing`, which no class file defines"],
    );
    refused(
        at_enemy(
            &format!(r#"[{{ type = "Damage", amount = 10, categories = ["Poison"] }}, {consume}]"#),
            "",
        ),
        &["`ConsumeAura` names `immunity_probe`, which deals no damage over time"],
    );
    // A modifier's spread change names a spreading ability.
    let toll = |change: &str, names: &str| {
        self_ability(
            &format!(
                r#"[{{ type = "ModifyAbilities", duration_ms = 10_000, abilities = ["NAMES"], spread = {{ {change} }} }}]"#
            ),
            "",
        )
        .replace("immunity_probe", "toll_probe")
        .replace("Immunity Probe", "Toll Probe")
        .replace("NAMES", names)
            + &strain("every_ms = 3_000, radius_mm = 5_000, max_hosts = 3")
    };
    let data: &'static CombatData = Box::leak(Box::new(
        with_ability(&toll(
            "every_ms = 1_000, radius_mm = 8_000",
            "immunity_probe",
        ))
        .unwrap(),
    ));
    let kit = ArenaKit::from_data(data);
    let toll_spell = &kit.spells[data.spell_id("toll_probe").unwrap().index()];
    assert!(matches!(
        &toll_spell.effects[..],
        [SpellEffect::ModifyAbilities { modify, .. }]
            if modify.spread_every_ticks == Some(ticks(1_000))
                && modify.spread_radius_mm == Some(8_000)
    ));
    refused(toll("", "immunity_probe"), &["`spread` changes nothing"]);
    refused(
        toll("every_ms = 1_000", "toll_probe"),
        &["`spread` changes abilities that spread"],
    );
}

/// An anchor kind and the abilities that open, use and collapse it (ADR
/// 0117), added to the fixture's test class.
const ANCHORS: &str = r#"
[[anchors]]
id = "rift"
name = "Rift"
lifetime_ms = 15_000
cap = 2
cap_raised_by = [{ ability = "bulwark", add = 1 }]
model = "tear"

[[abilities]]
id = "score"
name = "Score"
target_type = "Ground"
resource = "None"
resource_cost = 0
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 30_000
cast_while_moving = true
school = "Nature"
effects = [{ type = "OpenAnchor", anchor = "rift" }]

[abilities.area]
shape = { type = "AtPoint", radius_mm = 1_000 }
affects = "Allies"
max_targets = 1

[[abilities]]
id = "mark_rift"
name = "Mark Rift"
target_type = "Enemy"
resource = "None"
resource_cost = 0
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 30_000
cast_while_moving = true
school = "Nature"
effects = [{ type = "OpenAnchor", anchor = "rift", at = "Target" }]

[[abilities]]
id = "stepthrough"
name = "Stepthrough"
target_type = "Self"
resource = "None"
resource_cost = 0
cast_time_ms = 0
cooldown_ms = 20_000
gcd = "Off"
range_mm = 0
cast_while_moving = true
school = "Nature"
anchor = { kind = "rift", within_mm = 30_000, consume = true, required = false }
effects = [{ type = "Teleport", to = "Anchor", distance_mm = 10_000 }]

[[abilities]]
id = "misplace"
name = "Misplace"
target_type = "Enemy"
resource = "None"
resource_cost = 0
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 30_000
cast_while_moving = true
school = "Nature"
anchor = { kind = "rift", within_mm = 20_000, from = "Target", consume = true }
effects = [{ type = "TeleportTarget", to = "Anchor" }]

[[abilities]]
id = "collapse"
name = "Collapse"
target_type = "Self"
resource = "None"
resource_cost = 0
cast_time_ms = 0
cooldown_ms = 15_000
gcd = "Normal"
range_mm = 0
cast_while_moving = true
school = "Nature"
anchor = { kind = "rift", pick = "All", consume = true }
effects = [{ type = "Damage", amount = 100, categories = ["Physical"] }]

[abilities.area]
shape = { type = "AroundAnchors", radius_mm = 5_000 }
affects = "Enemies"
max_targets = 3
delay_ms = 400
"#;

fn anchors_texts() -> [String; 2] {
    [
        FIXTURE_CLASSES[PD].to_owned(),
        format!("{}{ANCHORS}", FIXTURE_CLASSES[TEST]),
    ]
}

/// The anchors fixture with one edit to its test class.
fn with_anchors(from: &str, to: &str) -> Vec<String> {
    let [pd, test] = anchors_texts();
    load(FIXTURE_COMBAT, [&pd, &edit(&test, from, to)]).expect_err("the edit must be rejected")
}

#[test]
fn anchors_load_into_the_registry_and_their_uses_into_the_spells() {
    use crate::anchors::{AnchorAt, AnchorFrom, AnchorKind, AnchorPick, AnchorUse};
    use crate::spells::SpellEffect;
    let [pd, test] = anchors_texts();
    let data: &'static CombatData = Box::leak(Box::new(
        load(FIXTURE_COMBAT, [&pd, &test]).expect("the anchors load"),
    ));
    assert_eq!(data.anchors().len(), 1);
    assert_eq!(data.anchor_index("rift"), Some(0));
    let kit = ArenaKit::from_data(data);
    let rift = &kit.anchors[0];
    assert_eq!(rift.lifetime_ticks, 450);
    assert_eq!(rift.cap, 2);
    let id = |key: &str| data.spell_id(key).unwrap();
    assert_eq!(rift.cap_raised_by, vec![(id("bulwark"), 1)]);
    assert_eq!(rift.max_cap(), 3);
    assert_eq!(
        kit.spells[id("score").index()].effects,
        vec![SpellEffect::OpenAnchor {
            kind: AnchorKind(0),
            at: AnchorAt::Point,
        }]
    );
    assert_eq!(
        kit.spells[id("mark_rift").index()].effects,
        vec![SpellEffect::OpenAnchor {
            kind: AnchorKind(0),
            at: AnchorAt::Target,
        }]
    );
    assert_eq!(
        kit.spells[id("misplace").index()].anchor,
        Some(AnchorUse {
            kind: AnchorKind(0),
            pick: AnchorPick::Newest,
            within_mm: 20_000,
            from: AnchorFrom::Target,
            consume: true,
            required: true,
        })
    );
    let step = &kit.spells[id("stepthrough").index()];
    assert!(!step.anchor.unwrap().required);
    let collapse = &kit.spells[id("collapse").index()];
    assert_eq!(collapse.anchor.unwrap().pick, AnchorPick::All);
    let area = collapse.area.as_ref().unwrap();
    assert!(area.around_anchors());
    // Its anchors flare instead of a marker: no telegraph, no kit area.
    assert!(!area.lingers());
    assert_eq!(area.delay_ticks, 12);
}

#[test]
fn impossible_anchors_and_anchor_uses_are_rejected() {
    let at = |id: &str| format!("anchor `{id}`");
    assert_error(
        &with_anchors("lifetime_ms = 15_000", "lifetime_ms = 0"),
        &[&at("rift"), "lifetime_ms"],
    );
    assert_error(
        &with_anchors("lifetime_ms = 15_000", "lifetime_ms = 90_000"),
        &[&at("rift"), "lifetime_ms"],
    );
    assert_error(&with_anchors("cap = 2", "cap = 0"), &[&at("rift"), "cap"]);
    // Past the most one fighter holds, with its raise.
    assert_error(
        &with_anchors("cap = 2", "cap = 4"),
        &[&at("rift"), "MAX_FIGHTER_ANCHORS"],
    );
    assert_error(
        &with_anchors(r#"ability = "bulwark""#, r#"ability = "nothing""#),
        &[&at("rift"), "nothing"],
    );
    assert_error(
        &with_anchors(r#"model = "tear""#, r#"model = "Tear!""#),
        &[&at("rift"), "model"],
    );
    // An unknown kind, opened or used.
    assert_error(
        &with_anchors(
            r#"effects = [{ type = "OpenAnchor", anchor = "rift" }]"#,
            r#"effects = [{ type = "OpenAnchor", anchor = "ghost" }]"#,
        ),
        &["`score`", "ghost"],
    );
    assert_error(
        &with_anchors(
            r#"anchor = { kind = "rift", pick = "All""#,
            r#"anchor = { kind = "ghost", pick = "All""#,
        ),
        &["`collapse`", "ghost"],
    );
    // At the point only for a ground ability; at the target only for one
    // cast at a unit.
    assert_error(
        &with_anchors(
            r#"anchor = "rift", at = "Target" }"#,
            r#"anchor = "rift", at = "Point" }"#,
        ),
        &["`mark_rift`", "Ground"],
    );
    // Only among the ability's own effects, once.
    assert_error(
        &with_anchors(
            r#"effects = [{ type = "OpenAnchor", anchor = "rift", at = "Target" }]"#,
            r#"effects = [{ type = "Conditional", condition = { type = "TargetStunned" }, then = [{ type = "OpenAnchor", anchor = "rift", at = "Target" }] }]"#,
        ),
        &["`mark_rift`", "own `effects`"],
    );
    // A rule for an instant ability, measured from a target it has, `All`
    // for an area around the anchors, and a use for it.
    assert_error(
        &with_anchors(
            r#"range_mm = 0
cast_while_moving = true
school = "Nature"
anchor = { kind = "rift", within_mm = 30_000"#,
            r#"range_mm = 0
cast_while_moving = true
school = "Nature"
anchor = { kind = "rift", from = "Target", within_mm = 30_000"#,
        ),
        &["`stepthrough`", "from"],
    );
    assert_error(
        &with_anchors(
            r#"within_mm = 20_000, from = "Target", consume = true }"#,
            r#"within_mm = 20_000, from = "Target", consume = true, pick = "All" }"#,
        ),
        &["`misplace`", "All"],
    );
    assert_error(
        &with_anchors(
            r#"effects = [{ type = "TeleportTarget", to = "Anchor" }]"#,
            r#"effects = [{ type = "TeleportTarget", offset_mm = 3_000 }]"#,
        ),
        &["`misplace`", "uses no anchor"],
    );
    assert_error(
        &with_anchors(
            r#"anchor = { kind = "rift", within_mm = 20_000, from = "Target", consume = true }
"#,
            "",
        ),
        &["`misplace`", "needs an `anchor` rule"],
    );
    // Anchors that flare close as their area acts.
    assert_error(
        &with_anchors(
            r#"anchor = { kind = "rift", pick = "All", consume = true }"#,
            r#"anchor = { kind = "rift", pick = "All" }"#,
        ),
        &["`collapse`", "consume = true"],
    );
    assert_error(
        &with_anchors(
            r#"effects = [{ type = "TeleportTarget", to = "Anchor" }]"#,
            r#"effects = [{ type = "TeleportTarget", to = "Anchor", offset_mm = 1_000 }]"#,
        ),
        &["`misplace`", "offset_mm"],
    );
}

#[test]
fn control_behaviours_and_borrowed_auras_load_and_bad_ones_are_rejected() {
    use crate::spells::{Breaks, Control, FleeFrom, Motion};
    let fear = r#"{ type = "ApplyCC", category = "Fear", duration_ms = 4_000 }"#;
    let fear_with = |extra: &str| {
        format!(r#"{{ type = "ApplyCC", category = "Fear", duration_ms = 4_000, {extra} }}"#)
    };
    // An override loads into the rules beside the category's defaults.
    let mut texts = FIXTURE_CLASSES.map(str::to_owned);
    texts[TEST] = edit(
        &texts[TEST],
        fear,
        &fear_with(
            r#"motion = "Still", breaks = { type = "Threshold", percent = 20, grace_ms = 1_000 }, immune = { to = ["Damage"], untargetable = true }, cure_own_periodic = true"#,
        ),
    );
    texts[TEST].push_str(&area_ability(
        "Ground",
        15_000,
        "[]",
        &flask_area(r#"{ type = "ApplyAura", ability = "blight", effect = 0 }"#),
    ));
    let data: &'static CombatData = Box::leak(Box::new(
        load(FIXTURE_COMBAT, [&texts[PD], &texts[TEST]]).expect("the overrides load"),
    ));
    let kit = ArenaKit::from_data(data);
    let id = |key: &str| data.spell_id(key).unwrap();
    let SpellEffect::CrowdControl { rules, .. } = kit.spells[id("dread").index()].effects[0] else {
        panic!("dread fears");
    };
    assert_eq!(rules.motion, Motion::Still);
    assert_eq!(
        rules.breaks,
        Breaks::Threshold {
            percent: 20,
            grace_ticks: crate::data::ticks(1_000)
        }
    );
    assert!(rules.immunity.damage && rules.immunity.untargetable && !rules.immunity.harmful);
    assert!(rules.cure_own_periodic);
    assert_eq!(rules.flee_from, FleeFrom::Caster);
    let SpellEffect::CrowdControl { rules, .. } = kit.spells[id("clout").index()].effects[0] else {
        panic!("clout stuns");
    };
    assert_eq!(rules, data.rules().controls.default_rules(Control::Stun));
    assert_eq!(
        *kit.spells[id("area_probe").index()].leaves()[0],
        SpellEffect::ApplyAura {
            spell: id("blight"),
            effect: 0
        }
    );

    // Motions a category cannot have, a flight's source without a flight,
    // a companion without a relay, thresholds out of range, an empty
    // immunity.
    let bad = |extra: &str| with_class(TEST, fear, &fear_with(extra));
    assert_error(&bad(r#"motion = "Free""#), &["`dread`", "motion", "Free"]);
    assert_error(
        &with_class(
            TEST,
            r#"category = "Root", duration_ms = 4_000 }"#,
            r#"category = "Root", duration_ms = 4_000, motion = "Flee" }"#,
        ),
        &["`thornbind`", "motion", "Root"],
    );
    assert_error(
        &with_class(
            TEST,
            r#"category = "Silence", duration_ms = 3_000 }"#,
            r#"category = "Silence", duration_ms = 3_000, motion = "Still" }"#,
        ),
        &["`hush`", "motion", "Silence"],
    );
    assert_error(
        &bad(r#"motion = "Still", flee_from = "Caster""#),
        &["`dread`", "flee_from"],
    );
    assert_error(
        &bad(r#"flee_from = "Companion""#),
        &["`dread`", "Companion", "relay"],
    );
    assert_error(
        &bad(r#"breaks = { type = "Threshold", percent = 0, grace_ms = 500 }"#),
        &["`dread`", "breaks.percent"],
    );
    assert_error(
        &bad(r#"breaks = { type = "Threshold", percent = 101, grace_ms = 500 }"#),
        &["`dread`", "breaks.percent"],
    );
    // A grace shorter than the control, its own or the category's.
    assert_error(
        &bad(r#"breaks = { type = "Threshold", percent = 15, grace_ms = 4_000 }"#),
        &["`dread`", "grace", "shorter than `duration_ms` 4000"],
    );
    assert_error(
        &with_class(
            TEST,
            fear,
            r#"{ type = "ApplyCC", category = "Fear", duration_ms = 500 }"#,
        ),
        &["`dread`", "grace", "category's default"],
    );
    assert_error(
        &bad(r#"immune = { pause_periodic = true }"#),
        &["`dread`", "immune"],
    );
    assert_error(
        &bad(r#"immune = { to = ["Damage"], category = "Shadow" }"#),
        &["`dread`", "immune.category"],
    );
    // The category defaults are checked as well.
    assert_error(
        &with_rules(
            "[controls.root]\nmotion = \"Still\"",
            "[controls.root]\nmotion = \"Flee\"",
        ),
        &["controls.root", "motion"],
    );
    assert_error(
        &with_rules(
            "[controls.fear]\nmotion = \"Flee\"\nbreaks = { type = \"Threshold\", percent = 15",
            "[controls.fear]\nmotion = \"Flee\"\nbreaks = { type = \"Threshold\", percent = 0",
        ),
        &["controls.fear", "breaks.percent"],
    );

    // A borrowed aura lands from a zone's rule or the ability's own
    // effects (amended for Hollow Rend, Nightblade step a), never from a
    // proc; it names an ability that exists, an effect of it that is a
    // plain lasting one, harmful toward enemies only.
    let slow = r#"effects = [{ type = "MovementSpeed", percent = -50, duration_ms = 6_000 }]"#;
    let own = r#"effects = [{ type = "ApplyAura", ability = "blight", effect = 0 }]"#;
    let data: &'static CombatData = Box::leak(Box::new(
        load(
            FIXTURE_COMBAT,
            [FIXTURE_CLASSES[PD], &edit(FIXTURE_CLASSES[TEST], slow, own)],
        )
        .expect("an ability's own borrowed aura"),
    ));
    let kit = ArenaKit::from_data(data);
    assert_eq!(
        kit.spells[data.spell_id("hobble").unwrap().index()].effects,
        [SpellEffect::ApplyAura {
            spell: data.spell_id("blight").unwrap(),
            effect: 0
        }]
    );
    let in_proc = r#"[{ type = "Proc", duration_ms = 6_000, on = "OnHitTaken", to = "Other", effects = [{ type = "ApplyAura", ability = "blight", effect = 0 }] }]"#;
    assert_error(
        &with_ability(&self_ability(in_proc, "")).unwrap_err(),
        &[
            "`immunity_probe`",
            "ApplyAura",
            "own effects or a ground zone's rule",
        ],
    );
    let on_self = r#"[{ type = "ApplyAura", ability = "blight", effect = 0 }]"#;
    assert_error(
        &with_ability(&self_ability(on_self, "")).unwrap_err(),
        &[
            "`immunity_probe`",
            "ApplyAura",
            "harms: it reaches enemies only",
        ],
    );
    let borrow = |ability: &str, effect: u8| {
        with_ability(&area_ability(
            "Ground",
            15_000,
            "[]",
            &flask_area(&format!(
                r#"{{ type = "ApplyAura", ability = "{ability}", effect = {effect} }}"#
            )),
        ))
        .unwrap_err()
    };
    let probe = ["`area_probe`", "ApplyAura"];
    assert_error(&borrow("nothing", 0), &[probe[0], probe[1], "nothing"]);
    assert_error(&borrow("blight", 1), &[probe[0], probe[1], "effect 1"]);
    assert_error(&borrow("clout", 0), &[probe[0], probe[1], "clout"]);
    assert_error(&borrow("wellspring", 0), &[probe[0], "wellspring", "helps"]);
}

/// A ground zone on enemies whose `Tick` rule holds `effect`.
fn flask_area(effect: &str) -> String {
    format!(
        r#"{{ shape = {{ type = "AtPoint", radius_mm = 6_000 }}, affects = "Enemies", max_targets = 3, zone = {{ duration_ms = 6_000, interval_ms = 1_000, rules = [{{ when = "Tick", effects = [{effect}] }}] }} }}"#
    )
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

/// Tooltip templates (ADR 0121): read as written, and refused when the page
/// could not fill them from the ability's own data.
#[test]
fn tooltip_templates_are_checked() {
    let at = "icon_id = \"pulse\"\n";
    let with_tooltip = |template: &str| {
        edit(
            FIXTURE_CLASSES[PD],
            at,
            &format!("{at}tooltip = \"{template}\"\n"),
        )
    };
    // Every kind of placeholder the fixture's Pulse has: bare, by effect,
    // and the ability's own numbers.
    let good = "Deals {damage} ({damage.1}) {category} damage within {range}, {cost}, {cooldown}, {school}.";
    let text = with_tooltip(good);
    let data = load(FIXTURE_COMBAT, [&text, FIXTURE_CLASSES[TEST]]).expect("a good template");
    let pulse = data.ability(data.spell_id("pulse").unwrap());
    assert_eq!(pulse.tooltip.as_deref(), Some(good));
    // None by default: the page describes it from its effects.
    let mend = data.ability(data.spell_id("mend").unwrap());
    assert_eq!(mend.tooltip, None);
    for (template, expected) in [
        ("{nonsense}", "unknown placeholder `{nonsense}`"),
        ("{Damage}", "unknown placeholder `{Damage}`"),
        (
            "{damage.2}",
            "`{damage.2}`: the ability has 1 effect(s), not 2",
        ),
        ("{duration.1}", "`{duration.1}`: effect 1 has no duration"),
        ("{damage.0}", "an effect number counts from 1"),
        ("{damage.x}", "an effect number counts from 1"),
        ("{heal}", "`{heal}`: no effect of the ability has a heal"),
        ("{control}", "no effect of the ability has a control"),
        ("{cast}", "`{cast}`: the ability has no cast"),
        ("{area}", "the ability has no area"),
        ("{range.1}", "`range` is the ability's, not an effect's"),
        ("Deals {damage", "has a `{` without its `}`"),
        ("Deals damage}", "has a `}` without its `{`"),
        ("{da{mage}", "has a `{` without its `}`"),
        (" ", "is empty"),
    ] {
        let errors = load(
            FIXTURE_COMBAT,
            [&with_tooltip(template), FIXTURE_CLASSES[TEST]],
        )
        .expect_err(template);
        assert_error(&errors, &["ability `pulse`", "`tooltip`", expected]);
    }
    let long = "a".repeat(crate::tooltip::MAX_TOOLTIP_CHARS + 1);
    assert_error(
        &load(
            FIXTURE_COMBAT,
            [&with_tooltip(&long), FIXTURE_CLASSES[TEST]],
        )
        .expect_err("too long"),
        &["`tooltip`", "is longer than"],
    );
    // A control's placeholders on the test class's Clout: its kind, its
    // diminishing returns, when damage breaks it and its own dispel type.
    let clout = edit(
        FIXTURE_CLASSES[TEST],
        "id = \"clout\"\nname = \"Clout\"\n",
        "id = \"clout\"\nname = \"Clout\"\ntooltip = \"{control.1} for {duration}, {dr}; {breaks}; {dispel}.\"\n",
    );
    load(FIXTURE_COMBAT, [FIXTURE_CLASSES[PD], &clout]).expect("a control's template");
    // A bare total never adds damage and healing over time; a number names
    // one. (No valid ability mixes them today: checked on the ability alone.)
    let mixed: AbilityData = toml::from_str(concat!(
        "id = \"mixed\"\nname = \"Mixed\"\ntarget_type = \"Enemy\"\nresource = \"None\"\n",
        "resource_cost = 0\ncast_time_ms = 0\ncooldown_ms = 0\ngcd = \"Normal\"\n",
        "range_mm = 5_000\ncast_while_moving = true\nschool = \"Alchemy\"\neffects = [\n",
        "  { type = \"DamageOverTime\", amount = 5, duration_ms = 2_000, tick_interval_ms = 1_000, categories = [\"Poison\"] },\n",
        "  { type = \"HealOverTime\", amount = 5, duration_ms = 2_000, tick_interval_ms = 1_000 },\n]\n",
    ))
    .expect("an ability");
    let errors = crate::tooltip::check("{total}", &mixed, None);
    assert!(
        errors
            .iter()
            .any(|e| e.contains("damage and healing over time")),
        "{errors:?}"
    );
    assert!(crate::tooltip::check("{total.1}, {total.2}", &mixed, None).is_empty());
}

/// The placeholders Phase 3 Gladiator step f added (ADR 0121, amended):
/// resource gains, a gain rate, a purge, a conditional's two amounts, a
/// cast gate's thresholds and a class gain its aura turns on. Checked on
/// synthetic abilities; the page's filler has the same tests.
#[test]
fn tooltip_templates_read_gains_branches_and_thresholds() {
    let ability = |effects: &str, extra: &str| -> AbilityData {
        toml::from_str(&format!(
            "id = \"probe\"\nname = \"Probe\"\ntarget_type = \"Enemy\"\nresource = \"None\"\n\
             resource_cost = 0\ncast_time_ms = 0\ncooldown_ms = 0\ngcd = \"Normal\"\n\
             range_mm = 5_000\ncast_while_moving = true\nschool = \"Alchemy\"\n{extra}effects = [\n{effects}]\n"
        ))
        .expect("an ability")
    };
    let ok = |template: &str, probe: &AbilityData, class: Option<&ClassData>| {
        let errors = crate::tooltip::check(template, probe, class);
        assert!(errors.is_empty(), "{template}: {errors:?}");
    };
    let refused =
        |template: &str, probe: &AbilityData, class: Option<&ClassData>, expected: &str| {
            let errors = crate::tooltip::check(template, probe, class);
            assert!(
                errors.iter().any(|e| e.contains(expected)),
                "{template}: {errors:?}"
            );
        };
    // A gain: its own, or a proc's.
    let gains = ability(
        concat!(
            "  { type = \"GainResource\", resource = \"Mana\", amount = 5 },\n",
            "  { type = \"Proc\", duration_ms = 2_000, on = \"OnParry\", effects = [{ type = \"GainResource\", resource = \"Mana\", amount = 3 }] },\n",
            "  { type = \"ResourceRates\", resource = \"Mana\", duration_ms = 2_000, gain_percent = 50 },\n",
            "  { type = \"ResourceRates\", resource = \"Mana\", duration_ms = 2_000, regen_percent = 50 },\n",
            "  { type = \"Purge\", types = [\"Magic\"], priority = [\"Buffs\"], max = 1 },\n",
        ),
        "",
    );
    ok(
        "{gain} {gain.1} {gain.2} {rate} {rate.3} {purge} {purge.5}",
        &gains,
        None,
    );
    refused("{gain.3}", &gains, None, "effect 3 has no gain");
    // A regeneration change is not a gain rate.
    refused("{rate.4}", &gains, None, "effect 4 has no rate");
    refused(
        "{then}",
        &gains,
        None,
        "no effect of the ability has a then",
    );
    // A conditional's two amounts and its blows' categories; a branch
    // without an amount has none.
    let branches = ability(
        concat!(
            "  { type = \"Conditional\", condition = { type = \"TargetStunned\" }, then = [{ type = \"Damage\", amount = 9, categories = [\"Physical\"] }], else = [{ type = \"Heal\", amount = 4 }] },\n",
            "  { type = \"Conditional\", condition = { type = \"Empowered\" }, then = [{ type = \"Damage\", amount = 2, categories = [\"Shadow\"] }] },\n",
        ),
        "conditions = [{ type = \"Any\", conditions = [{ type = \"TargetHealthAbove\", percent = 80 }, { type = \"TargetHealthBelow\", percent = 20 }] }]\n",
    );
    ok(
        "{then} {else} {then.2} {category} {category.2} above {above}, below {below}",
        &branches,
        None,
    );
    refused("{else.2}", &branches, None, "effect 2 has no else");
    refused("{above}", &gains, None, "the ability has no above");
    refused("{below}", &gains, None, "the ability has no below");
    // A class gain its aura turns on: only with the class, and only a rule
    // naming this ability.
    refused("{aura_gain}", &gains, None, "the ability has no aura_gain");
    let mut class = fixture().classes()[TEST].clone();
    refused(
        "{aura_gain}",
        &gains,
        Some(&class),
        "the ability has no aura_gain",
    );
    let rule = |field: &str| -> GainData {
        toml::from_str(&format!(
            "trigger = \"OnDamageTaken\"\namount = 5\n{field} = \"probe\"\n"
        ))
        .expect("a gain")
    };
    for field in ["while_aura", "from_aura"] {
        class.resources[0].gains = vec![rule(field)];
        ok("{aura_gain}", &gains, Some(&class));
    }
    refused(
        "{aura_gain.1}",
        &gains,
        Some(&class),
        "is the ability's, not an effect's",
    );
    // A channel's walking speed: only on a channel cast while moving.
    let spin = ability(
        "  { type = \"Damage\", amount = 9, categories = [\"Physical\"] },\n",
        "",
    );
    refused("{move}", &spin, None, "the ability has no move");
    let mut walked = spin.clone();
    walked.channel = Some(toml::from_str("pulses = 4\nmove_percent = 70\n").expect("a channel"));
    ok("{move} {pulses}", &walked, None);
    walked.cast_while_moving = false;
    refused("{move}", &walked, None, "the ability has no move");
    // `{category}` reads a branch's blows; a branch without one has none.
    let healing = ability(
        "  { type = \"Conditional\", condition = { type = \"TargetStunned\" }, then = [{ type = \"Heal\", amount = 4 }] },\n",
        "",
    );
    refused(
        "{category}",
        &healing,
        None,
        "no effect of the ability has a category",
    );
}

/// The placeholders Nightblade step a added (ADR 0121, amended): a
/// branch's resource gain for `{then}` and `{else}` (Moonless Hour's
/// doubled builder Dread), a finisher's growth per point spent and its
/// control steps. Synthetic abilities; the page's filler has the same
/// tests.
#[test]
fn tooltip_templates_read_branch_gains_and_finisher_growth() {
    let ability = |effects: &str, extra: &str| -> AbilityData {
        toml::from_str(&format!(
            "id = \"probe\"\nname = \"Probe\"\ntarget_type = \"Enemy\"\nresource = \"None\"\n\
             resource_cost = 0\ncast_time_ms = 0\ncooldown_ms = 0\ngcd = \"Normal\"\n\
             range_mm = 5_000\ncast_while_moving = true\nschool = \"Alchemy\"\n{extra}effects = [\n{effects}]\n"
        ))
        .expect("an ability")
    };
    let check = |template: &str, probe: &AbilityData| crate::tooltip::check(template, probe, None);
    let gains = ability(
        "  { type = \"Conditional\", condition = { type = \"CasterHasAura\", ability = \"mend\" }, then = [{ type = \"GainResource\", resource = \"Mana\", amount = 4 }], else = [{ type = \"GainResource\", resource = \"Mana\", amount = 2 }] },\n",
        "",
    );
    assert!(check("{then} {else} {then.1}", &gains).is_empty());
    let finisher = ability(
        concat!(
            "  { type = \"Damage\", amount = 0, per_spent = 60, categories = [\"Physical\"] },\n",
            "  { type = \"DamageOverTime\", amount = 0, per_spent = 12, duration_ms = 12_000, tick_interval_ms = 2_000, categories = [\"Shadow\"] },\n",
            "  { type = \"ApplyCC\", category = \"Stun\", duration_ms = 3_000, per_spent_steps = [{ at_least = 70, add_ms = 1_000 }] },\n",
        ),
        "spend_all = { resource = \"Mana\", min = 40 }\n",
    );
    assert!(
        check(
            "{per_spent} {per_spent.1} {per_spent.2} {steps} {steps.3}",
            &finisher
        )
        .is_empty()
    );
    for (template, expected) in [
        ("{per_spent.3}", "effect 3 has no per_spent"),
        ("{steps.1}", "effect 1 has no steps"),
    ] {
        let errors = check(template, &finisher);
        assert!(
            errors.iter().any(|e| e.contains(expected)),
            "{template}: {errors:?}"
        );
    }
    // Without `spend_all` nothing grows.
    let mut plain = finisher.clone();
    plain.spend_all = None;
    for template in ["{per_spent}", "{steps}"] {
        assert!(!check(template, &plain).is_empty(), "{template}");
    }
}

/// The placeholders Nightblade step f added (ADR 0121, amended): a
/// regeneration change, a teleport's offset, a link's redirect, a
/// stealth's numbers (and its movement change under `{percent}`), the
/// cooldown in combat, a summoned unit's lifetime, mirror share and leash
/// from its class's units, and a zone's time and rule percent. Synthetic
/// abilities; the page's filler has the same tests.
#[test]
fn tooltip_templates_read_stealth_links_summons_and_zones() {
    let ability = |effects: &str, extra: &str| -> AbilityData {
        toml::from_str(&format!(
            "id = \"probe\"\nname = \"Probe\"\ntarget_type = \"Enemy\"\nresource = \"None\"\n\
             resource_cost = 0\ncast_time_ms = 0\ncooldown_ms = 0\ngcd = \"Normal\"\n\
             range_mm = 5_000\ncast_while_moving = true\nschool = \"Alchemy\"\n{extra}effects = [\n{effects}]\n"
        ))
        .expect("an ability")
    };
    let ok = |template: &str, probe: &AbilityData, class: Option<&ClassData>| {
        let errors = crate::tooltip::check(template, probe, class);
        assert!(errors.is_empty(), "{template}: {errors:?}");
    };
    let refused =
        |template: &str, probe: &AbilityData, class: Option<&ClassData>, expected: &str| {
            let errors = crate::tooltip::check(template, probe, class);
            assert!(
                errors.iter().any(|e| e.contains(expected)),
                "{template}: {errors:?}"
            );
        };
    let kit = ability(
        concat!(
            "  { type = \"ResourceRates\", resource = \"Mana\", duration_ms = 2_000, regen_percent = 50 },\n",
            "  { type = \"Teleport\", to = \"BehindTarget\", offset_mm = 1_500 },\n",
            "  { type = \"Link\", duration_ms = 6_000, redirect = { percent = 30 } },\n",
            "  { type = \"Stealth\", combat_duration_ms = 6_000, detection_mm = 2_500, grace_ms = 1_000, speed_percent = -15 },\n",
            "  { type = \"ResourceRates\", resource = \"Mana\", duration_ms = 2_000, gain_percent = 50 },\n",
            "  { type = \"Teleport\", to = \"Point\" },\n",
            "  { type = \"Link\", duration_ms = 6_000, share = true },\n",
            "  { type = \"Stealth\", combat_duration_ms = 6_000, detection_mm = 2_500, grace_ms = 0 },\n",
        ),
        "combat_cooldown_ms = 120_000\n",
    );
    ok(
        "{regen} {regen.1} {offset} {offset.2} {redirect} {redirect.3} {detection} {grace} \
         {combat_duration} {percent} {percent.4} {combat_cooldown}",
        &kit,
        None,
    );
    for (template, expected) in [
        ("{regen.5}", "effect 5 has no regen"),
        ("{offset.6}", "effect 6 has no offset"),
        ("{redirect.7}", "effect 7 has no redirect"),
        ("{grace.8}", "effect 8 has no grace"),
        // A stealth that does not change speed has no percent.
        ("{percent.8}", "effect 8 has no percent"),
        ("{combat_cooldown.1}", "is the ability's, not an effect's"),
    ] {
        refused(template, &kit, None, expected);
    }
    let mut plain = kit.clone();
    plain.combat_cooldown_ms = None;
    refused(
        "{combat_cooldown}",
        &plain,
        None,
        "the ability has no combat_cooldown",
    );
    // A summoned unit's numbers, only from its class's units.
    let summon = ability(
        "  { type = \"Summon\", unit = \"probe_shade\", at = \"Target\" },\n",
        "",
    );
    for template in ["{lifetime}", "{mirror}", "{leash}"] {
        refused(template, &summon, None, "no effect of the ability has a");
    }
    let mut class = fixture().classes()[TEST].clone();
    let unit = |mirror: &str| -> UnitData {
        toml::from_str(&format!(
            "id = \"probe_shade\"\nname = \"Probe Shade\"\nhealth_percent = 10\n\
             speed_percent = 100\nlifetime_ms = 8_000\ncap = 1\nleash_mm = 25_000\nfollow_mm = 0\n\
             model = \"shade\"\nschool = \"None\"\n\
             attack = {{ reach_mm = 2_000, swing_ms = 1_000, damage = 1, categories = [\"Shadow\"] }}\n{mirror}"
        ))
        .expect("a unit")
    };
    class.units = vec![unit(
        "mirror = { percent = 40, abilities = [\"pulse\"], categories = [\"Shadow\"] }\n",
    )];
    ok("{lifetime} {mirror} {leash.1}", &summon, Some(&class));
    class.units = vec![unit("")];
    ok("{lifetime} {leash}", &summon, Some(&class));
    refused(
        "{mirror}",
        &summon,
        Some(&class),
        "no effect of the ability has a mirror",
    );
    // A zone's time and its rules' percent.
    let mut zone = ability("", "");
    zone.area = Some(
        toml::from_str(concat!(
            "shape = { type = \"AtPoint\", radius_mm = 6_000 }\naffects = \"Allies\"\nmax_targets = 3\n",
            "[zone]\nduration_ms = 6_000\n",
            "[[zone.rules]]\nwhen = \"Inside\"\n",
            "effects = [{ type = \"DamageTaken\", percent = -25, duration_ms = 1_000 }]\n",
        ))
        .expect("an area"),
    );
    ok("{zone} {zone_percent} {area}", &zone, None);
    for template in ["{zone}", "{zone_percent}"] {
        refused(template, &kit, None, "the ability has no zone");
    }
}

/// The placeholders Sunwarden step f added (ADR 0121, amended): a proc's
/// shield share of the blow, the most a stacking shield holds, the proc's
/// reach and how long what it lays lasts, and an ability change's splash.
/// Synthetic abilities; the page's filler has the same tests.
#[test]
fn tooltip_templates_read_procs_and_splashes() {
    let ability = |effects: &str| -> AbilityData {
        toml::from_str(&format!(
            "id = \"probe\"\nname = \"Probe\"\ntarget_type = \"Self\"\nresource = \"None\"\n\
             resource_cost = 0\ncast_time_ms = 0\ncooldown_ms = 0\ngcd = \"Off\"\n\
             range_mm = 0\ncast_while_moving = true\nschool = \"Radiant\"\neffects = [\n{effects}]\n"
        ))
        .expect("an ability")
    };
    let kit = ability(concat!(
        "  { type = \"Proc\", on = \"OnDamageDealt\", category = \"Radiant\", to = \"LowestHealthAlly\", range_mm = 12_000, effects = [{ type = \"Shield\", amount = 0, duration_ms = 8_000, scale = { type = \"Trigger\", percent = 20 }, stack = \"Add\", max_percent = 20 }] },\n",
        "  { type = \"ModifyAbilities\", duration_ms = 15_000, abilities = [\"pulse\"], splash = { radius_mm = 3_000, max_targets = 2, percent = 50 } },\n",
        "  { type = \"Proc\", on = \"OnHitTaken\", effects = [{ type = \"GainResource\", resource = \"Mana\", amount = 5 }] },\n",
        "  { type = \"Shield\", amount = 1_000, duration_ms = 4_000, stack = \"Add\", max_percent = 30 },\n",
    ));
    let check = |template: &str| crate::tooltip::check(template, &kit, None);
    assert!(
        check("{share} {share.1} {stack_cap} {stack_cap.4} {reach} {proc_duration} {splash} {splash.2}")
            .is_empty()
    );
    for (template, expected) in [
        ("{share.3}", "effect 3 has no share"),
        ("{share.4}", "effect 4 has no share"),
        ("{reach.3}", "effect 3 has no reach"),
        ("{proc_duration.3}", "effect 3 has no proc_duration"),
        ("{stack_cap.2}", "effect 2 has no stack_cap"),
        ("{splash.1}", "effect 1 has no splash"),
    ] {
        let errors = check(template);
        assert!(
            errors.iter().any(|e| e.contains(expected)),
            "{template}: {errors:?}"
        );
    }
}

/// The placeholders Necromancer step f added (ADR 0121, amended): the
/// summons an ability eats, a telegraph's delay, the cap its aura lifts, a
/// summon's count, cost and least, an order's swing, reach and guard
/// share, and a branch's control time. Read from the shipped Necromancer's
/// abilities with its class, refused on an ability without them; the
/// page's filler has the same tests on synthetic spells.
#[test]
fn tooltip_templates_read_summons_delays_and_branch_controls() {
    let data = CombatData::embedded();
    let class = data.class_of(Class::Necromancer).unwrap();
    let ability = |id: &str| class.abilities.iter().find(|a| a.id == id).unwrap();
    for (id, template) in [
        ("ossuary_mantle", "{consume}"),
        ("carrion_bloom", "{delay}"),
        ("gravemire", "{delay}"),
        ("gravetide", "{cap_raise} {count} {count.2}"),
        ("reapers_crescent", "{summon_cost} {least} {count.2}"),
        ("unleash_the_starved", "{swing} {swing.1}"),
        ("clutching_dead", "{within} {then} {else}"),
        ("grave_wardens", "{count.2} {guard} {guard.2}"),
    ] {
        let errors = crate::tooltip::check(template, ability(id), Some(class));
        assert!(errors.is_empty(), "{id}: {template}: {errors:?}");
    }
    // Without the class, a guard share and a cap have no unit to read.
    for (id, template) in [("grave_wardens", "{guard}"), ("gravetide", "{cap_raise}")] {
        assert!(
            !crate::tooltip::check(template, ability(id), None).is_empty(),
            "{id}: {template}"
        );
    }
    let probe = ability("pallid_bolt");
    for (template, expected) in [
        ("{consume}", "the ability has no consume"),
        ("{delay}", "the ability has no delay"),
        ("{cap_raise}", "the ability has no cap_raise"),
        ("{count}", "no effect of the ability has a"),
        ("{summon_cost.1}", "effect 1 has no summon_cost"),
        ("{least}", "no effect of the ability has a"),
        ("{swing}", "no effect of the ability has a"),
        ("{within}", "no effect of the ability has a"),
        ("{guard}", "no effect of the ability has a"),
        ("{then}", "no effect of the ability has a"),
    ] {
        let errors = crate::tooltip::check(template, probe, Some(class));
        assert!(
            errors.iter().any(|e| e.contains(expected)),
            "{template}: {errors:?}"
        );
    }
    // Gravetide raises with no cost or least; Crescent orders nothing.
    for (id, template) in [
        ("gravetide", "{summon_cost.2}"),
        ("gravetide", "{least.2}"),
        ("reapers_crescent", "{swing}"),
    ] {
        assert!(
            !crate::tooltip::check(template, ability(id), Some(class)).is_empty(),
            "{id}: {template}"
        );
    }
}

/// The placeholders Bloodbinder step f added (ADR 0121, amended): a health
/// cost, a zone's rule heal, a damage's leech, a link's echo, reach, leash
/// and leash time, a shield's refund when used up, an ability change paying
/// health in a resource, and a cleanse's count and transfer. Read from the
/// shipped Bloodbinder's abilities, refused on an ability without them; the
/// page's filler has the same tests on synthetic spells.
#[test]
fn tooltip_templates_read_health_costs_links_refunds_and_transfers() {
    let data = CombatData::embedded();
    let class = data.class_of(Class::Bloodbinder).unwrap();
    let ability = |id: &str| class.abilities.iter().find(|a| a.id == id).unwrap();
    for (id, template) in [
        ("vital_offering", "{health_cost}"),
        ("crimson_font", "{health_cost} {zone_heal} {zone_each}"),
        ("communion_of_blood", "{echo} {reach} {echo.2} {reach.2}"),
        ("kinbond", "{leash} {leash_time} {redirect}"),
        ("clotting_ward", "{depleted_gain} {depleted_gain.1}"),
        ("ichor_carapace", "{pay_rate} {pay_rate.1}"),
        ("shoulder_the_wound", "{cleanse_max} {transfer}"),
    ] {
        let errors = crate::tooltip::check(template, ability(id), Some(class));
        assert!(errors.is_empty(), "{id}: {template}: {errors:?}");
    }
    let probe = ability("red_wellspring");
    for (template, expected) in [
        ("{health_cost}", "the ability has no health_cost"),
        ("{zone_heal}", "the ability has no zone_heal"),
        ("{leech}", "no effect of the ability has a"),
        ("{echo}", "no effect of the ability has a"),
        ("{leash_time}", "no effect of the ability has a"),
        ("{depleted_gain}", "no effect of the ability has a"),
        ("{pay_rate}", "no effect of the ability has a"),
        ("{cleanse_max}", "no effect of the ability has a"),
        ("{transfer.1}", "effect 1 has no transfer"),
    ] {
        let errors = crate::tooltip::check(template, probe, Some(class));
        assert!(
            errors.iter().any(|e| e.contains(expected)),
            "{template}: {errors:?}"
        );
    }
    // Kinbond has no echo or reach; Communion's link no leash; Congealing
    // Pool's zone heals nothing; Bursting Vessels leeches nothing.
    for (id, template) in [
        ("kinbond", "{echo}"),
        ("kinbond", "{reach}"),
        ("communion_of_blood", "{leash}"),
        ("communion_of_blood", "{leash_time}"),
        ("congealing_pool", "{zone_heal}"),
        ("bursting_vessels", "{leech}"),
        ("red_wellspring", "{health_cost}"),
    ] {
        assert!(
            !crate::tooltip::check(template, ability(id), Some(class)).is_empty(),
            "{id}: {template}"
        );
    }
}

/// The placeholders Tidesinger step f added (ADR 0121, amended): a
/// zone's rule slow time, rule move and dispel type, what a used-up shield
/// lays (its percent and time), and what a cleanse gives for each effect
/// it removes (a heal, a resource). Read from the shipped Tidesinger's
/// abilities, refused on an ability without them; the page's filler has
/// the same tests on synthetic spells.
#[test]
fn tooltip_templates_read_zone_pulls_shield_breaks_and_cleanse_rewards() {
    let data = CombatData::embedded();
    let class = data.class_of(Class::Tidesinger).unwrap();
    let ability = |id: &str| class.abilities.iter().find(|a| a.id == id).unwrap();
    for (id, template) in [
        ("dragging_eddy", "{zone_linger} {zone_pull} {zone_dispel}"),
        (
            "breakwater_veil",
            "{depleted_percent} {depleted_time} {depleted_percent.1} {depleted_time.1}",
        ),
        (
            "clearwater_rinse",
            "{cleanse_heal} {cleanse_gain} {cleanse_heal.1} {cleanse_gain.1}",
        ),
    ] {
        let errors = crate::tooltip::check(template, ability(id), Some(class));
        assert!(errors.is_empty(), "{id}: {template}: {errors:?}");
    }
    let probe = ability("mounting_swell");
    for (template, expected) in [
        ("{zone_linger}", "the ability has no zone_linger"),
        ("{zone_pull}", "the ability has no zone_pull"),
        ("{zone_dispel}", "the ability has no zone_dispel"),
        ("{depleted_percent}", "no effect of the ability has a"),
        ("{depleted_time}", "no effect of the ability has a"),
        ("{cleanse_heal}", "no effect of the ability has a"),
        ("{cleanse_gain.1}", "effect 1 has no cleanse_gain"),
    ] {
        let errors = crate::tooltip::check(template, probe, Some(class));
        assert!(
            errors.iter().any(|e| e.contains(expected)),
            "{template}: {errors:?}"
        );
    }
    // Clearing Refrain's cleanse gives nothing per effect; a shield without
    // an on-break effect (the Bloodbinder's Clotting Ward gives Blood, no
    // speed) and a zone without a move or a slow fill neither.
    let bloodbinder = data.class_of(Class::Bloodbinder).unwrap();
    let ward = bloodbinder
        .abilities
        .iter()
        .find(|a| a.id == "clotting_ward")
        .unwrap();
    let font = bloodbinder
        .abilities
        .iter()
        .find(|a| a.id == "crimson_font")
        .unwrap();
    for (ability, template) in [
        (ability("clearing_refrain"), "{cleanse_heal}"),
        (ability("clearing_refrain"), "{cleanse_gain}"),
        (ward, "{depleted_percent}"),
        (ward, "{depleted_time}"),
        (font, "{zone_pull}"),
        (font, "{zone_linger}"),
    ] {
        assert!(
            !crate::tooltip::check(template, ability, Some(class)).is_empty(),
            "{}: {template}",
            ability.id
        );
    }
}

/// The placeholders Wildkeeper step f added (ADR 0121, amended): a
/// relayed ability's reach from the companion, a heal over time's pulse
/// gain, a proc's internal cooldown, and `{guard}` on a companion's order
/// by target. Read from the shipped Wildkeeper's abilities, refused on an
/// ability without them; the page's filler has the same tests on
/// synthetic spells.
#[test]
fn tooltip_templates_read_relays_pulse_gains_proc_cooldowns_and_companion_guards() {
    let data = CombatData::embedded();
    let class = data.class_of(Class::Wildkeeper).unwrap();
    let ability = |id: &str| class.abilities.iter().find(|a| a.id == id).unwrap();
    for (id, template) in [
        ("seedbloom", "{relay} {tick_gain}"),
        ("heartwood_mend", "{relay}"),
        ("harry_bite", "{proc_cooldown} {proc_cooldown.1}"),
        ("send_the_hound", "{guard} {guard.1}"),
    ] {
        let errors = crate::tooltip::check(template, ability(id), Some(class));
        assert!(errors.is_empty(), "{id}: {template}: {errors:?}");
    }
    let probe = ability("briarcut");
    for (template, expected) in [
        ("{relay}", "the ability has no relay"),
        ("{tick_gain}", "the ability has no tick_gain"),
        ("{proc_cooldown}", "no effect of the ability has a"),
        ("{guard}", "no effect of the ability has a"),
    ] {
        let errors = crate::tooltip::check(template, probe, Some(class));
        assert!(
            errors.iter().any(|e| e.contains(expected)),
            "{template}: {errors:?}"
        );
    }
    // An `Always` relay has no reach of its own (Bowl Over goes wherever
    // the hound reaches); a heal over time no gain rule names (Sink to the
    // Roots') gives nothing per pulse; without a class, no gain rule.
    for (id, template) in [
        ("bowl_over", "{relay}"),
        ("sink_to_the_roots", "{tick_gain}"),
    ] {
        assert!(
            !crate::tooltip::check(template, ability(id), Some(class)).is_empty(),
            "{id}: {template}"
        );
    }
    assert!(!crate::tooltip::check("{tick_gain}", ability("seedbloom"), None).is_empty());
}

/// The Wildkeeper's guide (Phase 3 step f, ADR 0124) says what its data
/// does: Life Essence's bounds, start and regeneration, Seedbloom's pulse
/// gain, Briarcut's and each bite's; Heartwood Mend's cast and Stand
/// Over's gate; Mossguard's reduction and time, Sink to the Roots' time
/// and the peels' caps; Pack Oath's cap and ring. A retune that leaves one
/// of its typed numbers stale fails here.
#[test]
fn the_wildkeeper_guide_matches_its_data() {
    let data = CombatData::embedded();
    let class = data.class_of(Class::Wildkeeper).unwrap();
    let guide = &class.guide;
    assert!(guide.checked);
    let ability = |id: &str| {
        class
            .abilities
            .iter()
            .find(|a| a.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    let seconds = |ms: u32| format!("{}", f64::from(ms) / 1_000.0);
    let contains = |text: &str, phrase: &str| {
        assert!(text.contains(phrase), "{phrase:?} in {text:?}");
    };
    // Resource: Life Essence's bounds, start and regeneration, the gains.
    let essence = &class.resources[0];
    assert_eq!(essence.id, "LifeEssence");
    let regen = essence.regen.unwrap();
    let rested = essence.regen_out_of_combat.unwrap();
    assert_eq!(1_000 % rested.every_ms, 0, "the guide says a second");
    let gain = |trigger: GainTrigger| {
        essence
            .gains
            .iter()
            .find(|gain| gain.trigger == trigger)
            .unwrap()
    };
    let pulse = gain(GainTrigger::OnHealTick);
    assert_eq!(pulse.abilities, ["seedbloom"]);
    let bite = gain(GainTrigger::OnPetHit).amount;
    let briarcut = ability("briarcut")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::GainResource { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap();
    for phrase in [
        format!(
            "Life Essence 0–{}, {} at the start, +{} every {} s in combat, +{} a second out of it",
            essence.max,
            essence.start,
            regen.amount,
            seconds(regen.every_ms),
            rested.amount * (1_000 / rested.every_ms)
        ),
        format!("Seedbloom pulses that heal +{}", pulse.amount),
        format!("Briarcut +{briarcut}"),
        format!("each hound bite +{bite}"),
    ] {
        contains(&guide.resource, &phrase);
    }
    // The burst: Heartwood Mend's cast, Stand Over's gate.
    let mend = seconds(ability("heartwood_mend").cast_time_ms);
    let below = ability("stand_over")
        .conditions
        .iter()
        .find_map(|c| match c {
            ConditionData::TargetHealthBelow { percent } => Some(*percent),
            _ => None,
        })
        .unwrap();
    for phrase in [
        format!("Heartwood Mend ({mend} s)"),
        format!("Stand Over below {below}%"),
    ] {
        contains(&guide.burst, &phrase);
    }
    // The defensive trade: Mossguard, Sink to the Roots, the peels' caps.
    let (moss, moss_ms) = ability("mossguard")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::DamageTaken {
                percent,
                duration_ms,
                ..
            } => Some((percent.unsigned_abs(), *duration_ms)),
            _ => None,
        })
        .unwrap();
    let sink = ability("sink_to_the_roots")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Immunity { duration_ms, .. } => Some(*duration_ms),
            _ => None,
        })
        .unwrap();
    let cap = |id: &str| ability(id).area.as_ref().unwrap().max_targets;
    assert_eq!(cap("bristling_howl"), cap("heaving_roots"));
    for phrase in [
        format!("Mossguard ({moss}%, {} s)", seconds(moss_ms)),
        format!("Sink to the Roots ({} s)", seconds(sink)),
        format!(
            "Bristling Howl and Heaving Roots each peel up to {}",
            cap("heaving_roots")
        ),
    ] {
        contains(&guide.defensive, &phrase);
    }
    // Pack Oath's cap and ring, Heartwood Mend's cast in the counterplay.
    let oath = ability("pack_oath").area.as_ref().unwrap();
    let ring = crate::tooltip::radius_mm(&oath.shape).unwrap() / 1_000;
    let said = |points: &[String], phrase: &str| {
        assert!(
            points.iter().any(|point| point.contains(phrase)),
            "{phrase:?} in {points:?}"
        );
    };
    said(
        &guide.counterplay,
        &format!(
            "Pack Oath heals {} inside the hound's {ring} m ring",
            oath.max_targets
        ),
    );
    said(
        &guide.counterplay,
        &format!("Interrupt Heartwood Mend's {mend} s cast"),
    );
    said(
        &guide.strengths,
        &format!("a group heal for {}", oath.max_targets),
    );
}

/// The placeholders Riftcaller step f added (ADR 0121, amended): an
/// anchor kind's lifetime, cap (raised, on the ability raising it) and
/// reach, a cast gain, a zone's rule damage, pulse and slow, a passive
/// ability's threshold, and an ability change's bonus, cost change and set
/// cooldown. Read from the shipped Riftcaller's abilities with its class,
/// refused on an ability without them; the page's filler has the same
/// tests on synthetic spells.
#[test]
fn tooltip_templates_read_anchors_zone_rules_thresholds_and_changes() {
    let data = CombatData::embedded();
    let class = data.class_of(Class::Riftcaller).unwrap();
    let ability = |id: &str| class.abilities.iter().find(|a| a.id == id).unwrap();
    for (id, template) in [
        ("score_the_air", "{anchor_life} {anchor_cap} {cast_gain}"),
        (
            "seamrend",
            "{anchor_cap} {anchor_life} {cost_change.2} {cooldown_to.3}",
        ),
        ("misplace", "{anchor_within} {anchor_cap}"),
        ("stepthrough", "{anchor_within}"),
        ("seam_collapse", "{anchor_life}"),
        ("ashfall_breach", "{zone_damage} {zone_each}"),
        ("bent_haven", "{zone_slow} {zone_percent}"),
        ("brimming", "{threshold} {bonus} {bonus.1}"),
    ] {
        let errors = crate::tooltip::check(template, ability(id), Some(class));
        assert!(errors.is_empty(), "{id}: {template}: {errors:?}");
    }
    // Without the class, an anchor, a cast gain and a threshold have
    // nothing to read.
    for (id, template) in [
        ("score_the_air", "{anchor_life}"),
        ("seamrend", "{anchor_cap}"),
        ("score_the_air", "{cast_gain}"),
        ("brimming", "{threshold}"),
    ] {
        assert!(
            !crate::tooltip::check(template, ability(id), None).is_empty(),
            "{id}: {template}"
        );
    }
    let probe = ability("riftcaller_rift_bolt");
    for (template, expected) in [
        ("{anchor_life}", "the ability has no anchor_life"),
        ("{anchor_cap}", "the ability has no anchor_cap"),
        ("{anchor_within}", "the ability has no anchor_within"),
        ("{cast_gain}", "the ability has no cast_gain"),
        ("{zone_damage}", "the ability has no zone_damage"),
        ("{zone_each}", "the ability has no zone_each"),
        ("{zone_slow}", "the ability has no zone_slow"),
        ("{threshold}", "the ability has no threshold"),
        ("{bonus}", "no effect of the ability has a"),
        ("{cost_change}", "no effect of the ability has a"),
        ("{cooldown_to.1}", "effect 1 has no cooldown_to"),
    ] {
        let errors = crate::tooltip::check(template, probe, Some(class));
        assert!(
            errors.iter().any(|e| e.contains(expected)),
            "{template}: {errors:?}"
        );
    }
    // A zone that speeds units up has no slow to name.
    let mut haste = ability("bent_haven").clone();
    for rule in &mut haste.area.as_mut().unwrap().zone.as_mut().unwrap().rules {
        for effect in &mut rule.effects {
            if let EffectData::MovementSpeed { percent, .. } = effect {
                *percent = percent.abs();
            }
        }
    }
    assert!(!crate::tooltip::check("{zone_slow}", &haste, Some(class)).is_empty());
    // Seam Collapse's anchor has no reach limit; Bent Haven's zone deals
    // no damage and Ashfall Breach's slows nothing; Seamrend's first change
    // sets no cooldown.
    for (id, template) in [
        ("seam_collapse", "{anchor_within}"),
        ("bent_haven", "{zone_damage}"),
        ("ashfall_breach", "{zone_slow}"),
        ("seamrend", "{cooldown_to.2}"),
    ] {
        assert!(
            !crate::tooltip::check(template, ability(id), Some(class)).is_empty(),
            "{id}: {template}"
        );
    }
}

/// Every shipped template fills from its own ability (the embedded data
/// loads, so the loader passed each one).
#[test]
fn shipped_tooltips_are_valid() {
    let data = CombatData::embedded();
    let templates = SpellId::all()
        .iter()
        .filter_map(|&spell| data.ability(spell).tooltip.as_ref())
        .count();
    assert!(templates > 0);
    for &spell in SpellId::all() {
        let ability = data.ability(spell);
        if let Some(template) = &ability.tooltip {
            assert!(
                crate::tooltip::check(template, ability, data.owner(spell)).is_empty(),
                "{}",
                ability.id
            );
        }
    }
}

/// The words and numbers a tooltip types rather than fills are the data's.
#[test]
fn typed_tooltip_words_match_the_data() {
    let data = CombatData::embedded();
    let ability = |id: &str| data.ability(data.spell_id(id).unwrap());
    let says = |id: &str, words: &str| {
        let tooltip = ability(id).tooltip.as_deref().unwrap();
        assert!(tooltip.contains(words), "{id}: {words:?} in {tooltip:?}");
    };
    // Vein Hook heals for half of its damage, three times that on a Surge.
    let leech = |branch: &[EffectData]| match branch {
        [EffectData::Damage { leech_percent, .. }] => *leech_percent,
        other => panic!("{other:?}"),
    };
    let EffectData::Conditional {
        then, otherwise, ..
    } = &ability("vein_hook").effects[0]
    else {
        panic!("Vein Hook turns on its Surge");
    };
    assert_eq!((leech(otherwise), leech(then)), (50, 150));
    says("vein_hook", "heals you for half of it");
    says("arterial_surge", "heals three times as much");
    // Moonless Hour doubles two builders' Dread.
    for id in ["twinfang_cut", "crescent_toss"] {
        let gain = |branch: &[EffectData]| match branch {
            [EffectData::GainResource { amount, .. }] => *amount,
            other => panic!("{other:?}"),
        };
        let (then, otherwise) = ability(id)
            .effects
            .iter()
            .find_map(|e| match e {
                EffectData::Conditional {
                    then, otherwise, ..
                } => Some((gain(then), gain(otherwise))),
                _ => None,
            })
            .unwrap();
        assert_eq!(then, 2 * otherwise, "{id}");
        says("moonless_hour", &ability(id).name);
    }
    says("moonless_hour", "build twice the Dread");
    // One effect each: the Salts' root or slow, the Canticle's rinse.
    assert!(matches!(
        ability("purging_salts").effects[1],
        EffectData::Cleanse {
            roots_and_slows: true,
            max: Some(1),
            ..
        }
    ));
    says("purging_salts", "one root or slow");
    let channel = ability("floodtide_canticle").channel.as_ref().unwrap();
    assert!(matches!(
        channel.on_complete[..],
        [EffectData::Cleanse { max: Some(1), .. }]
    ));
    says("floodtide_canticle", "removes one harmful effect");
    // The Refrain's count is filled, its noun typed for one.
    assert!(matches!(
        ability("clearing_refrain").effects[0],
        EffectData::Cleanse { max: Some(1), .. }
    ));
}

/// Whether a spell is off the global cooldown is the Cast fact's to say, from
/// the data: no shipped tooltip repeats it.
#[test]
fn tooltips_leave_the_global_cooldown_to_the_cast_fact() {
    let data = CombatData::embedded();
    for &spell in SpellId::all() {
        let ability = data.ability(spell);
        if let Some(template) = &ability.tooltip {
            assert!(
                !template.to_lowercase().contains("off the global cooldown"),
                "{}: {template:?}",
                ability.id
            );
        }
    }
}

/// Every passive of a playable roster class says what it does: with its own
/// `text`, written here from the data so a retune that leaves one stale
/// fails, or through the tooltip of the passive ability of its name.
#[test]
fn passive_texts_match_the_data() {
    let data = CombatData::embedded();
    let name = |id: &str| data.ability(data.spell_id(id).unwrap()).name.clone();
    let names = |ids: &[String]| ids.iter().map(|id| name(id)).collect::<Vec<_>>();
    let mut texts: BTreeMap<String, String> = BTreeMap::new();
    let mut borne = Vec::new();
    for class in Class::ALL
        .into_iter()
        .filter(|class| class.on_roster())
        .filter_map(|class| data.class_of(class))
        .filter(|class| class.playable)
    {
        for passive in &class.passives {
            if let Some(text) = &passive.text {
                texts.insert(passive.id.clone(), text.clone());
                continue;
            }
            let own = passive.effects.iter().any(|effect| match effect {
                PassiveEffectData::Proc { ability }
                | PassiveEffectData::Threshold { ability, .. } => {
                    let ability = data.ability(data.spell_id(ability).unwrap());
                    ability.name == passive.name && ability.tooltip.is_some()
                }
                _ => false,
            });
            assert!(own, "{} says nothing", passive.id);
            borne.push(passive.name.clone());
        }
    }
    borne.sort();
    assert_eq!(
        borne,
        ["Arterial Surge", "Brimming", "Sun Tithe", "White Heat"]
    );
    let effects = |id: &str| -> Vec<PassiveEffectData> {
        Class::ALL
            .into_iter()
            .filter_map(|class| data.class_of(class))
            .flat_map(|class| &class.passives)
            .find(|passive| passive.id == id)
            .unwrap()
            .effects
            .clone()
    };
    let gains = |id: &str| -> Vec<GainData> {
        effects(id)
            .into_iter()
            .filter_map(|effect| match effect {
                PassiveEffectData::ResourceGain { gain, .. } => Some(gain),
                _ => None,
            })
            .collect()
    };
    let unit = |id: &str| {
        Class::ALL
            .into_iter()
            .filter_map(|class| data.class_of(class))
            .flat_map(|class| &class.units)
            .find(|unit| unit.id == id)
            .unwrap()
    };
    let mut expect = |id: &str, text: String| {
        assert_eq!(texts.remove(id).as_deref(), Some(text.as_str()), "{id}");
    };

    let blood = gains("lifeprice");
    assert_eq!(blood.len(), 3);
    assert_eq!(blood[2].caps.len(), 1);
    assert_eq!(
        (blood[0].amount, blood[0].every_percent, blood[2].amount),
        (blood[2].amount, blood[2].every_percent, blood[0].amount)
    );
    // Every health cost of the class counts.
    let paid: Vec<_> = SpellId::all()
        .iter()
        .map(|&spell| data.ability(spell))
        .filter(|ability| ability.health_cost > 0 && !ability.id.starts_with("test"))
        .collect();
    assert!(paid.iter().all(|a| blood[0].abilities.contains(&a.id)));
    expect(
        "lifeprice",
        format!(
            "You build {} Blood per {}% of health you pay and {} per {}% you lose to damage. {} builds at most {}.",
            blood[0].amount,
            blood[0].every_percent.unwrap(),
            blood[1].amount,
            blood[1].every_percent.unwrap(),
            name(&blood[2].caps[0].ability),
            blood[2].caps[0].max,
        ),
    );
    let [
        PassiveEffectData::HealingDone {
            percent: 0,
            missing_health: Some(missing),
            ..
        },
    ] = &effects("bled_thin")[..]
    else {
        panic!("Bled Thin heals more with missing health");
    };
    expect(
        "bled_thin",
        format!(
            "You heal for {}% more per {}% of health you are missing, up to {}%.",
            missing.percent, missing.every_percent, missing.max_percent
        ),
    );
    let momentum = gains("spectacle");
    assert_eq!(momentum.len(), 3);
    assert!(
        momentum
            .iter()
            .all(|gain| gain.amount == momentum[0].amount)
    );
    assert_eq!(momentum[2].max_per_cast, Some(momentum[2].amount));
    expect(
        "spectacle",
        format!(
            "Interrupting with {}, landing {}, or moving enemies with {} builds {} Momentum.",
            names(&momentum[0].abilities).join(" or "),
            names(&momentum[1].abilities).join(" or "),
            names(&momentum[2].abilities).join(" or "),
            momentum[0].amount,
        ),
    );
    let souls = gains("ledger_of_souls");
    assert_eq!(souls.len(), 3);
    assert!(souls.iter().all(|gain| gain.amount == 1));
    assert_eq!(souls[0].every_pulse, Some(2));
    assert_eq!(souls[0].unless_aura, souls[1].while_aura);
    expect(
        "ledger_of_souls",
        format!(
            "{} gives a Soul every second pulse, or every pulse during {}. {} gives a Soul when it removes something.",
            names(&souls[0].abilities).join(" or "),
            name(souls[1].while_aura.as_deref().unwrap()),
            names(&souls[2].abilities).join(" or "),
        ),
    );
    let host = gains("the_hollow_host");
    assert_eq!(
        (host[0].trigger, host[1].trigger),
        (GainTrigger::OnPetHit, GainTrigger::OnPetDeath)
    );
    expect(
        "the_hollow_host",
        format!(
            "Each Ghoul claw builds {} Suffering and restarts your {}. Each of your Ghouls that an enemy kills builds {}.",
            host[0].amount,
            name("hollow_brand"),
            host[1].amount,
        ),
    );
    let dark = gains("from_the_dark");
    let ambush = effects("from_the_dark")
        .into_iter()
        .find_map(|effect| match effect {
            PassiveEffectData::AmbushDamage { percent } => Some(percent),
            _ => None,
        })
        .unwrap();
    assert!(effects("from_the_dark").contains(&PassiveEffectData::AmbushUnparried));
    let [veiled, behind] = &dark[..] else {
        panic!("{dark:?}");
    };
    assert!(
        veiled
            .abilities
            .iter()
            .all(|id| behind.abilities.contains(id))
    );
    let listed = |mut words: Vec<String>| {
        let last = words.pop().unwrap();
        format!("{} and {last}", words.join(", "))
    };
    let others: Vec<String> = behind
        .abilities
        .iter()
        .filter(|id| !veiled.abilities.contains(id))
        .cloned()
        .collect();
    expect(
        "from_the_dark",
        format!(
            "Attacks from the Veil deal {ambush}% more damage and cannot be parried, and {} build {} more Dread. From behind, those three, {} build {} more.",
            listed(names(&veiled.abilities)),
            veiled.amount,
            listed(names(&others)),
            behind.amount,
        ),
    );
    expect(
        "catching_fever",
        format!(
            "Your strains jump to nearby enemies. Each jump builds {} Toxicity.",
            gains("catching_fever")[0].amount
        ),
    );
    let [
        PassiveEffectData::TargetAurasDamage {
            auras,
            category: Some(DamageCategory::Poison),
            percent,
        },
    ] = &effects("virulent_load")[..]
    else {
        panic!("Virulent Load raises Poison damage");
    };
    assert_eq!(auras.len(), 2);
    expect(
        "virulent_load",
        format!("Enemies with both of your strains take {percent}% more Poison damage from you."),
    );
    let flux = &gains("restless_space")[0];
    let [a, b, c] = &names(&flux.abilities)[..] else {
        panic!("{flux:?}");
    };
    expect(
        "restless_space",
        format!(
            "Each enemy moved by {a}, {b} or {c} builds {} Flux.",
            flux.amount
        ),
    );
    let beat = &gains("call_and_response")[0];
    expect(
        "call_and_response",
        format!(
            "A spell completed within {} seconds of one from your other school builds {} Cadence. Spells off the global cooldown do not count.",
            beat.window_ms.unwrap() / 1_000,
            beat.amount,
        ),
    );
    let hound = effects("rootbound_hound");
    let down = hound
        .iter()
        .find_map(|effect| match effect {
            PassiveEffectData::HealingDone {
                percent,
                companion_down: true,
                ..
            } => Some(*percent),
            _ => None,
        })
        .unwrap();
    expect(
        "rootbound_hound",
        format!(
            "Your hound fights beside you and regrows {} seconds after it is killed. While it is down, you heal for {down}% more.",
            unit("rootbound_hound")
                .companion
                .as_ref()
                .unwrap()
                .regrow_ms
                / 1_000,
        ),
    );
    // Through the Hound is its relayed spells' own `relay`.
    let relayed: Vec<_> = SpellId::all()
        .iter()
        .map(|&spell| data.ability(spell))
        .filter(|ability| !ability.id.starts_with("test"))
        .filter_map(|ability| {
            let relay = ability.relay.as_ref()?;
            (relay.range_mm > 0).then(|| (ability.name.clone(), relay.range_mm))
        })
        .collect();
    let reach = relayed[0].1;
    assert!(relayed.iter().all(|(_, mm)| *mm == reach));
    expect(
        "through_the_hound",
        format!(
            "{} also reach allies your hound sees within {} m of it.",
            listed(relayed.into_iter().map(|(name, _)| name).collect()),
            reach / 1_000,
        ),
    );
    assert!(texts.is_empty(), "unchecked: {texts:?}");
}

/// A passive's `text` is plain words: never empty, over-long or with a
/// placeholder nothing would fill.
#[test]
fn passive_texts_are_plain_words() {
    let with = |text: &str| {
        format!(
            "{}\n[[passives]]\nid = \"worded\"\nname = \"Worded\"\ntext = \"{text}\"\neffects = [{{ type = \"GlobalCooldown\", percent = 60 }}]\n",
            FIXTURE_CLASSES[TEST]
        )
    };
    let load = |text: &str| load(FIXTURE_COMBAT, [FIXTURE_CLASSES[PD], &with(text)]);
    assert!(load("Quickens your casts.").is_ok());
    let long = "a".repeat(crate::tooltip::MAX_TOOLTIP_CHARS + 1);
    for (text, expected) in [
        (" ", "`text` is empty"),
        ("Quickens by {percent}.", "no placeholders"),
        (long.as_str(), "is longer than"),
    ] {
        assert_error(
            &load(text).unwrap_err(),
            &["passive `worded`", "`text`", expected],
        );
    }
}

/// The class guide (ADR 0124): a playable class's guide is complete, every
/// part within its length, and the fixture's guide reaches the data whole.
#[test]
fn a_class_guide_is_complete_and_short() {
    let data = fixture();
    let guide = &data.classes()[PD].guide;
    assert_eq!(guide.role, "A synthetic role.");
    assert_eq!(guide.burst, "A synthetic burst window.");
    assert_eq!(guide.counterplay, ["A synthetic counter"]);
    assert!(!guide.checked);
    let long_text = format!("opener = \"{}\"", "a".repeat(MAX_GUIDE_TEXT_CHARS + 1));
    let at_most = format!("opener = \"{}\"", "a".repeat(MAX_GUIDE_TEXT_CHARS));
    let long_point = format!(
        "strengths = [\"{}\"]",
        "a".repeat(MAX_GUIDE_POINT_CHARS + 1)
    );
    let too_many = format!(
        "weaknesses = [{}]",
        ["\"a\""; MAX_GUIDE_POINTS + 1].join(", ")
    );
    let cases: [(&str, &str, &[&str]); 9] = [
        // Every part of a playable class's guide is there.
        (
            "role = \"A synthetic role.\"\n",
            "",
            &["class `plaguedoctor`", "`guide.role` is empty"],
        ),
        (
            "reset = \"A synthetic reset.\"",
            "reset = \"\"",
            &["`guide.reset` is empty"],
        ),
        (
            "counterplay = [\"A synthetic counter\"]",
            "counterplay = []",
            &["`guide.counterplay` is empty"],
        ),
        // Short enough for the screen.
        (
            "opener = \"A synthetic opener.\"",
            &long_text,
            &["`guide.opener` is longer than 240 characters"],
        ),
        (
            "strengths = [\"A synthetic strength\"]",
            &long_point,
            &["`guide.strengths` has a point longer than 100 characters"],
        ),
        (
            "weaknesses = [\"A synthetic weakness\"]",
            &too_many,
            &["`guide.weaknesses` lists 5, at most 4 are allowed"],
        ),
        (
            "strengths = [\"A synthetic strength\"]",
            "strengths = [\"A synthetic strength\", \" \"]",
            &["`guide.strengths` has an empty point"],
        ),
        // No stray parts or tables.
        (
            "reset = \"A synthetic reset.\"",
            "reset = \"A synthetic reset.\"\nmidgame = \"x\"",
            &["unknown field `midgame`"],
        ),
        ("[guide]\n", "[notes]\n", &["unknown field `notes`"]),
    ];
    for (from, to, parts) in cases {
        assert_error(&with_class(PD, from, to), parts);
    }
    // The longest text loads.
    let mut texts = FIXTURE_CLASSES.map(str::to_owned);
    texts[PD] = edit(&texts[PD], "opener = \"A synthetic opener.\"", &at_most);
    load(FIXTURE_COMBAT, [&texts[PD], &texts[TEST]]).expect("240 characters are allowed");
}

/// A class whose kit is not built yet (`playable = false`) may leave its
/// guide for Phase 3 to fill, but cannot say it was checked against a kit.
#[test]
fn an_unbuilt_class_guide_may_wait_but_is_never_checked() {
    let data = load_with_extra(&class_with_abilities(1)).expect("a partial guide loads");
    let riftcaller = data.classes().last().expect("the extra class");
    assert_eq!(riftcaller.guide.role, "synthetic");
    assert!(riftcaller.guide.opener.is_empty());
    let checked = class_with_abilities(1).replacen(
        "[guide]\nrole = \"synthetic\"\n",
        "[guide]\nrole = \"synthetic\"\nchecked = true\n",
        1,
    );
    assert_error(
        &load_with_extra(&checked).expect_err("checked without a kit"),
        &["class `riftcaller`", "`guide.checked`"],
    );
}

/// Every shipped roster class has its guide written from its class file
/// (ADR 0124: authored ahead of the kits, so Phase 3 checks rather than
/// writes it), and only the test classes and the kits whose step f checked
/// their guide (the Gladiator and the Nightblade, 2026-12-13; the
/// Sunwarden, the Necromancer, the Riftcaller and the PlagueDoctor,
/// 2026-12-14) say it was checked.
#[test]
fn every_shipped_class_has_a_complete_guide() {
    let data = CombatData::embedded();
    for class in data.classes() {
        let guide = &class.guide;
        for (name, text) in guide.texts() {
            assert!(!text.trim().is_empty(), "{}: guide.{name}", class.id);
        }
        for (name, points) in guide.lists() {
            assert!(!points.is_empty(), "{}: guide.{name}", class.id);
        }
        let checked = class.id == "test"
            || class.fixture
            || class.id == "gladiator"
            || class.id == "nightblade"
            || class.id == "sunwarden"
            || class.id == "necromancer"
            || class.id == "riftcaller"
            || class.id == "plaguedoctor"
            || class.id == "bloodbinder"
            || class.id == "tidesinger"
            || class.id == "wildkeeper";
        assert_eq!(guide.checked, checked, "{}: guide.checked", class.id);
    }
}

/// The Gladiator's guide (Phase 3 step f, ADR 0124) states the kit's
/// numbers as the data has them: the guide has no placeholders, so this
/// fails when a retune leaves its typed numbers stale (edit the guide).
#[test]
fn the_gladiator_guide_matches_its_data() {
    let data = CombatData::embedded();
    let class = data.class_of(Class::Gladiator).unwrap();
    let guide = &class.guide;
    assert!(guide.checked);
    let ability = |id: &str| class.abilities.iter().find(|a| a.id == id).unwrap();
    let momentum = class.resources.iter().find(|r| r.id == "Momentum").unwrap();
    let rule =
        |pick: &dyn Fn(&GainData) -> bool| momentum.gains.iter().find(|g| pick(g)).unwrap().amount;
    let own_gain = |id: &str| {
        ability(id)
            .effects
            .iter()
            .find_map(|e| match e {
                EffectData::GainResource { amount, .. } => Some(*amount),
                EffectData::Proc { effects, .. } => effects.iter().find_map(|inner| match inner {
                    EffectData::GainResource { amount, .. } => Some(*amount),
                    _ => None,
                }),
                _ => None,
            })
            .unwrap()
    };
    let control_landed = class
        .passives
        .iter()
        .flat_map(|p| &p.effects)
        .find_map(|e| match e {
            PassiveEffectData::ResourceGain { gain, .. }
                if gain.trigger == GainTrigger::OnControlLanded =>
            {
                Some(gain.amount)
            }
            _ => None,
        })
        .unwrap();
    let grit = rule(&|g| g.while_aura.as_deref() == Some("grit"));
    let challenge = rule(&|g| g.from_aura.as_deref() == Some("champions_challenge"));
    assert_eq!(grit, challenge, "the guide gives one number for both");
    let roar_rate = ability("roar_of_the_stands")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::ResourceRates { gain_percent, .. } => Some(*gain_percent),
            _ => None,
        })
        .unwrap();
    assert_eq!(roar_rate, 100, "the guide says Roar doubles gains");
    let decay = momentum.decay.unwrap();
    assert_eq!(decay.every_ms, 1_000, "the guide says a second");
    assert_eq!(decay.when, DecayWhen::OutOfCombat);
    let idle_s = data.rules().resources.out_of_combat_ms / 1_000;
    for phrase in [
        format!("swings +{}", rule(&|g| g.trigger == GainTrigger::OnSwing)),
        format!("Sweeping Cut +{}", own_gain("sweeping_cut")),
        format!("Headlong +{}", own_gain("headlong")),
        format!(
            "weapon blows taken +{}",
            rule(&|g| g.trigger == GainTrigger::OnWeaponBlowTaken)
        ),
        format!("control landed +{control_landed}"),
        format!("parries +{}", own_gain("champions_guard")),
        format!("hits under Grit or Challenge +{grit}"),
        format!("Decays {} a second after {idle_s} s", decay.amount),
    ] {
        assert!(
            guide.resource.contains(&phrase),
            "{phrase:?} in {:?}",
            guide.resource
        );
    }
    // Decapitate's windows, from its cast gate.
    let gate = |above: bool| {
        fn find(conditions: &[ConditionData], above: bool) -> Option<u32> {
            conditions.iter().find_map(|c| match c {
                ConditionData::TargetHealthAbove { percent } if above => Some(*percent),
                ConditionData::TargetHealthBelow { percent } if !above => Some(*percent),
                ConditionData::Any { conditions } | ConditionData::All { conditions } => {
                    find(conditions, above)
                }
                _ => None,
            })
        }
        find(&ability("decapitate").conditions, above).unwrap()
    };
    assert!(guide.opener.contains(&format!("above {}%", gate(true))));
    assert!(guide.burst.contains(&format!("below {}%", gate(false))));
    let duration = |id: &str| {
        ability(id)
            .effects
            .iter()
            .find_map(crate::tooltip::duration_ms)
            .unwrap()
            / 1_000
    };
    let counterplay = guide.counterplay.join(" | ");
    for phrase in [
        format!(
            "At {} Momentum a Crowd-Pleaser",
            ability("crowd_pleaser").resource_cost
        ),
        format!("for {} s", duration("roar_of_the_stands")),
        format!("wait {} s", duration("champions_guard")),
        format!("above {}%", gate(false)),
    ] {
        assert!(
            counterplay.contains(&phrase),
            "{phrase:?} in {counterplay:?}"
        );
    }
}

/// The Gladiator's kit file (Phase 3a): the abilities and passives named
/// under `## Abilities` and `## Passives` in docs/classes/gladiator.md
/// (each a `###` heading followed by its `**Category:**`).
const GLADIATOR_KIT: &str = include_str!("../../../../docs/classes/gladiator.md");

/// The names of a kit file's abilities (`## Abilities`) and passives
/// (`## Passives`), in order.
fn kit_file_names(kit: &str) -> (Vec<&str>, Vec<&str>) {
    let (mut abilities, mut passives) = (Vec::new(), Vec::new());
    let mut section = "";
    let lines: Vec<&str> = kit.lines().collect();
    for (at, line) in lines.iter().enumerate() {
        // The next written line (kit files may leave a blank line after a
        // heading) says whether the heading is an ability's.
        let next = lines[at + 1..].iter().find(|next| !next.trim().is_empty());
        if let Some(title) = line.strip_prefix("## ") {
            section = title.trim();
        } else if let Some(name) = line.strip_prefix("### ")
            && next.is_some_and(|next| next.starts_with("- **Category:**"))
        {
            match section {
                "Abilities" => abilities.push(name.trim()),
                "Passives" => passives.push(name.trim()),
                _ => {}
            }
        }
    }
    (abilities, passives)
}

/// The Gladiator's data holds every ability and passive of its kit file by
/// name and nothing else: no fixture leaks in, every ability is Martial
/// with an icon, a look and a tooltip, and it is playable (its bots play
/// the kit since Phase 3 step c, ADR 0126) with the shared Break Free
/// closing its kit and its guide still unchecked until step f. Names and
/// shapes only, never numbers (the data is tuned).
#[test]
fn the_gladiator_data_holds_its_kit_file() {
    let data = CombatData::embedded();
    let file = data.class_of(Class::Gladiator).unwrap();
    let (abilities, passives) = kit_file_names(GLADIATOR_KIT);
    assert_eq!(abilities.len(), 20, "{abilities:?}");
    assert_eq!(passives, ["Two-Handed Arc", "Spectacle"]);
    // Every kit ability but the shared Break Free (combat.toml) is the
    // class's own, in the kit file's order.
    let own: Vec<&str> = file.abilities.iter().map(|a| a.name.as_str()).collect();
    let expected: Vec<&str> = abilities
        .iter()
        .copied()
        .filter(|name| *name != "Break Free (shared)")
        .collect();
    assert_eq!(own, expected);
    assert!(abilities.contains(&"Break Free (shared)"));
    assert_eq!(
        data.shared()
            .map(|spell| data.ability(spell).name.as_str())
            .collect::<Vec<_>>(),
        ["Break Free"]
    );
    // Spectacle is a passive of the class; Two-Handed Arc is its weapon
    // and the Momentum each swing grants.
    let names: Vec<&str> = file.passives.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Spectacle"]);
    assert_eq!(file.auto_attack.weapon, Weapon::TwoHanded);
    assert!(
        file.resources
            .iter()
            .flat_map(|resource| &resource.gains)
            .any(|gain| gain.trigger == GainTrigger::OnSwing && gain.amount > 0)
    );
    // No fixture leaks in, and every ability carries its presentation.
    let fixture_ids: Vec<&str> = [Class::Test, Class::TestMelee]
        .into_iter()
        .flat_map(|class| &data.class_of(class).unwrap().abilities)
        .map(|ability| ability.id.as_str())
        .collect();
    for ability in &file.abilities {
        assert!(!ability.id.starts_with("test_"), "{}", ability.id);
        assert!(
            !fixture_ids.contains(&ability.id.as_str()),
            "{}",
            ability.id
        );
        assert_eq!(ability.school, "Martial", "{}", ability.id);
        assert!(ability.icon_id.is_some(), "{}", ability.id);
        assert!(ability.vfx_id.is_some(), "{}", ability.id);
        assert!(ability.tooltip.is_some(), "{}", ability.id);
    }
    // Its icons (step d): every passive, the weapon attack (Two-Handed
    // Arc) and the class emblem name one.
    for passive in &file.passives {
        assert!(passive.icon_id.is_some(), "{}", passive.id);
    }
    assert!(file.attack.as_ref().is_some_and(|a| a.icon_id.is_some()));
    assert!(file.emblem.is_some());
    // Playable and offered: its own kit closed by the shared Break Free,
    // the guide complete and checked against the kit (step f).
    assert!(file.playable && !file.fixture);
    assert!(data.is_playable(Class::Gladiator) && data.is_offered(Class::Gladiator));
    let kit = data.kit_of(Class::Gladiator);
    assert_eq!(kit.len(), file.abilities.len() + 1);
    assert_eq!(
        kit.last().map(|&spell| data.ability(spell).id.as_str()),
        Some("break_free")
    );
    assert!(file.guide.checked);
}

/// The Nightblade's kit file (Phase 3a).
const NIGHTBLADE_KIT: &str = include_str!("../../../../docs/classes/nightblade.md");

/// The Nightblade's data holds every ability and passive of its kit file
/// by name and nothing else (Phase 3 step a), and carries the user's
/// decisions for it (2026-12-13) as shapes: every Blade ability a weapon
/// blow and every Umbral one a spell (7), no buff purgeable (6), Shroud the
/// Eyes on one target (5), the shade repeating only direct hits (4), Hollow
/// Rend putting on the real Gloomscar (3), Moonless Hour doubling only the
/// builders' own Dread (2) and the ambush's Dread for builders and Dusk
/// Verdict only (1). Playable since its bots play the kit (step c, ADR
/// 0126). Names and shapes only, never numbers (the data is tuned).
#[test]
fn the_nightblade_data_holds_its_kit_file() {
    let data = CombatData::embedded();
    let file = data.class_of(Class::Nightblade).unwrap();
    let (abilities, passives) = kit_file_names(NIGHTBLADE_KIT);
    assert_eq!(abilities.len(), 23, "{abilities:?}");
    assert!(abilities.contains(&"Break Free (shared)"));
    let own: Vec<&str> = file.abilities.iter().map(|a| a.name.as_str()).collect();
    let expected: Vec<&str> = abilities
        .iter()
        .copied()
        .filter(|name| *name != "Break Free (shared)")
        .collect();
    assert_eq!(own, expected);
    // From the Dark is a passive of the class; Paired Blades is its weapon
    // (`auto_attack` and the Energy `OnSwing` gain), as the Gladiator's
    // Two-Handed Arc.
    assert_eq!(passives, ["From the Dark", "Paired Blades"]);
    let names: Vec<&str> = file.passives.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["From the Dark"]);
    assert_eq!(file.auto_attack.weapon, Weapon::OneHanded);
    assert!(file.attack.as_ref().is_some_and(|attack| attack.weapon));
    assert!(file.emblem.is_some());
    for passive in &file.passives {
        assert!(passive.icon_id.is_some(), "{}", passive.id);
    }
    let fixture_ids: Vec<&str> = [Class::Test, Class::TestMelee]
        .into_iter()
        .flat_map(|class| &data.class_of(class).unwrap().abilities)
        .map(|ability| ability.id.as_str())
        .collect();
    let ability = |id: &str| {
        file.abilities
            .iter()
            .find(|ability| ability.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    for ability in &file.abilities {
        assert!(
            !fixture_ids.contains(&ability.id.as_str()),
            "{}",
            ability.id
        );
        assert!(ability.icon_id.is_some(), "{}", ability.id);
        assert!(ability.vfx_id.is_some(), "{}", ability.id);
        assert!(ability.tooltip.is_some(), "{}", ability.id);
        // (7) Blade is a weapon blow, Umbral a spell.
        match ability.school.as_str() {
            "Blade" => assert!(ability.weapon, "{}", ability.id),
            "Umbral" => assert!(!ability.weapon, "{}", ability.id),
            other => panic!("{}: school {other}", ability.id),
        }
        // (6) Every buff it leaves is `None`.
        for leaf in ability.leaves() {
            if leaf.lasts() && !leaf.leaves_debuff() {
                let dispel = leaf.own_dispel().or(ability.dispel);
                assert_eq!(
                    dispel,
                    Some(crate::dispel::DispelType::Undispellable),
                    "{}",
                    ability.id
                );
            }
        }
    }
    // (5) One target at a time.
    assert!(ability("shroud_the_eyes").one_target);
    // (4) The shade repeats the direct hits only.
    let shade = file
        .units
        .iter()
        .find_map(|unit| unit.mirror.as_ref())
        .expect("Umbral Double's shade");
    assert_eq!(
        shade.abilities,
        [
            "twinfang_cut",
            "crescent_toss",
            "twilight_reel",
            "quiet_severance"
        ]
    );
    // (3) Hollow Rend puts on Gloomscar itself.
    assert!(ability("hollow_rend").effects.iter().any(|effect| matches!(
        effect,
        EffectData::ApplyAura { ability, .. } if ability == "gloomscar"
    )));
    // (2) Moonless Hour changes no Dread gain itself: each builder's own
    // gain turns on its aura.
    assert!(
        !ability("moonless_hour")
            .leaves()
            .iter()
            .any(|leaf| matches!(
                leaf,
                EffectData::ResourceRates { resource, .. } if resource == "Dread"
            ))
    );
    for builder in ["twinfang_cut", "crescent_toss"] {
        assert!(
            ability(builder).effects.iter().any(|effect| matches!(
                effect,
                EffectData::Conditional {
                    condition: ConditionData::CasterHasAura { ability },
                    ..
                } if ability == "moonless_hour"
            )),
            "{builder}"
        );
    }
    // (1) The ambush's Dread: builders and Dusk Verdict, no finisher.
    let ambush = file
        .passives
        .iter()
        .flat_map(|passive| &passive.effects)
        .find_map(|effect| match effect {
            PassiveEffectData::ResourceGain { gain, .. }
                if gain.trigger == GainTrigger::OnAmbush =>
            {
                Some(&gain.abilities)
            }
            _ => None,
        })
        .expect("From the Dark's ambush Dread");
    assert_eq!(*ambush, ["twinfang_cut", "crescent_toss", "dusk_verdict"]);
    assert!(ambush.iter().all(|id| ability(id).spend_all.is_none()));
    // Playable and offered: its own kit closed by the shared Break Free,
    // the guide complete and checked against the kit (step f).
    assert!(file.playable && !file.fixture);
    assert!(data.is_playable(Class::Nightblade) && data.is_offered(Class::Nightblade));
    let kit = data.kit_of(Class::Nightblade);
    assert_eq!(kit.len(), file.abilities.len() + 1);
    assert_eq!(
        kit.last().map(|&spell| data.ability(spell).id.as_str()),
        Some("break_free")
    );
    assert!(file.guide.checked);
    // Every ability states its numbers through a template (step f).
    for ability in &file.abilities {
        assert!(ability.tooltip.is_some(), "{}", ability.id);
    }
}

/// The Nightblade's guide (Phase 3 step f, ADR 0124) states the kit's
/// numbers as the data has them: the guide has no placeholders, so this
/// fails when a retune leaves its typed numbers stale (edit the guide).
/// Also the names Umbral Double's tooltip types: the abilities its shade
/// repeats.
#[test]
fn the_nightblade_guide_matches_its_data() {
    let data = CombatData::embedded();
    let class = data.class_of(Class::Nightblade).unwrap();
    let guide = &class.guide;
    assert!(guide.checked);
    let ability = |id: &str| {
        class
            .abilities
            .iter()
            .find(|a| a.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    let resource = |id: &str| class.resources.iter().find(|r| r.id == id).unwrap();
    // A builder's Dread: its `Conditional` on Moonless Hour, doubled under
    // it (`then`) and plain otherwise (`else`).
    let builder = |id: &str| {
        ability(id)
            .effects
            .iter()
            .find_map(|e| match e {
                EffectData::Conditional {
                    condition: ConditionData::CasterHasAura { ability },
                    then,
                    otherwise,
                } if ability == "moonless_hour" => {
                    let gain = |branch: &[EffectData]| {
                        branch.iter().find_map(|e| match e {
                            EffectData::GainResource {
                                resource, amount, ..
                            } if resource == "Dread" => Some(*amount),
                            _ => None,
                        })
                    };
                    Some((gain(then).unwrap(), gain(otherwise).unwrap()))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("{id}: Dread on Moonless Hour"))
    };
    let (twinfang_moonless, twinfang) = builder("twinfang_cut");
    let (toss_moonless, toss) = builder("crescent_toss");
    assert_eq!(twinfang_moonless, 2 * twinfang, "the guide says doubled");
    assert_eq!(toss_moonless, 2 * toss, "the guide says doubled");
    // The area hits: Dread for each enemy struck, the same for both.
    let area_gain = |id: &str| {
        ability(id)
            .effects
            .iter()
            .find_map(|e| match e {
                EffectData::GainResource { amount, .. } => Some(*amount),
                _ => None,
            })
            .unwrap()
    };
    let area = area_gain("twilight_reel");
    assert_eq!(area, area_gain("nightburst"), "one number for both");
    // From the Dark's two Dread rules.
    let passive_gain = |trigger: GainTrigger| {
        class
            .passives
            .iter()
            .flat_map(|p| &p.effects)
            .find_map(|e| match e {
                PassiveEffectData::ResourceGain { gain, .. } if gain.trigger == trigger => {
                    Some(gain)
                }
                _ => None,
            })
            .unwrap()
    };
    let ambush = passive_gain(GainTrigger::OnAmbush);
    // "builder ambush": no finisher's ambush builds Dread (decision 1).
    assert!(
        ambush
            .abilities
            .iter()
            .all(|id| ability(id).spend_all.is_none())
    );
    let behind = passive_gain(GainTrigger::OnSpellFromBehind).amount;
    let energy = resource("Energy");
    let regen = energy.regen.unwrap();
    assert_eq!(regen.every_ms, 1_000, "the guide says a second");
    let swing = energy
        .gains
        .iter()
        .find(|g| g.trigger == GainTrigger::OnSwing)
        .unwrap()
        .amount;
    let dread = resource("Dread");
    let decay = dread.decay.unwrap();
    assert_eq!(decay.every_ms, 1_000, "the guide says a second");
    assert_eq!(
        decay.when,
        DecayWhen::NoDamageDealt,
        "not hitting: dealing no damage"
    );
    let finishers = [
        "quiet_severance",
        "hollow_rend",
        "hiltfall",
        "feast_of_fear",
    ];
    let first = ability("quiet_severance").spend_all.as_ref().unwrap();
    let min = first.min;
    // Every finisher gives back the same Energy (the user's decision
    // 2026-12-14).
    let refund = first.refund.clone().expect("finishers refund Energy");
    assert_eq!(refund.resource, "Energy");
    for id in finishers {
        let spend = ability(id).spend_all.as_ref().unwrap();
        assert_eq!((spend.resource.as_str(), spend.min), ("Dread", min), "{id}");
        assert_eq!(spend.refund.as_ref(), Some(&refund), "{id}");
    }
    for phrase in [
        format!(
            "Energy +{} a second, +{swing} a swing, +{} per {} Dread spent",
            regen.amount, refund.amount, refund.per
        ),
        format!("Twinfang Cut +{twinfang}"),
        format!("Crescent Toss +{toss}"),
        format!("area hits +{area} each"),
        format!("builder ambush +{}", ambush.amount),
        format!("from behind +{behind}"),
        format!("Finishers spend all ({min}+)"),
        format!(
            "Decays {} a second after {} s",
            decay.amount,
            decay.after_ms.unwrap() / 1_000
        ),
    ] {
        assert!(
            guide.resource.contains(&phrase),
            "{phrase:?} in {:?}",
            guide.resource
        );
    }
    // The opener: an ambush by Twinfang Cut from behind, then Hiltfall's
    // stun at that Dread.
    let opener_dread = ambush.amount + twinfang + behind;
    let hiltfall = ability("hiltfall")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::ApplyCC {
                duration_ms,
                per_spent_steps,
                ..
            } => Some((*duration_ms, per_spent_steps.clone())),
            _ => None,
        })
        .unwrap();
    let stun_ms = hiltfall.0
        + hiltfall
            .1
            .iter()
            .filter(|step| step.at_least <= opener_dread)
            .map(|step| step.add_ms)
            .max()
            .unwrap_or(0);
    assert!(
        guide
            .opener
            .contains(&format!("Twinfang Cut for {opener_dread} Dread")),
        "{:?}",
        guide.opener
    );
    assert!(
        guide
            .opener
            .contains(&format!("Hiltfall stuns for {} s", stun_ms / 1_000)),
        "{:?}",
        guide.opener
    );
    // Dusk Verdict's window, Nightburst's cap and the first stun step.
    let below = ability("dusk_verdict")
        .conditions
        .iter()
        .find_map(|c| match c {
            ConditionData::TargetHealthBelow { percent } => Some(*percent),
            _ => None,
        })
        .unwrap();
    assert!(
        guide
            .burst
            .contains(&format!("Dusk Verdict below {below}%"))
    );
    let cap = ability("nightburst").area.as_ref().unwrap().max_targets;
    assert!(guide.reset.contains(&format!("up to {cap} nearby enemies")));
    let counterplay = guide.counterplay.join(" | ");
    let first_step = hiltfall.1.first().unwrap().at_least;
    assert!(
        counterplay.contains(&format!("At {first_step}+ Dread")),
        "{counterplay:?}"
    );
    // Umbral Double's tooltip names the abilities its shade repeats.
    let shade = class.units.iter().find(|u| u.id == "umbral_shade").unwrap();
    let tooltip = ability("umbral_double").tooltip.as_deref().unwrap();
    for id in &shade.mirror.as_ref().unwrap().abilities {
        assert!(tooltip.contains(&ability(id).name), "{id} in {tooltip:?}");
    }
}

const SUNWARDEN_KIT: &str = include_str!("../../../../docs/classes/sunwarden.md");

/// The Sunwarden's guide (ADR 0124, step f) against its data: every Zeal
/// gain its Resource line lists, the decay, the opener's Zeal, the burst's
/// thresholds and its counterplay's numbers, all typed, so a retune that
/// leaves one stale fails here. Burn Clean's tooltip names its categories
/// in words, checked too.
#[test]
fn the_sunwarden_guide_matches_its_data() {
    use crate::dispel::DispelType;
    use crate::spells::DamageCategory;
    let data = CombatData::embedded();
    let class = data.class_of(Class::Sunwarden).unwrap();
    let guide = &class.guide;
    assert!(guide.checked);
    let ability = |id: &str| {
        class
            .abilities
            .iter()
            .find(|a| a.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    // A builder's own Zeal (its `GainResource`).
    let gain = |id: &str| {
        ability(id)
            .effects
            .iter()
            .find_map(|e| match e {
                EffectData::GainResource {
                    resource, amount, ..
                } if resource == "Zeal" => Some(*amount),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{id}: Zeal"))
    };
    // Chainsweep's two branches: on a snared target (`then`) and not.
    let (snared, plain) = ability("chainsweep")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Conditional {
                condition: ConditionData::TargetSlowedOrRooted,
                then,
                otherwise,
            } => {
                let zeal = |branch: &[EffectData]| {
                    branch.iter().find_map(|e| match e {
                        EffectData::GainResource { amount, .. } => Some(*amount),
                        _ => None,
                    })
                };
                Some((zeal(then).unwrap(), zeal(otherwise).unwrap()))
            }
            _ => None,
        })
        .unwrap();
    let zeal = class.resources.iter().find(|r| r.id == "Zeal").unwrap();
    let rule = |trigger: GainTrigger| {
        zeal.gains
            .iter()
            .find(|g| g.trigger == trigger)
            .unwrap_or_else(|| panic!("{trigger:?}"))
    };
    let swing = rule(GainTrigger::OnSwing).amount;
    let witness = rule(GainTrigger::OnAllyDamagedNearby);
    let slag = rule(GainTrigger::OnDamageTaken);
    assert_eq!(slag.while_aura.as_deref(), Some("slagskin"));
    let vigil = ability("molten_vigil")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::ResourceRates { gain_percent, .. } => Some(*gain_percent),
            _ => None,
        })
        .unwrap();
    let decay = zeal.decay.unwrap();
    assert_eq!(decay.every_ms, 1_000, "the guide says a second");
    assert_eq!(decay.when, DecayWhen::NoGain, "with no gain");
    for phrase in [
        format!("swings +{swing}"),
        format!("Anvil Blow +{}", gain("anvil_blow")),
        format!("Chainsweep +{plain} (+{snared} if snared)"),
        format!("Crucible Blow +{}", gain("crucible_blow")),
        format!("Chainvault +{}", gain("chainvault")),
        format!("Hobbling Chain +{}", gain("hobbling_chain")),
        format!(
            "+{} per {}% health a near ally loses",
            witness.amount,
            witness.every_percent.unwrap()
        ),
        format!("+{} a hit in Slagskin", slag.amount),
        format!("Vigil +{vigil}%"),
        format!(
            "Decays {} a second after {} s",
            decay.amount,
            decay.after_ms.unwrap() / 1_000
        ),
    ] {
        assert!(
            guide.resource.contains(&phrase),
            "{phrase:?} in {:?}",
            guide.resource
        );
    }
    // The opener: Chainvault, Anvil Blow and Hobbling Chain reach a
    // Searbrand's Zeal.
    let searbrand = ability("searbrand").resource_cost;
    assert!(
        guide.opener.contains(&format!("reach {searbrand} Zeal")),
        "{:?}",
        guide.opener
    );
    assert!(gain("chainvault") + gain("anvil_blow") + gain("hobbling_chain") >= searbrand);
    // The burst: White Heat's Zeal and Sundown's window.
    let white_heat = class
        .passives
        .iter()
        .flat_map(|p| &p.effects)
        .find_map(|e| match e {
            PassiveEffectData::Threshold {
                at_least, ability, ..
            } if ability == "white_heat" => Some(*at_least),
            _ => None,
        })
        .unwrap();
    let below = ability("sundown")
        .conditions
        .iter()
        .find_map(|c| match c {
            ConditionData::TargetHealthBelow { percent } => Some(*percent),
            _ => None,
        })
        .unwrap();
    // White Heat's tooltip reads its Zeal from the data.
    let tooltip = ability("white_heat").tooltip.as_deref().unwrap();
    assert!(tooltip.contains("At {threshold} or more"), "{tooltip:?}");
    for phrase in [
        format!("above {white_heat} for White Heat"),
        format!("Sundown below {below}%"),
    ] {
        assert!(
            guide.burst.contains(&phrase),
            "{phrase:?} in {:?}",
            guide.burst
        );
    }
    // Kiln Flash: its cap ("up to three"), cast and reach; the Vigil's
    // splash radius.
    let kiln = ability("kiln_flash");
    let area = kiln.area.as_ref().unwrap();
    assert_eq!(area.max_targets, 3, "the guide says up to three");
    assert!(
        guide
            .defensive
            .contains("Kiln Flash on up to three attackers")
    );
    let ShapeData::AroundCaster { radius_mm } = area.shape else {
        panic!("Kiln Flash is around the caster");
    };
    let splash = ability("molten_vigil")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::ModifyAbilities {
                splash: Some(splash),
                ..
            } => Some(splash.radius_mm),
            _ => None,
        })
        .unwrap();
    let seconds = |ms: u32| format!("{}", f64::from(ms) / 1_000.0);
    for phrase in [
        format!("{white_heat}+ Zeal"),
        format!("the {} m splash", splash / 1_000),
        format!("Kiln Flash's {} s cast", seconds(kiln.cast_time_ms)),
        format!("step out of {} m", radius_mm / 1_000),
    ] {
        assert!(
            guide
                .counterplay
                .iter()
                .any(|point| point.contains(&phrase)),
            "{phrase:?} in {:?}",
            guide.counterplay
        );
    }
    // Burn Clean's tooltip names what it takes in words.
    let cleanse = ability("burn_clean")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Cleanse {
                types, categories, ..
            } => Some((types.clone(), categories.clone())),
            _ => None,
        })
        .unwrap();
    assert_eq!(cleanse.0, [DispelType::Bleed]);
    assert_eq!(
        cleanse.1,
        [
            DamageCategory::Poison,
            DamageCategory::Blood,
            DamageCategory::Shadow,
            DamageCategory::Nature
        ]
    );
    assert!(
        ability("burn_clean")
            .tooltip
            .as_deref()
            .unwrap()
            .contains("one Poison, Blood, Shadow or Nature damage over time or one bleed")
    );
}

/// The Sunwarden's data holds every ability and passive of its kit file by
/// name and nothing else (Phase 3 step a), and carries the user's
/// decisions for it (2026-12-13) as shapes: every hammer and chain ability
/// a weapon blow in the Weapon school and every other one a Radiant spell;
/// every lasting Radiant effect Magic and every weapon one undispellable
/// (Crucible Blow's Radiant debuff, Slagburn's healing reduction and the
/// passives' hidden abilities aside); Molten Vigil raising every Zeal gain
/// and splashing Searbrand; Chainvault blocked by roots; Rescue Chain a
/// pull roots stop; Slagskin's Zeal from every enemy hit while it lasts;
/// Sun Tithe's shield on the lowest ally in reach, larger in the Vigil;
/// Chainsweep's gain turning on a slowed or rooted target. Its passives'
/// abilities (`passive = true`) are no kit-file abilities. Playable since
/// its bots play the kit (step c). Names and shapes only, never numbers.
#[test]
fn the_sunwarden_data_holds_its_kit_file() {
    use crate::dispel::DispelType;
    let data = CombatData::embedded();
    let file = data.class_of(Class::Sunwarden).unwrap();
    let (abilities, passives) = kit_file_names(SUNWARDEN_KIT);
    assert_eq!(abilities.len(), 23, "{abilities:?}");
    assert!(abilities.contains(&"Break Free (shared)"));
    let own: Vec<&str> = file
        .abilities
        .iter()
        .filter(|a| !a.passive)
        .map(|a| a.name.as_str())
        .collect();
    let expected: Vec<&str> = abilities
        .iter()
        .copied()
        .filter(|name| *name != "Break Free (shared)")
        .collect();
    assert_eq!(own, expected);
    assert_eq!(passives, ["Sun Tithe", "White Heat"]);
    let names: Vec<&str> = file.passives.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, passives);
    let hidden: Vec<&str> = file
        .abilities
        .iter()
        .filter(|a| a.passive)
        .map(|a| a.name.as_str())
        .collect();
    assert_eq!(hidden, passives, "each passive's hidden ability");
    assert_eq!(file.auto_attack.weapon, Weapon::TwoHanded);
    assert!(file.attack.as_ref().is_some_and(|attack| attack.weapon));
    assert!(file.emblem.is_some());
    for passive in &file.passives {
        assert!(passive.icon_id.is_some(), "{}", passive.id);
    }
    let fixture_ids: Vec<&str> = [Class::Test, Class::TestMelee]
        .into_iter()
        .flat_map(|class| &data.class_of(class).unwrap().abilities)
        .map(|ability| ability.id.as_str())
        .collect();
    let ability = |id: &str| {
        file.abilities
            .iter()
            .find(|ability| ability.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    for ability in &file.abilities {
        assert!(
            !fixture_ids.contains(&ability.id.as_str()),
            "{}",
            ability.id
        );
        // A passive's hidden ability names no icon: it shows its passive's
        // (the loader requires none of it).
        assert_eq!(
            ability.icon_id.is_some(),
            !ability.passive,
            "{}",
            ability.id
        );
        assert!(ability.tooltip.is_some(), "{}", ability.id);
        match ability.school.as_str() {
            "Weapon" => assert!(ability.weapon, "{}", ability.id),
            "Radiant" => assert!(!ability.weapon, "{}", ability.id),
            other => panic!("{}: school {other}", ability.id),
        }
        // Radiant effects Magic, weapon effects `None`.
        for leaf in ability.leaves() {
            if !leaf.lasts() || ability.passive {
                continue;
            }
            let dispel = leaf.own_dispel().or(ability.dispel);
            let healing_reduction = matches!(leaf, EffectData::HealingTaken { .. });
            let expected = if healing_reduction {
                DispelType::Undispellable
            } else if ability.school == "Radiant" || ability.id == "crucible_blow" {
                DispelType::Magic
            } else {
                DispelType::Undispellable
            };
            // Crucible Blow's blow itself leaves nothing; its debuff is
            // Radiant (its own school) and Magic.
            assert_eq!(dispel, Some(expected), "{}", ability.id);
        }
    }
    // Molten Vigil: every Zeal gain raised, Searbrand splashing.
    let vigil = ability("molten_vigil");
    assert!(vigil.effects.iter().any(|effect| matches!(
        effect,
        EffectData::ResourceRates { resource, gain_percent, .. }
            if resource == "Zeal" && *gain_percent > 0
    )));
    assert!(vigil.effects.iter().any(|effect| matches!(
        effect,
        EffectData::ModifyAbilities { abilities, splash: Some(_), .. }
            if abilities.iter().any(|a| a == "searbrand")
    )));
    // Chainvault: a charge roots stop; Rescue Chain a pull to the caster.
    assert!(ability("chainvault").effects.iter().any(|effect| matches!(
        effect,
        EffectData::Charge {
            blocked_by_root: true,
            ..
        }
    )));
    assert!(
        ability("rescue_chain")
            .effects
            .iter()
            .any(|effect| matches!(effect, EffectData::Pull { .. }))
    );
    // Chainsweep's gain turns on a slowed or rooted target.
    assert!(ability("chainsweep").effects.iter().any(|effect| matches!(
        effect,
        EffectData::Conditional {
            condition: ConditionData::TargetSlowedOrRooted,
            ..
        }
    )));
    // Slagskin's Zeal: every hit taken while it lasts.
    assert!(file.resources.iter().flat_map(|r| &r.gains).any(|gain| {
        gain.trigger == GainTrigger::OnDamageTaken && gain.while_aura.as_deref() == Some("slagskin")
    }));
    // Playable and offered: its own kit closed by the shared Break Free,
    // the guide complete and checked against the data (step f).
    assert!(file.playable && !file.fixture);
    assert!(data.is_playable(Class::Sunwarden) && data.is_offered(Class::Sunwarden));
    assert!(file.guide.checked);
}

const NECROMANCER_KIT: &str = include_str!("../../../../docs/classes/necromancer.md");

/// The Necromancer's data holds every ability and passive of its kit file
/// by name and nothing else (Phase 3 step a), in the kit file's order, and
/// carries the user's decisions for it (2026-12-14) as shapes: every
/// ability a spell of the Shadow or Necromancy school; the curses Curse,
/// the crowd control and buffs Magic, Sealed Phylactery and Hollow Brand
/// undispellable; Clutching Dead's stun longer with a Ghoul near; Unleash
/// the Starved needing a Ghoul; the Ghoul a melee-reach unit whose cap
/// Gravetide raises; Soulwither's Souls on every second pulse, every pulse
/// under Gravetide; Rend the Ward's Soul for what it takes; the area
/// control caps 3. Its passive's ability (`passive = true`) is no kit-file
/// ability. Playable since its bots play the kit (step c), the guide
/// unchecked (step f). Names and shapes only, never numbers.
#[test]
fn the_necromancer_data_holds_its_kit_file() {
    use crate::dispel::DispelType;
    let data = CombatData::embedded();
    let file = data.class_of(Class::Necromancer).unwrap();
    let (abilities, passives) = kit_file_names(NECROMANCER_KIT);
    assert_eq!(abilities.len(), 22, "{abilities:?}");
    assert!(abilities.contains(&"Break Free (shared)"));
    let own: Vec<&str> = file
        .abilities
        .iter()
        .filter(|a| !a.passive)
        .map(|a| a.name.as_str())
        .collect();
    let expected: Vec<&str> = abilities
        .iter()
        .copied()
        .filter(|name| *name != "Break Free (shared)")
        .collect();
    assert_eq!(own, expected);
    assert_eq!(passives, ["Ledger of Souls", "The Hollow Host"]);
    let names: Vec<&str> = file.passives.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, passives);
    let hidden: Vec<&str> = file
        .abilities
        .iter()
        .filter(|a| a.passive)
        .map(|a| a.name.as_str())
        .collect();
    assert_eq!(hidden, ["The Hollow Host"], "the Hollow Host's proc");
    assert_eq!(file.auto_attack.weapon, Weapon::None);
    assert_eq!(
        file.attack
            .as_ref()
            .and_then(|attack| attack.spell.as_deref()),
        Some("pallid_bolt")
    );
    assert!(file.emblem.is_some());
    for passive in &file.passives {
        assert!(passive.icon_id.is_some(), "{}", passive.id);
    }
    let ability = |id: &str| {
        file.abilities
            .iter()
            .find(|ability| ability.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    for ability in &file.abilities {
        assert_eq!(
            ability.icon_id.is_some(),
            !ability.passive,
            "{}",
            ability.id
        );
        assert!(ability.tooltip.is_some(), "{}", ability.id);
        assert!(!ability.weapon, "{}", ability.id);
        assert!(
            ["Shadow", "Necromancy"].contains(&ability.school.as_str()),
            "{}: {}",
            ability.id,
            ability.school
        );
        if ability.passive {
            continue;
        }
        let wanted = match ability.id.as_str() {
            "soulwither" | "weight_of_years" | "unleash_the_starved" => DispelType::Curse,
            "clutching_dead"
            | "dread_visitation"
            | "choir_of_the_unburied"
            | "gravemire"
            | "gravetide"
            | "ossuary_mantle"
            | "funeral_march"
            | "grave_wardens" => DispelType::Magic,
            _ => DispelType::Undispellable,
        };
        for leaf in ability.leaves() {
            if leaf.lasts() {
                assert_eq!(
                    leaf.own_dispel().or(ability.dispel),
                    Some(wanted),
                    "{}",
                    ability.id
                );
            }
        }
    }
    // Clutching Dead: longer with a Ghoul within reach of the target.
    assert!(
        ability("clutching_dead")
            .effects
            .iter()
            .any(|effect| matches!(
                effect,
                EffectData::Conditional {
                    condition: ConditionData::SummonWithin { .. },
                    ..
                }
            ))
    );
    // Unleash the Starved needs a Ghoul; Ossuary Mantle and Carrion Bloom
    // spend them; Funeral March shares itself with them.
    let uses = |id: &str| {
        ability(id)
            .summons
            .clone()
            .unwrap_or_else(|| panic!("{id}"))
    };
    assert!(uses("unleash_the_starved").at_least >= 1);
    assert!(uses("ossuary_mantle").consume == 3);
    assert!(uses("funeral_march").share);
    // The Ghoul: melee reach, its cap raised by Gravetide.
    let ghoul = file.units.iter().find(|unit| unit.id == "ghoul").unwrap();
    assert!(
        ghoul
            .cap_raised_by
            .iter()
            .any(|raise| raise.ability == "gravetide")
    );
    // Ledger of Souls: Soulwither's every second pulse, every pulse under
    // Gravetide, and Rend the Ward's takes.
    let gains: Vec<&GainData> = file
        .passives
        .iter()
        .flat_map(|passive| &passive.effects)
        .filter_map(|effect| match effect {
            PassiveEffectData::ResourceGain { resource, gain } if resource == "Souls" => Some(gain),
            _ => None,
        })
        .collect();
    assert!(
        gains
            .iter()
            .any(|gain| gain.trigger == GainTrigger::OnDotTick
                && gain.every_pulse == Some(2)
                && gain.unless_aura.as_deref() == Some("gravetide"))
    );
    assert!(
        gains
            .iter()
            .any(|gain| gain.trigger == GainTrigger::OnDotTick
                && gain.every_pulse.is_none()
                && gain.while_aura.as_deref() == Some("gravetide"))
    );
    assert!(
        gains.iter().any(
            |gain| gain.trigger == GainTrigger::OnDispel && gain.abilities == ["rend_the_ward"]
        )
    );
    // Area control caps 3 (the leftover "two" fixed in the kit text).
    for id in ["choir_of_the_unburied", "gravemire"] {
        assert_eq!(ability(id).area.as_ref().unwrap().max_targets, 3, "{id}");
    }
    assert!(file.playable && !file.fixture);
    assert!(data.is_playable(Class::Necromancer) && data.is_offered(Class::Necromancer));
    assert!(file.guide.checked, "checked in step f");
}

/// The Riftcaller's kit file (Phase 3a).
const RIFTCALLER_KIT: &str = include_str!("../../../../docs/classes/riftcaller.md");

/// The Riftcaller's data holds every ability and passive of its kit file
/// by name and nothing else: Arcane or Rift, an icon and a tooltip each,
/// no weapon blow; Rift Bolt is the attack (its id keeping the test kit's
/// `rift_bolt` free); every lasting effect Magic but Unravelled (a healing
/// reduction) and Interstice's own slow; Tears capped at 2, 3 under
/// Seamrend; Bent Haven capped a side; Seamrend's bonus leaving Fold Shut
/// alone; Restless Space and Score the Air's Flux. Playable (its bots play
/// the kit, ADR 0126), its guide checked in step f. Names and shapes only,
/// never numbers (the data is tuned).
#[test]
fn the_riftcaller_data_holds_its_kit_file() {
    use crate::dispel::DispelType;
    let data = CombatData::embedded();
    let file = data.class_of(Class::Riftcaller).unwrap();
    let (abilities, passives) = kit_file_names(RIFTCALLER_KIT);
    assert_eq!(abilities.len(), 23, "{abilities:?}");
    assert!(abilities.contains(&"Break Free (shared)"));
    let own: Vec<&str> = file
        .abilities
        .iter()
        .filter(|a| !a.passive)
        .map(|a| a.name.as_str())
        .collect();
    let expected: Vec<&str> = abilities
        .iter()
        .copied()
        .filter(|name| *name != "Break Free (shared)")
        .collect();
    assert_eq!(own, expected);
    assert_eq!(passives, ["Restless Space", "Brimming"]);
    let names: Vec<&str> = file.passives.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, passives);
    let hidden: Vec<&str> = file
        .abilities
        .iter()
        .filter(|a| a.passive)
        .map(|a| a.name.as_str())
        .collect();
    assert_eq!(hidden, ["Brimming"], "Brimming's auras");
    assert_eq!(file.auto_attack.weapon, Weapon::None);
    assert_eq!(
        file.attack
            .as_ref()
            .and_then(|attack| attack.spell.as_deref()),
        Some("riftcaller_rift_bolt")
    );
    assert!(file.emblem.is_some());
    for passive in &file.passives {
        assert!(passive.icon_id.is_some(), "{}", passive.id);
    }
    let ability = |id: &str| {
        file.abilities
            .iter()
            .find(|ability| ability.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    for ability in &file.abilities {
        assert_eq!(
            ability.icon_id.is_some(),
            !ability.passive,
            "{}",
            ability.id
        );
        assert!(ability.tooltip.is_some(), "{}", ability.id);
        assert!(!ability.weapon, "{}", ability.id);
        assert!(
            ["Arcane", "Rift"].contains(&ability.school.as_str()),
            "{}: {}",
            ability.id,
            ability.school
        );
        if ability.passive {
            continue;
        }
        // Every Rift and Arcane effect is Magic (proposed, to confirm),
        // Seamrend included; Unravelled is a healing reduction.
        for leaf in ability.leaves() {
            if !leaf.lasts() {
                continue;
            }
            let wanted = match leaf {
                EffectData::HealingTaken { percent, .. } if *percent < 0 => {
                    DispelType::Undispellable
                }
                EffectData::MovementSpeed { percent, .. }
                    if *percent < 0 && ability.id == "interstice" =>
                {
                    DispelType::Undispellable
                }
                _ => DispelType::Magic,
            };
            assert_eq!(
                leaf.own_dispel().or(ability.dispel),
                Some(wanted),
                "{}",
                ability.id
            );
        }
        // Every damage effect is Arcane.
        for leaf in ability.leaves() {
            if let EffectData::Damage { categories, .. } = leaf {
                assert_eq!(
                    categories.to_vec(),
                    [DamageCategory::Arcane],
                    "{}",
                    ability.id
                );
            }
        }
    }
    // Tears: two at a time, three under Seamrend; Score the Air opens them,
    // Seam Collapse, Misplace and Stepthrough use them.
    let tear = file
        .anchors
        .iter()
        .find(|anchor| anchor.id == "tear")
        .unwrap();
    assert_eq!(tear.cap, 2);
    assert!(
        tear.cap_raised_by
            .iter()
            .any(|raise| raise.ability == "seamrend" && raise.add == 1)
    );
    for id in ["seam_collapse", "misplace", "stepthrough"] {
        assert_eq!(
            ability(id).anchor.as_ref().map(|rule| rule.kind.as_str()),
            Some("tear"),
            "{id}"
        );
    }
    assert!(
        ability("score_the_air")
            .effects
            .iter()
            .any(|effect| matches!(effect, EffectData::OpenAnchor { .. }))
    );
    // Seamrend leaves Fold Shut alone; Brimming raises only the two
    // spenders (proposed, to confirm).
    assert!(ability("seamrend").effects.iter().any(|effect| matches!(
        effect,
        EffectData::DamageDone { except_ability: Some(id), .. } if id == "fold_shut"
    )));
    assert!(ability("brimming").effects.iter().any(|effect| matches!(
        effect,
        EffectData::ModifyAbilities { abilities, .. }
            if abilities == &["sundering_lance", "seam_collapse"]
    )));
    // Bent Haven: 3 allies and 3 enemies at a time.
    let haven = ability("bent_haven").area.as_ref().unwrap();
    assert_eq!(haven.max_targets, 3);
    assert!(haven.zone.as_ref().is_some_and(|zone| zone.per_side));
    // Area caps 3.
    for id in ["seam_collapse", "ashfall_breach", "repulse_seam"] {
        assert_eq!(ability(id).area.as_ref().unwrap().max_targets, 3, "{id}");
    }
    // Restless Space: 8 Flux an enemy moved by the three movers, at most
    // 24 a use; Score the Air's Flux as it is cast.
    let gains: Vec<&GainData> = file
        .passives
        .iter()
        .flat_map(|passive| &passive.effects)
        .filter_map(|effect| match effect {
            PassiveEffectData::ResourceGain { resource, gain } if resource == "Flux" => Some(gain),
            _ => None,
        })
        .collect();
    assert!(
        gains
            .iter()
            .any(|gain| gain.trigger == GainTrigger::OnUnitMoved
                && gain.abilities == ["repulse_seam", "seam_collapse", "misplace"]
                && gain.max_per_cast == Some(24))
    );
    assert!(
        file.resources[0]
            .gains
            .iter()
            .any(|gain| gain.trigger == GainTrigger::OnSpellCompleted
                && gain.abilities == ["score_the_air"])
    );
    assert!(file.playable && !file.fixture);
    assert!(data.is_playable(Class::Riftcaller) && data.is_offered(Class::Riftcaller));
    assert!(file.guide.checked, "checked in step f");
}

/// The Bloodbinder's kit file (Phase 3a).
const BLOODBINDER_KIT: &str = include_str!("../../../../docs/classes/bloodbinder.md");

/// The Bloodbinder's data holds every ability and passive of its kit file
/// by name and nothing else (Phase 3 slice 1): an icon and a tooltip each,
/// no weapon blow; Vein Hook is the attack; its heals, wards, bonds and
/// cleanse are Lifeblood, its damage and control Blood, its defensives and
/// mobility schoolless (decision 3, proposed, to confirm); every damage
/// effect of the Blood category; crowd control Magic, bleeds Bleed, the
/// healing cut None, Kinbond Magic (decision 4), Ichor Carapace and
/// Communion None; Exchanged Hearts and Opened Artery on one cooldown
/// (decision 5); Congealing Pool roots each enemy once (decision 6); the
/// Lifeprice rules (1 Blood per 1% paid, 1 per 2% lost to enemies,
/// decision 1). Playable (its bots play the kit, ADR 0126), its guide
/// checked in step f. Names and shapes only, never numbers.
#[test]
fn the_bloodbinder_data_holds_its_kit_file() {
    use crate::dispel::DispelType;
    let data = CombatData::embedded();
    let file = data.class_of(Class::Bloodbinder).unwrap();
    let (abilities, passives) = kit_file_names(BLOODBINDER_KIT);
    assert_eq!(abilities.len(), 24, "{abilities:?}");
    assert!(abilities.contains(&"Break Free (shared)"));
    // Its own abilities, not the hidden one of a passive (Arterial
    // Surge's proc, 2026-12-21).
    let own: Vec<&str> = file
        .abilities
        .iter()
        .filter(|a| !a.passive)
        .map(|a| a.name.as_str())
        .collect();
    let expected: Vec<&str> = abilities
        .iter()
        .copied()
        .filter(|name| *name != "Break Free (shared)")
        .collect();
    assert_eq!(own, expected);
    assert_eq!(passives, ["Lifeprice", "Bled Thin", "Arterial Surge"]);
    let names: Vec<&str> = file.passives.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, passives);
    assert_eq!(file.auto_attack.weapon, Weapon::None);
    assert_eq!(
        file.attack
            .as_ref()
            .and_then(|attack| attack.spell.as_deref()),
        Some("vein_hook")
    );
    assert!(file.emblem.is_some());
    for passive in &file.passives {
        assert!(passive.icon_id.is_some(), "{}", passive.id);
    }
    let ability = |id: &str| {
        file.abilities
            .iter()
            .find(|ability| ability.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    let schoolless = [
        "ichor_carapace",
        "coagulant_skin",
        "threadwalk",
        "quickened_pulse",
    ];
    let rending = [
        "vein_hook",
        "bursting_vessels",
        "curdle",
        "heartseize",
        "bloodless_swoon",
        "vertigo_bloom",
        "leaden_veins",
        "congealing_pool",
        "thinned_blood",
        "arterial_surge",
    ];
    for ability in &file.abilities {
        // A passive's hidden ability shows its passive's icon.
        assert!(
            ability.passive || ability.icon_id.is_some(),
            "{}",
            ability.id
        );
        assert!(ability.tooltip.is_some(), "{}", ability.id);
        assert!(!ability.weapon, "{}", ability.id);
        let school = if schoolless.contains(&ability.id.as_str()) {
            "None"
        } else if rending.contains(&ability.id.as_str()) {
            "Blood"
        } else {
            "Lifeblood"
        };
        assert_eq!(ability.school, school, "{}", ability.id);
        for leaf in ability.leaves() {
            if let EffectData::Damage { categories, .. }
            | EffectData::DamageOverTime { categories, .. } = leaf
            {
                assert_eq!(
                    categories.to_vec(),
                    [DamageCategory::Blood],
                    "{}",
                    ability.id
                );
            }
            if !leaf.lasts() {
                continue;
            }
            let wanted = match leaf {
                EffectData::HealingTaken { .. } => DispelType::Undispellable,
                EffectData::DamageOverTime { .. } => DispelType::Bleed,
                _ if ["ichor_carapace", "communion_of_blood", "arterial_surge"]
                    .contains(&ability.id.as_str()) =>
                {
                    DispelType::Undispellable
                }
                _ => DispelType::Magic,
            };
            assert_eq!(
                leaf.own_dispel().or(ability.dispel),
                Some(wanted),
                "{}",
                ability.id
            );
        }
    }
    // Every crowd control Magic, Kinbond too (a purge ends the bond).
    for id in ["heartseize", "bloodless_swoon", "vertigo_bloom", "kinbond"] {
        assert_eq!(ability(id).dispel, Some(DispelType::Magic), "{id}");
    }
    // The saves share one cooldown.
    let shared = |id: &str| {
        ability(id)
            .shared_cooldown
            .as_ref()
            .map(|shared| shared.abilities.clone())
    };
    assert_eq!(
        shared("opened_artery"),
        Some(vec!["exchanged_hearts".into()])
    );
    assert_eq!(
        shared("exchanged_hearts"),
        Some(vec!["opened_artery".into()])
    );
    // Congealing Pool roots each enemy once a cast, 3 places.
    let pool = ability("congealing_pool").area.as_ref().unwrap();
    assert_eq!(pool.max_targets, 3);
    assert!(pool.zone.as_ref().is_some_and(|zone| {
        zone.rules
            .iter()
            .all(|rule| rule.when == crate::zones::Trigger::FirstEnter)
    }));
    // Area caps 3 (the kit text's "two" fixed).
    for id in ["crimson_font", "communion_of_blood", "vertigo_bloom"] {
        assert_eq!(ability(id).area.as_ref().unwrap().max_targets, 3, "{id}");
    }
    // Bloodless Swoon one target at a time, its own bleeds still break it.
    assert!(ability("bloodless_swoon").one_target);
    assert!(
        ability("bloodless_swoon")
            .effects
            .iter()
            .all(|effect| !matches!(
                effect,
                EffectData::ApplyCC {
                    cure_own_periodic: true,
                    ..
                }
            ))
    );
    // Kinbond: a bond with a leash, 20% before reductions, overheal.
    assert!(ability("kinbond").effects.iter().any(|effect| matches!(
        effect,
        EffectData::Link {
            one_per_caster: true,
            leash: Some(_),
            redirect: Some(_),
            overheal: true,
            ..
        }
    )));
    assert_eq!(ability("threadwalk").target_type, TargetType::BondPartner);
    // Health costs on the cheap spells only; none on the Blood spenders.
    for ability in &file.abilities {
        let pays_health = ability.health_cost > 0;
        let pays_blood = ability.resource != "None";
        assert!(!(pays_health && pays_blood), "{}", ability.id);
    }
    // Lifeprice: 1 Blood per 1% paid for its health-cost spells, 1 per 2%
    // lost to enemies, Exchanged Hearts at most 30.
    let gains: Vec<&GainData> = file
        .passives
        .iter()
        .flat_map(|passive| &passive.effects)
        .filter_map(|effect| match effect {
            PassiveEffectData::ResourceGain { resource, gain } if resource == "Blood" => Some(gain),
            _ => None,
        })
        .collect();
    let paid: Vec<&str> = file
        .abilities
        .iter()
        .filter(|ability| ability.health_cost > 0)
        .map(|ability| ability.id.as_str())
        .collect();
    assert!(
        gains
            .iter()
            .any(|gain| gain.trigger == GainTrigger::OnHealthLost
                && gain.every_percent == Some(1)
                && gain.abilities == paid)
    );
    assert!(
        gains
            .iter()
            .any(|gain| gain.trigger == GainTrigger::OnDamageTaken
                && gain.every_percent == Some(2)
                && gain.abilities.is_empty())
    );
    assert!(
        gains
            .iter()
            .any(|gain| gain.trigger == GainTrigger::OnHealthLost
                && gain.abilities == ["exchanged_hearts"]
                && gain.caps.iter().any(|cap| cap.max == 30))
    );
    assert!(file.resources[0].gains.is_empty());
    assert!(file.playable && !file.fixture);
    assert!(data.is_playable(Class::Bloodbinder) && data.is_offered(Class::Bloodbinder));
    assert!(file.guide.checked, "checked in step f");
}

/// The Tidesinger's kit file (Phase 3a).
const TIDESINGER_KIT: &str = include_str!("../../../../docs/classes/tidesinger.md");

/// The Tidesinger's data holds every ability and passive of its kit file
/// by name and nothing else (Phase 3 slice 1): an icon and a tooltip each,
/// no weapon blow; Saltlash is the attack; Tide and Song schools as the
/// kit file says, every damage effect Water; crowd control, slows and
/// buffs Magic, Sink Beneath None (proposed, to confirm); Breakwater Veil
/// and Drawn Ashore on allies only (decision 3); Rolling Breaker's damage
/// on its cast target only (decision 5); Spindrift Ring pushes 2, the area
/// heals and peels reach 3, Clearing Refrain 2; no cleanse lifts crowd
/// control but roots; Floodtide Canticle a standing channel that cleanses
/// and builds 20 Cadence on completion; Call and Response the passive.
/// Playable (its bots play the kit, ADR 0126), its guide checked in step
/// f. Names and shapes only, never numbers.
#[test]
fn the_tidesinger_data_holds_its_kit_file() {
    use crate::dispel::DispelType;
    let data = CombatData::embedded();
    let file = data.class_of(Class::Tidesinger).unwrap();
    let (abilities, passives) = kit_file_names(TIDESINGER_KIT);
    assert_eq!(abilities.len(), 23, "{abilities:?}");
    assert!(abilities.contains(&"Break Free (shared)"));
    let own: Vec<&str> = file.abilities.iter().map(|a| a.name.as_str()).collect();
    let expected: Vec<&str> = abilities
        .iter()
        .copied()
        .filter(|name| *name != "Break Free (shared)")
        .collect();
    assert_eq!(own, expected);
    assert_eq!(passives, ["Call and Response"]);
    let names: Vec<&str> = file.passives.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, passives);
    assert_eq!(file.auto_attack.weapon, Weapon::None);
    assert_eq!(
        file.attack
            .as_ref()
            .and_then(|attack| attack.spell.as_deref()),
        Some("saltlash")
    );
    assert!(file.emblem.is_some());
    for passive in &file.passives {
        assert!(passive.icon_id.is_some(), "{}", passive.id);
    }
    let ability = |id: &str| {
        file.abilities
            .iter()
            .find(|ability| ability.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    let song = [
        "lilting_rill",
        "floodtide_canticle",
        "drowned_note",
        "sunken_bell",
        "shoalsleep_air",
        "flowing_stride",
        "clearwater_rinse",
        "clearing_refrain",
    ];
    for ability in &file.abilities {
        assert!(ability.icon_id.is_some(), "{}", ability.id);
        assert!(ability.tooltip.is_some(), "{}", ability.id);
        assert!(!ability.weapon, "{}", ability.id);
        let school = if song.contains(&ability.id.as_str()) {
            "Song"
        } else {
            "Tide"
        };
        assert_eq!(ability.school, school, "{}", ability.id);
        for leaf in ability.leaves() {
            if let EffectData::Damage { categories, .. }
            | EffectData::DamageOverTime { categories, .. } = leaf
            {
                assert_eq!(
                    categories.to_vec(),
                    [DamageCategory::Water],
                    "{}",
                    ability.id
                );
            }
            if !leaf.lasts() {
                continue;
            }
            let wanted = if ability.id == "sink_beneath" {
                DispelType::Undispellable
            } else {
                DispelType::Magic
            };
            assert_eq!(
                leaf.own_dispel().or(ability.dispel),
                Some(wanted),
                "{}",
                ability.id
            );
        }
        // No cleanse of hers lifts crowd control but roots.
        let cleanses = ability.effects.iter().chain(
            ability
                .channel
                .iter()
                .flat_map(|channel| channel.on_complete.iter()),
        );
        for effect in cleanses {
            if let EffectData::Cleanse {
                include_control, ..
            } = effect
            {
                assert!(!include_control, "{}", ability.id);
            }
        }
    }
    // Allies only (decision 3; the save's own gate).
    for id in ["breakwater_veil", "drawn_ashore"] {
        assert_eq!(ability(id).target_type, TargetType::FriendlyNotSelf, "{id}");
    }
    // Rolling Breaker: its damage on the cast target alone (decision 5).
    assert!(
        ability("rolling_breaker")
            .effects
            .iter()
            .any(|effect| matches!(
                effect,
                EffectData::Conditional { condition, .. }
                    if matches!(condition, ConditionData::IsCastTarget)
            ))
    );
    // Area caps: the heals and peels 3, Spindrift Ring 2 (the kit's header
    // fixed), Clearing Refrain 2.
    for (id, cap) in [
        ("brimwater", 3),
        ("floodtide_canticle", 3),
        ("dragging_eddy", 3),
        ("rolling_breaker", 3),
        ("spindrift_ring", 2),
        ("clearing_refrain", 2),
    ] {
        assert_eq!(ability(id).area.as_ref().unwrap().max_targets, cap, "{id}");
    }
    // Floodtide Canticle: a standing channel that cleanses one effect each
    // on completion and builds Cadence then.
    let floodtide = ability("floodtide_canticle");
    assert!(!floodtide.cast_while_moving);
    assert!(floodtide.channel.as_ref().is_some_and(|channel| {
        channel
            .on_complete
            .iter()
            .any(|effect| matches!(effect, EffectData::Cleanse { max: Some(1), .. }))
    }));
    assert!(
        file.resources[0]
            .gains
            .iter()
            .any(|gain| gain.trigger == GainTrigger::OnSpellCompleted
                && gain.abilities == ["floodtide_canticle"])
    );
    // Sink Beneath: immune to damage and control, no casting, Cadence held.
    assert!(
        ability("sink_beneath")
            .effects
            .iter()
            .any(|effect| matches!(
                effect,
                EffectData::Immunity {
                    cannot_cast: true,
                    ..
                }
            ))
    );
    assert!(
        ability("sink_beneath")
            .effects
            .iter()
            .any(|effect| matches!(
                effect,
                EffectData::ResourceRates {
                    gain_percent: -100,
                    pause_decay: true,
                    ..
                }
            ))
    );
    // Call and Response: the beat.
    assert!(file.passives[0].effects.iter().any(|effect| matches!(
        effect,
        PassiveEffectData::ResourceGain { resource, gain }
            if resource == "Cadence" && gain.trigger == GainTrigger::OnBeat
    )));
    assert!(file.playable && !file.fixture);
    assert!(data.is_playable(Class::Tidesinger) && data.is_offered(Class::Tidesinger));
    assert!(file.guide.checked, "checked in step f");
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

/// Summons fight at melee reach too (the user's decision 2026-12-14): the
/// embedded units' attacks say `reach_mm = "melee"` and read the rules'.
#[test]
fn summons_swing_at_melee_reach() {
    let data = CombatData::embedded();
    let reach = data.rules().melee_reach_mm;
    for id in ["umbral_shade", "test_hound"] {
        let unit = &data.units()[data.unit_index(id).unwrap()];
        assert_eq!(unit.attack.reach_mm, reach, "{id}");
    }
}

/// The Necromancer's guide (Phase 3 step f, ADR 0124) says what its data
/// does: every Suffering and Soul gain, the decay, the Ghouls Reaper's
/// Crescent and Gravetide raise and what they cost, the cap Gravetide
/// raises, the Ghouls Ossuary Mantle eats and Grave Wardens sends, the
/// stun Clutching Dead lengthens, Stitch the Vessel's Souls and the
/// windows the counterplay names. A retune that leaves one of its typed
/// numbers stale fails here.
#[test]
fn the_necromancer_guide_matches_its_data() {
    let data = CombatData::embedded();
    let class = data.class_of(Class::Necromancer).unwrap();
    let guide = &class.guide;
    assert!(guide.checked);
    let ability = |id: &str| {
        class
            .abilities
            .iter()
            .find(|a| a.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    // An ability's own Suffering (its `GainResource`).
    let gain = |id: &str| {
        ability(id)
            .effects
            .iter()
            .find_map(|e| match e {
                EffectData::GainResource {
                    resource, amount, ..
                } if resource == "Suffering" => Some(*amount),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{id}: Suffering"))
    };
    // The passives' gain rules.
    let rules: Vec<(&str, &GainData)> = class
        .passives
        .iter()
        .flat_map(|p| &p.effects)
        .filter_map(|e| match e {
            PassiveEffectData::ResourceGain { resource, gain } => Some((resource.as_str(), gain)),
            _ => None,
        })
        .collect();
    let rule = |resource: &str, trigger: GainTrigger| {
        rules
            .iter()
            .find(|(r, g)| *r == resource && g.trigger == trigger && g.while_aura.is_none())
            .map(|(_, g)| *g)
            .unwrap_or_else(|| panic!("{resource} {trigger:?}"))
    };
    let claw = rule("Suffering", GainTrigger::OnPetHit).amount;
    let killed = rule("Suffering", GainTrigger::OnPetDeath).amount;
    let pulse = rule("Souls", GainTrigger::OnDotTick);
    assert_eq!(pulse.abilities, ["soulwither"]);
    let rend = rule("Souls", GainTrigger::OnDispel);
    assert_eq!(rend.abilities, ["rend_the_ward"]);
    let resource = |id: &str| class.resources.iter().find(|r| r.id == id).unwrap();
    let (suffering, souls) = (resource("Suffering"), resource("Souls"));
    let decay = suffering.decay.unwrap();
    assert_eq!(decay.every_ms, 1_000, "the guide says a second");
    assert_eq!(decay.when, DecayWhen::OutOfCombat);
    for phrase in [
        format!("Suffering 0–{}", suffering.max),
        format!("Pallid Bolt +{}", gain("pallid_bolt")),
        format!("Soulwither +{}", gain("soulwither")),
        format!("Ghoul claw +{claw}"),
        format!("Ghoul killed +{killed}"),
        format!("Carrion Bloom +{} a hit", gain("carrion_bloom")),
        format!("out of combat −{} a second", decay.amount),
        format!("Souls 0–{}, {} at the start", souls.max, souls.start),
        format!(
            "every {}nd Soulwither pulse +{}",
            pulse.every_pulse.unwrap(),
            pulse.amount
        ),
        format!("Rend the Ward +{}", rend.amount),
    ] {
        assert!(
            guide.resource.contains(&phrase),
            "{phrase:?} in {:?}",
            guide.resource
        );
    }
    assert_eq!(pulse.every_pulse, Some(2), "the guide's \"2nd\"");
    // Reaper's Crescent: at least two Ghouls, at most its area's cap, a
    // Soul each.
    let crescent = ability("reapers_crescent");
    let (least, cost) = crescent
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Summon {
                min_total,
                cost: Some(cost),
                ..
            } => Some((*min_total, cost.clone())),
            _ => None,
        })
        .unwrap();
    assert_eq!(cost.resource, "Souls");
    let most = crescent.area.as_ref().unwrap().max_targets;
    assert!(
        guide.opener.contains(&format!(
            "for {least} or {most} Ghouls ({} Soul each)",
            cost.amount
        )),
        "{:?}",
        guide.opener
    );
    // Gravetide: the Ghouls it raises, the cap it lifts, every 2 minutes;
    // Clutching Dead's stun beside a Ghoul.
    let gravetide = ability("gravetide");
    let raised = gravetide
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Summon { count, .. } => Some(*count),
            _ => None,
        })
        .unwrap();
    let ghoul = class.units.iter().find(|u| u.id == "ghoul").unwrap();
    let lift: u32 = ghoul
        .cap_raised_by
        .iter()
        .filter(|raise| raise.ability == "gravetide")
        .map(|raise| raise.add)
        .sum();
    assert_eq!(gravetide.cooldown_ms, 120_000, "the guide says 2 minutes");
    let held = ability("clutching_dead")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Conditional {
                condition: ConditionData::SummonWithin { .. },
                then,
                ..
            } => then.iter().find_map(|e| match e {
                EffectData::ApplyCC { duration_ms, .. } => Some(*duration_ms),
                _ => None,
            }),
            _ => None,
        })
        .unwrap();
    let seconds = |ms: u32| format!("{}", f64::from(ms) / 1_000.0);
    for phrase in [
        "Every 2 minutes".to_owned(),
        format!("Gravetide (+{raised} Ghouls, up to {})", ghoul.cap + lift),
        format!("Clutching Dead ({} s beside a Ghoul)", seconds(held)),
    ] {
        assert!(
            guide.burst.contains(&phrase),
            "{phrase:?} in {:?}",
            guide.burst
        );
    }
    // The defensive trade: the Ghouls Mantle eats and Wardens sends, and
    // the Choir's cap.
    let eaten = ability("ossuary_mantle").summons.as_ref().unwrap().consume;
    let wardens = ability("grave_wardens")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::CommandSummons { max, .. } => *max,
            _ => None,
        })
        .unwrap();
    assert_eq!(
        ability("choir_of_the_unburied")
            .area
            .as_ref()
            .unwrap()
            .max_targets,
        3,
        "the guide says up to three"
    );
    for phrase in [
        format!("eats up to {eaten} Ghouls"),
        format!("sends {wardens} Ghouls"),
        "fears up to three melee".to_owned(),
    ] {
        assert!(
            guide.defensive.contains(&phrase),
            "{phrase:?} in {:?}",
            guide.defensive
        );
    }
    // The reset: Stitch the Vessel's Souls.
    let stitch = ability("stitch_the_vessel");
    assert_eq!(stitch.resource, "Souls");
    assert!(
        guide.reset.contains(&format!(
            "Stitch the Vessel with {} Souls",
            stitch.resource_cost
        )),
        "{:?}",
        guide.reset
    );
    // The counterplay: Gravetide's crown and the Crescent's cooldown, and
    // Stitch's school.
    let crown = gravetide
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::DamageDone { duration_ms, .. } => Some(*duration_ms),
            _ => None,
        })
        .unwrap();
    assert_eq!(stitch.school, "Necromancy");
    for phrase in [
        format!("break sight for {} s", crown / 1_000),
        format!(
            "in the {} s after Reaper's Crescent",
            crescent.cooldown_ms / 1_000
        ),
        "lock out Necromancy".to_owned(),
    ] {
        assert!(
            guide
                .counterplay
                .iter()
                .any(|point| point.contains(&phrase)),
            "{phrase:?} in {:?}",
            guide.counterplay
        );
    }
}

/// The Riftcaller's guide (Phase 3 step f, ADR 0124) says what its data
/// does: every Flux gain, the drain and the spenders' costs; a Tear's
/// lifetime and cap, and Misplace's reach to one; Seamrend's cooldown,
/// time, cap and cost change; Fold Shut's threshold; the defensive trade's
/// area, distances and Interstice's time; Ashfall Breach's cooldown; and
/// the windows the counterplay names. A retune that leaves one of its
/// typed numbers stale fails here.
#[test]
fn the_riftcaller_guide_matches_its_data() {
    let data = CombatData::embedded();
    let class = data.class_of(Class::Riftcaller).unwrap();
    let guide = &class.guide;
    assert!(guide.checked);
    let ability = |id: &str| {
        class
            .abilities
            .iter()
            .find(|a| a.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    let seconds = |ms: u32| format!("{}", f64::from(ms) / 1_000.0);
    let metres = |mm: u32| format!("{}", f64::from(mm) / 1_000.0);
    let contains = |text: &str, phrase: &str| {
        assert!(text.contains(phrase), "{phrase:?} in {text:?}");
    };
    // Resource: Rift Bolt's own gain, Score the Air's as it is cast,
    // Restless Space's per enemy moved by its three movers, the drain, and
    // what each spender costs.
    let flux = &class.resources[0];
    assert_eq!(flux.id, "Flux");
    let bolt = ability("riftcaller_rift_bolt")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::GainResource { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap();
    let cast = flux
        .gains
        .iter()
        .find(|g| g.trigger == GainTrigger::OnSpellCompleted && g.abilities == ["score_the_air"])
        .unwrap()
        .amount;
    let moved = class
        .passives
        .iter()
        .flat_map(|p| &p.effects)
        .find_map(|e| match e {
            PassiveEffectData::ResourceGain { gain, .. }
                if gain.trigger == GainTrigger::OnUnitMoved =>
            {
                Some(gain)
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(
        moved.abilities,
        ["repulse_seam", "seam_collapse", "misplace"],
        "the guide names the three movers"
    );
    let decay = flux.decay.unwrap();
    assert_eq!(decay.every_ms, 1_000, "the guide says a second");
    assert_eq!(decay.when, DecayWhen::NoGain);
    let cost = |id: &str| {
        let a = ability(id);
        assert_eq!(a.resource, "Flux", "{id}");
        a.resource_cost
    };
    assert_eq!(cost("sundering_lance"), cost("reknit"));
    assert_eq!(cost("seam_collapse"), cost("fold_shut"));
    for phrase in [
        format!("Flux 0–{}", flux.max),
        format!("Rift Bolt +{bolt}"),
        format!("Score the Air +{cast}"),
        format!(
            "+{} an enemy Repulse Seam, Seam Collapse or Misplace moves",
            moved.amount
        ),
        format!(
            "−{} a second after {} s without gain",
            decay.amount,
            seconds(decay.after_ms.unwrap())
        ),
        format!(
            "Sundering Lance and Reknit cost {}",
            cost("sundering_lance")
        ),
        format!("Seam Collapse and Fold Shut {}", cost("fold_shut")),
        format!("Pare Away {}", cost("pare_away")),
    ] {
        contains(&guide.resource, &phrase);
    }
    // The opener: a Tear's life and cap, Rift Bolt's reach.
    let tear = class.anchors.iter().find(|a| a.id == "tear").unwrap();
    contains(
        &guide.opener,
        &format!(
            "a Tear hangs {} s, {} at a time",
            seconds(tear.lifetime_ms),
            tear.cap
        ),
    );
    contains(
        &guide.opener,
        &format!(
            "Rift Bolt from {} m",
            metres(ability("riftcaller_rift_bolt").range_mm)
        ),
    );
    // The burst: Seamrend's cooldown, time, raised cap and halved costs;
    // Misplace's reach to a Tear; Fold Shut's threshold.
    let seamrend = ability("seamrend");
    assert_eq!(seamrend.cooldown_ms, 120_000, "the guide says 2 minutes");
    let window = seamrend
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::DamageDone { duration_ms, .. } => Some(*duration_ms),
            _ => None,
        })
        .unwrap();
    let raised: u32 = tear
        .cap_raised_by
        .iter()
        .filter(|r| r.ability == "seamrend")
        .map(|r| r.add)
        .sum();
    assert!(
        seamrend.effects.iter().any(|e| matches!(
            e,
            EffectData::ModifyAbilities { cost_percent: -50, resource: Some(r), .. } if r == "Flux"
        )),
        "the guide says half-cost Flux"
    );
    let below = ability("fold_shut")
        .conditions
        .iter()
        .find_map(|c| match c {
            ConditionData::TargetHealthBelow { percent } => Some(*percent),
            _ => None,
        })
        .unwrap();
    for phrase in [
        "Every 2 minutes".to_owned(),
        format!(
            "Misplace the healer onto a Tear within {} m",
            metres(ability("misplace").anchor.as_ref().unwrap().within_mm)
        ),
        format!(
            "Seamrend ({} s, {} Tears, half-cost Flux)",
            seconds(window),
            tear.cap + raised
        ),
        format!("Fold Shut below {below}%"),
    ] {
        contains(&guide.burst, &phrase);
    }
    // The defensive trade: Repulse Seam's cap, radius and throw;
    // Stepthrough's reach and fallback; Interstice's time.
    let repulse = ability("repulse_seam");
    let area = repulse.area.as_ref().unwrap();
    let radius = crate::tooltip::radius_mm(&area.shape).unwrap();
    let thrown = repulse
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Knockback { distance_mm, .. } => Some(*distance_mm),
            _ => None,
        })
        .unwrap();
    let step = ability("stepthrough");
    let forward = step
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Teleport { distance_mm, .. } => Some(*distance_mm),
            _ => None,
        })
        .unwrap();
    let immune = ability("interstice")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Immunity { duration_ms, .. } => Some(*duration_ms),
            _ => None,
        })
        .unwrap();
    for phrase in [
        format!(
            "Repulse Seam when melee commit ({} within {} m, thrown {} m)",
            area.max_targets,
            metres(radius),
            metres(thrown)
        ),
        format!(
            "Stepthrough to the escape Tear (within {} m, else {} m on)",
            metres(step.anchor.as_ref().unwrap().within_mm),
            metres(forward)
        ),
        format!("Interstice ({} s)", seconds(immune)),
    ] {
        contains(&guide.defensive, &phrase);
    }
    // The reset: Ashfall Breach's cooldown.
    contains(
        &guide.reset,
        &format!(
            "Ashfall Breach (every {} s)",
            seconds(ability("ashfall_breach").cooldown_ms)
        ),
    );
    // The counterplay: Seam Collapse's flare and radius, Brimming's
    // threshold, Fold Shut's and Seam Collapse's schools, and the
    // Displacement diminishing returns.
    let collapse = ability("seam_collapse").area.as_ref().unwrap();
    let brimming = class
        .passives
        .iter()
        .flat_map(|p| &p.effects)
        .find_map(|e| match e {
            PassiveEffectData::Threshold {
                resource, at_least, ..
            } if resource == "Flux" => Some(*at_least),
            _ => None,
        })
        .unwrap();
    let dr = &data.rules().diminishing_returns;
    assert_eq!(dr.steps_percent.get(1), Some(&50), "the guide says half");
    for phrase in [
        format!(
            "Seam Collapse flares for {} s: step out of {} m",
            seconds(collapse.delay_ms),
            metres(crate::tooltip::radius_mm(&collapse.shape).unwrap())
        ),
        format!("Brimming crackles at {brimming}+ Flux"),
        format!(
            "the next within {} s is half as far",
            seconds(dr.reset_window_ms)
        ),
    ] {
        assert!(
            guide
                .counterplay
                .iter()
                .any(|point| point.contains(&phrase)),
            "{phrase:?} in {:?}",
            guide.counterplay
        );
    }
}

/// The PlagueDoctor's guide (Phase 3 step f, ADR 0124) says what its data
/// does: both resources' bounds, Mana's regeneration, the free basic
/// spell, every Toxicity gain and its drain, the strains' spreading, the
/// burst's stun, bell, half-cost Rupture and execute, the defensives'
/// numbers, the reset's slow and heal, and the windows the counterplay
/// names. A retune that leaves one of its typed numbers stale fails here.
#[test]
fn the_plaguedoctor_guide_matches_its_data() {
    let data = CombatData::embedded();
    let class = data.class_of(Class::PlagueDoctor).unwrap();
    let guide = &class.guide;
    assert!(guide.checked);
    let ability = |id: &str| {
        class
            .abilities
            .iter()
            .find(|a| a.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    let has = |text: &str, phrase: &str| {
        assert!(text.contains(phrase), "{phrase:?} in {text:?}");
    };
    let seconds = |ms: u32| {
        assert_eq!(ms % 1_000, 0, "{ms} ms is whole seconds in the guide");
        ms / 1_000
    };
    let resource = |id: &str| class.resources.iter().find(|r| r.id == id).unwrap();
    let (mana, toxicity) = (resource("Mana"), resource("Toxicity"));
    // Mana: bounds, a full start, its regeneration a second; Bile Needle
    // free.
    assert_eq!(mana.start, mana.max, "the guide says full at the start");
    let per_second =
        |rate: Option<Rate>| rate.map(|r| f64::from(r.amount) * 1_000.0 / f64::from(r.every_ms));
    let fighting = per_second(mana.regen).unwrap();
    let rested = per_second(mana.regen_out_of_combat).unwrap();
    has(
        &guide.resource,
        &format!(
            "Mana 0–{}, starts full, +{fighting} a second in combat, +{rested} out of it",
            mana.max
        ),
    );
    assert_eq!(ability("bile_needle").resource_cost, 0);
    has(&guide.resource, "Bile Needle is free");
    // Toxicity: the builders' own gains, the strain tick and jump rules,
    // the drain.
    let gain = |id: &str| {
        ability(id)
            .effects
            .iter()
            .find_map(|e| match e {
                EffectData::GainResource {
                    resource, amount, ..
                } if resource == "Toxicity" => Some(*amount),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{id}: Toxicity"))
    };
    let tick = toxicity
        .gains
        .iter()
        .find(|g| g.trigger == GainTrigger::OnDotTick)
        .unwrap();
    assert_eq!(tick.abilities, ["toxic_dart", "wasting_ague"]);
    let jump = class
        .passives
        .iter()
        .flat_map(|p| &p.effects)
        .find_map(|e| match e {
            PassiveEffectData::ResourceGain { resource, gain }
                if resource == "Toxicity" && gain.trigger == GainTrigger::OnStrainJump =>
            {
                Some(gain)
            }
            _ => None,
        })
        .unwrap();
    let decay = toxicity.decay.unwrap();
    assert_eq!(decay.when, DecayWhen::NoDamageDealt);
    assert_eq!(decay.every_ms, 1_000, "the guide says a second");
    for phrase in [
        format!("Toxicity 0–{}", toxicity.max),
        format!("Bile Needle +{}", gain("bile_needle")),
        format!("Toxic Dart +{}", gain("toxic_dart")),
        format!("strain tick +{}", tick.amount),
        format!("jump +{}", jump.amount),
        format!(
            "{} s without your damage −{} a second",
            seconds(decay.after_ms.unwrap()),
            decay.amount
        ),
    ] {
        has(&guide.resource, &phrase);
    }
    // The opener: both strains spread alike, as the guide says.
    let spread = ability("toxic_dart").spread.unwrap();
    let ague = ability("wasting_ague").spread.unwrap();
    assert_eq!(
        (spread.every_ms, spread.radius_mm, spread.max_hosts),
        (ague.every_ms, ague.radius_mm, ague.max_hosts)
    );
    has(
        &guide.opener,
        &format!(
            "within {} m of a carrier catch the strains every {} s, each on at most {} enemies at once",
            spread.radius_mm / 1_000,
            seconds(spread.every_ms),
            spread.max_hosts
        ),
    );
    // The burst: the bell's cooldown, time, damage and faster spreading,
    // the stun, Caustic Rupture's cost under the bell, the execute.
    let bell = ability("plague_bell");
    assert_eq!(bell.cooldown_ms, 120_000, "the guide says 2 minutes");
    let mut boost = None;
    let mut faster = None;
    let mut cut = None;
    for effect in &bell.effects {
        match effect {
            EffectData::DamageDone {
                percent,
                duration_ms,
                ..
            } => boost = Some((*percent, *duration_ms)),
            EffectData::ModifyAbilities {
                spread: Some(spread),
                ..
            } => faster = Some(*spread),
            EffectData::ModifyAbilities {
                resource: Some(resource),
                cost_percent,
                ..
            } if resource == "Toxicity" => cut = Some(*cost_percent),
            _ => {}
        }
    }
    let (percent, lasts) = boost.unwrap();
    let faster = faster.unwrap();
    assert_eq!(faster.every_ms, Some(1_000), "the guide says every second");
    let rupture = ability("caustic_rupture");
    assert_eq!(rupture.resource, "Toxicity");
    // Halved costs round down (the kit's proposed default).
    let under_bell = rupture.resource_cost * (100 - cut.unwrap().unsigned_abs()) / 100;
    let stun = ability("rigor_dart")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::ApplyCC { duration_ms, .. } => Some(*duration_ms),
            _ => None,
        })
        .unwrap();
    let below = ability("mercy_dose")
        .conditions
        .iter()
        .find_map(|c| match c {
            ConditionData::TargetHealthBelow { percent } => Some(*percent),
            _ => None,
        })
        .unwrap();
    for phrase in [
        "Every 2 minutes".to_owned(),
        format!("Rigor Dart the kill target ({} s stun)", seconds(stun)),
        format!(
            "Plague Bell ({} s, +{percent}% damage, jumps every second within {} m)",
            seconds(lasts),
            faster.radius_mm.unwrap() / 1_000
        ),
        format!("Caustic Rupture at {under_bell} Toxicity"),
        format!("Mercy Dose under {below}%"),
    ] {
        has(&guide.burst, &phrase);
    }
    // The defensive trade: Mithridate's reduction and time, the Shroud's
    // Contamination.
    let mithridate = ability("mithridate")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::DamageTaken {
                percent,
                duration_ms,
                ..
            } => Some((*percent, *duration_ms)),
            _ => None,
        })
        .unwrap();
    let contaminated = ability("quarantine_shroud")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Proc { effects, .. } => effects.iter().find_map(|e| match e {
                EffectData::DamageDone { percent, .. } => Some(*percent),
                _ => None,
            }),
            _ => None,
        })
        .unwrap();
    for phrase in [
        format!(
            "{}% less damage for {} s",
            mithridate.0.unsigned_abs(),
            seconds(mithridate.1)
        ),
        format!("its strikers deal {}% less", contaminated.unsigned_abs()),
    ] {
        has(&guide.defensive, &phrase);
    }
    // The reset: Numbroot Dart's slow, Theriac's share of the pool.
    let slow = ability("numbroot_dart")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::MovementSpeed { percent, .. } => Some(*percent),
            _ => None,
        })
        .unwrap();
    let heal = ability("theriac")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Heal { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap();
    assert_eq!(heal * 100 % class.health_pool, 0);
    for phrase in [
        format!("Numbroot Dart ({}% slow)", slow.unsigned_abs()),
        format!(
            "Theriac ({}% of your health)",
            heal * 100 / class.health_pool
        ),
    ] {
        has(&guide.reset, &phrase);
    }
    // The counterplay: the spreading reach, the bell's window, the
    // school that holds the damage and the self-heal.
    assert_eq!(rupture.school, "Alchemy");
    assert_eq!(ability("theriac").school, "Alchemy");
    for phrase in [
        format!("more than {} m apart", spread.radius_mm / 1_000),
        format!("break sight for {} s", seconds(lasts)),
        "an Alchemy lockout stops its damage and self-heal".to_owned(),
    ] {
        assert!(
            guide
                .counterplay
                .iter()
                .any(|point| point.contains(&phrase)),
            "{phrase:?} in {:?}",
            guide.counterplay
        );
    }
}

/// The placeholders the PlagueDoctor's step f added (ADR 0121, amended): a
/// strain's spreading and its copies' time, a zone's damage, a damage's
/// per-aura growth, an ability change's spreading and cost cut, and a
/// proc's percent. Read from the shipped PlagueDoctor's abilities, refused
/// on an ability without them; the page's filler has the same tests on
/// synthetic spells.
#[test]
fn tooltip_templates_read_spreading_zone_damage_and_procs() {
    let data = CombatData::embedded();
    let class = data.class_of(Class::PlagueDoctor).unwrap();
    let ability = |id: &str| class.abilities.iter().find(|a| a.id == id).unwrap();
    for (id, template) in [
        ("toxic_dart", "{spread}"),
        ("wasting_ague", "{spread} {copy}"),
        ("fume_flask", "{zone_damage}"),
        ("mercy_dose", "{per_aura} {per_aura.1}"),
        ("plague_bell", "{jump} {jump.3} {cost_cut} {cost_cut.4}"),
        ("quarantine_shroud", "{proc_percent} {proc_percent.1}"),
    ] {
        let errors = crate::tooltip::check(template, ability(id), Some(class));
        assert!(errors.is_empty(), "{id}: {template}: {errors:?}");
    }
    let probe = ability("bile_needle");
    for (template, expected) in [
        ("{spread}", "the ability has no spread"),
        ("{copy}", "the ability has no copy"),
        ("{zone_damage}", "the ability has no zone_damage"),
        ("{per_aura}", "no effect of the ability has a"),
        ("{jump}", "no effect of the ability has a"),
        ("{cost_cut}", "no effect of the ability has a"),
        ("{proc_percent}", "no effect of the ability has a"),
    ] {
        let errors = crate::tooltip::check(template, probe, Some(class));
        assert!(
            errors.iter().any(|e| e.contains(expected)),
            "{template}: {errors:?}"
        );
    }
    // Toxic Dart's copies keep the carrier's time; the bell's damage
    // effect changes no spreading; the censer's zone deals no damage.
    for (id, template) in [
        ("toxic_dart", "{copy}"),
        ("plague_bell", "{jump.1}"),
        ("plague_bell", "{cost_cut.3}"),
        ("censer_vault", "{zone_damage}"),
    ] {
        assert!(
            !crate::tooltip::check(template, ability(id), Some(class)).is_empty(),
            "{id}: {template}"
        );
    }
    // A zero reads as no change, as on the page (`tooltip-template.ts`):
    // a spread of 0 ms and 0 m and a cost change of 0% fill nothing.
    let mut bell = ability("plague_bell").clone();
    for effect in &mut bell.effects {
        if let EffectData::ModifyAbilities {
            spread,
            cost_percent,
            ..
        } = effect
        {
            if let Some(spread) = spread {
                *spread = SpreadModifyData {
                    every_ms: Some(0),
                    radius_mm: Some(0),
                };
            }
            *cost_percent = 0;
        }
    }
    for template in ["{jump}", "{cost_cut}"] {
        assert!(
            !crate::tooltip::check(template, &bell, Some(class)).is_empty(),
            "{template} on zeros"
        );
    }
}

/// The Bloodbinder's guide (Phase 3 step f, ADR 0124) says what its data
/// does: Blood's bounds, start, every gain (Lifeprice's two rates, Vein
/// Hook, a used-up Clotting Ward), its decay and the spenders' costs;
/// Kinbond's share and leash, Vein Hook's reach; Communion of Blood's time
/// and Opened Artery's threshold; Coagulant Skin's and Ichor Carapace's
/// reductions and times; Bled Thin's cap; and the Blood the counterplay
/// names. A retune that leaves one of its typed numbers stale fails here.
#[test]
fn the_bloodbinder_guide_matches_its_data() {
    let data = CombatData::embedded();
    let class = data.class_of(Class::Bloodbinder).unwrap();
    let guide = &class.guide;
    assert!(guide.checked);
    let ability = |id: &str| {
        class
            .abilities
            .iter()
            .find(|a| a.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    let seconds = |ms: u32| format!("{}", f64::from(ms) / 1_000.0);
    let metres = |mm: u32| format!("{}", f64::from(mm) / 1_000.0);
    let contains = |text: &str, phrase: &str| {
        assert!(text.contains(phrase), "{phrase:?} in {text:?}");
    };
    let cost = |id: &str| {
        let a = ability(id);
        assert_eq!(a.resource, "Blood", "{id}");
        a.resource_cost
    };
    // Resource: Blood's bounds and start, Lifeprice's rates, Vein Hook's
    // and Clotting Ward's gains, the decay, and the spenders' costs.
    let blood = &class.resources[0];
    assert_eq!(blood.id, "Blood");
    let rates: Vec<u32> = class
        .passives
        .iter()
        .flat_map(|p| &p.effects)
        .filter_map(|e| match e {
            PassiveEffectData::ResourceGain { gain, .. }
                if gain.trigger == GainTrigger::OnHealthLost
                    && gain.abilities.contains(&"vital_offering".to_owned())
                    || gain.trigger == GainTrigger::OnDamageTaken =>
            {
                assert_eq!(gain.amount, 1, "the guide says +1");
                gain.every_percent
            }
            _ => None,
        })
        .collect();
    let [paid, lost] = rates[..] else {
        panic!("{rates:?}")
    };
    let hook = ability("vein_hook")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::GainResource { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap();
    let refund = ability("clotting_ward")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Shield {
                on_depleted: Some(trigger),
                ..
            } => trigger.effects.iter().find_map(|e| match e {
                EffectData::GainResource { amount, .. } => Some(*amount),
                _ => None,
            }),
            _ => None,
        })
        .unwrap();
    let decay = blood.decay.unwrap();
    assert_eq!(decay.every_ms, 1_000, "the guide says a second");
    assert_eq!(decay.when, DecayWhen::NoGain);
    let after = seconds(decay.after_ms.unwrap());
    for phrase in [
        format!("Blood 0–{}, {} at the start", blood.max, blood.start),
        format!("+1 per {paid}% health paid, +1 per {lost}% lost to enemies"),
        format!("Vein Hook +{hook}, a used-up Clotting Ward +{refund}"),
        format!("−{} a second after {after} s without gain", decay.amount),
        format!(
            "Red Wellspring costs {}, Reclaim {}, Heartseize {}, Vessels {}",
            cost("red_wellspring"),
            cost("reclaim_the_spilled"),
            cost("heartseize"),
            cost("bursting_vessels")
        ),
    ] {
        contains(&guide.resource, &phrase);
    }
    // The opener: Kinbond's share, Vein Hook's and Thinned Blood's reach.
    let kinbond = ability("kinbond")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Link {
                redirect: Some(redirect),
                leash: Some(leash),
                ..
            } => Some((redirect.percent, *leash)),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        ability("vein_hook").range_mm,
        ability("thinned_blood").range_mm
    );
    for phrase in [
        format!("({}% of each blow moves to you)", kinbond.0),
        format!(
            "Vein Hook and Thinned Blood the kill target from {} m",
            metres(ability("vein_hook").range_mm)
        ),
    ] {
        contains(&guide.opener, &phrase);
    }
    // The burst: Red Wellspring's cost, Communion's time, Opened Artery's
    // threshold and the shared cooldown.
    let communion = ability("communion_of_blood")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Link {
                duration_ms: Some(ms),
                ..
            } => Some(*ms),
            _ => None,
        })
        .unwrap();
    let below = ability("opened_artery")
        .conditions
        .iter()
        .find_map(|c| match c {
            ConditionData::TargetHealthBelow { percent } => Some(*percent),
            _ => None,
        })
        .unwrap();
    assert!(ability("opened_artery").shared_cooldown.is_some());
    for phrase in [
        format!("Red Wellspring at {} Blood", cost("red_wellspring")),
        format!("Communion of Blood ({} s)", seconds(communion)),
        format!("Opened Artery below {below}% or Exchanged Hearts (one cooldown)"),
    ] {
        contains(&guide.burst, &phrase);
    }
    // The defensive trade: the two reductions and their times; Ichor
    // Carapace pays costs in Blood.
    let reduction = |id: &str| {
        ability(id)
            .effects
            .iter()
            .find_map(|e| match e {
                EffectData::DamageTaken {
                    percent,
                    duration_ms,
                    ..
                } => Some((percent.unsigned_abs(), *duration_ms)),
                _ => None,
            })
            .unwrap()
    };
    let (skin, skin_ms) = reduction("coagulant_skin");
    // Blood Tithe (was Ichor Carapace) cuts no damage since 2026-12-21:
    // it pays costs in Blood.
    assert_eq!(ability("ichor_carapace").name, "Blood Tithe");
    let tithe_ms = ability("ichor_carapace")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::ModifyAbilities {
                pay_health_in: Some(pay),
                duration_ms,
                ..
            } if pay.resource == "Blood" => Some(*duration_ms),
            _ => None,
        })
        .unwrap();
    assert!(
        !ability("ichor_carapace")
            .effects
            .iter()
            .any(|e| matches!(e, EffectData::DamageTaken { .. }))
    );
    for phrase in [
        format!(
            "Coagulant Skin ({skin}%, {} s, {} charges)",
            seconds(skin_ms),
            ability("coagulant_skin").charges.unwrap()
        ),
        format!("Blood Tithe ({} s, costs in Blood)", seconds(tithe_ms)),
    ] {
        contains(&guide.defensive, &phrase);
    }
    // The reset: the decay's pause.
    contains(&guide.reset, &format!("Blood decays after {after} s"));
    // Bled Thin's cap.
    let bled = class
        .passives
        .iter()
        .flat_map(|p| &p.effects)
        .find_map(|e| match e {
            PassiveEffectData::HealingDone {
                missing_health: Some(missing),
                ..
            } => Some(missing.max_percent),
            _ => None,
        })
        .unwrap();
    assert!(
        guide
            .strengths
            .iter()
            .any(|point| point.contains(&format!("(Bled Thin, up to +{bled}% healing)"))),
        "{:?}",
        guide.strengths
    );
    // The counterplay: Kinbond's leash, Heartseize's and Reclaim's costs.
    for phrase in [
        format!(
            "over {} m apart for {} s",
            metres(kinbond.1.range_mm),
            seconds(kinbond.1.break_ms)
        ),
        format!(
            "Under {} Blood it has no stun, under {} no instant self-heal",
            cost("heartseize"),
            cost("reclaim_the_spilled")
        ),
    ] {
        assert!(
            guide
                .counterplay
                .iter()
                .any(|point| point.contains(&phrase)),
            "{phrase:?} in {:?}",
            guide.counterplay
        );
    }
}

/// The Tidesinger's guide (Phase 3 step f, ADR 0124) says what its data
/// does: Cadence's bounds and start, Lilting Rill's gain, the beat's window
/// and gain (Call and Response), the decay's pause and rate; Mounting
/// Swell's cost and Floodtide Canticle's channel; Nacre Mantle's reduction
/// and time, Sink Beneath's time, Clearwater Rinse's cooldown and count.
/// A retune that leaves one of its typed numbers stale fails here.
#[test]
fn the_tidesinger_guide_matches_its_data() {
    let data = CombatData::embedded();
    let class = data.class_of(Class::Tidesinger).unwrap();
    let guide = &class.guide;
    assert!(guide.checked);
    let ability = |id: &str| {
        class
            .abilities
            .iter()
            .find(|a| a.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    let seconds = |ms: u32| format!("{}", f64::from(ms) / 1_000.0);
    let contains = |text: &str, phrase: &str| {
        assert!(text.contains(phrase), "{phrase:?} in {text:?}");
    };
    // Resource: Cadence's bounds and start, Lilting Rill's gain, the beat,
    // the decay.
    let cadence = &class.resources[0];
    assert_eq!(cadence.id, "Cadence");
    let rill = ability("lilting_rill")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::GainResource { amount, .. } => Some(*amount),
            _ => None,
        })
        .unwrap();
    let (beat, window) = class
        .passives
        .iter()
        .flat_map(|p| &p.effects)
        .find_map(|e| match e {
            PassiveEffectData::ResourceGain { gain, .. } if gain.trigger == GainTrigger::OnBeat => {
                Some((gain.amount, gain.window_ms.unwrap()))
            }
            _ => None,
        })
        .unwrap();
    let decay = cadence.decay.unwrap();
    assert_eq!(decay.every_ms, 1_000, "the guide says a second");
    assert_eq!(decay.when, DecayWhen::NoSpellCompleted);
    let after = seconds(decay.after_ms.unwrap());
    for phrase in [
        format!("Cadence 0–{}, {} at the start", cadence.max, cadence.start),
        format!("(Lilting Rill +{rill})"),
        format!(
            "a spell within {} s of one of the other school is on the beat, +{beat}",
            seconds(window)
        ),
        format!(
            "After {after} s with no spell completed it drops {} a second",
            decay.amount
        ),
    ] {
        contains(&guide.resource, &phrase);
    }
    // The burst: Mounting Swell's cost, Floodtide Canticle's channel.
    let swell = ability("mounting_swell");
    assert_eq!(swell.resource, "Cadence");
    let floodtide = ability("floodtide_canticle");
    assert!(floodtide.channel.is_some());
    let channel = seconds(floodtide.cast_time_ms);
    for phrase in [
        format!("Mounting Swell ({} Cadence)", swell.resource_cost),
        format!("Floodtide Canticle ({channel} s)"),
    ] {
        contains(&guide.burst, &phrase);
    }
    // The defensive trade: Nacre Mantle's reduction and time, Sink
    // Beneath's immunity, Clearwater Rinse's cooldown.
    let (nacre, nacre_ms) = ability("nacre_mantle")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::DamageTaken {
                percent,
                duration_ms,
                ..
            } => Some((percent.unsigned_abs(), *duration_ms)),
            _ => None,
        })
        .unwrap();
    let sink = ability("sink_beneath")
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Immunity { duration_ms, .. } => Some(*duration_ms),
            _ => None,
        })
        .unwrap();
    let rinse = ability("clearwater_rinse");
    let rinse_max = rinse
        .effects
        .iter()
        .find_map(|e| match e {
            EffectData::Cleanse { max: Some(max), .. } => Some(*max),
            _ => None,
        })
        .unwrap();
    let every = seconds(rinse.cooldown_ms);
    for phrase in [
        format!("Nacre Mantle ({nacre}%, {} s)", seconds(nacre_ms)),
        format!("Sink Beneath (immune, {} s)", seconds(sink)),
        format!("Clearwater Rinse every {every} s"),
    ] {
        contains(&guide.defensive, &phrase);
    }
    // Strengths: the Rinse's count and cooldown; weaknesses: the channel.
    assert!(
        guide
            .strengths
            .iter()
            .any(|point| point.contains(&format!("up to {rinse_max} effects every {every} s"))),
        "{:?}",
        guide.strengths
    );
    assert!(
        guide
            .weaknesses
            .iter()
            .any(|point| point.contains(&format!("a {channel} s channel"))),
        "{:?}",
        guide.weaknesses
    );
}

/// The Wildkeeper's kit file (Phase 3a).
const WILDKEEPER_KIT: &str = include_str!("../../../../docs/classes/wildkeeper.md");

/// The Wildkeeper's data holds every ability and passive of its kit file
/// by name and nothing else: Nature or Beast (the hound commands), an icon
/// and a tooltip each, no weapon blow; Briarcut is the attack; the hound is
/// a companion raised by The Rootbound Hound with Harry's bite its passive
/// ability; Through the Hound holds no modifier (its rule is the relays on
/// the four single-target heals); the hound commands are usable while
/// silenced; the hound's effects, Sink to the Roots and Stand Over are
/// undispellable and every other lasting Nature effect is Magic (decided
/// 2026-12-14, proposed). Playable (its bots play the kit, ADR 0126), its
/// guide checked in step f. Names and shapes only, never numbers.
#[test]
fn the_wildkeeper_data_holds_its_kit_file() {
    use crate::dispel::DispelType;
    let data = CombatData::embedded();
    let file = data.class_of(Class::Wildkeeper).unwrap();
    let (abilities, passives) = kit_file_names(WILDKEEPER_KIT);
    assert_eq!(abilities.len(), 22, "{abilities:?}");
    let own: Vec<&str> = file
        .abilities
        .iter()
        .filter(|a| !a.passive)
        .map(|a| a.name.as_str())
        .collect();
    let expected: Vec<&str> = abilities
        .iter()
        .copied()
        .filter(|name| *name != "Break Free (shared)")
        .collect();
    assert_eq!(own, expected);
    assert_eq!(passives, ["The Rootbound Hound", "Through the Hound"]);
    let names: Vec<&str> = file.passives.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, passives);
    let hidden: Vec<&str> = file
        .abilities
        .iter()
        .filter(|a| a.passive)
        .map(|a| a.name.as_str())
        .collect();
    assert_eq!(hidden, ["Harry"], "Harry's slowing bite");
    assert!(
        file.passives[1].kit_rule && file.passives[1].effects.is_empty(),
        "Through the Hound"
    );
    assert_eq!(file.auto_attack.weapon, Weapon::None);
    assert_eq!(
        file.attack
            .as_ref()
            .and_then(|attack| attack.spell.as_deref()),
        Some("briarcut")
    );
    assert_eq!(file.units.len(), 1);
    assert!(file.units[0].companion.is_some() && file.units[0].guard.is_some());
    assert!(file.emblem.is_some());
    for passive in &file.passives {
        assert!(passive.icon_id.is_some(), "{}", passive.id);
    }
    let undispellable = [
        "stand_over",
        "bowl_over",
        "bristling_howl",
        "send_the_hound",
        "sink_to_the_roots",
        "harry_bite",
    ];
    let commands = [
        "sharp_bark",
        "bowl_over",
        "bristling_howl",
        "send_the_hound",
        "gnaw_away",
    ];
    for ability in &file.abilities {
        assert_eq!(
            ability.icon_id.is_some(),
            !ability.passive,
            "{}",
            ability.id
        );
        assert!(ability.tooltip.is_some(), "{}", ability.id);
        assert!(!ability.weapon, "{}", ability.id);
        let command = commands.contains(&ability.id.as_str());
        let school = if command || ability.id == "harry_bite" {
            "Beast"
        } else {
            "Nature"
        };
        assert_eq!(ability.school, school, "{}", ability.id);
        if command {
            assert!(
                ability
                    .usable_while
                    .iter()
                    .any(|c| format!("{c:?}") == "Silence"),
                "{}",
                ability.id
            );
        }
        if ability.leaves().iter().any(|leaf| leaf.lasts()) {
            let wanted = if undispellable.contains(&ability.id.as_str()) {
                DispelType::Undispellable
            } else {
                DispelType::Magic
            };
            assert_eq!(ability.dispel, Some(wanted), "{}", ability.id);
        }
    }
    assert!(file.playable && !file.fixture);
    assert!(data.is_playable(Class::Wildkeeper) && data.is_offered(Class::Wildkeeper));
    assert!(file.guide.checked, "checked in step f");
}

/// The shipped rules with the Wildkeeper's file alone, with one edit.
fn wildkeeper_with(from: &str, to: &str) -> Result<CombatData, Vec<String>> {
    let path = "assets/data/classes/wildkeeper.toml";
    let edited = edit(
        include_str!("../../../../assets/data/classes/wildkeeper.toml"),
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
    CombatData::from_sources(COMBAT, &classes)
}

/// A zone rule `on_anchor` (Pack Oath's hound) is only for an `Inside`
/// rule that does not linger, on a zone centred on a unit: an
/// `AroundSummon` shape, or `AroundCaster` with a relay. Such a rule is no
/// team zone (the kit keeps Sheltering Canopy as its one).
#[test]
fn on_anchor_rules_are_checked() {
    assert!(wildkeeper_with("id = \"pack_oath\"", "id = \"pack_oath\"").is_ok());
    let errors = wildkeeper_with(
        "relay = { unit = \"rootbound_hound\", mode = \"Fallback\" }\neffects = []\n\n[abilities.area]\nshape = { type = \"AroundCaster\", radius_mm = 8_000 }\naffects = \"Allies\"",
        "effects = []\n\n[abilities.area]\nshape = { type = \"AroundCaster\", radius_mm = 8_000 }\naffects = \"Allies\"",
    )
    .unwrap_err();
    assert_error(
        &errors,
        &["pack_oath", "`on_anchor` needs a zone centred on a unit"],
    );
    let errors = wildkeeper_with(
        "when = \"Inside\"\non_anchor = true",
        "when = \"Inside\"\non_anchor = true\nlinger = true",
    )
    .unwrap_err();
    assert_error(
        &errors,
        &["pack_oath", "`on_anchor` is only for an `Inside` rule"],
    );
    let errors = wildkeeper_with(
        "when = \"Tick\"\neffects = [{ type = \"Heal\", amount = 750 }]",
        "when = \"Tick\"\non_anchor = true\neffects = [{ type = \"Heal\", amount = 750 }]",
    )
    .unwrap_err();
    assert_error(
        &errors,
        &["pack_oath", "`on_anchor` is only for an `Inside` rule"],
    );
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

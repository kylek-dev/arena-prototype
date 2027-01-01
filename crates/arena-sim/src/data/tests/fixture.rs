//! The fixture files of data version 0.2 against the values the rules had
//! in code before the data files.

use super::*;

#[test]
fn fixture_class_reads_as_written() {
    let data = fixture();
    let pd = data.class_of(Class::PlagueDoctor).unwrap();
    assert_eq!(pd.colour, "ochre-1");
    assert_eq!(pd.role, Role::Caster);
    assert_eq!(pd.auto_attack.weapon, Weapon::None);
    assert_eq!(data.spell_count(), 18);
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
                fleeing: None,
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
                fleeing: None,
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
                        health_percent: 0,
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

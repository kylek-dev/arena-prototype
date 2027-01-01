//! Effects and the ability rules around them: shields, immunity, dispels,
//! movement, stealth, links, procs, channels, spreading and controls.

use super::*;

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
                        fleeing: None,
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
        // A shield that gives something as it goes cannot be conditional.
        (
            "effects = [\n  { type = \"HealingTaken\"",
            "effects = [\n  { type = \"Conditional\", condition = { type = \"TargetStunned\" }, then = [{ type = \"Shield\", amount = 5, duration_ms = 1_000, on_depleted = { to = \"Bearer\", effects = [{ type = \"Heal\", amount = 5 }] } }] },\n  { type = \"HealingTaken\"",
            &[
                "ability `hide`",
                "a `Shield` with `on_depleted` or `on_removed` cannot be conditional",
            ],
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
    // A transfer may name healing reductions (Shoulder the Wound); a plain
    // cleanse takes them by type and may not.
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
            "`include_healing_reduction` is only for a transfer (`transfer_percent`): a cleanse takes a healing reduction by its type",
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
    // reduction takes its ability's type or its own, like any effect.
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
    let typed = |effects: &str, ability: &str| {
        let text = area_ability("Enemy", 0, effects, "").replace("\"Magic\"", ability);
        let data: &'static CombatData = Box::leak(Box::new(with_ability(&text).unwrap()));
        ArenaKit::from_data(data)
            .spells
            .last()
            .unwrap()
            .dispel_of(0)
    };
    assert_eq!(typed(cut, "\"Magic\""), Some(DispelType::Magic));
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
    assert_eq!(typed(own_cut, "\"None\""), Some(DispelType::Curse));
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
        &["`ConsumeAura` names `immunity_probe`, which leaves no debuff"],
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
            "own effects, a ground zone's rule or a proc",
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

/// A raised wall (ADR 0232): one, of an instant ground ability, that fits
/// its own limits and is gone before the next.
#[test]
fn raised_walls_are_checked() {
    const WALL: &str = r#"
[[abilities]]
id = "rampart"
name = "Rampart"
target_type = "Ground"
resource = "None"
resource_cost = 0
cast_time_ms = 0
cooldown_ms = 45_000
gcd = "Normal"
range_mm = 20_000
cast_while_moving = true
school = "Nature"
effects = [{ type = "RaiseWall", width_mm = 8_000, min_width_mm = 3_000, thickness_mm = 600, height_mm = 3_000, rise_ms = 500, duration_ms = 5_000, crumble_ms = 200, health = 6_000 }]
area = { shape = { type = "AtPoint", radius_mm = 1_000 }, affects = "Allies", max_targets = 1 }
"#;
    let data = with_ability(WALL).expect("a wall loads");
    drop(data);
    // A hedge: sight only, nothing breaks it.
    let hedge = WALL.replace("crumble_ms = 200, health = 6_000", "blocks_walking = false");
    with_ability(&hedge).expect("a hedge loads");
    let (open, rest) = WALL.split_once("effects = [").unwrap();
    let wall = rest.split_once("}]").unwrap().0.to_owned() + "}";
    let twice = format!("{open}effects = [{wall}, {rest}");
    for (bad, words) in [
        (
            WALL.replace("cast_time_ms = 0", "cast_time_ms = 1_000"),
            "instant",
        ),
        (
            WALL.replace("cooldown_ms = 45_000", "cooldown_ms = 5_500"),
            "cooldown_ms",
        ),
        (
            WALL.replace("min_width_mm = 3_000", "min_width_mm = 9_000"),
            "min_width_mm",
        ),
        (
            WALL.replace("width_mm = 8_000", "width_mm = 80_000"),
            "width_mm",
        ),
        (
            WALL.replace("height_mm = 3_000", "height_mm = 1_000"),
            "height_mm",
        ),
        (WALL.replace("rise_ms = 500", "rise_ms = 510"), "rise_ms"),
        (WALL.replace("crumble_ms = 200, ", ""), "crumble_ms"),
        (
            hedge.replace(
                "blocks_walking = false",
                "blocks_walking = false, blocks_sight = false",
            ),
            "blocks walking, sight or both",
        ),
        (twice, "once"),
    ] {
        assert_ne!(bad, WALL);
        let errors = with_ability(&bad).expect_err(words).join("\n");
        assert!(
            errors.contains("rampart") && errors.contains(words),
            "{words}: {errors}"
        );
    }
}

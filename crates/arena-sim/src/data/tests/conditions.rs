//! Conditions, amount scales and passives.

use super::*;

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

/// `CastTargetHasAura` (ADR 0231) is a `Conditional`'s own condition on an
/// ability cast at a unit, and is refused anywhere else.
#[test]
fn cast_target_has_aura_is_only_a_conditionals_own_condition() {
    let condition = r#"{ type = "CastTargetHasAura", ability = "blight" }"#;
    let branch = |condition: &str| {
        format!(
            r#"[{{ type = "Conditional", condition = {condition}, then = [{{ type = "Damage", amount = 20, categories = ["Shadow"] }}], else = [{{ type = "Damage", amount = 10, categories = ["Shadow"] }}] }}]"#
        )
    };
    let at_enemy = |effects: &str, more: &str| {
        self_ability(effects, more)
            .replace("target_type = \"Self\"", "target_type = \"Enemy\"")
            .replace("range_mm = 0", "range_mm = 4_000")
    };
    with_ability(&at_enemy(&branch(condition), "")).expect("at an enemy");
    let refused = |ability: String, parts: &[&str]| {
        let errors = with_ability(&ability).expect_err("refused");
        assert_error(&errors, parts);
    };
    refused(
        self_ability(&branch(condition), ""),
        &["`CastTargetHasAura` needs an ability cast at a unit"],
    );
    let only = "`CastTargetHasAura` is only a `Conditional`'s own condition";
    refused(
        at_enemy(
            &branch(&format!("{{ type = \"Any\", conditions = [{condition}] }}")),
            "",
        ),
        &[only],
    );
    refused(
        at_enemy(&branch(condition), &format!("conditions = [{condition}]\n")),
        &[only],
    );
    // An ability it names must exist and leave an aura.
    refused(
        at_enemy(&branch(&condition.replace("blight", "nothing")), ""),
        &["nothing"],
    );
}

//! Summoned units, companions and anchors.

use super::*;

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

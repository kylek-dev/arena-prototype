//! Area shapes, sides and filters, ground points, telegraphs and zones.

use super::*;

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

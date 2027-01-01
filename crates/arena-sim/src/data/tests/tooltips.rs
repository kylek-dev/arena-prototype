//! Tooltip templates and passive texts against the data.

use super::*;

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

/// The placeholders of summons (ADR 0121, amended): the summons an ability
/// eats, a telegraph's delay, the cap its aura lifts, a summon's count,
/// cost and least, an order's swing, reach and guard share, and a branch's
/// control time. Read from the melee fixture's abilities with its class (no
/// roster kit has them all since the Necromancer's redesign), refused on an
/// ability without them; the page's filler has the same tests on synthetic
/// spells.
#[test]
fn tooltip_templates_read_summons_delays_and_branch_controls() {
    let data = CombatData::embedded();
    let class = data.class_of(Class::TestMelee).unwrap();
    let ability = |id: &str| class.abilities.iter().find(|a| a.id == id).unwrap();
    for (id, template) in [
        ("test_ossuary", "{consume}"),
        ("test_bloom", "{delay}"),
        ("test_ground_mire", "{delay}"),
        ("test_command", "{cap_raise}"),
        ("test_raise", "{count}"),
        ("test_hands", "{summon_cost} {least} {count}"),
        ("test_unleash", "{swing} {swing.1}"),
        ("test_clutch", "{within} {then} {else}"),
        ("test_wardens", "{count.2} {guard} {guard.2}"),
    ] {
        let errors = crate::tooltip::check(template, ability(id), Some(class));
        assert!(errors.is_empty(), "{id}: {template}: {errors:?}");
    }
    // Without the class, a guard share and a cap have no unit to read.
    for (id, template) in [("test_wardens", "{guard}"), ("test_command", "{cap_raise}")] {
        assert!(
            !crate::tooltip::check(template, ability(id), None).is_empty(),
            "{id}: {template}"
        );
    }
    let probe = ability("test_strike");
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
    // Test Raise has no cost or least; Test Hands orders nothing.
    for (id, template) in [
        ("test_raise", "{summon_cost.1}"),
        ("test_raise", "{least.1}"),
        ("test_hands", "{swing}"),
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
    assert_eq!(borne, ["Arterial Surge", "Brimming"]);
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
    let [torn, rent] = &souls[..] else {
        panic!("{souls:?}");
    };
    assert_eq!(
        (torn.trigger, rent.trigger),
        (GainTrigger::OnBearing, GainTrigger::OnDispel)
    );
    assert_eq!(
        (torn.amount, rent.amount),
        (1, 1),
        "the text says a Soul; Rend the Ward's tooltip says its own"
    );
    let stances: Vec<_> = effects("ledger_of_souls")
        .into_iter()
        .filter_map(|effect| match effect {
            PassiveEffectData::ResourcePower {
                every,
                damage_done,
                damage_taken,
                while_aura,
                unless_aura,
                ..
            } => Some((every, damage_done, damage_taken, while_aura, unless_aura)),
            _ => None,
        })
        .collect();
    let stance = Some("coldstare".to_owned());
    let (less, more) = (-stances[0].2, stances[1].1);
    assert_eq!(
        stances,
        [
            (1, 0, -less, None, stance.clone()),
            (1, more, 0, stance, None)
        ]
    );
    expect(
        "ledger_of_souls",
        format!(
            "Each enemy with your {} loses a Soul to you every {} seconds. Each Soul you hold means {less}% less damage taken in Boneplate, or {more}% more damage dealt in {}.",
            names(&torn.abilities).join(" or "),
            torn.every_ms.unwrap() / 1_000,
            name("coldstare"),
        ),
    );
    let dirge = &data.ability(data.spell_id("dirge").unwrap()).effects[..];
    let [
        EffectData::Levels {
            max,
            per_level: 1,
            cast_speed_percent,
            top,
            gain,
            lose,
            ..
        },
    ] = dirge
    else {
        panic!("{dirge:?}");
    };
    let [LevelGainData::Kept { every_ms, .. }] = &gain[..] else {
        panic!("{gain:?}");
    };
    assert!(
        lose.iter().all(|loss| matches!(
            loss,
            LevelLossData::RanOut { levels: 1, .. } | LevelLossData::Interrupted { levels: 1 }
        )),
        "{lose:?}"
    );
    let faster = cast_speed_percent[0];
    assert!((1..).zip(cast_speed_percent).all(|(n, &p)| p == n * faster));
    assert_eq!(top[0].splash.as_ref().unwrap().max_targets, 1);
    expect(
        "the_dirge",
        format!(
            "Every {} seconds that your Soulwither stays on someone without a gap, a ghostly voice joins in, up to {max}. Each one makes your casts {faster}% faster. With {max}, {} also hits your second cursed enemy. Fears keep their cast time. You lose one when Soulwither runs out or you are interrupted.",
            every_ms / 1_000,
            name(&top[0].ability),
        ),
    );
    let loose = &data
        .ability(data.spell_id("restless_souls").unwrap())
        .effects[..];
    let [EffectData::Proc { chance_percent, .. }] = loose else {
        panic!("{loose:?}");
    };
    let buff = &data
        .ability(data.spell_id("restless_soul").unwrap())
        .effects[..];
    let [
        EffectData::ModifyAbilities {
            duration_ms, each, ..
        },
    ] = buff
    else {
        panic!("{buff:?}");
    };
    assert!(each[0].instant && each[0].amount_percent == 100);
    assert!(each[1..].iter().all(|change| change.cost_percent == -100));
    expect(
        "restless_soul_passive",
        format!(
            "Each time Soulwither deals damage, there is a {}% chance that a Soul breaks loose. For {} seconds, your next {} is instant and deals double damage, or your next {} or {} is free. Using one of the three ends it.",
            chance_percent,
            duration_ms / 1_000,
            name(&each[0].ability),
            name(&each[1].ability),
            name(&each[2].ability),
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
    let of = |id: &str| data.ability(data.spell_id(id).unwrap());
    let [
        PassiveEffectData::ResourcePower {
            every, damage_done, ..
        },
        PassiveEffectData::Threshold { at_least, .. },
    ] = &effects("heat_passive")[..]
    else {
        panic!("Heat gives damage, then burns");
    };
    let (burn, pause) = of("overheat")
        .effects
        .iter()
        .find_map(|effect| match effect {
            EffectData::DamageOverTime {
                health_percent,
                tick_interval_ms,
                non_lethal: true,
                ..
            } => Some((*health_percent, *tick_interval_ms / 1_000)),
            _ => None,
        })
        .unwrap();
    expect(
        "heat_passive",
        format!(
            "Every {every} Heat gives you {damage_done}% more damage. Above {} Heat you burn for {burn}% of your health every {} seconds. The burn cannot kill you.",
            at_least - 1,
            pause,
        ),
    );
    let [
        EffectData::Levels {
            max,
            damage_done_percent,
            shield_percent,
            gain,
            lose,
            ..
        },
    ] = &of("tempering").effects[..]
    else {
        panic!("Tempering is a counter");
    };
    assert_eq!(damage_done_percent, shield_percent);
    let (
        [
            LevelGainData::Vented {
                at_least,
                abilities,
                ..
            },
        ],
        [
            LevelLossData::Reached {
                at_least: cracks,
                levels,
                ..
            },
        ],
    ) = (&gain[..], &lose[..])
    else {
        panic!("vented and cracked: {gain:?} {lose:?}");
    };
    let text = format!(
        "Each time you spend Heat while above {}, you deal {step}% more damage and your shields absorb {step}% more for the rest of the match, up to {max} times. {} spend Heat. At {cracks} Heat you lose {levels} of them.",
        at_least - 1,
        listed(abilities.iter().map(|id| name(id)).collect()),
        step = damage_done_percent[0],
    );
    expect("tempering_passive", text);
    let [
        EffectData::Proc { chance_percent, .. },
        EffectData::Proc {
            below_percent,
            range_mm,
            cooldown_ms,
            ..
        },
    ] = &of("white_heat_flare").effects[..]
    else {
        panic!("White Heat comes two ways");
    };
    let [EffectData::ModifyAbilities { duration_ms, .. }] = &of("white_heat").effects[..] else {
        panic!("White Heat changes abilities");
    };
    expect(
        "white_heat_passive",
        format!(
            "Each time Slagburn deals damage, there is a {chance_percent}% chance you gain White Heat for {} seconds. You also gain it when an ally within {} m drops below {}% health, at most once every {} seconds.",
            duration_ms / 1_000,
            range_mm.unwrap() / 1_000,
            below_percent.unwrap(),
            cooldown_ms.unwrap() / 1_000,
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

//! Which rule fires, and at whom.

use super::*;

/// Resource, range and order: the first rule that fires wins; a rule
/// whose ability is not ready or affordable, or whose target is out of
/// its range, passes to the next.
#[test]
fn the_first_usable_rule_fires() {
    let rules = list(
        "[[rules]]\nability = \"crowd_pleaser\"\nwhen = [{ type = \"ResourceAtLeast\", resource = \"Momentum\", amount = 40 }]\n\
             [[rules]]\nability = \"sweeping_cut\"\n",
    );
    let mut rng = Rng::new(1);
    let mut me = gladiator(0, 0);
    let enemy = gladiator(0, -1_500);
    // No Momentum: the builder.
    let fighters = [me.clone(), enemy.clone()];
    assert_eq!(
        choose(&rules, &view(&fighters, Some(1)), &mut rng),
        cast("sweeping_cut", 1)
    );
    // Enough for the spender (whose own cost needs 40 anyway).
    me.set_resource(Resource::Momentum, 40);
    let fighters = [me.clone(), enemy.clone()];
    assert_eq!(
        choose(&rules, &view(&fighters, Some(1)), &mut rng),
        cast("crowd_pleaser", 1)
    );
    // On its cooldown: the builder again.
    me.cooldowns[SpellId::named("crowd_pleaser").index()] = 30;
    let fighters = [me.clone(), enemy.clone()];
    assert_eq!(
        choose(&rules, &view(&fighters, Some(1)), &mut rng),
        cast("sweeping_cut", 1)
    );
    // Out of reach: nothing.
    let fighters = [me.clone(), gladiator(0, -9_000)];
    assert_eq!(choose(&rules, &view(&fighters, Some(1)), &mut rng), None);
    // Under the global cooldown: nothing on it.
    me.gcd_remaining = 5;
    let fighters = [me, enemy];
    assert_eq!(choose(&rules, &view(&fighters, Some(1)), &mut rng), None);
}

/// The ability's own cast conditions hold too: Decapitate only above
/// 80% or below 20% of the target's health.
#[test]
fn an_abilitys_own_conditions_gate_its_rule() {
    let rules = list("[[rules]]\nability = \"decapitate\"\n");
    let mut rng = Rng::new(1);
    let mut me = gladiator(0, 0);
    me.set_resource(Resource::Momentum, 100);
    let mut enemy = gladiator(0, -1_500);
    let pool = enemy.max_health();
    for (percent, fires) in [(100, true), (50, false), (10, true)] {
        enemy.health = pool * percent / 100;
        let fighters = [me.clone(), enemy.clone()];
        assert_eq!(
            choose(&rules, &view(&fighters, Some(1)), &mut rng).is_some(),
            fires,
            "{percent}%"
        );
    }
}

/// Whom a rule aims at: an interrupt at any casting enemy, a self
/// ability at the bot, a ground ability at its target's feet, and a
/// summon only when a rule names one.
#[test]
fn rules_aim_at_their_targets() {
    let rules = list(
        "[[rules]]\nability = \"pommel_crack\"\non = \"AnyEnemy\"\nwhen = [{ type = \"TargetCasting\", at_least_ms = 467 }]\n\
             [[rules]]\nability = \"grit\"\nwhen = [{ type = \"HealthBelow\", percent = 50 }]\n\
             [[rules]]\nability = \"vaulting_strike\"\nwhen = [{ type = \"TargetBeyond\", range_of = \"sweeping_cut\" }]\n\
             [[rules]]\nability = \"sweeping_cut\"\non = \"EnemyUnit\"\n",
    );
    let mut rng = Rng::new(1);
    let mut me = gladiator(0, 0);
    // A casting enemy that is not the target, past the reaction time.
    let target = gladiator(0, -10_000);
    let mut caster = gladiator(1_000, 0);
    caster.active_cast = Some(arena_sim::arena::ActiveCastState {
        spell: SpellId::named("millwheel"),
        target: Some(0),
        point: None,
        remaining_ticks: 60,
        total_ticks: 90,
    });
    let fighters = [me.clone(), target.clone(), gladiator(0, 0), caster];
    assert_eq!(
        choose(&rules, &view(&fighters, Some(1)), &mut rng),
        cast("pommel_crack", 3)
    );
    // Low on health: on itself.
    me.health = me.max_health() / 3;
    let fighters = [me.clone(), target.clone()];
    assert_eq!(
        choose(&rules, &view(&fighters, Some(1)), &mut rng),
        cast("grit", 0)
    );
    // Healthy, its target 10 m off: a leap to its feet.
    me.health = me.max_health();
    let fighters = [me.clone(), target];
    assert_eq!(
        choose(&rules, &view(&fighters, Some(1)), &mut rng),
        Some(CastAction::CastAt {
            spell: SpellId::named("vaulting_strike"),
            point: Position { x: 0, z: -10_000 },
            turn: 0,
        })
    );
    // Without a target, the target rules pass and only self ones may
    // fire.
    let fighters = [me.clone(), gladiator(0, -10_000)];
    assert_eq!(choose(&rules, &view(&fighters, None), &mut rng), None);
}

/// A chance rolls once the rest holds; a failed roll passes on.
#[test]
fn a_chance_rolls_last() {
    let rules = list(
        "[[rules]]\nability = \"sweeping_cut\"\nchance_percent = 50\n\
             [[rules]]\nability = \"heel_cutter\"\nwhen = [{ type = \"ResourceAtLeast\", resource = \"Momentum\", amount = 10 }]\n",
    );
    let mut me = gladiator(0, 0);
    me.set_resource(Resource::Momentum, 10);
    let fighters = [me, gladiator(0, -1_500)];
    let mut rng = Rng::new(3);
    let picks: Vec<_> = (0..64)
        .map(|_| choose(&rules, &view(&fighters, Some(1)), &mut rng))
        .collect();
    assert!(picks.contains(&cast("sweeping_cut", 1)));
    assert!(picks.contains(&cast("heel_cutter", 1)));
    // Out of range, no roll is drawn.
    let far = [gladiator(0, 0), gladiator(0, -9_000)];
    let mut a = Rng::new(3);
    let b = a.clone();
    assert_eq!(choose(&rules, &view(&far, Some(1)), &mut a), None);
    assert_eq!(a.next_u64(), b.clone().next_u64());
}

/// A rule never aims at a unit a pillar hides (the server would refuse
/// it every tick, and a timed cast stood for it): it passes to the
/// next candidate, or the next rule; without a map everyone is in
/// sight.
#[test]
fn rules_pass_by_a_target_out_of_sight() {
    use arena_sim::map::{Layout, Pillar};
    let layout = Layout {
        half_x: 40_000,
        half_z: 40_000,
        pillars: vec![Pillar {
            center: Position { x: 0, z: -10_000 },
            half_x: 2_000,
            half_z: 2_000,
        }],
        ..Layout::default()
    };
    let me = Combatant::of_class(Class::PlagueDoctor, Position { x: 0, z: 0 }, 0);
    let behind = Combatant::of_class(Class::Gladiator, Position { x: 0, z: -20_000 }, 0);
    let beside = Combatant::of_class(
        Class::Gladiator,
        Position {
            x: 10_000,
            z: -20_000,
        },
        0,
    );
    let data = with(Source {
            path: "assets/data/bots/plaguedoctor.toml",
            text: "class = \"plaguedoctor\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"slumber_phial\"\n[[rules]]\nability = \"toxic_dart\"\non = \"AnyEnemy\"\n",
        })
        .unwrap();
    let rules = data.rules_for(Class::PlagueDoctor);
    let ally = Combatant::of_class(Class::PlagueDoctor, Position { x: 5_000, z: 0 }, 0);
    let fighters = [me, behind, ally, beside];
    let decide = |sight: Option<&Layout>| {
        let v = View {
            sight,
            ..view(&fighters, Some(1))
        };
        choose(rules, &v, &mut Rng::new(1))
    };
    assert_eq!(decide(None), cast("slumber_phial", 1), "no map");
    assert_eq!(
        decide(Some(&layout)),
        cast("toxic_dart", 3),
        "the one in sight"
    );
    // Test Bloom bursts from the Ghoul beside the target, which is
    // the Ghoul's to reach: the pillar between the bot and the target
    // does not stop it, as it stops Pulse.
    let ghoul = SummonId::named("test_ghoul").unwrap();
    let fighters = [
        Combatant::of_class(Class::TestMelee, Position { x: 0, z: 0 }, 0),
        Combatant::of_class(Class::Gladiator, Position { x: 0, z: -20_000 }, 0),
        Combatant::summoned(
            ghoul,
            0,
            Class::TestMelee,
            (Position { x: 0, z: -18_500 }, 0),
            0,
        ),
    ];
    let v = View {
        sight: Some(&layout),
        ..view(&fighters, Some(1))
    };
    let rule = |key: &str| Rule {
        ability: Some(SpellId::named(key)),
        on: On::Target,
        when: Vec::new(),
        chance_percent: 100,
        close_in: false,
    };
    assert_eq!(
        choose(&[rule("test_bloom"), rule("pulse")], &v, &mut Rng::new(1)),
        cast("test_bloom", 1)
    );
    assert_eq!(
        choose(&[rule("pulse")], &v, &mut Rng::new(1)),
        None,
        "hidden"
    );
}

/// The Riftcaller's Tear conditions (Phase 3 step c): how many idle
/// Tears the bot holds, whether an enemy stands beside one, and
/// whether one stands near the rule's target; a flaring Tear and
/// another owner's do not count.
/// The Riftcaller's Sundering Lance (a 2 s cast) waits while a free
/// melee stands within its interrupt's reach (8 m): into a control or
/// from farther it is cast; a free melee beside it gets the filler.
/// Measured 2026-12-14: Lances started on a free melee in Seamrend
/// completed 4 times in 21.
#[test]
fn the_riftcaller_lances_only_what_cannot_interrupt_it() {
    let mut me = Combatant::of_class(Class::Riftcaller, Position { x: 0, z: 0 }, 0);
    me.set_resource(Resource::from_name("Flux").unwrap(), 100);
    let lance = SpellId::named("sundering_lance");
    for &spell in &class_kit(Class::Riftcaller).spells {
        if spell != lance {
            me.cooldowns[spell.index()] = 3_000;
        }
    }
    me.auras.apply(Aura {
        spell: SpellId::named("seamrend"),
        effect: 0,
        caster: 0,
        remaining_ticks: 300,
        amount: 0,
    });
    let rules = BotData::embedded().rules_for(Class::Riftcaller);
    let mut rng = Rng::new(1);
    let mut choose_at = |z: i32, stunned: bool| {
        let mut enemy = Combatant::of_class(Class::Sunwarden, Position { x: 0, z }, 0);
        if stunned {
            let fold = SpellId::named("pocket_fold");
            enemy.auras.apply(Aura {
                spell: fold,
                effect: 0,
                caster: 0,
                remaining_ticks: 90,
                amount: 0,
            });
        }
        let fighters = [me.clone(), enemy];
        choose(rules, &view(&fighters, Some(1)), &mut rng)
    };
    assert_eq!(choose_at(-4_000, false), None);
    assert_eq!(choose_at(-4_000, true), cast("sundering_lance", 1));
    assert_eq!(choose_at(-10_000, false), cast("sundering_lance", 1));
}

/// A hold that fires stops the list: no later rule, and `choose` says
/// nothing; when its conditions fail, the list goes on.
#[test]
fn a_hold_stops_the_list() {
    let rules = nightblade_list(
        "[[rules]]\nhold = true\nwhen = [{ type = \"HasAura\", ability = \"draw_the_veil\" }]\n\
             [[rules]]\nability = \"twinfang_cut\"\n",
    );
    let mut rng = Rng::new(1);
    let mut me = nightblade(0, 0);
    let enemy = nightblade(0, -1_500);
    let fighters = [me.clone(), enemy.clone()];
    assert_eq!(
        pick(&rules, &view(&fighters, Some(1)), &mut rng),
        cast("twinfang_cut", 1).map(Choice::Act)
    );
    me.auras = Auras::from_list(&[aura_of("draw_the_veil", &|effect| {
        matches!(effect, AuraEffect::Stealth(_))
    })])
    .unwrap();
    let fighters = [me, enemy];
    assert_eq!(
        pick(&rules, &view(&fighters, Some(1)), &mut rng),
        Some(Choice::Hold)
    );
    assert_eq!(choose(&rules, &view(&fighters, Some(1)), &mut rng), None);
}

/// A rule for the Veil never fires in the bot's own Veil (ADR 0146):
/// a press there would leave it, not draw it again.
#[test]
fn a_toggle_is_never_pressed_in_its_own_stealth() {
    let rules = nightblade_list("[[rules]]\nability = \"draw_the_veil\"\n");
    let mut rng = Rng::new(1);
    let mut me = nightblade(0, 0);
    let enemy = nightblade(0, -1_500);
    let fighters = [me.clone(), enemy.clone()];
    assert!(matches!(
        pick(&rules, &view(&fighters, Some(1)), &mut rng),
        Some(Choice::Act(CastAction::Cast { spell, .. })) if spell == SpellId::named("draw_the_veil")
    ));
    me.auras = Auras::from_list(&[aura_of("draw_the_veil", &|effect| {
        matches!(effect, AuraEffect::Stealth(_))
    })])
    .unwrap();
    assert!(me.toggles_off(0, SpellId::named("draw_the_veil")));
    let fighters = [me, enemy];
    assert_eq!(pick(&rules, &view(&fighters, Some(1)), &mut rng), None);
}

/// `Ally` tries the most hurt ally first, never the bot or an enemy; a
/// ground ability lands at the ally's feet, or on `Self` at the bot's.
#[test]
fn ally_rules_aim_at_the_most_hurt_ally() {
    let rules = nightblade_list(
        "[[rules]]\nability = \"shade_pact\"\non = \"Ally\"\nwhen = [{ type = \"TargetHealthBelow\", percent = 60 }]\n\
             [[rules]]\nability = \"pall_of_night\"\non = \"Ally\"\nwhen = [{ type = \"TargetHealthBelow\", percent = 80 }]\n\
             [[rules]]\nability = \"pall_of_night\"\non = \"Self\"\nwhen = [{ type = \"HealthBelow\", percent = 50 }]\n",
    );
    let mut rng = Rng::new(1);
    let hurt = |x: i32, percent: u32| {
        let mut unit = nightblade(x, 0);
        unit.health = unit.max_health() * percent / 100;
        unit
    };
    // Allies are 2 and 4 (even seats); enemy 1 is the most hurt of all.
    let fighters = [
        hurt(0, 100),
        hurt(1_000, 10),
        hurt(3_000, 70),
        hurt(1_000, 100),
        hurt(5_000, 50),
    ];
    assert_eq!(
        choose(&rules, &view(&fighters, Some(1)), &mut rng),
        cast("shade_pact", 4)
    );
    // Neither ally below 60%: Pall of Night at the more hurt one's feet.
    let fighters = [
        hurt(0, 100),
        hurt(1_000, 10),
        hurt(3_000, 70),
        hurt(1_000, 100),
        hurt(5_000, 75),
    ];
    assert_eq!(
        choose(&rules, &view(&fighters, Some(1)), &mut rng),
        Some(CastAction::CastAt {
            spell: SpellId::named("pall_of_night"),
            point: Position { x: 3_000, z: 0 },
            turn: 0,
        })
    );
    // Alone and hurt: at its own feet.
    let fighters = [hurt(2_000, 40), hurt(1_000, 100)];
    assert_eq!(
        choose(&rules, &view(&fighters, Some(1)), &mut rng),
        Some(CastAction::CastAt {
            spell: SpellId::named("pall_of_night"),
            point: Position { x: 2_000, z: 0 },
            turn: 0,
        })
    );
}

/// A health cost the bot would die paying makes its ability unusable
/// (Lifeprice's spells, ADR 0108).
#[test]
fn a_health_cost_it_cannot_pay_and_live_is_not_usable() {
    let offering = SpellId::named("quickened_pulse");
    let cost = offering.spell().health_cost;
    assert!(cost > 0);
    let mut me = Combatant::of_class(Class::Bloodbinder, Position { x: 0, z: 0 }, 0);
    me.health = cost;
    assert!(!usable(&me, offering));
    me.health = cost + 1;
    assert!(usable(&me, offering));
}

/// `close_in`: a rule that only its range keeps from firing brings the
/// bot to 80% of that range; with a condition failing, or without the
/// opt-in, it does not; and it fits only a rule aimed at the target.
#[test]
fn a_close_in_rule_waiting_on_range_sets_the_chase_distance() {
    let file = |rule: &str| {
        with(Source {
            path: "assets/data/bots/bloodbinder.toml",
            text: &format!(
                "class = \"bloodbinder\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"heartseize\"\n{rule}"
            ),
        })
    };
    let rules = |rule: &str| file(rule).unwrap().rules_for(Class::Bloodbinder).to_vec();
    let mut me = Combatant::of_class(Class::Bloodbinder, Position { x: 0, z: 0 }, 0);
    me.set_resource(Resource::Blood, 100);
    let enemy = |z: i32| gladiator(0, z);
    let range = u32::from(SpellId::named("heartseize").spell().range);
    // 24 m off, beyond Heartseize's 20 m: close to 16 m.
    let fighters = [me.clone(), enemy(-24_000)];
    let closing = rules("close_in = true\n");
    assert_eq!(
        close_in_reach(&closing, &view(&fighters, Some(1))),
        Some(range * 4 / 5)
    );
    // Without the opt-in, or with a condition failing: no change.
    assert_eq!(close_in_reach(&rules(""), &view(&fighters, Some(1))), None);
    let gated = rules("close_in = true\nwhen = [{ type = \"TargetHealthBelow\", percent = 50 }]\n");
    assert_eq!(close_in_reach(&gated, &view(&fighters, Some(1))), None);
    // In range it fires as usual: nothing to close for.
    let fighters = [me.clone(), enemy(-10_000)];
    assert_eq!(close_in_reach(&closing, &view(&fighters, Some(1))), None);
    // Unaffordable: no change.
    me.set_resource(Resource::Blood, 0);
    let fighters = [me, enemy(-24_000)];
    assert_eq!(close_in_reach(&closing, &view(&fighters, Some(1))), None);
    // Only on a rule aimed at the target.
    let errors = with(Source {
            path: "assets/data/bots/bloodbinder.toml",
            text: "class = \"bloodbinder\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"heartseize\"\non = \"AnyEnemy\"\nclose_in = true\n",
        })
        .expect_err("refused");
    assert!(
        errors
            .iter()
            .any(|error| error.contains("`close_in` needs")),
        "{errors:#?}"
    );
}

/// A relayed ability is in range as the server measures it (ADR 0111):
/// an `Always` relay's from the hound (Bowl Over at an enemy far from
/// the keeper, beside the hound), a `Fallback` one's from the keeper or
/// the hound within the relay's range (Seedbloom). A relayed self area
/// (Bristling Howl) counts enemies around the hound.
#[test]
fn relayed_abilities_are_measured_from_the_hound() {
    use arena_sim::summons::Order;
    let bowl = SpellId::named("bowl_over");
    let bloom = SpellId::named("seedbloom");
    // The enemy 50 m off, the hound 5 m from it.
    let by_it = [
        wildkeeper(0, 0),
        gladiator(0, -50_000),
        wildkeeper(0, -48_000),
        gladiator(0, -60_000),
        hound_at(0, -45_000, Order::Free),
    ];
    let v = view(&by_it, Some(1));
    assert!(in_range(&v, bowl, 1));
    assert!(in_range(&v, bloom, 2), "the ally by the hound");
    // The hound back at the keeper's side.
    let mut home = by_it.clone();
    home[4].position = Position { x: 1_000, z: 0 };
    let v = view(&home, Some(1));
    assert!(!in_range(&v, bowl, 1));
    assert!(!in_range(&v, bloom, 2));
    // Bristling Howl's enemies are counted around the hound.
    let rules = wildkeeper_list(
        "[[rules]]\nability = \"bristling_howl\"\nwhen = [{ type = \"EnemiesWithin\", range_of = \"bristling_howl\", at_least = 1 }]\n",
    );
    let reach = reach_of(SpellId::named("bristling_howl"));
    assert!(reach < u32::from(SpellId::named("bristling_howl").spell().range));
    assert!(matches!(
        rules[0].when[0],
        Condition::EnemiesWithin { within_mm, around: Some(_), .. } if within_mm == reach
    ));
    assert!(holds(
        &rules[0].when[0],
        &view(&by_it, Some(1)),
        None,
        Some(1)
    ));
    assert!(!holds(
        &rules[0].when[0],
        &view(&home, Some(1)),
        None,
        Some(1)
    ));
}

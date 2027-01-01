//! What each condition reads.

use super::*;

/// `EnemiesWithin` reads an ability's reach with `range_of`: its range,
/// or a `Self` area's radius (Broadside's cone, Millwheel's circle).
#[test]
fn enemies_within_reads_an_ability_s_reach() {
    let reach = |rules: &[Rule], ability: &str| {
        rules
            .iter()
            .filter(|rule| rule.ability == Some(SpellId::named(ability)))
            .flat_map(|rule| &rule.when)
            .find_map(|condition| match condition {
                Condition::EnemiesWithin { within_mm, .. } => Some(*within_mm),
                _ => None,
            })
    };
    let radius = |ability: &str| match SpellId::named(ability)
        .spell()
        .area
        .as_ref()
        .map(|a| a.shape)
    {
        Some(arena_sim::area::Shape::Circle { radius, .. })
        | Some(arena_sim::area::Shape::Cone { radius, .. }) => radius,
        other => panic!("{ability}: {other:?}"),
    };
    let rules = BotData::embedded().rules_for(Class::Gladiator);
    assert_eq!(reach(rules, "broadside"), Some(radius("broadside")));
    assert_eq!(reach(rules, "millwheel"), Some(radius("millwheel")));
    let rule = |when: &str| {
        format!(
            "class = \"gladiator\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"broadside\"\nwhen = [{when}]\n"
        )
    };
    assert_refused(
        &rule(
            "{ type = \"EnemiesWithin\", within_mm = 3000, range_of = \"broadside\", at_least = 1 }",
        ),
        "exactly one of `within_mm` and `range_of`",
    );
    assert_refused(
        &rule("{ type = \"EnemiesWithin\", at_least = 1 }"),
        "exactly one of `within_mm` and `range_of`",
    );
}

/// `Afflicted` reads the rule's own cleanse, from its data: Burn Clean
/// takes a Poison or Shadow damage over time, not a Radiant one (Magic,
/// another cleanse's) nor a Magic root; a rule whose ability does not
/// cleanse is refused.
#[test]
fn afflicted_reads_the_rules_own_cleanse() {
    let burn_clean = SpellId::named("burn_clean");
    let bearing = |key: &str| {
        let spell = SpellId::named(key);
        let effect = (0..8)
            .find(|&effect| arena_sim::auras::aura_spec(spell, effect).is_some())
            .unwrap();
        let mut me = Combatant::of_class(Class::Sunwarden, Position { x: 0, z: 0 }, 0);
        me.auras = Auras::from_list(&[Aura {
            spell,
            effect,
            caster: 1,
            remaining_ticks: 60,
            amount: 0,
        }])
        .unwrap();
        me
    };
    for (key, taken) in [
        ("blight", true),
        ("hollow_rend", true),
        ("slagburn", false),
        ("thornbind", false),
    ] {
        let me = bearing(key);
        let ally = bearing(key);
        let fighters = [me, ally];
        let v = view(&fighters, Some(1));
        assert_eq!(
            holds(&Condition::Afflicted, &v, Some(burn_clean), None),
            taken,
            "{key}"
        );
        assert_eq!(
            holds(&Condition::TargetAfflicted, &v, Some(burn_clean), Some(1)),
            taken,
            "{key}"
        );
    }
    assert_refused(
        "class = \"gladiator\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"grit\"\nwhen = [{ type = \"Afflicted\" }]\n",
        "need a rule whose ability cleanses",
    );
}

/// Health thresholds read the bot or its target; auras, controls and
/// casts read the rule's target.
#[test]
fn conditions_read_health_auras_controls_and_casts() {
    let me = gladiator(0, 0);
    let mut enemy = gladiator(0, -1_500);
    let fighters = [me.clone(), enemy.clone()];
    let v = view(&fighters, Some(1));
    let spell = SpellId::named("sweeping_cut");
    let check = |condition: Condition, v: &View<'_>| holds(&condition, v, Some(spell), Some(1));
    assert!(check(Condition::HealthAbove(99), &v));
    assert!(!check(Condition::HealthBelow(100), &v));
    assert!(check(Condition::TargetHealthAbove(99), &v));
    assert!(check(Condition::TargetFree, &v));
    assert!(!check(Condition::TargetLostControl, &v));
    assert!(!check(Condition::TargetCasting { ticks: 0 }, &v));
    assert!(check(Condition::TargetWithin { mm: 2_000 }, &v));
    assert!(check(Condition::TargetBeyond { mm: 1_000 }, &v));
    assert!(check(Condition::Ready(SpellId::named("headlong")), &v));
    assert!(!check(Condition::Cooling(SpellId::named("headlong")), &v));
    // Stunned by the bot's Skull Ringer, slowed by its Heel Cutter.
    let ringer = SpellId::named("skull_ringer");
    let cutter = SpellId::named("heel_cutter");
    let effect_of = |spell: SpellId, wanted: &dyn Fn(AuraEffect) -> bool| {
        (0..8)
            .find(|&effect| {
                arena_sim::auras::aura_spec(spell, effect).is_some_and(|spec| wanted(spec.effect))
            })
            .unwrap()
    };
    let stun = effect_of(ringer, &|effect| {
        matches!(effect, AuraEffect::Control(Control::Stun))
    });
    let slow = effect_of(cutter, &|effect| {
        matches!(effect, AuraEffect::MovementSpeed(_))
    });
    let aura = |spell, effect| Aura {
        spell,
        effect,
        caster: 0,
        remaining_ticks: 60,
        amount: 0,
    };
    enemy.auras = Auras::from_list(&[aura(ringer, stun), aura(cutter, slow)]).unwrap();
    enemy.active_cast = Some(arena_sim::arena::ActiveCastState {
        spell: SpellId::named("millwheel"),
        target: Some(0),
        point: None,
        remaining_ticks: 60,
        total_ticks: 90,
    });
    let fighters = [me.clone(), enemy.clone()];
    let v = view(&fighters, Some(1));
    assert!(check(Condition::TargetLostControl, &v));
    assert!(check(Condition::TargetControlled(Control::Stun), &v));
    assert!(!check(Condition::TargetFree, &v));
    assert!(check(
        Condition::TargetHasAura {
            spell: cutter,
            own: true
        },
        &v
    ));
    assert!(!check(
        Condition::TargetLacksAura {
            spell: cutter,
            own: false
        },
        &v
    ));
    assert!(check(Condition::TargetCasting { ticks: 30 }, &v));
    assert!(!check(Condition::TargetCasting { ticks: 31 }, &v));
    // The marked enemy counts for Millwheel's reach.
    assert!(check(
        Condition::EnemiesWithin {
            within_mm: 4_000,
            at_least: 1,
            marked_with: vec![cutter],
            around: None,
        },
        &v
    ));
    assert!(!check(
        Condition::EnemiesWithin {
            within_mm: 4_000,
            at_least: 2,
            marked_with: vec![cutter],
            around: None,
        },
        &v
    ));
    // The bot slowed itself: snared.
    let mut slowed = me;
    slowed.auras = Auras::from_list(&[aura(cutter, slow)]).unwrap();
    let fighters = [slowed, enemy];
    assert!(check(Condition::Snared, &view(&fighters, Some(1))));
    // How long control has held comes from the bot's memory.
    let mut v = view(&fighters, Some(1));
    v.lost_control_ticks = Some(19);
    assert!(!check(Condition::LostControlFor { ticks: 20 }, &v));
    v.lost_control_ticks = Some(20);
    assert!(check(Condition::LostControlFor { ticks: 20 }, &v));
}

/// The summon conditions, on the melee fixture's Test Ghoul: how many living
/// ones the bot has, and whether one stands beside the rule's target;
/// another owner's and a dead one do not count.
#[test]
fn summon_conditions_count_the_bots_own_living_units() {
    let ghoul = SummonId::named("test_ghoul").unwrap();
    let rising = |owner: usize, x: i32, z: i32| {
        Combatant::summoned(ghoul, owner, Class::TestMelee, (Position { x, z }, 0), 0)
    };
    let me = Combatant::of_class(Class::TestMelee, Position { x: 0, z: 0 }, 0);
    let enemy = gladiator(0, -10_000);
    let mut dead = rising(0, 0, -10_500);
    dead.health = 0;
    // One beside the bot, an enemy's beside the target, a dead one
    // beside the target.
    let fighters = [
        me.clone(),
        enemy.clone(),
        rising(0, 0, -1_000),
        rising(1, 0, -9_000),
        dead,
    ];
    let v = view(&fighters, Some(1));
    let check = |condition: Condition, v: &View<'_>| holds(&condition, v, None, Some(1));
    let at_least = |count| Condition::SummonsAtLeast { kind: ghoul, count };
    let near = |within_mm| Condition::SummonNearTarget {
        kind: ghoul,
        within_mm,
    };
    assert!(check(at_least(1), &v));
    assert!(!check(at_least(2), &v));
    assert!(!check(near(3_000), &v), "only the bot's living Ghouls");
    assert!(check(near(9_000), &v));
    // A second one of its own, living, beside the target.
    let mut fighters = fighters.to_vec();
    fighters.push(rising(0, 2_000, -10_000));
    let v = view(&fighters, Some(1));
    assert!(check(at_least(2), &v));
    assert!(check(near(2_000), &v));
    assert!(!check(near(1_999), &v));
    // Without a target, nothing is beside it.
    assert!(!holds(&near(9_000), &v, None, None));
    // The file form resolves.
    let shade = SummonId::named("umbral_shade").unwrap();
    let rules = nightblade_list(
        "[[rules]]\nability = \"twinfang_cut\"\nwhen = [{ type = \"SummonNearTarget\", unit = \"umbral_shade\", within_mm = 3_000 }, { type = \"SummonsAtLeast\", unit = \"umbral_shade\", count = 1 }]\n",
    );
    assert_eq!(
        rules[0].when,
        vec![
            Condition::SummonNearTarget {
                kind: shade,
                within_mm: 3_000
            },
            Condition::SummonsAtLeast {
                kind: shade,
                count: 1
            }
        ]
    );
}

/// A renewal's rule reads its own `renew`: only the bot's own aura of the
/// ability, and only in its last moments. A rule whose ability renews
/// nothing is refused.
#[test]
fn target_renewable_reads_the_rules_own_renewal() {
    let curse = SpellId::named("soulwither");
    let window = curse.spell().renew.as_ref().unwrap().within_ticks;
    let me = Combatant::of_class(Class::Necromancer, Position { x: 0, z: 0 }, 0);
    let check = |caster: usize, remaining_ticks: u32| {
        let mut enemy = gladiator(0, -10_000);
        enemy.auras = Auras::from_list(&[Aura {
            spell: curse,
            effect: 0,
            caster,
            remaining_ticks,
            amount: 0,
        }])
        .unwrap();
        holds(
            &Condition::TargetRenewable,
            &view(&[me.clone(), enemy], Some(1)),
            Some(curse),
            Some(1),
        )
    };
    assert!(check(0, window));
    assert!(!check(0, window + 1), "too early");
    assert!(!check(2, window), "another's curse");
    assert!(!holds(
        &Condition::TargetRenewable,
        &view(&[me.clone(), gladiator(0, -10_000)], Some(1)),
        Some(curse),
        Some(1),
    ));
    let rule = |ability: &str| {
        format!("[[rules]]\nability = \"{ability}\"\nwhen = [{{ type = \"TargetRenewable\" }}]\n")
    };
    assert_eq!(
        necromancer_list(&rule("soulwither"))[0].when,
        vec![Condition::TargetRenewable]
    );
    let errors = with(Source {
        path: "assets/data/bots/necromancer.toml",
        text: &format!(
            "class = \"necromancer\"\nsearch_arrive_mm = 500\n{}",
            rule("knell")
        ),
    })
    .expect_err("refused");
    assert!(
        errors
            .iter()
            .any(|error| error.contains("`TargetRenewable` needs a rule whose ability has a")),
        "{errors:#?}"
    );
}

/// Rend the Ward's rule reads its own purge: the target must bear a
/// buff it takes (a Magic one here, Wall of Flesh); an undispellable buff
/// (Sealed Phylactery) or none does not count. A rule whose ability
/// does not purge is refused.
#[test]
fn target_purgeable_reads_the_rules_own_purge() {
    use arena_sim::auras::{Aura, Auras};
    let rend = SpellId::named("rend_the_ward");
    let me = Combatant::of_class(Class::Necromancer, Position { x: 0, z: 0 }, 0);
    let mut enemy = Combatant::of_class(Class::Necromancer, Position { x: 0, z: -10_000 }, 0);
    let aura = |key: &str| Aura {
        spell: SpellId::named(key),
        effect: 0,
        caster: 1,
        remaining_ticks: 60,
        amount: 0,
    };
    let check = |fighters: &[Combatant]| {
        holds(
            &Condition::TargetPurgeable,
            &view(fighters, Some(1)),
            Some(rend),
            Some(1),
        )
    };
    assert!(!check(&[me.clone(), enemy.clone()]), "nothing to take");
    enemy.auras = Auras::from_list(&[aura("sealed_phylactery")]).unwrap();
    assert!(!check(&[me.clone(), enemy.clone()]), "undispellable");
    enemy.auras = Auras::from_list(&[aura("wall_of_flesh")]).unwrap();
    assert!(check(&[me.clone(), enemy.clone()]));
    // Resolved from the file form; refused on an ability that purges
    // nothing.
    let rules = necromancer_list(
        "[[rules]]\nability = \"rend_the_ward\"\nwhen = [{ type = \"TargetPurgeable\" }]\n",
    );
    assert_eq!(rules[0].when, vec![Condition::TargetPurgeable]);
    let errors = with(Source {
            path: "assets/data/bots/necromancer.toml",
            text: "class = \"necromancer\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"pallid_bolt\"\nwhen = [{ type = \"TargetPurgeable\" }]\n",
        })
        .expect_err("refused");
    assert!(
        errors
            .iter()
            .any(|error| error.contains("`TargetPurgeable` needs a rule whose ability purges")),
        "{errors:#?}"
    );
}

/// `TargetNotImmune` reads the rule's own ability: Numbroot Dart's
/// slow is refused by Quicksilver Tonic's immunity to roots and slows,
/// so the rule passes (it would fire into it every global cooldown);
/// Mithridate's Poison immunity refuses Toxic Dart's damage but not
/// Numbroot's Nature. A rule whose ability harms nobody is refused.
#[test]
fn target_not_immune_reads_the_rules_own_ability() {
    let me = Combatant::of_class(Class::PlagueDoctor, Position { x: 0, z: 0 }, 0);
    let mut enemy = Combatant::of_class(Class::Gladiator, Position { x: 0, z: -8_000 }, 1);
    let check = |fighters: &[Combatant], key: &str| {
        holds(
            &Condition::TargetNotImmune,
            &view(fighters, Some(1)),
            Some(SpellId::named(key)),
            Some(1),
        )
    };
    let immune = |key: &str| {
        let mut aura = aura_of(key, &|effect| matches!(effect, AuraEffect::Immunity(_)));
        aura.caster = 1;
        aura
    };
    assert!(check(&[me.clone(), enemy.clone()], "numbroot_dart"));
    assert!(check(&[me.clone(), enemy.clone()], "toxic_dart"));
    enemy.auras = Auras::from_list(&[immune("quicksilver_tonic")]).unwrap();
    assert!(
        !check(&[me.clone(), enemy.clone()], "numbroot_dart"),
        "slows"
    );
    assert!(check(&[me.clone(), enemy.clone()], "toxic_dart"), "no slow");
    enemy.auras = Auras::from_list(&[immune("mithridate")]).unwrap();
    assert!(!check(&[me.clone(), enemy.clone()], "toxic_dart"), "Poison");
    assert!(
        check(&[me.clone(), enemy.clone()], "numbroot_dart"),
        "Nature"
    );
    // Moves: an immunity to knockbacks and pulls refuses Broadside's
    // knockback and Chain Haul's pull; one to roots and slows still
    // lets Broadside's knockback through.
    enemy.auras = Auras::from_list(&[immune("test_hollow")]).unwrap();
    assert!(
        !check(&[me.clone(), enemy.clone()], "broadside"),
        "knockback"
    );
    assert!(!check(&[me.clone(), enemy.clone()], "chain_haul"), "pull");
    assert!(check(&[me.clone(), enemy.clone()], "numbroot_dart"));
    enemy.auras = Auras::from_list(&[immune("quicksilver_tonic")]).unwrap();
    assert!(check(&[me.clone(), enemy.clone()], "broadside"));
    // Without a target it never holds.
    assert!(!holds(
        &Condition::TargetNotImmune,
        &view(&[me.clone(), enemy], None),
        Some(SpellId::named("numbroot_dart")),
        None,
    ));
    // The file form resolves; an ability that harms nobody is refused.
    let list = |text: &str| {
        with(Source {
            path: "assets/data/bots/plaguedoctor.toml",
            text: &format!("class = \"plaguedoctor\"\nsearch_arrive_mm = 500\n[[rules]]\n{text}"),
        })
    };
    let data =
        list("ability = \"numbroot_dart\"\nwhen = [{ type = \"TargetNotImmune\" }]\n").unwrap();
    assert_eq!(
        data.rules_for(Class::PlagueDoctor)[0].when,
        vec![Condition::TargetNotImmune]
    );
    let errors = list("ability = \"waxed_coat\"\nwhen = [{ type = \"TargetNotImmune\" }]\n")
        .expect_err("refused");
    assert!(
        errors
            .iter()
            .any(|error| error.contains("`TargetNotImmune` needs a rule whose ability harms")),
        "{errors:#?}"
    );
}

#[test]
fn anchor_conditions_count_the_bots_own_idle_tears() {
    use arena_sim::anchors::{Anchor, Flare};
    let tear = AnchorKind::named("tear").unwrap();
    let placed = |x: i32, z: i32| Anchor {
        kind: tear,
        centre: Position { x, z },
        remaining_ticks: 100,
        flare: None,
    };
    let mut me = Combatant::of_class(Class::Riftcaller, Position { x: 0, z: 0 }, 0);
    let mut flaring = placed(0, -10_000);
    flaring.flare = Some(Flare {
        spell: SpellId::named("seam_collapse"),
        remaining_ticks: 6,
    });
    // One Tear 6 m behind the bot, one flaring on the target.
    me.anchors = vec![placed(0, 6_000), flaring];
    let mut other = Combatant::of_class(Class::Riftcaller, Position { x: 0, z: -20_000 }, 0);
    // An enemy Riftcaller's Tear beside the target counts for nobody.
    other.anchors = vec![placed(0, -10_500)];
    let enemy = gladiator(0, -10_000);
    let fighters = [
        me.clone(),
        enemy.clone(),
        Combatant::of_class(Class::Test, Position { x: 50_000, z: 0 }, 0),
        other,
    ];
    let v = view(&fighters, Some(1));
    let check = |condition: Condition, v: &View<'_>| holds(&condition, v, None, Some(1));
    let at_least = |count| Condition::AnchorsAtLeast { kind: tear, count };
    let below = |count| Condition::AnchorsBelow { kind: tear, count };
    assert!(check(at_least(1), &v));
    assert!(!check(at_least(2), &v), "a flaring Tear is spent");
    assert!(check(below(2), &v));
    assert!(!check(below(1), &v));
    let near_target = |within_mm| Condition::AnchorNearTarget {
        kind: tear,
        within_mm,
    };
    // The idle Tear is 16 m from the target.
    assert!(check(near_target(16_000), &v));
    assert!(!check(near_target(15_000), &v));
    let enemy_near = |within_mm, at_least| Condition::EnemyNearAnchor {
        kind: tear,
        within_mm,
        at_least,
    };
    assert!(!check(enemy_near(5_000, 1), &v));
    // The enemy walks up beside the bot's Tear.
    let mut close = enemy;
    close.position = Position { x: 1_000, z: 6_500 };
    let fighters = [me.clone(), close, fighters[2].clone(), fighters[3].clone()];
    let v = view(&fighters, Some(1));
    assert!(check(enemy_near(5_000, 1), &v));
    assert!(!check(enemy_near(5_000, 2), &v));
    assert!(!check(enemy_near(1_000, 1), &v));
    // With no Tear, none holds.
    let mut bare = me;
    bare.anchors.clear();
    let fighters = [bare, fighters[1].clone()];
    let v = view(&fighters, Some(1));
    assert!(check(below(1), &v));
    assert!(!check(at_least(1), &v));
    assert!(!check(enemy_near(65_000, 1), &v));
    assert!(!check(near_target(65_000), &v));
}

fn tidesinger_list(text: &str) -> Vec<Rule> {
    let data = with(Source {
        path: "assets/data/bots/tidesinger.toml",
        text: &format!("class = \"tidesinger\"\nsearch_arrive_mm = 500\n{text}"),
    })
    .unwrap();
    data.rules_for(Class::Tidesinger).to_vec()
}

/// `OnBeat` reads the bot's beat (the Tidesinger's Call and Response):
/// after a Song spell a Tide spell is on the beat and another Song
/// spell is not, until the window runs out; a cast longer than what is
/// left is not; a rule whose ability cannot keep the beat (off the
/// global cooldown) is refused.
#[test]
fn on_beat_reads_the_bots_beat() {
    use arena_sim::arena::{Arena, ArenaCommand};
    let seats = [Class::Tidesinger, Class::Test];
    let mut arena = Arena::trial(arena_map::colosseum().layout, &seats).unwrap();
    fn v(arena: &Arena) -> View<'_> {
        View {
            actor: 0,
            tick: arena.tick(),
            fighters: arena.fighters(),
            target: Some(1),
            lost_control_ticks: None,
            sight: None,
        }
    }
    let check =
        |key: &str, v: &View<'_>| holds(&Condition::OnBeat, v, Some(SpellId::named(key)), Some(1));
    assert!(!check("saltlash", &v(&arena)), "no beat yet");
    let events = arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: SpellId::named("lilting_rill"),
        target: Some(0),
    }]);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, arena_sim::arena::ArenaEvent::Rejected { .. })),
        "{events:?}"
    );
    assert!(check("saltlash", &v(&arena)));
    assert!(check("mounting_swell", &v(&arena)), "a 2 s cast fits");
    assert!(!check("lilting_rill", &v(&arena)), "the same school");
    let left = arena.fighters()[0].tempo.beat.unwrap().ticks_left;
    for _ in 0..left - SpellId::named("mounting_swell").spell().cast_ticks {
        arena.step(&[]);
    }
    assert!(check("saltlash", &v(&arena)), "an instant still fits");
    assert!(
        !check("mounting_swell", &v(&arena)),
        "the cast would end late"
    );
    for _ in 0..TICKS_PER_SECOND * 3 {
        arena.step(&[]);
    }
    assert!(!check("saltlash", &v(&arena)), "the window ran out");
    let errors = with(Source {
            path: "assets/data/bots/tidesinger.toml",
            text: "class = \"tidesinger\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"drowned_note\"\nwhen = [{ type = \"OnBeat\" }]\n",
        })
        .expect_err("refused");
    assert!(
        errors
            .iter()
            .any(|error| error.contains("`OnBeat` needs a rule whose ability keeps the beat")),
        "{errors:#?}"
    );
}

/// `TargetDrAllows` reads the target's diminishing returns for the
/// rule's own control (Shoalsleep Air's incapacitate): a fresh target
/// takes it whole, a second one within the window at the next step,
/// and past the last step none; another kind's counter does not count.
/// A rule whose ability leaves no control is refused.
#[test]
fn target_dr_allows_reads_the_rules_own_control() {
    use arena_sim::diminishing::{DrEntry, DrKind};
    let me = Combatant::of_class(Class::Tidesinger, Position { x: 0, z: 0 }, 0);
    let mut enemy = Combatant::of_class(Class::Gladiator, Position { x: 0, z: -8_000 }, 1);
    let sleep = SpellId::named("shoalsleep_air");
    let check = |fighters: &[Combatant], at_least_percent: u32| {
        holds(
            &Condition::TargetDrAllows { at_least_percent },
            &view(fighters, Some(1)),
            Some(sleep),
            Some(1),
        )
    };
    let rules = &CombatData::embedded().rules().diminishing_returns;
    let kind = rules.kinds.of(Control::Incapacitate);
    assert!(check(&[me.clone(), enemy.clone()], 100), "fresh");
    let other = DrKind::ALL
        .into_iter()
        .find(|other| *other != kind)
        .unwrap();
    enemy.diminishing.set(
        other,
        DrEntry {
            applications: 1,
            ticks_left: 30,
        },
    );
    assert!(check(&[me.clone(), enemy.clone()], 100), "another kind");
    enemy.diminishing.set(
        kind,
        DrEntry {
            applications: 1,
            ticks_left: 30,
        },
    );
    let second = rules.steps_percent[1];
    assert!(second < 100);
    assert!(!check(&[me.clone(), enemy.clone()], 100));
    assert_eq!(check(&[me.clone(), enemy.clone()], second), second > 0);
    let last = rules.steps_percent.len() as u8;
    enemy.diminishing.set(
        kind,
        DrEntry {
            applications: last,
            ticks_left: 30,
        },
    );
    assert!(!check(&[me.clone(), enemy.clone()], 1), "immune");
    let rules = tidesinger_list(
        "[[rules]]\nability = \"shoalsleep_air\"\nwhen = [{ type = \"TargetDrAllows\", at_least_percent = 50 }]\n",
    );
    assert_eq!(
        rules[0].when,
        vec![Condition::TargetDrAllows {
            at_least_percent: 50
        }]
    );
    let errors = with(Source {
            path: "assets/data/bots/tidesinger.toml",
            text: "class = \"tidesinger\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"saltlash\"\nwhen = [{ type = \"TargetDrAllows\", at_least_percent = 50 }]\n",
        })
        .expect_err("refused");
    assert!(
        errors.iter().any(|error| error
            .contains("`TargetDrAllows` needs a rule whose ability leaves a crowd control")),
        "{errors:#?}"
    );
}

/// The bond conditions read the bot's own Kinbond (the Bloodbinder's
/// Threadwalk rules): `HasBond` and `LacksBond` whether a living ally
/// bears it, `PartnerBeyond` how far that ally stands; a rule of an
/// ability aimed at the bond partner aims at that ally alone, and no
/// `on` but `Ally` fits it.
#[test]
fn bond_conditions_read_the_bots_kinbond() {
    use arena_sim::arena::{Arena, ArenaCommand};
    let seats = [Class::Bloodbinder, Class::Test, Class::Test, Class::Test];
    let mut arena = Arena::trial(arena_map::colosseum().layout, &seats).unwrap();
    fn v(arena: &Arena) -> View<'_> {
        View {
            actor: 0,
            tick: arena.tick(),
            fighters: arena.fighters(),
            target: Some(1),
            lost_control_ticks: None,
            sight: None,
        }
    }
    let check = |condition: Condition, v: &View<'_>| holds(&condition, v, None, Some(1));
    assert!(!check(Condition::HasBond, &v(&arena)));
    assert!(check(Condition::LacksBond, &v(&arena)));
    assert!(!check(Condition::PartnerBeyond { mm: 0 }, &v(&arena)));
    let events = arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: SpellId::named("kinbond"),
        target: Some(2),
    }]);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, arena_sim::arena::ArenaEvent::Rejected { .. })),
        "{events:?}"
    );
    let fighters = arena.fighters();
    let apart = (fighters[0].position.distance_squared(fighters[2].position) as f64).sqrt() as u32;
    assert!(check(Condition::HasBond, &v(&arena)));
    assert!(!check(Condition::LacksBond, &v(&arena)));
    assert!(check(
        Condition::PartnerBeyond { mm: apart - 1 },
        &v(&arena)
    ));
    assert!(!check(
        Condition::PartnerBeyond { mm: apart + 1 },
        &v(&arena)
    ));
    // Threadwalk's rule aims at the partner.
    let rules = with(Source {
            path: "assets/data/bots/bloodbinder.toml",
            text: "class = \"bloodbinder\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"threadwalk\"\n",
        })
        .unwrap()
        .rules_for(Class::Bloodbinder)
        .to_vec();
    assert_eq!(
        choose(&rules, &v(&arena), &mut Rng::new(1)),
        cast("threadwalk", 2)
    );
    let errors = with(Source {
            path: "assets/data/bots/bloodbinder.toml",
            text: "class = \"bloodbinder\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"threadwalk\"\non = \"AnyEnemy\"\n",
        })
        .expect_err("refused");
    assert!(
        errors.iter().any(|error| error.contains("bond partner")),
        "{errors:#?}"
    );
}

/// The Wildkeeper's hound conditions (Phase 3 step c): its order, at
/// the rule's target for Guard and Harry; with no hound standing
/// neither the order nor its absence holds. A class with no companion
/// may not name them.
#[test]
fn companion_order_conditions_read_the_hounds_order() {
    use arena_sim::summons::Order;
    let fighters = |order: Order| {
        [
            wildkeeper(0, 0),
            gladiator(0, -10_000),
            wildkeeper(2_000, 0),
            gladiator(0, -12_000),
            hound_at(1_000, -1_000, order),
        ]
    };
    let check = |condition: Condition, fighters: &[Combatant], subject: Option<usize>| {
        holds(&condition, &view(fighters, Some(1)), None, subject)
    };
    let order = |order| Condition::CompanionOrder(order);
    let not = |order| Condition::CompanionOrderNot(order);
    let harrying = fighters(Order::Attack { target: 1 });
    assert!(check(order(CompanionOrderData::Harry), &harrying, Some(1)));
    assert!(!check(order(CompanionOrderData::Harry), &harrying, Some(3)));
    assert!(check(not(CompanionOrderData::Harry), &harrying, Some(3)));
    assert!(check(not(CompanionOrderData::Heel), &harrying, Some(1)));
    let guarding = fighters(Order::Guard { ally: 2 });
    assert!(check(order(CompanionOrderData::Guard), &guarding, Some(2)));
    assert!(check(not(CompanionOrderData::Guard), &guarding, Some(0)));
    let heeling = fighters(Order::Free);
    assert!(check(order(CompanionOrderData::Heel), &heeling, Some(0)));
    // A dead hound: neither.
    let mut down = fighters(Order::Free);
    down[4].health = 0;
    assert!(!check(order(CompanionOrderData::Heel), &down, Some(0)));
    assert!(!check(not(CompanionOrderData::Heel), &down, Some(0)));
    // The file form resolves; a class with no companion is refused.
    let rules = wildkeeper_list(
        "[[rules]]\nability = \"send_the_hound\"\nwhen = [{ type = \"CompanionOrder\", order = \"Heel\" }, { type = \"CompanionOrderNot\", order = \"Guard\" }]\n",
    );
    assert_eq!(
        rules[0].when,
        vec![
            order(CompanionOrderData::Heel),
            not(CompanionOrderData::Guard)
        ]
    );
    assert_refused(
        "class = \"gladiator\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"broadside\"\nwhen = [{ type = \"CompanionOrder\", order = \"Heel\" }]\n",
        "the `gladiator` class has no companion",
    );
}

/// `NoFreeEnemyWithin`: no enemy player within reach that is free to
/// act (a stunned one, a far one and the bot's ally do not count), so a
/// timed cast is not cut short.
#[test]
fn no_free_enemy_within_ignores_controlled_and_far_enemies() {
    let condition = Condition::NoFreeEnemyWithin { within_mm: 10_000 };
    let check = |fighters: &[Combatant]| holds(&condition, &view(fighters, Some(1)), None, None);
    let near = [wildkeeper(0, 0), gladiator(0, -5_000), wildkeeper(1_000, 0)];
    assert!(!check(&near));
    let mut stunned = near.clone();
    stunned[1].auras = Auras::from_list(&[aura_of("bowl_over", &|effect| {
        matches!(effect, AuraEffect::Control(Control::Stun))
    })])
    .unwrap();
    assert!(check(&stunned));
    let far = [
        wildkeeper(0, 0),
        gladiator(0, -15_000),
        wildkeeper(1_000, 0),
    ];
    assert!(check(&far));
}

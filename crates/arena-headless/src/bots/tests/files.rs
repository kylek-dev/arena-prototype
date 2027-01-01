//! Bot files load, and bad ones are refused.

use super::*;

#[test]
fn the_shipped_bot_files_load() {
    let data = BotData::embedded();
    assert!(!data.rules_for(Class::Gladiator).is_empty());
    assert!(!data.rules_for(Class::PlagueDoctor).is_empty());
    // The test class has its own (the shared kit's), and the melee
    // fixture plays the class it includes.
    assert!(!data.rules_for(Class::Test).is_empty());
    assert_ne!(
        data.rules_for(Class::Test),
        data.rules_for(Class::PlagueDoctor)
    );
    assert_eq!(
        data.rules_for(Class::TestMelee),
        data.rules_for(Class::Test)
    );
    assert!(!data.rules_for(Class::Nightblade).is_empty());
    assert!(!data.rules_for(Class::Sunwarden).is_empty());
    assert!(!data.rules_for(Class::Necromancer).is_empty());
    // Every roster class is playable now (the Wildkeeper, the
    // Bloodbinder and the Tidesinger the last), and each has a list.
    for class in Class::ALL {
        assert!(!data.rules_for(class).is_empty(), "{class:?}");
    }
}

#[test]
fn bot_files_are_validated() {
    let rule =
        |body: &str| format!("class = \"gladiator\"\nsearch_arrive_mm = 500\n[[rules]]\n{body}\n");
    assert_refused(
        &rule("ability = \"no_such_thing\""),
        "unknown ability `no_such_thing`",
    );
    assert_refused(
        &rule("ability = \"quell\""),
        "is not in the `gladiator` kit",
    );
    assert_refused(
        &rule("ability = \"sweeping_cut\"\nwhen = [{ type = \"HealthBelow\", percent = 0 }]"),
        "`percent` is 0, must be 1 to 100",
    );
    assert_refused(
        &rule(
            "ability = \"sweeping_cut\"\nwhen = [{ type = \"TargetHealthAbove\", percent = 100 }]",
        ),
        "`percent` is 100, must be 0 to 99",
    );
    assert_refused(
        &rule("ability = \"sweeping_cut\"\nchance_percent = 0"),
        "`chance_percent` is 0",
    );
    assert_refused(
        &rule(
            "ability = \"sweeping_cut\"\nwhen = [{ type = \"ResourceAtLeast\", resource = \"Momentum\", amount = 101 }]",
        ),
        "must be 1 to Momentum's maximum 100",
    );
    assert_refused(
        &rule(
            "ability = \"sweeping_cut\"\nwhen = [{ type = \"ResourceAtLeast\", resource = \"Mana\", amount = 10 }]",
        ),
        "the `gladiator` class has no Mana",
    );
    assert_refused(
        &rule(
            "ability = \"sweeping_cut\"\nwhen = [{ type = \"TargetWithin\", mm = 3000, range_of = \"headlong\" }]",
        ),
        "exactly one of `mm` and `range_of`",
    );
    assert_refused(
        &rule(
            "ability = \"sweeping_cut\"\nwhen = [{ type = \"LostControlFor\", at_least_ms = 0 }]",
        ),
        "`at_least_ms` must be above 0",
    );
    assert_refused(
        &rule(
            "ability = \"sweeping_cut\"\nwhen = [{ type = \"TargetCasting\", at_least_ms = 90000 }]",
        ),
        "at most 60000",
    );
    assert_refused(
        &rule("ability = \"sweeping_cut\"\nwhen = [{ type = \"ChargesAtLeast\", count = 1 }]"),
        "the ability's 0 charges",
    );
    assert_refused(
        &rule(
            "ability = \"sweeping_cut\"\nwhen = [{ type = \"EnemiesWithin\", within_mm = 4000, at_least = 0 }]",
        ),
        "`at_least` is 0",
    );
    assert_refused(
        &rule("ability = \"sweeping_cut\"\nwhen = [{ type = \"Ready\", ability = \"mend\" }]"),
        "`mend` is not in the `gladiator` kit",
    );
    assert_refused(
        &rule("ability = \"grit\"\non = \"Target\""),
        "does not fit an ability aimed at SelfTarget",
    );
    assert_refused(
        &rule("ability = \"sweeping_cut\"\non = \"Self\""),
        "does not fit an ability aimed at Enemy",
    );
    assert_refused(
        &rule("ability = \"sweeping_cut\"\nwhen = [{ type = \"Sometimes\" }]"),
        "unknown variant `Sometimes`",
    );
    assert_refused(
        &rule("ability = \"sweeping_cut\"\nprority = 3"),
        "unknown field",
    );
    assert_refused(
        "class = \"gladiator\"\nsearch_arrive_mm = 500\nrules = []\n",
        "`rules` is empty",
    );
    assert_refused(
        "class = \"gladiator\"\nsearch_arrive_mm = 0\n[[rules]]\nability = \"sweeping_cut\"\n",
        "`search_arrive_mm` is 0, must be 1 to 65535",
    );
    assert_refused(
        "class = \"gladiator\"\n[[rules]]\nability = \"sweeping_cut\"\n",
        "missing field `search_arrive_mm`",
    );
    assert_refused(
        "class = \"paladin\"\nsearch_arrive_mm = 500\nrules = []\n",
        "unknown class `paladin`",
    );
    // A class nobody may play yet would have no bots ("cannot be played
    // yet"); every roster class is playable since the Wildkeeper, the
    // Bloodbinder and the Tidesinger, so no shipped class shows it.
    // Every playable class needs a list.
    let errors = BotData::from_sources(&BOT_FILES[1..]).expect_err("refused");
    assert!(
        errors
            .iter()
            .any(|error| error.contains("class `gladiator` is playable but has no bot list")),
        "{errors:#?}"
    );
}

#[test]
fn reaction_times_round_to_the_nearest_tick() {
    assert_eq!(ms_to_ticks(667), 20);
    assert_eq!(ms_to_ticks(467), 14);
    assert_eq!(ms_to_ticks(0), 0);
    assert_eq!(ms_to_ticks(1_000), TICKS_PER_SECOND as u32);
}

#[test]
fn summon_conditions_are_validated() {
    let rule = |when: &str| {
        format!(
            "class = \"nightblade\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"twinfang_cut\"\nwhen = [{when}]\n"
        )
    };
    let refused = |text: &str, needle: &str| {
        let errors = with(Source {
            path: "assets/data/bots/nightblade.toml",
            text,
        })
        .expect_err("refused");
        assert!(
            errors.iter().any(|error| error.contains(needle)),
            "no `{needle}` in {errors:#?}"
        );
    };
    refused(
        &rule("{ type = \"SummonsAtLeast\", unit = \"skeleton\", count = 1 }"),
        "unknown unit `skeleton`",
    );
    refused(
        &rule("{ type = \"SummonsAtLeast\", unit = \"umbral_shade\", count = 0 }"),
        "`count` is 0",
    );
    // The cap with every raise is the most there can be.
    let most = {
        let unit = SummonId::named("umbral_shade").unwrap().unit();
        unit.cap + unit.cap_raised_by.iter().map(|(_, add)| add).sum::<u32>()
    };
    refused(
        &rule(&format!(
            "{{ type = \"SummonsAtLeast\", unit = \"umbral_shade\", count = {} }}",
            most + 1
        )),
        &format!("`count` is {}", most + 1),
    );
    refused(
        &rule("{ type = \"SummonNearTarget\", unit = \"umbral_shade\", within_mm = 0 }"),
        "`within_mm` is 0",
    );
    // Another class's unit is not the bot's.
    assert_refused(
        "class = \"gladiator\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"broadside\"\nwhen = [{ type = \"SummonsAtLeast\", unit = \"umbral_shade\", count = 1 }]\n",
        "`umbral_shade` is not a unit of the `gladiator` class",
    );
}

#[test]
fn anchor_conditions_are_validated() {
    let rule = |when: &str| {
        format!(
            "class = \"riftcaller\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"seam_collapse\"\nwhen = [{when}]\n"
        )
    };
    let refused = |text: &str, needle: &str| {
        let errors = with(Source {
            path: "assets/data/bots/riftcaller.toml",
            text,
        })
        .expect_err("refused");
        assert!(
            errors.iter().any(|error| error.contains(needle)),
            "no `{needle}` in {errors:#?}"
        );
    };
    refused(
        &rule("{ type = \"AnchorsAtLeast\", anchor = \"portal\", count = 1 }"),
        "unknown anchor `portal`",
    );
    refused(
        &rule("{ type = \"AnchorsBelow\", anchor = \"tear\", count = 0 }"),
        "`count` is 0",
    );
    // Seamrend's raise is the most there can be.
    let most = AnchorKind::named("tear").unwrap().kit().max_cap();
    refused(
        &rule(&format!(
            "{{ type = \"AnchorsAtLeast\", anchor = \"tear\", count = {} }}",
            most + 1
        )),
        &format!("`count` is {}", most + 1),
    );
    refused(
        &rule("{ type = \"EnemyNearAnchor\", anchor = \"tear\", within_mm = 0 }"),
        "`within_mm` is 0",
    );
    refused(
        &rule("{ type = \"EnemyNearAnchor\", anchor = \"tear\", within_mm = 5_000, at_least = 0 }"),
        "`at_least` is 0",
    );
    refused(
        &rule("{ type = \"AnchorNearTarget\", anchor = \"tear\", within_mm = 0 }"),
        "`within_mm` is 0",
    );
    // The fixture's kind is no Riftcaller's, and no other class's bots
    // read Tears.
    refused(
        &rule("{ type = \"AnchorsAtLeast\", anchor = \"test_tear\", count = 1 }"),
        "`test_tear` is not an anchor of the `riftcaller` class",
    );
    assert_refused(
        "class = \"gladiator\"\nsearch_arrive_mm = 500\n[[rules]]\nability = \"broadside\"\nwhen = [{ type = \"AnchorsAtLeast\", anchor = \"tear\", count = 1 }]\n",
        "`tear` is not an anchor of the `gladiator` class",
    );
    // A good one loads, at least one enemy by default.
    let data = with(Source {
        path: "assets/data/bots/riftcaller.toml",
        text: &rule("{ type = \"EnemyNearAnchor\", anchor = \"tear\", within_mm = 5_000 }"),
    })
    .unwrap();
    assert_eq!(
        data.rules_for(Class::Riftcaller)[0].when,
        vec![Condition::EnemyNearAnchor {
            kind: AnchorKind::named("tear").unwrap(),
            within_mm: 5_000,
            at_least: 1,
        }]
    );
}

fn nightblade_errors(text: &str) -> Vec<String> {
    with(Source {
        path: "assets/data/bots/nightblade.toml",
        text: &format!("class = \"nightblade\"\nsearch_arrive_mm = 500\n{text}"),
    })
    .expect_err("refused")
}

/// Holds, `Ally` and a ground ability on oneself are validated: a rule
/// is an ability or a hold, a hold takes no target or chance, and
/// `Ally` fits only abilities aimed at friends or the ground.
#[test]
fn holds_and_ally_rules_are_validated() {
    let refused = |text: &str, needle: &str| {
        let errors = nightblade_errors(text);
        assert!(
            errors.iter().any(|error| error.contains(needle)),
            "no `{needle}` in {errors:#?}"
        );
    };
    refused(
        "[[rules]]\nability = \"twinfang_cut\"\nhold = true\n",
        "exactly one of `ability` and `hold = true`",
    );
    refused(
        "[[rules]]\nwhen = [{ type = \"InCombat\" }]\n",
        "exactly one of `ability` and `hold = true`",
    );
    refused(
        "[[rules]]\nhold = true\non = \"Target\"\n",
        "a hold takes no `on` or `chance_percent`",
    );
    refused(
        "[[rules]]\nhold = true\nchance_percent = 50\n",
        "a hold takes no `on` or `chance_percent`",
    );
    refused(
        "[[rules]]\nability = \"twinfang_cut\"\non = \"Ally\"\n",
        "does not fit an ability aimed at Enemy",
    );
    refused(
        "[[rules]]\nability = \"shade_pact\"\n",
        "does not fit an ability aimed at FriendlyNotSelf",
    );
    refused(
        "[[rules]]\nhold = true\nwhen = [{ type = \"ChargesAtLeast\", count = 1 }]\n",
        "the ability's 0 charges",
    );
    let rules = nightblade_list(
        "[[rules]]\nhold = true\nwhen = [{ type = \"OutOfCombat\" }]\n\
             [[rules]]\nability = \"shade_pact\"\non = \"Ally\"\n\
             [[rules]]\nability = \"pall_of_night\"\non = \"Self\"\n\
             [[rules]]\nability = \"shadeslip\"\non = \"Ally\"\n",
    );
    assert_eq!(rules[0].ability, None);
    assert_eq!(rules[0].on, On::Me);
    assert_eq!(rules[1].on, On::Ally);
    assert_eq!(rules[2].on, On::Me);
}

/// In and out of combat read the bot's own combat timer; a spender is
/// usable only with its least spend.
#[test]
fn combat_and_least_spends_are_read() {
    let mut me = nightblade(0, 0);
    let fighters = [me.clone(), nightblade(0, -1_500)];
    let v = view(&fighters, Some(1));
    assert!(holds(&Condition::OutOfCombat, &v, None, Some(1)));
    assert!(!holds(&Condition::InCombat, &v, None, Some(1)));
    me.tempo.combat = 30;
    let fighters = [me.clone(), nightblade(0, -1_500)];
    let v = view(&fighters, Some(1));
    assert!(holds(&Condition::InCombat, &v, None, Some(1)));
    assert!(!holds(&Condition::OutOfCombat, &v, None, Some(1)));
    let dread = Resource::from_name("Dread").unwrap();
    let hiltfall = SpellId::named("hiltfall");
    me.set_resource(dread, 39);
    assert!(!usable(&me, hiltfall));
    me.set_resource(dread, 40);
    assert!(usable(&me, hiltfall));
}

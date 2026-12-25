use super::*;
use std::collections::HashSet;

const NOON: u64 = 20_000 * 86_400 + 12 * 3600;

fn facts(standing: Standing, ranked: bool, at: u64) -> Facts {
    Facts {
        ranked,
        standing,
        at,
    }
}

fn nothing_owned(_: &str) -> bool {
    false
}

#[test]
fn the_shipped_catalogue_has_every_rarity_and_unique_ids() {
    let catalogue = Catalogue::shipped();
    let ids: HashSet<&str> = catalogue
        .items
        .iter()
        .map(|item| item.id.as_str())
        .collect();
    assert_eq!(ids.len(), catalogue.items.len());
    for rarity in Rarity::ALL {
        assert!(catalogue.drops(rarity).count() >= 2, "{rarity:?}");
    }
    for item in &catalogue.items {
        assert_eq!(
            item.spell.is_some(),
            item.kind == ItemKind::SpellLook,
            "{}",
            item.id
        );
        assert!(
            !item.name.to_lowercase().contains("pitborn"),
            "a working title"
        );
        // Every title stands before or after the name; nothing else does
        // (ADR 0151).
        assert_eq!(
            item.position.is_some(),
            item.kind == ItemKind::Title,
            "{}",
            item.id
        );
        // Every id travels to other players as an id (protocol 51).
        assert!(arena_protocol::is_item_id(&item.id), "{}", item.id);
    }
    assert_eq!(
        catalogue.item("title-the-steady").unwrap().position,
        Some(TitlePosition::Suffix)
    );
    assert_eq!(
        catalogue.item("title-arena-veteran").unwrap().position,
        Some(TitlePosition::Prefix)
    );
    assert_eq!(
        catalogue
            .item("look-rift-bolt-verdant-flame")
            .unwrap()
            .rarity,
        Rarity::Epic
    );
}

#[test]
fn glows_are_had_by_luck_the_forge_or_the_shop_but_a_legendary_never_bought() {
    let catalogue = Catalogue::shipped();
    let glows: Vec<&Item> = catalogue
        .items
        .iter()
        .filter(|item| item.kind == ItemKind::WeaponGlow)
        .collect();
    assert!(glows.len() >= 4);
    for glow in &glows {
        assert!(glow.id.starts_with("glow-"), "{}", glow.id);
        // Made at the forge for more than a duplicate of it salvages into.
        let made = price(catalogue, &glow.id, Source::Forge).unwrap();
        assert!(made.materials > glow.rarity.salvage(), "{}", glow.id);
        assert_eq!(made.marks + made.glory, 0);
        let sold = price(catalogue, &glow.id, Source::Shop);
        if glow.rarity == Rarity::Legendary {
            assert_eq!(sold, Err(Unavailable::NotSold));
        } else {
            assert_eq!(sold, Ok(Price::default()), "{}", glow.id);
        }
        assert_eq!(
            price(catalogue, &glow.id, Source::Grant),
            Ok(Price::default())
        );
    }
    // One price a rarity (20, 60, 160, 480, 1,600), and rarer costs more.
    let mut costs: Vec<(Rarity, u64)> = glows
        .iter()
        .map(|glow| (glow.rarity, glow.forge.unwrap()))
        .collect();
    costs.sort();
    costs.dedup();
    assert!(
        costs
            .windows(2)
            .all(|pair| pair[0].0 < pair[1].0 && pair[0].1 < pair[1].1),
        "{costs:?}"
    );
    // Each names its painted icon by its own id (ADR 0150), and it is there.
    let icons = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/icons");
    for glow in &glows {
        let icon = glow.icon.as_deref().unwrap_or_default();
        assert_eq!(icon, format!("infusions/{}", glow.id));
        for size in [128, 256] {
            let file = icons.join(format!("{icon}-{size}.webp"));
            assert!(file.is_file(), "{} is missing", file.display());
        }
    }
    // Nothing else is made or sold yet, and nothing unknown is.
    for item in &catalogue.items {
        if item.kind != ItemKind::WeaponGlow {
            assert_eq!(item.forge, None);
            assert!(!item.shop);
        }
        assert!(
            !(item.shop && item.rarity == Rarity::Legendary),
            "{}",
            item.id
        );
    }
    assert_eq!(
        price(catalogue, "glow-nobody-has", Source::Grant),
        Err(Unavailable::Unknown)
    );
}

#[test]
fn a_glow_is_worn_on_a_class_weapon_in_one_hand() {
    use arena_sim::classes::Class;
    assert_eq!(
        weapon_slot("nightblade.main"),
        Some((Class::Nightblade, false))
    );
    assert_eq!(
        weapon_slot("nightblade.off"),
        Some((Class::Nightblade, true))
    );
    for bad in ["nightblade", "nightblade.left", "nobody.main", ".main", ""] {
        assert_eq!(weapon_slot(bad), None, "{bad}");
    }
}

#[test]
fn levels_need_a_little_more_each_time() {
    assert_eq!(
        Level::of(0),
        Level {
            level: 1,
            into: 0,
            needed: 1000
        }
    );
    assert_eq!(Level::of(999).level, 1);
    assert_eq!(
        Level::of(1000),
        Level {
            level: 2,
            into: 0,
            needed: 1100
        }
    );
    assert_eq!(
        Level::of(2100 + 1200 + 50),
        Level {
            level: 4,
            into: 50,
            needed: 1300
        }
    );
}

#[test]
fn a_win_pays_more_and_the_days_first_win_pays_a_bonus() {
    let start = Progress::default();
    let (won, after) = reward(
        facts(Standing::Won, false, NOON),
        &start,
        &nothing_owned,
        1,
        Catalogue::shipped(),
    );
    assert!(won.first_win);
    assert_eq!(won.experience, XP_MATCH + XP_WIN + XP_FIRST_WIN);
    assert_eq!(won.marks, MARKS_MATCH + MARKS_WIN + MARKS_FIRST_WIN);
    assert_eq!((won.glory, won.streak), (0, 1), "unranked: no Glory");
    // The second win that day: no bonus, but a streak.
    let (again, after) = reward(
        facts(Standing::Won, false, NOON + 60),
        &after,
        &nothing_owned,
        2,
        Catalogue::shipped(),
    );
    assert!(!again.first_win);
    assert_eq!(again.experience, XP_MATCH + XP_WIN);
    assert_eq!(again.marks, MARKS_MATCH + MARKS_WIN + MARKS_STREAK_STEP);
    // A loss ends the streak; the next day's first win pays the bonus again.
    let (lost, after) = reward(
        facts(Standing::Lost, false, NOON + 120),
        &after,
        &nothing_owned,
        3,
        Catalogue::shipped(),
    );
    assert_eq!(
        (lost.experience, lost.marks, lost.streak),
        (XP_MATCH, MARKS_MATCH, 0)
    );
    let (drawn, after) = reward(
        facts(Standing::Draw, false, NOON + 180),
        &after,
        &nothing_owned,
        4,
        Catalogue::shipped(),
    );
    assert_eq!(
        (drawn.experience, drawn.marks),
        (XP_MATCH + XP_DRAW, MARKS_MATCH + MARKS_DRAW)
    );
    let (tomorrow, after) = reward(
        facts(Standing::Won, false, NOON + 86_400),
        &after,
        &nothing_owned,
        5,
        Catalogue::shipped(),
    );
    assert!(tomorrow.first_win);
    assert_eq!(
        after.experience,
        [&won, &again, &lost, &drawn, &tomorrow]
            .iter()
            .map(|r| r.experience)
            .sum::<u64>()
    );
}

#[test]
fn the_streak_bonus_stops_growing_at_its_cap() {
    let mut progress = Progress::default();
    let mut bonuses = Vec::new();
    for n in 0..9 {
        let (paid, after) = reward(
            facts(Standing::Won, false, NOON + n),
            &progress,
            &nothing_owned,
            n,
            Catalogue::shipped(),
        );
        let first = if paid.first_win { MARKS_FIRST_WIN } else { 0 };
        bonuses.push(paid.marks - MARKS_MATCH - MARKS_WIN - first);
        progress = after;
    }
    assert_eq!(bonuses, [0, 5, 10, 15, 20, 25, 25, 25, 25]);
    assert_eq!(progress.streak, 9);
}

#[test]
fn glory_is_ranked_only_and_capped_each_week() {
    let mut progress = Progress::default();
    let mut total = 0;
    let mut capped = false;
    for n in 0..40 {
        let (paid, after) = reward(
            facts(Standing::Won, true, NOON + n),
            &progress,
            &nothing_owned,
            n,
            Catalogue::shipped(),
        );
        total += paid.glory;
        capped |= paid.glory_capped;
        progress = after;
    }
    assert_eq!(total, GLORY_WEEKLY_CAP);
    assert!(capped);
    let (lost, _) = reward(
        facts(Standing::Lost, true, NOON),
        &Progress::default(),
        &nothing_owned,
        1,
        Catalogue::shipped(),
    );
    assert_eq!(lost.glory, GLORY_LOSS);
    // A new week starts a new cap.
    let (next_week, after) = reward(
        facts(Standing::Won, true, NOON + 7 * 86_400),
        &progress,
        &nothing_owned,
        99,
        Catalogue::shipped(),
    );
    assert_eq!(next_week.glory, GLORY_WIN);
    assert_eq!(after.glory_this_week, GLORY_WIN);
    assert_eq!(after.glory, GLORY_WEEKLY_CAP + GLORY_WIN);
}

#[test]
fn weeks_start_on_monday() {
    // 5 January 1970 was a Monday; 4 January a Sunday.
    assert_eq!(week_of(4 * 86_400), 1);
    assert_eq!(week_of(4 * 86_400 - 1), 0);
    assert_eq!(week_of(11 * 86_400 - 1), 1);
}

#[test]
fn a_drop_is_a_pure_function_of_the_seed_and_the_luck_so_far() {
    let luck = Progress {
        dry: 2,
        since_epic: 40,
        ..Progress::default()
    };
    for seed in 0..200 {
        let first = reward(
            facts(Standing::Won, false, NOON),
            &luck,
            &nothing_owned,
            seed,
            Catalogue::shipped(),
        );
        let second = reward(
            facts(Standing::Won, false, NOON),
            &luck,
            &nothing_owned,
            seed,
            Catalogue::shipped(),
        );
        assert_eq!(first, second);
    }
}

/// Dyes, banners and spell looks stay in the catalogue for those who own
/// them, and drop again once they can be used (ADR 0198).
#[test]
fn only_what_can_be_used_drops() {
    let catalogue = Catalogue::shipped();
    assert!(catalogue.item("dye-moss").is_some());
    let due = Progress {
        dry: DRY_LIMIT,
        ..Progress::default()
    };
    let mut seen = HashSet::new();
    for seed in 0..5_000 {
        let (paid, _) = reward(
            facts(Standing::Won, false, NOON),
            &due,
            &nothing_owned,
            seed,
            catalogue,
        );
        let drop = paid.drop.expect("a dry run ends in a drop");
        let kind = catalogue.item(&drop.item).unwrap().kind;
        assert!(
            matches!(kind, ItemKind::Title | ItemKind::WeaponGlow),
            "{}",
            drop.item
        );
        seen.insert(drop.rarity);
    }
    assert_eq!(seen.len(), Rarity::ALL.len(), "every rarity still drops");
}

#[test]
fn a_duplicate_is_salvaged_into_materials() {
    let catalogue = Catalogue::shipped();
    let owned = |_: &str| true;
    let dry = Progress {
        dry: DRY_LIMIT,
        ..Progress::default()
    };
    let (paid, after) = reward(
        facts(Standing::Lost, false, NOON),
        &dry,
        &owned,
        7,
        catalogue,
    );
    let drop = paid.drop.expect("a dry run ends in a drop");
    assert!(drop.duplicate);
    assert_eq!(paid.materials, drop.rarity.salvage());
    assert_eq!(after.materials, paid.materials);
    assert_eq!(
        (after.dry, catalogue.item(&drop.item).unwrap().rarity),
        (0, drop.rarity)
    );
}

/// Many matches from the start, as one account playing on: the share of
/// matches that drop and the share of drops at each rarity.
fn play(matches: u64, won: bool) -> (f64, [f64; 5], u32) {
    let mut progress = Progress::default();
    let mut drops = 0u32;
    let mut by_rarity = [0u32; 5];
    let mut longest = 0u32;
    for seed in 0..matches {
        let standing = if won { Standing::Won } else { Standing::Lost };
        let (paid, after) = reward(
            facts(standing, false, NOON),
            &progress,
            &nothing_owned,
            seed.wrapping_mul(0x2545_F491_4F6C_DD1D),
            Catalogue::shipped(),
        );
        if let Some(drop) = paid.drop {
            drops += 1;
            by_rarity[drop.rarity as usize] += 1;
        }
        longest = longest.max(after.since_epic);
        progress = after;
    }
    let share = by_rarity.map(|n| f64::from(n) / f64::from(drops));
    (f64::from(drops) / matches as f64, share, longest)
}

#[test]
fn the_odds_converge_on_the_published_rates() {
    // With no dry runs or rising odds, drops come at the stated chance
    // and rarities split as stated.
    let mut dice = Dice::new(12345);
    let mut die = |bound| dice.below(bound);
    let rolls = 200_000;
    let mut counts = [0u32; 5];
    let mut drops = 0;
    for _ in 0..rolls {
        if let Some(rarity) = roll(false, 0, 0, &mut die) {
            drops += 1;
            counts[rarity as usize] += 1;
        }
    }
    let drop_rate = f64::from(drops) / f64::from(rolls);
    assert!((drop_rate - 0.25).abs() < 0.005, "{drop_rate}");
    let epic_plus = f64::from(counts[3] + counts[4]) / f64::from(drops);
    assert!((epic_plus - 0.04).abs() < 0.004, "{epic_plus}");
    let legendary = f64::from(counts[4]) / f64::from(drops);
    assert!((legendary - 0.005).abs() < 0.0015, "{legendary}");
    let common = f64::from(counts[0]) / f64::from(drops);
    assert!((common - 0.96 * 60.0 / 96.0).abs() < 0.01, "{common}");

    // Played out with the dry-run guarantee and rising odds, more drop and
    // more are epic or better.
    let (losing, shares, _) = play(50_000, false);
    assert!((0.3..0.36).contains(&losing), "{losing}");
    let (winning, _, _) = play(50_000, true);
    assert!(winning > losing);
    assert!(shares[3] + shares[4] > 0.08, "{shares:?}");
}

#[test]
fn an_epic_or_legendary_always_comes_within_the_stated_maximum() {
    assert_eq!(EPIC_AT_MOST, 198);
    // The unluckiest dice possible: never a lucky drop, never an epic
    // unless certain.
    let mut worst = |bound: u32| bound - 1;
    let (mut dry, mut since) = (0, 0);
    for matches in 1..=EPIC_AT_MOST {
        match roll(false, dry, since, &mut worst) {
            Some(rarity) if rarity >= Rarity::Epic => {
                assert!(matches <= EPIC_AT_MOST);
                return;
            }
            Some(_) => {
                dry = 0;
                since += 1;
            }
            None => {
                dry += 1;
                since += 1;
            }
        }
    }
    panic!("no epic within {EPIC_AT_MOST} matches");
}

#[test]
fn played_out_no_account_waits_longer_than_the_maximum() {
    let (_, _, longest) = play(100_000, false);
    assert!(longest < EPIC_AT_MOST, "{longest}");
}

#[test]
fn a_match_of_at_least_fifteen_seconds_pays() {
    use crate::results::{Outcome, Player};
    let player = |seat: u8, account: Option<u64>| Player {
        seat,
        team: seat % 2,
        account,
        handle: None,
        standing: if seat == 0 {
            Standing::Won
        } else {
            Standing::Lost
        },
        left: false,
        joined: true,
        score: Default::default(),
    };
    let ticks = |seconds: u64| seconds * arena_sim::TICKS_PER_SECOND;
    let mut recorded = Recorded {
        match_id: 1,
        kind: Kind::Queue,
        mode: crate::matchmaker::Mode::Duel,
        ranked: false,
        outcome: Outcome::Won { team: 0 },
        ticks: ticks(15),
        ended: NOON,
        players: vec![player(0, Some(7)), player(1, Some(8))],
    };
    let me = recorded.players[0].clone();
    assert_eq!(MIN_SECONDS, 15);
    assert!(rewarded(&recorded, &me));
    recorded.ticks = ticks(15) - 1;
    assert!(
        !rewarded(&recorded, &me),
        "a moment short of 15 s pays nothing"
    );
}

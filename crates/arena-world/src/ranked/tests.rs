use super::*;

/// A deterministic random source for simulations: 0..bound.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self, bound: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % bound
    }
}

fn skill(mu: i64, sigma: i64) -> Skill {
    Skill {
        mu: mu * SCALE,
        sigma: sigma * SCALE,
    }
}

#[test]
fn the_logistic_matches_its_known_values() {
    assert_eq!(logistic(0), MICRO / 2);
    // 1 / (1 + e^-1) = 0.7310586, 1 / (1 + e^-3) = 0.9525741.
    assert!((logistic(MICRO) - 731_059).abs() <= 2);
    assert!((logistic(3 * MICRO) - 952_574).abs() <= 2);
    assert!((logistic(-MICRO) - 268_941).abs() <= 2);
    assert_eq!(logistic(100 * MICRO), MICRO);
    assert!((exp_neg(10 * MICRO) - 45).abs() <= 1, "e^-10 = 0.0000454");
}

#[test]
fn equal_players_move_equally_and_a_draw_between_them_moves_no_mean() {
    let one = [Skill::default()];
    assert_eq!(win_chance(&one, &one), MICRO / 2);
    let won = rate(&one, &one, Standing::Won)[0];
    let lost = rate(&one, &one, Standing::Lost)[0];
    assert!(won.mu > MU && lost.mu < MU);
    assert_eq!(won.mu - MU, MU - lost.mu);
    assert_eq!(won.sigma, lost.sigma);
    assert!(won.sigma < SIGMA, "a result makes the rating surer");
    let drawn = rate(&one, &one, Standing::Draw)[0];
    assert_eq!(drawn.mu, MU);
    // About 60 % of a point per point of uncertainty for a new player: a
    // first win is worth roughly a hundred points of mean.
    assert!(
        (100_000..250_000).contains(&(won.mu - MU)),
        "{}",
        won.mu - MU
    );
}

#[test]
fn an_upset_moves_more_than_an_expected_result() {
    let strong = [skill(1900, 150)];
    let weak = [skill(1400, 150)];
    // 500 points apart, each fairly sure: about three in four.
    assert!((750_000..800_000).contains(&win_chance(&strong, &weak)));
    let expected = rate(&strong, &weak, Standing::Won)[0].mu - strong[0].mu;
    let upset = strong[0].mu - rate(&strong, &weak, Standing::Lost)[0].mu;
    // In proportion to the odds against it (about 3 to 1).
    assert!(expected > 0 && upset > 3 * expected, "{expected} {upset}");
}

#[test]
fn the_less_certain_teammate_moves_more() {
    let team = [skill(1500, 400), skill(1500, 100)];
    let them = [skill(1500, 250), skill(1500, 250)];
    let after = rate(&team, &them, Standing::Won);
    assert!(after[0].mu - team[0].mu > 10 * (after[1].mu - team[1].mu));
}

#[test]
fn uncertainty_grows_back_while_away_but_never_past_a_new_players() {
    let settled = skill(1800, 100);
    assert!(settled.aged(0).sigma > settled.sigma, "the per-match drift");
    assert!(settled.aged(30).sigma > settled.aged(1).sigma);
    assert_eq!(settled.aged(30).mu, settled.mu, "no decay");
    assert_eq!(settled.aged(100_000).sigma, SIGMA);
    assert_eq!(Skill::default().aged(5).sigma, SIGMA);
}

/// Simulated players of known skill: each match's winner is drawn from
/// their true chance. The ratings must order them within a set number of
/// matches.
fn simulate(team_size: usize, matches: usize, seed: u64) -> (Vec<i64>, Vec<Skill>) {
    let players = 12;
    let truth: Vec<i64> = (0..players).map(|i| 1000 + 150 * i as i64).collect();
    let mut rated = vec![Skill::default(); players];
    let mut random = Lcg(seed);
    for _ in 0..matches {
        // Draw 2 × team_size distinct players.
        let mut seats: Vec<usize> = Vec::new();
        while seats.len() < 2 * team_size {
            let pick = random.next(players as u64) as usize;
            if !seats.contains(&pick) {
                seats.push(pick);
            }
        }
        let (a, b) = seats.split_at(team_size);
        let true_skill =
            |seats: &[usize]| -> Vec<Skill> { seats.iter().map(|&i| skill(truth[i], 0)).collect() };
        let chance = win_chance(&true_skill(a), &true_skill(b));
        let a_won = (random.next(MICRO as u64) as i64) < chance;
        let (sa, sb) = if a_won {
            (Standing::Won, Standing::Lost)
        } else {
            (Standing::Lost, Standing::Won)
        };
        let before =
            |seats: &[usize]| -> Vec<Skill> { seats.iter().map(|&i| rated[i].aged(0)).collect() };
        let (ta, tb) = (before(a), before(b));
        for (seat, after) in a.iter().zip(rate(&ta, &tb, sa)) {
            rated[*seat] = after;
        }
        for (seat, after) in b.iter().zip(rate(&tb, &ta, sb)) {
            rated[*seat] = after;
        }
    }
    (truth, rated)
}

/// Pairs of players the ratings put in their true order, of all pairs.
fn ordered_pairs(truth: &[i64], rated: &[Skill]) -> f64 {
    let (mut right, mut all) = (0, 0);
    for i in 0..truth.len() {
        for j in i + 1..truth.len() {
            all += 1;
            if (truth[i] < truth[j]) == (rated[i].mu < rated[j].mu) {
                right += 1;
            }
        }
    }
    f64::from(right) / f64::from(all)
}

#[test]
fn simulated_duelists_are_ranked_in_order_within_40_matches_each() {
    for seed in 1..=5 {
        // 240 matches of 2 players among 12: 40 each on average.
        let (truth, rated) = simulate(1, 240, seed);
        let ordered = ordered_pairs(&truth, &rated);
        assert!(ordered >= 0.9, "seed {seed}: {ordered}");
        // The best and the worst are found.
        let best = (0..12).max_by_key(|&i| rated[i].mu).unwrap();
        let worst = (0..12).min_by_key(|&i| rated[i].mu).unwrap();
        assert!(best >= 10 && worst <= 1, "seed {seed}: {best} {worst}");
    }
}

#[test]
fn simulated_players_in_random_3v3_teams_are_ranked_in_order_within_60_matches_each() {
    for seed in 1..=5 {
        // 120 matches of 6 players among 12: 60 each on average.
        let (truth, rated) = simulate(3, 120, seed);
        let ordered = ordered_pairs(&truth, &rated);
        assert!(ordered >= 0.85, "seed {seed}: {ordered}");
    }
}

#[test]
fn ratings_are_the_same_whole_numbers_every_time() {
    assert_eq!(simulate(2, 100, 9), simulate(2, 100, 9));
}

#[test]
fn tiers_and_divisions() {
    let rank = |points| {
        let r = Rank::of(points);
        (r.tier, r.division)
    };
    assert_eq!(rank(0), (Tier::Rookie, Some(3)));
    assert_eq!(rank(799), (Tier::Rookie, Some(3)));
    assert_eq!(rank(800), (Tier::Rookie, Some(2)));
    assert_eq!(rank(999), (Tier::Rookie, Some(1)));
    assert_eq!(rank(1000), (Tier::Sentinel, Some(3)));
    assert_eq!(rank(1150), (Tier::Sentinel, Some(2)));
    assert_eq!(rank(1299), (Tier::Sentinel, Some(1)));
    assert_eq!(rank(1600), (Tier::Apex, Some(3)));
    assert_eq!(rank(2199), (Tier::Alpha, Some(1)));
    assert_eq!(rank(2200), (Tier::Prime, None));
    assert_eq!(rank(4000), (Tier::Prime, None));
}

#[test]
fn placements_show_nothing_then_place_at_the_target_capped() {
    let firm = skill(1700, 100);
    assert_eq!(firm.target(), 1500);
    for played in 0..PLACEMENTS - 1 {
        assert_eq!(points_after(0, played, firm, Standing::Won), 0);
        assert!(!placed(played + 1));
    }
    assert_eq!(points_after(0, PLACEMENTS - 1, firm, Standing::Won), 1500);
    assert!(placed(PLACEMENTS));
    let star = skill(2600, 100);
    assert_eq!(
        points_after(0, PLACEMENTS - 1, star, Standing::Won),
        PLACEMENT_CAP
    );
    assert_eq!(skill(500, 400).target(), 0, "never below zero");
}

#[test]
fn shown_points_chase_the_hidden_rating() {
    let skill_at = |target: i32| skill(i64::from(target) + 200, 100);
    // In step: a win and a loss are worth the same.
    assert_eq!(points_after(1500, 10, skill_at(1500), Standing::Won), 1520);
    assert_eq!(points_after(1500, 10, skill_at(1500), Standing::Lost), 1480);
    assert_eq!(points_after(1500, 10, skill_at(1500), Standing::Draw), 1500);
    // Below the target: wins give more and losses cost less, but a loss
    // still costs.
    assert_eq!(points_after(1700, 10, skill_at(1800), Standing::Won), 1740);
    assert_eq!(points_after(1700, 10, skill_at(1800), Standing::Lost), 1695);
    assert_eq!(
        points_after(1700, 10, skill_at(2100), Standing::Won),
        1750,
        "at most 50"
    );
    // Above it: the reverse, and a win still gains.
    assert_eq!(points_after(1700, 10, skill_at(1300), Standing::Won), 1705);
    assert_eq!(points_after(1700, 10, skill_at(1300), Standing::Lost), 1650);
    assert_eq!(points_after(10, 10, skill_at(0), Standing::Lost), 0);
    // A draw drifts toward it, a little.
    assert_eq!(points_after(1700, 10, skill_at(2100), Standing::Draw), 1715);
}

#[test]
fn the_search_window_widens_with_waiting() {
    assert_eq!(window(Duration::ZERO), WINDOW_BASE);
    assert_eq!(
        window(Duration::from_secs(10)),
        WINDOW_BASE + 10 * WINDOW_GROWTH
    );
    assert_eq!(window(Duration::from_secs(40)), WINDOW_MAX);
    // After a while anyone in the bracket will do: a gap no window
    // reaches still meets.
    assert_eq!(window(OPEN_AFTER - Duration::from_secs(1)), WINDOW_MAX);
    assert_eq!(window(OPEN_AFTER), i64::MAX);
    assert_eq!(window(Duration::from_secs(3600)), i64::MAX);
}

fn seat(team: u8, standing: Standing, joined: bool, left: bool) -> Seat {
    Seat {
        team,
        skill: Skill::default(),
        standing,
        joined,
        left,
    }
}

#[test]
fn a_ranked_match_rates_every_seat_and_leavers_lose() {
    let seats = [
        seat(0, Standing::Won, true, false),
        seat(1, Standing::Lost, true, false),
        // Won with their team, but gone before the end.
        seat(0, Standing::Won, true, true),
        seat(1, Standing::Lost, true, false),
    ];
    let rated = rate_match(&seats);
    let (winner, standing) = rated[0].unwrap();
    assert!(winner.mu > MU && standing == Standing::Won);
    assert!(rated[1].unwrap().0.mu < MU);
    let (leaver, standing) = rated[2].unwrap();
    assert!(leaver.mu < MU && standing == Standing::Lost);
    assert_eq!(rated[1], rated[3], "the same team, the same rating");
}

#[test]
fn a_seat_never_taken_leaves_everyone_else_alone() {
    let seats = [
        seat(0, Standing::Won, true, false),
        seat(1, Standing::Lost, false, true),
    ];
    let rated = rate_match(&seats);
    assert_eq!(rated[0], None);
    let (no_show, standing) = rated[1].unwrap();
    assert!(no_show.mu < MU && standing == Standing::Lost);
}

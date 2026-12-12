//! Ranked ratings (ADR 0089): the hidden skill estimate behind ranked
//! matchmaking, the points and tiers players see, and the search window.
//!
//! The hidden rating is Weng-Lin's Bayesian approximation (the method
//! behind OpenSkill) with the Bradley-Terry model, for two teams of any
//! size: each player has a mean `mu` and an uncertainty `sigma`, a team is
//! the sum of its players, and a result moves each player by their share
//! of their team's uncertainty. It is worked out in whole numbers
//! (milli-points, and probabilities in millionths), so the same result
//! always gives the same ratings on every machine.
//!
//! Pure: no clocks, I/O or randomness. The door passes in what happened.

use serde::{Deserialize, Serialize};
use std::time::Duration;

use crate::results::Standing;

/// Hidden ratings are kept in thousandths of a point.
pub const SCALE: i64 = 1000;
/// A new player's mean: 1500 points.
pub const MU: i64 = 1500 * SCALE;
/// A new player's uncertainty: 500 points.
pub const SIGMA: i64 = 500 * SCALE;
/// The spread of one match's performance around a player's skill: a
/// player `BETA` better wins about two times in three.
pub const BETA: i64 = 250 * SCALE;
/// Uncertainty added before every match, so a rating never freezes.
pub const TAU: i64 = 5 * SCALE;
/// Uncertainty regained per whole day away (added in quadrature, up to a
/// new player's): ratings never decay, but a returning player's first
/// matches move them faster (ADR 0087, decision 6).
pub const DAILY: i64 = 25 * SCALE;
/// The smallest a match may shrink an uncertainty to, as a fraction of
/// itself (in millionths).
const KAPPA: i64 = 100;
const MICRO: i64 = 1_000_000;

/// Placement matches per bracket per season, before points show.
pub const PLACEMENTS: u32 = 5;
/// The most points placements can give: Apex III.
pub const PLACEMENT_CAP: i32 = 1600;
/// Points for a win (and against a loss) when the shown points match the
/// hidden rating.
pub const WIN_POINTS: i32 = 20;
/// Each match closes this fraction (1 / `CONVERGE`) of the gap between the
/// shown points and the hidden rating.
pub const CONVERGE: i32 = 5;
/// A win always gains, and a loss always costs, at least `MIN_CHANGE` and
/// at most `MAX_CHANGE` points; a draw moves at most `MAX_DRAW`.
pub const MIN_CHANGE: i32 = 5;
pub const MAX_CHANGE: i32 = 50;
pub const MAX_DRAW: i32 = 15;

/// The search window: rating gap allowed between parties at first ...
pub const WINDOW_BASE: i64 = 150;
/// ... widening by this many points a second of waiting ...
pub const WINDOW_GROWTH: i64 = 25;
/// ... up to this ...
pub const WINDOW_MAX: i64 = 1000;
/// ... until a party has waited this long: then anyone in its bracket will
/// do. With few players in a bracket (two accounts testing, a new
/// server), every result pulls the same two players further apart, and
/// without this they would wait longer each time and, past `WINDOW_MAX`,
/// never meet again (2026-12-11).
pub const OPEN_AFTER: Duration = Duration::from_secs(45);
/// A premade party waits this long for another premade of its size before
/// it takes a team of solo players (ADR 0087).
pub const PREMADE_WAIT: Duration = Duration::from_secs(90);

/// A queue lockout after leaving (or never joining) a ranked match.
pub const LEAVER_LOCKOUT: Duration = Duration::from_secs(5 * 60);

/// A hidden rating, in thousandths of a point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skill {
    pub mu: i64,
    pub sigma: i64,
}

impl Default for Skill {
    fn default() -> Self {
        Self {
            mu: MU,
            sigma: SIGMA,
        }
    }
}

impl Skill {
    /// Before a match `days` after the last: the per-match drift and the
    /// uncertainty regained while away, never more than a new player's.
    pub fn aged(self, days: u64) -> Self {
        let days = i128::from(days.min(10_000));
        let variance = sq(self.sigma) + sq(TAU) + sq(DAILY) * days;
        Self {
            mu: self.mu,
            sigma: isqrt(variance.min(sq(SIGMA))),
        }
    }

    /// The rating the shown points chase, in whole points: two
    /// uncertainties below the mean, so it rises as the rating firms up.
    pub fn target(self) -> i32 {
        let points = (self.mu - 2 * self.sigma).div_euclid(SCALE);
        i32::try_from(points.max(0)).unwrap_or(i32::MAX)
    }

    /// The mean in whole points, for matchmaking.
    pub fn points(self) -> i64 {
        self.mu.div_euclid(SCALE)
    }
}

fn sq(value: i64) -> i128 {
    i128::from(value) * i128::from(value)
}

fn isqrt(value: i128) -> i64 {
    i64::try_from(value.max(0).isqrt()).unwrap_or(i64::MAX)
}

/// e^(-y) for `y` ≥ 0, both in millionths.
fn exp_neg(y: i64) -> i64 {
    const LN2: i64 = 693_147;
    if y >= 40 * MICRO {
        return 0;
    }
    let halvings = y / LN2;
    let rest = i128::from(y - halvings * LN2);
    // e^(-rest) for rest < ln 2, by its series at 10^-12.
    const S: i128 = 1_000_000_000_000;
    let r = rest * 1_000_000;
    let (mut term, mut sum) = (S, S);
    for n in 1..=14 {
        term = -term * r / S / n;
        sum += term;
    }
    i64::try_from((sum / 1_000_000) >> halvings).unwrap_or(0)
}

/// The logistic function, 1 / (1 + e^(-x)), with `x` and the result in
/// millionths.
fn logistic(x: i64) -> i64 {
    if x < 0 {
        return MICRO - logistic(-x);
    }
    let e = i128::from(exp_neg(x));
    i64::try_from(i128::from(MICRO) * i128::from(MICRO) / (i128::from(MICRO) + e)).unwrap_or(MICRO)
}

/// The chance, in millionths, that a team of `mine` beats a team of
/// `theirs`.
pub fn win_chance(mine: &[Skill], theirs: &[Skill]) -> i64 {
    let (mu_a, var_a) = team(mine);
    let (mu_b, var_b) = team(theirs);
    let c = isqrt(var_a + var_b + 2 * sq(BETA)).max(1);
    let x = (i128::from(mu_a - mu_b) * i128::from(MICRO) / i128::from(c)) as i64;
    logistic(x)
}

/// A team's summed mean and variance.
fn team(players: &[Skill]) -> (i64, i128) {
    players
        .iter()
        .fold((0, 0), |(mu, var), p| (mu + p.mu, var + sq(p.sigma)))
}

/// `mine`'s ratings after `standing` against `theirs` (each already
/// [`Skill::aged`]). Players keep their order.
pub fn rate(mine: &[Skill], theirs: &[Skill], standing: Standing) -> Vec<Skill> {
    if mine.is_empty() || theirs.is_empty() {
        return mine.to_vec();
    }
    let (_, var_a) = team(mine);
    let (_, var_b) = team(theirs);
    let c_sq = var_a + var_b + 2 * sq(BETA);
    let c = i128::from(isqrt(c_sq).max(1));
    let p = i128::from(win_chance(mine, theirs));
    let score = i128::from(match standing {
        Standing::Won => MICRO,
        Standing::Draw => MICRO / 2,
        Standing::Lost => 0,
    });
    let micro = i128::from(MICRO);
    // Omega: how far the team's mean moves (milli-points), summed over
    // its players; delta: how much its variance shrinks (millionths).
    let omega = var_a * (score - p) / c / micro;
    let gamma = i128::from(isqrt(var_a)) * micro / c;
    let delta = gamma * (var_a * micro / c_sq) / micro * p / micro * (micro - p) / micro;
    mine.iter()
        .map(|player| {
            let share = sq(player.sigma);
            let mu = player.mu + i64::try_from(share * omega / var_a).unwrap_or(0);
            let shrink = (micro - share * delta / var_a).max(i128::from(KAPPA));
            Skill {
                mu,
                sigma: isqrt(share * shrink / micro).max(1),
            }
        })
        .collect()
}

/// One seat of a ranked match, as rating sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seat {
    pub team: u8,
    /// The rating before the match, already [`Skill::aged`]; the default
    /// for a seat without an account.
    pub skill: Skill,
    pub standing: Standing,
    /// Whether anyone took the seat.
    pub joined: bool,
    /// Never joined, or gone before the end.
    pub left: bool,
}

/// What a ranked match does to each seat's rating: its new rating and the
/// result it counts as, or `None` when the match leaves it alone.
///
/// - Leaving, or never joining, counts as a loss (ADR 0087), whatever the
///   team did.
/// - A match in which a seat was never taken says little about anyone
///   else: it leaves everyone else's rating alone.
pub fn rate_match(seats: &[Seat]) -> Vec<Option<(Skill, Standing)>> {
    let empty_seat = seats.iter().any(|seat| !seat.joined);
    seats
        .iter()
        .map(|seat| {
            let standing = if seat.left {
                Standing::Lost
            } else if empty_seat {
                return None;
            } else {
                seat.standing
            };
            let side = |mine: bool| -> Vec<Skill> {
                seats
                    .iter()
                    .filter(|other| (other.team == seat.team) == mine)
                    .map(|other| other.skill)
                    .collect()
            };
            let at = seats
                .iter()
                .filter(|other| other.team == seat.team)
                .position(|other| std::ptr::eq(other, seat))?;
            Some((rate(&side(true), &side(false), standing)[at], standing))
        })
        .collect()
}

/// A tier, lowest first (ADR 0087, decision 7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tier {
    Rookie,
    Sentinel,
    Vanguard,
    Apex,
    Alpha,
    Prime,
}

impl Tier {
    pub const ALL: [Self; 6] = [
        Self::Rookie,
        Self::Sentinel,
        Self::Vanguard,
        Self::Apex,
        Self::Alpha,
        Self::Prime,
    ];

    /// The fewest points in the tier.
    pub fn floor(self) -> i32 {
        match self {
            Self::Rookie => 0,
            Self::Sentinel => 1000,
            Self::Vanguard => 1300,
            Self::Apex => 1600,
            Self::Alpha => 1900,
            Self::Prime => 2200,
        }
    }
}

/// Points in each division; tiers below Prime have three.
pub const DIVISION: i32 = 100;

/// Where `points` stand: a tier and, below Prime, its division (3 the
/// lowest, 1 the highest).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rank {
    pub tier: Tier,
    pub division: Option<u8>,
}

impl Rank {
    pub fn of(points: i32) -> Self {
        let tier = Tier::ALL
            .into_iter()
            .rev()
            .find(|tier| points >= tier.floor())
            .unwrap_or(Tier::Rookie);
        if tier == Tier::Prime {
            return Self {
                tier,
                division: None,
            };
        }
        // Each tier's divisions are its top 300 points; Rookie's lowest
        // division also takes everything below them.
        let next = Tier::ALL[tier as usize + 1].floor();
        let above = (next - 1 - points) / DIVISION;
        Self {
            tier,
            division: Some(1 + above.clamp(0, 2) as u8),
        }
    }
}

/// The shown points after a match, from the points before it, how many
/// ranked matches came before it this season, and the hidden rating after
/// it. Placements show nothing until the last, which places the player at
/// their hidden rating's target (at most [`PLACEMENT_CAP`]); after that,
/// a win gains and a loss costs about [`WIN_POINTS`], plus a pull toward
/// the target.
pub fn points_after(points: i32, played_before: u32, skill: Skill, standing: Standing) -> i32 {
    let played = played_before.saturating_add(1);
    if played < PLACEMENTS {
        return 0;
    }
    let target = skill.target();
    if played == PLACEMENTS {
        return target.min(PLACEMENT_CAP);
    }
    let pull = (target - points) / CONVERGE;
    let change = match standing {
        Standing::Won => (WIN_POINTS + pull).clamp(MIN_CHANGE, MAX_CHANGE),
        Standing::Lost => (pull - WIN_POINTS).clamp(-MAX_CHANGE, -MIN_CHANGE),
        Standing::Draw => pull.clamp(-MAX_DRAW, MAX_DRAW),
    };
    (points + change).max(0)
}

/// Whether placements are done after `played` ranked matches.
pub fn placed(played: u32) -> bool {
    played >= PLACEMENTS
}

/// The rating gap (whole points) ranked matching allows after `waited`.
pub fn window(waited: Duration) -> i64 {
    if waited >= OPEN_AFTER {
        return i64::MAX;
    }
    let seconds = i64::try_from(waited.as_secs()).unwrap_or(i64::MAX);
    WINDOW_BASE
        .saturating_add(seconds.saturating_mul(WINDOW_GROWTH))
        .min(WINDOW_MAX)
}

#[cfg(test)]
mod tests;

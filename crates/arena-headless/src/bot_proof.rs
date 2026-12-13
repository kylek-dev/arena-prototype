//! The bot proof of Phase 3 step c (ADR 0126): bot-vs-bot headless runs of
//! a class against each opponent over a sweep of seeds, each deterministic,
//! that must between them use every ability of the class's kit at least
//! once. A class whose priority list leaves an ability unused fails, naming
//! it; the lowest count says how close the list is to failing.

use std::collections::BTreeMap;

use arena_sim::TICKS_PER_SECOND;
use arena_sim::classes::Class;
use arena_sim::map::Layout;

use crate::runner::{HeadlessConfig, run_matches};

/// Matches per opponent and seed, players per team, round limit and seeds
/// of the proof runs: a fixed scenario, not balance data.
pub const PROOF_MATCHES: usize = 4;
pub const PROOF_TEAM_SIZE: usize = 2;
pub const PROOF_ROUND_TICKS: u64 = 180 * TICKS_PER_SECOND;
pub const PROOF_SEEDS: [u64; 4] = [1, 2, 3, 4];

/// What a proof found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proof {
    pub class: Class,
    /// Each seed and opponent with how often the class (team 0) used each
    /// ability (ability id to count) and how many matches finished.
    pub runs: Vec<Run>,
    /// Abilities of the kit no run used, in kit order.
    pub unused: Vec<&'static str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub seed: u64,
    pub opponent: Class,
    pub uses: BTreeMap<String, u64>,
    pub finished: usize,
    pub state_hash: u64,
}

impl Proof {
    /// Every ability's uses over all runs, in kit order.
    pub fn totals(&self) -> Vec<(&'static str, u64)> {
        arena_sim::spells::class_kit(self.class)
            .spells
            .iter()
            .map(|spell| {
                let key = spell.key();
                let total = self
                    .runs
                    .iter()
                    .map(|run| run.uses.get(key).copied().unwrap_or(0))
                    .sum();
                (key, total)
            })
            .collect()
    }

    /// The least used ability over all runs and its count (the first in
    /// kit order on a tie).
    pub fn lowest(&self) -> Option<(&'static str, u64)> {
        self.totals().into_iter().min_by_key(|&(_, total)| total)
    }

    /// `Err` naming the unused abilities, or a run whose matches did not
    /// all finish, if any.
    pub fn check(&self) -> Result<(), String> {
        if let Some(run) = self.runs.iter().find(|run| run.finished != PROOF_MATCHES) {
            return Err(format!(
                "{} vs {} (seed {}): {} of {PROOF_MATCHES} matches finished",
                self.class.id(),
                run.opponent.id(),
                run.seed,
                run.finished
            ));
        }
        if self.unused.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "{} bots never used: {}",
                self.class.id(),
                self.unused.join(", ")
            ))
        }
    }
}

/// Plays `class` (team 0) against each of `opponents` (team 1) on `layout`
/// for every seed of [`PROOF_SEEDS`], counting team 0's uses only (in a
/// mirror match the other team plays the same class).
pub fn run(layout: &Layout, class: Class, opponents: &[Class]) -> Result<Proof, String> {
    let mut runs = Vec::new();
    for seed in PROOF_SEEDS {
        for &opponent in opponents {
            runs.push(run_one(layout, class, opponent, seed)?);
        }
    }
    let mut proof = Proof {
        class,
        runs,
        unused: Vec::new(),
    };
    proof.unused = proof
        .totals()
        .into_iter()
        .filter(|&(_, total)| total == 0)
        .map(|(key, _)| key)
        .collect();
    Ok(proof)
}

/// One seed's matches of `class` against `opponent`.
pub fn run_one(layout: &Layout, class: Class, opponent: Class, seed: u64) -> Result<Run, String> {
    let config = HeadlessConfig {
        matches: PROOF_MATCHES,
        team_size: PROOF_TEAM_SIZE,
        round_ticks: PROOF_ROUND_TICKS,
        seed,
        map_name: "proof".into(),
        include_per_match: false,
        classes: [class, opponent],
    };
    let report = run_matches(layout, &config)?;
    let [uses, _] = report.ability_uses;
    Ok(Run {
        seed,
        opponent,
        uses,
        finished: report.outcomes.matches_finished as usize,
        state_hash: report.combined_state_hash,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Phase 3 step c's proof for the Gladiator: over the seed sweep,
    /// against itself and the test class, its bots use every ability of
    /// its kit, and each seed plays the same way every time.
    #[test]
    fn gladiator_bots_use_every_ability_of_the_kit() {
        let layout = arena_map::colosseum().layout;
        let opponents = [Class::Gladiator, Class::DEFAULT];
        let proof = run(&layout, Class::Gladiator, &opponents).unwrap();
        assert_eq!(proof.check(), Ok(()), "{:#?}", proof.totals());
        assert!(proof.lowest().is_some_and(|(_, count)| count > 0));
        for run in &proof.runs {
            assert!(
                !run.uses.contains_key("pulse") && !run.uses.contains_key("quell"),
                "only its own kit: {:?}",
                run.uses
            );
            // Each seed is deterministic.
            let again = run_one(&layout, Class::Gladiator, run.opponent, run.seed).unwrap();
            assert_eq!(run, &again);
        }
        // Team 0 alone is counted: in the mirror, a team's uses are not
        // the sum of both.
        let mirror = run_one(&layout, Class::Gladiator, Class::Gladiator, 1).unwrap();
        let report = run_matches(
            &layout,
            &HeadlessConfig {
                matches: PROOF_MATCHES,
                team_size: PROOF_TEAM_SIZE,
                round_ticks: PROOF_ROUND_TICKS,
                seed: 1,
                map_name: "proof".into(),
                include_per_match: false,
                classes: [Class::Gladiator; 2],
            },
        )
        .unwrap();
        assert_eq!(mirror.uses, report.ability_uses[0]);
        assert!(!report.ability_uses[1].is_empty());
    }
}

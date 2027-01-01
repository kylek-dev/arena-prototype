//! The bot proof of Phase 3 step c (ADR 0126): bot-vs-bot headless runs of
//! a class against each opponent, 1v1 and 2v2, over a sweep of seeds, each
//! deterministic, whose runs of each format (team size) must between them
//! use every ability of the class's kit that can apply there at least once
//! (an ability only for a teammate, such as Shade Pact or the Bloodbinder's
//! Crimson Font, in 2v2 alone). A
//! class whose priority list leaves an ability unused fails, naming it and
//! the format; the lowest count per format says how close the list is to
//! failing.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use arena_sim::TICKS_PER_SECOND;
use arena_sim::classes::Class;
use arena_sim::map::Layout;

use crate::runner::{HeadlessConfig, run_matches};

/// Matches per opponent, team size and seed, the team sizes, round limit
/// and seeds of the proof runs: a fixed scenario, not balance data.
pub const PROOF_MATCHES: usize = 4;
pub const PROOF_TEAM_SIZES: [usize; 2] = [1, 2];
pub const PROOF_ROUND_TICKS: u64 = 180 * TICKS_PER_SECOND;
/// Seed 50 is there for the PlagueDoctor's Purging Salts, which its bots use
/// in about one duel of fifty: seeds 1 to 4 meet it only by luck.
pub const PROOF_SEEDS: [u64; 5] = [1, 2, 3, 4, 50];

/// Each class with its own bot list and the opponents its proof plays:
/// for the Gladiator and the Nightblade, itself, the classes proved before
/// it and the default class; from the Sunwarden on, one fixed opponent
/// (the user's decision 2026-12-13: no sweep against every class; balance
/// across classes is Phase 4.2's). The Sunwarden's is the Nightblade, a
/// melee diver with casts to interrupt and a cleansable wound, so every
/// answer in its kit has something to answer. The Necromancer's is the
/// Sunwarden: melee to peel, slow and fear, Ember Mend to interrupt,
/// Hobbling Chain's slow to march out of and Magic shields and buffs for
/// Rend the Ward to take (the Gladiator has none it may purge). The
/// PlagueDoctor's is the Necromancer: casts for Throat Needle and Choke
/// Spores, Magic shields and buffs (Ossuary Mantle, Gravetide, Funeral
/// March) for Lye Wash, Magic roots and Curse slows for Purging Salts and
/// Quicksilver Tonic, damage over time for Mithridate, and Ghouls to root
/// with Resin Bloom, slow in the censer's smoke and carry the strains. The
/// Riftcaller's is the Sunwarden too: a melee that closes in (to throw
/// back onto a Tear, peel and slow), stuns to break, Ember Mend to
/// interrupt and Magic shields for Pare Away; with the default class
/// beside it, because Fold Shut (an execute below 30% health) never fires
/// against the Sunwarden alone: no Riftcaller bot run brings one that low,
/// before or after the caster policy of 2026-12-14. The Bloodbinder's is
/// the Necromancer: casts for Curdle, Ghouls that close to melee for
/// Vertigo Bloom, Congealing Pool and Leaden Veins, curses for Shoulder
/// the Wound to take, and steady damage on both partners for the heals.
/// The Tidesinger's is the Necromancer too: casts for Drowned Note and
/// Saltmouth, Ghouls that close to melee for Spindrift Ring, Sunken Bell
/// and Wavecrest Glide, Magic roots and slows, curses and damage over
/// time for the cleanses, and steady damage on both partners for the
/// heals and Drawn Ashore. The Wildkeeper's is the Necromancer alone
/// (decided 2026-12-14, proposed): a caster with casts to bark at, Ghouls
/// that close in to throw back and howl at, Magic buffs and shields for
/// Gnaw Away, roots and slows to draw out, and stuns and fears to break.
/// Since the Necromancer's redesign (ADR 0231) it has no Ghouls to close in
/// and no roots, so three more classes meet a second or third opponent that
/// does: the Gladiator, the Wildkeeper or the Riftcaller.
pub const PROOFS: [(Class, &[Class]); 9] = [
    (Class::Gladiator, &[Class::Gladiator, Class::DEFAULT]),
    (
        Class::Nightblade,
        &[Class::Nightblade, Class::Gladiator, Class::DEFAULT],
    ),
    (Class::Sunwarden, &[Class::Nightblade]),
    (Class::Necromancer, &[Class::Sunwarden]),
    (
        Class::PlagueDoctor,
        &[Class::Necromancer, Class::Wildkeeper],
    ),
    (Class::Riftcaller, &[Class::Sunwarden, Class::DEFAULT]),
    (
        Class::Wildkeeper,
        &[Class::Necromancer, Class::Gladiator, Class::Riftcaller],
    ),
    (Class::Bloodbinder, &[Class::Necromancer, Class::Gladiator]),
    (Class::Tidesinger, &[Class::Necromancer, Class::Nightblade]),
];

/// What a proof found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proof {
    pub class: Class,
    /// Each seed, opponent and team size with how often the class (team
    /// 0) used each ability (ability id to count) and how many matches
    /// finished.
    pub runs: Vec<Run>,
    /// Each team size with the abilities of the kit that apply there that
    /// no run of that size used, in kit order.
    pub unused: Vec<(usize, &'static str)>,
}

/// Whether `spell` can be used in a match of `team_size` a side: an
/// ability only for a teammate other than the caster needs a team, and a
/// passive ability (Sun Tithe's procs, White Heat's aura) is never cast.
/// An ability paid in health whose area reaches allies alone is for a
/// teammate too: Lifeprice keeps its heals off its caster, and a link
/// needs another bearer (the Bloodbinder's Crimson Font and Communion of
/// Blood), so its bot never spends health on it alone.
pub fn applies(spell: arena_sim::spells::SpellId, team_size: usize) -> bool {
    let def = spell.spell();
    let for_allies_only = def.target == arena_sim::spells::SpellTarget::FriendlyNotSelf
        || (def.health_cost > 0
            && def
                .area
                .as_ref()
                .is_some_and(|area| area.affects == arena_sim::area::Side::Allies));
    def.spell_type != arena_sim::spells::SpellType::Passive && (team_size > 1 || !for_allies_only)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub seed: u64,
    pub opponent: Class,
    pub team_size: usize,
    pub uses: BTreeMap<String, u64>,
    pub finished: usize,
    /// Team 0's wins, team 1's wins and the mean match length in ticks:
    /// information for balance, never judged.
    pub wins: [u64; 2],
    pub mean_ticks: u64,
    pub state_hash: u64,
}

impl Proof {
    /// Every ability's uses over all runs, in kit order.
    pub fn totals(&self) -> Vec<(&'static str, u64)> {
        self.count(None)
    }

    /// The uses over the runs of `team_size` a side of every ability that
    /// applies there, in kit order.
    pub fn totals_in(&self, team_size: usize) -> Vec<(&'static str, u64)> {
        self.count(Some(team_size))
    }

    fn count(&self, team_size: Option<usize>) -> Vec<(&'static str, u64)> {
        arena_sim::spells::class_kit(self.class)
            .spells
            .iter()
            .filter(|&&spell| match team_size {
                Some(size) => applies(spell, size),
                None => spell.spell().spell_type != arena_sim::spells::SpellType::Passive,
            })
            .map(|spell| {
                let key = spell.key();
                let total = self
                    .runs
                    .iter()
                    .filter(|run| team_size.is_none_or(|size| run.team_size == size))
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

    /// The least used ability that applies at `team_size` over its runs.
    pub fn lowest_in(&self, team_size: usize) -> Option<(&'static str, u64)> {
        self.totals_in(team_size)
            .into_iter()
            .min_by_key(|&(_, total)| total)
    }

    /// `Err` naming the unused abilities, or a run whose matches did not
    /// all finish, if any.
    pub fn check(&self) -> Result<(), String> {
        if let Some(run) = self.runs.iter().find(|run| run.finished != PROOF_MATCHES) {
            return Err(format!(
                "{} vs {} {}v{} (seed {}): {} of {PROOF_MATCHES} matches finished",
                self.class.id(),
                run.opponent.id(),
                run.team_size,
                run.team_size,
                run.seed,
                run.finished
            ));
        }
        if self.unused.is_empty() {
            Ok(())
        } else {
            let unused: Vec<String> = self
                .unused
                .iter()
                .map(|(size, key)| format!("{key} ({size}v{size})"))
                .collect();
            Err(format!(
                "{} bots never used: {}",
                self.class.id(),
                unused.join(", ")
            ))
        }
    }
}

/// Plays `class` (team 0) against each of `opponents` (team 1) on `layout`
/// at each of [`PROOF_TEAM_SIZES`] for every seed of [`PROOF_SEEDS`],
/// counting team 0's uses only (in a mirror match the other team plays the
/// same class), each team size on its own.
pub fn run(layout: &Layout, class: Class, opponents: &[Class]) -> Result<Proof, String> {
    let mut work = Vec::new();
    for seed in PROOF_SEEDS {
        for &opponent in opponents {
            for team_size in PROOF_TEAM_SIZES {
                work.push((opponent, team_size, seed));
            }
        }
    }
    let runs = side_by_side(&work, |&(opponent, team_size, seed)| {
        run_one(layout, class, opponent, team_size, seed)
    })
    .into_iter()
    .collect::<Result<_, _>>()?;
    let mut proof = Proof {
        class,
        runs,
        unused: Vec::new(),
    };
    proof.unused = PROOF_TEAM_SIZES
        .iter()
        .flat_map(|&size| {
            proof
                .totals_in(size)
                .into_iter()
                .filter(|&(_, total)| total == 0)
                .map(move |(key, _)| (size, key))
        })
        .collect();
    Ok(proof)
}

/// What `play` makes of each of `work`, in its order, on a thread per
/// processor: a run depends on nothing but its own seed and classes.
pub(crate) fn side_by_side<T: Sync, R: Send>(work: &[T], play: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let mut done: Vec<(usize, R)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads.min(work.len()))
            .map(|_| {
                scope.spawn(|| {
                    let take = || {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        work.get(index).map(|one| (index, play(one)))
                    };
                    std::iter::from_fn(take).collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| {
                worker
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    });
    done.sort_by_key(|&(index, _)| index);
    done.into_iter().map(|(_, result)| result).collect()
}

/// One seed's matches of `class` against `opponent`, `team_size` a side.
pub fn run_one(
    layout: &Layout,
    class: Class,
    opponent: Class,
    team_size: usize,
    seed: u64,
) -> Result<Run, String> {
    let config = HeadlessConfig {
        matches: PROOF_MATCHES,
        team_size,
        round_ticks: PROOF_ROUND_TICKS,
        seed,
        map_name: "proof".into(),
        include_per_match: false,
        classes: [class, opponent],
        ..HeadlessConfig::default()
    };
    let report = run_matches(layout, &config)?;
    let [uses, _] = report.ability_uses;
    Ok(Run {
        seed,
        opponent,
        team_size,
        uses,
        finished: report.outcomes.matches_finished as usize,
        wins: [report.outcomes.team0_wins, report.outcomes.team1_wins],
        mean_ticks: report.duration.mean_ticks.round() as u64,
        state_hash: report.combined_state_hash,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Phase 3 step c's proof for `class`: over the seed sweep against each
    /// of its opponents, its bots use every ability of its kit that applies
    /// in 1v1 there and every one in 2v2, and each seed plays the same way
    /// every time.
    fn proves(class: Class) {
        let layout = arena_map::colosseum().layout;
        let (_, opponents) = PROOFS
            .iter()
            .find(|(proved, _)| *proved == class)
            .expect("a proof for the class");
        let proof = run(&layout, class, opponents).unwrap();
        assert_eq!(proof.check(), Ok(()), "{:#?}", proof.totals());
        for size in PROOF_TEAM_SIZES {
            assert!(
                proof.lowest_in(size).is_some_and(|(_, count)| count > 0),
                "{size}v{size}: {:#?}",
                proof.totals_in(size)
            );
        }
        for run in &proof.runs {
            assert!(
                !run.uses.contains_key("pulse") && !run.uses.contains_key("quell"),
                "only its own kit: {:?}",
                run.uses
            );
        }
        // Each seed is deterministic.
        let again = side_by_side(&proof.runs, |run| {
            run_one(&layout, class, run.opponent, run.team_size, run.seed).unwrap()
        });
        assert_eq!(proof.runs, again);
    }

    #[test]
    fn gladiator_bots_use_every_ability_of_the_kit() {
        proves(Class::Gladiator);
    }

    #[test]
    fn nightblade_bots_use_every_ability_of_the_kit() {
        proves(Class::Nightblade);
    }

    #[test]
    fn sunwarden_bots_use_every_ability_of_the_kit() {
        proves(Class::Sunwarden);
    }

    #[test]
    fn necromancer_bots_use_every_ability_of_the_kit() {
        proves(Class::Necromancer);
    }

    #[test]
    fn plaguedoctor_bots_use_every_ability_of_the_kit() {
        proves(Class::PlagueDoctor);
    }

    #[test]
    fn riftcaller_bots_use_every_ability_of_the_kit() {
        proves(Class::Riftcaller);
    }

    #[test]
    fn bloodbinder_bots_use_every_ability_of_the_kit() {
        proves(Class::Bloodbinder);
    }

    #[test]
    fn tidesinger_bots_use_every_ability_of_the_kit() {
        proves(Class::Tidesinger);
    }

    #[test]
    fn wildkeeper_bots_use_every_ability_of_the_kit() {
        proves(Class::Wildkeeper);
    }

    /// Team 0 alone is counted: in the mirror, a team's uses are not the
    /// sum of both.
    #[test]
    fn only_team_zero_is_counted() {
        let layout = arena_map::colosseum().layout;
        let mirror = run_one(&layout, Class::Gladiator, Class::Gladiator, 2, 1).unwrap();
        let report = run_matches(
            &layout,
            &HeadlessConfig {
                matches: PROOF_MATCHES,
                team_size: 2,
                round_ticks: PROOF_ROUND_TICKS,
                seed: 1,
                map_name: "proof".into(),
                include_per_match: false,
                classes: [Class::Gladiator; 2],
                ..HeadlessConfig::default()
            },
        )
        .unwrap();
        assert_eq!(mirror.uses, report.ability_uses[0]);
        assert!(!report.ability_uses[1].is_empty());
    }

    /// Every class with its own bot list has a proof.
    #[test]
    fn every_class_with_a_list_is_proved() {
        for class in Class::ALL {
            let own = crate::bots::BOT_FILES
                .iter()
                .any(|file| file.path == format!("assets/data/bots/{}.toml", class.id()));
            let proved = PROOFS.iter().any(|(proved, _)| *proved == class);
            // The test class's list is the shared kit's old policy.
            if class != Class::Test {
                assert_eq!(own, proved, "{class:?}");
            }
        }
    }
}

//! The balance batch (plan slice 4.2, a start; docs/BALANCE.md): bot vs
//! bot matches of class pairs, 1v1 and 2v2, over a sweep of seeds, each
//! deterministic, reporting per side what decides a match: wins and time to
//! kill, damage and healing by ability, mitigation (parries, immunity,
//! absorbs, damage-taken reduction), control time, the Veil and ambushes,
//! resource starvation and time in melee. Information for the user, never
//! judged: no number here passes or fails anything.
//!
//! Each matchup plays [`crate::bot_proof`]'s matches (the same match count
//! per seed and round limit), so its wins and lengths are the proof's.

use std::collections::BTreeMap;
use std::fmt::{self, Write as _};
use std::sync::atomic::{AtomicUsize, Ordering};

use arena_sim::TICKS_PER_SECOND;
use arena_sim::arena::{Arena, ArenaEvent, Combatant, RoundResult, Source};
use arena_sim::classes::Class;
use arena_sim::map::Layout;
use arena_sim::spells::{Control, SpellId};
use arena_sim::stats::StatPoints;
use arena_sim::stealth::{is_stealth_aura, is_stealthed};

use crate::bot_proof::{PROOF_MATCHES, PROOF_ROUND_TICKS};
use crate::runner::{HeadlessConfig, MatchObserver, Used, refusals, run_matches_observed};

/// The seeds and team sizes a batch plays unless told otherwise.
pub const DEFAULT_SEEDS: [u64; 4] = [1, 2, 3, 4];
pub const DEFAULT_TEAM_SIZES: [usize; 2] = [1, 2];

/// How close an enemy player must stand for a fighter to count as in melee
/// (2.5 m, a little past the melee reach of 2 m): a measuring stick only.
pub const MELEE_MM: i64 = 2_500;

/// What a batch plays: each pair (team 0's class, team 1's) at each team
/// size for every seed, `matches` matches a seed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BalanceConfig {
    pub pairs: Vec<[Class; 2]>,
    pub team_sizes: Vec<usize>,
    pub seeds: Vec<u64>,
    pub matches: usize,
    pub round_ticks: u64,
    /// Side 0's and side 1's stat points (ADR 0168).
    pub stats: [StatPoints; 2],
    /// Worker threads, each playing whole matchups (0: one per core). The
    /// results never depend on it: each matchup plays alone and they are
    /// reported in `pairs` × `team_sizes` order.
    pub jobs: usize,
}

impl Default for BalanceConfig {
    /// Every pair of playable classes from both sides (mirrors once), 1v1
    /// and 2v2, seeds 1 to 4, the bot proof's matches.
    fn default() -> Self {
        Self {
            pairs: every_pair(&playable(), true),
            team_sizes: DEFAULT_TEAM_SIZES.to_vec(),
            seeds: DEFAULT_SEEDS.to_vec(),
            matches: PROOF_MATCHES,
            round_ticks: PROOF_ROUND_TICKS,
            stats: [StatPoints::NONE; 2],
            jobs: 0,
        }
    }
}

/// Every class offered to players and bots (playable, not a test fixture
/// and not kept for custom matches like the test class, slice 4.1), in
/// roster order.
pub fn playable() -> Vec<Class> {
    let data = arena_sim::data::CombatData::embedded();
    Class::ALL
        .into_iter()
        .filter(|&class| data.is_offered(class))
        .collect()
}

/// Each pair of `classes`, mirrors included once, in list order: the
/// earlier class as team 0 and, with `both_sides`, then as team 1 (so a
/// side bias of the rules or the map cancels out of a class's numbers).
pub fn every_pair(classes: &[Class], both_sides: bool) -> Vec<[Class; 2]> {
    let mut pairs = Vec::new();
    for (index, &first) in classes.iter().enumerate() {
        for &second in &classes[index..] {
            pairs.push([first, second]);
            if both_sides && first != second {
                pairs.push([second, first]);
            }
        }
    }
    pairs
}

/// One pair at one team size over every seed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Matchup {
    pub classes: [String; 2],
    pub team_size: usize,
    pub matches: u64,
    /// Time-limit and mutual draws.
    pub draws: u64,
    /// Every match's length, summed.
    pub ticks: u64,
    /// Team 0's side, then team 1's.
    pub sides: [Side; 2],
    /// The runner's combined state hash of each seed, folded: equal runs
    /// play equal matches.
    pub state_hash: u64,
}

/// What one side did and took, summed over a matchup's matches (divide by
/// [`Matchup::matches`] for a mean).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Side {
    pub wins: u64,
    /// The tick of the side's first damage dealt, summed over the matches
    /// where it dealt any, and how many those were.
    pub first_damage: (u64, u64),
    /// The tick the side first killed an enemy player, summed, and in how
    /// many matches.
    pub first_kill: (u64, u64),
    /// The match length after the side's first damage, summed: what its
    /// "from first damage" DPS divides by.
    pub ticks_after_first_damage: u64,
    pub damage: u64,
    pub healing: u64,
    /// Damage dealt by source (ability key, `key (dot)` for its damage over
    /// time, `swing` for weapon swings): amount and hits.
    pub damage_by: BTreeMap<String, (u64, u64)>,
    pub healing_by: BTreeMap<String, u64>,
    /// Abilities used and accepted.
    pub uses: BTreeMap<String, u64>,
    /// Abilities the rules refused, `ability:Reason`.
    pub refused: BTreeMap<String, u64>,
    /// Damage this side took less through damage-taken auras (estimated
    /// from each hit and its target's damage-taken percent as the tick
    /// began), and absorbed by shields on it.
    pub reduced: u64,
    pub absorbed: u64,
    /// This side's blows the enemy parried, and those into its immunity.
    pub parried: BTreeMap<String, u64>,
    pub immune: BTreeMap<String, u64>,
    /// Ticks this side's players spent under each control, in
    /// [`Control::ALL`] order.
    pub controlled: [u64; 6],
    /// Ticks this side's players spent under any hard control (stun,
    /// incapacitate, fear: [`Control::loses_control`]) and under any other
    /// (silence, root, disarm), each tick counted once however many
    /// controls overlap.
    pub hard_controlled: u64,
    pub other_controlled: u64,
    /// Ticks this side's players spent in the Veil (any stealth), how often
    /// they drew it, and the ambushes (a hostile ability breaking it) with
    /// the damage those dealt that tick.
    pub veil_ticks: u64,
    pub veil_draws: u64,
    pub ambushes: u64,
    pub ambush_damage: u64,
    /// Ticks this side's players spent in combat, and of those within
    /// [`MELEE_MM`] of an enemy player.
    pub combat_ticks: u64,
    pub melee_ticks: u64,
    /// In-combat ticks by how much of its first resource the player held.
    pub first_resource: BTreeMap<u32, u64>,
}

impl Side {
    /// Ticks its players spent under hard control, or unless `hard` under
    /// the others, overlaps counted once.
    pub const fn control_ticks(&self, hard: bool) -> u64 {
        if hard {
            self.hard_controlled
        } else {
            self.other_controlled
        }
    }
}

/// Plays `config`: each pair at each team size, spread over
/// [`BalanceConfig::jobs`] threads, returned in `pairs` × `team_sizes`
/// order whatever the thread count.
pub fn run(layout: &Layout, config: &BalanceConfig) -> Result<Vec<Matchup>, String> {
    let work: Vec<([Class; 2], usize)> = config
        .pairs
        .iter()
        .flat_map(|&classes| config.team_sizes.iter().map(move |&size| (classes, size)))
        .collect();
    let jobs = match config.jobs {
        0 => std::thread::available_parallelism().map_or(1, usize::from),
        jobs => jobs,
    }
    .min(work.len());
    if jobs <= 1 {
        return work
            .iter()
            .map(|&(classes, size)| run_matchup(layout, config, classes, size))
            .collect();
    }
    let next = AtomicUsize::new(0);
    let mut slots: Vec<Option<Result<Matchup, String>>> = work.iter().map(|_| None).collect();
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..jobs)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        let Some(&(classes, size)) = work.get(index) else {
                            break done;
                        };
                        done.push((index, run_matchup(layout, config, classes, size)));
                    }
                })
            })
            .collect();
        // Join every worker before reporting a panic.
        let joined: Vec<_> = workers.into_iter().map(|worker| worker.join()).collect();
        let mut panicked = false;
        for result in joined {
            match result {
                Ok(done) => {
                    for (index, result) in done {
                        slots[index] = Some(result);
                    }
                }
                Err(_) => panicked = true,
            }
        }
        if panicked {
            Err("a balance worker thread panicked".to_owned())
        } else {
            Ok(())
        }
    })?;
    slots
        .into_iter()
        .map(|slot| slot.unwrap_or_else(|| Err("a matchup was not played".to_owned())))
        .collect()
}

/// One pair at one team size over every seed of `config`.
pub fn run_matchup(
    layout: &Layout,
    config: &BalanceConfig,
    classes: [Class; 2],
    team_size: usize,
) -> Result<Matchup, String> {
    let mut watch = Watch {
        matchup: Matchup {
            classes: classes.map(|class| class.id().to_owned()),
            team_size,
            ..Matchup::default()
        },
        ..Watch::default()
    };
    for &seed in &config.seeds {
        let report = run_matches_observed(
            layout,
            &HeadlessConfig {
                matches: config.matches,
                team_size,
                round_ticks: config.round_ticks,
                seed,
                map_name: "balance".into(),
                include_per_match: false,
                classes,
                stats: config.stats,
            },
            &mut watch,
        )?;
        let hash = &mut watch.matchup.state_hash;
        *hash = hash.rotate_left(7) ^ report.combined_state_hash;
    }
    Ok(watch.matchup)
}

/// The observer: the running totals and what this match has seen so far.
#[derive(Default)]
struct Watch {
    matchup: Matchup,
    first_damage: [Option<u64>; 2],
    first_kill: [Option<u64>; 2],
    /// Each fighter as the tick began: stealthed, and its damage-taken
    /// percent.
    stealthed: Vec<bool>,
    taken_percent: Vec<i32>,
}

impl MatchObserver for Watch {
    fn start(&mut self, _arena: &Arena) {
        self.first_damage = [None; 2];
        self.first_kill = [None; 2];
    }

    fn before(&mut self, arena: &Arena, _used: &[Used]) {
        let fighters = arena.fighters();
        self.stealthed = fighters.iter().map(|f| is_stealthed(&f.auras)).collect();
        self.taken_percent = fighters
            .iter()
            .map(|f| f.auras.damage_taken_percent())
            .collect();
        for (actor, fighter) in fighters.iter().enumerate() {
            if fighter.unit.is_some() || fighter.health == 0 {
                continue;
            }
            let side = &mut self.matchup.sides[actor % 2];
            let (mut hard, mut other) = (false, false);
            for (slot, control) in Control::ALL.into_iter().enumerate() {
                if fighter.auras.controls().has(control) {
                    side.controlled[slot] += 1;
                    if control.loses_control() {
                        hard = true;
                    } else {
                        other = true;
                    }
                }
            }
            side.hard_controlled += u64::from(hard);
            side.other_controlled += u64::from(other);
            if self.stealthed[actor] {
                side.veil_ticks += 1;
            }
            if fighter.tempo.in_combat() {
                side.combat_ticks += 1;
                if enemy_within(fighters, actor, MELEE_MM) {
                    side.melee_ticks += 1;
                }
                let held = fighter.resources.as_slice().first().copied().unwrap_or(0);
                *side.first_resource.entry(held).or_default() += 1;
            }
        }
    }

    fn after(&mut self, arena: &Arena, used: &[Used], events: &[ArenaEvent]) {
        let tick = arena.tick();
        let fighters = arena.fighters();
        for one in used {
            let side = &mut self.matchup.sides[one.actor % 2];
            let refused = refusals(one, events);
            if refused.is_empty() {
                *side.uses.entry(one.spell.key().to_owned()).or_default() += 1;
            }
            for reason in refused {
                *side
                    .refused
                    .entry(format!("{}:{reason:?}", one.spell.key()))
                    .or_default() += 1;
            }
            // An ambush: an accepted hostile ability that broke the
            // caster's stealth.
            let def = one.spell.spell();
            if self.stealthed.get(one.actor).copied().unwrap_or(false)
                && def.is_hostile_at(true)
                && !def.keeps_stealth
                && fighters
                    .get(one.actor)
                    .is_some_and(|fighter| !is_stealthed(&fighter.auras))
                && refusals(one, events).is_empty()
            {
                side.ambushes += 1;
                side.ambush_damage += events
                    .iter()
                    .filter_map(|event| match *event {
                        ArenaEvent::Hit {
                            actor,
                            damage,
                            source: Source::Spell(spell),
                            ..
                        } if actor == one.actor && spell == one.spell => Some(u64::from(damage)),
                        _ => None,
                    })
                    .sum::<u64>();
            }
        }
        for event in events {
            match *event {
                ArenaEvent::Hit {
                    actor,
                    target,
                    damage,
                    source,
                    ..
                } if actor % 2 != target % 2 => {
                    let team = actor % 2;
                    let side = &mut self.matchup.sides[team];
                    side.damage += u64::from(damage);
                    let entry = side.damage_by.entry(source_key(source)).or_default();
                    entry.0 += u64::from(damage);
                    entry.1 += 1;
                    if damage > 0 && self.first_damage[team].is_none() {
                        self.first_damage[team] = Some(tick);
                    }
                    let percent = self.taken_percent.get(target).copied().unwrap_or(0);
                    if percent < 0 && percent > -100 {
                        let before = u64::from(damage) * 100 / (100 + percent) as u64;
                        self.matchup.sides[target % 2].reduced += before - u64::from(damage);
                    }
                }
                ArenaEvent::Healed {
                    actor,
                    amount,
                    source,
                    ..
                } => {
                    let side = &mut self.matchup.sides[actor % 2];
                    side.healing += u64::from(amount);
                    *side.healing_by.entry(source_key(source)).or_default() += u64::from(amount);
                }
                ArenaEvent::Absorbed { target, amount, .. } => {
                    self.matchup.sides[target % 2].absorbed += u64::from(amount);
                }
                ArenaEvent::Parried { actor, source, .. } => {
                    *self.matchup.sides[actor % 2]
                        .parried
                        .entry(source_key(source))
                        .or_default() += 1;
                }
                ArenaEvent::Immune {
                    actor,
                    target,
                    source,
                } if actor % 2 != target % 2 => {
                    *self.matchup.sides[actor % 2]
                        .immune
                        .entry(source_key(source))
                        .or_default() += 1;
                }
                ArenaEvent::AuraApplied {
                    actor,
                    target,
                    spell,
                    effect,
                    ..
                } if actor == target && is_stealth_aura(spell, effect) => {
                    self.matchup.sides[actor % 2].veil_draws += 1;
                }
                ArenaEvent::Died { actor, .. }
                    if fighters.get(actor).is_some_and(|f| f.unit.is_none()) =>
                {
                    let killers = 1 - actor % 2;
                    if self.first_kill[killers].is_none() {
                        self.first_kill[killers] = Some(tick);
                    }
                }
                _ => {}
            }
        }
    }

    fn finish(&mut self, arena: &Arena) {
        let ticks = arena.tick();
        let matchup = &mut self.matchup;
        matchup.matches += 1;
        matchup.ticks += ticks;
        match arena.result() {
            Some(RoundResult::Won { team }) => matchup.sides[team % 2].wins += 1,
            _ => matchup.draws += 1,
        }
        for team in 0..2 {
            let side = &mut matchup.sides[team];
            if let Some(at) = self.first_damage[team] {
                side.first_damage.0 += at;
                side.first_damage.1 += 1;
                side.ticks_after_first_damage += ticks.saturating_sub(at);
            }
            if let Some(at) = self.first_kill[team] {
                side.first_kill.0 += at;
                side.first_kill.1 += 1;
            }
        }
    }
}

/// Whether an enemy player of `actor` stands within `mm` of it.
fn enemy_within(fighters: &[Combatant], actor: usize, mm: i64) -> bool {
    let me = &fighters[actor];
    fighters.iter().enumerate().any(|(other, fighter)| {
        other % 2 != actor % 2
            && fighter.unit.is_none()
            && fighter.health > 0
            && fighter.position.distance_squared(me.position) <= mm * mm
    })
}

/// A source's name in the report.
pub fn source_key(source: Source) -> String {
    match source {
        Source::Spell(spell) => spell.key().to_owned(),
        Source::Periodic(spell) => format!("{} (dot)", spell.key()),
        Source::AutoAttack => "swing".to_owned(),
        Source::Environment => "environment".to_owned(),
    }
}

fn seconds(ticks: f64) -> f64 {
    ticks / TICKS_PER_SECOND as f64
}

fn ratio(value: f64, by: f64) -> f64 {
    if by > 0.0 { value / by } else { 0.0 }
}

impl Matchup {
    /// The mean match length in seconds.
    pub fn mean_seconds(&self) -> f64 {
        seconds(ratio(self.ticks as f64, self.matches as f64))
    }

    /// A side's damage per player per second over whole matches.
    pub fn dps(&self, team: usize) -> f64 {
        ratio(
            self.sides[team].damage as f64,
            seconds((self.ticks * self.team_size as u64) as f64),
        )
    }

    /// A side's healing per player per second over whole matches.
    pub fn hps(&self, team: usize) -> f64 {
        ratio(
            self.sides[team].healing as f64,
            seconds((self.ticks * self.team_size as u64) as f64),
        )
    }

    /// Seconds a side's player spent under control a match: the controls
    /// that take it out of its player's hands (stun, incapacitate, fear)
    /// when `hard`, else the others (silence, root, disarm).
    pub fn controlled_seconds(&self, team: usize, hard: bool) -> f64 {
        ratio(
            seconds(self.sides[team].control_ticks(hard) as f64),
            (self.matches * self.team_size as u64) as f64,
        )
    }

    /// A side's damage per player per second from its first damage on.
    pub fn dps_engaged(&self, team: usize) -> f64 {
        let side = &self.sides[team];
        ratio(
            side.damage as f64,
            seconds((side.ticks_after_first_damage * self.team_size as u64) as f64),
        )
    }

    /// When a side first killed an enemy player, mean seconds, if ever.
    pub fn first_kill_seconds(&self, team: usize) -> Option<f64> {
        let (sum, count) = self.sides[team].first_kill;
        (count > 0).then(|| seconds(sum as f64 / count as f64))
    }

    /// The format, `1v1` or `2v2`.
    pub fn format(&self) -> String {
        format!("{0}v{0}", self.team_size)
    }

    /// The share of a side's in-combat ticks with less of its first
    /// resource than `cost`.
    pub fn starved(&self, team: usize, cost: u32) -> f64 {
        let side = &self.sides[team];
        let below: u64 = side.first_resource.range(..cost).map(|(_, n)| n).sum();
        ratio(below as f64, side.combat_ticks as f64)
    }
}

/// The cost in its class's first resource of the ability a side used most
/// among those that cost it, with that ability: what "starved" measures
/// against.
pub fn main_spender(class: Class, side: &Side) -> Option<(SpellId, u32)> {
    let kit = arena_sim::spells::class_kit(class);
    let first = kit.resources.first()?.resource;
    side.uses
        .iter()
        .filter_map(|(key, &count)| {
            let spell = SpellId::from_key(key)?;
            let cost = spell
                .spell()
                .resource_costs
                .iter()
                .find(|cost| cost.resource == first && cost.amount > 0)?
                .amount;
            Some((count, spell, cost))
        })
        .max_by_key(|&(count, spell, _)| (count, std::cmp::Reverse(spell.index())))
        .map(|(_, spell, cost)| (spell, cost))
}

/// The summary table: one row per matchup.
pub fn summary(matchups: &[Matchup]) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{:<28} {:<4} {:>5} {:>7} {:>5} {:>6} {:>8} {:>8} {:>6} {:>6} {:>9} {:>9}",
        "matchup (A vs B)",
        "fmt",
        "games",
        "A-B",
        "draws",
        "len s",
        "A kill s",
        "B kill s",
        "A DPS",
        "B DPS",
        "A heal/m",
        "B heal/m"
    );
    for m in matchups {
        let kill = |team| {
            m.first_kill_seconds(team)
                .map_or_else(|| "-".to_owned(), |s| format!("{s:.1}"))
        };
        let per = |value: u64| ratio(value as f64, m.matches as f64);
        let _ = writeln!(
            out,
            "{:<28} {:<4} {:>5} {:>7} {:>5} {:>6.1} {:>8} {:>8} {:>6.0} {:>6.0} {:>9.0} {:>9.0}",
            format!("{} vs {}", m.classes[0], m.classes[1]),
            m.format(),
            m.matches,
            format!("{}-{}", m.sides[0].wins, m.sides[1].wins),
            m.draws,
            m.mean_seconds(),
            kill(0),
            kill(1),
            m.dps(0),
            m.dps(1),
            per(m.sides[0].healing),
            per(m.sides[1].healing),
        );
    }
    out
}

/// The detail of every side of `matchup`, per match.
pub struct Detail<'a>(pub &'a Matchup);

impl fmt::Display for Detail<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let m = self.0;
        let n = m.matches.max(1) as f64;
        let players = (m.matches * m.team_size as u64).max(1) as f64;
        writeln!(
            f,
            "== {} vs {}  {}  ({} matches, mean {:.1} s, {} draws)",
            m.classes[0],
            m.classes[1],
            m.format(),
            m.matches,
            m.mean_seconds(),
            m.draws
        )?;
        for (team, side) in m.sides.iter().enumerate() {
            let class = Class::from_id(&m.classes[team]).unwrap_or(Class::DEFAULT);
            let first_damage = ratio(side.first_damage.0 as f64, side.first_damage.1 as f64);
            writeln!(
                f,
                "-- side {team} {}: wins {}/{}; first damage @{:.1} s; first kill @{} (n={})",
                m.classes[team],
                side.wins,
                m.matches,
                seconds(first_damage),
                m.first_kill_seconds(team)
                    .map_or_else(|| "-".to_owned(), |s| format!("{s:.1} s")),
                side.first_kill.1,
            )?;
            writeln!(
                f,
                "   damage/match {:.0}; DPS a player {:.0} (whole match), {:.0} (from first damage); healing/match {:.0}",
                side.damage as f64 / n,
                m.dps(team),
                m.dps_engaged(team),
                side.healing as f64 / n
            )?;
            let mut by: Vec<_> = side.damage_by.iter().collect();
            by.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.0.cmp(b.0)));
            let list: Vec<String> = by
                .iter()
                .map(|(key, (amount, hits))| {
                    format!(
                        "{key} {:.0} ({:.1} hits, {:.0}%)",
                        *amount as f64 / n,
                        *hits as f64 / n,
                        ratio(*amount as f64 * 100.0, side.damage as f64)
                    )
                })
                .collect();
            writeln!(f, "   damage by source/match: {}", list.join("; "))?;
            writeln!(
                f,
                "   healing by source/match: {}",
                per_match(&side.healing_by, n, 0)
            )?;
            writeln!(f, "   uses/match: {}", per_match(&side.uses, n, 1))?;
            let mut refused: Vec<_> = side.refused.iter().collect();
            refused.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
            let refused: BTreeMap<String, u64> = refused
                .into_iter()
                .take(5)
                .map(|(key, count)| (key.clone(), *count))
                .collect();
            writeln!(f, "   most refused/match: {}", per_match(&refused, n, 1))?;
            writeln!(
                f,
                "   mitigation taken/match: damage-taken reduction ~{:.0}, absorbed {:.0}",
                side.reduced as f64 / n,
                side.absorbed as f64 / n
            )?;
            writeln!(
                f,
                "   its blows parried/match: {}; into immunity/match: {}",
                per_match(&side.parried, n, 1),
                per_match(&side.immune, n, 1)
            )?;
            let controls: Vec<String> = Control::ALL
                .into_iter()
                .zip(side.controlled)
                .filter(|&(_, ticks)| ticks > 0)
                .map(|(control, ticks)| {
                    format!("{control:?} {:.1} s", seconds(ticks as f64 / players))
                })
                .collect();
            writeln!(
                f,
                "   controlled a player/match: {}",
                or_none(controls.join(", "))
            )?;
            writeln!(
                f,
                "   Veil {:.1} s a player/match, drawn {:.1}/match, ambushes {:.2}/match ({:.0} damage)",
                seconds(side.veil_ticks as f64 / players),
                side.veil_draws as f64 / n,
                side.ambushes as f64 / n,
                side.ambush_damage as f64 / n
            )?;
            let first = arena_sim::spells::class_kit(class)
                .resources
                .first()
                .map(|kit| kit.resource);
            let starved = match (first, main_spender(class, side)) {
                (Some(resource), Some((spell, cost))) => format!(
                    "starved (under the {cost} {resource:?} of {}, its most used spender) {:.0}% of combat",
                    spell.key(),
                    m.starved(team, cost) * 100.0
                ),
                _ => "starved -".to_owned(),
            };
            writeln!(
                f,
                "   in combat {:.1} s a player/match; {starved}; within {:.1} m of an enemy {:.0}% of combat",
                seconds(side.combat_ticks as f64 / players),
                MELEE_MM as f64 / 1_000.0,
                ratio(side.melee_ticks as f64 * 100.0, side.combat_ticks as f64)
            )?;
        }
        Ok(())
    }
}

fn per_match(counts: &BTreeMap<String, u64>, n: f64, decimals: usize) -> String {
    or_none(
        counts
            .iter()
            .map(|(key, value)| format!("{key} {:.*}", decimals, *value as f64 / n))
            .collect::<Vec<_>>()
            .join(", "),
    )
}

fn or_none(text: String) -> String {
    if text.is_empty() {
        "-".to_owned()
    } else {
        text
    }
}

/// Parses a seed list: `1-4`, `1,2,7` or a mix (`1-3,9`).
pub fn parse_seeds(text: &str) -> Result<Vec<u64>, String> {
    let mut seeds = Vec::new();
    for part in text.split(',') {
        let number = |raw: &str| {
            raw.trim()
                .parse::<u64>()
                .map_err(|_| format!("invalid seed {raw:?} in {text:?}"))
        };
        match part.split_once('-') {
            Some((from, to)) => {
                let (from, to) = (number(from)?, number(to)?);
                if from > to || to - from >= 1_000 {
                    return Err(format!("invalid seed range {part:?}"));
                }
                seeds.extend(from..=to);
            }
            None => seeds.push(number(part)?),
        }
    }
    Ok(seeds)
}

/// Side 0's and side 1's builds from `--stats`: one for both, or two after
/// a comma, each `cast speed/crit/defense/Ruin` in points
/// (`10/10/10/0,0/30/0/0`).
pub fn parse_stats(text: &str) -> Result<[StatPoints; 2], String> {
    let build = |raw: &str| {
        let points = raw
            .split('/')
            .map(|number| number.trim().parse::<u8>().ok())
            .collect::<Option<Vec<_>>>();
        match points.as_deref() {
            Some(&[cast_speed, crit, defense, ruin]) => Some(StatPoints {
                cast_speed,
                crit,
                defense,
                ruin,
            })
            .filter(|stats| stats.is_valid()),
            _ => None,
        }
        .ok_or_else(|| format!("invalid or over-budget build {raw:?} in {text:?}"))
    };
    match text.split_once(',') {
        Some((side0, side1)) => Ok([build(side0)?, build(side1)?]),
        None => Ok([build(text)?; 2]),
    }
}

/// `stats` as [`parse_stats`] reads them.
pub fn stats_text(stats: [StatPoints; 2]) -> String {
    stats
        .map(|s| format!("{}/{}/{}/{}", s.cast_speed, s.crit, s.defense, s.ruin))
        .join(",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_parse_and_change_a_batch() {
        let points = arena_sim::data::CombatData::embedded().rules().stats.points as u8;
        let defense = StatPoints {
            defense: points,
            ..StatPoints::NONE
        };
        assert_eq!(parse_stats("0/0/0/0"), Ok([StatPoints::NONE; 2]));
        let text = format!("0/0/{points}/0,0/0/0/0");
        assert_eq!(parse_stats(&text), Ok([defense, StatPoints::NONE]));
        assert_eq!(stats_text([defense, StatPoints::NONE]), text);
        for bad in [
            "",
            "1/2/3",
            "1/2/3/4/5",
            "a/0/0/0",
            "255/255/255/255",
            "0/0/0/0,",
        ] {
            assert!(parse_stats(bad).is_err(), "{bad}");
        }
        let layout = arena_map::colosseum().layout;
        let plain = small(vec![[Class::Gladiator; 2]]);
        let built = BalanceConfig {
            stats: [defense, StatPoints::NONE],
            ..plain.clone()
        };
        let plain = run(&layout, &plain).unwrap();
        let first = run(&layout, &built).unwrap();
        assert_ne!(first, plain, "a build changes the matches");
        assert_eq!(first, run(&layout, &built).unwrap(), "deterministic");
    }

    fn small(pairs: Vec<[Class; 2]>) -> BalanceConfig {
        BalanceConfig {
            pairs,
            team_sizes: vec![1],
            seeds: vec![1],
            ..BalanceConfig::default()
        }
    }

    /// A batch is deterministic, plays the bot proof's matches (the same
    /// wins and lengths), and its numbers add up.
    #[test]
    fn a_small_batch_is_deterministic_and_adds_up() {
        let layout = arena_map::colosseum().layout;
        let config = small(vec![[Class::Gladiator, Class::DEFAULT]]);
        let first = run(&layout, &config).unwrap();
        assert_eq!(first, run(&layout, &config).unwrap());
        let [m] = &first[..] else {
            panic!("one matchup: {first:?}")
        };
        assert_eq!(m.matches, PROOF_MATCHES as u64);
        assert_eq!(m.sides[0].wins + m.sides[1].wins + m.draws, m.matches);
        let proof =
            crate::bot_proof::run_one(&layout, Class::Gladiator, Class::DEFAULT, 1, 1).unwrap();
        assert_eq!([m.sides[0].wins, m.sides[1].wins], proof.wins);
        assert_eq!(m.sides[0].uses, proof.uses);
        for (team, side) in m.sides.iter().enumerate() {
            let by: u64 = side.damage_by.values().map(|(amount, _)| amount).sum();
            assert_eq!(by, side.damage, "side {team}");
            assert!(side.damage > 0 && m.dps(team) > 0.0, "side {team}");
            assert!(side.combat_ticks > 0 && side.melee_ticks <= side.combat_ticks);
            assert_eq!(side.first_resource.values().sum::<u64>(), side.combat_ticks);
            // Overlapping controls count once: never more than the sum,
            // never less than the longest one.
            let sum = |hard: bool| -> u64 {
                Control::ALL
                    .into_iter()
                    .zip(side.controlled)
                    .filter(|(control, _)| control.loses_control() == hard)
                    .map(|(_, ticks)| ticks)
                    .sum()
            };
            let longest = |hard: bool| -> u64 {
                Control::ALL
                    .into_iter()
                    .zip(side.controlled)
                    .filter(|(control, _)| control.loses_control() == hard)
                    .map(|(_, ticks)| ticks)
                    .max()
                    .unwrap_or(0)
            };
            for hard in [true, false] {
                let ticks = side.control_ticks(hard);
                assert!(longest(hard) <= ticks && ticks <= sum(hard), "side {team}");
            }
        }
        // The Gladiator swings and uses its kit; the test class casts.
        assert!(m.sides[0].damage_by.contains_key("swing"));
        assert!(m.sides[1].uses.contains_key("pulse"));
        let table = summary(&first);
        assert!(table.contains("gladiator vs test"), "{table}");
        assert!(Detail(m).to_string().contains("-- side 1 test"));
    }

    /// Threads never change a batch: the matchups come back the same and
    /// in `pairs` × `team_sizes` order.
    #[test]
    fn threads_play_the_same_batch_in_order() {
        let layout = arena_map::colosseum().layout;
        let config = BalanceConfig {
            pairs: vec![
                [Class::Gladiator, Class::Nightblade],
                [Class::Nightblade, Class::Gladiator],
            ],
            team_sizes: vec![1, 2],
            seeds: vec![2],
            matches: 1,
            jobs: 1,
            ..BalanceConfig::default()
        };
        let alone = run(&layout, &config).unwrap();
        let order: Vec<_> = alone
            .iter()
            .map(|m| (m.classes[0].as_str(), m.team_size))
            .collect();
        assert_eq!(
            order,
            [
                ("gladiator", 1),
                ("gladiator", 2),
                ("nightblade", 1),
                ("nightblade", 2)
            ]
        );
        for jobs in [3, 0] {
            assert_eq!(
                run(
                    &layout,
                    &BalanceConfig {
                        jobs,
                        ..config.clone()
                    }
                )
                .unwrap(),
                alone
            );
        }
    }

    #[test]
    fn pairs_and_seeds_parse() {
        let classes = [Class::Gladiator, Class::Nightblade];
        assert_eq!(
            every_pair(&classes, false),
            [
                [Class::Gladiator, Class::Gladiator],
                [Class::Gladiator, Class::Nightblade],
                [Class::Nightblade, Class::Nightblade]
            ]
        );
        // Both sides: each cross pair again swapped, mirrors once.
        assert_eq!(
            every_pair(&classes, true),
            [
                [Class::Gladiator, Class::Gladiator],
                [Class::Gladiator, Class::Nightblade],
                [Class::Nightblade, Class::Gladiator],
                [Class::Nightblade, Class::Nightblade]
            ]
        );
        let all = playable();
        let n = all.len();
        assert_eq!(BalanceConfig::default().pairs.len(), n * n);
        // Real classes only: the test class is for custom matches.
        assert!(playable().contains(&Class::PLAYER_DEFAULT));
        assert!(!playable().contains(&Class::DEFAULT));
        assert!(playable().iter().all(|class| class.on_roster()));
        assert_eq!(parse_seeds("1-4"), Ok(vec![1, 2, 3, 4]));
        assert_eq!(parse_seeds("1-2,9"), Ok(vec![1, 2, 9]));
        for bad in ["", "a", "4-1", "1-", "0-5000"] {
            assert!(parse_seeds(bad).is_err(), "{bad}");
        }
    }
}

//! Zero-network, deterministic headless arena match runner for objective
//! balance and tick-compute telemetry.

use std::time::Instant;

use arena_sim::TICKS_PER_SECOND;
use arena_sim::arena::{ActorInput, Arena, MAX_ROUND_TICKS, RoundResult};
use arena_sim::classes::Class;
use arena_sim::map::{Edge, Layout, MAX_TEAM};
use arena_sim::stats::StatPoints;

use crate::policy::{Memory, Rng, decide};
use arena_sim::arena::{ArenaEvent, CastAction, Combatant};
use arena_sim::spells::{Attack, SpellId};

use crate::telemetry::{
    AbilityUses, CombatMetrics, DurationSummary, HeadlessReport, MatchOutcome, MatchRecord,
    OutcomeSummary, TELEMETRY_SCHEMA_VERSION, TickTimings,
};

/// Upper bound on batch size to keep CLI invocations bounded.
pub const MAX_HEADLESS_MATCHES: usize = 10_000;

/// Configuration for a headless combat telemetry batch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeadlessConfig {
    pub matches: usize,
    pub team_size: usize,
    pub round_ticks: u64,
    pub seed: u64,
    pub map_name: String,
    pub include_per_match: bool,
    /// The class every member of team 0 and of team 1 plays (ADR 0095).
    pub classes: [Class; 2],
    /// The stat points every member of team 0 and of team 1 has (ADR
    /// 0164): none unless asked for.
    pub stats: [StatPoints; 2],
}

impl Default for HeadlessConfig {
    fn default() -> Self {
        Self {
            matches: 10,
            team_size: 2,
            round_ticks: MAX_ROUND_TICKS,
            seed: 1,
            map_name: "Colosseum".into(),
            include_per_match: false,
            classes: [Class::DEFAULT; 2],
            stats: [StatPoints::NONE; 2],
        }
    }
}

impl HeadlessConfig {
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=MAX_HEADLESS_MATCHES).contains(&self.matches) {
            return Err(format!(
                "matches must be between 1 and {MAX_HEADLESS_MATCHES}, got {}",
                self.matches
            ));
        }
        if !(1..=MAX_TEAM).contains(&self.team_size) {
            return Err(format!(
                "team_size must be between 1 and {MAX_TEAM}, got {}",
                self.team_size
            ));
        }
        if self.round_ticks == 0 || self.round_ticks > MAX_ROUND_TICKS {
            return Err(format!(
                "round_ticks must be between 1 and {MAX_ROUND_TICKS}, got {}",
                self.round_ticks
            ));
        }
        for class in self.classes {
            if !arena_sim::spells::class_kit(class).playable {
                return Err(format!(
                    "class {} cannot be played yet (its kit is not built)",
                    class.id()
                ));
            }
        }
        if !self.stats.iter().all(|stats| stats.is_valid()) {
            return Err("a build spends more than the stat points there are".into());
        }
        Ok(())
    }
}

/// Runs `config.matches` deterministic headless matches on `layout` and
/// returns structured combat and tick-compute telemetry.
///
/// The simulation itself stays pure and clock-free; only wall-clock time
/// around `Arena::advance` is measured for `tick_compute`.
pub fn run_matches(layout: &Layout, config: &HeadlessConfig) -> Result<HeadlessReport, String> {
    run_matches_observed(layout, config, &mut ())
}

/// Watches a batch tick by tick (the balance batch, [`crate::balance`]):
/// each match's arena as it starts, the arena and every actor's cast
/// intent before each tick, the tick's events and the arena after it, and
/// the arena once the match is over. It sees, never steers.
pub trait MatchObserver {
    fn start(&mut self, _arena: &Arena) {}
    fn before(&mut self, _arena: &Arena, _used: &[Used]) {}
    fn after(&mut self, _arena: &Arena, _used: &[Used], _events: &[ArenaEvent]) {}
    fn finish(&mut self, _arena: &Arena) {}
}

/// Watches nothing.
impl MatchObserver for () {}

/// [`run_matches`], with `observer` watching every match.
pub fn run_matches_observed(
    layout: &Layout,
    config: &HeadlessConfig,
    observer: &mut impl MatchObserver,
) -> Result<HeadlessReport, String> {
    config.validate()?;
    let mut results: Vec<RoundResult> = Vec::with_capacity(config.matches);
    let mut durations: Vec<u64> = Vec::with_capacity(config.matches);
    let mut aggregate_combat = CombatMetrics::default();
    let mut tick_timings = TickTimings::default();
    let mut match_records = if config.include_per_match {
        Vec::with_capacity(config.matches)
    } else {
        Vec::new()
    };

    let mut ability_uses = AbilityUses::default();
    let mut combined_hash: u64 = 0xcbf2_9ce4_8422_2325;
    let map_hash = layout_digest(layout);
    let actor_count = config.team_size * 2;

    for match_index in 0..config.matches {
        let match_seed = config
            .seed
            .wrapping_add((match_index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut match_rng = Rng::new(match_seed);
        let mut actor_rngs: [Rng; MAX_TEAM * 2] =
            std::array::from_fn(|_| Rng::new(match_rng.next_u64()));

        // Even actors are team 0, odd actors team 1.
        let classes: Vec<Class> = (0..actor_count)
            .map(|actor| config.classes[actor % 2])
            .collect();
        let mut arena = Arena::seated(layout.clone(), &classes)
            .ok_or_else(|| {
                format!(
                    "layout cannot host {}v{} matches (check starting room spawns)",
                    config.team_size, config.team_size
                )
            })?
            .with_round_limit(config.round_ticks)
            .ok_or_else(|| format!("invalid round_ticks {}", config.round_ticks))?;
        if config.stats != [StatPoints::NONE; 2] {
            // Critical strikes roll from the seed, so each match needs its
            // own; without builds the matches stay as they always were.
            arena = arena.with_seed(match_seed);
            for actor in 0..actor_count {
                arena.set_stats(actor, config.stats[actor % 2]);
            }
        }

        let mut match_combat = CombatMetrics::default();
        let mut inputs = [ActorInput::default(); MAX_TEAM * 2];
        let mut memories: [Memory; MAX_TEAM * 2] = std::array::from_fn(|_| Memory::on(layout));
        observer.start(&arena);

        while arena.result().is_none() {
            let tick = arena.tick();
            let fighters = arena.fighters();
            for actor in 0..actor_count {
                inputs[actor] = decide(
                    actor,
                    tick,
                    fighters,
                    &mut actor_rngs[actor],
                    &mut memories[actor],
                );
            }
            let used: Vec<Used> = (0..actor_count)
                .filter_map(|actor| {
                    cast_of(&fighters[actor], inputs[actor].action).map(|spell| Used {
                        actor,
                        spell,
                        jumped: inputs[actor].jump,
                    })
                })
                .collect();
            observer.before(&arena, &used);
            let started = Instant::now();
            let events = arena.advance(&inputs[..actor_count]);
            tick_timings.record(started.elapsed());
            match_combat.record_tick(&events);
            record_uses(&mut ability_uses, &used, &events);
            observer.after(&arena, &used, &events);
        }
        observer.finish(&arena);

        let round_result = arena.result().expect("loop exited with result");
        let outcome = MatchOutcome::from(round_result);
        let duration_ticks = arena.tick();
        let final_state_hash = arena.state_hash();

        results.push(round_result);
        durations.push(duration_ticks);
        aggregate_combat.merge(&match_combat);

        combined_hash = fnv_u64(combined_hash, match_seed);
        combined_hash = fnv_u64(combined_hash, duration_ticks);
        combined_hash = fnv_u64(combined_hash, u64::from(outcome.tag()));
        combined_hash = fnv_u64(combined_hash, final_state_hash);

        if config.include_per_match {
            match_records.push(MatchRecord {
                match_index,
                seed: match_seed,
                result: outcome,
                duration_ticks,
                duration_s: duration_ticks as f64 / TICKS_PER_SECOND as f64,
                los_blocks: match_combat.los_blocks,
                hits: match_combat.hits,
                total_damage: match_combat.total_damage,
                total_healing: match_combat.total_healing,
                interrupts_landed: match_combat.interrupts_landed,
                final_state_hash,
            });
        }
    }

    Ok(HeadlessReport {
        schema_version: TELEMETRY_SCHEMA_VERSION,
        map: config.map_name.clone(),
        map_hash,
        combat_data_version: arena_sim::data::CombatData::embedded().version_hex(),
        classes: config.classes.map(|class| class.id().to_owned()),
        team_size: config.team_size,
        tick_rate: TICKS_PER_SECOND,
        round_ticks: config.round_ticks,
        seed: config.seed,
        matches_requested: config.matches,
        combined_state_hash: combined_hash,
        outcomes: OutcomeSummary::from_results(results),
        duration: DurationSummary::from_ticks(durations, TICKS_PER_SECOND),
        combat: aggregate_combat,
        tick_compute: tick_timings.summary(),
        ability_uses,
        matches: match_records,
    })
}

/// The spell `action` casts for `fighter`: a cast's or ground cast's
/// spell, or a caster's attack input's basic spell (ADR 0125); a weapon's
/// attack input casts nothing.
pub fn cast_of(fighter: &Combatant, action: Option<CastAction>) -> Option<SpellId> {
    match action? {
        CastAction::Cast { spell, .. } | CastAction::CastAt { spell, .. } => Some(spell),
        CastAction::Attack { .. } => match fighter.class_kit().attack {
            Some(Attack::Spell(spell)) => Some(spell),
            _ => None,
        },
        CastAction::Cancel => None,
    }
}

/// A cast an actor's input sent this tick, and whether it also jumped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Used {
    pub actor: usize,
    pub spell: SpellId,
    pub jumped: bool,
}

/// Counts each of `used` the rules did not refuse in `events` (see
/// [`refusals`]), under the actor's team (even actors are team 0).
pub fn record_uses(uses: &mut AbilityUses, used: &[Used], events: &[ArenaEvent]) {
    for one in used {
        if refusals(one, events).is_empty() {
            *uses[one.actor % 2]
                .entry(one.spell.key().to_owned())
                .or_default() += 1;
        }
    }
}

/// What the rules refused of `used` in its tick's `events`: empty when the
/// cast was accepted. A jump refused the same tick (in the air, or unable
/// to act) is the jump's refusal, not the cast's.
pub fn refusals(used: &Used, events: &[ArenaEvent]) -> Vec<arena_sim::arena::Rejection> {
    use arena_sim::arena::Rejection;
    let mut refusals: Vec<Rejection> = events
        .iter()
        .filter_map(|event| match event {
            ArenaEvent::Rejected { actor: who, reason } if *who == used.actor => Some(*reason),
            _ => None,
        })
        .collect();
    if used.jumped
        && let Some(jump) = refusals.iter().position(|reason| {
            matches!(
                reason,
                Rejection::Airborne
                    | Rejection::Stunned
                    | Rejection::CannotAct
                    | Rejection::InvalidActor
            )
        })
    {
        refusals.remove(jump);
    }
    refusals
}

fn layout_digest(layout: &Layout) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    hash = fnv_i32(hash, layout.half_x);
    hash = fnv_i32(hash, layout.half_z);
    hash = fnv_u64(hash, layout.pillars.len() as u64);
    for pillar in &layout.pillars {
        hash = fnv_i32(hash, pillar.center.x);
        hash = fnv_i32(hash, pillar.center.z);
        hash = fnv_i32(hash, pillar.half_x);
        hash = fnv_i32(hash, pillar.half_z);
    }
    hash = fnv_u64(hash, layout.rooms.len() as u64);
    for room in &layout.rooms {
        hash = fnv_u64(hash, room.team as u64);
        let edge_tag = match room.edge {
            Edge::North => 0u64,
            Edge::South => 1,
            Edge::West => 2,
            Edge::East => 3,
        };
        hash = fnv_u64(hash, edge_tag);
        hash = fnv_i32(hash, room.offset);
        hash = fnv_i32(hash, room.width);
        hash = fnv_i32(hash, room.depth);
        hash = fnv_u64(hash, room.spawns.len() as u64);
        for spawn in &room.spawns {
            hash = fnv_i32(hash, spawn.across);
            hash = fnv_i32(hash, spawn.back);
        }
    }
    // Only maps with blocks or gates that swing in have these (ADR 0235):
    // the others keep the hash they had.
    for block in &layout.blocks {
        for value in [
            block.rect.min.x,
            block.rect.min.z,
            block.rect.max.x,
            block.rect.max.z,
            block.top,
            i32::from(block.hides),
        ] {
            hash = fnv_i32(hash, value);
        }
    }
    for round in &layout.rounds {
        for value in [
            round.center.x,
            round.center.z,
            round.radius,
            round.inner,
            round.top,
        ] {
            hash = fnv_i32(hash, value);
        }
    }
    for room in layout.rooms.iter().filter(|room| room.held_back != 0) {
        hash = fnv_i32(hash, room.held_back);
    }
    hash
}

fn fnv_i32(mut hash: u64, value: i32) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn fnv_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bots find each other and finish on every map the server may play,
    /// the middle of the floor being inside a cover on one of them.
    #[test]
    fn bots_finish_rounds_on_every_map() {
        let mut work = Vec::new();
        for map in arena_map::built_ins() {
            for team_size in [2, 3] {
                for class in [Class::Gladiator, Class::Riftcaller] {
                    work.push((map, team_size, class));
                }
            }
        }
        crate::bot_proof::side_by_side(&work, |&(map, team_size, class)| {
            let config = HeadlessConfig {
                matches: 12,
                team_size,
                map_name: map.id.into(),
                classes: [class; 2],
                ..HeadlessConfig::default()
            };
            let outcomes = run_matches(&map.map.layout, &config).unwrap().outcomes;
            let on = format!("{} {team_size} {class:?}: {outcomes:?}", map.id);
            assert_eq!(outcomes.time_limit_draws, 0, "{on}");
            // Neither side is always the losing one.
            assert!(outcomes.team0_wins.min(outcomes.team1_wins) > 0, "{on}");
        });
    }

    #[test]
    fn headless_batch_is_deterministic_and_emits_valid_json() {
        let map = arena_map::colosseum();
        let config = HeadlessConfig {
            matches: 4,
            team_size: 2,
            round_ticks: 60 * TICKS_PER_SECOND,
            seed: 42,
            map_name: map.name.clone(),
            include_per_match: true,
            classes: [Class::DEFAULT; 2],
            ..HeadlessConfig::default()
        };
        let first = run_matches(&map.layout, &config).unwrap();
        let second = run_matches(&map.layout, &config).unwrap();

        assert_eq!(first.combined_state_hash, second.combined_state_hash);
        assert_eq!(first.outcomes, second.outcomes);
        assert_eq!(first.duration, second.duration);
        assert_eq!(first.combat, second.combat);
        assert_eq!(first.matches, second.matches);

        assert_eq!(first.outcomes.matches_finished, 4);
        assert_eq!(first.duration.count, 4);
        assert_eq!(first.matches.len(), 4);
        assert!(first.combat.hits > 0, "expected bots to deal damage");
        assert!(first.combat.total_damage > 0);
        assert!(first.tick_compute.total_ticks > 0);
        assert!(first.tick_compute.mean_us.is_finite());

        let json = serde_json::to_string_pretty(&first).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed["schema_version"], TELEMETRY_SCHEMA_VERSION);
        assert_eq!(parsed["outcomes"]["matches_finished"], 4);
        assert!(parsed["combat"]["los_blocks"].is_u64());
        assert!(parsed["tick_compute"]["mean_us"].is_f64());
    }

    #[test]
    fn short_round_limit_produces_100_percent_time_limit_draw_rate() {
        let map = arena_map::colosseum();
        let config = HeadlessConfig {
            matches: 3,
            team_size: 1,
            round_ticks: 30, // 1 second: fighters cannot even cross the arena
            seed: 9,
            map_name: map.name.clone(),
            include_per_match: true,
            classes: [Class::DEFAULT; 2],
            ..HeadlessConfig::default()
        };
        let report = run_matches(&map.layout, &config).unwrap();
        assert_eq!(report.outcomes.matches_finished, 3);
        assert_eq!(report.outcomes.time_limit_draws, 3);
        assert_eq!(report.outcomes.total_draws, 3);
        assert!((report.outcomes.draw_rate - 1.0).abs() < 1e-12);
        assert!((report.outcomes.time_limit_draw_rate - 1.0).abs() < 1e-12);
        assert_eq!(report.duration.min_ticks, 30);
        assert_eq!(report.duration.max_ticks, 30);
        assert!(
            report
                .matches
                .iter()
                .all(|m| m.result == MatchOutcome::TimeLimitDraw)
        );
    }

    #[test]
    fn config_validation_rejects_out_of_bounds_inputs() {
        let map = arena_map::colosseum();
        for bad in [
            HeadlessConfig {
                matches: 0,
                ..HeadlessConfig::default()
            },
            HeadlessConfig {
                matches: MAX_HEADLESS_MATCHES + 1,
                ..HeadlessConfig::default()
            },
            HeadlessConfig {
                team_size: 0,
                ..HeadlessConfig::default()
            },
            HeadlessConfig {
                team_size: MAX_TEAM + 1,
                ..HeadlessConfig::default()
            },
            HeadlessConfig {
                round_ticks: 0,
                ..HeadlessConfig::default()
            },
            HeadlessConfig {
                round_ticks: MAX_ROUND_TICKS + 1,
                ..HeadlessConfig::default()
            },
        ] {
            assert!(run_matches(&map.layout, &bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn different_seeds_diverge_and_colosseum_exercises_combat() {
        let map = arena_map::colosseum();
        let a = run_matches(
            &map.layout,
            &HeadlessConfig {
                matches: 6,
                team_size: 2,
                round_ticks: 120 * TICKS_PER_SECOND,
                seed: 1,
                map_name: map.name.clone(),
                include_per_match: false,
                classes: [Class::DEFAULT; 2],
                ..HeadlessConfig::default()
            },
        )
        .unwrap();
        let b = run_matches(
            &map.layout,
            &HeadlessConfig {
                matches: 6,
                team_size: 2,
                round_ticks: 120 * TICKS_PER_SECOND,
                seed: 2,
                map_name: map.name.clone(),
                include_per_match: false,
                classes: [Class::DEFAULT; 2],
                ..HeadlessConfig::default()
            },
        )
        .unwrap();
        assert_ne!(a.combined_state_hash, b.combined_state_hash);
        assert!(a.matches.is_empty(), "per-match omitted unless requested");
        assert!(a.combat.hits > 0 && b.combat.hits > 0);
        assert!(a.combat.casts_started.rift_bolt + b.combat.casts_started.rift_bolt > 0);
        assert!(a.combat.interrupts_landed + b.combat.interrupts_landed > 0);
    }

    #[test]
    fn center_pillar_layout_records_los_blocks_in_headless_telemetry() {
        use arena_sim::arena::Position;
        use arena_sim::map::{Pillar, Room, Spawn};

        // Compact arena with a central hexagonal pillar directly between teams
        // so combat naturally triggers line-of-sight blocks.
        let layout = Layout {
            half_x: 16_000,
            half_z: 14_000,
            pillars: vec![Pillar {
                center: Position { x: 0, z: 0 },
                half_x: 3_000,
                half_z: 3_000,
            }],
            rooms: vec![
                Room {
                    team: 0,
                    edge: Edge::South,
                    offset: 0,
                    width: 8_000,
                    depth: 6_000,
                    held_back: 0,
                    spawns: vec![
                        Spawn {
                            across: 0,
                            back: 2_000,
                        },
                        Spawn {
                            across: -2_000,
                            back: 2_000,
                        },
                        Spawn {
                            across: 2_000,
                            back: 2_000,
                        },
                    ],
                },
                Room {
                    team: 1,
                    edge: Edge::North,
                    offset: 0,
                    width: 8_000,
                    depth: 6_000,
                    held_back: 0,
                    spawns: vec![
                        Spawn {
                            across: 0,
                            back: 2_000,
                        },
                        Spawn {
                            across: -2_000,
                            back: 2_000,
                        },
                        Spawn {
                            across: 2_000,
                            back: 2_000,
                        },
                    ],
                },
            ],
            areas: Vec::new(),
            blocks: Vec::new(),
            rounds: Vec::new(),
            risen: Vec::new(),
        };
        assert_eq!(layout.validate(), Ok(()));

        let report = run_matches(
            &layout,
            &HeadlessConfig {
                matches: 40,
                team_size: 2,
                round_ticks: 60 * TICKS_PER_SECOND,
                seed: 5,
                map_name: "Center Pillar".into(),
                include_per_match: false,
                classes: [Class::DEFAULT; 2],
                ..HeadlessConfig::default()
            },
        )
        .unwrap();
        assert_eq!(report.outcomes.matches_finished, 40);
        assert!(
            report.combat.los_blocks > 0,
            "expected LOS blocks around central pillar: {:?}",
            report.combat
        );
        assert_eq!(
            report.combat.los_blocks,
            report.combat.los_rejections + report.combat.los_cast_interrupts
        );
        assert_eq!(
            report.combat.los_rejections,
            report
                .combat
                .rejections_by_reason
                .get("line_of_sight")
                .copied()
                .unwrap_or(0)
        );
    }

    /// Two different classes play each other (ADR 0095): a PlagueDoctor
    /// team against the test class, and the reverse, each fighter seated
    /// with its own class and casting only from its kit.
    #[test]
    fn a_plaguedoctor_team_plays_the_test_class() {
        let map = arena_map::colosseum();
        for classes in [
            [Class::PlagueDoctor, Class::Test],
            [Class::Test, Class::PlagueDoctor],
        ] {
            let config = HeadlessConfig {
                matches: 3,
                team_size: 2,
                round_ticks: 120 * TICKS_PER_SECOND,
                seed: 5,
                map_name: map.name.clone(),
                include_per_match: false,
                classes,
                ..HeadlessConfig::default()
            };
            let report = run_matches(&map.layout, &config).unwrap();
            assert_eq!(report.classes, classes.map(|class| class.id().to_owned()));
            assert_eq!(report.outcomes.matches_finished, 3);
            assert!(report.combat.hits > 0, "bots of both classes fight");
            assert_eq!(
                report
                    .combat
                    .rejections_by_reason
                    .get("not_in_kit")
                    .copied()
                    .unwrap_or(0),
                0,
                "bots never try a spell outside their kit"
            );
            let again = run_matches(&map.layout, &config).unwrap();
            assert_eq!(report.combined_state_hash, again.combined_state_hash);
        }
        // The same seed with other classes plays a different match record.
        let base = HeadlessConfig {
            matches: 1,
            team_size: 1,
            round_ticks: 60 * TICKS_PER_SECOND,
            seed: 5,
            map_name: map.name.clone(),
            include_per_match: false,
            classes: [Class::DEFAULT; 2],
            ..HeadlessConfig::default()
        };
        let mixed = HeadlessConfig {
            classes: [Class::PlagueDoctor, Class::Test],
            ..base.clone()
        };
        assert_ne!(
            run_matches(&map.layout, &base).unwrap().combined_state_hash,
            run_matches(&map.layout, &mixed)
                .unwrap()
                .combined_state_hash
        );
        // A class without a kit would be refused; every roster class has
        // one since the Wildkeeper, the Bloodbinder and the Tidesinger.
    }
}

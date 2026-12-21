//! `arena-headless` — deterministic scenario runner and combat telemetry tool.
//!
//! With no arguments, runs the original scripted 1D [`Duel`] scenario and
//! prints tick-tagged events, then the rules scenarios of slice 1.1
//! (diminishing returns and a conditional spell, ADR 0098), slice 1.2
//! (melee auto attacks, ADR 0099), slice 1.3a (area spells, ADR 0100),
//! slice 1.3b (ground-point casts, ADR 0101), slice 1.3c (telegraphs and
//! zones, ADR 0102), slice 1.4 (shields and modifiers, ADR 0103),
//! slice 1.5 (immunity, Break Free and parry, ADR 0104), slice 1.6
//! (dispels, ADR 0105), slice 1.7 (movement, ADR 0106), slice 1.8
//! (spell schools, ADR 0107), slice 1.9 (resource systems, ADR 0108),
//! slices 1.10b and 1.10c (summons and companions, ADR 0110 and 0111) and
//! slice 1.11 (stealth, ADR 0112), slice 1.12 (links, ADR 0113) and slice
//! 1.13a (procs and modifiers, ADR 0114), slice 1.13b (channels, ADR 0115)
//! and slice 1.13c (spreading damage over time, ADR 0116) and slice 1.14
//! (ground anchors, ADR 0117) and slice 1.15 (control behaviour, ADR
//! 0118), checking each. With `--simulate` or any telemetry flag
//! (`--matches`, `--team-size`, `--round-seconds`, `--round-ticks`, `--seed`,
//! `--map`, `--json`, `--per-match`), runs deterministic in-process `Arena`
//! bot matches and emits human-readable or JSON combat telemetry. With
//! `balance` first, plays the balance batch (class pairs bot vs bot, 1v1
//! and 2v2, over seeds; [`arena_headless::balance`], docs/BALANCE.md).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use arena_headless::runner::{HeadlessConfig, MAX_HEADLESS_MATCHES, run_matches};
use arena_sim::arena::MAX_ROUND_TICKS;
use arena_sim::map::MAX_TEAM;
use arena_sim::{Command, Duel, TICKS_PER_SECOND};

const MAX_ROUND_SECONDS: u64 = MAX_ROUND_TICKS / TICKS_PER_SECOND;

const BALANCE_USAGE: &str = "usage: arena-headless balance [--classes A,B,...] [--pair A,B]... [--sizes 1,2] [--seeds 1-4] [--matches N] [--stats C/K/D/R[,C/K/D/R]] [--jobs N] [--one-side] [--brief] [--out FILE.md] [--csv FILE.csv]\n       (bot vs bot matches of every pair of the classes from both sides, mirrors once (--one-side: the earlier class as team 0 only), or of each --pair (team 0's class, team 1's); default every playable class, 1v1 and 2v2, seeds 1 to 4, 4 matches a seed, no stat points, one thread a core; --stats gives both sides, or side 0 and side 1, points in cast speed/crit/defense; prints a summary table per matchup, a table per class and a win matrix per format, then each side's detail unless --brief; --out writes them as Markdown, --csv one row per matchup; docs/BALANCE.md)";

const USAGE: &str = "usage: arena-headless [--simulate] [--matches N] [--team-size 1|2|3] [--round-seconds S | --round-ticks T] [--seed N] [--map PATH] [--classes TEAM0,TEAM1] [--per-match] [--json]\n       (with no arguments, runs the scripted 1D duel and the mechanics, melee, area, ground, zone, shield, immunity, dispel, movement, schools, resources, summons, companion, stealth, links, procs, channels, spread, anchors, controls, preparation, Gladiator, Nightblade, Sunwarden, Necromancer, PlagueDoctor, Riftcaller, Wildkeeper, Bloodbinder and Tidesinger scenarios and the bot proof; classes default to the test class)\n       arena-headless balance --help";

#[derive(Debug, PartialEq, Eq)]
enum Mode {
    ScriptedDuel,
    Help,
    BalanceHelp,
    Balance {
        config: arena_headless::balance::BalanceConfig,
        brief: bool,
        out: Option<PathBuf>,
        csv: Option<PathBuf>,
    },
    Simulate {
        config: HeadlessConfig,
        map_path: Option<PathBuf>,
        json: bool,
    },
}

fn main() -> ExitCode {
    match parse_args(std::env::args().skip(1)) {
        Err(message) => {
            eprintln!("arena-headless: {message}");
            ExitCode::FAILURE
        }
        Ok(Mode::Help) => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Ok(Mode::BalanceHelp) => {
            println!("{BALANCE_USAGE}");
            ExitCode::SUCCESS
        }
        Ok(Mode::Balance {
            config,
            brief,
            out,
            csv,
        }) => run_balance(&config, brief, out.as_deref(), csv.as_deref()),
        Ok(Mode::ScriptedDuel) => {
            run_scripted_duel();
            if let Err(message) = run_mechanics() {
                eprintln!("arena-headless: mechanics scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_melee() {
                eprintln!("arena-headless: melee scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_area() {
                eprintln!("arena-headless: area scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_ground() {
                eprintln!("arena-headless: ground scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_zones() {
                eprintln!("arena-headless: zone scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_shields() {
                eprintln!("arena-headless: shield scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_immunity() {
                eprintln!("arena-headless: immunity scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_dispel() {
                eprintln!("arena-headless: dispel scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_movement() {
                eprintln!("arena-headless: movement scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_schools() {
                eprintln!("arena-headless: schools scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_resources() {
                eprintln!("arena-headless: resources scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_summons() {
                eprintln!("arena-headless: summons scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_companion() {
                eprintln!("arena-headless: companion scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_stealth() {
                eprintln!("arena-headless: stealth scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_links() {
                eprintln!("arena-headless: links scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_procs() {
                eprintln!("arena-headless: procs scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_channels() {
                eprintln!("arena-headless: channels scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_spread() {
                eprintln!("arena-headless: spread scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_anchors() {
                eprintln!("arena-headless: anchors scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_controls() {
                eprintln!("arena-headless: controls scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_preparation() {
                eprintln!("arena-headless: preparation scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_gladiator() {
                eprintln!("arena-headless: Gladiator scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_nightblade() {
                eprintln!("arena-headless: Nightblade scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_sunwarden() {
                eprintln!("arena-headless: Sunwarden scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_necromancer() {
                eprintln!("arena-headless: Necromancer scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_plaguedoctor() {
                eprintln!("arena-headless: PlagueDoctor scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_riftcaller() {
                eprintln!("arena-headless: Riftcaller scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_wildkeeper() {
                eprintln!("arena-headless: Wildkeeper scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_bloodbinder() {
                eprintln!("arena-headless: Bloodbinder scenario: {message}");
                return ExitCode::FAILURE;
            }
            if let Err(message) = run_tidesinger() {
                eprintln!("arena-headless: Tidesinger scenario: {message}");
                return ExitCode::FAILURE;
            }
            match run_bot_proof() {
                Ok(()) => ExitCode::SUCCESS,
                Err(message) => {
                    eprintln!("arena-headless: bot proof: {message}");
                    ExitCode::FAILURE
                }
            }
        }
        Ok(Mode::Simulate {
            mut config,
            map_path,
            json,
        }) => {
            let map = match load_map(map_path.as_deref()) {
                Ok(map) => map,
                Err(message) => {
                    eprintln!("arena-headless: {message}");
                    return ExitCode::FAILURE;
                }
            };
            config.map_name = map.name.clone();
            match run_matches(&map.layout, &config) {
                Ok(report) => {
                    if json {
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&report).expect("reports serialize")
                        );
                    } else {
                        print!("{report}");
                    }
                    ExitCode::SUCCESS
                }
                Err(message) => {
                    eprintln!("arena-headless: {message}");
                    ExitCode::FAILURE
                }
            }
        }
    }
}

fn run_balance(
    config: &arena_headless::balance::BalanceConfig,
    brief: bool,
    out: Option<&Path>,
    csv: Option<&Path>,
) -> ExitCode {
    use arena_headless::{balance, balance_report};
    let version = arena_sim::data::CombatData::embedded().version_hex();
    println!(
        "balance batch: combat data {version}, seeds {:?}, {} matches a seed, round limit {} s",
        config.seeds,
        config.matches,
        config.round_ticks / TICKS_PER_SECOND
    );
    let started = std::time::Instant::now();
    match balance::run(&arena_map::colosseum().layout, config) {
        Ok(matchups) => {
            // The run time goes to stderr only: the output stays the same
            // for the same batch.
            eprintln!(
                "arena-headless: balance: {} matchups in {:.1} s",
                matchups.len(),
                started.elapsed().as_secs_f64()
            );
            print!("{}", balance::summary(&matchups));
            print!(
                "{}",
                balance_report::class_report(&matchups, &config.team_sizes)
            );
            // The profile this binary was built with: release has no
            // debug assertions.
            let profile = if cfg!(debug_assertions) {
                ""
            } else {
                " --release"
            };
            let command = format!(
                "cargo run{profile} -p arena-headless --locked -- {}",
                std::env::args().skip(1).collect::<Vec<_>>().join(" ")
            );
            let mut written = Ok(());
            if let Some(path) = out {
                let report =
                    balance_report::markdown(config, &version, &command, &matchups, !brief);
                written = written.and_then(|()| write_file(path, &report));
            }
            if let Some(path) = csv {
                written = written.and_then(|()| write_file(path, &balance_report::csv(&matchups)));
            }
            if let Err(message) = written {
                eprintln!("arena-headless: balance: {message}");
                return ExitCode::FAILURE;
            }
            if !brief {
                for matchup in &matchups {
                    println!();
                    print!("{}", balance::Detail(matchup));
                }
            }
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("arena-headless: balance: {message}");
            ExitCode::FAILURE
        }
    }
}

fn write_file(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

fn parse_balance(args: impl Iterator<Item = String>) -> Result<Mode, String> {
    use arena_headless::balance::{BalanceConfig, every_pair, parse_seeds, parse_stats};
    use arena_sim::classes::Class;
    let mut config = BalanceConfig::default();
    let mut classes: Option<Vec<Class>> = None;
    let mut pairs: Vec<[Class; 2]> = Vec::new();
    let mut brief = false;
    let mut one_side = false;
    let mut out = None;
    let mut csv = None;
    let mut iter = args;
    let class = |id: &str| -> Result<Class, String> {
        Class::from_id(id)
            .filter(|&class| arena_sim::spells::class_kit(class).playable)
            .ok_or_else(|| format!("unknown or unplayable class {id}\n{BALANCE_USAGE}"))
    };
    while let Some(arg) = iter.next() {
        let mut value = |name: &str| -> Result<String, String> {
            iter.next()
                .ok_or_else(|| format!("{name} needs a value\n{BALANCE_USAGE}"))
        };
        match arg.as_str() {
            "-h" | "--help" => return Ok(Mode::BalanceHelp),
            "--classes" => {
                let list = value("--classes")?
                    .split(',')
                    .map(class)
                    .collect::<Result<Vec<_>, _>>()?;
                classes = Some(list);
            }
            "--pair" => {
                let raw = value("--pair")?;
                let ids: Vec<&str> = raw.split(',').collect();
                let [team0, team1] = ids[..] else {
                    return Err(format!(
                        "--pair takes two class ids, got {raw}\n{BALANCE_USAGE}"
                    ));
                };
                pairs.push([class(team0)?, class(team1)?]);
            }
            "--sizes" => {
                config.team_sizes = value("--sizes")?
                    .split(',')
                    .map(|size| match size.parse::<usize>() {
                        Ok(size) if (1..=MAX_TEAM).contains(&size) => Ok(size),
                        _ => Err(format!("invalid team size {size}\n{BALANCE_USAGE}")),
                    })
                    .collect::<Result<_, _>>()?;
            }
            "--seeds" => config.seeds = parse_seeds(&value("--seeds")?)?,
            "--matches" => {
                config.matches = match value("--matches")?.parse::<usize>() {
                    Ok(matches) if (1..=1_000).contains(&matches) => matches,
                    _ => return Err(format!("--matches must be 1 to 1000\n{BALANCE_USAGE}")),
                };
            }
            "--stats" => {
                config.stats = parse_stats(&value("--stats")?)
                    .map_err(|error| format!("{error}\n{BALANCE_USAGE}"))?;
            }
            "--jobs" => {
                config.jobs = match value("--jobs")?.parse::<usize>() {
                    Ok(jobs) if (1..=256).contains(&jobs) => jobs,
                    _ => return Err(format!("--jobs must be 1 to 256\n{BALANCE_USAGE}")),
                };
            }
            "--out" => out = Some(PathBuf::from(value("--out")?)),
            "--csv" => csv = Some(PathBuf::from(value("--csv")?)),
            "--brief" => brief = true,
            "--one-side" => one_side = true,
            other => return Err(format!("unknown argument {other}\n{BALANCE_USAGE}")),
        }
    }
    if let Some(classes) = classes {
        pairs.extend(every_pair(&classes, !one_side));
    }
    if !pairs.is_empty() {
        config.pairs = pairs;
    } else if one_side {
        config.pairs = every_pair(&arena_headless::balance::playable(), false);
    }
    Ok(Mode::Balance {
        config,
        brief,
        out,
        csv,
    })
}

fn load_map(map_path: Option<&Path>) -> Result<arena_map::MapFile, String> {
    match map_path {
        Some(path) => {
            let text = std::fs::read_to_string(path)
                .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
            arena_map::parse(&text)
                .map_err(|errors| format!("invalid map {}: {}", path.display(), errors.join("; ")))
        }
        None => Ok(arena_map::colosseum()),
    }
}

fn run_scripted_duel() {
    println!(
        "combat data {}",
        arena_sim::data::CombatData::embedded().version_hex()
    );
    let mut duel = Duel::default();
    for tick in 0..(5 * TICKS_PER_SECOND) {
        let mut commands = Vec::new();
        if tick == 0 {
            commands.push(Command::Move {
                actor: 0,
                direction: 1,
            });
        }
        if tick % TICKS_PER_SECOND == 0 {
            commands.push(Command::Attack {
                actor: 0,
                target: 1,
            });
        }
        for event in duel.step(&commands) {
            println!("tick={tick}: {event:?}");
        }
        if duel.winner().is_some() {
            break;
        }
    }
    assert_eq!(duel.winner(), Some(0), "scripted duel must finish");
    println!("winner={:?}; state={:?}", duel.winner(), duel.fighters());
}

fn run_mechanics() -> Result<(), String> {
    use arena_headless::mechanics;
    println!("mechanics scenario (ADR 0098)");
    let report = mechanics::run(&arena_map::colosseum().layout)?;
    for (tick, event) in &report.log {
        println!("tick={tick}: {event:?}");
    }
    mechanics::check(&report)?;
    println!(
        "stuns={:?}; verdict hits (health before, damage)={:?}; then refused: {:?}",
        report.stuns, report.conditional.hits, report.conditional.refused
    );
    Ok(())
}

fn run_melee() -> Result<(), String> {
    use arena_headless::melee;
    println!("melee scenario (ADR 0099)");
    let report = melee::run(&arena_map::colosseum().layout)?;
    for (tick, event) in &report.log {
        println!("tick={tick}: {event:?}");
    }
    melee::check(&report)?;
    let ticks: Vec<u64> = report.swings.iter().map(|swing| swing.tick).collect();
    println!(
        "swings at ticks {ticks:?}; {:?} {:?} after the last; disarm {:?}; silence {:?}",
        melee::SWING_RESOURCE,
        report.swings.last().map(|swing| swing.resource),
        report.disarm,
        report.silence
    );
    Ok(())
}

fn run_area() -> Result<(), String> {
    use arena_headless::area;
    println!("area scenario (ADR 0100)");
    let report = area::run(&arena_map::colosseum().layout)?;
    for (tick, event) in &report.log {
        println!("tick={tick}: {event:?}");
    }
    area::check(&report)?;
    for cast in &report.casts {
        println!(
            "{} at tick {} reached (unit, amount) {:?}",
            cast.spell.key(),
            cast.tick,
            cast.reached
        );
    }
    Ok(())
}

fn run_ground() -> Result<(), String> {
    use arena_headless::ground;
    println!("ground scenario (ADR 0101)");
    let layout = arena_map::colosseum().layout;
    let report = ground::run(&layout)?;
    for (tick, event) in &report.log {
        println!("tick={tick}: {event:?}");
    }
    ground::check(&report, &layout)?;
    for cast in &report.casts {
        match cast.refused {
            Some(reason) => println!(
                "{} at {:?} (tick {}) refused: {reason:?}",
                cast.spell.key(),
                cast.point,
                cast.tick
            ),
            None => println!(
                "{} at {:?} (tick {}) reached (unit, amount) {:?}",
                cast.spell.key(),
                cast.point,
                cast.tick,
                cast.reached
            ),
        }
    }
    Ok(())
}

fn run_zones() -> Result<(), String> {
    use arena_headless::zones;
    println!("zone scenario (ADR 0102)");
    let layout = arena_map::colosseum().layout;
    let report = zones::run(&layout)?;
    for (tick, event) in &report.log {
        println!("tick={tick}: {event:?}");
    }
    zones::check(&report)?;
    println!(
        "flare cast at tick {} resolved at {:?} hitting (tick, unit, damage) {:?}",
        report.flare_cast, report.resolved, report.flare_hits
    );
    println!(
        "font cast at tick {} healed (tick, unit, amount) {:?}",
        report.font_cast, report.font_heals
    );
    Ok(())
}

fn run_shields() -> Result<(), String> {
    use arena_headless::shields;
    println!("shield scenario (ADR 0103)");
    let layout = arena_map::colosseum().layout;
    let report = shields::run(&layout)?;
    for (tick, event) in &report.log {
        println!("tick={tick}: {event:?}");
    }
    shields::check(&report)?;
    println!(
        "absorbed (unit, amount, shield, caster) {:?}; hits on 0 (actor, spell, health damage) {:?}",
        report.absorbed, report.hits
    );
    println!(
        "shields ended {:?}; refund on depletion {:?}; heals under the sear {:?}",
        report.ended, report.refund, report.heals
    );
    Ok(())
}

fn run_immunity() -> Result<(), String> {
    use arena_headless::immunity;
    println!("immunity scenario (ADR 0104)");
    let layout = arena_map::colosseum().layout;
    let report = immunity::run(&layout)?;
    for (tick, event) in &report.log {
        println!("tick={tick}: {event:?}");
    }
    immunity::check(&report)?;
    println!(
        "removed (actor, spell, aura) {:?}; immune (actor, target, source) {:?}",
        report.dispelled, report.immune
    );
    println!(
        "ended early {:?}; refused {:?}; parried {:?}",
        report.cancelled, report.rejected, report.parried
    );
    Ok(())
}

fn run_dispel() -> Result<(), String> {
    use arena_headless::dispel;
    println!("dispel scenario (ADR 0105)");
    let layout = arena_map::colosseum().layout;
    let report = dispel::run(&layout)?;
    for (tick, event) in &report.log {
        println!("tick={tick}: {event:?}");
    }
    dispel::check(&report)?;
    println!(
        "dispelled (actor, spell, aura) {:?}; per-removal heals {:?}",
        report.dispelled, report.heals
    );
    println!(
        "moved (caster, bearer, spell) {:?}; moved bleed pulses {}; refused {:?}",
        report.moved,
        report.bleeds.len(),
        report.immune
    );
    Ok(())
}

fn run_movement() -> Result<(), String> {
    use arena_headless::movement;
    println!("movement scenario (ADR 0106)");
    let layout = arena_map::colosseum().layout;
    let report = movement::run(&layout)?;
    for (tick, event) in &report.log {
        println!("tick={tick}: {event:?}");
    }
    movement::check(&report)?;
    println!(
        "displaced (actor, target, kind) {:?}; resisted (actor, target, reason) {:?}",
        report.displaced, report.resisted
    );
    Ok(())
}

fn run_schools() -> Result<(), String> {
    use arena_headless::schools;
    println!("schools scenario (ADR 0107)");
    let layout = arena_map::colosseum().layout;
    let report = schools::run(&layout)?;
    for (tick, event) in &report.log {
        println!("tick={tick}: {event:?}");
    }
    schools::check(&report)?;
    let named = |locks: &Vec<(arena_sim::schools::School, u32)>| {
        locks
            .iter()
            .map(|&(school, ticks)| format!("{} {ticks}", school.key()))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let locks: Vec<_> = report.locks.iter().map(named).collect();
    println!(
        "interrupts (actor, spell, by, lockout) {:?}; locks [{}]; refused {:?}",
        report.interrupts,
        locks.join("] then ["),
        report.rejected
    );
    Ok(())
}

fn run_resources() -> Result<(), String> {
    use arena_headless::resources;
    println!("resources scenario (ADR 0108)");
    let layout = arena_map::colosseum().layout;
    let report = resources::run(&layout)?;
    for (tick, event) in &report.log {
        println!("tick={tick}: {event:?}");
    }
    resources::check(&report)?;
    println!(
        "spent {} Momentum; sever {:?}; unit 0 (tick, Momentum, Blood, health) {:?}",
        report.spent, report.sever, report.track
    );
    Ok(())
}

fn run_summons() -> Result<(), String> {
    use arena_headless::summons;
    println!("summons scenario (ADR 0110)");
    let layout = arena_map::colosseum().layout;
    let report = summons::run(&layout)?;
    for (tick, event) in &report.log {
        println!("tick={tick}: {event:?}");
    }
    summons::check(&report)?;
    println!(
        "raised (owner, unit) {:?}; despawned {:?}; {} claws; killed {:?}; consumed {} for a shield of {:?}; refused {:?}",
        report.raised,
        report.despawned,
        report.claws.len(),
        report.killed,
        report.consumed,
        report.shield,
        report.rejected
    );
    Ok(())
}

fn run_stealth() -> Result<(), String> {
    use arena_headless::stealth;
    println!("stealth scenario (ADR 0112)");
    let layout = arena_map::colosseum().layout;
    let report = stealth::run(&layout)?;
    for (tick, event) in &report.log {
        println!("tick={tick}: {event:?}");
    }
    stealth::check(&report)?;
    println!(
        "veiled {}, kept {}; refused {:?}; Test Dusk plain {:?}, ambush {:?}; stealth {:?}; Momentum +{}",
        report.veiled,
        report.kept,
        report.rejected,
        report.plain,
        report.ambush,
        report.ended,
        report.gained
    );
    Ok(())
}

fn run_links() -> Result<(), String> {
    use arena_headless::links;
    println!("links scenario (ADR 0113)");
    let layout = arena_map::colosseum().layout;
    let report = links::run(&layout)?;
    for (tick, event) in &report.log {
        println!("tick={tick}: {event:?}");
    }
    links::check(&report)?;
    println!(
        "Pulse struck {} and moved {} to the caster; overheal {} flowed back; swapped to {:?}, Blood +{}; hooked {}, leeched {}; {} mm from the partner; bond {:?}",
        report.struck,
        report.redirected,
        report.overhealed,
        report.swapped,
        report.blood,
        report.hooked,
        report.leeched,
        report.walked_gap,
        report.ended
    );
    Ok(())
}

fn run_procs() -> Result<(), String> {
    use arena_headless::procs;
    println!("procs scenario (ADR 0114)");
    let layout = arena_map::colosseum().layout;
    let report = procs::run(&layout)?;
    for (tick, event) in &report.log {
        println!("tick={tick}: {event:?}");
    }
    procs::check(&report)?;
    println!(
        "Momentum +{}; lunged {} (cost {} Mana), Retort shield {}, tithe {}; Quickdraw instant {} for {}, splash {}, charges {:?} then {:?}; free Lunge {} then {:?}; Rally end healed {}",
        report.momentum,
        report.lunged,
        report.lunge_cost,
        report.retort_shield,
        report.tithe,
        report.instant,
        report.quickdraw,
        report.splash,
        report.charges,
        report.refused,
        report.free,
        report.after_free,
        report.rally_end
    );
    Ok(())
}

fn run_spread() -> Result<(), String> {
    use arena_headless::spread;
    println!("spread scenario (ADR 0116)");
    let layout = arena_map::colosseum().layout;
    let report = spread::run(&layout)?;
    for (tick, event) in &report.log {
        println!("tick={tick}: {event:?}");
    }
    spread::check(&report)?;
    println!(
        "jumps {:?}, Energy +{}; Rupture burst {:?} (expected {}), {} auras consumed, others keep theirs {}",
        report.jumps,
        report.energy,
        report.burst,
        report.expected_burst,
        report.consumed,
        report.others_keep
    );
    Ok(())
}

fn run_anchors() -> Result<(), String> {
    use arena_headless::anchors;
    println!("anchors scenario (ADR 0117)");
    let layout = arena_map::colosseum().layout;
    let report = anchors::run(&layout)?;
    for (tick, event) in &report.log {
        println!("tick={tick}: {event:?}");
    }
    anchors::check(&report)?;
    println!(
        "anchor changes {:?}; stepped to {:?}, Rift with the far Tear {:?}, rifted to {:?} (rooted {}), Collapse after {} ticks hit {} time(s), pulled to {:?}",
        report.changes,
        report.stepped_to,
        report.rift_refused,
        report.rifted_to,
        report.rooted,
        report.flare_ticks,
        report.collapse_hits,
        report.pulled_to
    );
    Ok(())
}

fn run_controls() -> Result<(), String> {
    use arena_headless::controls;
    println!("controls scenario (ADR 0118)");
    let layout = arena_map::colosseum().layout;
    let report = controls::run(&layout)?;
    for (tick, event) in &report.log {
        println!("tick={tick}: {event:?}");
    }
    controls::check(&report)?;
    println!(
        "held at {:?}, Pulse at the held {:?}; Swoon cured {} strain aura(s), moved {}; Startle broken by {:?}; Flask landed Test Fever {} time(s)",
        report.held_at,
        report.pulse_refused,
        report.cured,
        report.swoon_moved,
        report.startle_broken,
        report.flask_landings
    );
    Ok(())
}

fn run_gladiator() -> Result<(), String> {
    use arena_headless::gladiator;
    println!("Gladiator scenario (Phase 3 step b, ADR 0125)");
    let layout = arena_map::colosseum().layout;
    let report = gladiator::run(&layout)?;
    for (tick, step) in &report.steps {
        println!("tick={tick}: {step:?}");
    }
    gladiator::check(&report)?;
    println!(
        "Headlong +{} Momentum, stopped {} mm away; engaged {}, {} swing(s); Decapitate opener {}; Pulse under Grit {}; interrupted {}; stunned {}, Crowd-Pleaser {}; Draught {}; knocked back {}; Roar-empowered vault {}; slowed {}, Millwheel {} pulse(s); died {:?}; hash {:016x}",
        report.headlong_momentum,
        report.headlong_gap_mm,
        report.engaged,
        report.swings,
        report.opener,
        report.pulse_under_grit,
        report.interrupted,
        report.stunned,
        report.crowd_pleaser,
        report.draught,
        report.knocked_back,
        report.vault,
        report.slowed,
        report.millwheel,
        report.died,
        report.hash
    );
    Ok(())
}

fn run_nightblade() -> Result<(), String> {
    use arena_headless::nightblade;
    println!("Nightblade scenario (Phase 3 step b)");
    let layout = arena_map::colosseum().layout;
    let report = nightblade::run(&layout)?;
    for (tick, step) in &report.steps {
        println!("tick={tick}: {step:?}");
    }
    nightblade::check(&report)?;
    println!(
        "slipped veiled {} behind {}; ambush {} for {} Dread; engaged {}, {} swing(s); Hiltfall {} Dread for {} ticks; Moonless Twinfang {} Dread; Quiet Severance {} (shade {}), {} shade hit(s) of {} mirrored; Gloomscars {}, wound pulses {}; interrupted {}; Pulse under Crossed Blades {}; pinned {}, feared {}, unrooted {}, Pulse refused {}; Shade Pact moved {}, free slip {}; Pall {:?}; Feast {:?}; shrouded {}, Veil cooldown {}; Dusk Verdict {} Dread {:?}; died {:?}; hash {:016x}",
        report.slipped_veiled,
        report.slipped_behind,
        report.ambush_blow,
        report.ambush_dread,
        report.engaged,
        report.swings,
        report.hiltfall_spent,
        report.hiltfall_stun,
        report.moonless_dread,
        report.severance,
        report.severance_copy,
        report.shade_hits,
        report.mirrored,
        report.scars,
        report.rend_pulses,
        report.interrupted,
        report.pulse_under_guard,
        report.pinned,
        report.feared,
        report.unrooted,
        report.pulse_refused,
        report.pact_moved,
        report.free_slip,
        report.pall_covers,
        report.feast,
        report.shrouded,
        report.veil_cooldown,
        report.verdict,
        report.verdict_dread,
        report.died,
        report.hash
    );
    Ok(())
}

fn run_necromancer() -> Result<(), String> {
    use arena_headless::necromancer;
    println!("Necromancer scenario (Phase 3 step b)");
    let layout = arena_map::colosseum().layout;
    let report = necromancer::run(&layout)?;
    for (tick, step) in &report.steps {
        println!("tick={tick}: {step:?}");
    }
    necromancer::check(&report)?;
    println!(
        "Pallid Bolt {:?}; Souls from Soulwither {}; brand kept {}; Weight of Years {}%; Rend the Ward {:?}; hushed {}; Choir {}, Gravemire {}, Dread {}; Ashen Flight {}; Funeral March {}; Stitch {}; Grave Wardens {:?}; sealed {:?}; Gravetide {}, Crescent {}, unleashed {}; Clutching Dead {} ticks; Requiem Spike {}; Carrion Bloom {:?}; Ossuary Mantle {:?}; {} claws; died {:?}; hash {:016x}",
        report.bolt,
        report.pulse_souls,
        report.brand_kept,
        report.weighed,
        report.rent,
        report.hushed,
        report.choir,
        report.mired,
        report.dread,
        report.flown,
        report.marched,
        report.stitched,
        report.wardens,
        report.sealed,
        report.tide,
        report.crescent,
        report.unleashed,
        report.clutched,
        report.spike,
        report.bloom,
        report.mantle,
        report.claws,
        report.died,
        report.hash
    );
    Ok(())
}

fn run_plaguedoctor() -> Result<(), String> {
    use arena_headless::plaguedoctor;
    println!("PlagueDoctor scenario (Phase 3 step b)");
    let layout = arena_map::colosseum().layout;
    let report = plaguedoctor::run(&layout)?;
    for (tick, step) in &report.steps {
        println!("tick={tick}: {step:?}");
    }
    plaguedoctor::check(&report)?;
    println!(
        "Bile Needle {:?}; Toxic Dart pulse {:?}; Catching Fever {:?}; Virulent Load needle {}; Numbroot {}%; Lye Wash {}; Throat Needle {}; Tonic {}; Salts {}; Mithridate {}; Waxed Coat {}; Theriac {}; shrouded {}; Choke {}, Resin {}, Rigor {} ticks, Slumber {} (cured {}); Censer Vault {:?}; Fume Flask {:?}; Caustic Rupture {:?}; Mercy Dose {}; died {:?}; hash {:016x}",
        report.needle,
        report.dart_pulse,
        report.jumps,
        report.virulent,
        report.numbed,
        report.washed,
        report.needled,
        report.tonic,
        report.salts,
        report.mithridate,
        report.coat,
        report.theriac,
        report.shrouded,
        report.choked,
        report.rooted,
        report.stunned,
        report.slept,
        report.cured,
        report.vault,
        report.fumes,
        report.rupture,
        report.mercy,
        report.died,
        report.hash
    );
    Ok(())
}

fn run_riftcaller() -> Result<(), String> {
    use arena_headless::riftcaller;
    println!("Riftcaller scenario (Phase 3 step b)");
    let layout = arena_map::colosseum().layout;
    let report = riftcaller::run(&layout)?;
    for (tick, step) in &report.steps {
        println!("tick={tick}: {step:?}");
    }
    riftcaller::check(&report)?;
    println!(
        "Rift Bolt {:?}; {} Tears; slowed {}; Pocket Fold {} ticks; Lance in Seamrend {:?}; Seam Collapse {:?}; Ashfall {:?}; pared {}; interrupted {}; silenced {}; Elsewhere {}; Misplace {:?}; Repulse Seam {:?}; freed {}; Stepthrough {} mm; Warp Mantle {}; Reknit {}; {} Pulse(s) refused in Interstice; Crossing Seam {:?}; Bent Haven {}; Brimming {}, its Lance {}; Fold Shut {:?}; died {:?}; hash {:016x}",
        report.bolt,
        report.tears,
        report.slowed,
        report.stun,
        report.rent_lance,
        report.collapse,
        report.ashfall,
        report.pared,
        report.interrupted,
        report.silenced,
        report.elsewhere,
        report.misplace,
        report.repulse,
        report.freed,
        report.stepped,
        report.mantle,
        report.reknit,
        report.shut_away,
        report.swapped,
        report.haven,
        report.brimming,
        report.brim_lance,
        report.fold,
        report.died,
        report.hash
    );
    let again = riftcaller::run(&layout)?;
    if again != report {
        return Err("the Riftcaller scenario did not replay".into());
    }
    Ok(())
}

fn run_bloodbinder() -> Result<(), String> {
    use arena_headless::bloodbinder;
    println!("Bloodbinder scenario (Phase 3 step b)");
    let layout = arena_map::colosseum().layout;
    let report = bloodbinder::run(&layout)?;
    for (tick, step) in &report.steps {
        println!("tick={tick}: {step:?}");
    }
    bloodbinder::check(&report)?;
    println!(
        "Vein Hook {}; Kinbond part {}; Thinned Blood {}; Leaden Veins {}; Clotting Ward {}; Vital Offering {:?}; Crimson Font {:?}; shouldered {}; Communion shared {}; Red Wellspring {}; Exchanged Hearts {:?}; curdled {}; Heartseize {} ticks; swooned {}; Vertigo Bloom {}; Congealing Pool {}; Bursting Vessels {}; Coagulant Skin {}; Ichor Carapace {}; Reclaim {}; Quickened Pulse {}; Threadwalk {} mm; Opened Artery {}; Blood from health {}; died {:?}; hash {:016x}",
        report.hook,
        report.bonded,
        report.thinned,
        report.leaden,
        report.ward,
        report.offering,
        report.font,
        report.shouldered,
        report.shared,
        report.wellspring,
        report.hearts,
        report.curdled,
        report.seized,
        report.swooned,
        report.bloomed,
        report.pooled,
        report.vessels,
        report.skin,
        report.carapace,
        report.reclaimed,
        report.quickened,
        report.threadwalk,
        report.artery,
        report.blood_paid,
        report.died,
        report.hash
    );
    let again = bloodbinder::run(&layout)?;
    if again != report {
        return Err("the Bloodbinder scenario did not replay".into());
    }
    Ok(())
}

fn run_tidesinger() -> Result<(), String> {
    use arena_headless::tidesinger;
    println!("Tidesinger scenario (Phase 3 step b)");
    let layout = arena_map::colosseum().layout;
    let report = tidesinger::run(&layout)?;
    for (tick, step) in &report.steps {
        println!("tick={tick}: {step:?}");
    }
    tidesinger::check(&report)?;
    println!(
        "completed {:?}; healed {:?}; damage {:?}; controls {:?}; dispels {:?}; moved {:?}; Breakwater absorbed {}; drowned {}; sunk {}; Cadence peak {}; died {:?}; hash {:016x}",
        report.completed,
        report.healed,
        report.damage,
        report.controls,
        report.dispels,
        report.moved,
        report.absorbed,
        report.drowned,
        report.sunk,
        report.cadence_peak,
        report.died,
        report.hash
    );
    let again = tidesinger::run(&layout)?;
    if again != report {
        return Err("the Tidesinger scenario did not replay".into());
    }
    Ok(())
}

fn run_wildkeeper() -> Result<(), String> {
    use arena_headless::wildkeeper;
    println!("Wildkeeper scenario (Phase 3 step b)");
    let layout = arena_map::colosseum().layout;
    let report = wildkeeper::run(&layout)?;
    for (tick, step) in &report.steps {
        println!("tick={tick}: {step:?}");
    }
    wildkeeper::check(&report)?;
    println!(
        "Briarcut {:?}; Brambles {:?}; orders {:?}; {} bite(s), {} Harry slow(s), {} with essence; Sharp Bark {} from {:?}; gnawed {}; Bowl Over {} ticks; Pollen {}; Howl {}; venom drawn {}; Loping Stride {:?}; Heaving Roots {:?}; Stand Over {:?}; Seedbloom {:?}; Heartwood Mend {}; Sap Draught {}; Mossguard {}; Lichen Mantle {}; Pack Oath {:?}; Canopy {}; Trade Ground {:?}; Sink {:?}; died {:?}; hash {:016x}",
        report.briar,
        report.brambles,
        report.orders,
        report.bites,
        report.harried,
        report.bite_essence,
        report.barked,
        report.bark_reach,
        report.gnawed,
        report.stun,
        report.slept,
        report.feared,
        report.drawn,
        report.loped,
        report.heaved,
        report.stood,
        report.bloomed,
        report.mended,
        report.sapped,
        report.mossguard,
        report.mantle,
        report.oath,
        report.canopy,
        report.traded,
        report.sunk,
        report.died,
        report.hash
    );
    let again = wildkeeper::run(&layout)?;
    if again != report {
        return Err("the Wildkeeper scenario did not replay".into());
    }
    Ok(())
}

fn run_sunwarden() -> Result<(), String> {
    use arena_headless::sunwarden;
    println!("Sunwarden scenario (Phase 3 step b)");
    let layout = arena_map::colosseum().layout;
    let report = sunwarden::run(&layout)?;
    for (tick, step) in &report.steps {
        println!("tick={tick}: {step:?}");
    }
    sunwarden::check(&report)?;
    println!(
        "Chainvault {} Zeal, engaged {} at {} mm, {} swing(s); Anvilfall {} ticks; Crucible in the Vigil {} Zeal, opened {}; Searbrand in the Vigil {}; purged {}; interrupted {}; Pulse in Slagskin {}; Tempered Hide {}; unrooted {}; Chainsweep {:?}; disarmed {}; Chain Haul {:?} rooted {}; flashed {}; Ember Mend {:?}; cleansed {}; Rescue Chain {:?}; Hearthring {:?}; Sun Tithe {} to the ally, {} to itself; White Heat {}; Sundown {:?}; died {:?}; hash {:016x}",
        report.vault_zeal,
        report.engaged,
        report.engaged_gap,
        report.swings,
        report.stun,
        report.vigil_zeal,
        report.opened,
        report.vigil_brand,
        report.purged,
        report.interrupted,
        report.skin_pulse,
        report.hide,
        report.unrooted,
        report.sweep,
        report.disarmed,
        report.haul,
        report.haul_rooted,
        report.flashed,
        report.mend,
        report.cleansed,
        report.rescue,
        report.ring_covers,
        report.tithes_to_ally,
        report.tithes_to_me,
        report.white_heat,
        report.sundown,
        report.died,
        report.hash
    );
    Ok(())
}

/// Phase 3 step c (ADR 0126): each class with a built kit and its own bot
/// list plays bot vs bot, 1v1 and 2v2, against itself, the classes proved
/// before it and the default class over the proof's seeds; every match
/// must finish, and the runs of each team size must between them use every
/// ability of its kit that applies there (a teammate-only one in 2v2
/// alone). Wins and match lengths are printed for balance, never judged.
fn run_bot_proof() -> Result<(), String> {
    use arena_headless::bot_proof;
    use arena_sim::TICKS_PER_SECOND;
    println!(
        "bot proof (ADR 0126): {} matches per opponent, team size {:?} and seed, seeds {:?}",
        bot_proof::PROOF_MATCHES,
        bot_proof::PROOF_TEAM_SIZES,
        bot_proof::PROOF_SEEDS
    );
    let layout = arena_map::colosseum().layout;
    for (class, opponents) in bot_proof::PROOFS {
        let proof = bot_proof::run(&layout, class, opponents)?;
        for run in &proof.runs {
            let uses: Vec<String> = run
                .uses
                .iter()
                .map(|(ability, count)| format!("{ability} {count}"))
                .collect();
            println!(
                "{} vs {} {}v{} seed {}: {}/{} finished (wins {}-{}, mean {:.1} s), hash {:016x}; {}",
                class.id(),
                run.opponent.id(),
                run.team_size,
                run.team_size,
                run.seed,
                run.finished,
                bot_proof::PROOF_MATCHES,
                run.wins[0],
                run.wins[1],
                run.mean_ticks as f64 / TICKS_PER_SECOND as f64,
                run.state_hash,
                uses.join(", ")
            );
        }
        for size in bot_proof::PROOF_TEAM_SIZES {
            let totals: Vec<String> = proof
                .totals_in(size)
                .iter()
                .map(|(ability, count)| format!("{ability} {count}"))
                .collect();
            println!("{} {size}v{size} totals: {}", class.id(), totals.join(", "));
            if let Some((ability, count)) = proof.lowest_in(size) {
                println!("{} {size}v{size} least used: {ability} {count}", class.id());
            }
        }
        proof.check()?;
    }
    Ok(())
}

fn run_preparation() -> Result<(), String> {
    use arena_headless::preparation;
    println!("preparation scenario (ADR 0119)");
    let layout = arena_map::colosseum().layout;
    let report = preparation::run(&layout)?;
    for (tick, event) in &report.log {
        if *tick < report.preparation_ticks {
            println!("tick={tick}: {event:?}");
        }
    }
    preparation::check(&report)?;
    println!(
        "{} ticks behind the gates: {} friendly cast(s) {:?}, refusals {:?}, Pulse at an enemy {:?}, {} escaped, {} hit(s); reset at the round {}, {} buff(s) kept ({} short), {} ended as the gates opened, {} left their rooms",
        report.preparation_ticks,
        report.cast.len(),
        report.cast,
        report.refused,
        report.pulse_refused,
        report.escaped.len(),
        report.hits,
        report.reset,
        report.kept,
        report.short_kept,
        report.ended_at_round,
        report.left_rooms
    );
    Ok(())
}

fn run_channels() -> Result<(), String> {
    use arena_headless::channels;
    println!("channels scenario (ADR 0115)");
    let layout = arena_map::colosseum().layout;
    let report = channels::run(&layout)?;
    for (tick, event) in &report.log {
        println!("tick={tick}: {event:?}");
    }
    channels::check(&report)?;
    println!(
        "Millwheel {} pulses (completed {}), Floodtide {} heals (completed {}, cleansed {}, Energy +{}); bots broke {:?}; Draught press ended Millwheel {:?}, Draught on the move completed {}",
        report.millwheel_pulses,
        report.millwheel_completed,
        report.floodtide_heals,
        report.floodtide_completed,
        report.cleansed,
        report.energy,
        report.broken,
        report.pressed,
        report.draught_completed
    );
    Ok(())
}

fn run_companion() -> Result<(), String> {
    use arena_headless::companion;
    println!("companion scenario (ADR 0111)");
    let layout = arena_map::colosseum().layout;
    let report = companion::run(&layout)?;
    for (tick, event) in &report.log {
        println!("tick={tick}: {event:?}");
    }
    companion::check(&report)?;
    println!(
        "hound {:?}: {} bites; died at {:?}, regrew at {:?}; heal (gap mm, amount) {:?}; bowled {}; refused {:?}",
        report.hound,
        report.bites.len(),
        report.died_at,
        report.regrown_at,
        report.heal,
        report.bowled,
        report.rejected
    );
    Ok(())
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Mode, String> {
    let mut iter = args.into_iter().peekable();
    if iter.peek().is_none() {
        return Ok(Mode::ScriptedDuel);
    }
    if iter.peek().is_some_and(|first| first == "balance") {
        iter.next();
        return parse_balance(iter);
    }

    let mut config = HeadlessConfig::default();
    let mut map_path = None;
    let mut json = false;
    let mut saw_round_seconds = false;
    let mut saw_round_ticks = false;

    while let Some(arg) = iter.next() {
        let mut value = |name: &str| -> Result<String, String> {
            iter.next()
                .ok_or_else(|| format!("{name} needs a value\n{USAGE}"))
        };
        let number = |name: &str, text: String| -> Result<u64, String> {
            text.parse().map_err(|_| format!("invalid {name} {text}"))
        };
        match arg.as_str() {
            "-h" | "--help" => return Ok(Mode::Help),
            "--simulate" => {}
            "--matches" => {
                let raw = number("--matches", value("--matches")?)?;
                let parsed =
                    usize::try_from(raw).map_err(|_| format!("--matches out of range: {raw}"))?;
                if !(1..=MAX_HEADLESS_MATCHES).contains(&parsed) {
                    return Err(format!(
                        "--matches must be between 1 and {MAX_HEADLESS_MATCHES}, got {parsed}\n{USAGE}"
                    ));
                }
                config.matches = parsed;
            }
            "--team-size" => {
                let raw = number("--team-size", value("--team-size")?)?;
                let parsed =
                    usize::try_from(raw).map_err(|_| format!("--team-size out of range: {raw}"))?;
                if !(1..=MAX_TEAM).contains(&parsed) {
                    return Err(format!(
                        "--team-size must be between 1 and {MAX_TEAM}, got {parsed}\n{USAGE}"
                    ));
                }
                config.team_size = parsed;
            }
            "--round-seconds" => {
                if saw_round_ticks {
                    return Err(format!(
                        "--round-seconds and --round-ticks cannot be used together\n{USAGE}"
                    ));
                }
                let seconds = number("--round-seconds", value("--round-seconds")?)?;
                if !(1..=MAX_ROUND_SECONDS).contains(&seconds) {
                    return Err(format!(
                        "--round-seconds must be between 1 and {MAX_ROUND_SECONDS}, got {seconds}\n{USAGE}"
                    ));
                }
                config.round_ticks = seconds * TICKS_PER_SECOND;
                saw_round_seconds = true;
            }
            "--round-ticks" => {
                if saw_round_seconds {
                    return Err(format!(
                        "--round-seconds and --round-ticks cannot be used together\n{USAGE}"
                    ));
                }
                let ticks = number("--round-ticks", value("--round-ticks")?)?;
                if !(1..=MAX_ROUND_TICKS).contains(&ticks) {
                    return Err(format!(
                        "--round-ticks must be between 1 and {MAX_ROUND_TICKS}, got {ticks}\n{USAGE}"
                    ));
                }
                config.round_ticks = ticks;
                saw_round_ticks = true;
            }
            "--seed" => {
                config.seed = number("--seed", value("--seed")?)?;
            }
            "--map" => {
                map_path = Some(PathBuf::from(value("--map")?));
            }
            "--classes" => {
                let raw = value("--classes")?;
                let ids: Vec<&str> = raw.split(',').collect();
                let [team0, team1] = ids[..] else {
                    return Err(format!(
                        "--classes takes two class ids, team 0's and team 1's, got {raw}\n{USAGE}"
                    ));
                };
                let class = |id: &str| {
                    arena_sim::classes::Class::from_id(id)
                        .ok_or_else(|| format!("--classes: unknown class {id}\n{USAGE}"))
                };
                config.classes = [class(team0)?, class(team1)?];
            }
            "--per-match" => {
                config.include_per_match = true;
            }
            "--json" => {
                json = true;
            }
            other => return Err(format!("unknown argument {other}\n{USAGE}")),
        }
    }

    config.validate()?;
    Ok(Mode::Simulate {
        config,
        map_path,
        json,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn no_args_runs_scripted_duel_for_backwards_compatibility() {
        assert_eq!(parse_args(Vec::new()), Ok(Mode::ScriptedDuel));
        assert_eq!(parse_args(args(&["--help"])), Ok(Mode::Help));
    }

    #[test]
    fn simulation_flags_parse_and_validate_bounds() {
        let mode = parse_args(args(&[
            "--matches",
            "5",
            "--team-size",
            "3",
            "--round-seconds",
            "60",
            "--seed",
            "99",
            "--per-match",
            "--json",
        ]))
        .unwrap();
        match mode {
            Mode::Simulate {
                config,
                map_path,
                json,
            } => {
                assert_eq!(config.matches, 5);
                assert_eq!(config.team_size, 3);
                assert_eq!(config.round_ticks, 60 * TICKS_PER_SECOND);
                assert_eq!(config.seed, 99);
                assert!(config.include_per_match);
                assert!(map_path.is_none());
                assert!(json);
                assert_eq!(config.classes, [arena_sim::classes::Class::DEFAULT; 2]);
            }
            other => panic!("expected Simulate, got {other:?}"),
        }
        match parse_args(args(&["--classes", "plaguedoctor,test"])).unwrap() {
            Mode::Simulate { config, .. } => assert_eq!(
                config.classes,
                [
                    arena_sim::classes::Class::PlagueDoctor,
                    arena_sim::classes::Class::Test
                ]
            ),
            other => panic!("expected Simulate, got {other:?}"),
        }

        // Invalid bounds and conflicting options are rejected cleanly.
        for bad in [
            &["--matches", "0"][..],
            &["--matches", "10001"][..],
            &["--matches", "abc"][..],
            &["--team-size", "0"][..],
            &["--team-size", "4"][..],
            &["--round-seconds", "0"][..],
            &["--round-seconds", "1201"][..],
            &["--round-ticks", "0"][..],
            &["--round-ticks", "36001"][..],
            &["--round-seconds", "10", "--round-ticks", "300"][..],
            &["--round-ticks", "300", "--round-seconds", "10"][..],
            &["--map"][..],
            &["--unknown"][..],
            &["--seed"][..],
            &["--classes"][..],
            &["--classes", "test"][..],
            &["--classes", "test,paladin"][..],
            &["--classes", "test,test,test"][..],
        ] {
            assert!(parse_args(args(bad)).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn balance_arguments_parse() {
        use arena_headless::balance::BalanceConfig;
        use arena_sim::classes::Class;
        assert_eq!(
            parse_args(args(&["balance"])),
            Ok(Mode::Balance {
                config: BalanceConfig::default(),
                brief: false,
                out: None,
                csv: None,
            })
        );
        assert_eq!(parse_args(args(&["balance", "-h"])), Ok(Mode::BalanceHelp));
        // Both sides by default; --one-side keeps each cross pair once.
        let pairs_of = |list: &[&str]| match parse_args(args(list)).unwrap() {
            Mode::Balance { config, .. } => config.pairs,
            other => panic!("expected Balance, got {other:?}"),
        };
        assert_eq!(
            pairs_of(&["balance", "--classes", "gladiator,nightblade"]).len(),
            4
        );
        assert_eq!(
            pairs_of(&["balance", "--one-side", "--classes", "gladiator,nightblade"]),
            [
                [Class::Gladiator, Class::Gladiator],
                [Class::Gladiator, Class::Nightblade],
                [Class::Nightblade, Class::Nightblade]
            ]
        );
        let n = arena_headless::balance::playable().len();
        assert_eq!(pairs_of(&["balance", "--one-side"]).len(), n * (n + 1) / 2);
        match parse_args(args(&[
            "balance",
            "--pair",
            "nightblade,gladiator",
            "--classes",
            "test",
            "--sizes",
            "2",
            "--seeds",
            "3-4",
            "--matches",
            "2",
            "--jobs",
            "3",
            "--out",
            "report.md",
            "--csv",
            "report.csv",
            "--brief",
        ]))
        .unwrap()
        {
            Mode::Balance {
                config,
                brief,
                out,
                csv,
            } => {
                assert!(brief);
                assert_eq!(out, Some(PathBuf::from("report.md")));
                assert_eq!(csv, Some(PathBuf::from("report.csv")));
                assert_eq!(config.jobs, 3);
                assert_eq!(
                    config.pairs,
                    [
                        [Class::Nightblade, Class::Gladiator],
                        [Class::Test, Class::Test]
                    ]
                );
                assert_eq!(config.team_sizes, [2]);
                assert_eq!(config.seeds, [3, 4]);
                assert_eq!(config.matches, 2);
            }
            other => panic!("expected Balance, got {other:?}"),
        }
        for bad in [
            &["balance", "--pair", "test"][..],
            &["balance", "--classes", "paladin"][..],
            &["balance", "--sizes", "4"][..],
            &["balance", "--seeds", "x"][..],
            &["balance", "--matches", "0"][..],
            &["balance", "--jobs", "0"][..],
            &["balance", "--out"][..],
            &["balance", "--json"][..],
        ] {
            assert!(parse_args(args(bad)).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn load_map_handles_default_valid_missing_and_invalid_files() {
        let default_map = load_map(None).unwrap();
        assert_eq!(default_map.name, "Colosseum");

        let colosseum_path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/maps/colosseum.json");
        let loaded = load_map(Some(&colosseum_path)).unwrap();
        assert_eq!(loaded, default_map);

        let missing = load_map(Some(Path::new("/nonexistent/arena-map-missing.json")));
        assert!(missing.is_err());

        // Passing a non-map file (Cargo.toml) fails JSON/map validation cleanly.
        let invalid_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let invalid = load_map(Some(&invalid_path)).unwrap_err();
        assert!(invalid.contains("invalid map"), "{invalid}");
    }
}

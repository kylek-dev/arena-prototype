//! Does the number an actor has in the arena decide anything? A bot match
//! is played beside itself with every pair of seats renumbered (0 and
//! 1, 2 and 3, 4 and 5 trade), each body starting where it stood before and
//! led by the same bot with the same random numbers. The bots go by
//! no numbers and the rules resolve a tick at once, so the two matches must be the same one.

use arena_headless::policy::{Memory, Rng, decide};
use arena_sim::arena::{ActorInput, Arena, ArenaEvent, CastAction, Combatant};
use arena_sim::classes::Class;
use arena_sim::map::Layout;

/// Seats of the largest match here.
const SEATS: usize = 6;

/// The map with its start rooms' teams exchanged.
fn exchanged(json: &str) -> Layout {
    let mut map: serde_json::Value = serde_json::from_str(json).unwrap();
    for room in map["rooms"].as_array_mut().unwrap() {
        room["team"] = if room["team"] == "friendly" {
            "opposing"
        } else {
            "friendly"
        }
        .into();
    }
    arena_map::parse(&map.to_string()).unwrap().layout
}

fn renumbered(input: ActorInput) -> ActorInput {
    ActorInput {
        action: input.action.map(|action| match action {
            CastAction::Cast { spell, target } => CastAction::Cast {
                spell,
                target: target.map(|unit| unit ^ 1),
            },
            CastAction::Attack { target } => CastAction::Attack { target: target ^ 1 },
            other => other,
        }),
        selected: input.selected.map(|unit| unit.map(|unit| unit ^ 1)),
        ..input
    }
}

/// What a fighter is, with every unit it names put through `name`.
fn state(fighter: &Combatant, name: impl Fn(usize) -> usize) -> Vec<(&'static str, String)> {
    let mut auras: Vec<_> = fighter
        .auras
        .iter()
        .map(|aura| {
            (
                aura.spell.key(),
                aura.effect,
                name(aura.caster),
                aura.remaining_ticks,
                aura.amount,
            )
        })
        .collect();
    auras.sort();
    vec![
        ("health", fighter.health.to_string()),
        (
            "place",
            format!(
                "{:?} {} {:?}",
                fighter.position, fighter.height, fighter.facing
            ),
        ),
        ("auras", format!("{auras:?}")),
        ("resources", format!("{:?}", fighter.resources)),
        (
            "cooldowns",
            format!("{} {:?}", fighter.gcd_remaining, fighter.cooldowns),
        ),
        (
            "cast",
            format!(
                "{:?}",
                fighter.active_cast.map(|cast| (
                    cast.spell,
                    cast.target.map(&name),
                    cast.remaining_ticks
                ))
            ),
        ),
        (
            "swing",
            format!(
                "{} {:?}",
                fighter.swing_remaining,
                fighter.engaged.map(|e| name(e.actor))
            ),
        ),
        ("diminishing", format!("{:?}", fighter.diminishing)),
    ]
}

/// Plays a match of `class` against itself, and the same match renumbered,
/// up to its first random draw (the rules draw by actor number, which is
/// another draw and not a better one), and says where the two part.
fn parts(json: &str, class: Class, size: usize, seed: u64) -> Option<String> {
    let layouts = [arena_map::parse(json).unwrap().layout, exchanged(json)];
    let count = size * 2;
    let mut arenas = layouts.clone().map(|layout| {
        Arena::seated(layout, &vec![class; count])
            .unwrap()
            .with_round_limit(30 * 120)
            .unwrap()
    });
    let mut seeds = Rng::new(seed);
    let seeds: [u64; SEATS] = std::array::from_fn(|_| seeds.next_u64());
    // The bot of a body keeps its own random numbers under its new number.
    let mut rngs = [0, 1].map(|flip| seeds_of(&seeds, flip));
    let mut memories = layouts
        .each_ref()
        .map(|layout| std::array::from_fn::<Memory, SEATS, _>(|_| Memory::on(layout)));
    while arenas[0].result().is_none() {
        let tick = arenas[0].tick();
        let [inputs, others] = [0, 1].map(|side| {
            (0..count)
                .map(|actor| {
                    let (rng, memory) = (&mut rngs[side][actor], &mut memories[side][actor]);
                    decide(actor, tick, arenas[side].fighters(), rng, memory)
                })
                .collect::<Vec<ActorInput>>()
        });
        for actor in 0..count {
            let (input, other) = (renumbered(inputs[actor]), others[actor ^ 1]);
            if input != other {
                return Some(format!(
                    "tick {tick}, the bot of actor {actor} decides {input:?}, renumbered {other:?}"
                ));
            }
        }
        let events = arenas[0].advance(&inputs);
        arenas[1].advance(&others);
        if events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Dispelled { .. }))
        {
            return None;
        }
        for actor in 0..count {
            let one = state(&arenas[0].fighters()[actor], |unit| unit);
            let other = state(&arenas[1].fighters()[actor ^ 1], |unit| unit ^ 1);
            if one != other {
                return Some(format!(
                    "tick {tick}, the rules part at actor {actor}:\n{one:?}\n{other:?}"
                ));
            }
        }
    }
    None
}

fn seeds_of(seeds: &[u64; SEATS], flip: usize) -> [Rng; SEATS] {
    std::array::from_fn(|actor| Rng::new(seeds[actor ^ flip]))
}

#[test]
fn an_actors_number_decides_nothing() {
    let matches = std::env::var("MATCHES")
        .ok()
        .and_then(|matches| matches.parse().ok())
        .unwrap_or(2);
    for (map, json) in [
        (
            "colosseum",
            include_str!("../../../assets/maps/colosseum.json"),
        ),
        (
            "drowned-cathedral",
            include_str!("../../../assets/maps/drowned-cathedral.json"),
        ),
    ] {
        for class in ["nightblade", "gladiator", "riftcaller"] {
            let class = Class::from_id(class).unwrap();
            for size in [1, 3] {
                for seed in 0..matches {
                    if let Some(parted) = parts(json, class, size, seed) {
                        panic!("{map}, {} {size}v{size}, seed {seed}: {parted}", class.id());
                    }
                }
            }
        }
    }
}

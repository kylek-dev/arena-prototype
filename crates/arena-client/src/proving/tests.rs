//! What is drawn holds against the rules: a unit just inside a drawn edge
//! is hit by a real cast and one just outside is not, and the ground's file
//! describes a place that works.
use arena_sim::{
    area::Side,
    arena::{ArenaEvent, HALF_TURN, Rejection, Source},
};

use super::{
    marks::{Form, Mark},
    *,
};

const HOME: Position = Position { x: 0, z: 0 };
/// How far from a drawn edge the units stand (mm): under two hundredths of
/// a metre, a third of the line's width.
const NUDGE: f32 = 20.0;

fn open_floor() -> Layout {
    Layout {
        half_x: 60_000,
        half_z: 60_000,
        pillars: Vec::new(),
        rooms: Vec::new(),
        areas: Vec::new(),
        blocks: Vec::new(),
        rounds: Vec::new(),
        risen: Vec::new(),
    }
}

fn zone(class: Class) -> Arena {
    let mut arena = Arena::testing_zone(open_floor(), class, HOME, 0).unwrap();
    arena.set_cheats(
        0,
        Cheats {
            endless: true,
            ready: true,
            ..Cheats::default()
        },
    );
    arena
}

fn at(point: Vec2) -> Position {
    Position {
        x: (point.x * 1000.0).round() as i32,
        z: (point.y * 1000.0).round() as i32,
    }
}

/// The point of `mark`'s edge on the way out from `inside` along `way`.
fn rim(mark: &Mark, inside: Vec2, way: Vec2) -> Vec2 {
    let (mut near, mut far) = (0.0_f32, 60.0_f32);
    let edge = |reach: f32| mark.edge(at(inside + way * reach)).unwrap();
    assert!(edge(near) < 0.0 && edge(far) > 0.0);
    for _ in 0..40 {
        let middle = f32::midpoint(near, far);
        if edge(middle) < 0.0 {
            near = middle;
        } else {
            far = middle;
        }
    }
    inside + way * near
}

/// Whether the player's cast does anything to `unit`: a blow, an aura, a
/// push. `None` when the rules refuse the cast.
fn touches(arena: &mut Arena, action: CastAction, unit: usize) -> Option<bool> {
    let before = arena.fighters()[unit].clone();
    let mut input = ActorInput {
        action: Some(action),
        ..ActorInput::default()
    };
    let (mut landed, mut touched) = (false, false);
    for _ in 0..120 {
        landed |= arena
            .advance(&[input])
            .iter()
            .any(|event| matches!(event, ArenaEvent::CastCompleted { actor: 0, .. }));
        input = ActorInput::default();
        let now = &arena.fighters()[unit];
        touched |= now.health != before.health
            || now.auras != before.auras
            || now.motion != before.motion
            || now.position != before.position;
    }
    landed.then_some(touched)
}

#[test]
fn a_unit_just_inside_a_drawn_shape_is_hit_and_one_just_outside_is_not() {
    let mut checked = std::collections::BTreeMap::new();
    // The test kit too: it has a lane, a cone and circles that only harm.
    for class in offered().chain([Class::TestMelee]) {
        for &spell in &arena_sim::spells::class_kit(class).spells {
            let def = spell.spell();
            let Some(area) = &def.area else { continue };
            if area.affects != Side::Enemies
                || area.lingers()
                || def.channel.is_some()
                || matches!(area.shape, Shape::Chain { .. })
            {
                continue;
            }
            // Half its range ahead: a unit to aim at, or a point.
            let ahead = Position {
                x: 0,
                z: -(i32::from(def.range) / 2).max(i32::from(def.min_range) + 500),
            };
            let aims = !spell.targets_ground() && def.target == SpellTarget::Enemy;
            let point = spell.targets_ground().then_some(ahead);
            let action = |target| match point {
                Some(point) => CastAction::CastAt {
                    spell,
                    point,
                    turn: 0,
                },
                None => CastAction::Cast { spell, target },
            };
            // Somebody at `stands`, and whether the preview names them and
            // the real cast does something to them.
            let trial = |stands: Position| {
                let mut arena = zone(class);
                let aimed =
                    aims.then(|| arena.place_unit(false, Class::DEFAULT, ahead, 0).unwrap());
                let unit = arena.place_unit(false, Class::DEFAULT, stands, 0)?;
                let preview = arena.preview(0, spell, aimed, point)?;
                let named = preview.units.contains(&unit);
                Some((named, touches(&mut arena, action(aimed), unit)?))
            };
            let mut arena = zone(class);
            let aimed = aims.then(|| arena.place_unit(false, Class::DEFAULT, ahead, 0).unwrap());
            let preview = arena.preview(0, spell, aimed, point).unwrap();
            let Some((place, along, form)) = preview
                .places
                .first()
                .and_then(|place| marks::outline(area.shape, place))
            else {
                continue;
            };
            let mark = Mark::shape(place, along, form, LinearRgba::WHITE, 0.0);
            let inside = match form {
                Form::Cone { radius, .. } | Form::Ring { radius } => place + along * radius * 0.6,
                Form::Lane { length, .. } => place + along * length * 0.6,
                _ => unreachable!("an area is a circle, a cone or a lane"),
            };
            // One this set-up cannot cast, or that picks by more than place.
            if trial(at(inside)) != Some((true, true)) {
                continue;
            }
            for step in 0..16 {
                let way = Vec2::from_angle(step as f32 * std::f32::consts::TAU / 16.0 + 0.1);
                let rim = rim(&mark, inside, way);
                for reach in [-NUDGE, NUDGE] {
                    let stands = at(rim + way * reach / 1000.0);
                    let edge = mark.edge(stands).unwrap();
                    // On a body already there nobody can stand.
                    let Some(reached) = trial(stands) else {
                        continue;
                    };
                    assert_eq!(
                        reached,
                        (edge < 0.0, edge < 0.0),
                        "{} at {stands:?}, {edge} m from its edge",
                        def.name
                    );
                    *checked.entry(size(area.shape).0).or_insert(0) += 1;
                }
            }
        }
    }
    // Circles, cones and lanes were all cast for real.
    for kind in 0..3 {
        assert!(
            checked.get(&kind).is_some_and(|&count| count >= 12),
            "{checked:?}"
        );
    }
}

#[test]
fn a_target_is_in_range_up_to_the_drawn_ring_and_no_further() {
    let mut checked = BTreeSet::new();
    for class in offered() {
        for &spell in &arena_sim::spells::class_kit(class).spells {
            let def = spell.spell();
            if def.target != SpellTarget::Enemy || def.range == 0 {
                continue;
            }
            let mut arena = zone(class);
            let unit = arena
                .place_unit(false, Class::DEFAULT, Position { x: 0, z: -2_000 }, 0)
                .unwrap();
            let preview = arena.preview(0, spell, Some(unit), None).unwrap();
            for (range, outward) in [(preview.range, 1.0), (preview.min_range, -1.0)] {
                if range == 0 {
                    continue;
                }
                let ring = Mark::ring(Vec2::ZERO, range as f32 / 1000.0, LinearRgba::WHITE, 0.0);
                let way = Vec2::from_angle(-1.3);
                let rim = rim(&ring, Vec2::ZERO, way);
                for (nudge, allowed) in [(-NUDGE, true), (NUDGE, false)] {
                    if !arena.teleport(unit, at(rim + way * nudge * outward / 1000.0)) {
                        continue;
                    }
                    let reaches = match arena.can_cast(0, spell, Some(unit)) {
                        Ok(()) => true,
                        Err(Rejection::OutOfRange | Rejection::TooClose) => false,
                        // It needs more than a place: a pet, a stance.
                        Err(_) => continue,
                    };
                    assert_eq!(reaches, allowed, "{} at {range} mm", def.name);
                    checked.insert(range);
                }
            }
        }
    }
    assert!(checked.len() >= 6, "{checked:?}");
}

#[test]
fn a_swing_lands_inside_the_drawn_melee_arc_only() {
    let rules = CombatData::embedded().rules();
    let half_angle = arena_sim::area::half_angle_from_degrees(rules.melee_arc_degrees);
    let mark = Mark::shape(
        Vec2::ZERO,
        marks::toward(0),
        Form::Cone {
            radius: rules.melee_reach_mm as f32 / 1000.0,
            half_angle: marks::radians(half_angle),
        },
        LinearRgba::WHITE,
        0.0,
    );
    for bearing in [-80.0_f64, -30.0, 0.0, 45.0, 85.0, 100.0, 180.0] {
        let way = marks::toward(facing(bearing));
        for nudge in [-NUDGE, NUDGE] {
            let stands = at(way * (rules.melee_reach_mm as f32 + nudge) / 1000.0);
            let mut arena = zone(Class::Gladiator);
            let unit = arena.place_unit(false, Class::DEFAULT, stands, 0).unwrap();
            let mut hit = false;
            for tick in 0..120 {
                let events = arena.advance(&[ActorInput {
                    facing: Some(0),
                    selected: Some(Some(unit)),
                    action: (tick == 0).then_some(CastAction::Attack { target: unit }),
                    ..ActorInput::default()
                }]);
                hit |= events
                    .iter()
                    .any(|event| matches!(event, ArenaEvent::Hit { actor: 0, .. }));
            }
            assert_eq!(
                hit,
                mark.edge(stands).unwrap() < 0.0,
                "{bearing}° {nudge} mm"
            );
        }
    }
}

#[test]
fn the_ground_is_as_its_file_says() {
    let ground = Ground::get();
    let layout = ground.layout();
    // Sound but for the teams' rooms: nobody starts a match here.
    let faults = layout.validate().err().unwrap_or_default();
    let real: Vec<_> = faults
        .iter()
        .filter(|text| !text.contains("spawns"))
        .collect();
    assert!(real.is_empty(), "{real:?}");
    let (arena, zone) = Zone::open(Class::DEFAULT);
    let expected: u32 = ground
        .units
        .iter()
        .map(|unit| {
            1 + unit.round.as_ref().map_or(0, |round| round.count)
                + unit.row.as_ref().map_or(0, |row| row.count as u32 - 1)
        })
        .sum::<u32>()
        + ranges().len() as u32;
    assert_eq!(zone.units.len() as u32, expected, "everyone found a place");
    for unit in &zone.units {
        assert_eq!(
            arena.fighters()[unit.actor].position,
            unit.home,
            "{}",
            unit.name
        );
        assert!(!unit.name.contains(['"', '\\']));
    }
    let mut zone = arena.clone();
    for spot in &ground.spots {
        assert!(zone.teleport(0, place(spot.at)), "{}", spot.id);
        assert_eq!(zone.fighters()[0].height, 0);
    }
    // The hidden unit is out of sight from the pillar's spot, and the wall
    // stands between bodies only.
    let at = |id: &str| place(ground.spots.iter().find(|spot| spot.id == id).unwrap().at);
    let hidden = ground
        .units
        .iter()
        .find(|unit| unit.id == "hidden")
        .unwrap();
    assert!(!layout.line_of_sight(at("pillar"), place(hidden.at)));
    assert!(layout.line_of_sight(
        at("wall"),
        Position {
            x: 51_000,
            z: 20_000
        }
    ));
}

#[test]
fn a_ranged_dummy_stands_on_its_ring() {
    let (_, zone) = Zone::open(Class::DEFAULT);
    for range in ranges() {
        let name = length_text(range);
        let unit = zone.units.iter().find(|unit| unit.name == name).unwrap();
        let reach = i64::from(range);
        let away = HOME.distance_squared(unit.home);
        assert!(away <= reach * reach, "{name} is in range");
        assert!(away >= (reach - 3) * (reach - 3), "{name} is on the ring");
    }
}

#[test]
fn a_jump_reaches_the_ledge_and_not_the_wall() {
    let ground = Ground::get();
    for (id, climbs) in [("ledge", true), ("wall", false)] {
        let spot = ground.spots.iter().find(|spot| spot.id == id).unwrap();
        let mut arena =
            Arena::testing_zone(ground.layout(), Class::DEFAULT, place(spot.at), 0).unwrap();
        let mut highest = 0;
        for tick in 0..90 {
            arena.advance(&[ActorInput {
                movement: Some(Axes {
                    x: 0,
                    z: -AXIS_LIMIT,
                }),
                facing: Some(0),
                jump: tick % 10 == 0,
                ..ActorInput::default()
            }]);
            let player = &arena.fighters()[0];
            let top = arena.layout().top_at(player.position);
            if player.height == top {
                highest = highest.max(top);
            }
        }
        assert_eq!(highest > 0, climbs, "{id}");
    }
}

fn run(arena: &mut Arena, zone: &mut Zone, ticks: usize) -> Vec<ArenaEvent> {
    let mut events = Vec::new();
    for _ in 0..ticks {
        let mut inputs = vec![ActorInput::default()];
        zone.steer(arena, &mut inputs);
        events.extend(arena.advance(&inputs));
        zone.settle(arena);
    }
    events
}

#[test]
fn units_act_as_told_and_only_near_the_player() {
    let (mut arena, mut zone) = Zone::open(Class::DEFAULT);
    let unit = |zone: &Zone, name: &str| {
        zone.units
            .iter()
            .find(|unit| unit.name == name)
            .unwrap()
            .actor
    };
    let (attacker, caster) = (unit(&zone, "Attacker"), unit(&zone, "Caster"));
    let harmed = |events: &[ArenaEvent], by: usize| {
        events
            .iter()
            .any(|event| matches!(event, ArenaEvent::Hit { actor, target: 0, .. } if *actor == by))
    };
    // At the origin nobody troubles the player, and the strafer strafes.
    let strafer = unit(&zone, "Strafer");
    let mark = arena.fighters()[strafer].position;
    let events = run(&mut arena, &mut zone, 300);
    assert!(!harmed(&events, attacker) && !harmed(&events, caster));
    let mut furthest = 0;
    for _ in 0..90 {
        run(&mut arena, &mut zone, 1);
        let gone = arena.fighters()[strafer].position.x - mark.x;
        assert!(gone.abs() <= STRAFE_MM + 400, "{gone}");
        furthest = furthest.max(gone.abs());
    }
    assert!(furthest > STRAFE_MM / 2);
    // Beside each it acts.
    for (actor, off) in [(attacker, 5_000), (caster, 12_000)] {
        let home = zone.unit(actor).unwrap().home;
        arena.refresh_unit(0);
        assert!(arena.teleport(
            0,
            Position {
                x: home.x + off,
                z: home.z
            }
        ));
        let events = run(&mut arena, &mut zone, 300);
        assert!(harmed(&events, actor), "{:?}", zone.name(actor));
        // Held, it stops.
        arena.set_cheats(
            actor,
            Cheats {
                held: true,
                ..arena.cheats(actor).unwrap()
            },
        );
        run(&mut arena, &mut zone, 120);
        let events = run(&mut arena, &mut zone, 200);
        assert!(!harmed(&events, actor), "held");
    }
}

#[test]
fn a_moved_dummy_goes_back_to_its_exact_place() {
    let (mut arena, mut zone) = Zone::open(Class::DEFAULT);
    let unit = zone.units.iter().find(|unit| unit.name == "20 m").unwrap();
    let (actor, home) = (unit.actor, unit.home);
    let moved = Position {
        x: home.x + 1_700,
        z: home.z - 900,
    };
    assert!(arena.teleport(actor, moved));
    run(&mut arena, &mut zone, 120);
    assert_eq!(arena.fighters()[actor].position, home);
}

#[test]
fn the_panels_commands_parse() {
    let sent = r#"[{"do":"watch","on":true},{"do":"enter"},{"do":"spot","id":"cones"},
        {"do":"place","what":"dummy"},{"do":"place","what":null},
        {"do":"cheat","actor":0,"switch":"unhurt","on":true},
        {"do":"combat","actor":0,"on":null},{"do":"pace","percent":200},
        {"do":"health","actor":3,"value":20},{"do":"resource","actor":0,"index":1,"value":5},
        {"do":"floor","detail":"basic"},
        {"do":"look","actor":3,"look":"away"},{"do":"clearAuras","actor":0},
        {"do":"aura","actor":0,"caster":1,"spell":"x","effect":0},
        {"do":"does","actor":3,"does":"cast"},{"do":"overlay","layer":"bodies","on":true},
        {"do":"shape","spell":null},{"do":"step"},{"do":"speed","percent":10}]"#;
    let commands: Vec<Command> = serde_json::from_str(sent).unwrap();
    assert_eq!(commands.len(), 19);
}

#[test]
fn the_lists_and_bearings_are_as_the_compass_reads() {
    let lists = report::lists();
    assert!(lists["auras"].as_array().unwrap().len() > 20);
    assert_eq!(lists["spots"][0]["id"], "origin");
    for bearing in [0.0, 90.0, 180.0, 270.0] {
        assert!((report::bearing(facing(bearing)) - bearing).abs() < 0.1);
    }
    assert_eq!(report::bearing(HALF_TURN), 180.0);
}

#[test]
fn a_drawn_back_is_where_abilities_strike_from_behind() {
    // Dusk Verdict, against the badly hurt, is stronger from behind.
    let verdict = SpellId::from_key("dusk_verdict").unwrap();
    let blow = |stands: Position, turned: u16| {
        let mut arena = zone(Class::Nightblade);
        let unit = arena
            .place_unit(false, Class::DEFAULT, stands, turned)
            .unwrap();
        let hurt = Cheats {
            rest_health: Some(arena.fighters()[unit].max_health() / 5),
            ..Cheats::default()
        };
        assert!(arena.set_cheats(unit, hurt));
        let way = look(HOME, stands);
        assert!(arena.turn(0, way));
        // Every other second again, until a blow that is not a critical one.
        for tick in 0..1_200 {
            let events = arena.advance(&[ActorInput {
                facing: Some(way),
                action: (tick % 60 == 30).then_some(CastAction::Cast {
                    spell: verdict,
                    target: Some(unit),
                }),
                ..ActorInput::default()
            }]);
            for event in events {
                if let ArenaEvent::Hit {
                    actor: 0,
                    damage,
                    critical: false,
                    source: Source::Spell(cast),
                    ..
                } = event
                    && cast == verdict
                {
                    return damage;
                }
            }
        }
        panic!("the cast never landed");
    };
    let stands = Position { x: 0, z: -2_000 };
    // It looks along the player's own way: the player is right behind it.
    let (behind, front) = (blow(stands, 0), blow(stands, HALF_TURN));
    assert!(behind > front);
    let half = overlays::back_half_angle();
    for side in [-1.0, 1.0] {
        for (nudge, damage) in [(-0.01, behind), (0.01, front)] {
            let turned = binary_angle(side * (half + nudge));
            let [Some(back), _] = overlays::back_marks(marks::metres(stands), turned, 3.0) else {
                panic!("a back");
            };
            assert_eq!(back.edge(HOME).unwrap() < 0.0, damage == behind);
            assert_eq!(blow(stands, turned), damage, "{side} {nudge}");
        }
    }
}

#[test]
fn a_unit_turns_to_and_from_the_player_even_frozen() {
    let (mut arena, mut zone) = Zone::open(Class::DEFAULT);
    let index = zone
        .units
        .iter()
        .position(|unit| unit.name == "20 m")
        .unwrap();
    let (actor, facing) = (zone.units[index].actor, zone.units[index].facing);
    let held = Cheats {
        held: true,
        ..Cheats::default()
    };
    assert!(arena.set_cheats(actor, held));
    assert!(arena.teleport(
        0,
        Position {
            x: 9_000,
            z: -9_000
        }
    ));
    for (looks, faced) in [(Look::Toward, true), (Look::Away, false)] {
        zone.units[index].look = looks;
        run(&mut arena, &mut zone, 2);
        let fighters = arena.fighters();
        assert_eq!(
            arena_sim::arena::faces(&fighters[actor], fighters[0].position),
            faced
        );
    }
    arena.set_cheats(actor, Cheats::default());
    zone.units[index].look = Look::Keep;
    run(&mut arena, &mut zone, 2);
    assert_eq!(arena.fighters()[actor].facing, facing);
}

#[test]
fn overlays_and_readouts_are_off_in_every_live_match() {
    let panel = Panel::default();
    let (arena, zone) = Zone::open(Class::DEFAULT);
    let mut practice = Practice::of(arena);
    practice.zone = Some(zone);
    practice.selected = Some(1);
    assert!(overlays::allowed(&practice, false));
    let mut round = Practice::of(Arena::practice(arena_map::colosseum().layout, 1).unwrap());
    round.selected = Some(1);
    assert!(overlays::allowed(&round, false), "practice");
    assert!(!overlays::allowed(&round, true), "a live match");
    assert!(report::state(&round, &panel, true)["unit"].is_null());
    assert!(!report::state(&round, &panel, false)["unit"].is_null());
    let mut hub = Arena::hub();
    hub.join().unwrap();
    assert!(overlays::allowed(&Practice::of(hub), true), "the hub");
}

#[test]
fn the_drawings_words_are_legible_and_clear_of_each_other() {
    let cover = Ground::get().layout();
    for detail in [Detail::Basic, Detail::Full] {
        let marks = drawing::floor_marks(detail);
        let mut labels: Vec<(&str, Vec2, Vec2)> = Vec::new();
        let mut faults = Vec::new();
        for mark in &marks {
            let Mark::Label { at, text, .. } = mark else {
                continue;
            };
            for letter in text.chars().filter(|&letter| letter != ' ') {
                assert!(glyphs::cell(letter).is_some(), "{letter} in {text}");
            }
            let (min, max) = mark.words().unwrap();
            for (other, from, to) in &labels {
                if min.cmplt(*to).all() && max.cmpgt(*from).all() {
                    faults.push(format!("{text} over {other} at {at}"));
                }
            }
            let half = Ground::get().half_mm as f32 / 1000.0;
            if min.min_element() < -half || max.max_element() > half {
                faults.push(format!("{text} off the floor at {at}"));
            }
            for (from, to) in drawing::cover_sides(&cover.blocks, &cover.pillars) {
                if min.cmplt(to).all() && max.cmpgt(from).all() {
                    faults.push(format!("{text} under a block at {at}"));
                }
            }
            labels.push((text, min, max));
        }
        assert!(faults.is_empty(), "{detail:?}: {faults:#?}");
    }
    assert!(drawing::floor_marks(Detail::Off).is_empty());
}

#[test]
fn no_word_on_the_floor_touches_a_line() {
    for detail in [Detail::Basic, Detail::Full] {
        let marks = drawing::floor_marks(detail);
        let mut faults = Vec::new();
        for label in &marks {
            let (Mark::Label { text, at, .. }, Some(words)) = (label, label.words()) else {
                continue;
            };
            // A little inside the gap's edges, for rounding.
            let area = arrange::grown(words, arrange::PAD - 0.02);
            for line in &marks {
                let under = arrange::crossed(line, area);
                // A stretch that shows only while the label does not.
                let other = line.shows_near().is_some_and(|line| {
                    line.away
                        && label
                            .shows_near()
                            .is_some_and(|near| near.of == line.of && near.reach == line.reach)
                });
                if under > 0.0 && !other {
                    faults.push(format!("{text} at {at} over {under:.2} m of {line:?}"));
                }
            }
        }
        assert!(
            faults.is_empty(),
            "{detail:?}: {} {faults:#?}",
            faults.len()
        );
    }
}

#[test]
fn every_rings_distance_lies_by_its_dummy_in_sight_from_the_origin() {
    let ground = Ground::get();
    let dummies = drawing::fan_dummies(ground);
    for detail in [Detail::Basic, Detail::Full] {
        let marks = drawing::floor_marks(detail);
        let own: Vec<_> = marks.iter().filter(|mark| mark.of_dummy()).collect();
        assert_eq!(own.len(), dummies.len());
        for (mark, dummy) in own.iter().zip(&dummies) {
            let (Mark::Label { text, at, .. }, Some(words)) = (mark, mark.words()) else {
                panic!("a label");
            };
            assert!(at.distance(*dummy) <= drawing::ABOUT_DUMMY + 0.01);
            for &other in &dummies {
                let (from, to) = drawing::hidden_by(other);
                let area = arrange::grown(words, arrange::DUMMY - 0.01);
                assert!(arrange::inside(from, to, area).is_none(), "{text} hidden");
            }
        }
    }
}

#[test]
fn a_line_breaks_for_a_word_and_a_shape_is_never_broken() {
    let ink = LinearRgba::WHITE;
    let label = Mark::label(Vec2::new(0.0, -5.0), Vec2::NEG_Y, "5 m", 0.6, ink).roaming(0.0);
    let ring = Mark::ring(Vec2::ZERO, 5.0, ink, 0.0);
    let line = Mark::line(Vec2::new(-4.0, -5.0), Vec2::new(4.0, -5.0), 0.1, ink).unwrap();
    let taken = arrange::Taken {
        solid: Vec::new(),
        hidden: Vec::new(),
        half: 60.0,
    };
    let area = arrange::grown(label.words().unwrap(), 0.1);
    let whole = [ring.clone(), line.clone()];
    assert!(whole.iter().all(|mark| arrange::crossed(mark, area) > 1.0));
    let parts = arrange::arrange(vec![ring, line, label.clone()], &taken);
    assert_eq!(parts.len(), 5, "two halves of each and the label");
    let left: f32 = parts.iter().map(|mark| arrange::crossed(mark, area)).sum();
    assert_eq!(left, 0.0);
    // Beside the gap both run on along the same circle and line.
    let beside = Vec2::new(2.0, -(25.0_f32 - 4.0).sqrt());
    let near = (beside - 0.1, beside + 0.1);
    assert!(parts.iter().any(|mark| arrange::crossed(mark, near) > 0.1));

    // A label that may move leaves a cone whole and goes clear of it.
    let cone = Form::Cone {
        radius: 5.0,
        half_angle: 0.6,
    };
    let cone = Mark::shape(Vec2::ZERO, Vec2::NEG_Y, cone, ink, 0.05);
    let parts = arrange::arrange(vec![cone.clone(), label.roaming(1.2)], &taken);
    assert_eq!(parts[0], cone);
    let words = parts[1].words().unwrap();
    assert_eq!(arrange::crossed(&cone, arrange::grown(words, 0.1)), 0.0);
}

#[test]
fn the_default_floor_is_calm_and_shows_the_rest_near_its_station() {
    let overlays = overlays::Overlays::default();
    assert_eq!(overlays.floor, Detail::Basic);
    assert!(!overlays.shows(overlays::Layer::Backs));

    let words = |marks: &[Mark], always: bool| -> Vec<String> {
        let shown = marks.iter().filter_map(|mark| match mark {
            Mark::Label { text, near, .. } if near.is_none() == always => Some(text.clone()),
            _ => None,
        });
        shown.collect()
    };
    let calm = drawing::floor_marks(Detail::Basic);
    let names: Vec<_> = offered_spells()
        .map(|spell| spell.spell().name.to_uppercase())
        .collect();
    let from_afar = words(&calm, true);
    for text in &from_afar {
        assert!(!names.iter().any(|name| text.contains(name)), "{text}");
        assert!(!text.contains(','), "{text} at a crossing");
    }
    for range in ranges() {
        let text = length_text(range);
        assert_eq!(from_afar.iter().filter(|&other| *other == text).count(), 1);
    }
    assert!(!words(&calm, false).is_empty());

    // Every measure is whole from the spot one comes to its station from.
    let ground = Ground::get();
    for unit in &ground.units {
        let Some(spot) = ground.spots.iter().find(|spot| spot.id == unit.id) else {
            continue;
        };
        let (at, from) = (place(unit.at), marks::metres(place(spot.at)));
        let own = calm.iter().filter_map(|mark| match mark {
            Mark::Label {
                near: Some(near), ..
            } if near.of == marks::metres(at) => Some(near.reach),
            _ => None,
        });
        let own: Vec<_> = own.collect();
        assert!(!own.is_empty(), "{}", unit.id);
        for reach in own {
            assert!(from.distance(marks::metres(at)) <= reach * 0.75);
        }
    }

    // Full holds every mark at once.
    let full = drawing::floor_marks(Detail::Full);
    assert!(words(&full, false).is_empty());
}

/// The systems that settle which scene stands, on a fed connection.
struct Stage {
    app: App,
    _alone: std::sync::MutexGuard<'static, ()>,
}

/// What a frame draws.
#[derive(Debug, PartialEq)]
enum Scene {
    Arena,
    Hub,
    Zone,
}

impl Stage {
    fn new() -> Self {
        let alone = platform::NETWORK_TESTS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *platform::NETWORK.lock().unwrap() = None;
        let mut app = App::new();
        app.insert_resource(Practice::new(&arena_map::colosseum(), 1))
            .init_resource::<Net>()
            .init_resource::<Orbit>()
            .init_resource::<crate::SpectatorCamera>()
            .init_resource::<crate::ActiveMap>()
            .insert_resource(Time::<Real>::default())
            .insert_resource(Time::<Fixed>::from_hz(30.0))
            .init_resource::<crate::hub::Hub>()
            .init_resource::<Panel>()
            .init_resource::<scene::Ink>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Assets<crate::water::WaterMaterial>>()
            .init_resource::<Assets<crate::haze::ShaftMaterial>>()
            .init_resource::<Assets<crate::vapour::VapourMaterial>>()
            .init_resource::<Assets<scene::InkMaterial>>()
            .add_systems(
                PreUpdate,
                (
                    crate::network::receive::network_receive,
                    arrive,
                    crate::hub::venue,
                    make_ink,
                    stage,
                )
                    .chain(),
            );
        app.insert_resource(crate::hub::HubAssets::new());
        app.world_mut()
            .spawn((crate::venue::VenueEntity, Visibility::Inherited));
        Self { app, _alone: alone }
    }

    /// One frame on connection `generation`, none for no connection; the
    /// first of a hub world brings its `Welcome`.
    fn frame(&mut self, generation: Option<u32>, welcome: bool) -> Scene {
        let hub = arena_protocol::ServerMessage::Welcome(arena_protocol::Welcome {
            protocol: arena_protocol::PROTOCOL_VERSION,
            actor: 0,
            team_size: 0,
            tick: 1,
            tick_rate: 30,
            round_ticks: arena_sim::arena::MAX_ROUND_TICKS,
            preparation_ticks: 0,
            rules: arena_protocol::RULES_VERSION,
            data: arena_protocol::data_version(),
            map: 0,
            spectator: false,
            hub: true,
        });
        let frames = welcome.then(|| hub.encode()).into_iter().collect();
        *platform::NETWORK.lock().unwrap() =
            generation.map(|generation| crate::network::Feed { generation, frames });
        let world = self.app.world_mut();
        world.run_schedule(PreUpdate);
        let venue = world
            .query_filtered::<&Visibility, With<crate::venue::VenueEntity>>()
            .single(world)
            .unwrap();
        let arena = *venue != Visibility::Hidden;
        let hub = world
            .query_filtered::<(), With<crate::hub::Plaza>>()
            .iter(world)
            .count()
            > 0;
        let zone = world
            .query_filtered::<(), With<ZoneEntity>>()
            .iter(world)
            .count()
            > 0;
        match (arena, hub, zone) {
            (true, false, false) => Scene::Arena,
            (false, true, false) => Scene::Hub,
            (false, false, true) => Scene::Zone,
            other => panic!("arena, hub, zone: {other:?}"),
        }
    }

    /// The panel's button, `now` seconds in.
    fn ask(&mut self, now: f64) {
        self.app
            .world_mut()
            .resource_scope(|world, mut panel: Mut<Panel>| {
                let net = world.resource::<Net>();
                panel.enter_after(net.session.as_ref().unwrap(), now);
            });
    }

    fn waiting(&self) -> bool {
        self.app.world().resource::<Panel>().entering.is_some()
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        *platform::NETWORK.lock().unwrap() = None;
    }
}

#[test]
fn the_arena_never_shows_between_the_hub_and_the_zone() {
    let mut stage = Stage::new();
    assert_eq!(stage.frame(None, false), Scene::Arena);
    assert_eq!(stage.frame(Some(1), true), Scene::Hub);
    stage.ask(0.0);
    // The connection may take a few frames to close.
    assert_eq!(stage.frame(Some(1), false), Scene::Hub);
    assert_eq!(stage.frame(None, false), Scene::Zone);
    assert!(!stage.waiting());
    assert_eq!(stage.frame(None, false), Scene::Zone);
    // And back: the zone stands until the hub does.
    assert_eq!(stage.frame(Some(2), false), Scene::Zone);
    assert_eq!(stage.frame(Some(2), false), Scene::Zone);
    assert_eq!(stage.frame(Some(2), true), Scene::Hub);
    assert!(stage.app.world().resource::<Practice>().zone.is_none());
}

#[test]
fn a_hub_that_never_answers_leaves_the_zone_standing() {
    let mut stage = Stage::new();
    stage.frame(Some(1), true);
    stage.ask(0.0);
    assert_eq!(stage.frame(None, false), Scene::Zone);
    assert_eq!(stage.frame(Some(2), false), Scene::Zone);
    assert_eq!(stage.frame(None, false), Scene::Zone);
    assert!(stage.app.world().resource::<Practice>().zone.is_some());
}

#[test]
fn a_zone_asked_for_is_forgotten_when_another_world_comes_first_or_never_ends() {
    // Another connection took the hub's place.
    let mut stage = Stage::new();
    stage.frame(Some(1), true);
    stage.ask(0.0);
    assert_eq!(stage.frame(Some(2), true), Scene::Hub);
    assert!(!stage.waiting());
    assert_eq!(stage.frame(None, false), Scene::Arena);
    drop(stage);

    // The connection does not close: given up in time.
    let mut stage = Stage::new();
    stage.frame(Some(1), true);
    stage.ask(-LEAVING - 1.0);
    assert_eq!(stage.frame(Some(1), false), Scene::Hub);
    assert!(!stage.waiting());
    drop(stage);

    // The panel was closed first.
    let mut stage = Stage::new();
    stage.frame(Some(1), true);
    stage.ask(0.0);
    stage.app.world_mut().resource_mut::<Panel>().watch(false);
    assert_eq!(stage.frame(None, false), Scene::Arena);
    drop(stage);

    // A match is not left for it.
    let mut stage = Stage::new();
    stage.frame(Some(1), false);
    stage.ask(0.0);
    assert!(!stage.waiting());
}

#[test]
fn placing_ends_with_the_zone_and_takes_no_click_after_it() {
    let mut panel = Panel {
        placing: Some(Placing::Dummy),
        ..Panel::default()
    };
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    enter(&mut practice, &mut Orbit::default());
    assert!(panel.places(&practice));
    let left = Practice::new(&arena_map::colosseum(), 1);
    assert!(!panel.places(&left));
    // Nor when the zone is opened again.
    assert!(!panel.places(&practice));
}

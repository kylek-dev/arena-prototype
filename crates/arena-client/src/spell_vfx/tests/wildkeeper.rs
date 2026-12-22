//! The Wildkeeper's looks, its hound's looks and orders, and clips (Phase 3
//! step e).
use super::*;
use crate::ground_areas::{self, Footprint};
use arena_sim::arena::{ArenaCommand, Position};
use arena_sim::summons::{Order, UNTIL_REPLACED};

const WILDKEEPER: Class = Class::Wildkeeper;

/// Four Wildkeepers, two a side (actors 0 and 2 the player's team), and
/// their hounds raised as the round starts.
fn wildkeepers() -> Practice {
    let mut practice = Practice::new(&arena_map::colosseum(), 2);
    practice.arena = Arena::seated(arena_map::colosseum().layout, &[WILDKEEPER; 4]).unwrap();
    practice.arena.set_auto_attacks(false);
    practice
}

/// The hound `owner` holds.
fn hound_of(practice: &Practice, owner: usize) -> usize {
    practice
        .arena
        .fighters()
        .iter()
        .position(|fighter| fighter.unit.is_some_and(|unit| unit.owner == owner))
        .unwrap_or_else(|| panic!("the hound of {owner}"))
}

/// `practice`'s arena with `change` made to its fighters.
fn changed(practice: &mut Practice, change: impl FnOnce(&mut [arena_sim::arena::Combatant])) {
    let tick = practice.arena.tick();
    let mut fighters = practice.arena.fighters().to_vec();
    change(&mut fighters);
    practice.arena = Arena::restore(practice.arena.layout().clone(), tick, fighters, None).unwrap();
    practice.arena.set_auto_attacks(false);
}

/// The hound at `hound` given `order` until another.
fn ordered(practice: &mut Practice, hound: usize, order: Order) {
    changed(practice, |fighters| {
        let unit = fighters[hound].unit.as_mut().unwrap();
        unit.order = order;
        // A heel order is the free one (ADR 0111), with nothing to last.
        unit.order_until = if order == Order::Free {
            0
        } else {
            UNTIL_REPLACED
        };
    });
}

/// One frame with every unit drawn where the arena holds it; the vertices
/// drawn.
fn vertices(practice: &mut Practice) -> usize {
    let mut drawn = drawn_at(&practice.arena);
    let mut out = Geometry::default();
    build(
        practice,
        registry(),
        &mut drawn,
        view(),
        (0.0, 0.0),
        &mut out,
    );
    out.positions.len()
}

/// The Wildkeeper's abilities, Harry's bite (a passive with a look of its
/// own) included.
fn looked() -> Vec<&'static arena_sim::data::AbilityData> {
    let class = CombatData::embedded().class("wildkeeper").unwrap();
    class.abilities.iter().collect()
}

/// The swatches its looks may use: a pale lichen (leaf-6, -7), pollen or
/// sap gold (gold-5, -6) or pale heartwood (sand-7) core over a deep moss
/// shade (leaf-1), amber sap (gold-3) or black bark (night-5); never the
/// PlagueDoctor's mid-green glows (leaf-2 to -4), teal, sky, cerulean or
/// arcane.
fn wood_core(swatch: &str) -> bool {
    ["leaf-6", "leaf-7", "gold-5", "gold-6", "sand-7"].contains(&swatch)
}
fn wood_glow(swatch: &str) -> bool {
    ["leaf-1", "gold-3", "night-5"].contains(&swatch)
}

/// The hound commands: the hound acts, so nothing flies from the keeper.
const COMMANDS: [&str; 6] = [
    "sharp_bark",
    "bowl_over",
    "bristling_howl",
    "send_the_hound",
    "gnaw_away",
    "stand_over",
];

#[test]
fn every_wildkeeper_ability_has_its_own_look_in_woodland_colours_without_brown() {
    let data = CombatData::embedded();
    let class = data.class("wildkeeper").unwrap();
    let file: registry::File = toml::from_str(EMBEDDED).unwrap();
    let others: Vec<&str> = data
        .classes()
        .iter()
        .filter(|other| other.id != class.id)
        .flat_map(|other| other.abilities.iter())
        .filter_map(|ability| ability.vfx_id.as_deref())
        .collect();
    let mut seen = Vec::new();
    for ability in looked() {
        let id = ability.id.as_str();
        let look = registry().look(spell(id));
        assert!(!look.fallback, "{id} names its look");
        assert!(!SHARED.contains(&look.id.as_str()), "{id}: {}", look.id);
        assert!(!others.contains(&look.id.as_str()), "{id}: {}", look.id);
        assert!(!seen.contains(&look.id), "{id} shares {}", look.id);
        seen.push(look.id.clone());
        let tint = look.parts.tint.clone().unwrap();
        assert!(not_brown(&tint.core) && not_brown(&tint.glow), "{id}");
        assert!(
            wood_core(&tint.core) && wood_glow(&tint.glow),
            "{id}: {} {}",
            tint.core,
            tint.glow
        );
        // A caster: every spell and command gestures (a call to the
        // hound); the sink, the swap and the lope play none, nor does the
        // hound's bite (a passive).
        let clip = look.parts.clip;
        match id {
            "sink_to_the_roots" | "trade_ground" | "loping_stride" | "harry_bite" => {
                assert_eq!(clip, None, "{id}");
            }
            _ => assert_eq!(clip, Some(ClipName::Cast), "{id}"),
        }
        if COMMANDS.contains(&id) {
            assert!(look.parts.projectile.is_none(), "{id}: the hound acts");
        }
    }
    assert_eq!(seen.len(), 22, "21 abilities and Harry's bite");
    // Empty-handed and swingless: a caster with no weapon of its own.
    assert!(registry().swing(WILDKEEPER).is_none());
    assert!(registry().weapon(WILDKEEPER).is_none());
    assert!(!file.classes.contains_key("wildkeeper"));
}

/// The Wildkeeper's lasting marks are told apart from every other playable
/// class's (the PlagueDoctor's greens above all). See [`marks_apart`].
#[test]
fn the_wildkeepers_marks_are_not_confused_with_another_classs() {
    marks_apart("wildkeeper", 12);
}

#[test]
fn the_wildkeepers_signature_looks_have_the_parts_its_kit_file_describes() {
    let look = |id: &str| registry().look(spell(id)).clone();
    // The hound's leaps, the swap, the rise beside the hound and the
    // thrown enemies leave ribbons or streaks; Stand Over's also carries
    // its link's pulse.
    for id in [
        "bowl_over",
        "stand_over",
        "trade_ground",
        "sink_to_the_roots",
        "heaving_roots",
    ] {
        assert!(look(id).parts.trail.is_some(), "{id}");
    }
    // Heaving Roots: a ring of roots swept all round, low at the feet.
    let roots = look("heaving_roots").parts.swing.unwrap();
    assert!(roots.arc >= 360.0 && roots.height <= 0.5 && roots.spin == 0.0);
    // Ground glyphs: Pack Oath's moss ring, Bristling Howl's telegraph
    // (brightest in its warning, dim after), Sheltering Canopy's leaves,
    // shown while it is cast; each its own number of points.
    let (oath, howl, canopy) = (
        look("pack_oath").parts.ground.unwrap(),
        look("bristling_howl").parts.ground.unwrap(),
        look("sheltering_canopy").parts.ground.unwrap(),
    );
    assert!(howl.phases[1] > howl.phases[0] && howl.phases[1] > howl.phases[2]);
    assert!(canopy.phases[0] >= 1.0 && oath.phases[2] >= 1.0);
    assert!(oath.points != howl.points && howl.points != canopy.points);
    // Heartwood Mend is the largest heal burst; Gnaw Away's shatter the
    // widest of the kit.
    let mend = look("heartwood_mend").parts.impact.unwrap();
    for id in [
        "seedbloom",
        "sap_draught",
        "draw_out_the_venom",
        "stand_over",
    ] {
        assert!(look(id).parts.impact.unwrap().size < mend.size, "{id}");
    }
    let gnaw = look("gnaw_away").parts.impact.unwrap().shards;
    for ability in looked() {
        if let Some(impact) = look(&ability.id).parts.impact {
            assert!(impact.shards <= gnaw, "{}", ability.id);
        }
    }
    // The controls: Bowl Over's quick stun ring over the head, the
    // pollen's dim rocking sleep at the head, the howl's fear whirling backwards, the
    // roots and Harry's slow at the feet.
    let (stun, sleep, fear, rooted, harry) = (
        look("bowl_over").parts.aura.unwrap(),
        look("drowsing_pollen").parts.aura.unwrap(),
        look("bristling_howl").parts.aura.unwrap(),
        look("heaving_roots").parts.aura.unwrap(),
        look("harry_bite").parts.aura.unwrap(),
    );
    assert!(stun.spin > 0.5 && stun.height > 1.6);
    assert!(sleep.brightness <= 1.0 && sleep.bob >= 0.3 && sleep.height > 1.6);
    assert!(fear.spin < 0.0);
    assert!(rooted.height <= 0.1 && rooted.spin == 0.0);
    assert!(harry.height <= 0.1 && harry.spin < 0.0);
    // Sink to the Roots: the kit's widest still bed of motes at the feet.
    let bed = look("sink_to_the_roots").parts.aura.unwrap();
    assert!(bed.height <= 0.05 && bed.bob == 0.0);
    for ability in looked() {
        if let Some(aura) = look(&ability.id).parts.aura {
            assert!(aura.motes <= bed.motes, "{}", ability.id);
        }
    }
}

/// The hound's own looks (its `units` entry): a bite, a regrowth, lichen
/// eyes, and its orders' marks, all in the class's colours.
#[test]
fn the_hound_bites_regrows_and_marks_its_orders_in_woodland_colours() {
    let kind = SummonId::named("rootbound_hound").unwrap();
    let looks = registry().unit(kind).unwrap();
    let bite = looks.swing.as_ref().unwrap();
    assert!(bite.parts.swing.is_some() && bite.parts.impact.is_some());
    assert_eq!(bite.parts.clip, Some(ClipName::Attack));
    assert!(looks.rise.as_ref().unwrap().parts.impact.is_some());
    let eyes = looks.body.as_ref().unwrap().parts.aura.unwrap();
    assert_eq!(eyes.motes, 2);
    for look in [&looks.guard, &looks.harry] {
        let look = look.as_ref().unwrap();
        assert!(look.parts.aura.is_some() && look.parts.impact.is_some());
    }
    assert!(looks.heel.as_ref().unwrap().parts.impact.is_some());
    // Guard rings the ally's waist, Harry snaps at the enemy's feet the
    // other way.
    let (guard, harry) = (
        looks.guard.as_ref().unwrap().parts.aura.unwrap(),
        looks.harry.as_ref().unwrap().parts.aura.unwrap(),
    );
    assert!(guard.spin > 0.0 && harry.spin < 0.0 && harry.height < guard.height);
    for look in [
        &looks.swing,
        &looks.rise,
        &looks.body,
        &looks.guard,
        &looks.harry,
        &looks.heel,
    ] {
        let look = look.as_ref().unwrap();
        let tint = look.parts.tint.clone().unwrap();
        assert!(
            wood_core(&tint.core) && wood_glow(&tint.glow),
            "{}: {tint:?}",
            look.id
        );
    }
}

/// The hound's order shows above it to everyone (the kit: "Its order is
/// shown above it"): Guard's sign and Harry's, whoever's hound it is, an
/// enemy's too. Its keeper also sees a ring on the unit the order marks,
/// unless that unit is hidden from them; nobody else does.
#[test]
fn the_hounds_order_shows_above_it_to_everyone_and_marks_its_unit_for_its_keeper() {
    let kind = SummonId::named("rootbound_hound").unwrap();
    let looks = registry().unit(kind).unwrap();
    let motes =
        |look: &Option<registry::Look>| look.as_ref().unwrap().parts.aura.unwrap().motes as usize;
    let (guard, harry) = (motes(&looks.guard), motes(&looks.harry));
    let (guard_sign, harry_sign) = (motes(&looks.guard_sign), motes(&looks.harry_sign));
    let base = wildkeepers;
    let (mine, theirs) = {
        let practice = base();
        (hound_of(&practice, 0), hound_of(&practice, 1))
    };
    // At heel: no sign and no ring.
    let at_heel = vertices(&mut base());
    // Guarding the ally: Guard's sign above the hound and its ring on the
    // ally, each a whole number of diamonds.
    let mut practice = base();
    ordered(&mut practice, mine, Order::Guard { ally: 2 });
    let guarded = vertices(&mut practice) - at_heel;
    let per = guarded / (guard + guard_sign);
    assert!(
        per > 0 && guarded == per * (guard + guard_sign),
        "{guarded}"
    );
    // Harrying an enemy: Harry's sign and its ring on the enemy.
    let mut practice = base();
    ordered(&mut practice, mine, Order::Attack { target: 1 });
    assert_eq!(
        vertices(&mut practice) - at_heel,
        per * (harry + harry_sign)
    );
    // An enemy keeper's hound harrying the player: its sign shows here
    // too, and no ring.
    let mut practice = base();
    ordered(&mut practice, theirs, Order::Attack { target: 0 });
    assert_eq!(vertices(&mut practice) - at_heel, per * harry_sign);
    let mut practice = base();
    ordered(&mut practice, theirs, Order::Guard { ally: 3 });
    assert_eq!(vertices(&mut practice) - at_heel, per * guard_sign);
    // The harried enemy hidden from the keeper: the sign, no ring.
    let mut hidden = base();
    ordered(&mut hidden, mine, Order::Attack { target: 1 });
    hidden.hidden = vec![false; hidden.arena.fighters().len()];
    hidden.hidden[1] = true;
    let mut plain = base();
    plain.hidden = hidden.hidden.clone();
    assert_eq!(
        vertices(&mut hidden),
        vertices(&mut plain) + per * harry_sign
    );
    // The hound hidden: neither.
    let mut hidden = base();
    ordered(&mut hidden, theirs, Order::Attack { target: 0 });
    hidden.hidden = vec![false; hidden.arena.fighters().len()];
    hidden.hidden[theirs] = true;
    let mut plain = base();
    plain.hidden = hidden.hidden.clone();
    assert_eq!(vertices(&mut hidden), vertices(&mut plain));
}

/// Each new order of the keeper's hound bursts its look once, on the unit
/// it marks: Harry on the enemy, Guard on the ally, Heel on the hound;
/// never for an enemy's hound or the first sight of a hound.
#[test]
fn a_new_order_bursts_once_on_the_unit_it_marks() {
    let kind = SummonId::named("rootbound_hound").unwrap();
    let mut practice = wildkeepers();
    let (mine, theirs) = (hound_of(&practice, 0), hound_of(&practice, 1));
    let bursts = |practice: &Practice| -> Vec<(usize, Of)> {
        practice
            .vfx
            .impacts
            .iter()
            .filter(|impact| matches!(impact.of, Of::Order(..)))
            .map(|impact| (impact.unit, impact.of))
            .collect()
    };
    // First sight: noted, unburst.
    vertices(&mut practice);
    assert!(bursts(&practice).is_empty());
    ordered(&mut practice, mine, Order::Attack { target: 1 });
    vertices(&mut practice);
    assert_eq!(bursts(&practice), [(1, Of::Order(kind, Cue::Harry))]);
    // The same order again draws nothing more.
    practice.vfx.impacts.clear();
    vertices(&mut practice);
    assert!(bursts(&practice).is_empty());
    ordered(&mut practice, mine, Order::Guard { ally: 2 });
    vertices(&mut practice);
    assert_eq!(bursts(&practice), [(2, Of::Order(kind, Cue::Guard))]);
    practice.vfx.impacts.clear();
    ordered(&mut practice, mine, Order::Free);
    vertices(&mut practice);
    assert_eq!(bursts(&practice), [(mine, Of::Order(kind, Cue::Heel))]);
    // An enemy's hound changing its order bursts nothing here.
    practice.vfx.impacts.clear();
    ordered(&mut practice, theirs, Order::Attack { target: 0 });
    vertices(&mut practice);
    assert!(bursts(&practice).is_empty());
    // A replaced world forgets what it saw: no burst for a hound seen
    // anew.
    practice.vfx = Effects::default();
    ordered(&mut practice, mine, Order::Attack { target: 3 });
    vertices(&mut practice);
    assert!(bursts(&practice).is_empty());
    // Back at heel because the order ran out, not called: no Heel burst.
    // Its harried enemy fell ...
    changed(&mut practice, |fighters| {
        fighters[3].health = 0;
        let unit = fighters[mine].unit.as_mut().unwrap();
        unit.order = Order::Free;
        unit.order_until = 0;
    });
    vertices(&mut practice);
    assert!(bursts(&practice).is_empty());
    // ... or its time was up.
    let mut practice = wildkeepers();
    vertices(&mut practice);
    let now = practice.arena.tick();
    changed(&mut practice, |fighters| {
        let unit = fighters[mine].unit.as_mut().unwrap();
        unit.order = Order::Attack { target: 1 };
        unit.order_until = now + 1;
    });
    vertices(&mut practice);
    assert_eq!(bursts(&practice), [(1, Of::Order(kind, Cue::Harry))]);
    practice.vfx.impacts.clear();
    for _ in 0..2 {
        practice.arena.step(&[]);
    }
    assert_eq!(
        practice.arena.fighters()[mine]
            .unit
            .unwrap()
            .order_at(practice.arena.tick()),
        Order::Free
    );
    vertices(&mut practice);
    assert!(bursts(&practice).is_empty());
}

/// The hound's leaps and the thrown enemies leave a ribbon behind the unit
/// moved, in the moving spell's look, from the state.
#[test]
fn the_hounds_leaps_and_heaving_roots_leave_ribbons() {
    use arena_sim::forced::{ForcedMotion, MotionGoal};
    for (id, kind, moved) in [
        ("bowl_over", Displacement::Leap, true),
        ("stand_over", Displacement::Leap, true),
        ("heaving_roots", Displacement::Knockback, false),
    ] {
        let mut practice = wildkeepers();
        let unit = if moved { hound_of(&practice, 0) } else { 1 };
        changed(&mut practice, |fighters| {
            fighters[unit].motion = Some(ForcedMotion {
                kind,
                spell: spell(id),
                goal: MotionGoal::Point(Position { x: 0, z: -12_000 }),
                step_mm: 200,
                remaining_ticks: 6,
                untargetable: false,
            });
        });
        vertices(&mut practice);
        assert_eq!(practice.vfx.trails.len(), 1, "{id}");
        assert_eq!(practice.vfx.trails[0].spell, spell(id), "{id}");
        assert_eq!(practice.vfx.trails[0].unit, unit, "{id}");
    }
}

/// Stand Over's link pulses from the friend to the hound along its ribbon
/// each time the hound takes a share of a blow (ADR 0113).
#[test]
fn stand_overs_link_pulses_from_the_friend_to_the_hound() {
    let mut practice = wildkeepers();
    let hound = hound_of(&practice, 0);
    vertices(&mut practice);
    on_transferred(&mut practice, (2, hound), Some(spell("stand_over")));
    assert_eq!(practice.vfx.streaks.len(), 1);
    assert_eq!(practice.vfx.streaks[0].unit, hound);
    assert_eq!(practice.vfx.streaks[0].spell, spell("stand_over"));
}

/// An instant zone spell sends no `CastCompleted`, so its zone's first
/// pulse is its cast's gesture: the caster flashes and moves. Every later
/// pulse bursts small on the unit, like a pulse over time, with no flash
/// and no gesture each second. One zone of each class that has one.
#[test]
fn an_instant_zones_first_pulse_gestures_and_its_later_pulses_burst_small() {
    use arena_sim::zones::{GroundArea, Stage};
    let zones = [
        ("pack_oath", WILDKEEPER),
        ("crimson_font", Class::Bloodbinder),
        ("ashfall_breach", Class::Riftcaller),
        ("fume_flask", Class::PlagueDoctor),
    ];
    for (id, class) in zones {
        assert!(zone_pulse(spell(id)), "{id}");
        let zone = spell(id).spell().area.clone().unwrap().zone.unwrap();
        let periodic = registry().look(spell(id)).parts.impact.unwrap().periodic;
        assert!(periodic > 0.0 && periodic < 1.0, "{id}: {periodic}");
        for (elapsed, first) in [
            (zone.interval_ticks, true),
            (2 * zone.interval_ticks, false),
        ] {
            let mut practice = Practice::new(&arena_map::colosseum(), 2);
            practice.arena = Arena::seated(arena_map::colosseum().layout, &[class; 4]).unwrap();
            practice.arena.set_auto_attacks(false);
            // Pack Oath's ring follows the hound (ADR 0111).
            let anchor = (id == "pack_oath").then(|| hound_of(&practice, 0));
            changed(&mut practice, |fighters| {
                let centre = fighters[anchor.unwrap_or(0)].position;
                fighters[0].areas.push(GroundArea {
                    spell: spell(id),
                    centre,
                    aim: 0,
                    stage: Stage::Zone,
                    remaining_ticks: zone.duration_ticks - elapsed,
                    holders: 0,
                    entered: 0,
                    anchor,
                });
            });
            let tick = practice.arena.tick();
            on_blow(&mut practice, 0, 2, Source::Spell(spell(id)));
            let gestured = practice.vfx.gesture(0).is_some_and(|g| g.tick == tick);
            assert_eq!(
                !practice.vfx.flashes.is_empty(),
                first,
                "{id} after {elapsed}"
            );
            assert_eq!(gestured, first, "{id} after {elapsed}");
            assert_eq!(practice.vfx.impacts.len(), 1, "{id} after {elapsed}");
            assert_eq!(practice.vfx.impacts[0].unit, 2);
            assert_eq!(
                practice.vfx.impacts[0].scale == periodic,
                !first,
                "{id} after {elapsed}"
            );
        }
    }
    // A spell that hits as it lands still flashes every time (Briarcut,
    // instant or not, is no zone).
    assert!(!zone_pulse(spell("briarcut")) && !zone_pulse(spell("heaving_roots")));
}

/// Sheltering Canopy shows its 6 m circle at its point while it is cast,
/// from data like any timed ground cast; Bristling Howl's telegraph lies
/// round the hound with its glyph while it rears.
#[test]
fn the_canopys_footprint_and_the_howls_telegraph_show_on_the_ground() {
    let point = Position {
        x: 3_000,
        z: -2_000,
    };
    let mut practice = wildkeepers();
    let total_ticks = spell("sheltering_canopy").spell().cast_ticks;
    changed(&mut practice, |fighters| {
        fighters[0].active_cast = Some(ActiveCastState {
            spell: spell("sheltering_canopy"),
            target: None,
            point: Some(point),
            remaining_ticks: total_ticks / 2,
            total_ticks,
        });
    });
    let decals = ground_areas::casting(&practice.arena, |_| true);
    assert_eq!(decals.len(), 1);
    assert_eq!(decals[0].at, world(point));
    assert_eq!(decals[0].footprint, Footprint::Circle { radius_mm: 6_000 });
    assert!(!decals[0].hostile);
    // The howl: a telegraph anchored on the hound, its glyph drawn.
    let mut practice = wildkeepers();
    let hound = hound_of(&practice, 0);
    practice.arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: spell("bristling_howl"),
        target: None,
    }]);
    let area = practice.arena.fighters()[0]
        .areas
        .iter()
        .find(|area| area.spell == spell("bristling_howl"))
        .copied()
        .expect("the howl's telegraph");
    assert_eq!(area.anchor, Some(hound));
    assert_ne!(area.phase(), Phase::Zone);
    let mut drawn = drawn_at(&practice.arena);
    let mut out = Geometry::default();
    build(
        &mut practice,
        registry(),
        &mut drawn,
        view(),
        (0.0, 0.0),
        &mut out,
    );
    let glyph = out
        .positions
        .iter()
        .filter(|p| (p[1] - GLYPH_LIFT).abs() < 1e-4)
        .count();
    let points = registry()
        .look(spell("bristling_howl"))
        .parts
        .ground
        .unwrap()
        .points;
    assert_eq!(glyph as u32, points * 2 * 3);
}

#[test]
fn a_bad_order_look_is_refused_naming_it() {
    let data = CombatData::embedded();
    let refused = |from: &str, to: &str| {
        assert_eq!(
            EMBEDDED.matches(from).count(),
            1,
            "{from:?} must occur once"
        );
        Registry::parse(&EMBEDDED.replacen(from, to, 1), data).expect_err("must be refused")
    };
    let mentions = |errors: &[String], parts: &[&str]| {
        assert!(
            errors.iter().any(|e| parts.iter().all(|p| e.contains(p))),
            "no error mentions all of {parts:?}: {errors:#?}"
        );
    };
    let errors = refused("guard = \"hound-guard\"", "guard = \"hound-howl\"");
    mentions(
        &errors,
        &["units.rootbound_hound.guard", "hound-howl", "not a look"],
    );
    // Guard and Harry draw motes, Heel a burst.
    let errors = refused("harry = \"hound-harry\"", "harry = \"hound-heel\"");
    mentions(&errors, &["units.rootbound_hound.harry", "aura"]);
    let errors = refused("heel = \"hound-heel\"", "heel = \"hound-eyes\"");
    mentions(&errors, &["units.rootbound_hound.heel", "impact"]);
    // The signs above the hound draw motes too.
    let errors = refused(
        "harry_sign = \"hound-harry-sign\"",
        "harry_sign = \"hound-heel\"",
    );
    mentions(&errors, &["units.rootbound_hound.harry_sign", "aura"]);
    // Only a companion takes orders by target.
    let errors = refused(
        "body = \"ghoul-eyes\"",
        "body = \"ghoul-eyes\"\nheel = \"hound-heel\"",
    );
    mentions(&errors, &["units.ghoul", "only a companion"]);
}

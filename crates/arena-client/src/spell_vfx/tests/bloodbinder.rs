//! The Bloodbinder's looks, its links' pulses, its health costs and clips
//! (Phase 3 step e).
use super::*;
use arena_sim::arena::ArenaCommand;
use arena_sim::links::Transfer;

const BLOODBINDER: Class = Class::Bloodbinder;

/// Bloodbinder against Bloodbinder, as practice holds a match, the round
/// under way.
fn bloodbinders() -> Practice {
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    let seated = Arena::seated(arena_map::colosseum().layout, &[BLOODBINDER, BLOODBINDER]).unwrap();
    let mut arena =
        Arena::restore(seated.layout().clone(), 0, seated.fighters().to_vec(), None).unwrap();
    arena.set_auto_attacks(false);
    practice.arena = arena;
    practice
}

/// The Bloodbinder's abilities.
fn looked() -> Vec<&'static arena_sim::data::AbilityData> {
    let class = CombatData::embedded().class("bloodbinder").unwrap();
    class.abilities.iter().collect()
}

/// The swatches its looks may use: crimson and garnet embers and pale
/// bone; never the Sunwarden's orange or salmon embers (ember-4, -5), any
/// gold, sky, teal, leaf or violet.
fn blood_swatch(swatch: &str) -> bool {
    ["ember-1", "ember-2", "ember-3", "ember-6", "obsidian-12"].contains(&swatch)
}

#[test]
fn every_bloodbinder_ability_has_its_own_look_in_blood_colours_without_brown() {
    let data = CombatData::embedded();
    let class = data.class("bloodbinder").unwrap();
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
            blood_swatch(&tint.core) && tint.glow.starts_with("ember-") && blood_swatch(&tint.glow),
            "{id}: {} {}",
            tint.core,
            tint.glow
        );
        // A caster: every spell gestures; the walk along the bond and the
        // sprint play none (the run plays from the movement), nor the
        // passive Arterial Surge (never cast).
        let clip = look.parts.clip;
        match id {
            "threadwalk" | "quickened_pulse" | "arterial_surge" => assert_eq!(clip, None, "{id}"),
            _ => assert_eq!(clip, Some(ClipName::Cast), "{id}"),
        }
    }
    assert_eq!(
        seen.len(),
        24,
        "23 abilities and the passive Arterial Surge"
    );
    // Empty-handed and swingless: a caster with no weapon of its own.
    assert!(registry().swing(BLOODBINDER).is_none());
    assert!(registry().weapon(BLOODBINDER).is_none());
    assert!(!file.classes.contains_key("bloodbinder"));
    // The health cost's bleed: its own look, a small crimson burst.
    let cost = registry().health_cost().unwrap();
    assert_eq!(cost.id, "lifeprice");
    assert!(!seen.contains(&cost.id));
    let tint = cost.parts.tint.clone().unwrap();
    assert!(blood_swatch(&tint.core) && blood_swatch(&tint.glow));
    let burst = cost.parts.impact.unwrap();
    assert!(burst.size < 0.5 && burst.duration_ms <= 300 && burst.periodic == 0.0);
    assert!(cost.parts.cast.is_none() && cost.parts.projectile.is_none());
}

/// The Bloodbinder's lasting marks are told apart from every other
/// playable class's (the Gladiator's bleeds and the Sunwarden's embers
/// above all). See [`marks_apart`].
#[test]
fn the_bloodbinders_marks_are_not_confused_with_another_classs() {
    marks_apart("bloodbinder", 13);
}

#[test]
fn the_bloodbinders_signature_looks_have_the_parts_its_kit_file_describes() {
    let look = |id: &str| registry().look(spell(id)).clone();
    // Its links pulse: Kinbond, Communion of Blood and Exchanged Hearts
    // carry a trail (on_transferred); Threadwalk streaks along the bond.
    for id in [
        "kinbond",
        "communion_of_blood",
        "exchanged_hearts",
        "threadwalk",
    ] {
        assert!(look(id).parts.trail.is_some(), "{id}");
    }
    // Kinbond's pulse is the thinnest; Exchanged Hearts' swap the widest.
    let thread = look("kinbond").parts.trail.unwrap();
    let swap = look("exchanged_hearts").parts.trail.unwrap();
    let web = look("communion_of_blood").parts.trail.unwrap();
    assert!(thread.width < web.width && web.width < swap.width);
    // The bond's knot and Communion's web mark their bearers at the chest.
    for id in ["kinbond", "communion_of_blood"] {
        let aura = look(id).parts.aura.unwrap();
        assert!((1.0..=1.3).contains(&aura.height), "{id}");
    }
    // Its pools: Crimson Font's glyph lit while it heals and bursting
    // small on each ally each second; Congealing Pool's brightest as it
    // sets (its warning).
    let font = look("crimson_font");
    assert!(font.parts.ground.unwrap().phases[2] >= 1.0);
    assert!(font.parts.impact.unwrap().periodic > 0.0);
    let pool = look("congealing_pool").parts.ground.unwrap();
    assert!(pool.phases[1] > pool.phases[2] && pool.phases[1] > pool.phases[0]);
    assert_ne!(font.parts.ground.unwrap().points, pool.points);
    // Its bleeds: Bursting Vessels' drops and Thinned Blood's trickle,
    // each bursting small on each tick, told apart by their motion.
    let (vessels, thinned) = (
        look("bursting_vessels").parts.aura.unwrap(),
        look("thinned_blood").parts.aura.unwrap(),
    );
    assert!(look("bursting_vessels").parts.impact.unwrap().periodic > 0.0);
    assert!(look("thinned_blood").parts.impact.unwrap().periodic > 0.0);
    assert!(vessels.height < thinned.height && thinned.spin > vessels.spin + 0.3);
    // Vein Hook flies back to the hand with what it leeches; Curdle is
    // the fastest flight; Bursting Vessels bursts from within (no flight).
    let hook = look("vein_hook").parts.projectile.unwrap();
    assert!(hook.returns);
    let curdle = look("curdle").parts.projectile.unwrap();
    for ability in looked() {
        if let Some(flight) = look(&ability.id).parts.projectile {
            assert!(flight.speed <= curdle.speed, "{}", ability.id);
        }
    }
    assert!(look("bursting_vessels").parts.projectile.is_none());
    // The feet: Leaden Veins' heavy wide ring, Congealing Pool's thick
    // still clot, Quickened Pulse's racing motes.
    let feet = |id: &str| {
        let aura = look(id).parts.aura.unwrap();
        assert!(aura.height <= 0.15, "{id}");
        aura
    };
    let (leaden, clot, quick) = (
        feet("leaden_veins"),
        feet("congealing_pool"),
        feet("quickened_pulse"),
    );
    assert!(clot.motes > leaden.motes && clot.spin == 0.0);
    assert!(leaden.radius > clot.radius);
    assert!(quick.spin > 1.5);
    // The controls: the stun's still, gripped heart at the chest; the
    // swoon's dim drift over the head; the bloom's quick dizzy motes.
    let (heart, swoon, dizzy) = (
        look("heartseize").parts.aura.unwrap(),
        look("bloodless_swoon").parts.aura.unwrap(),
        look("vertigo_bloom").parts.aura.unwrap(),
    );
    assert!(heart.spin == 0.0 && heart.radius < 0.2 && heart.height < 1.5);
    assert!(swoon.height > 1.8 && swoon.brightness <= 1.0 && swoon.spin < 0.2);
    assert!(dizzy.height > 1.6 && dizzy.spin > 1.0);
    let ring = look("vertigo_bloom").parts.swing.unwrap();
    assert!(ring.arc >= 360.0 && ring.radius >= 3.0);
    // The defences: Blood Tithe's dense bright shell against Coagulant
    // Skin's three large plates; Clotting Ward's plates on the ally.
    let (shell, plates, ward) = (
        look("ichor_carapace").parts.aura.unwrap(),
        look("coagulant_skin").parts.aura.unwrap(),
        look("clotting_ward").parts.aura.unwrap(),
    );
    assert!(shell.motes > ward.motes && ward.motes > plates.motes);
    assert!(plates.size > shell.size && shell.brightness > plates.brightness);
    // The saves: Red Wellspring's and Opened Artery's bursts are the
    // kit's widest.
    let widest = look("opened_artery").parts.impact.unwrap().shards;
    for ability in looked() {
        if let Some(impact) = look(&ability.id).parts.impact {
            assert!(impact.shards <= widest, "{}", ability.id);
        }
    }
    assert!(look("red_wellspring").parts.impact.unwrap().shards >= 12);
}

fn completed(actor: usize, id: &str) -> ArenaEvent {
    ArenaEvent::CastCompleted {
        actor,
        spell: spell(id),
        target: None,
    }
}

fn cost_bursts(practice: &Practice) -> Vec<usize> {
    practice
        .vfx
        .impacts
        .iter()
        .filter(|impact| impact.of == Of::HealthCost)
        .map(|impact| impact.unit)
        .collect()
}

/// A cast paid in health bursts the Lifeprice bleed on its caster as it
/// completes, once a tick; a cast paid in Blood, or one Blood Tithe pays
/// in Blood, draws none; nor does a caster hidden from the viewer.
#[test]
fn a_health_cost_bleeds_on_its_caster_as_the_cast_completes() {
    let mut practice = bloodbinders();
    apply(
        &mut practice,
        vec![
            completed(0, "quickened_pulse"),
            completed(0, "quickened_pulse"),
            completed(1, "vital_offering"),
        ],
    );
    assert_eq!(cost_bursts(&practice), [0, 1]);
    // Drawn at the caster's chest, then gone once its time is up.
    let life = registry()
        .health_cost()
        .unwrap()
        .parts
        .impact
        .unwrap()
        .duration_ms;
    assert!(!frame(&mut practice, 0.016, 0.0).positions.is_empty());
    frame(&mut practice, life as f32 / 1000.0, 0.1);
    assert!(cost_bursts(&practice).is_empty());
    // Paid in Blood: none.
    let mut practice = bloodbinders();
    apply(
        &mut practice,
        vec![completed(0, "heartseize"), completed(0, "red_wellspring")],
    );
    assert!(cost_bursts(&practice).is_empty());
    // Hidden from the viewer: none.
    let mut practice = bloodbinders();
    practice.hidden = vec![false, true];
    apply(&mut practice, vec![completed(1, "curdle")]);
    assert!(cost_bursts(&practice).is_empty());
    // Under Blood Tithe the cost is paid in Blood: none.
    let mut practice = bloodbinders();
    let events = practice.arena.step(&[ArenaCommand::Cast {
        actor: 0,
        spell: spell("ichor_carapace"),
        target: None,
    }]);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, ArenaEvent::Rejected { .. })),
        "{events:?}"
    );
    assert_eq!(
        practice.arena.fighters()[0]
            .spell(spell("curdle"))
            .health_cost,
        0
    );
    apply(&mut practice, vec![completed(0, "curdle")]);
    assert!(cost_bursts(&practice).is_empty());
}

fn transferred(from: usize, to: usize, kind: Transfer, link: Option<&str>) -> ArenaEvent {
    ArenaEvent::Transferred {
        actor: 0,
        from,
        to,
        amount: 300,
        kind,
        link: link.map(spell),
    }
}

/// A link moving health pulses along it from the event's `from` to its
/// `to`, in the link ability's trail, once a tick per pair: a share of a
/// blow from the struck unit to the one taking it, an overheal or echo
/// from the unit healed to the one gaining it, a swap from loser to gainer. Nothing for a
/// hidden end, a transfer without a link ability, or a link whose look has
/// no trail.
#[test]
fn a_links_transfer_pulses_along_it_where_both_ends_are_seen() {
    let streaks = |practice: &Practice| -> Vec<(usize, SpellId)> {
        practice
            .vfx
            .streaks
            .iter()
            .map(|streak| (streak.unit, streak.spell))
            .collect()
    };
    let mut practice = bloodbinders();
    apply(
        &mut practice,
        vec![
            transferred(1, 0, Transfer::Redirected, Some("kinbond")),
            transferred(1, 0, Transfer::Redirected, Some("kinbond")),
            transferred(0, 1, Transfer::Overhealed, Some("kinbond")),
            transferred(1, 0, Transfer::Swapped, Some("exchanged_hearts")),
        ],
    );
    assert_eq!(
        streaks(&practice),
        [
            (0, spell("kinbond")),
            (1, spell("kinbond")),
            (0, spell("exchanged_hearts"))
        ]
    );
    // It runs from the giver to the receiver, at the link's height.
    let first = practice.vfx.streaks[0];
    let at = |unit: usize| world(practice.arena.fighters()[unit].position);
    assert_eq!((first.from, first.to), (at(1), at(0)));
    assert!(!frame(&mut practice, 0.016, 0.0).positions.is_empty());
    // An end hidden from the viewer: none.
    let mut practice = bloodbinders();
    practice.hidden = vec![false, true];
    apply(
        &mut practice,
        vec![
            transferred(1, 0, Transfer::Redirected, Some("kinbond")),
            transferred(0, 1, Transfer::Overhealed, Some("kinbond")),
        ],
    );
    assert!(practice.vfx.streaks.is_empty());
    // No link ability, or a link look without a trail (the Necromancer's
    // Grave Wardens guard): none.
    let mut practice = bloodbinders();
    assert!(
        registry()
            .look(spell("grave_wardens"))
            .parts
            .trail
            .is_none()
    );
    apply(
        &mut practice,
        vec![
            transferred(1, 0, Transfer::Redirected, None),
            transferred(1, 0, Transfer::Redirected, Some("grave_wardens")),
        ],
    );
    assert!(practice.vfx.streaks.is_empty());
}

/// A real Kinbond: a blow on the bonded ally moves its share to the
/// Bloodbinder, and the transfer the rules send pulses from the ally.
#[test]
fn a_blow_on_a_kinbonded_ally_pulses_to_the_bloodbinder() {
    let seated = Arena::seated(arena_map::colosseum().layout, &[BLOODBINDER; 4]).unwrap();
    let mut fighters = seated.fighters().to_vec();
    for (actor, fighter) in fighters.iter_mut().enumerate() {
        fighter.position = Position {
            x: 0,
            z: -6_000 + actor as i32 * 3_000,
        };
    }
    let mut arena = Arena::restore(seated.layout().clone(), 0, fighters, None).unwrap();
    arena.set_auto_attacks(false);
    let (bloodbinder, ally, enemy) = (0, 2, 1);
    assert_eq!(arena.team(bloodbinder), arena.team(ally));
    assert_ne!(arena.team(bloodbinder), arena.team(enemy));
    let bond = arena.step(&[ArenaCommand::Cast {
        actor: bloodbinder,
        spell: spell("kinbond"),
        target: Some(ally),
    }]);
    assert!(
        !bond
            .iter()
            .any(|e| matches!(e, ArenaEvent::Rejected { .. })),
        "{bond:?}"
    );
    // The enemy's instant Bursting Vessels on the ally.
    let mut events = Vec::new();
    for _ in 0..60 {
        events = arena.step(&[ArenaCommand::Cast {
            actor: enemy,
            spell: spell("bursting_vessels"),
            target: Some(ally),
        }]);
        if events
            .iter()
            .any(|e| matches!(e, ArenaEvent::Transferred { .. }))
        {
            break;
        }
    }
    assert!(
        events.iter().any(|e| matches!(
            e,
            ArenaEvent::Transferred { from, to, link: Some(link), .. }
                if *from == ally && *to == bloodbinder && *link == spell("kinbond")
        )),
        "{events:?}"
    );
    let mut practice = Practice::new(&arena_map::colosseum(), 2);
    practice.arena = arena;
    apply(&mut practice, events);
    assert!(
        practice
            .vfx
            .streaks
            .iter()
            .any(|streak| streak.unit == bloodbinder && streak.spell == spell("kinbond"))
    );
}

#[test]
fn a_bad_costs_entry_is_refused_naming_it() {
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
    let errors = refused("health = \"lifeprice\"", "health = \"bloodletting\"");
    mentions(&errors, &["costs.health", "bloodletting", "not a look"]);
    // A look without a burst has nothing to draw there.
    let errors = refused("health = \"lifeprice\"", "health = \"threadwalk\"");
    mentions(&errors, &["costs.health", "threadwalk", "impact"]);
    let errors = refused("[costs]", "[costs]\nmana = \"lifeprice\"");
    mentions(&errors, &["mana"]);
    // Without the table, nothing bursts.
    let file = EMBEDDED.replacen("[costs]\nhealth = \"lifeprice\"\n", "", 1);
    assert!(
        Registry::parse(&file, data)
            .unwrap()
            .health_cost()
            .is_none()
    );
}

/// Shoulder the Wound takes no aura of its own off its friend, so it draws
/// as a purge does: on the friend it took harm from. What it moves onto the
/// Bloodbinder lands as its first caster's aura, and only flares there: no
/// flash or thread of a cast by the enemy who laid it long before.
#[test]
fn a_cleanse_that_moves_harm_draws_on_the_friend_and_no_enemy_cast() {
    let shoulder = spell("shoulder_the_wound");
    let thinned = spell("thinned_blood");
    assert!(transfers(shoulder) && !purges(shoulder));
    assert!(!transfers(thinned) && !transfers(spell("vital_offering")));
    let taken = ArenaEvent::Dispelled {
        actor: 0,
        target: 1,
        spell: shoulder,
        aura_caster: 1,
        aura: thinned,
    };
    let moved = applied(1, 0, thinned);
    // Laid fresh, the bleed draws its caster's cast.
    let mut practice = bloodbinders();
    apply(&mut practice, vec![moved]);
    assert!(practice.vfx.flashes.iter().any(|f| f.unit == 1), "a fresh cast");
    // Moved, it draws only the cleanse, on its caster and its friend.
    let mut practice = bloodbinders();
    apply(&mut practice, vec![taken, taken, moved]);
    assert!(!practice.vfx.flashes.is_empty());
    assert!(practice.vfx.flashes.iter().all(|f| f.unit == 0 && f.spell == shoulder));
    assert!(practice.vfx.projectiles.iter().all(|p| p.spell == shoulder));
}

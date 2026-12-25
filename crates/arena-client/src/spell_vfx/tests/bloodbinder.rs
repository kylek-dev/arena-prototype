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
    // The health cost's bleed: its own look, a small crimson spurt at the
    // chest whose few drops fall and are gone well within a second (new
    // form, ADR 0130): never a flight, a cast or a lasting mark.
    let cost = registry().health_cost().unwrap();
    assert_eq!(cost.id, "lifeprice");
    assert!(!seen.contains(&cost.id));
    let tint = cost.parts.tint.clone().unwrap();
    assert!(blood_swatch(&tint.core) && blood_swatch(&tint.glow));
    let file = super::riftcaller::file();
    let look = file.fx[&cost.id].clone();
    let burst = look.impact.clone().unwrap();
    assert!(burst.duration_ms <= 800 && burst.periodic == 0.0);
    assert!(look.cast.is_none() && look.projectile.is_none() && look.aura.is_none());
    for id in &burst.emit {
        let e = &file.emitters[id];
        assert!(e.size.iter().all(|s| *s <= 0.35), "{id} stays small");
    }
}

/// The Bloodbinder's lasting marks are told apart from every other
/// playable class's (the Gladiator's bleeds and the Sunwarden's embers
/// above all). Its looks are of the new form (ADR 0130), painted rather
/// than motes, so no other class's look runs its marks: none shares an
/// emitter with another class's, and no two of its own lasting marks are
/// the same.
#[test]
fn the_bloodbinders_marks_are_not_confused_with_another_classs() {
    use super::riftcaller::{emitters_of, file};
    let file = file();
    let data = CombatData::embedded();
    let ours: Vec<String> = looked()
        .iter()
        .flat_map(|ability| emitters_of(&file.fx[&registry().look(spell(&ability.id)).id]))
        .collect();
    let mut compared = 0;
    for other in data
        .classes()
        .iter()
        .filter(|c| c.id != "bloodbinder" && !c.fixture && !c.id.starts_with("test"))
    {
        for ability in &other.abilities {
            let look = registry().look(spell(&ability.id));
            let Some(theirs) = file.fx.get(&look.id) else {
                continue;
            };
            for id in emitters_of(theirs) {
                compared += 1;
                assert!(
                    !ours.contains(&id),
                    "{} shares {id} with the Bloodbinder",
                    ability.id
                );
            }
        }
    }
    assert!(compared > 100, "{compared}");
    let mut auras: Vec<(String, Vec<String>)> = Vec::new();
    for ability in looked() {
        if let Some(aura) = super::riftcaller::fx(&ability.id).aura {
            for (other, theirs) in &auras {
                assert_ne!(&aura.emit, theirs, "{} looks like {other}", ability.id);
            }
            auras.push((ability.id.clone(), aura.emit));
        }
    }
    assert!(auras.len() >= 13, "{}", auras.len());
}

#[test]
fn the_bloodbinders_signature_looks_have_the_parts_its_kit_file_describes() {
    use super::riftcaller::{emitters_of, file, fx};
    let file = file();
    // Every look of the kit is a new-form look with its ability's role in
    // the kit (docs/classes/bloodbinder.md, "How it looks"); the old form
    // is gone from the class.
    let role = |id: &str| match id {
        "vein_hook" | "bursting_vessels" | "thinned_blood" | "arterial_surge" => {
            fx_data::Role::Damage
        }
        "curdle" | "heartseize" | "bloodless_swoon" | "vertigo_bloom" | "leaden_veins"
        | "congealing_pool" => fx_data::Role::Control,
        "threadwalk" | "quickened_pulse" => fx_data::Role::Mobility,
        "kinbond" | "exchanged_hearts" => fx_data::Role::Utility,
        _ => fx_data::Role::Defensive,
    };
    for ability in looked() {
        let id = ability.id.as_str();
        let look = registry().look(spell(id));
        let moments = look
            .fx
            .as_ref()
            .unwrap_or_else(|| panic!("{id} is new-form"));
        assert_eq!(moments.role, Some(role(id)), "{id}");
        assert!(!file.vfx.contains_key(&look.id), "{}", look.id);
    }
    // Its links pulse: Kinbond, Communion of Blood and Exchanged Hearts
    // carry a trail (on_transferred); Threadwalk tears along the bond.
    // Exchanged Hearts' swap is the fullest of them: two hearts crossing.
    for id in [
        "kinbond",
        "communion_of_blood",
        "exchanged_hearts",
        "threadwalk",
    ] {
        assert!(fx(id).trail.is_some(), "{id}");
    }
    let swap = fx("exchanged_hearts").trail.unwrap().emit.len();
    for id in ["kinbond", "communion_of_blood"] {
        assert!(fx(id).trail.unwrap().emit.len() < swap, "{id}");
    }
    // The bond is told at its two ends and in its pulse: the game draws its
    // tether, so Kinbond lays no lasting mark of its own; Communion of
    // Blood marks each bound body for as long as it lasts.
    assert!(fx("kinbond").aura.is_none());
    assert!(fx("communion_of_blood").aura.is_some());
    // Its pools: Crimson Font opens, lasts and heals on each ally each
    // second; Congealing Pool spreads while it warns, sets brightest, and
    // grips every unit it roots.
    let font = fx("crimson_font");
    assert!(font.ground_open.is_some() && font.ground_end.is_some());
    assert!(font.ground.unwrap().phases[2] >= 1.0);
    assert!(font.impact.unwrap().periodic > 0.0);
    let pool = fx("congealing_pool");
    let phases = pool.ground.unwrap().phases;
    assert!(phases[1] > phases[2] && phases[1] > phases[0]);
    assert!(pool.ground_open.is_some() && pool.aura.is_some());
    // Its bleeds: Bursting Vessels' and Thinned Blood's each spurt on every
    // tick and keep a lasting mark till they end.
    for id in ["bursting_vessels", "thinned_blood"] {
        let look = fx(id);
        assert!(look.impact.unwrap().periodic > 0.0, "{id}");
        assert!(look.aura.is_some() && look.aura_end.is_some(), "{id}");
    }
    // Vein Hook flies back to the hand with what it tears out; Bursting
    // Vessels bursts from within, with no flight.
    assert!(fx("vein_hook").projectile.unwrap().returns);
    assert!(fx("bursting_vessels").projectile.is_none());
    // Curdle, the interrupt, was the kit's fastest flight; its lash now
    // lands with the cast, with no flight at all: nothing is faster.
    assert!(fx("curdle").projectile.is_none() && fx("curdle").impact.is_some());
    // Every lasting control shows for as long as it holds, and breaks up
    // as it ends: the stun, the swoon, the disorient, the slow, the root.
    for id in [
        "heartseize",
        "bloodless_swoon",
        "vertigo_bloom",
        "leaden_veins",
        "congealing_pool",
    ] {
        let look = fx(id);
        assert!(look.aura.is_some() && look.aura_end.is_some(), "{id}");
    }
    // Vertigo Bloom sweeps round its caster, its 7 m.
    assert!(fx("vertigo_bloom").swing.is_some());
    // The defences harden and crumble: Coagulant Skin, Clotting Ward and
    // Blood Tithe each last and break up as they end.
    for id in ["coagulant_skin", "clotting_ward", "ichor_carapace"] {
        let look = fx(id);
        assert!(look.aura.is_some() && look.aura_end.is_some(), "{id}");
    }
    // The saves: Red Wellspring's and Opened Artery's bursts are the widest
    // of the kit's heals.
    let widest = |id: &str| fx(id).impact.unwrap().emit.len();
    let saves = widest("red_wellspring").min(widest("opened_artery"));
    for ability in looked() {
        let look = fx(&ability.id);
        if look.role == fx_data::Role::Defensive
            && let Some(impact) = look.impact
        {
            assert!(impact.emit.len() <= saves, "{}", ability.id);
        }
    }
    // Blood is painted, not lit (a red light turns the pale floor pink): a
    // light is white and brief, but for Red Wellspring's dim glow at the
    // hand through its long cast.
    for ability in looked() {
        for id in emitters_of(&fx(&ability.id)) {
            let e = &file.emitters[&id];
            if e.kind != fx_data::Kind::Light {
                continue;
            }
            let peak = e.brightness.iter().flatten().copied().fold(0.0, f32::max);
            if id == "rw-hand-light" {
                assert!(peak <= 0.3, "{id}");
            } else {
                assert!(e.color.iter().all(|c| c == "white"), "{id}");
                assert!(e.life[1] <= 0.25 && peak <= 1.0, "{id}");
            }
        }
    }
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
    // Drawn in the new form (ADR 0130): its emitters, no motes.
    frame(&mut practice, 0.016, 0.0);
    assert!(practice.vfx.fx.drawn_emitters().next().is_some());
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
    // Drawn in the new form (ADR 0130): its trail's emitters, no motes.
    frame(&mut practice, 0.016, 0.0);
    assert!(practice.vfx.fx.drawn_emitters().next().is_some());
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
    assert!(
        practice.vfx.flashes.iter().any(|f| f.unit == 1),
        "a fresh cast"
    );
    // Moved, it draws only the cleanse, on its caster and its friend.
    let mut practice = bloodbinders();
    apply(&mut practice, vec![taken, taken, moved]);
    assert!(!practice.vfx.flashes.is_empty());
    assert!(
        practice
            .vfx
            .flashes
            .iter()
            .all(|f| f.unit == 0 && f.spell == shoulder)
    );
    assert!(practice.vfx.projectiles.iter().all(|p| p.spell == shoulder));
}

/// Round 2: what the user asked for on each preview stays (docs/classes/
/// bloodbinder.md, "How it looks"; docs/UI-REVIEW.md, 2026-12-23).
#[test]
fn the_bloodbinders_round_two_looks_keep_what_the_user_asked_for() {
    use super::riftcaller::{emitters_of, file, fx};
    use fx_data::{At, DecalStyle, ShapeName, SkinPattern, TetherStyle};
    let file = file();
    let meshes = |id: &str| -> Vec<Option<ShapeName>> {
        emitters_of(&fx(id))
            .iter()
            .map(|e| file.emitters[e].mesh)
            .collect()
    };
    // Its zones are outlined, the blood pool filling them; its links draw
    // their own line, or none.
    for id in ["crimson_font", "congealing_pool"] {
        assert_eq!(fx(id).decal, DecalStyle::Outline, "{id}");
    }
    assert_eq!(fx("communion_of_blood").tether, TetherStyle::Hidden);
    assert_eq!(fx("kinbond").tether, TetherStyle::Blood);
    // Blood Tithe's veins and Coagulant Skin's shell lie on the skin, the
    // face clear.
    let tithe = fx("ichor_carapace").skin.expect("Blood Tithe has a skin");
    assert_eq!(tithe.pattern, SkinPattern::Veins);
    let shell = fx("coagulant_skin")
        .skin
        .expect("Coagulant Skin has a skin");
    assert_eq!(shell.pattern, SkinPattern::Crust);
    // Only the skin a player sees: the arms and legs, not the clothed torso.
    assert!(shell.regions.iter().any(|r| r == "arms") && shell.regions.iter().any(|r| r == "legs"));
    for covered in ["body", "torso", "chest", "abdomen", "trunks"] {
        assert!(!shell.regions.iter().any(|r| r == covered), "{covered}");
    }
    for skin in [&tithe, &shell] {
        assert!(!skin.regions.iter().any(|r| r == "head"));
    }
    // No flat panes beside Heartseize's target; no framing beams round Red
    // Wellspring's.
    assert!(!meshes("heartseize").contains(&Some(ShapeName::Pane)));
    assert!(!meshes("red_wellspring").contains(&Some(ShapeName::Beam)));
    // Arterial Surge circles the waist.
    let surge = fx("arterial_surge")
        .aura
        .expect("Arterial Surge has a mark");
    for id in &surge.emit {
        let e = &file.emitters[id];
        assert!(
            e.at == At::Feet && (0.8..=1.1).contains(&e.offset[1]),
            "{id} is not at the waist"
        );
    }
    // Vein Hook's channel and Vital Offering's bead sit right in front of
    // the casting palm, following it, and leave from there.
    for spell in ["vein_hook", "vital_offering"] {
        let look = fx(spell);
        let cast = look.cast.expect("it has a cast");
        for id in cast.emit.iter().chain(cast.flash.iter().flatten()) {
            let e = &file.emitters[id];
            assert!(
                e.at == At::Palm && (0.05..=0.2).contains(&e.offset[2]),
                "{spell}: {id} is not right in front of the palm"
            );
        }
        let flight = look.projectile.expect("it flies");
        assert_eq!(flight.from, registry::Launch::Palm, "{spell}");
    }
}

/// `actor` bearing `spells`, each cast by the unit beside it, in order.
fn bearing(practice: &mut Practice, actor: usize, spells: &[(&str, u8, usize)]) {
    let auras: Vec<Aura> = spells
        .iter()
        .map(|&(key, effect, caster)| Aura {
            spell: spell(key),
            effect,
            caster,
            remaining_ticks: 20,
            // A shield holds something; nothing else here does.
            amount: u32::from(key == "clotting_ward"),
        })
        .collect();
    let mut fighters = practice.arena.fighters().to_vec();
    fighters[actor].auras = arena_sim::auras::Auras::from_list(&auras).unwrap();
    let layout = practice.arena.layout().clone();
    practice.arena = Arena::restore(layout, 0, fighters, None).unwrap();
}

/// The effect of `key` that lays its aura.
fn aura_of(key: &str) -> u8 {
    (0..8)
        .find(|&effect| arena_sim::auras::aura_spec(spell(key), effect).is_some())
        .unwrap()
}

/// Whether an emitter named `name` is drawn this frame.
fn draws(practice: &Practice, name: &str) -> bool {
    let index = super::riftcaller::emitter(name);
    practice.vfx.fx.drawn_emitters().any(|e| e == index)
}

/// A link has a place on its bearer before ordinary auras, whatever came
/// first, and after what holds it; its edge is in its side's colour.
#[test]
fn a_link_is_shown_on_a_unit_crowded_with_other_auras() {
    let on = |key: &'static str, caster: usize| (key, aura_of(key), caster);
    let crowd = [
        on("ichor_carapace", 1),
        on("coagulant_skin", 1),
        on("clotting_ward", 1),
        on("thinned_blood", 0),
    ];
    let bond = on("communion_of_blood", 1);
    let limit = registry().limits.auras_per_unit;
    assert!(crowd.len() > limit, "more than are ever drawn");
    let mut practice = bloodbinders();
    let auras: Vec<_> = crowd.iter().copied().chain([bond]).collect();
    bearing(&mut practice, 1, &auras);
    frame(&mut practice, 0.016, 0.1);
    assert!(draws(&practice, "cob-ring"));
    // The enemy's own bond: a faint edge in the enemy's colour.
    let edge = practice
        .vfx
        .fx
        .tints(super::riftcaller::emitter("cob-edge"));
    assert_eq!(edge.len(), 1);
    assert_eq!(edge[0][2], crate::bond_tether::edge_color(true));
    assert!(!practice.vfx.edges.crowded_out(1, spell(bond.0)));
    assert!(practice.vfx.edges.crowded_out(1, spell("thinned_blood")));
    // What holds it still comes first.
    let held = [
        on("heartseize", 0),
        on("bloodless_swoon", 0),
        on("vertigo_bloom", 0),
    ];
    assert_eq!(held.len(), limit);
    let auras: Vec<_> = [bond].into_iter().chain(held).collect();
    bearing(&mut practice, 1, &auras);
    frame(&mut practice, 0.016, 0.2);
    assert!(!draws(&practice, "cob-ring"));
    assert!(
        practice.vfx.edges.crowded_out(1, spell(bond.0)),
        "then the plain line stands in (`bond_tether`)"
    );
}

/// Six Bloodbinders wrapped in every lasting mark of the kit leave a third
/// of the frame's shapes for the flights, zones and blows that follow.
#[test]
fn a_crowd_of_lasting_marks_leaves_room_for_what_strikes() {
    let seated = Arena::seated(arena_map::colosseum().layout, &[BLOODBINDER; 6]).unwrap();
    let mut practice = Practice::new(&arena_map::colosseum(), 3);
    practice.arena = seated;
    for actor in 0..6 {
        let marks = ["clotting_ward", "arterial_surge", "leaden_veins"];
        let auras: Vec<_> = marks.map(|key| (key, aura_of(key), actor)).to_vec();
        bearing(&mut practice, actor, &auras);
    }
    let mut units = Drawn(
        (0..6)
            .map(|n| Some(GlobalTransform::from_xyz(n as f32 * 2.0, 0.0, 0.0)))
            .collect(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );
    let mut out = Geometry::default();
    let limits = registry().limits;
    build(
        &mut practice,
        registry(),
        &mut units,
        view(),
        (0.016, 0.1),
        &mut out,
    );
    let (_, shapes) = practice.vfx.fx.draws();
    assert_eq!(
        shapes,
        limits.fx_meshes * 2 / 3,
        "full, but for the room kept"
    );
}

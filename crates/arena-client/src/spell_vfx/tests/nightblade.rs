//! The Nightblade's looks, its daggers' blows, its veil and its shades.
use arena_sim::arena::{Arena, ArenaEvent, Displacement, Position, Source};
use arena_sim::data::CombatData;
use bevy::prelude::*;
use registry::{ClipName, EMBEDDED};

use crate::Practice;
use crate::spell_vfx::registry::Registry;
use crate::spell_vfx::tests::{
    NIGHTBLADE, SHARED, applied, apply, bearing, frame, hit, nightblades, not_brown, registry,
    riftcaller, spell,
};
use crate::spell_vfx::{blades, fx_data, skin};

#[test]
fn every_nightblade_ability_has_its_own_look_in_palette_colours_without_brown() {
    let data = CombatData::embedded();
    let class = data.class("nightblade").unwrap();
    let file: registry::File = toml::from_str(EMBEDDED).unwrap();
    // The looks other classes' abilities name.
    let others: Vec<&str> = data
        .classes()
        .iter()
        .filter(|other| other.id != class.id)
        .flat_map(|other| other.abilities.iter())
        .filter_map(|ability| ability.vfx_id.as_deref())
        .collect();
    let mut seen = Vec::new();
    for ability in &class.abilities {
        let id = ability.id.as_str();
        let look = registry().look(spell(id));
        assert!(!look.fallback, "{id} names its look");
        assert!(!SHARED.contains(&look.id.as_str()), "{id}: {}", look.id);
        assert!(!others.contains(&look.id.as_str()), "{id}: {}", look.id);
        assert!(!seen.contains(&look.id), "{id} shares {}", look.id);
        seen.push(look.id.clone());
        let tint = look.parts.tint.clone().unwrap_or(registry::Tint {
            core: file.schools[&ability.school].core.clone(),
            glow: file.schools[&ability.school].glow.clone(),
        });
        assert!(not_brown(&tint.core) && not_brown(&tint.glow), "{id}");
        // A blade at an enemy swings a dagger (ADR 0139, amended
        // 2026-12-20): swept in melee, thrown
        // from range; a self technique gestures, but the two moves that
        // keep running (no blink or sprint clip yet) play none.
        let parts = &look.parts;
        let at_enemy = ability.target_type == arena_sim::data::TargetType::Enemy;
        match id {
            "shadeslip" | "moonrun" => assert_eq!(parts.clip, None, "{id}"),
            _ if ability.weapon && at_enemy => {
                assert_eq!(parts.clip, Some(ClipName::DaggerSlash), "{id}");
                // They show what the blow does, on the one struck; the
                // blade itself leaves only its weapon's faint trace.
                assert!(parts.impact.is_some(), "{id}");
                assert_eq!(parts.swing.is_some(), id == "twilight_reel", "{id}");
            }
            _ if ability.target_type == arena_sim::data::TargetType::SelfTarget => {
                assert_eq!(parts.clip, Some(ClipName::Cast), "{id}");
            }
            _ => assert!(parts.clip.is_some(), "{id}"),
        }
    }
    assert_eq!(seen.len(), class.abilities.len());
    // Its weapon swings drag a wake of their own and play the strike.
    let blades = registry()
        .swing(NIGHTBLADE)
        .expect("the Nightblade's swings have a look");
    assert!(!SHARED.contains(&blades.id.as_str()));
    assert!(!blades.fx.as_ref().unwrap().wake.is_empty());
    assert_eq!(blades.parts.clip, Some(ClipName::DaggerSlash));
}

/// How many emitters of the second generation drew anything this frame.
fn drawn_effects(practice: &Practice) -> usize {
    practice.vfx.fx.drawn_emitters().count() + practice.vfx.fx.particle_count()
}

#[test]
fn no_layer_of_the_nightblade_turns_with_the_eye() {
    crate::spell_vfx::tests::facing::none_turns("nightblade", &[]);
}

#[test]
fn what_a_blow_does_waits_for_the_blade_that_deals_it() {
    let spell = spell("hollow_rend");
    let mut practice = nightblades();
    practice.vfx.blades = vec![blades::Blade::default(); 2];
    practice.vfx.blades[0].until = 0.05;
    apply(&mut practice, vec![applied(0, 1, spell)]);
    frame(&mut practice, 0.01, 0.0);
    assert!(practice.vfx.unlanded(0, 1, spell));
    let waiting = |practice: &Practice| practice.vfx.impacts[0].age == 0.0;
    assert!(waiting(&practice));
    frame(&mut practice, 0.045, 0.05);
    assert!(waiting(&practice));
    frame(&mut practice, 0.01, 0.06);
    assert!(!practice.vfx.unlanded(0, 1, spell) && !waiting(&practice));
    // One laid again on a unit that bears it goes on meanwhile.
    let borne = [Some((spell, false)); crate::spell_vfx::edges::BORNE];
    practice.vfx.edges.bear(1, borne);
    practice.vfx.impacts[0].wait = Some(0.05);
    assert!(!practice.vfx.unlanded(0, 1, spell));
}

#[test]
fn a_dagger_stops_on_its_target_and_kicks_only_its_own_players_view() {
    let moments = registry().swing(NIGHTBLADE).unwrap().fx.as_ref().unwrap();
    let pause = moments.hit_pause;
    // It must be over before the next wind-up, 0.63 s later.
    assert!((0.03..=0.1).contains(&pause) && moments.impact_shake > 0.0);
    let held = |practice: &Practice| [0, 1].map(|actor| practice.vfx.holds(actor));
    // A blow whose blade is still on its way: the struck body stops at
    // once, the one that strikes when the blade has got there.
    let mut practice = nightblades();
    practice.vfx.blades = vec![blades::Blade::default(); 2];
    practice.vfx.blades[0].until = 0.05;
    apply(&mut practice, vec![hit(0, 1, Source::AutoAttack)]);
    frame(&mut practice, 0.01, 0.0);
    assert_eq!(held(&practice), [false, true]);
    frame(&mut practice, 0.045, 0.05);
    assert!(!practice.vfx.holds(0));
    frame(&mut practice, 0.01, 0.06);
    assert!(practice.vfx.holds(0));
    frame(&mut practice, pause, 0.06 + pause);
    assert_eq!(held(&practice), [false, false]);
    assert_eq!(practice.vfx.shakes.len(), 1);
    // Wound up in time: both at once.
    let mut practice = nightblades();
    apply(&mut practice, vec![hit(0, 1, Source::AutoAttack)]);
    frame(&mut practice, 0.01, 0.0);
    assert_eq!(held(&practice), [true, true]);
    // Somebody else's blow, and any seen by a spectator, leaves the view.
    let mut practice = nightblades();
    apply(&mut practice, vec![hit(1, 0, Source::AutoAttack)]);
    frame(&mut practice, 0.01, 0.0);
    assert!(practice.vfx.holds(1) && practice.vfx.shakes.is_empty());
    let mut practice = nightblades();
    practice.vfx.own = None;
    apply(&mut practice, vec![hit(0, 1, Source::AutoAttack)]);
    frame(&mut practice, 0.01, 0.0);
    assert!(practice.vfx.shakes.is_empty());
}

#[test]
fn the_nightblades_signature_looks_have_the_parts_its_kit_file_describes() {
    use fx_data::{Align, At, Blend, Kind};
    use riftcaller::{emitters_of, fx};
    let file = riftcaller::file();
    let e = |id: &String| &file.emitters[id];
    let all = |id: &str| emitters_of(&fx(id));
    let data = CombatData::embedded().class("nightblade").unwrap();
    for ability in &data.abilities {
        let id = ability.id.as_str();
        let look = fx(id);
        // Its two matters and nothing of another class's: cold steel and
        // black ink lit violet along its edge, with the dusk's red for the
        // two killing blows. No glass panes, no fire, no brown, no wine.
        let red = ["quiet_severance", "dusk_verdict"].contains(&id);
        for name in emitters_of(&look) {
            let e = &file.emitters[&name];
            for colour in e.color.iter().chain([&e.hot]) {
                let own = ["night-", "obsidian-", "arcane-", "white", "core"];
                assert!(
                    own.iter().any(|family| colour.starts_with(family))
                        || (colour.starts_with("ember-") && (red || id == "crossed_blades"))
                        // The broken floor.
                        || (colour.starts_with("stone-") && id == "hiltfall"),
                    "{id}: {name}: {colour}"
                );
                assert!(not_brown(colour), "{id}: {name}: {colour}");
            }
            assert!(
                !["broken-pane", "seam-line", "ribbon-fire"].contains(&e.sprite.as_str()),
                "{id}: {name}: {}",
                e.sprite
            );
        }
        // An Umbral one is dark matter, not light: ink covers what is behind.
        if ability.school == "Umbral" {
            let tint = look.tint.clone().unwrap();
            assert!(
                tint.core.starts_with("arcane-") || tint.glow.starts_with("arcane-"),
                "{id}"
            );
            assert!(
                emitters_of(&look).iter().any(|name| {
                    let e = e(name);
                    e.blend == Blend::Alpha && e.color == ["obsidian-1"]
                }),
                "{id} has ink"
            );
        }
        // What is pressed all the time stays short and never shakes the view.
        if ["twinfang_cut", "crescent_toss", "gloomscar"].contains(&id) {
            let impact = look.impact.unwrap();
            assert!(impact.duration_ms <= 620 && impact.shake == 0.0, "{id}");
        }
    }
    let aura = |id: &str| fx(id).aura.unwrap().emit;
    // Moonless Hour: the dark moon over the head, its tell; Shroud the
    // Eyes round the head.
    // Hiltfall's hangs round the head too, over the floor it broke.
    for id in ["moonless_hour", "shroud_the_eyes"] {
        assert!(
            aura(id)
                .iter()
                .all(|n| matches!(e(n).at, At::Head | At::Hand)),
            "{id}"
        );
    }
    assert!(
        aura("moonless_hour")
            .iter()
            .any(|n| e(n).at == At::Head && e(n).offset[1] >= 0.8)
    );
    // The stun and the fear read apart: one over the head, one at the back.
    assert!(aura("nightburst").iter().any(|n| e(n).offset[2] < 0.0));
    // Twilight Reel goes all the way round; Nightburst goes out along the
    // floor to its 5 m: the mark (which fills about half its square) and
    // beyond it the rolling ink, by its slowest cloud's speed, drag and life.
    assert!(fx("twilight_reel").swing.unwrap().emit.iter().any(|n| {
        let e = e(n);
        let turned = (e.spin[0] * e.life[0]).abs();
        e.align == Align::Ground
            && turned >= std::f32::consts::TAU
            && *e.size.last().unwrap() >= 6.0
    }));
    let out = fx("nightburst").swing.unwrap().emit;
    let floor = out.iter().map(e).find(|e| e.align == Align::Ground);
    assert!((10.0..=12.0).contains(floor.unwrap().size.last().unwrap()));
    let spikes = out
        .iter()
        .map(e)
        .find(|e| e.sprite == "coal-billow")
        .unwrap();
    let life = f32::midpoint(spikes.life[0], spikes.life[1]);
    let reach = |speed: f32| {
        spikes.radius
            + speed / spikes.drag * (1.0 - (-spikes.drag * life).exp())
            + spikes.size.last().unwrap() / 2.0
    };
    assert!(reach(spikes.speed[0]) > 4.0 && reach(spikes.speed[1]) > 5.0);
    // Crescent Toss flies back to the hand.
    assert!(fx("crescent_toss").projectile.unwrap().returns);
    // Pinned Shadows holds the feet.
    assert!(fx("pinned_shadows").projectile.is_some());
    assert!(aura("pinned_shadows").iter().all(|n| e(n).at == At::Feet));
    // Hiltfall stuns: stone hangs still round the head and at the end falls.
    // Hollow Rend is torn out toward its caster, along the blow. Neither
    // swipes.
    let still = aura("hiltfall");
    assert!(still.iter().all(|n| e(n).turn.abs() < 0.01));
    assert!(fx("hiltfall").aura.unwrap().still);
    let stones = still.iter().map(e).filter(|e| e.kind == Kind::Mesh);
    assert!(stones.clone().count() >= 5);
    assert!(stones.clone().all(|e| e.solid && e.at == At::Head));
    let fall = fx("hiltfall").aura_end.unwrap().emit;
    assert!(fall.iter().any(|n| e(n).gravity > 5.0));
    let torn = fx("hollow_rend").impact.unwrap().emit;
    assert!(torn.iter().any(|n| e(n).kind == fx_data::Kind::Ribbon));
    assert!(fx("hiltfall").swing.is_none() && fx("hollow_rend").swing.is_none());
    // Quiet Severance: one bright line, and red out of it; Dusk Verdict
    // falls from above on a red floor.
    let verdict = fx("dusk_verdict").impact.unwrap().emit;
    assert!(
        verdict
            .iter()
            .any(|n| e(n).sprite == "verdict" && e(n).offset[1] > 2.0)
    );
    let reds = |id: &str| {
        all(id)
            .iter()
            .filter(|n| e(n).color[0].starts_with("ember-") || e(n).hot.starts_with("ember-"))
            .count()
    };
    assert!(reds("quiet_severance") >= 1 && reds("dusk_verdict") > reds("quiet_severance"));
    // Shadeslip streaks; Pall of Night marks its circle and scales to it;
    // the Veil's smoke is faint, and leaving it draws nothing that would
    // show where its wearer went (ADR 0112).
    assert!(fx("shadeslip").trail.is_some());
    assert!(
        fx("pall_of_night")
            .ground
            .unwrap()
            .emit
            .iter()
            .all(|n| e(n).fit)
    );
    assert!(
        aura("draw_the_veil")
            .iter()
            .all(|n| e(n).alpha.iter().all(|a| *a <= 0.6))
    );
    assert!(fx("draw_the_veil").aura_end.is_none());
    // Light is for the killing blows alone: a dark class does not glow.
    for ability in &data.abilities {
        let lit = all(&ability.id).iter().any(|n| e(n).kind == Kind::Light);
        let killing = ["quiet_severance", "dusk_verdict"].contains(&ability.id.as_str());
        assert!(!lit || killing, "{}", ability.id);
    }
}

#[test]
fn a_crescent_flies_out_bursts_and_returns_to_the_hand() {
    let toss = spell("crescent_toss");
    let mut practice = nightblades();
    apply(&mut practice, vec![hit(0, 1, Source::Spell(toss))]);
    assert_eq!(practice.vfx.projectiles.len(), 1);
    assert!(!practice.vfx.projectiles[0].back);
    assert!(practice.vfx.impacts.is_empty(), "the burst waits");
    assert_eq!(practice.vfx.gesture(0).unwrap().clip, ClipName::DaggerSlash);
    frame(&mut practice, 0.01, 0.0);
    assert!(drawn_effects(&practice) > 0);
    // Arrived: the burst starts and the blade turns back.
    frame(&mut practice, 1.0, 0.1);
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.projectiles.len(), 1);
    assert!(practice.vfx.projectiles[0].back);
    frame(&mut practice, 0.01, 0.2);
    assert!(drawn_effects(&practice) > 0);
    // In the hand: gone, with no second burst.
    frame(&mut practice, 1.0, 0.3);
    assert!(practice.vfx.projectiles.is_empty() && practice.vfx.impacts.is_empty());
    // A thrower slipping into hiding on the way back: the blade is gone.
    let mut practice = nightblades();
    apply(&mut practice, vec![hit(0, 1, Source::Spell(toss))]);
    frame(&mut practice, 1.0, 0.1);
    assert!(practice.vfx.projectiles[0].back);
    practice.hidden = vec![true, false];
    frame(&mut practice, 0.01, 0.2);
    assert!(practice.vfx.projectiles.is_empty());
    // A hidden thrower: no flight and no clip; the struck one still sees
    // the burst.
    let mut practice = nightblades();
    practice.hidden = vec![true, false];
    apply(&mut practice, vec![hit(0, 1, Source::Spell(toss))]);
    assert!(practice.vfx.projectiles.is_empty() && practice.vfx.gesture(0).is_none());
    assert_eq!(practice.vfx.impacts.len(), 1);
}

#[test]
fn a_nightblade_swing_and_strike_ask_their_clips_and_burst() {
    // No arc beside her for a swing: its wake follows the blade (`blades`).
    let mut practice = nightblades();
    apply(&mut practice, vec![hit(0, 1, Source::AutoAttack)]);
    assert!(practice.vfx.swings.is_empty());
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.gesture(0).unwrap().clip, ClipName::DaggerSlash);
    // Hiltfall: one burst and one clip for its blow and its stun, no swipe.
    let mut practice = nightblades();
    let hiltfall = spell("hiltfall");
    apply(
        &mut practice,
        vec![
            ArenaEvent::ControlApplied {
                actor: 0,
                target: 1,
                spell: hiltfall,
                control: arena_sim::spells::Control::Stun,
                duration_ticks: 90,
            },
            applied(0, 1, hiltfall),
        ],
    );
    assert!(practice.vfx.swings.is_empty());
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.gesture(0).unwrap().clip, ClipName::DaggerSlash);
    // Hollow Rend tells the Gloomscar it lays: that one bursts on its own
    // only, and shows on the body only once the wound is gone.
    let (rend, scar) = (spell("hollow_rend"), spell("gloomscar"));
    let mut practice = nightblades();
    apply(
        &mut practice,
        vec![applied(0, 1, rend), applied(0, 1, scar)],
    );
    assert_eq!(practice.vfx.impacts.len(), 1);
    let mut practice = nightblades();
    apply(&mut practice, vec![applied(0, 1, scar)]);
    assert_eq!(practice.vfx.impacts.len(), 1);
    let drawn = |auras: &[(&str, u8, u32)]| {
        let mut practice = bearing(nightblades(), auras);
        frame(&mut practice, 0.016, 1.0);
        let mut drawn: Vec<_> = practice.vfx.fx.drawn_emitters().collect();
        drawn.sort_unstable();
        drawn
    };
    let wound = ("hollow_rend", 0, 0);
    assert_eq!(drawn(&[wound]), drawn(&[wound, ("gloomscar", 0, 0)]));
    // The seam and the hole are in the body itself, one of them at a time.
    let skins = |auras: &[(&str, u8, u32)]| -> Vec<String> {
        let practice = bearing(nightblades(), auras);
        (0..2)
            .flat_map(|unit| skin::borne(&practice, registry(), unit))
            .map(|(look, ..)| look)
            .collect()
    };
    assert_eq!(skins(&[("gloomscar", 0, 0)]), ["gloomscar"]);
    assert_eq!(skins(&[("gloomscar", 0, 0), wound]), ["hollow-rend"]);
    // Twilight Reel: one spin however many enemies it strikes.
    let mut practice = Practice::new(&arena_map::colosseum(), 2);
    practice.arena = Arena::seated(arena_map::colosseum().layout, &[NIGHTBLADE; 4]).unwrap();
    let reel = spell("twilight_reel");
    apply(
        &mut practice,
        vec![
            hit(0, 1, Source::Spell(reel)),
            hit(0, 3, Source::Spell(reel)),
        ],
    );
    assert_eq!(practice.vfx.swings.len(), 1);
    assert_eq!(practice.vfx.impacts.len(), 2, "a burst on each, no flight");
}

#[test]
fn the_veil_and_what_keeps_it_draw_only_for_those_who_see_the_nightblade() {
    let veil = spell("draw_the_veil");
    // Drawing it: a glint and the cast gesture for those who see the
    // Nightblade (itself, an ally, an enemy within its few steps).
    let mut practice = nightblades();
    apply(&mut practice, vec![applied(0, 0, veil)]);
    assert_eq!(practice.vfx.flashes.len(), 1);
    assert_eq!(practice.vfx.gesture(0).unwrap().clip, ClipName::Cast);
    // To an enemy it is hidden from: nothing at all.
    let mut practice = nightblades();
    practice.hidden = vec![true, false];
    apply(&mut practice, vec![applied(0, 0, veil)]);
    assert!(practice.vfx.is_empty() && practice.vfx.gesture(0).is_none());
    // Its smoke, Become the Dark's and Moonrun's motes: drawn while seen,
    // nothing while hidden.
    // (The Veil's aura holds the duration it was put on with.)
    let worn = [
        ("draw_the_veil", 0, 90),
        ("become_the_dark", 0, 0),
        ("moonrun", 2, 0),
    ];
    for (id, _, _) in worn {
        assert!(registry().look(spell(id)).parts.aura.is_some(), "{id}");
    }
    let mut practice = bearing(nightblades(), &worn);
    frame(&mut practice, 0.2, 0.0);
    assert!(drawn_effects(&practice) > 0);
    let mut practice = bearing(nightblades(), &worn);
    practice.hidden = vec![true, false];
    assert!(frame(&mut practice, 0.2, 0.0).is_empty());
    assert_eq!(drawn_effects(&practice), 0);
    // Shadeslip, which keeps the Veil: a streak and a glint, no clip; to
    // a viewer it is hidden from, nothing.
    let slip = |actor| ArenaEvent::Displaced {
        actor,
        target: actor,
        spell: spell("shadeslip"),
        kind: Displacement::Teleport,
        from: Position { x: 0, z: 0 },
        to: Position { x: 0, z: -7_500 },
    };
    let mut practice = nightblades();
    apply(&mut practice, vec![slip(0)]);
    assert_eq!(practice.vfx.streaks.len(), 1);
    assert_eq!(practice.vfx.flashes.len(), 1);
    assert!(practice.vfx.gesture(0).is_none());
    let mut practice = nightblades();
    practice.hidden = vec![true, false];
    apply(&mut practice, vec![slip(0)]);
    assert!(practice.vfx.is_empty());
    // Shroud the Eyes from the Veil (instant, keeping it): the shrouded
    // enemy sees the burst on itself, never a flight, glint or gesture
    // from where the Nightblade stands.
    let shroud = spell("shroud_the_eyes");
    let mut practice = nightblades();
    practice.hidden = vec![true, false];
    apply(
        &mut practice,
        vec![
            ArenaEvent::ControlApplied {
                actor: 0,
                target: 1,
                spell: shroud,
                control: arena_sim::spells::Control::Incapacitate,
                duration_ticks: 180,
            },
            applied(0, 1, shroud),
        ],
    );
    assert!(practice.vfx.projectiles.is_empty() && practice.vfx.flashes.is_empty());
    assert!(practice.vfx.gesture(0).is_none());
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.impacts[0].unit, 1);
}

#[test]
fn the_shades_copied_blows_draw_on_the_shade_only_where_it_is_seen() {
    // A real Umbral Double: two Nightblades in reach, the shade rising by
    // the target.
    let seated = Arena::seated(arena_map::colosseum().layout, &[NIGHTBLADE, NIGHTBLADE]).unwrap();
    let mut fighters = seated.fighters().to_vec();
    fighters[0].position = Position { x: 0, z: 0 };
    fighters[1].position = Position { x: 0, z: -1_500 };
    let layout = seated.layout().clone();
    let mut arena = Arena::restore(layout, 0, fighters, None).unwrap();
    arena.set_auto_attacks(false);
    arena.step(&[arena_sim::arena::ArenaCommand::Cast {
        actor: 0,
        spell: spell("umbral_double"),
        target: Some(1),
    }]);
    let shade = arena.fighters().len() - 1;
    assert!(arena.fighters()[shade].unit.is_some(), "the shade rose");
    let cut = spell("twinfang_cut");
    let with_shade = |hidden: Vec<bool>| {
        let mut practice = nightblades();
        practice.arena = arena.clone();
        practice.hidden = hidden;
        practice
    };
    // Seen: the copy bursts on the target and asks the shade's clip.
    let mut practice = with_shade(vec![false; shade + 1]);
    apply(&mut practice, vec![hit(shade, 1, Source::Spell(cut))]);
    assert!(practice.vfx.gesture(shade).is_some());
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.impacts[0].unit, 1);
    // A shade hidden from the viewer: nothing on it; the struck unit
    // still bursts.
    let mut hidden = vec![false; shade + 1];
    hidden[shade] = true;
    let mut practice = with_shade(hidden);
    apply(&mut practice, vec![hit(shade, 1, Source::Spell(cut))]);
    assert!(practice.vfx.swings.is_empty() && practice.vfx.flashes.is_empty());
    assert!(practice.vfx.gesture(shade).is_none());
    assert_eq!(practice.vfx.impacts.len(), 1);
    // The shade never swings a weapon of its own.
    let mut practice = with_shade(vec![false; shade + 1]);
    apply(&mut practice, vec![hit(shade, 1, Source::AutoAttack)]);
    assert!(practice.vfx.is_empty());
}

#[test]
fn a_bad_projectile_is_refused() {
    let data = CombatData::embedded();
    let from = "shape = \"shard\"";
    let errors = Registry::parse(&EMBEDDED.replacen(from, "shape = \"boomerang\"", 1), data)
        .expect_err("must be refused");
    assert!(
        errors.iter().any(|e| e.contains("boomerang")),
        "{errors:#?}"
    );
    // The Nightblade's crescent (the Bloodbinder's Vein Hook returns too).
    let from = "max_flight_ms = 420, arc = 0.3, returns = true";
    assert_eq!(EMBEDDED.matches(from).count(), 1);
    let errors = Registry::parse(
        &EMBEDDED.replacen(from, "max_flight_ms = 420, arc = 0.3, returns = 1", 1),
        data,
    )
    .expect_err("must be refused");
    assert!(errors.iter().any(|e| e.contains("returns")), "{errors:#?}");
}

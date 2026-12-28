//! The Gladiator's looks, swings and clips, and what a bad entry says.
use arena_sim::arena::{ActiveCastState, Arena, ArenaEvent, Displacement, Position, Source};
use arena_sim::auras::Aura;
use arena_sim::classes::Class;
use arena_sim::data::CombatData;
use bevy::prelude::*;
use registry::{ClipName, EMBEDDED};

use crate::Practice;
use crate::spell_vfx::effects::Of;
use crate::spell_vfx::registry::Registry;
use crate::spell_vfx::tests::{
    GLADIATOR, SHARED, applied, apply, frame, gladiators, hit, not_brown, registry, spell,
};

#[test]
fn every_gladiator_ability_has_its_own_look_in_palette_colours_without_brown() {
    let data = CombatData::embedded();
    let class = data.class("gladiator").unwrap();
    let file: registry::File = toml::from_str(EMBEDDED).unwrap();
    let mut seen = Vec::new();
    for ability in &class.abilities {
        let look = registry().look(spell(&ability.id));
        assert!(!look.fallback, "{} names its look", ability.id);
        assert!(
            !SHARED.contains(&look.id.as_str()),
            "{}: {}",
            ability.id,
            look.id
        );
        assert!(
            !seen.contains(&look.id),
            "{} shares {}",
            ability.id,
            look.id
        );
        seen.push(look.id.clone());
        let tint = look.parts.tint.clone().unwrap_or(registry::Tint {
            core: file.schools[&ability.school].core.clone(),
            glow: file.schools[&ability.school].glow.clone(),
        });
        assert!(
            not_brown(&tint.core) && not_brown(&tint.glow),
            "{}",
            ability.id
        );
        // A weapon strike sweeps the blade and plays the strike, a channel
        // turns it (the cast clip plays anyway), the rest gesture.
        let parts = &look.parts;
        if ability.weapon && ability.cast_time_ms == 0 {
            assert!(parts.swing.is_some(), "{}", ability.id);
            assert_eq!(parts.clip, Some(ClipName::Attack), "{}", ability.id);
        } else if ability.weapon {
            assert!(
                parts.swing.is_some_and(|swing| swing.spin != 0.0),
                "{}",
                ability.id
            );
        } else if ability.target_type == arena_sim::data::TargetType::SelfTarget {
            assert_eq!(parts.clip, Some(ClipName::Cast), "{}", ability.id);
        }
    }
    assert_eq!(seen.len(), class.abilities.len());
    // The weapon swings draw the class's own look too.
    let arc = registry()
        .swing(GLADIATOR)
        .expect("the Gladiator's swings have a look");
    assert!(!SHARED.contains(&arc.id.as_str()) && !arc.fx.as_ref().unwrap().wake.is_empty());
    assert_eq!(arc.parts.clip, Some(ClipName::Attack));
    // Classes without weapon swings have no swing look.
    assert!(registry().swing(Class::PlagueDoctor).is_none());
}

#[test]
fn the_gladiators_signature_looks_have_the_parts_its_kit_file_describes() {
    let look = |id: &str| registry().look(spell(id)).clone();
    let tint = |id: &str| look(id).parts.tint.map(|t| (t.core, t.glow));
    // Roar of the Stands: a gold dust aura, wide and many-moted.
    let roar = look("roar_of_the_stands");
    let dust = roar.parts.aura.unwrap();
    assert!(dust.motes >= 8 && dust.radius >= 0.8);
    assert!(tint("roar_of_the_stands").unwrap().0.starts_with("gold-"));
    // Crowd-Pleaser chops from overhead; Sweeping Cut sweeps level.
    assert!(look("crowd_pleaser").parts.swing.unwrap().tilt >= 60.0);
    assert!(look("sweeping_cut").parts.swing.unwrap().tilt.abs() <= 20.0);
    // Decapitate: the heaviest strike, edged in crimson.
    let decapitate = look("decapitate").parts.impact.unwrap();
    assert!(decapitate.size >= look("sweeping_cut").parts.impact.unwrap().size);
    assert!(tint("decapitate").unwrap().1.starts_with("ember-"));
    // Millwheel turns for its channel.
    assert!(look("millwheel").parts.swing.unwrap().spin != 0.0);
    // Broadside: a wide swat, a trail behind each enemy it throws.
    let broadside = look("broadside").parts;
    assert!(broadside.swing.unwrap().radius >= 2.0 && broadside.trail.is_some());
    // Headlong and Vaulting Strike: trails; the vault's landing circle and
    // its empowered blow.
    assert!(look("headlong").parts.trail.is_some());
    let vault = look("vaulting_strike").parts;
    assert!(vault.trail.is_some() && vault.ground.is_some() && vault.impact.is_some());
    // Guardbreaker shatters: the most shards.
    assert!(look("guardbreaker").parts.impact.unwrap().shards >= 12);
    // Champion's Guard: glints before the chest and a glint on each parry.
    let guard = look("champions_guard").parts;
    assert!(guard.aura.is_some() && guard.impact.is_some());
    // Fistful of Sand: a pale sand toss and grit about the eyes.
    let sand = look("fistful_of_sand").parts;
    assert!(sand.projectile.is_some() && sand.aura.unwrap().height >= 1.6);
    assert!(tint("fistful_of_sand").unwrap().0.starts_with("sand-"));
    // The bleeds are crimson.
    for bleed in ["heel_cutter", "serrated_draw"] {
        let (core, glow) = tint(bleed).unwrap();
        assert!(
            core.starts_with("ember-") && glow.starts_with("ember-"),
            "{bleed}"
        );
        assert!(look(bleed).parts.aura.is_some(), "{bleed}");
    }
    // Heel Cutter cuts low.
    assert!(look("heel_cutter").parts.swing.unwrap().height <= 0.5);
}

#[test]
fn a_gladiator_swing_bursts_and_asks_the_strike_clip() {
    let mut practice = gladiators();
    apply(&mut practice, vec![hit(0, 1, Source::AutoAttack)]);
    // No arc beside the body: its trace follows the blade (`blades`).
    assert!(practice.vfx.swings.is_empty() && practice.vfx.swung(0).is_some());
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.impacts[0].of, Of::Weapon(GLADIATOR));
    let gesture = practice.vfx.gesture(0).unwrap();
    assert_eq!(gesture.clip, ClipName::Attack);
    assert!(practice.vfx.gesture(1).is_none());
    // A hidden swinger: no arc and no clip; the struck player still sees
    // the burst.
    let mut practice = gladiators();
    practice.hidden = vec![false, true];
    apply(&mut practice, vec![hit(1, 0, Source::AutoAttack)]);
    assert!(practice.vfx.swung(1).is_none() && practice.vfx.gesture(1).is_none());
    assert_eq!(practice.vfx.impacts.len(), 1);
}

#[test]
fn a_gladiator_strike_sweeps_and_asks_its_clip_once_however_many_events() {
    let mut practice = gladiators();
    let cut = spell("serrated_draw");
    apply(
        &mut practice,
        vec![hit(0, 1, Source::Spell(cut)), applied(0, 1, cut)],
    );
    assert_eq!(
        practice.vfx.swings.len(),
        1,
        "one sweep for the blow and its aura"
    );
    assert_eq!(practice.vfx.swings[0].of, Of::Spell(cut));
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.gesture(0).unwrap().clip, ClipName::Attack);
    assert!(!frame(&mut practice, 0.01, 0.0).is_empty());
    // A shout: the hand glow, its motes and the cast gesture.
    let mut practice = gladiators();
    let roar = spell("roar_of_the_stands");
    apply(&mut practice, vec![applied(0, 0, roar)]);
    assert_eq!(practice.vfx.flashes.len(), 1);
    assert!(practice.vfx.swings.is_empty());
    assert_eq!(practice.vfx.gesture(0).unwrap().clip, ClipName::Cast);
}

#[test]
fn a_move_that_neither_hits_nor_lays_an_aura_still_shows_its_cast() {
    // Broadside knocks up to three enemies back and deals no damage: one
    // sweep and one clip however many it throws.
    let mut practice = Practice::new(&arena_map::colosseum(), 2);
    practice.arena = Arena::seated(
        arena_map::colosseum().layout,
        &[GLADIATOR, GLADIATOR, GLADIATOR, GLADIATOR],
    )
    .unwrap();
    let broadside = spell("broadside");
    let thrown = |target| ArenaEvent::Displaced {
        actor: 0,
        target,
        spell: broadside,
        kind: Displacement::Knockback,
        from: Position { x: 0, z: 0 },
        to: Position { x: 0, z: -5_000 },
    };
    apply(&mut practice, vec![thrown(1), thrown(3)]);
    assert_eq!(practice.vfx.swings.len(), 1);
    assert_eq!(practice.vfx.gesture(0).unwrap().clip, ClipName::Attack);
    // Headlong's charge: its flash on the Gladiator, no clip (the run
    // plays from the movement).
    let mut practice = gladiators();
    let headlong = spell("headlong");
    apply(
        &mut practice,
        vec![ArenaEvent::Displaced {
            actor: 0,
            target: 0,
            spell: headlong,
            kind: Displacement::Charge,
            from: Position { x: 0, z: 0 },
            to: Position { x: 0, z: -9_000 },
        }],
    );
    assert_eq!(practice.vfx.flashes.len(), 1);
    assert!(practice.vfx.gesture(0).is_none());
    // A hidden mover shows nothing.
    let mut practice = gladiators();
    practice.hidden = vec![false, true];
    apply(
        &mut practice,
        vec![ArenaEvent::Displaced {
            actor: 1,
            target: 0,
            spell: broadside,
            kind: Displacement::Knockback,
            from: Position { x: 0, z: 0 },
            to: Position { x: 0, z: 5_000 },
        }],
    );
    assert!(practice.vfx.swings.is_empty() && practice.vfx.gesture(1).is_none());
}

#[test]
fn millwheel_turns_its_arc_while_the_channel_lasts() {
    let mut practice = gladiators();
    let millwheel = spell("millwheel");
    let mut fighters = practice.arena.fighters().to_vec();
    fighters[0].active_cast = Some(ActiveCastState {
        spell: millwheel,
        target: Some(1),
        point: None,
        remaining_ticks: millwheel.spell().cast_ticks / 2,
        total_ticks: millwheel.spell().cast_ticks,
    });
    let layout = practice.arena.layout().clone();
    practice.arena = Arena::restore(layout.clone(), 0, fighters.clone(), None).unwrap();
    assert!(!frame(&mut practice, 0.01, 0.0).is_empty());
    assert!(
        practice.vfx.swings.is_empty(),
        "drawn from the state, not kept"
    );
    // Hidden, or no longer channelling: nothing.
    practice.hidden = vec![true, false];
    assert!(frame(&mut practice, 0.01, 0.1).is_empty());
    fighters[0].active_cast = None;
    let mut practice = gladiators();
    practice.arena = Arena::restore(layout, 0, fighters, None).unwrap();
    assert!(frame(&mut practice, 0.01, 0.2).is_empty());
}

#[test]
fn a_parry_glints_on_the_parrier_under_its_guard_and_shows_the_turned_swing() {
    let mut practice = gladiators();
    let guard = spell("champions_guard");
    let mut fighters = practice.arena.fighters().to_vec();
    fighters[1].auras = arena_sim::auras::Auras::from_list(&[Aura {
        spell: guard,
        effect: 0,
        caster: 1,
        remaining_ticks: 90,
        amount: 0,
    }])
    .unwrap();
    let layout = practice.arena.layout().clone();
    practice.arena = Arena::restore(layout, 0, fighters, None).unwrap();
    let parried = ArenaEvent::Parried {
        actor: 0,
        target: 1,
        source: Source::AutoAttack,
    };
    apply(&mut practice, vec![parried]);
    assert_eq!(
        practice.vfx.impacts.len(),
        1,
        "the glint, no burst on a turned blow"
    );
    assert_eq!(practice.vfx.impacts[0].unit, 1);
    assert_eq!(practice.vfx.impacts[0].of, Of::Spell(guard));
    assert!(practice.vfx.swung(0).is_some(), "the swing that was turned");
    // Without a parry stance (another rule turned it), no glint.
    let mut practice = gladiators();
    apply(&mut practice, vec![parried]);
    assert!(practice.vfx.impacts.is_empty());
}

#[test]
fn a_slot_taken_by_someone_else_loses_its_effects_and_clip_and_no_others() {
    let mut practice = gladiators();
    let blows = vec![hit(0, 1, Source::AutoAttack), hit(1, 0, Source::AutoAttack)];
    apply(&mut practice, blows);
    let units = |practice: &Practice| {
        let mut units: Vec<usize> = practice.vfx.impacts.iter().map(|i| i.unit).collect();
        units.extend(practice.vfx.swings.iter().map(|s| s.unit));
        units.sort_unstable();
        units.dedup();
        units
    };
    assert_eq!(units(&practice), [0, 1]);
    assert!(practice.vfx.gesture(0).is_some() && practice.vfx.gesture(1).is_some());
    practice.vfx.forget(0);
    assert_eq!(units(&practice), [1]);
    assert!(practice.vfx.gesture(0).is_none() && practice.vfx.gesture(1).is_some());
}

#[test]
fn a_bad_weapon_swing_or_tint_entry_is_refused() {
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
    let errors = refused("[classes.gladiator]", "[classes.gladiatrix]");
    mentions(&errors, &["classes.gladiatrix", "not a class"]);
    let cane = "weapon = \"weapons/plaguedoctor-vial-cane.glb\"\n";
    let errors = refused(cane, &format!("{cane}swing = \"gladiator-arc\"\n"));
    mentions(&errors, &["classes.plaguedoctor.swing", "no weapon swings"]);
    let errors = refused("swing = \"gladiator-arc\"", "swing = \"gladiator-whirl\"");
    mentions(&errors, &["classes.gladiator.swing", "gladiator-whirl"]);
    // A swing takes its colours from the weapon: none of its own.
    let arc = "[fx.gladiator-arc]\n";
    let errors = refused(
        arc,
        &format!("{arc}tint = {{ core = \"stone-7\", glow = \"gold-3\" }}\n"),
    );
    mentions(&errors, &["classes.gladiator.swing", "`tint`"]);
    // A staff may hang head up, but no weapon turns right round, and a wrist
    // goes only so far.
    let errors = refused("back = { tilt = 214.0,", "back = { tilt = 300.0,");
    mentions(&errors, &["weapons.tidesinger-bell-staff.back", "300"]);
    let errors = refused("wrist = 45.0, foot = 1.129", "wrist = 95.0, foot = 1.129");
    mentions(&errors, &["weapons.tidesinger-bell-staff.carry", "95"]);
    // Covered whole it is set into a map of its own.
    let staff = "[weapons.tidesinger-bell-staff]\n";
    let errors = refused(&format!("{staff}carved = true\n"), staff);
    mentions(
        &errors,
        &["weapons.tidesinger-bell-staff.glow.whole", "carved"],
    );
    let edge = "[emitters.sg-edge]\n";
    let at = EMBEDDED.find(edge).unwrap();
    let mut text = EMBEDDED.to_owned();
    let color = at + text[at..].find("[\"glow\"]").unwrap();
    text.replace_range(color..color + 8, "[\"night-12\"]");
    let errors = Registry::parse(&text, data).expect_err("must be refused");
    mentions(
        &errors,
        &["classes.nightblade.swing", "sg-edge", "night-12"],
    );
    let voidblade = "[weapons.moonlit-voidblade]\nswing = { core = \"arcane-6\"";
    let errors = refused(voidblade, &voidblade.replace("arcane-6", "arcane-99"));
    mentions(&errors, &["weapons.moonlit-voidblade.swing", "arcane-99"]);
    let errors = refused("[held]\n", "[held]\ndefault = \"props/greatsword.fbx\"\n");
    mentions(&errors, &["held.default", "props/greatsword.fbx"]);
    let pair = "weapon_left = \"weapons/moonlit-voidblade.glb\"";
    let errors = refused(pair, "weapon_left = \"moonlit-voidblade\"");
    mentions(
        &errors,
        &["classes.nightblade.weapon_left", "weapons/<name>.glb"],
    );
    let right = "[classes.nightblade]\nweapon = \"weapons/moonlit-voidblade.glb\"\n";
    let errors = refused(right, "[classes.nightblade]\n");
    mentions(&errors, &["classes.nightblade.weapon_left", "right hand"]);
    let errors = refused(
        "tint = { core = \"gold-6\", glow = \"leaf-4\" }",
        "tint = { core = \"gold-6\", glow = \"lime\" }",
    );
    mentions(&errors, &["vfx.victors-draught.tint.glow", "lime"]);
    let errors = refused("arc = 220.0,", "arc = 720.0,");
    mentions(&errors, &["vfx.millwheel.swing.arc"]);
    let errors = refused("spin = -1.6,", "spin = -16.0,");
    mentions(&errors, &["vfx.millwheel.swing.spin"]);
    let errors = refused("swings = 16", "swings = 0");
    mentions(&errors, &["limits.swings"]);
    // A tint or a clip alone draws nothing: no look.
    let errors = refused(
        "[vfx.veil]\ncast = { size = 0.14, pulse_hz = 1.0, flash_ms = 220, brightness = 1.2 }",
        "[vfx.veil]\nclip = \"cast\"",
    );
    mentions(&errors, &["vfx.veil", "no parts"]);
    let errors = refused(
        "clip = \"attack\"\nswing = { arc = 70.0",
        "clip = \"lunge\"\nswing = { arc = 70.0",
    );
    mentions(&errors, &["lunge"]);
    // A summoned unit's looks (the Necromancer's step e): the unit must be
    // one of the combat data's, name at least one look, and each look must
    // exist and have the part it draws. (Every unit swings: the combat
    // data refuses an `attack.swing_ms` of 0, so a unit's swing look
    // always has swings to draw.)
    let errors = refused("[units.ghoul]", "[units.ghast]");
    mentions(&errors, &["units.ghast", "not a unit of the combat data"]);
    let errors = refused(
        "[units.ghoul]\nswing = \"ghoul-claw\"\nrise = \"ghoul-rise\"\nbody = \"ghoul-eyes\"\n",
        "[units.ghoul]\n",
    );
    mentions(&errors, &["units.ghoul", "names none of"]);
    let errors = refused("rise = \"ghoul-rise\"", "rise = \"ghoul-eyes\"");
    mentions(
        &errors,
        &["units.ghoul.rise", "ghoul-eyes", "no `impact` part"],
    );
    let errors = refused("body = \"ghoul-eyes\"", "body = \"ghoul-claw\"");
    mentions(
        &errors,
        &["units.ghoul.body", "ghoul-claw", "no `aura` part"],
    );
    let errors = refused("swing = \"ghoul-claw\"", "swing = \"ghoul-eyes\"");
    mentions(
        &errors,
        &["units.ghoul.swing", "ghoul-eyes", "no `swing` part"],
    );
    let errors = refused("body = \"ghoul-eyes\"", "body = \"ghoul-glow\"");
    mentions(
        &errors,
        &["units.ghoul.body", "ghoul-glow", "not a look of `vfx`"],
    );
}

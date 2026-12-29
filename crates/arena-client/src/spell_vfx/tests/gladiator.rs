//! The Gladiator's looks, swings and clips, and what a bad entry says.
use arena_sim::arena::{ActiveCastState, Arena, ArenaEvent, Displacement, Position, Source};
use arena_sim::auras::Aura;
use arena_sim::classes::Class;
use arena_sim::data::CombatData;
use bevy::prelude::*;
use registry::{ClipName, EMBEDDED};

use crate::Practice;
use crate::spell_vfx::effects::Of;
use crate::spell_vfx::fx_data;
use crate::spell_vfx::registry::Registry;
use crate::spell_vfx::tests::facing::none_turns;
use crate::spell_vfx::tests::{
    GLADIATOR, SHARED, applied, apply, frame, gladiators, hit, not_brown, registry, riftcaller,
    spell,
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
        // A weapon strike plays the strike and shows what it does, never a
        // sweep beside the body (the blade leaves its own faint trace); a
        // channel shows itself the whole time (the cast clip plays anyway),
        // the rest gesture.
        let parts = &look.parts;
        assert!(parts.swing.is_none(), "{}", ability.id);
        if ability.weapon && ability.cast_time_ms == 0 {
            assert!(look.fx.is_some(), "{}", ability.id);
            assert_eq!(parts.clip, Some(ClipName::Attack), "{}", ability.id);
        } else if ability.weapon {
            assert!(!look.fx.as_ref().unwrap().cast.is_empty(), "{}", ability.id);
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
    use riftcaller::{emitters_of, fx};
    let look = |id: &str| registry().look(spell(id)).clone();
    // The told looks: steel, stone, dust and blood, and no light of magic.
    let told = [
        "sweeping_cut",
        "crowd_pleaser",
        "millwheel",
        "decapitate",
        "pommel_crack",
        "skull_ringer",
        "heel_cutter",
        "broadside",
        "headlong",
        "vaulting_strike",
        "serrated_draw",
        "guardbreaker",
        "roar_of_the_stands",
        "fistful_of_sand",
        "champions_guard",
        "grit",
        "victors_draught",
        "unchained",
        "champions_challenge",
    ];
    let file = riftcaller::file();
    for id in told {
        let look = fx(id);
        let tint = look.tint.clone().unwrap();
        assert!(not_brown(&tint.core) && not_brown(&tint.glow), "{id}");
        for name in emitters_of(&look) {
            let e = &file.emitters[&name];
            for colour in e.color.iter().chain([&e.hot]) {
                let own = [
                    "stone-",
                    "obsidian-",
                    "sand-",
                    "ember-",
                    "gold-",
                    "white",
                    "core",
                    "glow",
                    "accent",
                ];
                let known = own.iter().any(|family| colour.starts_with(family));
                assert!(known && not_brown(colour), "{id}: {name}: {colour}");
            }
        }
    }
    let red = |list: &[String]| {
        let all = |e: &fx_data::EmitterFile| e.color.iter().all(|c| c.starts_with("ember-"));
        list.iter().any(|name| all(&file.emitters[name]))
    };
    let impact = |id: &str| fx(id).impact.unwrap();
    // The cuts bleed, the blunt blows and the shoves do not open anyone.
    for cut in [
        "sweeping_cut",
        "decapitate",
        "heel_cutter",
        "serrated_draw",
        "millwheel",
    ] {
        assert!(red(&impact(cut).emit), "{cut}");
    }
    for blunt in ["skull_ringer", "guardbreaker", "crowd_pleaser"] {
        assert!(!red(&impact(blunt).emit), "{blunt}");
    }
    // Decapitate: the line first, dark; then a beat of nothing; then the gout.
    let late = |name: &String| file.emitters[name].delay_ms;
    let gout: Vec<u32> = impact("decapitate").emit.iter().map(late).collect();
    assert!(gout.contains(&0) && gout.iter().all(|&ms| ms == 0 || ms >= 250));
    // The two that keep bleeding show it as long as they last, and Skull
    // Ringer's stun holds the body as the blow found it.
    for wound in ["heel_cutter", "serrated_draw"] {
        assert!(red(&fx(wound).aura.unwrap().emit), "{wound}");
        assert!(fx(wound).aura_end.is_some(), "{wound}");
    }
    let ringer = fx("skull_ringer");
    assert!(ringer.aura.unwrap().still && ringer.aura_end.is_some());
    // What a blow does only sometimes is told only then.
    let when = |id: &str| impact(id).more.map(|more| more.when);
    assert_eq!(when("crowd_pleaser"), Some(fx_data::When::Stunned));
    assert_eq!(when("guardbreaker"), Some(fx_data::When::ShieldBroken));
    assert_eq!(when("pommel_crack"), Some(fx_data::When::Interrupted));
    // Moves mark the floor they cross; the vault, where it lands, and what
    // it strikes there when it is empowered.
    for id in ["broadside", "headlong", "vaulting_strike"] {
        assert!(look(id).parts.trail.is_some(), "{id}");
    }
    let vault = fx("vaulting_strike");
    assert!(vault.ground.is_some() && vault.ground_end.is_some() && vault.impact.is_some());
    // The stances, the shout, the sand and the challenge show for as long as
    // they last and say when they are over.
    let lasts = |id: &str| -> Vec<&fx_data::EmitterFile> {
        let look = fx(id);
        assert!(look.aura_end.is_some(), "{id}");
        let aura = look.aura.unwrap().emit;
        aura.iter().map(|name| &file.emitters[name]).collect()
    };
    // Roar of the Stands: dust, wide and thick, and gold struck off the
    // floor, for the enemy to see; none of it born over the face.
    let roar = lasts("roar_of_the_stands");
    let wide = |e: &&&fx_data::EmitterFile| e.radius >= 0.8 && e.at == fx_data::At::Feet;
    assert!(roar.iter().filter(wide).map(|e| e.rate).sum::<f32>() >= 40.0);
    let gold = |e: &&fx_data::EmitterFile| e.color.iter().any(|c| c.starts_with("gold-"));
    assert!(roar.iter().any(gold));
    // Champion's Guard: it stands before him, where blows are parried, and
    // nowhere behind; each parry has its burst.
    assert!(lasts("champions_guard").iter().all(|e| e.offset[2] >= 0.0));
    assert!(fx("champions_guard").impact.is_some());
    // The floor it breaks stays where it broke; nothing of the floor goes
    // along with him.
    let floor = |e: &fx_data::EmitterFile| e.align == fx_data::Align::Ground;
    let broken = fx("champions_guard").cast.unwrap().flash.unwrap();
    let broken: Vec<_> = broken.iter().map(|name| &file.emitters[name]).collect();
    assert!(broken.iter().any(|e| floor(e)));
    assert!(broken.iter().all(|e| e.pin));
    assert!(!lasts("champions_guard").iter().any(|e| floor(e)));
    // Fistful of Sand flies, and stays about the eyes.
    let sand = lasts("fistful_of_sand");
    assert!(fx("fistful_of_sand").projectile.is_some());
    assert!(sand.iter().all(|e| e.at == fx_data::At::Head));
    // Grit is worn; Champion's Challenge hangs over the one called out.
    lasts("grit");
    let crust = fx("grit").skin.unwrap();
    assert!(crust.regions.iter().any(|r| r == "armor") && crust.dust > 0.5);
    let called = lasts("champions_challenge");
    let over = |e: &&fx_data::EmitterFile| e.at == fx_data::At::Head && e.offset[1] >= 0.3;
    assert!(called.iter().all(over));
    // Unchained: iron at the ankles, in links, left where it broke.
    lasts("unchained");
    let burst = fx("unchained").cast.unwrap().flash.unwrap();
    let left = |name: &String| {
        let e = &file.emitters[name];
        e.kind == fx_data::Kind::Chain && e.pin
    };
    assert!(burst.iter().any(left));
    // Victor's Draught shows again with each second's healing.
    lasts("victors_draught");
    assert!(impact("victors_draught").periodic > 0.0);
    // A drink, not a wound: nothing of it is red.
    let draught = fx("victors_draught");
    assert!(emitters_of(&draught).iter().all(|name| {
        let e = &file.emitters[name];
        !e.color
            .iter()
            .chain([&e.hot])
            .any(|c| c.starts_with("ember-"))
    }));
    assert!(!draught.skin.unwrap().color.starts_with("ember-"));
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
fn a_gladiator_strike_bursts_and_asks_its_clip_once_however_many_events() {
    let mut practice = gladiators();
    let cut = spell("serrated_draw");
    apply(
        &mut practice,
        vec![hit(0, 1, Source::Spell(cut)), applied(0, 1, cut)],
    );
    assert!(practice.vfx.swings.is_empty(), "no sweep beside the body");
    assert_eq!(
        practice.vfx.impacts.len(),
        1,
        "one burst for the blow and its aura"
    );
    assert_eq!(practice.vfx.impacts[0].of, Of::Spell(cut));
    assert_eq!(practice.vfx.gesture(0).unwrap().clip, ClipName::Attack);
    frame(&mut practice, 0.01, 0.0);
    assert!(practice.vfx.fx.drawn_emitters().count() > 0);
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
    // slab of air and one clip however many it throws.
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
    assert_eq!(practice.vfx.flashes.len(), 1);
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
    assert!(practice.vfx.flashes.is_empty() && practice.vfx.gesture(1).is_none());
}

#[test]
fn millwheel_drags_the_dust_round_while_the_channel_lasts() {
    let millwheel = spell("millwheel");
    let wheel = registry().look(millwheel).fx.as_ref().unwrap().cast.clone();
    let turning = |casting: bool, hidden: bool| {
        let mut practice = gladiators();
        let mut fighters = practice.arena.fighters().to_vec();
        fighters[0].active_cast = casting.then(|| ActiveCastState {
            spell: millwheel,
            target: Some(1),
            point: None,
            remaining_ticks: millwheel.spell().cast_ticks / 2,
            total_ticks: millwheel.spell().cast_ticks,
        });
        let layout = practice.arena.layout().clone();
        practice.arena = Arena::restore(layout, 0, fighters, None).unwrap();
        practice.hidden = vec![hidden, false];
        for k in 0..20 {
            frame(&mut practice, 0.016, k as f32 * 0.016);
        }
        assert!(practice.vfx.swings.is_empty(), "no arc of its own");
        let fx = &practice.vfx.fx;
        fx.particles()
            .map(|p| p.emitter())
            .chain(fx.drawn_emitters())
            .any(|emitter| wheel.contains(&emitter))
    };
    assert!(turning(true, false));
    // Hidden, or no longer channelling: nothing.
    assert!(!turning(true, true));
    assert!(!turning(false, false));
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
        "tint = { core = \"gold-4\", glow = \"leaf-4\" }",
        "tint = { core = \"gold-4\", glow = \"lime\" }",
    );
    mentions(&errors, &["vfx.theriac.tint.glow", "lime"]);
    // A look that sweeps an arc of its own keeps to its bounds.
    let coat = "[vfx.mithridate]\n";
    let sweep = |arc: &str, spin: &str| {
        format!(
            "{coat}swing = {{ arc = {arc}, radius = 1.8, width = 0.5, height = 1.0, tilt = 4.0, spin = {spin}, duration_ms = 300, brightness = 2.0 }}\n"
        )
    };
    let errors = refused(coat, &sweep("720.0", "-1.6"));
    mentions(&errors, &["vfx.mithridate.swing.arc"]);
    let errors = refused(coat, &sweep("220.0", "-16.0"));
    mentions(&errors, &["vfx.mithridate.swing.spin"]);
    let errors = refused("swings = 16", "swings = 0");
    mentions(&errors, &["limits.swings"]);
    // A tint or a clip alone draws nothing: no look.
    let errors = refused(
        "[vfx.veil]\ncast = { size = 0.14, pulse_hz = 1.0, flash_ms = 220, brightness = 1.2 }",
        "[vfx.veil]\nclip = \"cast\"",
    );
    mentions(&errors, &["vfx.veil", "no parts"]);
    let errors = refused(
        "[vfx.plague-bell]\ntint = { core = \"leaf-5\", glow = \"leaf-2\" }\nclip = \"cast\"",
        "[vfx.plague-bell]\ntint = { core = \"leaf-5\", glow = \"leaf-2\" }\nclip = \"lunge\"",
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

/// The emitters of `spell`'s blow that drew or threw something by 0.2 s
/// after `events`, `on` (spell, effect, amount) being on the one struck.
fn blow_shows(on: &[(&str, u8, u32)], events: Vec<ArenaEvent>) -> Vec<u16> {
    let mut practice = gladiators();
    let mut fighters = practice.arena.fighters().to_vec();
    let auras: Vec<Aura> = on
        .iter()
        .map(|&(id, effect, amount)| Aura {
            spell: spell(id),
            effect,
            caster: 0,
            remaining_ticks: 90,
            amount,
        })
        .collect();
    fighters[1].auras = arena_sim::auras::Auras::from_list(&auras).unwrap();
    let layout = practice.arena.layout().clone();
    practice.arena = Arena::restore(layout, 0, fighters, None).unwrap();
    apply(&mut practice, events);
    let mut seen = Vec::new();
    for k in 0..20 {
        frame(&mut practice, 0.01, k as f32 * 0.01);
        seen.extend(practice.vfx.fx.drawn_emitters());
        seen.extend(practice.vfx.fx.particles().map(|p| p.emitter()));
    }
    seen
}

#[test]
fn a_blow_that_did_more_shows_more_and_one_that_did_not_never_claims_it() {
    use arena_sim::arena::{AuraRemoval, InterruptReason, Interrupter};
    let more = |id: &str| registry().look(spell(id)).fx.as_ref().unwrap().more.clone();
    let shows = |id: &str, seen: &[u16]| more(id).iter().any(|emitter| seen.contains(emitter));
    let struck = |id: &str| hit(0, 1, Source::Spell(spell(id)));

    // Crowd-Pleaser: the floor breaks under a stunned one only.
    let stun = [("skull_ringer", 1, 0)];
    let blow = || vec![struck("crowd_pleaser")];
    assert!(shows("crowd_pleaser", &blow_shows(&stun, blow())));
    assert!(!shows("crowd_pleaser", &blow_shows(&[], blow())));
    let slow = [("heel_cutter", 1, 0)];
    assert!(!shows("crowd_pleaser", &blow_shows(&slow, blow())));

    // Guardbreaker: plates come off a shield it broke, told before its hit
    // or after; not off nobody's, nor off a control that broke.
    let broke = |id: &str, effect| ArenaEvent::AuraRemoved {
        actor: 1,
        target: 1,
        spell: spell(id),
        effect,
        reason: AuraRemoval::Broken,
    };
    let ward = || broke("clotting_ward", 0);
    let hits = || struck("guardbreaker");
    assert!(shows(
        "guardbreaker",
        &blow_shows(&[], vec![ward(), hits()])
    ));
    assert!(shows(
        "guardbreaker",
        &blow_shows(&[], vec![hits(), ward()])
    ));
    assert!(!shows("guardbreaker", &blow_shows(&[], vec![hits()])));
    let control = broke("skull_ringer", 1);
    assert!(!shows(
        "guardbreaker",
        &blow_shows(&[], vec![control, hits()])
    ));

    // Pommel Crack: the cast it stopped bursts in the hands, whichever of
    // its two events is told first.
    let stopped = || ArenaEvent::CastInterrupted {
        actor: 1,
        spell: spell("riftcaller_rift_bolt"),
        reason: InterruptReason::Interrupted,
        by: Some(Interrupter {
            actor: 0,
            spell: spell("pommel_crack"),
            lockout_ticks: 90,
        }),
    };
    let hits = || struck("pommel_crack");
    assert!(shows(
        "pommel_crack",
        &blow_shows(&[], vec![hits(), stopped()])
    ));
    assert!(shows(
        "pommel_crack",
        &blow_shows(&[], vec![stopped(), hits()])
    ));
    assert!(!shows("pommel_crack", &blow_shows(&[], vec![hits()])));
}

/// The Gladiator's layers that still turn with the eye, to be redone.
const TURNING: &[&str] = &[
    "gb-body",
    "gb-left",
    "gb-plough",
    "gb-right",
    "gb-wall",
    "gc-floor-dust",
    "gc-knock",
    "gc-press",
    "gc-slabs",
    "gc-smoke",
    "gc-split",
    "gd-edge",
    "gd-line",
    "gd-lips",
    "ge-shut",
    "ge-tooth-one",
    "ge-tooth-three",
    "ge-tooth-two",
    "ge-wound",
    "gg-dust",
    "gg-feet",
    "gg-knock",
    "gg-ring",
    "gg-white",
    "gh-line",
    "gh-wound",
    "gk-knock",
    "gk-shaken",
    "gl-dust",
    "gl-kick",
    "gl-split",
    "gm-inner",
    "gm-nick",
    "gm-settle",
    "gm-wheel",
    "gn-dust",
    "gn-heels",
    "gn-last",
    "gp-burst",
    "gp-knock",
    "gp-out",
    "gr-dust",
    "gr-settle",
    "gr-shock",
    "gs-line",
    "gs-open",
    "gt-fall",
    "gt-puff",
    "gu-cross",
    "gu-dust",
    "gu-knock",
    "gu-off",
    "gv-heave",
    "gv-kick",
    "gv-knock",
    "gv-slabs",
    "gv-wave",
    "gw-foam",
    "gw-last",
    "gw-steam",
    "gx-knock",
    "gx-thud",
];

#[test]
fn no_layer_of_the_gladiator_turns_with_the_eye() {
    none_turns("gladiator", TURNING);
}

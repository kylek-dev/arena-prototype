//! The Riftcaller's looks, its Tears and clips (Phase 3 step e).
use super::*;
use arena_sim::anchors::{Anchor, AnchorKind, Flare};
use arena_sim::arena::{ArenaCommand, Occupant, Position};

const RIFTCALLER: Class = Class::Riftcaller;

/// The looks of the Riftcaller's arcane fire: its damage arts, Seamrend
/// and Brimming (an ember glow); every other look is a cold seam.
const FIRE: [&str; 7] = [
    "riftcaller_rift_bolt",
    "sundering_lance",
    "seam_collapse",
    "ashfall_breach",
    "fold_shut",
    "seamrend",
    "brimming",
];

/// Riftcaller against Riftcaller, as practice holds a match.
pub(super) fn riftcallers() -> Practice {
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    practice.arena =
        Arena::seated(arena_map::colosseum().layout, &[RIFTCALLER, RIFTCALLER]).unwrap();
    practice
}

/// The Riftcaller's active abilities and Brimming's hidden one.
fn looked() -> Vec<&'static arena_sim::data::AbilityData> {
    let class = CombatData::embedded().class("riftcaller").unwrap();
    class
        .abilities
        .iter()
        .filter(|a| !a.passive || a.id == "brimming")
        .collect()
}

#[test]
fn every_riftcaller_ability_has_its_own_look_in_palette_colours_without_brown() {
    let data = CombatData::embedded();
    let class = data.class("riftcaller").unwrap();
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
        // A caster: every spell gestures; the step and the sprint play
        // none (the run plays from the movement); Brimming is no cast.
        let clip = look.parts.clip;
        match id {
            "stepthrough" | "frictionless" | "brimming" => assert_eq!(clip, None, "{id}"),
            // Those with a performance of their own (ADR 0134); Elsewhere
            // clenches with Fold Shut's.
            "riftcaller_rift_bolt" => assert_eq!(clip, Some(ClipName::CastThrow), "{id}"),
            "sundering_lance" => assert_eq!(clip, Some(ClipName::CastHeavy), "{id}"),
            "fold_shut" | "elsewhere" => {
                assert_eq!(clip, Some(ClipName::CastCrush), "{id}");
            }
            _ => assert_eq!(clip, Some(ClipName::Cast), "{id}"),
        }
    }
    assert_eq!(seen.len(), 23, "22 abilities and Brimming");
    // Brimming names its crackle, so its aura draws (a passive naming a
    // look); Restless Space's Flux shows on the resource bar alone.
    assert!(!unnamed_passive(registry(), spell("brimming")));
    // It holds its weapon and never swings it: a caster.
    assert!(registry().swing(RIFTCALLER).is_none());
    let held = registry().weapon(RIFTCALLER);
    assert_eq!(held, Some("weapons/riftcaller-split-staff.glb"));
    // The Tear's own look: a palette tint and its drifting sparks, apart
    // from every ability's.
    let tear = registry()
        .anchor(AnchorKind::named("tear").unwrap())
        .unwrap();
    assert!(!seen.contains(&tear.id));
    let tint = tear.parts.tint.clone().unwrap();
    assert!(not_brown(&tint.core) && not_brown(&tint.glow));
    assert!(tear.parts.aura.is_some());
}

/// The look file as written, for its new-form looks and emitters.
pub(super) fn file() -> registry::File {
    toml::from_str(EMBEDDED).unwrap()
}

/// Emitter `id`'s number in the registry (they resolve in id order).
pub(super) fn emitter(id: &str) -> u16 {
    let file = file();
    file.emitters
        .keys()
        .position(|key| key == id)
        .unwrap_or_else(|| panic!("no emitter {id}")) as u16
}

/// The new-form look an ability (or `tear`) is drawn with.
pub(super) fn fx(id: &str) -> fx_data::FxLook {
    let look = registry().look(spell(id));
    file().fx[&look.id].clone()
}

/// Every emitter a look runs, in any moment.
pub(super) fn emitters_of(look: &fx_data::FxLook) -> Vec<String> {
    let mut all = Vec::new();
    if let Some(cast) = &look.cast {
        all.extend(cast.emit.iter().cloned());
        all.extend(cast.flash.iter().flatten().cloned());
    }
    for list in [
        look.projectile.as_ref().map(|m| &m.emit),
        look.impact.as_ref().map(|m| &m.emit),
        look.impact
            .as_ref()
            .and_then(|m| m.more.as_ref())
            .map(|m| &m.emit),
        look.aura.as_ref().map(|m| &m.emit),
        look.ground.as_ref().map(|m| &m.emit),
        look.trail.as_ref().map(|m| &m.emit),
        look.swing.as_ref().map(|m| &m.emit),
        look.wake.as_ref().map(|m| &m.emit),
        look.aura_end.as_ref().map(|m| &m.emit),
        look.ground_open.as_ref().map(|m| &m.emit),
        look.ground_end.as_ref().map(|m| &m.emit),
    ]
    .into_iter()
    .flatten()
    {
        all.extend(list.iter().cloned());
    }
    all
}

#[test]
fn the_riftcaller_is_drawn_in_the_new_form_with_a_role_per_ability() {
    // Every look of the kit, and the Tear's, is a new-form look (ADR
    // 0130), and its role is its ability's place in the kit
    // (docs/classes/riftcaller.md).
    let role = |id: &str| match id {
        "riftcaller_rift_bolt"
        | "score_the_air"
        | "sundering_lance"
        | "seam_collapse"
        | "seamrend"
        | "ashfall_breach"
        | "fold_shut" => fx_data::Role::Damage,
        "unthread" | "pocket_fold" | "elsewhere" | "soundless_rift" | "stretched_mile"
        | "repulse_seam" | "misplace" => fx_data::Role::Control,
        "interstice" | "warp_mantle" | "reknit" => fx_data::Role::Defensive,
        "stepthrough" | "frictionless" => fx_data::Role::Mobility,
        _ => fx_data::Role::Utility,
    };
    for ability in looked() {
        let id = ability.id.as_str();
        let look = registry().look(spell(id));
        let moments = look
            .fx
            .as_ref()
            .unwrap_or_else(|| panic!("{id} is new-form"));
        assert_eq!(moments.role, Some(role(id)), "{id}");
    }
    let tear = registry()
        .anchor(AnchorKind::named("tear").unwrap())
        .unwrap();
    assert!(tear.fx.as_ref().is_some_and(|m| !m.aura.is_empty()));
    // The old form is gone from the class: no `[vfx.*]` entry for any of
    // its looks.
    let file = file();
    for ability in looked() {
        let look = registry().look(spell(&ability.id));
        assert!(!file.vfx.contains_key(&look.id), "{}", look.id);
    }
}

#[test]
fn the_riftcallers_signature_looks_have_the_parts_its_kit_file_describes() {
    let tint = |id: &str| {
        let look = fx(id);
        let tint = look.tint.unwrap();
        (tint.core, tint.glow, tint.accent)
    };
    // Rifts are cold seams, white over sky blue; its arcane fire keeps a
    // white core over an ember glow; Ashfall Breach rains ember over
    // amber; violet shows only inside a Tear (PROMPTS.md, the icons).
    let colours_of = |look: &fx_data::FxLook| -> Vec<String> {
        let file = file();
        let mut all: Vec<String> = emitters_of(look)
            .iter()
            .flat_map(|id| {
                let e = &file.emitters[id];
                // The darkest golds are brown as paint, but burnt orange as
                // light (ADR 0132): added elements, lights and `hot` may.
                let light = e.blend == fx_data::Blend::Add || e.kind == fx_data::Kind::Light;
                let lit = |colour: &str| ["gold-1", "gold-2"].contains(&colour);
                let body = e.color.iter().filter(move |c| !(light && lit(c)));
                let hot = Some(&e.hot).filter(|c| !lit(c));
                body.chain(hot).cloned().collect::<Vec<_>>()
            })
            .collect();
        let tint = look.tint.clone().unwrap();
        all.extend([tint.core, tint.glow]);
        all.extend(tint.accent);
        all
    };
    for ability in looked() {
        let id = ability.id.as_str();
        let (core, glow, _) = tint(id);
        if id == "ashfall_breach" {
            assert_eq!((core.as_str(), glow.as_str()), ("gold-5", "ember-4"));
        } else if FIRE.contains(&id) {
            assert!(
                (core.starts_with("sky-") || core.starts_with("gold-"))
                    && glow.starts_with("ember-"),
                "{id}: {core} {glow}"
            );
        } else {
            assert!(
                ["sky-6", "sky-7", "sky-8"].contains(&core.as_str()) && glow.starts_with("sky-"),
                "{id}: {core} {glow}"
            );
        }
        let look = fx(id);
        for colour in colours_of(&look) {
            assert!(!colour.starts_with("arcane-"), "{id}: {colour}");
            assert!(not_brown(&colour), "{id}: {colour}");
        }
    }
    let tear = registry()
        .anchor(AnchorKind::named("tear").unwrap())
        .unwrap();
    let tear = file().fx[&tear.id].clone();
    assert!(tear.tint.unwrap().glow.starts_with("arcane-"));
    // The flights told apart: Unthread's thin, fast thread, Rift Bolt's
    // burning bolt, Sundering Lance's spear, a strip several times as wide
    // (ADR 0132); Fold Shut snaps shut with no flight.
    let flight = |id: &str| fx(id).projectile.unwrap();
    let (bolt, lance, thread) = (
        flight("riftcaller_rift_bolt"),
        flight("sundering_lance"),
        flight("unthread"),
    );
    assert!(thread.speed > bolt.speed && thread.speed > lance.speed);
    let file = file();
    let beam = |list: &[String]| {
        list.iter()
            .filter(|id| file.emitters[*id].mesh == Some(fx_data::ShapeName::Beam))
            .map(|id| file.emitters[id].scale[0])
            .next()
    };
    let strips = || {
        let strips = lance.emit.iter().map(|id| &file.emitters[id]);
        strips.filter(|e| e.kind == fx_data::Kind::Ribbon)
    };
    let widest = strips()
        .flat_map(|e| e.size.iter().copied())
        .fold(0.0, f32::max);
    assert!(widest > beam(&thread.emit).unwrap() * 3.0);
    assert!(beam(&bolt.emit).is_none(), "the bolt burns, it is no beam");
    assert!(fx("fold_shut").projectile.is_none());
    // Fold Shut's burst is the widest of the kit's looks of ADR 0130: the
    // most emitters on landing. (Sundering Lance is built in many layers.)
    let widest = fx("fold_shut").impact.unwrap().emit.len();
    for ability in looked() {
        if ability.id == "sundering_lance" {
            continue;
        }
        if let Some(impact) = fx(&ability.id).impact {
            assert!(impact.emit.len() <= widest, "{}", ability.id);
        }
    }
    // Every move reads: a swap streaks along a beam with a seam at each end,
    // a knockback or pull leaves a ribbon. Going through a Tear is a cut
    // where the body stood and one where it comes out, with nothing drawn
    // between them (ADR 0136).
    let trail = fx("crossing_seam").trail.unwrap().emit;
    assert!(beam(&trail).is_some());
    for end in [fx_data::At::From, fx_data::At::To] {
        assert!(trail.iter().any(|e| file.emitters[e].at == end), "{end:?}");
    }
    for id in ["stepthrough", "misplace"] {
        let trail = fx(id).trail.unwrap().emit;
        let at = |place: fx_data::At| {
            trail
                .iter()
                .filter(|id| file.emitters[*id].at == place)
                .count()
        };
        let (from, to) = (at(fx_data::At::From), at(fx_data::At::To));
        assert!(from >= 3 && to >= 3, "{id}");
        assert_eq!(from + to, trail.len(), "{id}: no line joins them");
    }
    for id in ["repulse_seam", "seam_collapse"] {
        assert!(fx(id).trail.is_some(), "{id}");
    }
    // The burst out sweeps the 6 m round the caster: its ring ends 3 m out.
    let swing = fx("repulse_seam").swing.unwrap();
    let ring = &file.emitters[&swing.emit[0]];
    assert_eq!(ring.mesh, Some(fx_data::ShapeName::Ring));
    assert!(*ring.size.last().unwrap() >= 3.0);
    // The ground: Seam Collapse's ring (round each flaring Tear) brightest
    // in its warning; Ashfall Breach's and Bent Haven's lit while they last.
    let collapse = fx("seam_collapse").ground.unwrap();
    assert!(collapse.phases[1] > collapse.phases[2]);
    for id in ["ashfall_breach", "bent_haven"] {
        assert!(fx(id).ground.unwrap().phases[2] >= 1.0, "{id}");
    }
    // Bent Haven raises a broken dome over its circle, and breaks up the
    // floor along the edge of it.
    for shape in [
        fx_data::ShapeName::BrokenDome,
        fx_data::ShapeName::BrokenRing,
    ] {
        assert!(fx("bent_haven").ground.unwrap().emit.iter().any(|id| {
            let e = &file.emitters[id];
            e.mesh == Some(shape) && e.fit && (0.99..=1.0).contains(&e.size[0])
        }));
    }
    // Every lasting mark of the kit differs from every other.
    let mut auras: Vec<(String, Vec<String>)> = Vec::new();
    for ability in looked() {
        if let Some(aura) = fx(&ability.id).aura {
            for (other, theirs) in &auras {
                assert_ne!(&aura.emit, theirs, "{} looks like {other}", ability.id);
            }
            auras.push((ability.id.clone(), aura.emit));
        }
    }
    assert!(auras.len() >= 14, "{}", auras.len());
    // Damage burns, control binds the target, defences wrap the caster:
    // every damage look throws sparks or embers somewhere; every lasting
    // control mark is a shape closing on its unit (a ring, a shell, a
    // veil) or particles held at its feet; Warp Mantle's three blades of
    // glass turn evenly apart.
    for ability in looked() {
        let look = fx(&ability.id);
        if look.role == fx_data::Role::Damage && ability.id != "score_the_air" {
            assert!(
                emitters_of(&look)
                    .iter()
                    .map(|id| file.emitters[id].sprite.as_str())
                    .any(|sprite| sprite.starts_with("spark") || sprite == "ember"),
                "{}",
                ability.id
            );
        }
    }
    let phases: Vec<f32> = fx("warp_mantle")
        .aura
        .unwrap()
        .emit
        .iter()
        .map(|id| &file.emitters[id])
        .filter(|e| e.mesh == Some(fx_data::ShapeName::Blade))
        .map(|e| e.phase)
        .collect();
    assert_eq!(phases.len(), 3);
    for pair in phases.windows(2) {
        assert!((pair[1] - pair[0] - 1.0 / 3.0).abs() < 0.01, "{phases:?}");
    }
    // Reknit glows small on each pulse of its heal over time.
    let reknit = fx("reknit").impact.unwrap();
    assert!(reknit.periodic > 0.0 && reknit.periodic < 0.5);
}

/// Two Riftcallers 6 m apart: the first (the player's side) holds an idle
/// Tear, the second a flaring one, as Seam Collapse leaves it.
fn with_tears() -> Arena {
    let seated = Arena::seated(arena_map::colosseum().layout, &[RIFTCALLER, RIFTCALLER]).unwrap();
    let mut fighters = seated.fighters().to_vec();
    let tear = AnchorKind::named("tear").unwrap();
    fighters[0].anchors = vec![Anchor {
        kind: tear,
        centre: Position { x: 3_000, z: 0 },
        remaining_ticks: 300,
        flare: None,
    }];
    fighters[1].anchors = vec![Anchor {
        kind: tear,
        centre: Position { x: -3_000, z: 0 },
        remaining_ticks: 300,
        flare: Some(Flare {
            spell: spell("seam_collapse"),
            remaining_ticks: 6,
        }),
    }];
    Arena::restore(seated.layout().clone(), 0, fighters, None).unwrap()
}

#[test]
fn tears_draw_their_seams_for_every_viewer_and_a_flaring_one_its_collapse_ring() {
    // What a frame queues of the new form: sprites and meshes by emitter.
    let drawn_with = |arena: Arena, hidden: bool| {
        let mut practice = riftcallers();
        let count = arena.fighters().len();
        practice.arena = arena;
        practice.hidden = vec![hidden; count];
        let mut out = Geometry::default();
        build(
            &mut practice,
            registry(),
            &mut drawn(),
            view(),
            (0.0, 0.0),
            &mut out,
        );
        let mut emitters: Vec<u16> = practice.vfx.fx.drawn_emitters().collect();
        emitters.sort_unstable();
        emitters
    };
    let without = |arena: Arena, which: &[usize]| {
        let mut fighters = arena.fighters().to_vec();
        for &i in which {
            fighters[i].anchors.clear();
        }
        Arena::restore(arena.layout().clone(), 0, fighters, None).unwrap()
    };
    let bare = drawn_with(without(with_tears(), &[0, 1]), false);
    assert!(bare.is_empty(), "{bare:?}");
    // The idle Tear bends the air close round it (its wound is drawn by
    // `anchor_markers.rs`).
    let idle = drawn_with(without(with_tears(), &[1]), false);
    assert_eq!(idle, [emitter("te-bend")]);
    // Both: the flaring one shows the line it will be crushed to. (Its
    // ring on the floor is `ground_areas::flaring`.)
    let both = drawn_with(with_tears(), false);
    let bends = both.iter().filter(|e| **e == emitter("te-bend")).count();
    assert_eq!(bends, 2, "{both:?}");
    assert!(both.contains(&emitter("sc-strain")));
    // Hidden owners change nothing: the rules show Tears to both teams.
    assert_eq!(drawn_with(with_tears(), true), both);
}

/// Score the Air does nothing but open a Tear: that alone makes its caster
/// gesture and slash, unless the viewer cannot see them.
#[test]
fn opening_a_tear_is_a_gesture_and_a_slash_of_its_caster() {
    let opened = |hidden: bool| {
        let mut practice = riftcallers();
        practice.hidden = vec![hidden; practice.arena.fighters().len()];
        apply(
            &mut practice,
            vec![ArenaEvent::Anchor {
                actor: 1,
                kind: AnchorKind::named("tear").unwrap(),
                at: Position { x: 1_000, z: 0 },
                change: arena_sim::arena::AnchorChange::Opened(spell("score_the_air")),
            }],
        );
        let clip = practice.vfx.gesture(1).map(|gesture| gesture.clip);
        (practice.vfx.flashes.len(), clip)
    };
    assert_eq!(opened(false), (1, Some(ClipName::Cast)));
    assert_eq!(opened(true), (0, None));
}

#[test]
fn a_tear_bursts_as_it_opens_closes_and_is_crushed() {
    use crate::spell_vfx::registry::AnchorBurst;
    let tear = AnchorKind::named("tear").unwrap();
    let burst = |which| {
        let look = registry().anchor_burst(tear, which).unwrap();
        file().fx[&look.id].impact.clone().unwrap().emit
    };
    let (open, close, crush) = (
        burst(AnchorBurst::Open),
        burst(AnchorBurst::Close),
        burst(AnchorBurst::Crush),
    );
    assert!(open != close && close != crush && open != crush);
    // Crushed by Seam Collapse, the floor within its reach is dragged in.
    let file = file();
    let drags = crush.iter().map(|id| &file.emitters[id]);
    let dragging = |e: &&fx_data::EmitterFile| e.fit && e.direction == fx_data::Direction::In;
    assert!(drags.filter(dragging).count() >= 2);
    // A kind with no such looks bursts as nothing.
    let plain = AnchorKind::named("test_tear").unwrap();
    assert!(registry().anchor_burst(plain, AnchorBurst::Open).is_none());
}

#[test]
fn the_riftcallers_moves_streak_and_its_knockback_and_pull_leave_ribbons() {
    // A teleport or swap of a shown unit streaks from where it left to
    // where it landed, in its spell's look: Stepthrough on the caster,
    // Misplace on the enemy it throws, Crossing Seam on both it swaps.
    let teleport = |practice: &mut Practice, actor: usize, target: usize, id: &str| {
        apply(
            practice,
            vec![ArenaEvent::Displaced {
                actor,
                target,
                spell: spell(id),
                kind: Displacement::Teleport,
                from: Position { x: 0, z: 0 },
                to: Position { x: 0, z: -10_000 },
            }],
        );
    };
    let mut practice = riftcallers();
    teleport(&mut practice, 0, 0, "stepthrough");
    teleport(&mut practice, 0, 1, "misplace");
    let streaks: Vec<(usize, SpellId)> = practice
        .vfx
        .streaks
        .iter()
        .map(|streak| (streak.unit, streak.spell))
        .collect();
    assert_eq!(streaks, [(0, spell("stepthrough")), (1, spell("misplace"))]);
    // Stepthrough plays no clip (the run plays from the movement);
    // Misplace gestures.
    assert_eq!(practice.vfx.gesture(0).unwrap().clip, ClipName::Cast);
    let mut practice = riftcallers();
    teleport(&mut practice, 0, 0, "stepthrough");
    assert!(practice.vfx.gesture(0).is_none());
    // Hidden from the viewer: the enemy thrown draws no streak.
    let mut practice = riftcallers();
    practice.hidden = vec![false, true];
    teleport(&mut practice, 0, 1, "misplace");
    assert!(practice.vfx.streaks.is_empty());
    // Repulse Seam's knockback and Seam Collapse's pull: a ribbon behind
    // the unit while the move lasts, from the state.
    for (id, kind) in [
        ("repulse_seam", Displacement::Knockback),
        ("seam_collapse", Displacement::Pull),
    ] {
        let mut practice = riftcallers();
        let mut fighters = practice.arena.fighters().to_vec();
        fighters[1].motion = Some(ForcedMotion {
            kind,
            spell: spell(id),
            goal: MotionGoal::Point(Position { x: 0, z: -12_000 }),
            step_mm: 200,
            remaining_ticks: 6,
            untargetable: false,
        });
        practice.arena =
            Arena::restore(practice.arena.layout().clone(), 0, fighters, None).unwrap();
        frame(&mut practice, 0.016, 0.0);
        // The new form streams its ribbon as particles behind the unit
        // (ADR 0130), not the old sampled trail.
        assert!(practice.vfx.trails.is_empty(), "{id}");
        let ribbon: Vec<u16> = fx(id)
            .trail
            .unwrap()
            .emit
            .iter()
            .map(|e| emitter(e))
            .collect();
        let born: Vec<(u16, Option<usize>)> = practice
            .vfx
            .fx
            .particles()
            .map(|p| (p.emitter(), p.unit()))
            .collect();
        assert!(!born.is_empty(), "{id}");
        assert!(
            born.iter()
                .all(|(e, unit)| ribbon.contains(e) && *unit == Some(1)),
            "{id}: {born:?}"
        );
        // Hidden from the viewer, the ribbon goes with the unit.
        practice.hidden = vec![false, true];
        frame(&mut practice, 0.016, 0.016);
        assert_eq!(practice.vfx.fx.particle_count(), 0, "{id}");
    }
}

#[test]
fn a_bad_anchor_entry_is_refused_naming_it() {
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
    let errors = refused("[anchors.tear]", "[anchors.rift]");
    mentions(&errors, &["anchors.rift", "not an anchor"]);
    let errors = refused("look = \"tear\"", "look = \"gash\"");
    mentions(&errors, &["anchors.tear.look", "gash", "not a look"]);
    let errors = refused("look = \"tear\"", "look = \"tear\"\nglow = true");
    mentions(&errors, &["glow"]);
}

/// Bent Haven's zone auras flare on their bearers only (the PlagueDoctor's
/// step e, for every class): the shelter and slow its dome lays on allies
/// and enemies inside draw no flash, clip or flight from the Riftcaller as
/// they land (an instant ground cast sends no event of its own), and its
/// motes still bend about each unit it holds.
#[test]
fn bent_havens_dome_marks_its_units_with_no_cast_from_the_riftcaller() {
    let seated = Arena::seated(arena_map::colosseum().layout, &[RIFTCALLER; 4]).unwrap();
    let mut fighters = seated.fighters().to_vec();
    for (fighter, (x, z)) in
        fighters
            .iter_mut()
            .zip([(0, 0), (0, -3_000), (2_000, 0), (2_000, -4_000)])
    {
        fighter.position = Position { x, z };
    }
    let mut arena = Arena::restore(seated.layout().clone(), 0, fighters, None).unwrap();
    arena.set_auto_attacks(false);
    let haven = spell("bent_haven");
    let cast = arena.step(&[arena_sim::arena::ArenaCommand::CastAt {
        actor: 0,
        spell: haven,
        point: Position {
            x: 1_000,
            z: -1_500,
        },
    }]);
    assert!(
        !cast
            .iter()
            .any(|e| matches!(e, ArenaEvent::Rejected { .. }))
    );
    let went_off = ArenaEvent::CastCompleted {
        actor: 0,
        spell: haven,
        target: None,
    };
    assert_eq!(cast, [went_off]);
    // The dome's rules mark allies and enemies inside.
    let marked = arena.step(&[]);
    let bearers: Vec<usize> = marked
        .iter()
        .filter_map(|e| match e {
            ArenaEvent::AuraApplied {
                actor: 0,
                target,
                spell,
                ..
            } if *spell == haven => Some(*target),
            _ => None,
        })
        .collect();
    assert!(bearers.contains(&1) && bearers.contains(&2), "{bearers:?}");
    let mut practice = Practice::new(&arena_map::colosseum(), 2);
    practice.arena = arena.clone();
    apply(&mut practice, marked);
    assert!(practice.vfx.flashes.is_empty() && practice.vfx.projectiles.is_empty());
    assert!(practice.vfx.gesture(0).is_none());
    // Its cold flecks still rise about each unit it holds.
    let bend = emitter("bh-held-flecks");
    let mut drawn = drawn_at(&practice.arena);
    let mut out = Geometry::default();
    build(
        &mut practice,
        registry(),
        &mut drawn,
        view(),
        (1.0, 1.0),
        &mut out,
    );
    for bearer in &bearers {
        assert!(
            practice
                .vfx
                .fx
                .particles()
                .any(|p| p.emitter() == bend && p.unit() == Some(*bearer)),
            "{bearer}"
        );
    }
}

/// A timed cast with a performance asks its release as it completes, on any
/// caster the viewer sees; an interrupted one, and the other timed casts,
/// ask nothing (their cast clip plays from the state, ADR 0134).
#[test]
fn a_completed_cast_asks_its_performances_release_on_every_shown_caster() {
    let completed = |actor: usize, id: &str| ArenaEvent::CastCompleted {
        actor,
        spell: spell(id),
        target: Some(1 - actor),
    };
    for (id, clip) in [
        ("riftcaller_rift_bolt", ClipName::CastThrow),
        ("sundering_lance", ClipName::CastHeavy),
        ("fold_shut", ClipName::CastCrush),
        ("elsewhere", ClipName::CastCrush),
    ] {
        for actor in 0..2 {
            let mut practice = riftcallers();
            apply(&mut practice, vec![completed(actor, id)]);
            assert_eq!(practice.vfx.gesture(actor).unwrap().clip, clip, "{id}");
            assert!(practice.vfx.gesture(1 - actor).is_none(), "{id}");
        }
        let mut practice = riftcallers();
        practice.hidden = vec![false, true];
        apply(&mut practice, vec![completed(1, id)]);
        assert!(practice.vfx.gesture(1).is_none(), "{id} hidden");
    }
    let mut practice = riftcallers();
    apply(&mut practice, vec![completed(0, "bile_needle")]);
    assert!(practice.vfx.gesture(0).is_none());
}

/// A timed cast whose look names a `flash` ends with it, on a caster the
/// viewer sees; one that names none, or an interrupted one, does not.
#[test]
fn a_timed_cast_is_loosed_with_the_flash_its_look_names() {
    let completed = |id: &str| ArenaEvent::CastCompleted {
        actor: 0,
        spell: spell(id),
        target: Some(1),
    };
    let mut named = 0;
    for ability in looked() {
        let id = ability.id.as_str();
        if spell(id).spell().cast_ticks == 0 {
            continue;
        }
        let flash = fx(id).cast.is_some_and(|cast| cast.flash.is_some());
        named += usize::from(flash);
        let mut practice = riftcallers();
        apply(&mut practice, vec![completed(id)]);
        assert_eq!(practice.vfx.flashes.len(), usize::from(flash), "{id}");
        let mut practice = riftcallers();
        practice.hidden = vec![true, false];
        apply(&mut practice, vec![completed(id)]);
        assert!(practice.vfx.flashes.is_empty(), "{id} hidden");
    }
    assert!(named >= 3);
}

/// Pare Away deals no damage and lays no aura: what it takes off its enemy
/// flies, gestures and bursts; with nothing to take it flies and gestures
/// all the same, but bursts nothing, so it never says it took something.
#[test]
fn a_purge_draws_its_look_when_it_takes_something() {
    let pare = spell("pare_away");
    let mut practice = riftcallers();
    let taken = ArenaEvent::Dispelled {
        actor: 0,
        target: 1,
        spell: pare,
        aura_caster: 1,
        aura: spell("warp_mantle"),
    };
    apply(&mut practice, vec![]);
    assert!(practice.vfx.projectiles.is_empty());
    let cast = ArenaEvent::CastCompleted {
        actor: 0,
        spell: pare,
        target: Some(1),
    };
    for (events, bursts) in [
        (vec![taken, taken], 1),
        (vec![cast, taken, taken], 1),
        (vec![cast], 0),
    ] {
        let mut practice = riftcallers();
        apply(&mut practice, events);
        assert_eq!(practice.vfx.projectiles.len(), 1);
        assert_eq!(practice.vfx.flashes.len(), 1);
        assert!(practice.vfx.gesture(0).is_some());
        let places = [Vec3::ZERO, Vec3::new(0.0, 0.0, 6.0)];
        for _ in 0..10 {
            step_for_tests(&mut practice, &places, 0.05);
        }
        assert!(practice.vfx.projectiles.is_empty(), "it arrived");
        assert_eq!(practice.vfx.impacts.len(), bursts);
    }
    // At one the viewer can't see, nothing flies.
    let mut practice = riftcallers();
    practice.hidden = vec![false, true];
    apply(&mut practice, vec![cast]);
    assert!(practice.vfx.projectiles.is_empty());
    // A spell that takes nothing by its own rule stays as it was.
    assert!(purges(pare) && !purges(spell("warp_mantle")));
}

/// An instant spell that reaches nobody still shows on its caster.
#[test]
fn a_burst_that_reaches_nobody_still_shows() {
    let cast = ArenaEvent::CastCompleted {
        actor: 0,
        spell: spell("repulse_seam"),
        target: None,
    };
    let mut practice = riftcallers();
    apply(&mut practice, vec![cast]);
    assert_eq!(practice.vfx.flashes.len(), 1);
    assert_eq!(practice.vfx.swings.len(), 1, "the front runs out");
    assert!(practice.vfx.impacts.is_empty());
}

/// Nothing moves a hub's dummies (ADR 0075), so no `Displaced` tells of a
/// swap or a throw of one: the cuts open and shut all the same, from where
/// it stands to where the spell would have put it. Run through the rules.
#[test]
fn a_dummy_stands_still_but_the_cuts_still_open() {
    let mut world = Arena::hub();
    let me = world.join().unwrap();
    world.change_class(me, RIFTCALLER).unwrap();
    let post = |friend: bool| {
        let found = |slot: &arena_sim::arena::Slot| {
            slot.occupant.is_post() && (slot.occupant == Occupant::HealingDummy) == friend
        };
        world.slots().iter().position(found).unwrap()
    };
    let (enemy, friend) = (post(false), post(true));
    let mut fighters = world.fighters().to_vec();
    let its = fighters[enemy].position;
    let (mine, tear) = (
        Position {
            x: its.x,
            z: its.z - 4_000,
        },
        Position {
            x: its.x + 3_000,
            z: its.z - 4_000,
        },
    );
    fighters[me].position = mine;
    let kind = AnchorKind::named("tear").unwrap();
    fighters[me].anchors.push(Anchor {
        kind,
        centre: tear,
        remaining_ticks: kind.kit().lifetime_ticks,
        flare: None,
    });
    let slots = world.slots().to_vec();
    let world = Arena::restore_hub(0, slots, fighters, world.next_id()).unwrap();
    for (id, target, to) in [("misplace", enemy, tear), ("crossing_seam", friend, mine)] {
        let mut practice = riftcallers();
        practice.arena = world.clone();
        practice.arena.step(&[]);
        let from = practice.arena.fighters()[target].position;
        let events = practice.arena.step(&[ArenaCommand::Cast {
            actor: me,
            spell: spell(id),
            target: Some(target),
        }]);
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, ArenaEvent::Displaced { .. })),
            "{id}"
        );
        apply(&mut practice, events);
        assert_eq!(practice.arena.fighters()[target].position, from, "{id}");
        let cuts = &practice.vfx.streaks;
        let both = usize::from(id == "crossing_seam");
        assert_eq!(cuts.len(), 1 + both, "{id}");
        assert_eq!(cuts[0].unit, target, "{id}");
        assert_eq!(
            (cuts[0].from, cuts[0].to),
            (world_at(from), world_at(to)),
            "{id}"
        );
        let passed = |m: &crate::audio::Moment| matches!(m, crate::audio::Moment::Passed { .. });
        assert!(practice.vfx.moments.iter().any(passed), "{id} sounds");
    }
}

/// An instant spell that acts after its cast (Seam Collapse, Ashfall
/// Breach) is drawn by the ground first; its caster flashes once, as it
/// lands, not at the cast too.
#[test]
fn a_spell_that_lands_later_flashes_once_as_it_lands() {
    for id in ["seam_collapse", "ashfall_breach", "bent_haven"] {
        let mut practice = riftcallers();
        let cast = ArenaEvent::CastCompleted {
            actor: 0,
            spell: spell(id),
            target: None,
        };
        apply(&mut practice, vec![cast]);
        assert!(practice.vfx.flashes.is_empty(), "{id}");
    }
}

fn world_at(position: Position) -> Vec3 {
    crate::world(position)
}

#[test]
fn nothing_of_the_riftcallers_turns_with_the_eye() {
    super::facing::none_turns("riftcaller", &[]);
}

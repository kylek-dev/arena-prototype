//! The Riftcaller's looks, its Tears and clips (Phase 3 step e).
use super::*;
use arena_sim::anchors::{Anchor, AnchorKind, Flare};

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
fn riftcallers() -> Practice {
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
        // A caster: every spell gestures; the step and the sprint play
        // none (the run plays from the movement); Brimming is no cast.
        let clip = look.parts.clip;
        match id {
            "stepthrough" | "frictionless" | "brimming" => assert_eq!(clip, None, "{id}"),
            _ => assert_eq!(clip, Some(ClipName::Cast), "{id}"),
        }
    }
    assert_eq!(seen.len(), 23, "22 abilities and Brimming");
    // Brimming names its crackle, so its aura draws (a passive naming a
    // look); Restless Space's Flux shows on the resource bar alone.
    assert!(!unnamed_passive(registry(), spell("brimming")));
    // Empty-handed and swingless: a caster with no weapon of its own.
    assert!(registry().swing(RIFTCALLER).is_none());
    assert!(registry().weapon(RIFTCALLER).is_none());
    assert!(!file.classes.contains_key("riftcaller"));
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

#[test]
fn the_riftcallers_signature_looks_have_the_parts_its_kit_file_describes() {
    let look = |id: &str| registry().look(spell(id)).clone();
    let tint = |id: &str| look(id).parts.tint.map(|t| (t.core, t.glow)).unwrap();
    // Rifts are cold seams, white over sky blue; its arcane fire keeps a
    // white or ember core over an ember glow; Ashfall Breach rains ember
    // over amber (ADR 0127, its Riftcaller section).
    for ability in looked() {
        let id = ability.id.as_str();
        let (core, glow) = tint(id);
        if id == "ashfall_breach" {
            assert_eq!((core.as_str(), glow.as_str()), ("ember-5", "gold-3"));
        } else if FIRE.contains(&id) {
            assert!(
                (core.starts_with("sky-") || core.starts_with("ember-"))
                    && glow.starts_with("ember-"),
                "{id}: {core} {glow}"
            );
        } else {
            assert!(
                ["sky-6", "sky-7", "sky-8"].contains(&core.as_str()) && glow.starts_with("sky-"),
                "{id}: {core} {glow}"
            );
        }
    }
    // The flights told apart: Sundering Lance the heavy one, Unthread the
    // thin, fast thread, Rift Bolt between; Fold Shut snaps shut with no
    // flight in the kit's widest burst.
    let bolt = look("riftcaller_rift_bolt").parts.projectile.unwrap();
    let lance = look("sundering_lance").parts.projectile.unwrap();
    let thread = look("unthread").parts.projectile.unwrap();
    assert!(lance.size > bolt.size && bolt.size > thread.size);
    assert!(thread.speed > bolt.speed && bolt.speed > lance.speed);
    assert!(look("fold_shut").parts.projectile.is_none());
    let widest = look("fold_shut").parts.impact.unwrap().shards;
    for ability in looked() {
        if let Some(impact) = look(&ability.id).parts.impact {
            assert!(impact.shards <= widest, "{}", ability.id);
        }
    }
    // Every move reads: a teleport or swap streaks (its trail), a
    // knockback or pull leaves a ribbon.
    for id in [
        "stepthrough",
        "misplace",
        "crossing_seam",
        "repulse_seam",
        "seam_collapse",
    ] {
        assert!(look(id).parts.trail.is_some(), "{id}");
    }
    // Misplace's throw is the brightest, widest streak of the kit.
    let throw = look("misplace").parts.trail.unwrap();
    for id in ["stepthrough", "crossing_seam"] {
        let trail = look(id).parts.trail.unwrap();
        assert!(
            throw.width >= trail.width && throw.brightness >= trail.brightness,
            "{id}"
        );
    }
    // The burst out sweeps the 6 m round the caster, low.
    let ring = look("repulse_seam").parts.swing.unwrap();
    assert!(ring.arc >= 360.0 && ring.radius >= 2.5 && ring.height <= 1.0);
    // The ground: Seam Collapse's glyph (round each flaring Tear) brightest
    // in its warning; Ashfall Breach's and Bent Haven's lit while they last.
    let collapse = look("seam_collapse").parts.ground.unwrap();
    assert!(collapse.phases[1] > collapse.phases[2]);
    for id in ["ashfall_breach", "bent_haven"] {
        let ground = look(id).parts.ground.unwrap();
        assert!(ground.phases[2] >= 1.0, "{id}");
    }
    assert_ne!(
        look("ashfall_breach").parts.ground.unwrap().points,
        look("bent_haven").parts.ground.unwrap().points
    );
    // The feet: the root's thick still ring, the slows' (Stretched Mile's
    // long, still motes against Repulse Seam's quick few), the sprint's
    // skating motes.
    let feet = |id: &str| {
        let aura = look(id).parts.aura.unwrap();
        assert!(aura.height <= 0.15, "{id}");
        aura
    };
    let (root, stretched, repulse, sprint) = (
        feet("misplace"),
        feet("stretched_mile"),
        feet("repulse_seam"),
        feet("frictionless"),
    );
    assert!(root.motes > stretched.motes && root.spin == 0.0);
    assert!(stretched.radius > repulse.radius && repulse.spin.abs() > stretched.spin.abs() + 0.5);
    assert!(sprint.spin > 1.0);
    // The controls told apart: the stun's wide shell, the incapacitate
    // high and loose, the silence a tight quick ring at the throat.
    let (shell, away, hush) = (
        look("pocket_fold").parts.aura.unwrap(),
        look("elsewhere").parts.aura.unwrap(),
        look("soundless_rift").parts.aura.unwrap(),
    );
    assert!(shell.motes > away.motes && shell.radius > away.radius);
    assert!(away.height > shell.height + 0.5 && away.bob > shell.bob);
    assert!(hush.radius < 0.2 && hush.spin > 1.0 && (1.4..=1.7).contains(&hush.height));
    // The defences: Interstice's dim, loose cloud against Warp Mantle's
    // three large panes; Seamrend's bright, quick seams (the burst tell).
    let (cloud, panes, seams) = (
        look("interstice").parts.aura.unwrap(),
        look("warp_mantle").parts.aura.unwrap(),
        look("seamrend").parts.aura.unwrap(),
    );
    assert!(cloud.motes > panes.motes && cloud.brightness < panes.brightness);
    assert!(panes.size > cloud.size && panes.motes == 3);
    assert!(seams.brightness >= 2.0 && seams.spin >= 0.5);
    // Reknit bursts small on each pulse of its heal over time.
    let reknit = look("reknit").parts.impact.unwrap();
    assert!(reknit.periodic > 0.0 && reknit.periodic < 0.5);
    // Brimming crackles: quick, jumping sparks about the head.
    let crackle = look("brimming").parts.aura.unwrap();
    assert!(crackle.spin > 1.5 && crackle.bob >= 0.3 && crackle.height >= 1.4);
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
fn tears_draw_their_sparks_for_every_viewer_and_a_flaring_one_its_collapse_ring() {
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
        out.positions.len()
    };
    let bare = {
        let mut arena = with_tears();
        let mut fighters = arena.fighters().to_vec();
        for fighter in &mut fighters {
            fighter.anchors.clear();
        }
        arena = Arena::restore(arena.layout().clone(), 0, fighters, None).unwrap();
        drawn_with(arena, false)
    };
    let sparks = registry()
        .anchor(AnchorKind::named("tear").unwrap())
        .unwrap()
        .parts
        .aura
        .unwrap()
        .motes as usize;
    // Only the idle Tear: its sparks alone (five points a mote).
    let idle = {
        let arena = with_tears();
        let mut fighters = arena.fighters().to_vec();
        fighters[1].anchors.clear();
        drawn_with(
            Arena::restore(arena.layout().clone(), 0, fighters, None).unwrap(),
            false,
        )
    };
    assert_eq!(idle - bare, sparks * 5);
    // Both: the flaring one adds its sparks and Seam Collapse's glyph.
    let both = drawn_with(with_tears(), false);
    assert!(both - idle > sparks * 5, "{both} {idle}");
    // Hidden owners change nothing: the rules show Tears to both teams.
    assert_eq!(drawn_with(with_tears(), true), both);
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
        assert_eq!(practice.vfx.trails.len(), 1, "{id}");
        assert_eq!(practice.vfx.trails[0].spell, spell(id), "{id}");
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
    assert!(cast.is_empty(), "{cast:?}");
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
    // Its motes still bend about each unit it holds.
    let motes = registry().look(haven).parts.aura.unwrap().motes;
    assert!(motes > 0);
    assert!(motes_drawn(&mut practice) >= bearers.len() as u32 * motes * 5);
}

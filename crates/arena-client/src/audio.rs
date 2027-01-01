//! Spell sounds (ADR 0135): what the visuals draw, heard. Presentation
//! only; nothing here feeds back into the rules.
//!
//! [`sounds`] is the data, [`mixer`] decides what plays, and [`output`]
//! hands its commands to whoever plays them: the page's Web Audio, which
//! mixes off the game's thread (web/src/runtime/audio.ts). [`listen`] is the
//! only way in, and gives the mixer no place for a unit the viewer is not
//! shown, so it cannot be heard (ADR 0112).
mod ambience;
mod mixer;
mod sounds;
#[cfg(test)]
mod tests;

use arena_sim::arena::Source;
use arena_sim::spells::{SpellEffect, SpellId};
use arena_sim::walls::Wall;
use bevy::prelude::*;

use crate::{FighterVisual, Net, Orbit, Practice, SpectatorCamera, network, startup};
pub(crate) use ambience::footfall;
pub(crate) use mixer::{AWAY, AnchorEdge, Edge, Moment, note};
use mixer::{Cast, Frame, Mixer, Place, Shot, WallEdge};
use sounds::Sounds;

pub(crate) struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        // Right after the visuals, so a blow is heard on the frame it is
        // seen to land.
        app.add_systems(PostUpdate, play.after(crate::spell_vfx::draw));
        ambience::build(app);
    }
}

/// Whether `text` could take the place of the file at `path`, if that is one
/// of the two here (`live`).
#[cfg(any(test, feature = "live-data"))]
pub(crate) fn check(path: &str, text: &str) -> Option<Result<(), String>> {
    if path == ambience::AMBIENCE.path {
        Some(ambience::AMBIENCE.check(text))
    } else if path == sounds::SOUNDS.path {
        Some(sounds::SOUNDS.check(text))
    } else {
        None
    }
}

/// The mixer, the frame it is fed, and the world it last heard.
struct Player {
    mixer: Mixer,
    frame: Frame,
    walls: Walls,
    /// Whether it was a network world, its rules, and its tick.
    world: Option<(bool, arena_sim::arena::Rules, u64)>,
}

impl FromWorld for Player {
    fn from_world(_: &mut World) -> Self {
        let sounds = Sounds::embedded();
        output::setup(sounds);
        Self {
            mixer: Mixer::new(sounds),
            frame: Frame::default(),
            walls: Walls::default(),
            world: None,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn play(
    mut practice: ResMut<Practice>,
    net: Res<Net>,
    startup: Res<startup::State>,
    orbit: Res<Orbit>,
    spectator: Res<SpectatorCamera>,
    time: Res<Time<Real>>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    fighters: Query<(&FighterVisual, &GlobalTransform)>,
    mut player: Local<Player>,
) {
    let sounds = Sounds::embedded();
    let Player {
        mixer,
        frame,
        walls,
        world,
    } = &mut *player;
    // A new round, another match or the hub: the last one's sounds go.
    let tick = practice.arena.tick();
    let now = (net.session.is_some(), practice.arena.rules(), tick);
    let same = world.is_some_and(|last| (last.0, last.1) == (now.0, now.1) && last.2 <= tick);
    *world = Some(now);
    // Nothing is heard behind a loading screen.
    let covered = startup.watching();
    if !same || covered {
        *walls = Walls::default();
        output::play(mixer.silence(sounds));
    }
    let Ok(camera) = cameras.single() else {
        practice.vfx.moments.clear();
        return;
    };
    if covered {
        practice.vfx.moments.clear();
        return;
    }
    frame.dt = time.delta_secs();
    frame.ear = orbit.focus;
    frame.eye = camera.translation();
    frame.right = camera.right().into();
    let spectating = net
        .session
        .as_ref()
        .is_some_and(network::Session::is_spectator);
    frame.me = if spectating {
        spectator.follow
    } else {
        Some(0)
    };
    let rate = crate::page_tick_rate(net.session.as_ref()) as f32;
    let drawn = fighters
        .iter()
        .map(|(visual, at)| (visual.0, at.translation()));
    listen(&mut practice, rate, drawn, frame);
    walls.hear(&practice.arena, frame);
    output::play(mixer.advance(sounds, frame));
}

/// Fills `frame` with what this player is shown: the places of the units it
/// sees, their casts (`rate` ticks a second), the projectiles drawn between
/// them and the moments the visuals noted. A unit hidden from it gets no
/// place, whatever the arena knows (ADR 0112).
fn listen(
    practice: &mut Practice,
    rate: f32,
    drawn: impl Iterator<Item = (usize, Vec3)>,
    frame: &mut Frame,
) {
    let fighters = practice.arena.fighters();
    frame.places.clear();
    frame.places.resize(fighters.len(), Place::Gone);
    for (actor, at) in drawn {
        if actor < fighters.len() && practice.shows(actor) {
            frame.places[actor] = Place::Shown(at);
        }
    }
    for (actor, place) in frame.places.iter_mut().enumerate() {
        if practice.hidden(actor) {
            *place = Place::Hidden;
        }
    }
    let shown = |places: &[Place], actor: usize| match places.get(actor) {
        Some(&Place::Shown(at)) => Some(at),
        _ => None,
    };
    frame.casts.clear();
    for (actor, fighter) in fighters.iter().enumerate() {
        if let Some(cast) = fighter.active_cast
            && fighter.health > 0
            && shown(&frame.places, actor).is_some()
        {
            frame.casts.push(Cast {
                actor,
                spell: cast.spell,
                target: cast.target,
                left: cast.remaining_ticks as f32 / rate.max(1.0),
            });
        }
    }
    frame.shots.clear();
    for projectile in &practice.vfx.projectiles {
        if let (Some(from), Some(to)) = (
            shown(&frame.places, projectile.actor),
            shown(&frame.places, projectile.target),
        ) && !projectile.back
        {
            let (seed, along) = projectile.flight();
            frame.shots.push(Shot {
                actor: projectile.actor,
                target: projectile.target,
                spell: projectile.spell,
                seed,
                at: from.lerp(to, along),
            });
        }
    }
    frame.moments.clear();
    frame.moments.append(&mut practice.vfx.moments);
    once(&practice.arena, &mut frame.moments);
}

/// The mark `source` left struck as its time was up (ADR 0231), its damage
/// taken or absorbed: to the rules the last pulse of an aura, to the ear a
/// blow. A toll only partly absorbed comes as both, and is heard once.
pub(crate) fn toll(practice: &mut Practice, actor: usize, target: usize, source: Source) {
    let Source::Periodic(spell) = source else {
        return;
    };
    if !sounds::marks(spell) || !practice.shows(target) {
        return;
    }
    let tolled = Moment::Tolled {
        unit: target,
        from: practice.shows(actor).then_some(actor),
        spell,
    };
    if !practice.vfx.moments.contains(&tolled) {
        note(&mut practice.vfx.moments, tolled);
    }
}

/// `actor` cast its stance `spell` off, for the other one (ADR 0231).
pub(crate) fn swapped(practice: &mut Practice, actor: usize, target: usize, spell: SpellId) {
    if actor == target && crate::spell_vfx::swaps(spell) && practice.shows(actor) {
        let unit = actor;
        note(&mut practice.vfx.moments, Moment::Swapped { unit, spell });
    }
}

/// The walls of the last frame, by owner (ADR 0232). What becomes of them is
/// read from the arena, which practice and a match both keep, not from
/// events. `None` before the first frame of a world.
#[derive(Default)]
struct Walls(Option<Vec<Option<Wall>>>);

impl Walls {
    /// Adds to `frame` what the walls of `arena` did since the last one.
    fn hear(&mut self, arena: &arena_sim::arena::Arena, frame: &mut Frame) {
        let now: Vec<_> = arena.fighters().iter().map(|unit| unit.wall).collect();
        let Some(was) = self.0.replace(now.clone()) else {
            return;
        };
        for (owner, now) in now.into_iter().enumerate() {
            let was = was.get(owner).copied().flatten();
            let same = |a: &Wall, b: &Wall| {
                (a.spell, a.centre, a.solid_at) == (b.spell, b.centre, b.solid_at)
            };
            let stays = was.zip(now).is_some_and(|(was, now)| same(&was, &now));
            let fell = was.filter(|was| !was.is_broken()).and_then(|was| {
                if !stays {
                    Some((WallEdge::Crumble, was))
                } else {
                    now.filter(Wall::is_broken)
                        .map(|now| (WallEdge::Break, now))
                }
            });
            // One first seen standing did not rise now.
            let rises = now.filter(|now| !stays && arena.tick() < now.solid_at);
            let by = matches!(frame.places.get(owner), Some(Place::Shown(_))).then_some(owner);
            let rises = rises.map(|wall| (WallEdge::Rise, wall));
            for (edge, wall) in fell.into_iter().chain(rises) {
                let moment = Moment::Wall {
                    edge,
                    by,
                    spell: wall.spell,
                    at: crate::world(wall.centre),
                };
                note(&mut frame.moments, moment);
            }
        }
    }
}

/// Leaves of `moments` one for each thing done. A mirror's blow is its
/// owner's own drawn again (ADR 0111), and an aura or a refresh that
/// another ability of the same caster lays (Hollow Rend's Gloomscar) is
/// part of that ability: the eye may see both, the ear would hear one
/// press twice at once.
fn once(arena: &arena_sim::arena::Arena, moments: &mut Vec<Moment>) {
    let of = |moment: &Moment| match *moment {
        Moment::Released { actor, spell } => Some((actor, spell)),
        Moment::Landed {
            from: Some(from),
            spell,
            ..
        }
        | Moment::Echoed {
            from: Some(from),
            spell,
            ..
        } => Some((from, spell)),
        _ => None,
    };
    let mirror = |actor: usize| {
        let fighter = arena.fighters().get(actor);
        fighter.and_then(crate::shade::caster_of).is_some()
    };
    let lays = |by: SpellId, laid: SpellId| {
        by != laid
            && by.spell().leaves().iter().any(|effect| match effect {
                SpellEffect::ApplyAura { spell, .. } | SpellEffect::RefreshAura { spell } => {
                    *spell == laid
                }
                _ => false,
            })
    };
    // A link takes part of a swing's blow (ADR 0113): one swing, one sound.
    let mut struck = Vec::new();
    moments.retain(|moment| match *moment {
        Moment::Struck {
            from: Some(from), ..
        } => {
            let first = !struck.contains(&from);
            struck.push(from);
            first
        }
        _ => true,
    });
    for i in (0..moments.len()).rev() {
        let Some((actor, spell)) = of(&moments[i]) else {
            continue;
        };
        let part = |other: &Moment| of(other).is_some_and(|(a, by)| a == actor && lays(by, spell));
        if mirror(actor) || moments.iter().any(part) {
            moments.remove(i);
        }
    }
}

/// The browser plays through the page (`window.arenaShell`); an older page
/// without these callbacks stays silent.
#[cfg(target_arch = "wasm32")]
mod output {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen(
        inline_js = "export function arena_audio_setup(json) { globalThis.arenaShell?.onAudioSetup?.(JSON.parse(json)); } export function arena_audio(commands) { globalThis.arenaShell?.onAudio?.(commands); }"
    )]
    extern "C" {
        fn arena_audio_setup(json: &str);
        /// A view of the engine's memory, read before it returns.
        fn arena_audio(commands: &[f32]);
    }

    pub(super) fn setup(sounds: &super::Sounds) {
        arena_audio_setup(&sounds.setup_json());
    }

    pub(super) fn play(commands: &[f32]) {
        if !commands.is_empty() {
            arena_audio(commands);
        }
    }
}

/// Nothing plays the commands natively yet.
#[cfg(not(target_arch = "wasm32"))]
mod output {
    pub(super) fn setup(_: &super::Sounds) {}
    pub(super) fn play(_: &[f32]) {}
}

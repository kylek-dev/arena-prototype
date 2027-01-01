//! Raised walls with a look of their own (ADR 0232): what each has been
//! through as the client saw it (how far it is up, when it was hurt, since
//! when it falls) and the bursts that go with it. `bone_wall` draws the wall
//! itself from the same state.
//!
//! The state is read from the arena alone. A wall that is gone at its time
//! falls; one that is gone for any other reason (a new round, another match)
//! is only dropped.
use arena_sim::{TICKS_PER_SECOND, arena::Arena, walls, walls::Wall};
use bevy::prelude::*;

use super::{
    View,
    fx::{Ctx, Fx, Run, hash},
    registry::Registry,
};

const TICK: f32 = 1.0 / TICKS_PER_SECOND as f32;
/// Seconds after its end that nothing of a wall is left.
pub(crate) const FALLS: f32 = 1.2;
/// The shares of its health at which it shows more damage.
const WORSE: [f32; 2] = [2.0 / 3.0, 1.0 / 3.0];
/// How long ago what this client did not see happened.
const LONG_AGO: f32 = 60.0;
/// Heights (m) a wall sheds from.
const SHEDS: [f32; 3] = [0.4, 1.35, 2.3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Standing {
    pub owner: usize,
    pub wall: Wall,
    pub seed: u32,
    /// Seconds since it was cast.
    pub up: f32,
    /// Seconds since each step of damage showed, those that did.
    pub hurt: [Option<f32>; 2],
    /// Seconds since it began to fall, if it has.
    pub fell: Option<f32>,
    before: f32,
}

impl Standing {
    /// `wall`, actor 0's, just cast.
    #[cfg(test)]
    pub(crate) fn for_tests(wall: Wall, seed: u32) -> Self {
        Self {
            owner: 0,
            wall,
            seed,
            up: 0.0,
            hurt: [None; 2],
            fell: None,
            before: 0.0,
        }
    }

    /// How long it takes to rise (s).
    pub(crate) fn rise(&self) -> f32 {
        self.wall.rule().rise_ticks as f32 * TICK
    }

    /// How damaged it shows, 0 to 2.
    pub(crate) fn step(&self) -> usize {
        self.hurt.iter().flatten().count()
    }

    /// Its ends on the level of its place, and the way across it.
    fn line(&self) -> (Vec3, Vec3, Vec3) {
        let [a, b, c, d] = self.wall.barrier(self.owner).corners.map(crate::world);
        ((a + b) / 2.0, (c + d) / 2.0, (b - a).normalize_or(Vec3::Z))
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Walls {
    list: Vec<Standing>,
    tick: u64,
}

fn same(a: &Wall, b: &Wall) -> bool {
    (a.spell, a.centre, a.solid_at) == (b.spell, b.centre, b.solid_at)
}

impl Walls {
    pub(crate) fn all(&self) -> &[Standing] {
        &self.list
    }

    /// Goes on by `dt` seconds to what `arena` holds now.
    pub(crate) fn follow(&mut self, arena: &Arena, dt: f32) {
        let now = arena.tick();
        // Back in time, or a gap no fall is seen across.
        if now < self.tick || now > self.tick + TICKS_PER_SECOND {
            self.list.clear();
        }
        self.tick = now;
        let held = |standing: &Standing| {
            let fighter = arena.fighters().get(standing.owner)?;
            fighter.wall.filter(|wall| same(wall, &standing.wall))
        };
        self.list.retain_mut(|standing| {
            standing.before = standing.fell.unwrap_or(standing.up);
            for age in standing.hurt.iter_mut().flatten() {
                *age += dt;
            }
            if let Some(age) = &mut standing.fell {
                *age += dt;
                return *age < FALLS;
            }
            standing.up += dt;
            match held(standing) {
                Some(wall) => standing.wall = wall,
                None if standing.wall.ends_at <= now + 1 => {
                    standing.fell = Some(0.0);
                    standing.before = 0.0;
                }
                None => return false,
            }
            true
        });
        for (owner, wall) in walls::all(arena.fighters()) {
            let known = |at: &Standing| at.owner == owner && same(&at.wall, &wall);
            let rule = wall.rule();
            let cast_at = wall.solid_at.saturating_sub(u64::from(rule.rise_ticks));
            let since = now.saturating_sub(cast_at) as f32 * TICK;
            let worse = WORSE.map(|share| (wall.health as f32) <= rule.health as f32 * share);
            let worse = worse.map(|worse| worse && rule.health > 0);
            let Some(at) = self.list.iter().position(known) else {
                // One that has already broken is left to fall unseen.
                if !wall.is_broken() {
                    let place = hash(wall.centre.x as u32, wall.centre.z as u32);
                    self.list.push(Standing {
                        owner,
                        wall,
                        seed: hash(place, wall.solid_at as u32 ^ owner as u32),
                        up: if since < 0.15 { 0.0 } else { since },
                        hurt: worse.map(|worse| worse.then_some(LONG_AGO)),
                        fell: None,
                        before: if since < 0.15 { 0.0 } else { since },
                    });
                }
                continue;
            };
            let standing = &mut self.list[at];
            if standing.fell.is_some() {
                continue;
            }
            // The frames' clock, kept to the rules' ticks.
            standing.up = standing.up.clamp(since - TICK, since + TICK);
            if wall.is_broken() {
                standing.fell = Some(0.0);
                standing.before = 0.0;
            } else {
                for (shown, worse) in standing.hurt.iter_mut().zip(worse) {
                    if worse && shown.is_none() {
                        *shown = Some(0.0);
                    }
                }
            }
        }
    }

    /// What they throw up and shed in this frame of `dt` seconds.
    pub(super) fn play(&self, registry: &Registry, view: &View, fx: &mut Fx, dt: f32) {
        for standing in &self.list {
            let Some(look) = registry.look(standing.wall.spell).fx.as_ref() else {
                continue;
            };
            let (a, b, across) = standing.line();
            let mut run = |list: &super::fx_data::Burst, (before, age): (f32, f32), up: f32| {
                if list.emit.is_empty() || before >= list.seconds {
                    return;
                }
                let middle = view.rising((a + b) / 2.0);
                let seed = hash(standing.seed, up.to_bits());
                let mut ctx = Ctx::at(middle + Vec3::Y * up, look.colors, seed);
                ctx.path = (view.rising(a) + Vec3::Y * up, view.rising(b) + Vec3::Y * up);
                ctx.forward = across;
                ctx.pin = Some(ctx.place());
                // As thick over a short wall as over a long one.
                ctx.scale = 1.0;
                fx.run(registry, &list.emit, &ctx, (before, age), Run::Once);
            };
            match standing.fell {
                Some(age) => {
                    for up in SHEDS {
                        run(&look.wall_fall, (standing.before, age.max(dt)), up);
                    }
                }
                None => {
                    run(&look.wall_rise, (standing.before, standing.up.max(dt)), 0.1);
                    for age in standing.hurt.iter().flatten() {
                        for up in SHEDS {
                            run(&look.wall_hurt, ((age - dt).max(0.0), age.max(dt)), up);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena_sim::{
        arena::{ArenaCommand, Position},
        classes::Class,
        spells::SpellId,
    };

    fn raised() -> Arena {
        let layout = arena_map::colosseum().layout;
        let mut arena = Arena::seated(layout, &[Class::Necromancer; 2]).unwrap();
        let mut fighters = arena.fighters().to_vec();
        fighters[0].position = Position { x: 0, z: 9_000 };
        assert!(arena.restore_in_place(0, &fighters, None));
        arena.step(&[ArenaCommand::CastAt {
            actor: 0,
            spell: SpellId::named("ossuary"),
            point: Position { x: 0, z: 2_000 },
        }]);
        assert!(arena.fighters()[0].wall.is_some());
        arena
    }

    fn edit(arena: &mut Arena, change: impl Fn(&mut Option<Wall>)) {
        let mut fighters = arena.fighters().to_vec();
        change(&mut fighters[0].wall);
        assert!(arena.restore_in_place(arena.tick(), &fighters, None));
    }

    #[test]
    fn it_is_up_when_solid_and_falls_when_its_time_ends() {
        let mut arena = raised();
        let wall = arena.fighters()[0].wall.unwrap();
        let mut walls = Walls::default();
        while arena.tick() < wall.ends_at {
            walls.follow(&arena, TICK);
            let standing = walls.all()[0];
            assert!(standing.fell.is_none());
            if arena.tick() > wall.solid_at {
                assert!(standing.up >= standing.rise(), "{}", arena.tick());
            }
            arena.step(&[]);
        }
        walls.follow(&arena, TICK);
        assert_eq!(walls.all()[0].fell, Some(0.0));
        walls.follow(&arena, FALLS);
        assert!(walls.all().is_empty());
    }

    #[test]
    fn damage_shows_in_two_steps_and_breaks_it() {
        let mut arena = raised();
        let mut walls = Walls::default();
        walls.follow(&arena, TICK);
        for (health, step) in [(5_000, 0), (4_000, 1), (3_000, 1), (1_900, 2)] {
            edit(&mut arena, |wall| wall.as_mut().unwrap().health = health);
            walls.follow(&arena, TICK);
            assert_eq!(walls.all()[0].step(), step, "{health}");
        }
        edit(&mut arena, |wall| wall.as_mut().unwrap().health = 0);
        walls.follow(&arena, TICK);
        assert!(walls.all()[0].fell.is_some());
    }

    #[test]
    fn one_taken_away_before_its_time_does_not_fall() {
        let mut arena = raised();
        let mut walls = Walls::default();
        walls.follow(&arena, TICK);
        edit(&mut arena, |wall| *wall = None);
        walls.follow(&arena, TICK);
        assert!(walls.all().is_empty());
        // Seen first as it stands, hurt already: no burst for either.
        let mut arena = raised();
        for _ in 0..60 {
            arena.step(&[]);
        }
        edit(&mut arena, |wall| wall.as_mut().unwrap().health = 1_000);
        walls.follow(&arena, TICK);
        assert_eq!(walls.all()[0].hurt, [Some(LONG_AGO); 2]);
        assert!(walls.all()[0].up > 1.0);
    }
}

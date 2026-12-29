//! A chain between a caster and the unit its spell hooked (ADR 0220): while
//! one of the two is pulled along it (Chain Haul, Rescue Chain: the hooked
//! unit; Chainvault: the caster), and slack after, for the `duration_ms` of
//! the look's `trail`. A look with a `kind = "chain"` in its `trail` has one.
//!
//! It is an emission of `trail` that plays once from the cast: its line runs
//! from the caster's hand to where it takes hold of the hooked unit (the
//! look's `trail.to`, the chest unless given), both as they are drawn now,
//! its unit is whoever moves, and an `align = "path"` sprite lies along the
//! way that one was dragged.
use arena_sim::spells::SpellId;
use bevy::prelude::*;

use super::drawing::Drawn;
use super::effects::push_capped;
use super::frame_build::{chest, hand, hash, on};
use super::fx::{Fx, Run, Side};
use super::fx_data::At;
use super::registry::{Body, Registry};
use crate::Practice;

/// One chain out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tow {
    pub caster: usize,
    pub hooked: usize,
    pub spell: SpellId,
    age: f32,
    /// Which of the two is dragged, once seen to move.
    mover: Option<usize>,
    /// Where the two stood as it was thrown.
    began: Option<[Vec3; 2]>,
}

/// `actor`'s `spell` went off at `target`: its chain flies out, whether or
/// not the unit can be moved (a post, one that resists).
pub(super) fn throw(practice: &mut Practice, actor: usize, target: usize, spell: SpellId) {
    let moments = &Registry::embedded().look(spell).fx;
    if !moments.as_ref().is_some_and(|moments| moments.tows)
        || actor == target
        || !practice.shows(actor)
        || !practice.shows(target)
    {
        return;
    }
    let limit = practice.vfx.limits.trails;
    push_capped(
        &mut practice.vfx.tows,
        limit,
        Tow {
            caster: actor,
            hooked: target,
            spell,
            age: 0.0,
            mover: None,
            began: None,
        },
    );
}

/// Draws the chains that are out, `dt` later; `moved` says which spell moves
/// a unit now. One goes with either of its two (ADR 0112).
pub(super) fn play(
    tows: &mut Vec<Tow>,
    fx: &mut Fx,
    (registry, drawn): (&Registry, &Drawn),
    dt: f32,
    moved: impl Fn(usize) -> Option<SpellId>,
) {
    tows.retain_mut(|tow| {
        let look = registry.look(tow.spell);
        let (Some(moments), Some(part)) = (&look.fx, look.parts.trail) else {
            return false;
        };
        let (Some(caster), Some(hooked)) = (drawn.at(tow.caster), drawn.at(tow.hooked)) else {
            return false;
        };
        let before = tow.age;
        tow.age += dt;
        if tow.age >= part.duration_ms as f32 / 1000.0 {
            return false;
        }
        let began = *tow
            .began
            .get_or_insert([caster.translation(), hooked.translation()]);
        let ends = [tow.caster, tow.hooked];
        tow.mover = tow.mover.or_else(|| {
            ends.into_iter()
                .find(|&unit| moved(unit) == Some(tow.spell))
        });
        let unit = tow.mover.unwrap_or(tow.hooked);
        let (at, start, other) = if unit == tow.caster {
            (caster, began[0], tow.hooked)
        } else {
            (hooked, began[1], tow.caster)
        };
        let seed = hash(unit as u32, tow.spell.index() as u32 ^ 0x70e1);
        let mut ctx = on(
            &drawn.body(registry, unit),
            unit,
            at,
            At::Chest,
            moments.colors,
            seed,
        );
        let mut body = drawn.body(registry, tow.caster);
        // Out of the hand that is not at the hammer's head.
        body.hand = drawn
            .palm(tow.caster, Side::Left, caster)
            .unwrap_or(body.hand);
        let held = hand(&body, caster);
        let bitten = hold(moments.tows_to, tow.hooked, hooked, registry, drawn);
        ctx.path = (held, bitten);
        ctx.forward =
            Vec3::new(bitten.x - held.x, 0.0, bitten.z - held.z).normalize_or(ctx.forward);
        ctx.target = Some(other);
        ctx.drag = Some((start, at.translation()));
        fx.run(registry, &moments.trail, &ctx, (before, tow.age), Run::Once);
        true
    });
}

/// Where on `unit`, drawn at `at`, a chain takes hold.
fn hold(to: At, unit: usize, at: &GlobalTransform, registry: &Registry, drawn: &Drawn) -> Vec3 {
    let body = drawn.body(registry, unit);
    match to {
        At::Head => at.translation() + Vec3::Y * body.head,
        // Over the instep, not in the floor.
        At::Feet => at.translation() + Vec3::Y * 0.14,
        At::Palm => {
            let palm = drawn.palm(unit, Side::Right, at).unwrap_or(body.hand);
            hand(&Body { hand: palm, ..body }, at)
        }
        _ => chest(&body, at),
    }
}

//! A frame's effects into geometry: the events' short ones, then what the
//! state lasts for (casts, auras, ground areas, trails).

use arena_sim::spells::SpellId;
use arena_sim::zones::Phase;
use bevy::prelude::*;

use crate::spell_vfx::drawing::{
    Drawn, Pose, View, companion_order, note_orders, order_mark, order_sign,
};
use crate::spell_vfx::effects::{
    Began, Effects, Hold, Impact, Of, Projectile, Trail, let_go, push_capped, push_impact,
};
use crate::spell_vfx::events::{aura_look, unnamed_passive};
use crate::spell_vfx::fx::{Ctx, Fx, Run};
use crate::spell_vfx::fx_data::At;
use crate::spell_vfx::geometry::Geometry;
use crate::spell_vfx::registry::{Body, Look, Registry};
use crate::spell_vfx::{TRAIL_POINTS, edges, fx, fx_data, registry, skin, tow, weapon_tint};
use crate::{Practice, world};
/// Share of a swing's life its leading edge takes to cross the arc.
const SWING_SWEEP: f32 = 0.45;
/// Points along a swing's arc.
const ARC_POINTS: usize = 12;
/// A diamond's width against its length.
const DIAMOND_ASPECT: f32 = 0.38;
/// Shortest projectile flight (s), so a point-blank one still shows.
const MIN_FLIGHT: f32 = 0.04;

/// How long (s) after a cast down a line was last drawn its release still goes
/// that way.
const AIM_KEPT: f32 = 0.5;

/// The age (s) a burst may have on the frame its projectile arrives.
pub(super) const LANDED: f32 = 0.02;

/// The hand a unit's cast glows in and its projectiles leave from.
pub(super) fn hand(body: &Body, unit: &GlobalTransform) -> Vec3 {
    let [right, up, forward] = body.hand;
    // Models face their local −Z.
    unit.translation() + unit.rotation() * Vec3::new(right, up, -forward)
}

/// The point a blow strikes on a unit (`body`, its own): its chest.
pub(super) fn chest(body: &Body, unit: &GlobalTransform) -> Vec3 {
    unit.translation() + Vec3::Y * body.chest
}

/// One frame of every spell visual into `out`, aging the effects by
/// `clock.0` seconds; `clock.1` (elapsed seconds) drives pulses and spins.
pub(crate) fn build(
    practice: &mut Practice,
    registry: &Registry,
    drawn: &mut Drawn,
    view: View,
    (dt, now): (f32, f32),
    out: &mut Geometry,
) {
    // A unit this player must not see is not drawn at all (ADR 0112).
    for (actor, slot) in drawn.0.iter_mut().enumerate() {
        if !practice.shows(actor) {
            *slot = None;
        }
    }
    let drawn = &*drawn;
    let shows = |actor: usize| drawn.at(actor).is_some();
    // Where each shown unit stands this frame, for a summon eaten before
    // the next (`on_despawned`).
    for (actor, slot) in practice.vfx.seen.iter_mut().enumerate() {
        if let Some(unit) = drawn.at(actor) {
            *slot = Some(unit.translation());
        }
    }
    note_orders(practice, registry, &shows);
    for (actor, slot) in practice.vfx.stunned.iter_mut().enumerate() {
        let unit = practice.arena.fighters().get(actor);
        *slot = unit.is_some_and(crate::spell_vfx::events::stunned);
    }
    // The second generation's particles move on before this frame's
    // emitters run; one whose unit is hidden or gone goes (ADR 0130).
    let mut fx = std::mem::take(&mut practice.vfx.fx);
    fx.update(dt, registry.emitters(), |unit, at, hand, palm| {
        drawn.at(unit).map(|transform| {
            // A palm's particles follow the hand as it moves now.
            let palm = match palm.live {
                true => drawn.palm(unit, palm.side, transform).unwrap_or(palm.at),
                false => palm.at,
            };
            let body = drawn.body(registry, unit);
            let eyes = drawn.eyes(unit).filter(|_| at == fx_data::At::Eyes);
            eyes.unwrap_or_else(|| fx::body_point((at, hand, palm), transform, &body))
        })
    });
    let vfx = &mut practice.vfx;
    for (actor, (blade, fighter)) in vfx.blades.iter().zip(practice.arena.fighters()).enumerate() {
        if let Some(moments) = registry
            .swing(fighter.class)
            .and_then(|look| look.fx.as_ref())
            && shows(actor)
        {
            let seed = hash(actor as u32, 0xb1ade);
            fx.wake(
                registry,
                &moments.wake,
                blade.edges(),
                weapon_tint::swing_colors(
                    registry,
                    (&vfx.blades, &vfx.glow_wakes),
                    Some(actor),
                    fighter.class,
                ),
                (seed, 1.0),
            );
        }
    }
    // Glowing weapons (ADR 0150): their trails, sized by their blades, and
    // what they shed, hold and strike.
    for wake in &vfx.glow_wakes {
        if let Some(glow) = registry.glows().get(usize::from(wake.glow))
            && let Some(unit) = drawn.at(wake.actor)
        {
            if wake.trail.edges().len() >= 2 {
                fx.wake(
                    registry,
                    &glow.trail,
                    wake.trail.edges(),
                    glow.colors,
                    (wake.seed, wake.scale),
                );
            }
            // It strikes the water where its fighter wades.
            let mut feet = unit.translation();
            feet.y = feet.y.max(view.ground.mark(feet, 0.3));
            crate::weapon_glow::shed(&mut fx, registry, wake, (dt, now), feet);
        }
    }
    for &tongue in &vfx.tongues {
        fx.tongue(tongue);
    }
    vfx.edges
        .watch(&practice.arena, registry, drawn, &mut vfx.moments);
    build_rest(practice, registry, drawn, view, (dt, now), out, &mut fx);
    practice.vfx.edges.play(registry, drawn, &view, &mut fx, dt);
    practice.vfx.fx = fx;
}

/// The body points of a body of `kind` that is no unit's.
fn guest_body(registry: &Registry, kind: arena_sim::spells::SummonId) -> Body {
    let height = registry.unit_model(kind).map(|model| model.height);
    let stature = registry.body.stature;
    registry.body.scaled(height.unwrap_or(stature) / stature)
}

/// A look in the new form's moment between two ages: the colours and seed
/// it draws with, on `unit` standing at `transform` with its point at
/// `origin_at`.
pub(super) fn on(
    body: &Body,
    unit: usize,
    transform: &GlobalTransform,
    origin_at: At,
    colors: [Vec3; 3],
    seed: u32,
) -> Ctx {
    Ctx::on(
        unit,
        transform,
        (origin_at, transform.translation()),
        body,
        colors,
        seed,
    )
}

/// The aura moment of `look` on a unit (or a point, with no unit), when it
/// is a new-form look: true when drawn so, and the old motes must not be.
fn fx_aura(
    fx: &mut Fx,
    registry: &Registry,
    look: &Look,
    unit: Option<(usize, &GlobalTransform, f32)>,
    at: Vec3,
    clock: (f32, f32),
    salt: u32,
) -> bool {
    let colors = look.fx.as_ref().map(|moments| moments.colors);
    fx_aura_in(
        fx,
        registry,
        (look, colors, (None, None), false),
        unit,
        at,
        clock,
        salt,
    )
}

/// [`fx_aura`] in `colors` (core, glow, accent) rather than the look's own,
/// with the bearer's weapon hand at `palm` ([`Drawn::palm`]), its `eyes`
/// ([`Drawn::eyes`]), and what shows only
/// while it holds its bearer when `holds`.
#[allow(clippy::type_complexity)]
fn fx_aura_in(
    fx: &mut Fx,
    registry: &Registry,
    (look, colors, (palm, eyes), holds): (
        &Look,
        Option<[Vec3; 3]>,
        (Option<[f32; 3]>, Option<Vec3>),
        bool,
    ),
    unit: Option<(usize, &GlobalTransform, f32)>,
    at: Vec3,
    (dt, now): (f32, f32),
    salt: u32,
) -> bool {
    let (Some(moments), Some(colors)) = (&look.fx, colors) else {
        return false;
    };
    let seed = aura_seed(look, salt);
    let mut ctx = match unit {
        Some((unit, transform, stature)) => on(
            &registry.body.scaled(stature),
            unit,
            transform,
            At::Feet,
            colors,
            seed,
        ),
        None => Ctx::at(at, colors, seed),
    };
    ctx.eyes = eyes;
    if let Some(at) = palm {
        ctx.palm = fx::Palm {
            side: fx::Side::Right,
            at,
            live: true,
        };
    }
    fx.run(registry, &moments.aura, &ctx, (now - dt, now), Run::Lasting);
    if holds {
        fx.run(registry, &moments.held, &ctx, (now - dt, now), Run::Lasting);
    }
    true
}

/// The ground moment of `look` in a circle of `radius` (m) at `centre`,
/// at `phase` brightness, when it is a new-form look.
fn fx_ground(
    fx: &mut Fx,
    registry: &Registry,
    look: &Look,
    (centre, radius): (Vec3, f32),
    phase: f32,
    (dt, now): (f32, f32),
    salt: u32,
) -> bool {
    let Some(moments) = &look.fx else {
        return false;
    };
    let mut ctx = Ctx::at(centre, moments.colors, ground_seed(salt));
    ctx.radius = radius;
    ctx.intensity = phase;
    fx.run(
        registry,
        &moments.ground,
        &ctx,
        (now - dt, now),
        Run::Lasting,
    );
    true
}

/// The radius (mm) of the circle `spell` reaches: round each anchor, for
/// one that uses them.
pub(crate) fn circle(spell: SpellId) -> Option<u32> {
    use arena_sim::area::Shape;
    match spell.spell().area.as_ref()?.shape {
        Shape::Circle { radius, .. } => Some(radius),
        _ => None,
    }
}

/// The seeds of the lasting looks, which their endings break with
/// ([`edges`]).
pub(super) fn aura_seed(look: &Look, salt: u32) -> u32 {
    hash(salt, look.id.len() as u32 ^ 0xa0a0)
}

pub(super) fn borne_salt(actor: usize, spell: SpellId) -> u32 {
    hash(actor as u32, spell.index() as u32)
}

pub(super) fn ground_seed(salt: u32) -> u32 {
    hash(salt, 0x6e0d)
}

/// How bright `part` is in `phase`.
pub(super) fn phase_light(part: &registry::GroundPart, phase: Phase) -> f32 {
    match phase {
        Phase::Telegraph => part.phases[0],
        Phase::Warning => part.phases[1],
        Phase::Zone => part.phases[2],
    }
}

/// A seed for `look` at `point`, so two areas or anchors differ.
pub(super) fn place_seed(point: Vec3) -> u32 {
    hash(
        (point.x * 100.0) as i32 as u32,
        (point.z * 100.0) as i32 as u32,
    )
}

#[allow(clippy::too_many_arguments)]
fn build_rest(
    practice: &mut Practice,
    registry: &Registry,
    drawn: &Drawn,
    view: View,
    (dt, now): (f32, f32),
    out: &mut Geometry,
    fx: &mut Fx,
) {
    let limits = registry.limits;
    let shows = |actor: usize| drawn.at(actor).is_some();
    practice.vfx.meet_blades(dt);
    let fighters = practice.arena.fighters();

    // Cast glows: on the hand of each shown unit casting or channelling.
    let mut casts = 0;
    for (actor, fighter) in fighters.iter().enumerate() {
        let (Some(cast), Some(unit)) = (fighter.active_cast, drawn.at(actor)) else {
            continue;
        };
        if !shows(actor) || casts >= limits.casts {
            continue;
        }
        let look = registry.look(cast.spell);
        let Some(part) = look.parts.cast else {
            continue;
        };
        let progress = if cast.total_ticks == 0 {
            1.0
        } else {
            1.0 - cast.remaining_ticks as f32 / cast.total_ticks as f32
        };
        let body = drawn.casting(registry, actor, look, Pose::Hold);
        if let Some(moments) = &look.fx {
            let seed = hash(actor as u32, cast.spell.index() as u32 ^ 0xca57);
            let mut ctx = on(&body, actor, unit, At::Hand, moments.colors, seed);
            ctx.palm = drawn.palm_of(actor, look, &body, unit);
            if let Some(charged) = practice.vfx.charged.get_mut(actor) {
                *charged = Some((ctx.palm.at, now));
            }
            ctx.progress = progress;
            if let Some(along) = crate::ground_areas::aim(&practice.arena, actor, shows) {
                ctx.forward = along;
                if let Some(aim) = practice.vfx.aims.get_mut(actor) {
                    *aim = Some((cast.spell, along, now));
                }
            }
            // Its line runs to the chest of the target, if that is shown, so
            // an emitter may gather there (`at = "to"`).
            if let Some(target) = cast.target.filter(|&target| target != actor)
                && let Some(there) = drawn.at(target)
            {
                ctx.path = (ctx.origin, chest(&drawn.body(registry, target), there));
                ctx.target = Some(target);
            }
            fx.run(registry, &moments.cast, &ctx, (now - dt, now), Run::Lasting);
            casts += 1;
            continue;
        }
        let pulse = 1.0 + 0.15 * (now * part.pulse_hz * std::f32::consts::TAU).sin();
        out.star(
            hand(&body, unit),
            view.axes(),
            part.size * (0.45 + 0.55 * progress) * pulse,
            look.core * part.brightness,
            look.glow * part.brightness,
            0.6 + 0.4 * progress,
            now * 0.8,
        );
        casts += 1;
    }

    // Channelled swings: a weapon's arc turning about each shown unit for
    // as long as it channels a spell whose swing spins, at most
    // `limits.swings` a frame.
    let mut turning = 0;
    for (actor, fighter) in fighters.iter().enumerate() {
        if turning >= limits.swings {
            break;
        }
        let (Some(cast), Some(unit)) = (fighter.active_cast, drawn.at(actor)) else {
            continue;
        };
        let look = registry.look(cast.spell);
        let Some(part) = look.parts.swing.filter(|part| part.spin != 0.0) else {
            continue;
        };
        if !shows(actor) {
            continue;
        }
        let head = now * part.spin * 360.0;
        let tail = head - part.arc.copysign(part.spin);
        let at = (unit, drawn.stature(actor));
        arc(out, look, &part, at, (tail, head), (0.1, 0.9), view);
        turning += 1;
    }

    // Swings: an instant strike's arc swept once around its unit, its
    // leading edge crossing from one end to the other, then fading.
    let worn = (&practice.vfx.blades[..], &practice.vfx.glow_wakes[..]);
    practice.vfx.swings.retain_mut(|swing| {
        let Some(look) = registry.look_of(swing.of) else {
            return false;
        };
        let (Some(part), Some(unit)) = (look.parts.swing, drawn.at(swing.unit)) else {
            return false;
        };
        let before = swing.age;
        swing.age += dt;
        let life = part.duration_ms as f32 / 1000.0;
        if swing.age >= life || !shows(swing.unit) {
            return false;
        }
        if let Some(moments) = &look.fx {
            let seed = hash(swing.unit as u32, 0x5317_0000 ^ look.id.len() as u32);
            let colors = match swing.of {
                Of::Weapon(class) => {
                    weapon_tint::swing_colors(registry, worn, Some(swing.unit), class)
                }
                _ => moments.colors,
            };
            let mut ctx = on(
                &drawn.body(registry, swing.unit),
                swing.unit,
                unit,
                At::Feet,
                colors,
                seed,
            );
            ctx.pin = Some(*swing.began.get_or_insert_with(|| ctx.place()));
            fx.run(
                registry,
                &moments.swing,
                &ctx,
                (before, swing.age),
                Run::Once,
            );
            return true;
        }
        let t = swing.age / life;
        let lead = (t / SWING_SWEEP).min(1.0);
        let fade = if t <= SWING_SWEEP {
            1.0
        } else {
            1.0 - (t - SWING_SWEEP) / (1.0 - SWING_SWEEP)
        };
        let half = part.arc * 0.5;
        // From the right (or overhead) end towards the other.
        let head = half - part.arc * lead;
        arc(
            out,
            look,
            &part,
            (unit, drawn.stature(swing.unit)),
            (half, head),
            (0.1 * fade, fade),
            view,
        );
        true
    });

    // Flashes: an instant cast's brief glow on the hand, fading.
    let charged = &practice.vfx.charged;
    let aims = &practice.vfx.aims;
    practice.vfx.flashes.retain_mut(|flash| {
        let look = registry.look(flash.spell);
        let (Some(part), Some(unit)) = (look.parts.cast, drawn.at(flash.unit)) else {
            return false;
        };
        let before = flash.age;
        flash.age += dt;
        let life = part.flash_ms as f32 / 1000.0;
        if flash.age >= life {
            return false;
        }
        let body = drawn.casting(registry, flash.unit, look, Pose::Strike);
        if let Some(moments) = &look.fx {
            let seed = hash(flash.unit as u32, flash.spell.index() as u32 ^ 0xf1a5);
            let mut ctx = on(&body, flash.unit, unit, At::Hand, moments.colors, seed);
            let palm = drawn.palm_of(flash.unit, look, &body, unit);
            ctx.palm = *flash
                .palm
                .get_or_insert_with(|| let_go(charged, flash.unit, palm, now));
            if let Some((spell, along, at)) = aims.get(flash.unit).copied().flatten()
                && spell == flash.spell
                && (0.0..AIM_KEPT).contains(&(now - flash.age - at))
            {
                ctx.forward = along;
            }
            ctx.pin = Some(*flash.began.get_or_insert_with(|| ctx.place()));
            fx.run(
                registry,
                &moments.flash,
                &ctx,
                (before, flash.age),
                Run::Once,
            );
            return true;
        }
        let fade = 1.0 - flash.age / life;
        out.star(
            hand(&body, unit),
            view.axes(),
            part.size * (0.6 + 0.4 * fade),
            look.core * part.brightness,
            look.glow * part.brightness,
            fade,
            now * 0.8,
        );
        true
    });

    // Auras: motes circling each shown, standing unit, a few spells each.
    // What holds a unit (a stun, a fear, a root) is drawn before all else
    // on it: a target worn down by other marks must still show it. Then a
    // link (ADR 0113), which may have no other sign (`bond_tether`).
    // Real auras come first for every unit; a summon's own mark (the
    // registry's `units` `body`, the Ghoul's eyes) takes a slot only from
    // what is left, its unit's and the frame's.
    let mut auras = 0;
    let mut marked: Vec<(usize, usize)> = Vec::new();
    // The units this player's companions' orders mark (ADR 0111), seen by
    // their owner alone: (the unit, its order's look, its slot once its
    // own auras are drawn).
    let mut ordered: Vec<(usize, Of, usize)> = (0..fighters.len())
        .filter_map(|actor| {
            let (kind, owner, order, _) = companion_order(practice, registry, actor)?;
            let (of, unit) = order_mark(kind, order, actor)?;
            (owner == 0 && unit != actor).then_some((unit, of, usize::MAX))
        })
        .collect();
    for (actor, fighter) in fighters.iter().enumerate() {
        let Some(unit) = drawn.at(actor) else {
            continue;
        };
        if !shows(actor) || fighter.health == 0 {
            continue;
        }
        let mut seen: [Option<edges::Borne>; edges::BORNE] = [None; edges::BORNE];
        let mut slot = 0;
        let held = |aura: &&arena_sim::auras::Aura| {
            let effect = aura.spec().map(|spec| spec.effect);
            matches!(effect, Some(arena_sim::auras::AuraEffect::Control(_)))
        };
        let linked = |aura: &&arena_sim::auras::Aura| arena_sim::links::link_of(aura).is_some();
        let stance = |aura: &&arena_sim::auras::Aura| {
            let effect = aura.spec().map(|spec| spec.effect);
            matches!(effect, Some(arena_sim::auras::AuraEffect::Stance))
        };
        let links = fighter.auras.iter().filter(linked);
        let others = fighter
            .auras
            .iter()
            .filter(|aura| !held(aura) && !linked(aura) && !stance(aura));
        // A stance is always on: it gives way to everything that passes.
        let stances = fighter.auras.iter().filter(stance);
        let held_first = fighter.auras.iter().filter(held).chain(links);
        for aura in held_first.chain(others).chain(stances) {
            if slot >= limits.auras_per_unit.min(seen.len()) || auras >= limits.auras {
                break;
            }
            let spell = aura.spell;
            let (look, by_proc) = aura_look(registry, spell, aura.effect);
            if seen[..slot].contains(&Some((spell, by_proc))) || unnamed_passive(registry, spell) {
                continue;
            }
            let covered = fighter.auras.iter().any(|other| {
                other.caster == aura.caster && registry.look(other.spell).covers(look)
            });
            if covered || practice.vfx.unlanded(aura.caster, actor, spell) {
                continue;
            }
            let Some(part) = look.parts.aura else {
                continue;
            };
            seen[slot] = Some((spell, by_proc));
            if look.fx.as_ref().is_some_and(|moments| moments.still) {
                let holds = &mut practice.vfx.holds;
                if holds.len() <= actor {
                    holds.resize(actor + 1, Hold::default());
                }
                // Over this frame, whose passing is taken off below, and
                // the next; it goes on by itself once the aura is gone.
                holds[actor] = Hold {
                    wait: 0.0,
                    left: holds[actor].left.max(dt + 0.02),
                };
            }
            // A link with no line between its ends shows whose it is on
            // them: its look's `accent` is its side's colour there.
            let mut colors = look.fx.as_ref().map(|moments| moments.colors);
            if let Some(colors) = &mut colors
                && look.tether == fx_data::TetherStyle::Hidden
                && linked(&aura)
            {
                let hostile = practice.arena.team(aura.caster) != practice.arena.team(0);
                colors[2] = crate::bond_tether::edge_color(hostile);
            }
            fx.spare(!held(&aura) && !linked(&aura));
            if !fx_aura_in(
                fx,
                registry,
                (
                    look,
                    colors,
                    (drawn.palm(actor, fx::Side::Right, unit), drawn.eyes(actor)),
                    held(&aura),
                ),
                Some((actor, unit, drawn.stature(actor))),
                unit.translation(),
                (dt, now),
                borne_salt(actor, spell),
            ) {
                motes(
                    out,
                    look,
                    &part,
                    (unit.translation(), drawn.stature(actor)),
                    slot,
                    view,
                    now,
                );
            }
            slot += 1;
            auras += 1;
        }
        if slot < limits.auras_per_unit.min(seen.len())
            && auras < limits.auras
            && let Some(look) = registry.off_stance(fighter)
        {
            let on = Some((actor, unit, drawn.stature(actor)));
            let salt = actor as u32 ^ 0x0ff5;
            fx_aura(fx, registry, look, on, unit.translation(), (dt, now), salt);
            slot += 1;
            auras += 1;
        }
        fx.spare(false);
        practice.vfx.edges.bear(actor, seen);
        if fighter.unit.is_some() {
            marked.push((actor, slot));
        }
        for mark in ordered.iter_mut().filter(|mark| mark.0 == actor) {
            mark.2 = slot;
        }
    }
    for (actor, slot) in marked {
        if auras >= limits.auras {
            break;
        }
        if slot >= limits.auras_per_unit.min(8) {
            continue;
        }
        let (Some(unit), Some(look)) = (
            drawn.at(actor),
            fighters[actor]
                .unit
                .and_then(|summon| registry.unit(summon.kind))
                .and_then(|unit| unit.body.as_ref()),
        ) else {
            continue;
        };
        let Some(part) = look.parts.aura else {
            continue;
        };
        if !fx_aura(
            fx,
            registry,
            look,
            Some((actor, unit, drawn.stature(actor))),
            unit.translation(),
            (dt, now),
            actor as u32 ^ 0xb0d1,
        ) {
            motes(
                out,
                look,
                &part,
                (unit.translation(), drawn.stature(actor)),
                slot,
                view,
                now,
            );
        }
        auras += 1;
    }
    // What drops off the bodies auras brought along, and where they came up.
    for (i, guest) in practice.vfx.guests.iter().enumerate() {
        let (_, unit, _) = guest.who;
        let Some(look) = registry.unit(guest.kind).and_then(|of| of.body.as_ref()) else {
            continue;
        };
        if let Some(moments) = &look.fx
            && shows(unit)
        {
            let body = guest_body(registry, guest.kind);
            let seed = aura_seed(look, i as u32 ^ 0x6e57);
            let ctx = on(&body, unit, &guest.at, At::Feet, moments.colors, seed);
            let clock = (now - dt, now);
            fx.run(registry, &moments.aura, &ctx, clock, Run::Lasting);
        }
    }
    practice.vfx.spots.retain_mut(|spot| {
        let look = registry.look_of(spot.of);
        let Some((look, part)) = look.and_then(|look| Some((look, look.parts.impact?))) else {
            return false;
        };
        let before = spot.age;
        spot.age += dt;
        let (Some(moments), true) = (&look.fx, drawn.at(spot.unit).is_some()) else {
            return false;
        };
        if spot.age >= part.duration_ms as f32 / 1000.0 {
            return false;
        }
        let body = match spot.of {
            Of::Rise(kind) => guest_body(registry, kind),
            _ => registry.body,
        };
        let seed = place_seed(spot.at.translation());
        let mut ctx = on(&body, spot.unit, &spot.at, At::Chest, moments.colors, seed);
        ctx.pin = Some(ctx.place());
        let clock = (before, spot.age);
        fx.run(registry, &moments.impact, &ctx, clock, Run::Once);
        true
    });
    // Every companion's order as a sign above it, for everyone (ADR 0111:
    // anyone may read it), at its own height whatever its auras.
    for actor in 0..fighters.len() {
        if auras >= limits.auras {
            break;
        }
        let Some((kind, _, order, _)) = companion_order(practice, registry, actor) else {
            continue;
        };
        let (Some(unit), Some(look)) = (
            drawn.at(actor).filter(|_| shows(actor)),
            order_sign(kind, order).and_then(|of| registry.look_of(of)),
        ) else {
            continue;
        };
        let Some(part) = look.parts.aura else {
            continue;
        };
        if !fx_aura(
            fx,
            registry,
            look,
            Some((actor, unit, drawn.stature(actor))),
            unit.translation(),
            (dt, now),
            actor as u32 ^ 0x5191,
        ) {
            motes(
                out,
                look,
                &part,
                (unit.translation(), drawn.stature(actor)),
                0,
                view,
                now,
            );
        }
        auras += 1;
    }
    // Then the orders' marks on the units they mark, from what slots are
    // left (a unit not drawn above, hidden or fallen, has none).
    for (actor, of, slot) in ordered {
        if auras >= limits.auras {
            break;
        }
        if slot >= limits.auras_per_unit.min(8) {
            continue;
        }
        let (Some(unit), Some(look)) = (drawn.at(actor), registry.look_of(of)) else {
            continue;
        };
        let Some(part) = look.parts.aura else {
            continue;
        };
        if !fx_aura(
            fx,
            registry,
            look,
            Some((actor, unit, drawn.stature(actor))),
            unit.translation(),
            (dt, now),
            actor as u32 ^ 0x0de5,
        ) {
            motes(
                out,
                look,
                &part,
                (unit.translation(), drawn.stature(actor)),
                slot,
                view,
                now,
            );
        }
        auras += 1;
    }

    // The beat (ADR 0108, Call and Response): the registry's `tempo.beat`
    // motes lying under each shown, standing fighter while its beat is
    // open, pulsing, for every viewer as the rules show the beat to all;
    // at the feet (slot 0) whatever auras it bears, within the frame's cap.
    if let Some(look) = registry.beat()
        && let Some(part) = look.parts.aura
    {
        let pulse = 0.75 + 0.25 * (now * 2.0 * std::f32::consts::TAU).sin();
        let part = registry::AuraPart {
            brightness: part.brightness * pulse,
            ..part
        };
        for (actor, fighter) in fighters.iter().enumerate() {
            if auras >= limits.auras {
                break;
            }
            let Some(unit) = drawn.at(actor) else {
                continue;
            };
            if fighter.tempo.beat.is_none() || !shows(actor) || fighter.health == 0 {
                continue;
            }
            if !fx_aura(
                fx,
                registry,
                look,
                Some((actor, unit, drawn.stature(actor))),
                unit.translation(),
                (dt, now),
                actor as u32 ^ 0xbea7,
            ) {
                motes(
                    out,
                    look,
                    &part,
                    (unit.translation(), drawn.stature(actor)),
                    0,
                    view,
                    now,
                );
            }
            auras += 1;
        }
    }

    // Ground glyphs: inside each circle area, gated as the ground areas'
    // rings are (ADR 0102): every area the state holds. A hidden owner's
    // areas still come, where everyone saw them placed (ADR 0112); the
    // glyph tells where the area is, never where its owner stands.
    let mut glyphs = 0;
    'owners: for (owner, fighter) in fighters.iter().enumerate() {
        for area in &fighter.areas {
            if glyphs >= limits.ground {
                break 'owners;
            }
            let look = registry.look(area.spell);
            let (Some(part), Some(radius_mm)) =
                (look.parts.ground, crate::ground_areas::radius(area))
            else {
                continue;
            };
            // Its opening plays in its place (the area's ring is drawn all
            // the while, `ground_areas`).
            if practice.vfx.edges.opening(registry, owner, area, dt) {
                glyphs += 1;
                continue;
            }
            let phase = phase_light(&part, area.phase());
            let centre = world(area.centre);
            if fx_ground(
                fx,
                registry,
                look,
                (view.rising(centre), radius_mm as f32 / 1000.0),
                phase,
                (dt, now),
                place_seed(centre),
            ) {
                glyphs += 1;
                continue;
            }
            out.glyph(
                view.on_floor(centre, radius_mm as f32 / 1000.0),
                radius_mm as f32 / 1000.0 * part.size,
                part.points,
                part.width,
                now * part.spin * std::f32::consts::TAU,
                (look.core * part.brightness, look.glow * part.brightness),
                phase.min(1.0),
            );
            glyphs += 1;
        }
    }
    // And inside each cast's circle while a shown unit's timed cast at a
    // ground point runs (Brimwater; its ring is ground_areas::casting),
    // at the glyph's telegraph brightness.
    for (actor, fighter) in fighters.iter().enumerate() {
        if glyphs >= limits.ground {
            break;
        }
        let Some(cast) = fighter.active_cast else {
            continue;
        };
        let (Some(point), true) = (cast.point, cast.total_ticks > 0) else {
            continue;
        };
        let radius = cast
            .spell
            .spell()
            .area
            .as_ref()
            .and_then(|area| match area.shape {
                arena_sim::area::Shape::Circle {
                    centre: arena_sim::area::Centre::Point,
                    radius,
                } => Some(radius),
                _ => None,
            });
        let look = registry.look(cast.spell);
        let (Some(part), Some(radius_mm)) = (look.parts.ground, radius) else {
            continue;
        };
        if !shows(actor) || fighter.health == 0 {
            continue;
        }
        let centre = world(point);
        if fx_ground(
            fx,
            registry,
            look,
            (view.rising(centre), radius_mm as f32 / 1000.0),
            part.phases[0],
            (dt, now),
            place_seed(centre),
        ) {
            glyphs += 1;
            continue;
        }
        out.glyph(
            view.on_floor(centre, radius_mm as f32 / 1000.0),
            radius_mm as f32 / 1000.0 * part.size,
            part.points,
            part.width,
            now * part.spin * std::f32::consts::TAU,
            (look.core * part.brightness, look.glow * part.brightness),
            part.phases[0].min(1.0),
        );
        glyphs += 1;
    }

    // Ground anchors (ADR 0117), seen by every viewer as the rules show
    // them to both teams, a hidden owner's included: the motes of their
    // kind's look drifting about each (the Tear's sparks; its sliver is
    // anchor_markers.rs), and while one flares, its flaring spell's glyph
    // at that spell's radius round it (Seam Collapse's 5 m), at the
    // glyph's warning brightness: where the collapse will catch.
    'anchors: for fighter in fighters {
        for anchor in &fighter.anchors {
            let at = world(anchor.centre);
            if let Some(look) = registry.anchor(anchor.kind)
                && let Some(part) = look.parts.aura
                && auras < limits.auras
            {
                if !fx_aura(
                    fx,
                    registry,
                    look,
                    None,
                    view.rising(at),
                    (dt, now),
                    place_seed(at),
                ) {
                    motes(out, look, &part, (at, 1.0), 0, view, now);
                }
                auras += 1;
            }
            let Some(flare) = anchor.flare else {
                continue;
            };
            if glyphs >= limits.ground {
                break 'anchors;
            }
            let look = registry.look(flare.spell);
            let (Some(part), Some(radius_mm)) = (look.parts.ground, circle(flare.spell)) else {
                continue;
            };
            if fx_ground(
                fx,
                registry,
                look,
                (view.rising(at), radius_mm as f32 / 1000.0),
                part.phases[1],
                (dt, now),
                place_seed(at),
            ) {
                glyphs += 1;
                continue;
            }
            out.glyph(
                view.on_floor(at, radius_mm as f32 / 1000.0),
                radius_mm as f32 / 1000.0 * part.size,
                part.points,
                part.width,
                now * part.spin * std::f32::consts::TAU,
                (look.core * part.brightness, look.glow * part.brightness),
                part.phases[1].min(1.0),
            );
            glyphs += 1;
        }
    }

    // Each anchor's opening, closing or crushing at its place (ADR 0136),
    // for every viewer like the anchor itself; a crush reaches as far as
    // the spell that flared it does (Seam Collapse's 5 m).
    practice.vfx.rifts.bursts.retain_mut(|burst| {
        let Some(look) = registry.anchor_burst(burst.kind, burst.which) else {
            return false;
        };
        let (Some(moments), Some(part)) = (&look.fx, look.parts.impact) else {
            return false;
        };
        let before = burst.age;
        burst.age += dt;
        if burst.age * 1000.0 >= part.duration_ms as f32 {
            return false;
        }
        let mut ctx = Ctx::at(
            view.rising(burst.at),
            moments.colors,
            hash(place_seed(burst.at), 0x7ea2),
        );
        if let Some(radius_mm) = burst.spell.and_then(circle) {
            ctx.radius = radius_mm as f32 / 1000.0;
        }
        fx.run(
            registry,
            &moments.impact,
            &ctx,
            (before, burst.age),
            Run::Once,
        );
        true
    });

    // Movement trails: sampled while a spell moves a shown unit, fading
    // once the move ends.
    let effects = &mut practice.vfx;
    for trail in &mut effects.trails {
        let moving = fighters
            .get(trail.unit)
            .and_then(|fighter| fighter.motion)
            .is_some_and(|motion| motion.spell == trail.spell);
        if !moving && trail.ended.is_none() {
            trail.ended = Some(0.0);
        }
    }
    for (actor, fighter) in fighters.iter().enumerate() {
        let (Some(motion), Some(unit)) = (fighter.motion, drawn.at(actor)) else {
            continue;
        };
        let look = registry.look(motion.spell);
        let Some(part) = look.parts.trail else {
            continue;
        };
        if !shows(actor) {
            continue;
        }
        let point = unit.translation() + Vec3::Y * part.height * drawn.stature(actor);
        if let Some(moments) = &look.fx {
            // A chain is drawn from its cast on (`tow`).
            if moments.tows {
                continue;
            }
            // Streamed from the unit while it moves; the particles are the
            // trail (ADR 0130).
            let seed = hash(actor as u32, motion.spell.index() as u32 ^ 0x7a11);
            let mut ctx = on(
                &drawn.body(registry, actor),
                actor,
                unit,
                At::Origin,
                moments.colors,
                seed,
            );
            ctx.origin = point;
            // Along the way it goes: one shoved faces another way.
            let goal = match motion.goal {
                arena_sim::forced::MotionGoal::Point(goal) => Some(goal),
                arena_sim::forced::MotionGoal::Unit { actor, .. } => {
                    fighters.get(actor).map(|unit| unit.position)
                }
            };
            let way = goal.map_or(Vec3::ZERO, |goal| {
                let at = fighter.position;
                Vec3::new((goal.x - at.x) as f32, 0.0, (goal.z - at.z) as f32)
            });
            ctx.path = (point - way.normalize_or(ctx.forward) * 0.5, point);
            fx.run(
                registry,
                &moments.trail,
                &ctx,
                (now - dt, now),
                Run::Lasting,
            );
            continue;
        }
        let live = effects
            .trails
            .iter_mut()
            .find(|trail| trail.unit == actor && trail.ended.is_none());
        match live {
            Some(trail) => trail.sample(point),
            None => {
                let mut trail = Trail {
                    unit: actor,
                    spell: motion.spell,
                    points: [point; TRAIL_POINTS],
                    len: 1,
                    ended: None,
                };
                trail.sample(point);
                push_capped(&mut effects.trails, limits.trails, trail);
            }
        }
    }
    tow::play(&mut effects.tows, fx, (registry, drawn), dt, |unit| {
        fighters.get(unit)?.motion.map(|motion| motion.spell)
    });
    effects.trails.retain_mut(|trail| {
        let look = registry.look(trail.spell);
        let Some(part) = look.parts.trail else {
            return false;
        };
        if !shows(trail.unit) {
            return false;
        }
        let fade = match &mut trail.ended {
            Some(age) => {
                *age += dt;
                1.0 - *age / (part.duration_ms as f32 / 1000.0)
            }
            None => 1.0,
        };
        if fade <= 0.0 {
            return false;
        }
        out.ribbon(
            &trail.points[..trail.len],
            view.eye,
            part.width,
            (look.core * part.brightness, look.glow * part.brightness),
            (0.0, fade),
        );
        true
    });

    // Teleport streaks: a fading line from the start to the landing, a
    // flash at each end.
    effects.streaks.retain_mut(|streak| {
        let look = registry.look(streak.spell);
        let Some(part) = look.parts.trail else {
            return false;
        };
        let before = streak.age;
        streak.age += dt;
        let life = part.duration_ms as f32 / 1000.0;
        if streak.age >= life || !shows(streak.unit) {
            return false;
        }
        let lift = Vec3::Y * part.height * drawn.stature(streak.unit);
        if let Some(moments) = &look.fx {
            let seed = hash(streak.unit as u32, streak.spell.index() as u32 ^ 0x57e4);
            let mut ctx = Ctx::at(streak.to + lift, moments.colors, seed);
            ctx.unit = Some(streak.unit);
            ctx.path = (streak.from + lift, streak.to + lift);
            ctx.forward = (streak.to - streak.from).normalize_or(Vec3::NEG_Z);
            fx.run(
                registry,
                &moments.trail,
                &ctx,
                (before, streak.age),
                Run::Once,
            );
            return true;
        }
        let fade = 1.0 - streak.age / life;
        let colors = (look.core * part.brightness, look.glow * part.brightness);
        out.ribbon(
            &[streak.from + lift, streak.to + lift],
            view.eye,
            part.width,
            colors,
            (0.2 * fade, fade),
        );
        for (end, size) in [(streak.from, 0.6), (streak.to, 1.0)] {
            out.star(
                end + lift,
                view.axes(),
                part.width * 2.5 * size,
                colors.0,
                colors.1,
                fade,
                now,
            );
        }
        true
    });

    // Projectiles: from the caster's hand to the target's chest, arcing;
    // on arrival their impact starts, and a returning one turns back to
    // the hand (bursting nothing there).
    let mut arrived = std::mem::take(&mut effects.arrived);
    arrived.clear();
    let mut returning = std::mem::take(&mut effects.returning);
    returning.clear();
    effects.projectiles.retain_mut(|shot| {
        let look = registry.look(shot.spell);
        let Some(part) = look.parts.projectile else {
            return false;
        };
        let (Some(caster), Some(target)) = (drawn.at(shot.actor), drawn.at(shot.target)) else {
            return false;
        };
        if !shows(shot.actor) || !shows(shot.target) {
            return false;
        }
        let mut body = drawn.casting(registry, shot.actor, look, Pose::Strike);
        // One that leaves from the palm keeps where the palm let go of it,
        // and comes back to the hand where it is then.
        if part.from == registry::Launch::Palm {
            let palm = drawn.palm_of(shot.actor, look, &body, caster);
            body.hand = if shot.back {
                palm.at
            } else {
                *shot
                    .palm
                    .get_or_insert_with(|| let_go(&effects.charged, shot.actor, palm, now).at)
            };
        }
        let struck = drawn.body(registry, shot.target);
        let (from, to) = if shot.back {
            (chest(&struck, target), hand(&body, caster))
        } else {
            (hand(&body, caster), chest(&struck, target))
        };
        // A lash comes in at the ankles.
        let to = if part.sweep != 0.0 {
            target.translation() + Vec3::Y * 0.12
        } else {
            to
        };
        let flight = *shot.flight.get_or_insert_with(|| {
            (from.distance(to) / part.speed).clamp(MIN_FLIGHT, part.max_flight_ms as f32 / 1000.0)
        });
        shot.age += dt;
        if shot.age >= flight {
            if shot.back {
                return false;
            }
            if look.parts.impact.is_some() && !shot.empty {
                arrived.push(Impact {
                    unit: shot.target,
                    of: Of::Spell(shot.spell),
                    scale: 1.0,
                    actor: Some(shot.actor),
                    direct: true,
                    seed: shot.seed,
                    // This frame ages it by `dt` yet: to what was left of
                    // the frame, and after a hitch still its first moment.
                    age: (shot.age - flight).min(LANDED) - dt,
                    wait: Some(0.0),
                    began: None,
                    found: default(),
                });
            }
            if part.returns {
                returning.push(Projectile {
                    age: 0.0,
                    flight: None,
                    back: true,
                    ..*shot
                });
            }
            return false;
        }
        let t = shot.age / flight;
        let flight = fx::Flight {
            from,
            to,
            arc: part.arc,
            at: t,
            sweep: part.sweep,
        };
        let along = |t: f32| flight.point(t);
        let head = along(t);
        if let Some(moments) = &look.fx {
            let heading =
                (along((t + 0.02).min(1.0)) - along((t - 0.02).max(0.0))).normalize_or(to - from);
            let mut ctx = on(
                &body,
                shot.actor,
                caster,
                At::Origin,
                moments.colors,
                shot.seed,
            );
            ctx.origin = head;
            ctx.forward = heading;
            ctx.path = (from, head);
            ctx.flight = Some(flight);
            fx.run(
                registry,
                &moments.projectile,
                &ctx,
                (shot.age - dt, shot.age),
                Run::Lasting,
            );
            return true;
        }
        let colors = (look.core * part.brightness, look.glow * part.brightness);
        // The tail: back along the path, at most `tail` metres.
        let span = from.distance(to).max(0.01);
        let back = (part.tail / span).min(t);
        if back > 0.0 {
            let points: [Vec3; 6] =
                std::array::from_fn(|k| along(t - back + back * k as f32 / 5.0));
            out.ribbon(&points, view.eye, part.size * 1.2, colors, (0.0, 0.8));
        }
        let heading =
            (along((t + 0.02).min(1.0)) - along((t - 0.02).max(0.0))).normalize_or(to - from);
        match part.shape {
            registry::ProjectileShape::Orb => out.star(
                head,
                view.axes(),
                part.size * 2.0,
                colors.0,
                colors.1,
                1.0,
                now * 6.0,
            ),
            registry::ProjectileShape::Shard => out.diamond(
                head,
                heading,
                view.eye,
                part.size * 2.0,
                part.size * 2.0 * DIAMOND_ASPECT,
                colors.0,
                colors.1,
                1.0,
            ),
        }
        true
    });
    for shot in returning.drain(..) {
        push_capped(&mut effects.projectiles, limits.projectiles, shot);
    }
    effects.returning = returning;

    // Arrivals start their bursts on the frame the projectile is gone,
    // so nothing is missing between the two.
    for impact in arrived.drain(..) {
        impact.heard(&mut effects.moments);
        push_impact(&mut effects.impacts, limits.impacts, impact);
    }
    effects.arrived = arrived;
    // Impacts: a flash and shards flying out from the struck unit's chest.
    let (holds, shakes) = (&mut effects.holds, &mut effects.shakes);
    let (blades, glowing, own) = (&effects.blades, &effects.glow_wakes, effects.own);
    let (skins, guests) = (&mut effects.skins, &effects.guests);
    for hold in holds.iter_mut() {
        if hold.wait > 0.0 {
            hold.wait = (hold.wait - dt).max(0.0);
        } else {
            hold.left = (hold.left - dt).max(0.0);
        }
    }
    effects.impacts.retain_mut(|impact| {
        let Some(look) = registry.look_of(impact.of) else {
            return false;
        };
        let Some(part) = look.parts.impact else {
            return false;
        };
        let Some(unit) = drawn.at(impact.unit) else {
            return false;
        };
        if impact.wait.is_some_and(|wait| wait > 0.0) {
            return shows(impact.unit);
        }
        let before = impact.age;
        impact.age += dt;
        let life = part.duration_ms as f32 / 1000.0;
        if impact.age >= life || !shows(impact.unit) {
            return false;
        }
        if let Some(moments) = &look.fx {
            let struck = drawn.body(registry, impact.unit);
            let colors = match impact.of {
                Of::Weapon(class) => {
                    weapon_tint::swing_colors(registry, (blades, glowing), impact.actor, class)
                }
                _ => moments.colors,
            };
            let mut ctx = on(&struck, impact.unit, unit, At::Chest, colors, impact.seed);
            ctx.scale = impact.scale;
            let more = moments.more_when.is_some_and(|when| impact.found.has(when));
            // A blow's line is taken once, from where its caster was drawn
            // as it landed: the caster's later steps (or its slipping into
            // hiding) change nothing here.
            let began = *impact.began.get_or_insert_with(|| {
                let line = impact.actor.and_then(|actor| {
                    let caster = drawn.at(actor)?;
                    let body = drawn.casting(registry, actor, look, Pose::Strike);
                    Some((hand(&body, caster), chest(&struck, unit)))
                });
                // Struck by what its aura brought along: from where that stands.
                let line = line.or_else(|| {
                    let guest = guests.iter().find(|guest| {
                        guest.who.1 == impact.unit && Of::Spell(guest.who.2) == impact.of
                    })?;
                    let claw = guest.at.translation() + Vec3::Y * struck.chest;
                    Some((claw, chest(&struck, unit)))
                });
                if let Some((from, to)) = line {
                    ctx.strike_from(from, to);
                }
                if let Some(mark) = moments.mark.filter(|_| impact.direct) {
                    // From the front, when who struck is not shown.
                    let toward = line.map_or(Vec3::NEG_Z, |(from, to)| {
                        ctx.rotation.inverse() * (from - to)
                    });
                    let of = (look.id.as_str(), mark);
                    skin::mark(skins, impact.unit, of, toward, life, impact.seed);
                }
                skin::flare(skins, impact.unit, &look.id);
                // Every weapon swing would shake the view all through a
                // fight, so only the player's own do.
                if !matches!(impact.of, Of::Weapon(_)) || impact.actor == own {
                    let shake = if more {
                        moments.more_shake
                    } else {
                        moments.impact_shake
                    };
                    Effects::shake(shakes, shake * impact.scale, ctx.origin);
                }
                if impact.direct && moments.hit_pause > 0.0 {
                    // Its caster too, when it is one the viewer sees.
                    let caster = impact.actor.filter(|_| line.is_some());
                    for actor in [Some(impact.unit), caster].into_iter().flatten() {
                        if holds.len() <= actor {
                            holds.resize(actor + 1, Hold::default());
                        }
                        // A weapon stops where it meets its target: a first
                        // blow lands a little before it is seen to.
                        let wait = match impact.of {
                            Of::Weapon(_) => blades.get(actor).map_or(0.0, |blade| blade.until),
                            _ => 0.0,
                        };
                        if holds[actor].left < moments.hit_pause {
                            holds[actor] = Hold {
                                wait: if Some(actor) == impact.actor {
                                    wait
                                } else {
                                    0.0
                                },
                                left: moments.hit_pause,
                            };
                        }
                    }
                }
                Began {
                    place: ctx.place(),
                    line,
                }
            });
            if let Some((from, to)) = began.line {
                ctx.strike_from(from, to);
            }
            ctx.pin = Some(began.place);
            fx.run(
                registry,
                &moments.impact,
                &ctx,
                (before, impact.age),
                Run::Once,
            );
            if more {
                fx.run(
                    registry,
                    &moments.more,
                    &ctx,
                    (before, impact.age),
                    Run::Once,
                );
            }
            return true;
        }
        let t = impact.age / life;
        let fade = 1.0 - t;
        let size = part.size * impact.scale;
        let centre = chest(&drawn.body(registry, impact.unit), unit);
        let colors = (look.core * part.brightness, look.glow * part.brightness);
        out.star(
            centre,
            view.axes(),
            size * (0.5 + 0.5 * t),
            colors.0,
            colors.1,
            fade * fade,
            (impact.seed % 628) as f32 / 100.0,
        );
        let mut rng = Rng::new(impact.seed);
        let travel = 1.0 - fade * fade;
        for _ in 0..part.shards {
            let direction =
                Vec3::new(rng.signed(), rng.signed() * 0.8, rng.signed()).normalize_or(Vec3::Y);
            let reach = size * (0.6 + 0.4 * rng.unit());
            out.diamond(
                centre + direction * reach * travel,
                direction,
                view.eye,
                size * 0.5 * fade,
                size * 0.5 * fade * DIAMOND_ASPECT,
                colors.0,
                colors.1,
                fade,
            );
        }
        true
    });
}

/// A swing's arc around `unit` from angle `from` to `to` (degrees from
/// its facing, in the plane the part's tilt turns), brightest at `to`.
pub(super) fn arc(
    out: &mut Geometry,
    look: &Look,
    part: &registry::SwingPart,
    (unit, stature): (&GlobalTransform, f32),
    (from, to): (f32, f32),
    alphas: (f32, f32),
    view: View,
) {
    let rotation = unit.rotation();
    // Models face their local −Z.
    let forward = rotation * Vec3::NEG_Z;
    let right = rotation * Vec3::X;
    let (sin, cos) = part.tilt.to_radians().sin_cos();
    let side = right * cos + Vec3::Y * sin;
    let centre = unit.translation() + Vec3::Y * part.height * stature;
    let points: [Vec3; ARC_POINTS] = std::array::from_fn(|k| {
        let angle = (from + (to - from) * k as f32 / (ARC_POINTS - 1) as f32).to_radians();
        centre + (forward * angle.cos() + side * angle.sin()) * part.radius
    });
    out.ribbon(
        &points,
        view.eye,
        part.width,
        (look.core * part.brightness, look.glow * part.brightness),
        alphas,
    );
}

/// An aura's motes around a unit standing at `feet`, `stature` times the
/// visuals file's body tall: `slot` lifts and turns each further aura so
/// two never overlap.
pub(super) fn motes(
    out: &mut Geometry,
    look: &Look,
    part: &registry::AuraPart,
    (feet, stature): (Vec3, f32),
    slot: usize,
    view: View,
    now: f32,
) {
    let colors = (look.core * part.brightness, look.glow * part.brightness);
    let count = part.motes.max(1);
    for mote in 0..count {
        let share = mote as f32 / count as f32;
        let angle = (now * part.spin + share + slot as f32 * 0.17) * std::f32::consts::TAU;
        let bob = part.bob * (now * 1.7 + share * std::f32::consts::TAU).sin();
        let at = feet
            + Vec3::new(
                angle.cos() * part.radius,
                (part.height + slot as f32 * 0.25) * stature + bob,
                angle.sin() * part.radius,
            );
        out.diamond(
            at,
            Vec3::Y,
            view.eye,
            part.size * 2.0,
            part.size * 2.0 * DIAMOND_ASPECT * 1.4,
            colors.0,
            colors.1,
            0.9,
        );
    }
}

/// A small xorshift generator: decoration only.
pub(super) struct Rng(pub(super) u32);

impl Rng {
    pub(super) fn new(seed: u32) -> Self {
        Self(hash(seed, 0x9e37_79b9) | 1)
    }
    pub(super) fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    /// In [0, 1).
    pub(super) fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1u32 << 24) as f32
    }
    /// In [-1, 1).
    pub(super) fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
}

pub(super) fn hash(a: u32, b: u32) -> u32 {
    let mut x = a.wrapping_mul(0x85eb_ca6b) ^ b.wrapping_mul(0xc2b2_ae35).rotate_left(16);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

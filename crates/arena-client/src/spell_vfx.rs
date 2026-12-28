//! Spell visuals (ADR 0122): every spell's look comes from the registry
//! (`assets/data/visuals/`, [`registry`]) by its data `vfx_id`, or its
//! school's default. Presentation only: the rules have already resolved
//! everything drawn here, and nothing feeds back into the simulation.
//!
//! Two sources drive it. Events start short effects kept in [`Effects`]:
//! a spell landing on a unit (a hit or heal, an aura or control it lays,
//! an interrupt; drawn once a tick however many of these it sends) flies a
//! projectile or bursts, a hit may draw the lightning beam
//! ([`crate::lightning`]), an instant cast flashes on the caster's hand and
//! a teleport leaves a streak, a strain's jump threads from the carrier to
//! its new host (ADR 0116), a link moving health pulses from the unit that
//! moved it to the one that received it (ADR 0113: Kinbond, Communion of
//! Blood, Exchanged Hearts), and a cast paid in health bleeds on its caster
//! (the registry's `costs`, ADR 0108). An aura its caster did not just cast (a zone's,
//! a reactive proc's on the unit that set it off, a jumped copy) only
//! flares on its bearer, a proc's in the registry's `procs` look. The
//! server's state drives the lasting parts each frame: a cast glow while a
//! unit casts or channels, motes while it bears an aura, a glyph in each
//! ground area (and in a timed cast's circle at its ground point while it
//! runs: Brimwater), a trail while a unit is moved, and the registry's
//! `tempo.beat` motes under a fighter while its beat is open (ADR 0108:
//! the Tidesinger's Call and Response). Every effect list has a
//! fixed capacity from the registry's limits (the oldest goes first), and
//! all of it is written into one additive, unlit mesh rebuilt in reused
//! buffers: no entity or allocation churn, no lights, one draw. (The
//! second generation, `fx`, has a few lights and a second mesh of its own.)
//!
//! A look may also sweep a weapon's arc around its caster, tint itself
//! apart from its school and ask the caster's character for a clip
//! (ADR 0127); a class's weapon swings draw their own look the same way,
//! and so do a summoned unit's (its claw), with a burst as it rises and
//! motes marking its body while it stands (the registry's `units`); a
//! companion's order shows as a sign above it to everyone, and to its
//! owner also as motes on the unit the order marks and a burst as each
//! order is given (ADR 0111). An instant zone spell that neither hits nor
//! heals itself gestures on its zone's first pulse; each later pulse
//! bursts like a pulse over time, with no flash or gesture from its caster.
//!
//! Hiding (ADR 0109, 0112): nothing is drawn for a unit this player must
//! not see. The server already drops events naming a hidden unit; here a
//! projectile and a beam also need their caster shown (both ways, for one
//! that returns), an impact its unit, and a cast glow, swing, aura or trail
//! its unit. A ground glyph follows its area's ring: everyone sees a ground
//! area where it was placed, a hidden owner's included (ADR 0112). So do
//! ground anchors (ADR 0117): an anchor's look's motes about it, and a
//! flaring anchor's spell glyph round it (the Riftcaller's Tears).
pub(crate) mod blades;
mod edges;
pub(crate) mod flames;
pub(crate) mod fx;
pub(crate) mod fx_data;
mod geometry;
pub(crate) mod glows;
pub(crate) mod palms;
pub(crate) mod registry;
pub(crate) mod skin;
#[cfg(test)]
mod tests;
pub(crate) mod visual_files;
pub(crate) mod weapon_tint;

use arena_sim::{
    arena::{Despawn, Interrupter, Position, Source},
    auras::AuraEffect,
    classes::Class,
    spells::{SpellId, SpellType, SummonId},
    summons::Order,
    zones::Phase,
};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::PrimitiveTopology,
    prelude::*,
};

use crate::{
    FighterVisual, Practice,
    arena_scene::ground::{self, Ground},
    character_animation::Controller,
    lightning, world,
};
use fx::{Ctx, Fx, Run};
use fx_data::At;
use geometry::Geometry;
use registry::{Body, ClipName, Limits, Look, Registry};

/// The age (s) a burst may have on the frame its projectile arrives.
const LANDED: f32 = 0.02;

/// Points a movement trail keeps (one sampled per few centimetres moved).
const TRAIL_POINTS: usize = 16;
/// A trail samples a new point once its unit has moved this far (m).
const TRAIL_STEP: f32 = 0.12;
/// Shortest projectile flight (s), so a point-blank one still shows.
const MIN_FLIGHT: f32 = 0.04;
/// How far ground glyphs sit above the floor: over the ground areas'
/// decals (ADR 0102), under the reticle.
const GLYPH_LIFT: f32 = 0.018;
/// A diamond's width against its length.
const DIAMOND_ASPECT: f32 = 0.38;
/// Points along a swing's arc.
const ARC_POINTS: usize = 12;
/// Share of a swing's life its leading edge takes to cross the arc.
const SWING_SWEEP: f32 = 0.45;

/// Whose look an effect draws: a spell's, a class's weapon swings', or a
/// summoned unit's own (its swings or its rising).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Of {
    Spell(SpellId),
    Weapon(Class),
    Claw(SummonId),
    Rise(SummonId),
    /// An aura a spell's proc laid on the unit that set it off, in the
    /// registry's `procs` look for it (Contaminated).
    Proc(SpellId),
    /// A caster paying a spell's health cost, in the registry's
    /// `costs.health` look (ADR 0108: the Bloodbinder's Lifeprice).
    HealthCost,
    /// A companion's order as its owner gives it (ADR 0111: the Rootbound
    /// Hound's Guard, Harry and Heel), in its unit's look for that order.
    Order(SummonId, Cue),
}

/// Which order of a companion a look marks (the registry's `units`
/// `guard`, `harry` and `heel`, on the unit the order marks, and
/// `guard_sign` and `harry_sign`, above the companion).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cue {
    Guard,
    Harry,
    Heel,
    GuardSign,
    HarrySign,
}

impl Registry {
    /// The look `of` draws (a class without a swing look, or a unit
    /// without the look, draws nothing).
    pub(crate) fn look_of(&self, of: Of) -> Option<&Look> {
        match of {
            Of::Spell(spell) => Some(self.look(spell)),
            Of::Weapon(class) => self.swing(class),
            Of::Claw(kind) => self.unit(kind).and_then(|unit| unit.swing.as_ref()),
            Of::Rise(kind) => self.unit(kind).and_then(|unit| unit.rise.as_ref()),
            Of::Proc(spell) => self.proc_look(spell),
            Of::HealthCost => self.health_cost(),
            Of::Order(kind, cue) => self.unit(kind).and_then(|unit| match cue {
                Cue::Guard => unit.guard.as_ref(),
                Cue::Harry => unit.harry.as_ref(),
                Cue::Heel => unit.heel.as_ref(),
                Cue::GuardSign => unit.guard_sign.as_ref(),
                Cue::HarrySign => unit.harry_sign.as_ref(),
            }),
        }
    }
}

/// A projectile in flight from `actor` to `target`; its impact waits for
/// it. One whose look `returns` flies back to `actor` afterwards (`back`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Projectile {
    pub actor: usize,
    pub target: usize,
    pub spell: SpellId,
    seed: u32,
    age: f32,
    /// Seconds to arrive, measured on the first frame it is drawn.
    flight: Option<f32>,
    /// On its way back from `target` to `actor`'s hand.
    pub back: bool,
    /// Nothing came of it (a purge with nothing to take): it flies, and
    /// arrives without its impact.
    empty: bool,
    /// Where it left its caster's palm (`from = "palm"`), right, up and
    /// forward of the caster's feet: taken on its first frame.
    palm: Option<[f32; 3]>,
}

impl Projectile {
    /// Its seed, and how far along it is (0 to 1), for its sound.
    pub(crate) fn flight(&self) -> (u32, f32) {
        let along = self.flight.map_or(0.0, |flight| self.age / flight);
        (self.seed, along.clamp(0.0, 1.0))
    }
}

/// A burst on `unit`, following it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Impact {
    pub unit: usize,
    pub of: Of,
    /// Of the part's size: 1 for a direct blow, less for a pulse.
    pub scale: f32,
    /// Who struck it, for a blow from another unit the viewer was shown:
    /// where the blow came from ([`Began::line`]). `None` for a pulse over
    /// time, a burst of the unit's own, or a hidden caster's blow.
    pub actor: Option<usize>,
    /// Whether it is a blow landing, not a pulse over time or a burst of
    /// the unit's own: only a blow holds the characters (`hit_pause_ms`).
    direct: bool,
    seed: u32,
    age: f32,
    /// Seconds until the blade that deals it is seen on its target
    /// ([`Effects::meet_blades`]); `None` until it is asked.
    wait: Option<f32>,
    /// Where it began, taken on the first frame it is drawn.
    began: Option<Began>,
}

impl Impact {
    /// Notes a spell's direct blow or a weapon's for the sounds (ADR 0135)
    /// as it is seen to land; a pulse over time is neither.
    fn heard(&self, moments: &mut Vec<crate::audio::Moment>) {
        use crate::audio::Moment;
        let (unit, from) = (self.unit, self.actor);
        let landed = match self.of {
            Of::Spell(spell) => Moment::Landed { unit, from, spell },
            Of::Weapon(class) => Moment::Struck { unit, from, class },
            _ => return,
        };
        crate::audio::note(moments, landed);
    }
}

/// Where a one-off moment began: its unit's stand then, for emitters that
/// stay there (`pin`), and for a blow its line, from the caster's hand to
/// the struck chest, both as they were drawn at the strike.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Began {
    place: fx::Place,
    line: Option<(Vec3, Vec3)>,
}

/// A teleport's or swap's streak from where `unit` left to where it landed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Streak {
    pub unit: usize,
    pub spell: SpellId,
    pub from: Vec3,
    pub to: Vec3,
    age: f32,
}

/// The ribbon behind a unit a spell moves (a knockback, pull, charge, leap
/// or dash), sampled from where it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Trail {
    pub unit: usize,
    pub spell: SpellId,
    points: [Vec3; TRAIL_POINTS],
    len: usize,
    /// Seconds since the move ended; `None` while it lasts.
    ended: Option<f32>,
}

/// A brief glow on the hand of a unit that just released a spell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Flash {
    pub unit: usize,
    pub spell: SpellId,
    age: f32,
    /// Where it began, taken on the first frame it is drawn.
    began: Option<fx::Place>,
    /// Where its caster's palm let go, taken then too ([`Effects::let_go`]).
    palm: Option<fx::Palm>,
}

/// A weapon's arc swept around `unit`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Swing {
    pub unit: usize,
    pub of: Of,
    age: f32,
    /// Where it began, taken on the first frame it is drawn.
    began: Option<fx::Place>,
}

/// The clip a look asked `unit`'s character to play, on `tick`
/// (`character_animation` plays each tick's once).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Gesture {
    pub tick: u64,
    pub clip: ClipName,
}

/// One blow drawn this tick, so the several events of one spell landing
/// (a hit, its aura, its control) draw it once.
type Struck = (u64, usize, usize, SpellId);

/// The short effects events started, each list capped by the registry.
#[derive(Clone, Debug)]
pub(crate) struct Effects {
    limits: Limits,
    pub(crate) projectiles: Vec<Projectile>,
    pub(crate) impacts: Vec<Impact>,
    pub(crate) streaks: Vec<Streak>,
    pub(crate) trails: Vec<Trail>,
    pub(crate) flashes: Vec<Flash>,
    pub(crate) swings: Vec<Swing>,
    /// The latest clip asked of each unit's character, by actor.
    gestures: Vec<Option<Gesture>>,
    /// The tick of each actor's last weapon blow.
    swung: Vec<Option<u64>>,
    /// The blows (caster, target, spell) and flashes (caster, caster,
    /// spell) already drawn, by tick.
    struck: Vec<Struck>,
    /// Projectiles that arrived this frame, their impacts still to start.
    arrived: Vec<Impact>,
    /// Projectiles that arrived this frame and fly back, still to start.
    returning: Vec<Projectile>,
    /// This tick's swings of a summon (its owner, its target) and casts
    /// (caster, spell: a timed one completed, an instant one flashing),
    /// with their tick: a summon's blow that starts its owner's aura over
    /// draws no cast (The Hollow Host), and a cast that eats summons draws
    /// each flying to its caster.
    claws: Vec<(u64, usize, usize)>,
    completed: Vec<(u64, usize, SpellId)>,
    /// This tick's strain jumps (caster, new host, spell, ADR 0116): the
    /// copy's aura draws no cast.
    spreads: Vec<Struck>,
    /// Where each unit was last drawn, by actor: a summon eaten this tick
    /// is gone from the drawing.
    seen: Vec<Option<Vec3>>,
    /// The order each standing companion of this player last held, by
    /// actor (its kind and owner too, so a place another unit takes
    /// starts afresh), and the tick it held until: a change bursts its
    /// order's look ([`note_orders`]).
    orders: Vec<Option<(SummonId, usize, Order, u64)>>,
    /// The second-generation effects (ADR 0130): the particle pool and
    /// this frame's sprites and meshes.
    pub(crate) fx: Fx,
    /// The ground anchors drawn and their bursts (`anchor_markers.rs`).
    pub(crate) rifts: crate::anchor_markers::Rifts,
    /// The openings and endings of the lasting looks (ADR 0132).
    pub(crate) edges: edges::Edges,
    /// What was drawn since the sounds last listened (ADR 0135).
    pub(crate) moments: Vec<crate::audio::Moment>,
    /// The skins on the bodies now (ADR 0171).
    pub(crate) skins: Vec<skin::Worn>,
    /// This frame's tongues of flame off burning bodies ([`flames::follow`]).
    pub(crate) tongues: Vec<fx::Tongue>,
    /// How each unit's animation is frozen by a blow, by actor
    /// ([`Effects::holds`]).
    holds: Vec<Hold>,
    /// Each unit's blade over its last cut, by actor ([`blades::follow`]).
    blades: Vec<blades::Blade>,
    /// This frame's glowing blades that trail (ADR 0150,
    /// [`crate::weapon_glow::follow`]).
    pub(crate) glow_wakes: Vec<crate::weapon_glow::GlowWake>,
    /// Whose blows the viewer feels as their own: the player's, nobody's
    /// for a spectator.
    own: Option<usize>,
    /// The shakes asked of the view since it was last drawn: how hard, and
    /// where.
    shakes: Vec<(f32, Vec3)>,
    /// Where each unit's palm last was while it charged a cast (right, up
    /// and forward of its feet), and when (s): where its flash and a
    /// palm's projectile leave from, since the gesture that follows a
    /// completed cast moves the hand at once.
    charged: Vec<Option<([f32; 3], f32)>>,
}

/// How long after its charge was last drawn a cast still lets go where
/// that charge was (s).
const LET_GO: f32 = 0.25;

/// Where `actor`'s cast lets go of its palm, `palm` its palm now: where
/// that palm was as its charge was last drawn ([`Effects::charged`]), if
/// that was just now ([`LET_GO`]), else where it is. It stays there (on
/// the caster's body) while what it lets go plays.
fn let_go(charged: &[Option<([f32; 3], f32)>], actor: usize, palm: fx::Palm, now: f32) -> fx::Palm {
    let at = match charged.get(actor).copied().flatten() {
        Some((at, when)) if (0.0..=LET_GO).contains(&(now - when)) => at,
        _ => palm.at,
    };
    fx::Palm {
        at,
        live: false,
        ..palm
    }
}

/// A character's animation frozen for `left` seconds, in `wait` seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Hold {
    wait: f32,
    left: f32,
}

/// Shakes kept for one frame; more would add nothing to a full one.
const SHAKES: usize = 16;

impl Default for Effects {
    fn default() -> Self {
        Self::new(Registry::embedded().limits)
    }
}

/// Pushes `item`, dropping the oldest when `list` is at `cap`; the list
/// never grows past the capacity reserved for it.
fn push_capped<T>(list: &mut Vec<T>, cap: usize, item: T) {
    if list.len() >= cap {
        list.remove(0);
    }
    list.push(item);
}

/// Pushes `impact`; when `list` is at `cap`, the one furthest through its
/// own life goes (the oldest of those that tie). Dropping simply the oldest
/// would cut a scorch mark short for a spark that has all but gone out, and
/// dropping the one with least left would let marks starve new sparks.
fn push_impact(list: &mut Vec<Impact>, cap: usize, impact: Impact) {
    if list.len() >= cap {
        let registry = Registry::embedded();
        let spent = |impact: &Impact| {
            let life = registry
                .look_of(impact.of)
                .and_then(|look| look.parts.impact)
                .map_or(1, |part| part.duration_ms);
            impact.age * 1000.0 / life as f32
        };
        let mut most = (0, f32::NEG_INFINITY);
        for (i, held) in list.iter().enumerate() {
            let spent = spent(held);
            if spent > most.1 {
                most = (i, spent);
            }
        }
        list.remove(most.0);
    }
    list.push(impact);
}

impl Effects {
    /// Whether a blow holds `actor`'s animation where it is (`hit_pause_ms`
    /// of a look's impact). Its character alone: nothing it does waits.
    pub(crate) fn holds(&self, actor: usize) -> bool {
        self.holds
            .get(actor)
            .is_some_and(|hold| hold.wait <= 0.0 && hold.left > 0.0)
    }

    /// Asks the view to shake by `amount` for something `at`.
    fn shake(shakes: &mut Vec<(f32, Vec3)>, amount: f32, at: Vec3) {
        if amount > 0.0 {
            push_capped(shakes, SHAKES, (amount, at));
        }
    }

    pub(crate) fn new(limits: Limits) -> Self {
        Self {
            limits,
            projectiles: Vec::with_capacity(limits.projectiles),
            impacts: Vec::with_capacity(limits.impacts),
            streaks: Vec::with_capacity(limits.trails),
            trails: Vec::with_capacity(limits.trails),
            flashes: Vec::with_capacity(limits.flashes),
            swings: Vec::with_capacity(limits.swings),
            gestures: vec![None; crate::MAX_ACTORS],
            swung: vec![None; crate::MAX_ACTORS],
            struck: Vec::with_capacity(limits.projectiles + limits.flashes),
            arrived: Vec::with_capacity(limits.projectiles),
            returning: Vec::with_capacity(limits.projectiles),
            claws: Vec::with_capacity(crate::MAX_ACTORS),
            completed: Vec::with_capacity(crate::MAX_ACTORS),
            holds: Vec::with_capacity(crate::MAX_ACTORS),
            blades: Vec::with_capacity(crate::MAX_ACTORS),
            glow_wakes: Vec::with_capacity(crate::weapon_glow::TRAILS),
            own: Some(0),
            shakes: Vec::with_capacity(SHAKES),
            spreads: Vec::with_capacity(crate::MAX_ACTORS),
            seen: vec![None; crate::MAX_ACTORS],
            orders: vec![None; crate::MAX_ACTORS],
            charged: vec![None; crate::MAX_ACTORS],
            fx: Fx::new(limits.particles, limits.fx_sprites, limits.fx_meshes),
            rifts: Default::default(),
            edges: edges::Edges::new(limits.impacts),
            skins: Vec::new(),
            tongues: Vec::new(),
            moments: Vec::new(),
        }
    }

    /// Notes a swing of `owner`'s summon at `target` on `tick`; older
    /// ticks' are forgotten.
    fn note_claw(&mut self, tick: u64, owner: usize, target: usize) {
        self.claws.retain(|seen| seen.0 == tick);
        if !self.claws.contains(&(tick, owner, target)) {
            push_capped(&mut self.claws, crate::MAX_ACTORS, (tick, owner, target));
        }
    }

    /// Notes `actor`'s cast of `spell` on `tick`; older ticks' are
    /// forgotten.
    fn note_completed(&mut self, tick: u64, actor: usize, spell: SpellId) {
        self.completed.retain(|seen| seen.0 == tick);
        if !self.completed.contains(&(tick, actor, spell)) {
            push_capped(&mut self.completed, crate::MAX_ACTORS, (tick, actor, spell));
            let released = crate::audio::Moment::Released { actor, spell };
            crate::audio::note(&mut self.moments, released);
        }
    }

    /// Notes a jump of `actor`'s strain `spell` to `to` on `tick`; older
    /// ticks' are forgotten.
    fn note_spread(&mut self, key: Struck) {
        self.spreads.retain(|seen| seen.0 == key.0);
        if !self.spreads.contains(&key) {
            push_capped(&mut self.spreads, crate::MAX_ACTORS, key);
        }
    }

    /// Whether a summon of `owner` struck `target` on `tick`.
    fn clawed(&self, tick: u64, owner: usize, target: usize) -> bool {
        self.claws.contains(&(tick, owner, target))
    }

    /// Whether `key` is new this tick, remembering it; older ticks' keys
    /// are forgotten.
    fn first(&mut self, key: Struck) -> bool {
        self.struck.retain(|seen| seen.0 == key.0);
        if self.struck.contains(&key) {
            return false;
        }
        let cap = self.limits.projectiles + self.limits.flashes;
        push_capped(&mut self.struck, cap, key);
        true
    }

    /// Whether a spell of the same blow whose look covers this one's
    /// ([`Look::covers`]) struck this tick.
    fn covered(&self, (tick, actor, target, spell): Struck) -> bool {
        let registry = Registry::embedded();
        self.struck.iter().any(|&(at, by, on, with)| {
            (at, by, on) == (tick, actor, target)
                && registry.look(with).covers(registry.look(spell))
        })
    }

    /// `dt` on, the blows of spells wait for the blades that deal them: a
    /// swing asked for by its blow starts a moment before its blade is on
    /// the target ([`blades::Blade::until`]), and what the blow does is not
    /// seen before it lands.
    fn meet_blades(&mut self, dt: f32) {
        let blades = &self.blades;
        for impact in &mut self.impacts {
            impact.wait = Some(match impact.wait {
                Some(wait) => (wait - dt).max(0.0),
                None if impact.direct && matches!(impact.of, Of::Spell(_)) => impact
                    .actor
                    .and_then(|actor| blades.get(actor))
                    .map_or(0.0, |blade| blade.until),
                None => 0.0,
            });
        }
    }

    /// Whether what lays `caster`'s `spell` on `unit` has yet to be seen to
    /// arrive, a flight or a blade, and `unit` did not bear it before: its
    /// aura is not drawn until then.
    fn unlanded(&self, caster: usize, unit: usize, spell: SpellId) -> bool {
        let coming = self.impacts.iter().any(|impact| {
            impact.wait.is_some_and(|wait| wait > 0.0)
                && (impact.unit, impact.actor, impact.of) == (unit, Some(caster), Of::Spell(spell))
        }) || self.projectiles.iter().any(|shot| {
            !shot.back
                && !shot.empty
                && (shot.target, shot.actor, shot.spell) == (unit, caster, spell)
        });
        coming && !self.edges.bore(unit, spell)
    }

    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.projectiles.is_empty()
            && self.impacts.is_empty()
            && self.streaks.is_empty()
            && self.trails.is_empty()
            && self.flashes.is_empty()
            && self.swings.is_empty()
    }

    /// The clip last asked of `actor`'s character, and on which tick.
    pub(crate) fn gesture(&self, actor: usize) -> Option<Gesture> {
        self.gestures.get(actor).copied().flatten()
    }

    /// The tick of `actor`'s last weapon blow that was seen.
    pub(crate) fn swung(&self, actor: usize) -> Option<u64> {
        self.swung.get(actor).copied().flatten()
    }

    /// Forgets everything of `actor`: someone else now holds that slot.
    pub(crate) fn forget(&mut self, actor: usize) {
        self.projectiles
            .retain(|shot| shot.actor != actor && shot.target != actor);
        self.impacts.retain(|impact| impact.unit != actor);
        self.streaks.retain(|streak| streak.unit != actor);
        self.trails.retain(|trail| trail.unit != actor);
        self.flashes.retain(|flash| flash.unit != actor);
        self.swings.retain(|swing| swing.unit != actor);
        self.fx.forget(actor);
        self.edges.forget(actor);
        self.skins.retain(|worn| !worn.on(actor));
        if let Some(clip) = self.gestures.get_mut(actor) {
            *clip = None;
        }
        if let Some(tick) = self.swung.get_mut(actor) {
            *tick = None;
        }
        if let Some(order) = self.orders.get_mut(actor) {
            *order = None;
        }
        if let Some(seen) = self.seen.get_mut(actor) {
            *seen = None;
        }
        if let Some(charged) = self.charged.get_mut(actor) {
            *charged = None;
        }
        if let Some(hold) = self.holds.get_mut(actor) {
            *hold = Hold::default();
        }
        if let Some(blade) = self.blades.get_mut(actor) {
            *blade = blades::Blade::default();
        }
    }

    pub(crate) fn ask(&mut self, actor: usize, tick: u64, clip: ClipName) {
        if let Some(slot) = self.gestures.get_mut(actor) {
            *slot = Some(Gesture { tick, clip });
        }
    }

    fn swing(&mut self, unit: usize, of: Of) {
        push_capped(
            &mut self.swings,
            self.limits.swings,
            Swing {
                unit,
                of,
                age: 0.0,
                began: None,
            },
        );
    }

    fn impact(&mut self, unit: usize, of: Of, scale: f32, seed: u32) {
        self.burst(Impact {
            unit,
            of,
            scale,
            actor: None,
            direct: false,
            seed,
            age: 0.0,
            wait: None,
            began: None,
        });
    }

    /// A direct blow of `actor`'s on `unit`: an impact that knows where it
    /// came from. `actor` is `None` when the viewer is not shown the
    /// caster: nothing drawn may say where a hidden one stands (ADR 0112).
    fn blow(&mut self, actor: Option<usize>, unit: usize, of: Of, seed: u32) {
        let impact = Impact {
            unit,
            of,
            scale: 1.0,
            actor: actor.filter(|&actor| actor != unit),
            direct: true,
            seed,
            age: 0.0,
            wait: None,
            began: None,
        };
        impact.heard(&mut self.moments);
        self.burst(impact);
    }

    fn burst(&mut self, impact: Impact) {
        push_impact(&mut self.impacts, self.limits.impacts, impact);
    }
}

/// What a hit or heal from `source` on `target` draws (ADR 0122): the
/// caster's flash for an instant spell, the lightning beam, then the blow
/// ([`strike`]); a pulse over time only its smaller impact, when the look
/// asks; a weapon swing its class's swing look ([`weapon_blow`]). The
/// world draws nothing here.
pub(crate) fn on_blow(practice: &mut Practice, actor: usize, target: usize, source: Source) {
    if source == Source::AutoAttack {
        weapon_blow(practice, actor, Some(target));
        return;
    }
    let Some(spell) = source.spell() else {
        return;
    };
    let look = Registry::embedded().look(spell);
    // A pulse of a lasting zone (Pack Oath, Crimson Font, Ashfall Breach,
    // Fume Flask: an instant spell whose own effects neither hit nor heal,
    // so no `CastCompleted` shows it) is its cast's only gesture on its
    // first pulse; every later one bursts like a pulse over time, with no
    // flash or gesture from its caster each second.
    let later_pulse = zone_pulse(spell) && !first_pulse(practice, actor, spell);
    if matches!(source, Source::Periodic(_)) || later_pulse {
        if let Some(impact) = look.parts.impact
            && impact.periodic > 0.0
            && practice.shows(target)
        {
            let seed = seed(practice.arena.tick(), actor, target, spell);
            practice
                .vfx
                .impact(target, Of::Spell(spell), impact.periodic, seed);
            // Each fall of a zone is a blow to the ear; damage over time
            // is not.
            if later_pulse {
                let landed = crate::audio::Moment::Landed {
                    unit: target,
                    from: practice.shows(actor).then_some(actor),
                    spell,
                };
                crate::audio::note(&mut practice.vfx.moments, landed);
            }
        }
        return;
    }
    flash(practice, actor, spell);
    if look.parts.beam.is_some()
        && actor != target
        && practice.shows(actor)
        && practice.shows(target)
    {
        let tick = practice.arena.tick();
        practice.push_zap(lightning::Zap::new(actor, target, tick));
    }
    strike(practice, actor, target, spell);
}

/// What a harmful blow from `source` does to the skin its target burns in
/// (Slagskin flares): as it lands, so after any projectile of its look.
pub(crate) fn on_struck(practice: &mut Practice, actor: usize, target: usize, source: Source) {
    let flies = source
        .spell()
        .and_then(|spell| Registry::embedded().look(spell).parts.projectile)
        .map(|shot| (shot.speed, shot.max_flight_ms as f32 / 1000.0));
    skin::struck(practice, actor, target, flies);
}

/// Whether a direct blow of `spell` can only be a pulse of its lasting
/// zone: its zone's rules hit or heal and its own effects do neither.
fn zone_pulse(spell: SpellId) -> bool {
    use arena_sim::spells::SpellEffect;
    let blow = |effect: &SpellEffect| {
        matches!(
            effect,
            SpellEffect::Damage { .. } | SpellEffect::Heal { .. }
        )
    };
    let def = spell.spell();
    def.zone_rules().flat_map(|rule| &rule.effects).any(&blow)
        && !def.effects.iter().any(|effect| match effect {
            SpellEffect::Conditional {
                effects, otherwise, ..
            } => effects.iter().chain(otherwise).any(&blow),
            other => blow(other),
        })
}

/// Whether a pulse of `actor`'s zone of `spell` comes within its first
/// interval (its first `Tick`, or an `Enter` before it): the zone the arena
/// holds now has run no longer than that, or, gone already, never could.
fn first_pulse(practice: &Practice, actor: usize, spell: SpellId) -> bool {
    let Some(zone) = spell
        .spell()
        .area
        .as_ref()
        .and_then(|area| area.zone.as_ref())
    else {
        return false;
    };
    let interval = zone.interval_ticks.max(1);
    let mut held = practice
        .arena
        .fighters()
        .get(actor)
        .into_iter()
        .flat_map(|fighter| &fighter.areas)
        .filter(|area| area.spell == spell && area.stage == arena_sim::zones::Stage::Zone)
        .peekable();
    if held.peek().is_none() {
        return zone.duration_ticks <= interval;
    }
    held.any(|area| zone.duration_ticks.saturating_sub(area.remaining_ticks) <= interval)
}

/// What an aura or a control `actor`'s `spell` laid on `target` draws
/// (`AuraApplied`, `AuraRefreshed`, `ControlApplied`): so a spell that
/// neither damages nor heals (a control, a buff, a curse) still shows. The
/// caster's flash for an instant spell, then the blow on another unit; a
/// passive ability's aura draws nothing unless it names a look of its own.
/// An aura its caster did not cast just now ([`uncast`]: a zone's, a
/// reactive proc's, a strain's jumped copy) only flares on its bearer.
/// `effect` is the aura's effect number (`None` for a control: its aura's
/// own event says).
pub(crate) fn on_applied(
    practice: &mut Practice,
    actor: usize,
    target: usize,
    spell: SpellId,
    effect: Option<u8>,
) {
    if unnamed_passive(Registry::embedded(), spell) {
        return;
    }
    if let Some(of) = uncast(practice, actor, target, spell, effect) {
        flare(practice, actor, target, spell, of);
        return;
    }
    if practice
        .vfx
        .covered((practice.arena.tick(), actor, target, spell))
    {
        return;
    }
    flash(practice, actor, spell);
    if actor != target {
        strike(practice, actor, target, spell);
    }
}

/// Whether `spell` purges: its `Dispelled` then draws it as an aura laid
/// does ([`on_applied`], once a tick), or a spell that does nothing else
/// (Pare Away) would never show.
pub(crate) fn purges(spell: SpellId) -> bool {
    let purge = |e: &&arena_sim::spells::SpellEffect| {
        matches!(e, arena_sim::spells::SpellEffect::Purge { .. })
    };
    spell.spell().leaves().iter().any(purge)
}

/// Whether `spell` cleanses by moving what it takes onto its caster
/// (Shoulder the Wound): its `Dispelled` draws it on the friend it took
/// from, as a purge's does, and what it moved draws no cast.
pub(crate) fn transfers(spell: SpellId) -> bool {
    spell.spell().leaves().iter().any(|effect| {
        matches!(
            effect,
            arena_sim::spells::SpellEffect::Cleanse { rule, .. } if rule.transfer_percent.is_some()
        )
    })
}

/// What `actor`'s `spell` taking `aura_caster`'s `aura` off `target` draws
/// (`Dispelled`): a purge or a cleanse that moves harm draws as an aura
/// laid on `target` ([`on_applied`]); what a cleanse moves onto its caster
/// is noted first, so the moved aura's own landing (an `AuraApplied` of
/// its first caster) only flares on its new bearer and draws no cast by
/// the enemy who first laid it.
pub(crate) fn on_dispelled(
    practice: &mut Practice,
    (actor, target): (usize, usize),
    spell: SpellId,
    (aura_caster, aura): (usize, SpellId),
) {
    let moves = transfers(spell);
    if moves {
        let tick = practice.arena.tick();
        practice.vfx.note_spread((tick, aura_caster, actor, aura));
    }
    if moves || purges(spell) {
        on_applied(practice, actor, target, spell, None);
    }
}

/// What an aura started over draws (`AuraRefreshed`): as one laid
/// ([`on_applied`]), except one that a swing of its caster's summon
/// started over this tick (The Hollow Host's claw on Hollow Brand): that
/// only flares on its bearer at its look's `periodic` scale, once a tick.
/// The claw draws its own look; its owner neither flashes nor gestures
/// for each claw. (A recast of the same aura on that unit in a tick one of
/// its claws lands draws so too: the brand needs no recast while Ghouls
/// claw.)
pub(crate) fn on_refreshed(
    practice: &mut Practice,
    actor: usize,
    target: usize,
    spell: SpellId,
    effect: Option<u8>,
) {
    let tick = practice.arena.tick();
    if !practice.vfx.clawed(tick, actor, target) {
        on_applied(practice, actor, target, spell, effect);
        return;
    }
    let look = Registry::embedded().look(spell);
    if let Some(impact) = look.parts.impact
        && impact.periodic > 0.0
        && practice.shows(target)
        && practice.vfx.first((tick, actor, target, spell))
    {
        let seed = seed(tick, actor, target, spell);
        practice
            .vfx
            .impact(target, Of::Spell(spell), impact.periodic, seed);
    }
}

/// Whether `actor`'s aura of `spell` on `target` came without a cast of
/// it this moment, and what its flare then draws (ADR 0127): a copy of a
/// strain that jumped this tick (Catching Fever, ADR 0116), one a zone
/// lays (Censer Vault's smoke, or an aura of another ability a zone of
/// the caster's lays, Fume Flask's Sallow Fever: a direct cast of that
/// ability bursts with its own blow first), each in the spell's look; or
/// one a proc lays on the unit that set it off (Quarantine Shroud's
/// Contaminated), in the registry's `procs` look for it when there is one.
fn uncast(
    practice: &Practice,
    actor: usize,
    target: usize,
    spell: SpellId,
    effect: Option<u8>,
) -> Option<Of> {
    let tick = practice.arena.tick();
    if practice.vfx.spreads.contains(&(tick, actor, target, spell)) {
        return Some(Of::Spell(spell));
    }
    let def = spell.spell();
    if let Some(effect) = effect
        && let Some(leaf) = def.leaves().get(usize::from(effect)).copied()
    {
        let laid_by_zone = def
            .zone_rules()
            .flat_map(|rule| &rule.effects)
            .any(|e| std::ptr::eq(e, leaf));
        if laid_by_zone {
            return Some(Of::Spell(spell));
        }
        if laid_by_proc(spell, effect) {
            return Some(match Registry::embedded().proc_look(spell) {
                Some(_) => Of::Proc(spell),
                None => Of::Spell(spell),
            });
        }
    }
    let zone_lays = practice
        .arena
        .fighters()
        .get(actor)
        .is_some_and(|fighter| {
            fighter.areas.iter().any(|area| {
                area.stage == arena_sim::zones::Stage::Zone
                    && area.spell != spell
                    && area.spell.spell().zone_rules().any(|rule| {
                        rule.effects.iter().any(|e| {
                            matches!(e, arena_sim::spells::SpellEffect::ApplyAura { spell: of, .. } if *of == spell)
                        })
                    })
            })
        });
    zone_lays.then_some(Of::Spell(spell))
}

/// Whether effect number `effect` of `spell` is one its proc lays on the
/// unit that set it off (`to = "Other"`, ADR 0114: Contaminated).
fn laid_by_proc(spell: SpellId, effect: u8) -> bool {
    let def = spell.spell();
    let Some(leaf) = def.leaves().get(usize::from(effect)).copied() else {
        return false;
    };
    def.effects.iter().any(|e| match e {
        arena_sim::spells::SpellEffect::Proc { rule, .. } => {
            rule.to == arena_sim::data::ProcRecipient::Other
                && rule.effects.iter().any(|e| std::ptr::eq(e, leaf))
        }
        _ => false,
    })
}

/// The look an aura's motes draw: its spell's, or for one its proc laid
/// on the unit that set it off, the registry's `procs` look when there is
/// one (Contaminated, apart from the Shroud on the ally).
fn aura_look(registry: &Registry, spell: SpellId, effect: u8) -> (&Look, bool) {
    match registry.proc_look(spell) {
        Some(look) if laid_by_proc(spell, effect) => (look, true),
        _ => (registry.look(spell), false),
    }
}

/// An aura laid without a cast ([`uncast`]): a burst on its bearer at its
/// look's `periodic` scale (a proc's own look at full scale), once a tick;
/// no flash, no clip, nothing flying.
fn flare(practice: &mut Practice, actor: usize, target: usize, spell: SpellId, of: Of) {
    if !practice.shows(target) {
        return;
    }
    let Some(look) = Registry::embedded().look_of(of) else {
        return;
    };
    let Some(impact) = look.parts.impact else {
        return;
    };
    let scale = match of {
        Of::Proc(_) => 1.0,
        _ => impact.periodic,
    };
    let tick = practice.arena.tick();
    if scale <= 0.0 || !practice.vfx.first((tick, actor, target, spell)) {
        return;
    }
    let seed = seed(tick, actor, target, spell);
    practice.vfx.impact(target, of, scale, seed);
}

/// What a strain's jump draws (`Spread`, ADR 0116, ADR 0127: Catching
/// Fever): a thread of the strain's `trail` from the carrier `from` to the
/// new host `to`, when the viewer sees both; the copy's aura that follows
/// then draws no cast ([`uncast`]).
pub(crate) fn on_spread(
    practice: &mut Practice,
    actor: usize,
    (from, to): (usize, usize),
    spell: SpellId,
) {
    let tick = practice.arena.tick();
    practice.vfx.note_spread((tick, actor, to, spell));
    if !practice.shows(from) || !practice.shows(to) {
        return;
    }
    if Registry::embedded().look(spell).parts.trail.is_none() {
        return;
    }
    let fighters = practice.arena.fighters();
    let at = |unit: usize| {
        practice
            .vfx
            .seen
            .get(unit)
            .copied()
            .flatten()
            .or_else(|| fighters.get(unit).map(|fighter| world(fighter.position)))
    };
    let (Some(start), Some(end)) = (at(from), at(to)) else {
        return;
    };
    let limit = practice.vfx.limits.trails;
    push_capped(
        &mut practice.vfx.streaks,
        limit,
        Streak {
            unit: to,
            spell,
            from: start,
            to: end,
            age: 0.0,
        },
    );
}

/// A passive ability drawing only its school's default: its auras and
/// procs draw nothing (a passive's state is no event to show). One that
/// names a look of its own draws it like any ability (ADR 0127, the
/// Sunwarden's Sun Tithe and White Heat).
fn unnamed_passive(registry: &Registry, spell: SpellId) -> bool {
    spell.spell().spell_type == SpellType::Passive && registry.look(spell).fallback
}

/// What an interrupt draws: the interrupter's flash and its blow on the
/// unit whose cast it stopped.
pub(crate) fn on_interrupt(practice: &mut Practice, by: Interrupter, target: usize) {
    flash(practice, by.actor, by.spell);
    if by.actor != target {
        strike(practice, by.actor, target, by.spell);
    }
}

/// What a completed cast draws: the flash of an instant one (one that
/// reaches nobody included; [`lands_later`] ones flash as they land), or of a timed one whose look names one
/// (`cast.flash`, ADR 0132), its glow having just ended. Noted for the
/// tick, so the summons it eats draw as its own. A cast paid in health
/// also bursts the registry's `costs.health` look on its caster (ADR
/// 0108: a small bleed as the Bloodbinder pays), once a tick per spell;
/// none when an aura moved the cost to a resource (Blood Tithe).
///
/// A purge of an enemy flies at `target` whether or not it finds anything
/// to take; and a teleport or swap of a hub's practice post, which nothing
/// moves (ADR 0075), opens and shuts its cuts as on anyone.
pub(crate) fn on_completed(
    practice: &mut Practice,
    actor: usize,
    target: Option<usize>,
    spell: SpellId,
) {
    paid_in_health(practice, actor, spell);
    if lands_later(spell) {
        return;
    }
    let tick = practice.arena.tick();
    practice.vfx.note_completed(tick, actor, spell);
    flash(practice, actor, spell);
    if let Some(target) = target.filter(|&target| target != actor) {
        if (purges(spell) || transfers(spell)) && practice.shows(actor) {
            throw(practice, actor, target, spell, true);
        }
        through_post(practice, actor, target, spell);
    }
    loose(practice, actor, spell);
    release(practice, actor, spell);
}

/// Whether an instant `spell` acts after its cast, from the ground or its
/// anchors (a delayed area, a lasting zone): those draw it, and its
/// caster's flash comes with its first blow ([`on_blow`]).
fn lands_later(spell: SpellId) -> bool {
    let def = spell.spell();
    let later = |area: &arena_sim::area::Area| area.delay_ticks > 0 || area.zone.is_some();
    def.cast_ticks == 0 && def.area.as_ref().is_some_and(later)
}

/// The cuts of `actor`'s teleport or swap of `target`, a practice post that
/// stays where it stands: no `Displaced` tells of it.
fn through_post(practice: &mut Practice, actor: usize, target: usize, spell: SpellId) {
    use arena_sim::anchors::{self, AnchorFrom};
    use arena_sim::spells::SpellEffect;
    let arena = &practice.arena;
    let post = arena.slots().get(target);
    if !post.is_some_and(|slot| slot.occupant.is_post()) || !practice.shows(actor) {
        return;
    }
    let (Some(by), Some(unit)) = (arena.fighters().get(actor), arena.fighters().get(target)) else {
        return;
    };
    let (mine, its) = (by.position, unit.position);
    let moves = |found: fn(&SpellEffect) -> bool| spell.spell().leaves().iter().any(|e| found(e));
    if moves(|effect| matches!(effect, SpellEffect::Swap { .. })) {
        on_displaced(practice, Some(actor), target, spell, true, (its, mine));
        on_displaced(practice, Some(actor), actor, spell, true, (mine, its));
    } else if moves(|effect| matches!(effect, SpellEffect::TeleportTarget { .. })) {
        // To its caster's anchor, still open as nothing went through it.
        let to = spell.spell().anchor.and_then(|used| {
            let from = match used.from {
                AnchorFrom::Caster => mine,
                AnchorFrom::Target => its,
            };
            let found = anchors::find(&by.anchors, &used, from, &[]);
            found.first().map(|&at| by.anchors[at].centre)
        });
        if let Some(to) = to {
            on_displaced(practice, Some(actor), target, spell, true, (its, to));
        }
    }
}

/// A timed cast of a shown unit leaves its hand: the flash its look names,
/// and the shake.
fn loose(practice: &mut Practice, actor: usize, spell: SpellId) {
    if spell.spell().cast_ticks == 0 || !practice.shows(actor) {
        return;
    }
    released(practice, actor, spell);
    let moments = &Registry::embedded().look(spell).fx;
    if moments.as_ref().is_some_and(|moments| moments.looses) {
        push_flash(practice, actor, spell);
    }
}

/// Starts the flash of `spell` at `actor`'s hand.
fn push_flash(practice: &mut Practice, actor: usize, spell: SpellId) {
    let limit = practice.vfx.limits.flashes;
    let flash = Flash {
        unit: actor,
        spell,
        age: 0.0,
        began: None,
        palm: None,
    };
    push_capped(&mut practice.vfx.flashes, limit, flash);
}

/// A timed cast completing strikes: its caster's character plays the
/// release of the performance the look names, if any (ADR 0134).
fn release(practice: &mut Practice, actor: usize, spell: SpellId) {
    let clip = Registry::embedded().look(spell).parts.clip;
    if let Some(clip) = clip.filter(|clip| crate::spell_clips::named(*clip).is_some())
        && spell.spell().cast_ticks > 0
        && practice.shows(actor)
    {
        let tick = practice.arena.tick();
        practice.vfx.ask(actor, tick, clip);
    }
}

/// The burst of a health cost on `actor` as its cast of `spell` completes,
/// when it paid one (its definition as it casts it: an aura paying the
/// cost in a resource leaves none) and the viewer sees it. The waiver is
/// read from the caster's auras as the event arrives (no event carries
/// what a cast paid): a cast completing on the tick Blood Tithe lands
/// or fades, or a snapshot a tick off its event online, may show or miss
/// the bleed (a known cosmetic edge, UI-REVIEW.md).
fn paid_in_health(practice: &mut Practice, actor: usize, spell: SpellId) {
    let Some(look) = Registry::embedded().health_cost() else {
        return;
    };
    if look.parts.impact.is_none() || !practice.shows(actor) {
        return;
    }
    let paid = practice
        .arena
        .fighters()
        .get(actor)
        .is_some_and(|fighter| fighter.health > 0 && fighter.spell(spell).health_cost > 0);
    if !paid {
        return;
    }
    // Keyed apart from the blows and the flash (no unit has these
    // indices).
    let tick = practice.arena.tick();
    if !practice.vfx.first((tick, actor, usize::MAX - 1, spell)) {
        return;
    }
    let seed = hash(
        tick as u32,
        (actor as u32) ^ 0x5b_0000 ^ ((spell.index() as u32) << 8),
    );
    practice.vfx.impact(actor, Of::HealthCost, 1.0, seed);
}

/// What a link moving health draws (`Transferred`, ADR 0113, 0127): a
/// pulse along the link from the unit `from` to `to` in the link
/// ability's `trail`, once a tick per pair: a share of a blow (Kinbond's,
/// Communion of Blood's split) from the struck unit to the one that takes
/// the share, a heal's echo or a bond's overheal from the unit healed to
/// the one that gains it, Exchanged Hearts' swap from the unit that lost
/// health to the one that gained it; when the viewer sees both ends. A transfer without a
/// link ability, or one whose look has no trail, draws nothing.
pub(crate) fn on_transferred(
    practice: &mut Practice,
    (from, to): (usize, usize),
    link: Option<SpellId>,
) {
    let Some(spell) = link else {
        return;
    };
    if from == to || !practice.shows(from) || !practice.shows(to) {
        return;
    }
    if Registry::embedded().look(spell).parts.trail.is_none() {
        return;
    }
    // Keyed apart from the blows (whose caster is never this index).
    let tick = practice.arena.tick();
    if !practice.vfx.first((tick, usize::MAX - 2 - from, to, spell)) {
        return;
    }
    let fighters = practice.arena.fighters();
    let at = |unit: usize| {
        practice
            .vfx
            .seen
            .get(unit)
            .copied()
            .flatten()
            .or_else(|| fighters.get(unit).map(|fighter| world(fighter.position)))
    };
    let (Some(start), Some(end)) = (at(from), at(to)) else {
        return;
    };
    let limit = practice.vfx.limits.trails;
    push_capped(
        &mut practice.vfx.streaks,
        limit,
        Streak {
            unit: to,
            spell,
            from: start,
            to: end,
            age: 0.0,
        },
    );
}

/// `actor`'s `spell` opened an anchor (ADR 0117): an instant one's gesture
/// and flash, which nothing else tells of (Score the Air). The anchor
/// itself is drawn from the state (`anchor_markers.rs`).
pub(crate) fn on_opened(practice: &mut Practice, actor: usize, spell: SpellId) {
    flash(practice, actor, spell);
}

/// What a unit rising draws (`Summoned`, ADR 0110): its kind's rising
/// burst on it, when the viewer sees it.
pub(crate) fn on_summoned(practice: &mut Practice, unit: usize) {
    let Some(kind) = practice
        .arena
        .fighters()
        .get(unit)
        .and_then(|fighter| fighter.unit)
        .map(|summon| summon.kind)
    else {
        return;
    };
    if Registry::embedded().look_of(Of::Rise(kind)).is_none() || !practice.shows(unit) {
        return;
    }
    let tick = practice.arena.tick();
    let seed = hash(tick as u32, (unit as u32) ^ 0xa5_0000);
    practice.vfx.impact(unit, Of::Rise(kind), 1.0, seed);
}

/// What a unit gone without being killed draws (`Despawned`, ADR 0110):
/// one its owner's cast ate this tick (Ossuary Mantle) streaks from where
/// it was last drawn to its owner along that cast's trail, when the viewer
/// sees the owner. Any other end (expired, replaced, its owner fallen, or
/// spent by an area, Carrion Bloom's burst) draws nothing of its own.
pub(crate) fn on_despawned(practice: &mut Practice, unit: usize, why: Despawn) {
    if why != Despawn::Consumed {
        return;
    }
    let fighters = practice.arena.fighters();
    let Some(owner) = fighters
        .get(unit)
        .and_then(|fighter| fighter.unit)
        .map(|summon| summon.owner)
    else {
        return;
    };
    if !practice.shows(owner) {
        return;
    }
    let tick = practice.arena.tick();
    let data = arena_sim::data::CombatData::embedded();
    let eater = practice
        .vfx
        .completed
        .iter()
        .filter(|&&(at, actor, _)| at == tick && actor == owner)
        .map(|&(_, _, spell)| spell)
        .find(|&spell| {
            data.ability(spell)
                .summons
                .as_ref()
                .is_some_and(|summons| summons.consume > 0 || summons.consume_all)
        });
    let Some(spell) = eater else {
        return;
    };
    if Registry::embedded().look(spell).parts.trail.is_none() {
        return;
    }
    let at = |actor: usize| {
        practice
            .vfx
            .seen
            .get(actor)
            .copied()
            .flatten()
            .unwrap_or_else(|| world(fighters[actor].position))
    };
    let (from, to) = (at(unit), at(owner));
    let limit = practice.vfx.limits.trails;
    push_capped(
        &mut practice.vfx.streaks,
        limit,
        Streak {
            unit: owner,
            spell,
            from,
            to,
            age: 0.0,
        },
    );
}

/// What a parried blow draws (`Parried`, ADR 0104): the burst of the
/// parrier's parry stance look on the parrier (its glint), and a parried
/// weapon swing its arc on the attacker, with no burst.
pub(crate) fn on_parried(practice: &mut Practice, actor: usize, parrier: usize, source: Source) {
    if source == Source::AutoAttack {
        weapon_blow(practice, actor, None);
    }
    if !practice.shows(parrier) {
        return;
    }
    let stance = practice.arena.fighters().get(parrier).and_then(|fighter| {
        fighter
            .auras
            .iter()
            .find(|aura| {
                matches!(
                    aura.spec().map(|s| s.effect),
                    Some(AuraEffect::Parry { .. })
                )
            })
            .map(|aura| aura.spell)
    });
    let Some(spell) = stance else {
        return;
    };
    if Registry::embedded().look(spell).parts.impact.is_none() {
        return;
    }
    let tick = practice.arena.tick();
    if !practice.vfx.first((tick, actor, parrier, spell)) {
        return;
    }
    let seed = seed(tick, actor, parrier, spell);
    let from = practice.shows(actor).then_some(actor);
    practice.vfx.blow(from, parrier, Of::Spell(spell), seed);
}

/// A weapon swing of `actor` (its auto attack) landing on `target`, or
/// turned (`None`): its class's swing look sweeps its arc and asks its
/// clip, and bursts on a shown target. A summoned unit's swing draws its
/// unit's `swing` look the same way (a Ghoul's claw) and is noted for the
/// tick; a summon or a class without one draws nothing.
fn weapon_blow(practice: &mut Practice, actor: usize, target: Option<usize>) {
    let Some(fighter) = practice.arena.fighters().get(actor) else {
        return;
    };
    let tick = practice.arena.tick();
    let (of, look) = match fighter.unit {
        Some(summon) => {
            if let Some(target) = target {
                practice.vfx.note_claw(tick, summon.owner, target);
            }
            let of = Of::Claw(summon.kind);
            match Registry::embedded().look_of(of) {
                Some(look) => (of, look),
                None => return,
            }
        }
        None => {
            let class = fighter.class;
            match Registry::embedded().swing(class) {
                Some(look) => (Of::Weapon(class), look),
                None => return,
            }
        }
    };
    if practice.shows(actor) {
        if let Some(swung) = practice.vfx.swung.get_mut(actor) {
            *swung = Some(tick);
        }
        if let Some(clip) = look.parts.clip {
            practice.vfx.ask(actor, tick, clip);
        }
        if look.parts.swing.is_some() {
            practice.vfx.swing(actor, of);
        }
    }
    if let Some(target) = target
        && look.parts.impact.is_some()
        && practice.shows(target)
    {
        let seed = hash(
            tick as u32,
            (actor as u32) ^ ((target as u32) << 8) ^ 0xff_0000,
        );
        let from = practice.shows(actor).then_some(actor);
        practice.vfx.blow(from, target, of, seed);
    }
}

fn seed(tick: u64, actor: usize, target: usize, spell: SpellId) -> u32 {
    hash(
        tick as u32,
        (actor as u32) ^ ((target as u32) << 8) ^ ((spell.index() as u32) << 16),
    )
}

/// Shakes the view as a shown `actor` releases `spell`, when its look asks
/// (`cast.shake`): an instant one's flash, a timed one's completion.
fn released(practice: &mut Practice, actor: usize, spell: SpellId) {
    let registry = Registry::embedded();
    let Some(moments) = &registry.look(spell).fx else {
        return;
    };
    if moments.cast_shake <= 0.0 || !practice.shows(actor) {
        return;
    }
    if let Some(fighter) = practice.arena.fighters().get(actor) {
        let at = crate::world(fighter.position) + Vec3::Y * registry.body.chest;
        Effects::shake(&mut practice.vfx.shakes, moments.cast_shake, at);
    }
}

/// What `actor`'s instant `spell` draws on its caster, once a tick, when
/// the viewer sees the caster: the brief hand glow of its cast part, the
/// sweep of its swing part, and the clip its look asks for.
fn flash(practice: &mut Practice, actor: usize, spell: SpellId) {
    if spell.spell().cast_ticks > 0 || !practice.shows(actor) {
        return;
    }
    let tick = practice.arena.tick();
    practice.vfx.note_completed(tick, actor, spell);
    let parts = &Registry::embedded().look(spell).parts;
    if parts.cast.is_none() && parts.swing.is_none() && parts.clip.is_none() {
        return;
    }
    // Keyed apart from the blows (no unit has this index), so an instant
    // spell striking its own caster still draws its impact.
    let tick = practice.arena.tick();
    if !practice.vfx.first((tick, actor, usize::MAX, spell)) {
        return;
    }
    released(practice, actor, spell);
    if parts.cast.is_some() {
        push_flash(practice, actor, spell);
    }
    if parts.swing.is_some() {
        practice.vfx.swing(actor, Of::Spell(spell));
    }
    if let Some(clip) = parts.clip {
        practice.vfx.ask(actor, tick, clip);
    }
}

/// `actor`'s `spell` landing on `target`, once a tick however many events
/// say so: a projectile from a shown caster for a single-target spell
/// (its impact waits for it; an area's blows burst where they land, and
/// nothing flies at oneself), else the impact. Nothing on a unit hidden
/// from the viewer.
fn strike(practice: &mut Practice, actor: usize, target: usize, spell: SpellId) {
    // What flew as empty when its cast went off took something after all.
    let shot = practice.vfx.projectiles.iter_mut().find(|shot| {
        shot.empty
            && shot.age == 0.0
            && (shot.actor, shot.target, shot.spell) == (actor, target, spell)
    });
    if let Some(shot) = shot {
        shot.empty = false;
        return;
    }
    throw(practice, actor, target, spell, false);
}

/// [`strike`], or (`empty`) only the flight of one that does nothing.
fn throw(practice: &mut Practice, actor: usize, target: usize, spell: SpellId, empty: bool) {
    if !practice.shows(target) {
        return;
    }
    let look = Registry::embedded().look(spell);
    if empty && look.parts.projectile.is_none() {
        return;
    }
    if look.parts.projectile.is_none() && look.parts.impact.is_none() {
        return;
    }
    let tick = practice.arena.tick();
    if !practice.vfx.first((tick, actor, target, spell)) {
        return;
    }
    let seed = seed(tick, actor, target, spell);
    let flies = actor != target && practice.shows(actor) && spell.spell().area.is_none();
    if look.parts.projectile.is_some() && flies {
        let limit = practice.vfx.limits.projectiles;
        push_capped(
            &mut practice.vfx.projectiles,
            limit,
            Projectile {
                actor,
                target,
                spell,
                seed,
                age: 0.0,
                flight: None,
                back: false,
                empty,
                palm: None,
            },
        );
        return;
    }
    if look.parts.impact.is_some() {
        let from = practice.shows(actor).then_some(actor);
        practice.vfx.blow(from, target, Of::Spell(spell), seed);
    }
}

/// What a displacement draws: the mover's instant cast (a charge, a leap
/// or a knockback that neither damages nor lays an aura still flashes,
/// sweeps and asks its clip, once a tick, ADR 0127), and a teleport's or
/// swap's streak from where `target` left to where it landed. Timed moves
/// draw their trail from the state instead.
pub(crate) fn on_displaced(
    practice: &mut Practice,
    actor: Option<usize>,
    target: usize,
    spell: SpellId,
    teleport: bool,
    (from, to): (Position, Position),
) {
    if let Some(actor) = actor {
        flash(practice, actor, spell);
    }
    if !teleport || !practice.shows(target) {
        return;
    }
    if Registry::embedded().look(spell).parts.trail.is_none() {
        return;
    }
    let limit = practice.vfx.limits.trails;
    push_capped(
        &mut practice.vfx.streaks,
        limit,
        Streak {
            unit: target,
            spell,
            from: world(from),
            to: world(to),
            age: 0.0,
        },
    );
    let passed = crate::audio::Moment::Passed {
        unit: target,
        by: actor.filter(|&actor| practice.shows(actor)),
        spell,
        at: world(from),
    };
    crate::audio::note(&mut practice.vfx.moments, passed);
    // Through one of its caster's anchors (Stepthrough, Misplace).
    let arena = &practice.arena;
    if let Some(used) = spell.spell().anchor.filter(|used| used.consume) {
        let hostile = arena.team(actor.unwrap_or(target)) != arena.team(0);
        let path = (world(from), world(to));
        practice.vfx.rifts.pass(used.kind, hostile, path);
    }
}

/// Pushes a lightning bolt, dropping the oldest past the registry's cap.
pub(crate) fn push_zap(zaps: &mut Vec<lightning::Zap>, zap: lightning::Zap) {
    push_capped(zaps, Registry::embedded().limits.lightning, zap);
}

/// The one mesh every spell visual is drawn into.
#[derive(Component)]
pub(crate) struct Batch(Handle<Mesh>);

pub(crate) fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    // Start from a real star so the mesh is never empty and its vertex
    // layout matches every later frame.
    let mut sample = Geometry::default();
    sample.star(
        Vec3::Y,
        (Vec3::X, Vec3::Y),
        0.1,
        Vec3::ONE,
        Vec3::ONE,
        1.0,
        0.0,
    );
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    sample.write(&mut mesh);
    let mesh = meshes.add(mesh);
    commands.spawn((
        Name::new("Spell visuals"),
        Batch(mesh.clone()),
        Mesh3d(mesh),
        MeshMaterial3d(materials.add(StandardMaterial {
            // Vertex colours carry the school's HDR tint; additive blending
            // scales them by their alpha. Unlit: no light is involved.
            base_color: Color::WHITE,
            alpha_mode: AlphaMode::Add,
            unlit: true,
            double_sided: true,
            cull_mode: None,
            fog_enabled: false,
            ..default()
        })),
        // Vertices are written in world space every frame.
        Transform::default(),
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
        Visibility::Hidden,
    ));
}

/// Where each unit is drawn this frame, by actor, whether its model has
/// the spell performances (ADR 0134), its height over the visuals file's
/// `stature` (`Statures::factor`; 1 when not given), and its left and
/// right palm (world) when its model has hand bones ([`palms::Palms`]).
#[derive(Default)]
pub(crate) struct Drawn(
    Vec<Option<GlobalTransform>>,
    Vec<bool>,
    Vec<f32>,
    Vec<Option<[Vec3; 2]>>,
);

/// Whose hands an effect is at: a caster's while its charge is held, or as
/// its release strikes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pose {
    Hold,
    Strike,
}

impl Drawn {
    /// The body points of `actor` casting a spell whose look is `look`: its
    /// hand where that look's performance has it in `pose`, if its model
    /// has the performances ([`Controller::performs`]).
    fn casting(&self, registry: &Registry, actor: usize, look: &Look, pose: Pose) -> Body {
        let mut body = self.body(registry, actor);
        if self.1.get(actor) == Some(&true)
            && let Some(grip) = body.grip(look.parts.clip)
        {
            body.hand = match pose {
                Pose::Hold => grip.hold,
                Pose::Strike => grip.strike,
            };
        }
        body
    }

    fn at(&self, actor: usize) -> Option<&GlobalTransform> {
        self.0.get(actor).and_then(Option::as_ref)
    }

    /// `actor`'s palm on `side` now, right, up and forward of its feet
    /// standing at `unit` (as [`Body::hand`]), if its model has hand bones.
    fn palm(&self, actor: usize, side: fx::Side, unit: &GlobalTransform) -> Option<[f32; 3]> {
        let [left, right] = (*self.3.get(actor)?)?;
        let world = match side {
            fx::Side::Left => left,
            fx::Side::Right => right,
            fx::Side::Both => left.midpoint(right),
        };
        let local = unit.rotation().inverse() * (world - unit.translation());
        // Models face their local −Z.
        Some([local.x, local.y, -local.z])
    }

    /// The palm of `actor` casting a spell whose look is `look`, its body
    /// as [`Self::casting`] has it: the hand its clip casts with, or that
    /// body's hand point on a model without hand bones.
    fn palm_of(&self, actor: usize, look: &Look, body: &Body, unit: &GlobalTransform) -> fx::Palm {
        let side = fx::Side::of(look.parts.clip);
        fx::Palm {
            side,
            at: self.palm(actor, side, unit).unwrap_or(body.hand),
            live: true,
        }
    }

    /// `actor`'s height over the visuals file's `stature`.
    pub(crate) fn stature(&self, actor: usize) -> f32 {
        self.2.get(actor).copied().unwrap_or(1.0)
    }

    /// The body points of `actor`, as tall as it is drawn.
    pub(crate) fn body(&self, registry: &Registry, actor: usize) -> Body {
        registry.body.scaled(self.stature(actor))
    }
}

/// The camera's eye and its right and up directions, for billboards.
#[derive(Clone, Copy, Debug)]
pub(crate) struct View {
    pub eye: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    /// The floor as drawn: what lies on it goes by this.
    pub ground: Ground,
}

impl View {
    /// Where a level glyph `reach` metres about `at` lies.
    fn on_floor(&self, at: Vec3, reach: f32) -> Vec3 {
        at + Vec3::Y * (self.ground.mark(at, reach) + GLYPH_LIFT)
    }

    /// `at` on the drawn floor, or on the water over it: where what rises
    /// from a place begins.
    fn rising(&self, at: Vec3) -> Vec3 {
        at + Vec3::Y * self.ground.mark(at, 0.3)
    }

    fn axes(&self) -> (Vec3, Vec3) {
        (self.right, self.up)
    }
}

/// Builds this frame's spell visuals into one mesh. Runs after transform
/// propagation so effects follow this frame's drawn units.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn draw(
    mut practice: ResMut<Practice>,
    (startup, statures, palms): (
        Res<crate::startup::State>,
        Res<crate::stature::Statures>,
        Res<palms::Palms>,
    ),
    (time, real, ground): (Res<Time>, Res<Time<Real>>, Option<Res<Ground>>),
    mut batches: Query<(&Batch, &mut Visibility), Without<fx::FxBatch>>,
    mut fx_batches: Query<(&fx::FxBatch, &mut Visibility), Without<Batch>>,
    mut warps: Query<(&fx::WarpBatch, &mut Visibility), (Without<Batch>, Without<fx::FxBatch>)>,
    shapes: Option<Res<fx::Shapes>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut shake: Option<ResMut<crate::camera_shake::CameraShake>>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    fighters: Query<(&FighterVisual, &GlobalTransform)>,
    characters: Query<&Controller>,
    mut geometry: Local<Geometry>,
    (mut fx_geometry, mut warp_geometry): (Local<fx::FxGeometry>, Local<fx::FxGeometry>),
    mut drawn: Local<Drawn>,
) {
    let Ok((batch, mut visibility)) = batches.single_mut() else {
        return;
    };
    let Ok(camera) = cameras.single() else {
        return;
    };
    let view = View {
        eye: camera.translation(),
        right: camera.right().into(),
        up: camera.up().into(),
        ground: ground::under(ground),
    };
    drawn.0.clear();
    for (visual, transform) in &fighters {
        if drawn.0.len() <= visual.0 {
            drawn.0.resize(visual.0 + 1, None);
        }
        drawn.0[visual.0] = Some(*transform);
    }
    let count = drawn.0.len();
    drawn.2.clear();
    drawn
        .2
        .extend((0..count).map(|actor| statures.factor(actor)));
    drawn.1.clear();
    for character in &characters {
        let actor = character.actor();
        if drawn.1.len() <= actor {
            drawn.1.resize(actor + 1, false);
        }
        drawn.1[actor] |= character.performs();
    }
    drawn.3.clear();
    drawn.3.extend_from_slice(&palms.0);
    geometry.clear();
    // The tab was away: a flight started meanwhile is past, and would land
    // late on a later frame, with its sound and shake.
    if real.delta_secs() > crate::audio::AWAY {
        practice.vfx.projectiles.clear();
        practice.vfx.edges.rebase();
    }
    build(
        &mut practice,
        Registry::embedded(),
        &mut drawn,
        view,
        (time.delta_secs(), time.elapsed_secs()),
        &mut geometry,
    );
    for (amount, at) in practice.vfx.shakes.drain(..) {
        if let Some(shake) = &mut shake {
            shake.add(amount, at);
        }
    }
    // Behind the loading overlay a sample star is drawn so the pipeline is
    // compiled before the first real spell.
    if geometry.is_empty() && startup.sweep().is_some() {
        geometry.star(
            view.eye + Vec3::from(camera.forward()) * 4.0,
            view.axes(),
            0.05,
            Vec3::ONE,
            Vec3::ONE,
            0.01,
            0.0,
        );
    }
    let next = if geometry.is_empty() {
        Visibility::Hidden
    } else {
        if let Some(mut mesh) = meshes.get_mut(&batch.0) {
            geometry.write(&mut mesh);
        }
        Visibility::Visible
    };
    if *visibility != next {
        *visibility = next;
    }
    // The second generation (ADR 0130): its own mesh and material.
    let Ok((fx_batch, mut fx_visibility)) = fx_batches.single_mut() else {
        return;
    };
    fx_geometry.clear();
    warp_geometry.clear();
    if let Some(shapes) = shapes {
        let fx_view = fx::View {
            eye: view.eye,
            right: view.right,
            up: view.up,
            ground: view.ground,
        };
        let (registry, now) = (Registry::embedded(), time.elapsed_secs());
        let fx = &mut practice.vfx.fx;
        fx.write(registry, &shapes, &fx_view, now, &mut fx_geometry);
        fx.write_warps(registry, &shapes, &fx_view, now, &mut warp_geometry);
    }
    let sample = view.eye + Vec3::from(camera.forward()) * 4.0;
    let sweeping = startup.sweep().is_some();
    if fx_geometry.is_empty() && sweeping {
        fx_geometry.sample(sample);
    }
    show(&fx_geometry, &fx_batch.0, &mut fx_visibility, &mut meshes);
    // None of these on WebGL2.
    if let Ok((batch, mut visibility)) = warps.single_mut() {
        if warp_geometry.is_empty() && sweeping {
            warp_geometry.sample(sample);
        }
        show(&warp_geometry, &batch.0, &mut visibility, &mut meshes);
    }
}

/// Puts `geometry` into the effect mesh at `handle`, hidden while there is
/// none.
fn show(
    geometry: &fx::FxGeometry,
    handle: &Handle<Mesh>,
    visibility: &mut Mut<Visibility>,
    meshes: &mut Assets<Mesh>,
) {
    let next = if geometry.is_empty() {
        Visibility::Hidden
    } else {
        if let Some(mut mesh) = meshes.get_mut(handle) {
            geometry.write(&mut mesh);
        }
        Visibility::Visible
    };
    visibility.set_if_neq(next);
}

/// The companion at `actor`, while it stands, if its kind has order looks
/// (ADR 0111): its kind, its owner, its order now and the tick that order
/// holds until.
fn companion_order(
    practice: &Practice,
    registry: &Registry,
    actor: usize,
) -> Option<(SummonId, usize, Order, u64)> {
    let fighter = practice.arena.fighters().get(actor)?;
    let unit = fighter.unit?;
    if fighter.health == 0 {
        return None;
    }
    let looks = registry.unit(unit.kind)?;
    let ordered = [
        &looks.guard,
        &looks.harry,
        &looks.heel,
        &looks.guard_sign,
        &looks.harry_sign,
    ];
    if ordered.iter().all(|look| look.is_none()) {
        return None;
    }
    let order = unit.order_at(practice.arena.tick());
    Some((unit.kind, unit.owner, order, unit.order_until))
}

/// The look of `order` on a companion of `kind`, and the unit it marks:
/// the ally guarded, the enemy harried, or the companion called to heel.
fn order_mark(kind: SummonId, order: Order, companion: usize) -> Option<(Of, usize)> {
    match order {
        Order::Guard { ally } => Some((Of::Order(kind, Cue::Guard), ally)),
        Order::Attack { target } => Some((Of::Order(kind, Cue::Harry), target)),
        Order::Free => Some((Of::Order(kind, Cue::Heel), companion)),
        Order::Hold { .. } => None,
    }
}

/// The sign above a companion of `kind` holding `order`, for everyone:
/// Guard's or Harry's; at heel or holding an enemy, none.
const fn order_sign(kind: SummonId, order: Order) -> Option<Of> {
    match order {
        Order::Guard { .. } => Some(Of::Order(kind, Cue::GuardSign)),
        Order::Attack { .. } => Some(Of::Order(kind, Cue::HarrySign)),
        Order::Free | Order::Hold { .. } => None,
    }
}

/// Whether `order`, held until `until` by a companion of `kind` owned by
/// `owner`, has run out by itself now, the way the rules end it (ADR
/// 0111): its time up, its unit fallen, gone or hidden, or a harried unit
/// beyond the companion's leash from its owner. A companion back at heel
/// after such an order was not called back.
fn lapsed(
    practice: &Practice,
    kind: SummonId,
    owner: usize,
    (order, until): (Order, u64),
    shows: &impl Fn(usize) -> bool,
) -> bool {
    let aim = match order {
        Order::Attack { target } | Order::Hold { target } => target,
        Order::Guard { ally } => ally,
        Order::Free => return true,
    };
    let fighters = practice.arena.fighters();
    let (Some(aimed), Some(owner)) = (fighters.get(aim), fighters.get(owner)) else {
        return true;
    };
    let leash = u64::from(kind.unit().leash_mm);
    practice.arena.tick() >= until
        || aimed.health == 0
        || !shows(aim)
        || (matches!(order, Order::Attack { .. })
            && owner
                .position
                .distance_squared(aimed.position)
                .unsigned_abs()
                > leash.pow(2))
}

/// Bursts the look of each new order this player gives its companions
/// (ADR 0111) on the unit it marks, when the viewer sees it: Guard on the
/// ally, Harry on the enemy, Heel on the companion. A companion back at
/// heel because its order ran out ([`lapsed`]) was not called and does not
/// burst. A companion first seen, one regrown or one in a place another
/// unit held starts afresh, unburst.
fn note_orders(practice: &mut Practice, registry: &Registry, shows: &impl Fn(usize) -> bool) {
    let count = practice
        .arena
        .fighters()
        .len()
        .min(practice.vfx.orders.len());
    for actor in 0..count {
        let now = companion_order(practice, registry, actor).filter(|held| held.1 == 0);
        let before = practice.vfx.orders[actor];
        practice.vfx.orders[actor] = now;
        let (Some((kind, owner, order, _)), Some((was, was_owner, was_order, was_until))) =
            (now, before)
        else {
            continue;
        };
        if was != kind || was_owner != owner || was_order == order {
            continue;
        }
        if order == Order::Free && lapsed(practice, kind, owner, (was_order, was_until), shows) {
            continue;
        }
        let Some((of, unit)) = order_mark(kind, order, actor) else {
            continue;
        };
        if registry
            .look_of(of)
            .and_then(|look| look.parts.impact)
            .is_none()
            || !shows(unit)
        {
            continue;
        }
        let tick = practice.arena.tick();
        let seed = hash(
            tick as u32,
            (actor as u32) ^ ((unit as u32) << 8) ^ 0x0d_0000,
        );
        practice.vfx.impact(unit, of, 1.0, seed);
    }
}

/// The hand a unit's cast glows in and its projectiles leave from.
fn hand(body: &Body, unit: &GlobalTransform) -> Vec3 {
    let [right, up, forward] = body.hand;
    // Models face their local −Z.
    unit.translation() + unit.rotation() * Vec3::new(right, up, -forward)
}

/// The point a blow strikes on a unit (`body`, its own): its chest.
fn chest(body: &Body, unit: &GlobalTransform) -> Vec3 {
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
            fx::body_point((at, hand, palm), transform, &body)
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

/// A frame of `dt` seconds with the units standing at `places`, for tests
/// of what follows the visuals (the sounds).
#[cfg(test)]
pub(crate) fn step_for_tests(practice: &mut Practice, places: &[Vec3], dt: f32) {
    let mut drawn = Drawn(
        places
            .iter()
            .map(|&at| Some(GlobalTransform::from_translation(at)))
            .collect(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );
    let view = View {
        eye: Vec3::new(0.0, 5.0, 10.0),
        right: Vec3::X,
        up: Vec3::Y,
        ground: Ground::default(),
    };
    let mut out = Geometry::default();
    build(
        practice,
        Registry::embedded(),
        &mut drawn,
        view,
        (dt, 0.0),
        &mut out,
    );
}

/// A look in the new form's moment between two ages: the colours and seed
/// it draws with, on `unit` standing at `transform` with its point at
/// `origin_at`.
fn on(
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
    fx_aura_in(fx, registry, (look, colors), unit, at, clock, salt)
}

/// [`fx_aura`] in `colors` (core, glow, accent) rather than the look's own.
fn fx_aura_in(
    fx: &mut Fx,
    registry: &Registry,
    (look, colors): (&Look, Option<[Vec3; 3]>),
    unit: Option<(usize, &GlobalTransform, f32)>,
    at: Vec3,
    (dt, now): (f32, f32),
    salt: u32,
) -> bool {
    let (Some(moments), Some(colors)) = (&look.fx, colors) else {
        return false;
    };
    let seed = aura_seed(look, salt);
    let ctx = match unit {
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
    fx.run(registry, &moments.aura, &ctx, (now - dt, now), Run::Lasting);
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
fn aura_seed(look: &Look, salt: u32) -> u32 {
    hash(salt, look.id.len() as u32 ^ 0xa0a0)
}

fn borne_salt(actor: usize, spell: SpellId) -> u32 {
    hash(actor as u32, spell.index() as u32)
}

fn ground_seed(salt: u32) -> u32 {
    hash(salt, 0x6e0d)
}

/// How bright `part` is in `phase`.
fn phase_light(part: &registry::GroundPart, phase: Phase) -> f32 {
    match phase {
        Phase::Telegraph => part.phases[0],
        Phase::Warning => part.phases[1],
        Phase::Zone => part.phases[2],
    }
}

/// A seed for `look` at `point`, so two areas or anchors differ.
fn place_seed(point: Vec3) -> u32 {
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
        let links = fighter.auras.iter().filter(linked);
        let others = fighter
            .auras
            .iter()
            .filter(|aura| !held(aura) && !linked(aura));
        for aura in fighter.auras.iter().filter(held).chain(links).chain(others) {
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
                (look, colors),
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
            ctx.path = (point - ctx.forward * 0.5, point);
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
            // A blow's line is taken once, from where its caster was drawn
            // as it landed: the caster's later steps (or its slipping into
            // hiding) change nothing here.
            let began = *impact.began.get_or_insert_with(|| {
                let line = impact.actor.and_then(|actor| {
                    let caster = drawn.at(actor)?;
                    let body = drawn.casting(registry, actor, look, Pose::Strike);
                    Some((hand(&body, caster), chest(&struck, unit)))
                });
                if let Some((from, to)) = line {
                    ctx.strike_from(from, to);
                }
                // Every weapon swing would shake the view all through a
                // fight, so only the player's own do.
                if !matches!(impact.of, Of::Weapon(_)) || impact.actor == own {
                    Effects::shake(shakes, moments.impact_shake * impact.scale, ctx.origin);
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
fn arc(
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
fn motes(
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

impl Trail {
    /// Moves the head to `point`, keeping a new point once the head is far
    /// enough from the one before; the oldest point goes when full.
    fn sample(&mut self, point: Vec3) {
        if self.len >= 2 && self.points[self.len - 2].distance(point) < TRAIL_STEP {
            self.points[self.len - 1] = point;
            return;
        }
        if self.len == TRAIL_POINTS {
            self.points.copy_within(1.., 0);
            self.len -= 1;
        }
        self.points[self.len] = point;
        self.len += 1;
    }
}

/// A small xorshift generator: decoration only.
struct Rng(u32);

impl Rng {
    fn new(seed: u32) -> Self {
        Self(hash(seed, 0x9e37_79b9) | 1)
    }
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    /// In [0, 1).
    fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1u32 << 24) as f32
    }
    /// In [-1, 1).
    fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
}

fn hash(a: u32, b: u32) -> u32 {
    let mut x = a.wrapping_mul(0x85eb_ca6b) ^ b.wrapping_mul(0xc2b2_ae35).rotate_left(16);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

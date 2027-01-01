//! The short effects events start ([`Effects`]): what each list holds, its
//! caps, and what of a unit is forgotten.

use arena_sim::classes::Class;
use arena_sim::spells::{SpellId, SummonId};
use arena_sim::summons::Order;
use bevy::prelude::*;

use crate::spell_vfx::fx::Fx;
use crate::spell_vfx::fx_data::When;
use crate::spell_vfx::registry::{ClipName, Limits, Look, Registry};
use crate::spell_vfx::{TRAIL_POINTS, blades, edges, fx, skin};
/// Shakes kept for one frame; more would add nothing to a full one.
pub(super) const SHAKES: usize = 16;
/// How long after its charge was last drawn a cast still lets go where
/// that charge was (s).
const LET_GO: f32 = 0.25;

/// A trail samples a new point once its unit has moved this far (m).
const TRAIL_STEP: f32 = 0.12;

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
    /// A stance cast off, in the look its spell's look names for that
    /// (`off`): what its bearer is in now.
    Off(SpellId),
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
            Of::Off(spell) => self.off_look(spell),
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
    pub(super) seed: u32,
    pub(super) age: f32,
    /// Seconds to arrive, measured on the first frame it is drawn.
    pub(super) flight: Option<f32>,
    /// On its way back from `target` to `actor`'s hand.
    pub back: bool,
    /// Nothing came of it (a purge with nothing to take): it flies, and
    /// arrives without its impact.
    pub(super) empty: bool,
    /// Where it left its caster's palm (`from = "palm"`), right, up and
    /// forward of the caster's feet: taken on its first frame.
    pub(super) palm: Option<[f32; 3]>,
    /// What its blow found, for the impact it arrives with.
    pub(super) found: Found,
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
    pub(super) direct: bool,
    pub(super) seed: u32,
    pub(super) age: f32,
    /// Seconds until the blade that deals it is seen on its target
    /// ([`Effects::meet_blades`]); `None` until it is asked.
    pub(super) wait: Option<f32>,
    /// Where it began, taken on the first frame it is drawn.
    pub(super) began: Option<Began>,
    /// What it found on `unit`: draws its look's `more` when that asks for it.
    pub(super) found: Found,
}

/// A body an aura brought along, standing beside that aura's bearer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Guest {
    pub kind: SummonId,
    /// Whose aura, on whom, and which spell's.
    pub who: (usize, usize, SpellId),
    /// Where it stands, its front -Z as a fighter's.
    pub at: GlobalTransform,
}

/// A burst at a place, for the viewers who see `unit`, whom it is about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Spot {
    pub unit: usize,
    pub of: Of,
    pub at: GlobalTransform,
    pub age: f32,
}

/// What a blow found on the one it struck ([`When`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Found {
    pub(super) stunned: bool,
    pub(super) shield_broken: bool,
    pub(super) interrupted: bool,
    pub(super) tolled: bool,
    pub(super) echoed: bool,
}

impl Found {
    pub(super) const fn has(self, when: When) -> bool {
        match when {
            When::Stunned => self.stunned,
            When::ShieldBroken => self.shield_broken,
            When::Interrupted => self.interrupted,
            When::Tolled => self.tolled,
            When::Echoed => self.echoed,
        }
    }
}

impl Impact {
    /// Notes a spell's direct blow or a weapon's for the sounds (ADR 0135)
    /// as it is seen to land; a pulse over time is neither.
    pub(super) fn heard(&self, moments: &mut Vec<crate::audio::Moment>) {
        use crate::audio::Moment;
        let (unit, from) = (self.unit, self.actor);
        let landed = match self.of {
            Of::Spell(spell) => Moment::Landed { unit, from, spell },
            Of::Weapon(class) => Moment::Struck { unit, from, class },
            _ => return,
        };
        crate::audio::note(moments, landed);
        if self.found.echoed {
            self.heard_again(moments);
        }
    }

    /// Notes that this blow made an aura hurt once more.
    fn heard_again(&self, moments: &mut Vec<crate::audio::Moment>) {
        if let Of::Spell(spell) = self.of {
            let (unit, from) = (self.unit, self.actor);
            crate::audio::note(moments, crate::audio::Moment::Echoed { unit, from, spell });
        }
    }
}

/// Where a one-off moment began: its unit's stand then, for emitters that
/// stay there (`pin`), and for a blow its line, from the caster's hand to
/// the struck chest, both as they were drawn at the strike.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Began {
    pub(super) place: fx::Place,
    pub(super) line: Option<(Vec3, Vec3)>,
}

/// A teleport's or swap's streak from where `unit` left to where it landed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Streak {
    pub unit: usize,
    pub spell: SpellId,
    pub from: Vec3,
    pub to: Vec3,
    pub(super) age: f32,
}

/// The ribbon behind a unit a spell moves (a knockback, pull, charge, leap
/// or dash), sampled from where it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Trail {
    pub unit: usize,
    pub spell: SpellId,
    pub(super) points: [Vec3; TRAIL_POINTS],
    pub(super) len: usize,
    /// Seconds since the move ended; `None` while it lasts.
    pub(super) ended: Option<f32>,
}

/// A brief glow on the hand of a unit that just released a spell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Flash {
    pub unit: usize,
    pub spell: SpellId,
    pub(super) age: f32,
    /// Where it began, taken on the first frame it is drawn.
    pub(super) began: Option<fx::Place>,
    /// Where its caster's palm let go, taken then too ([`Effects::let_go`]).
    pub(super) palm: Option<fx::Palm>,
}

/// A weapon's arc swept around `unit`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Swing {
    pub unit: usize,
    pub of: Of,
    pub(super) age: f32,
    /// Where it began, taken on the first frame it is drawn.
    pub(super) began: Option<fx::Place>,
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
pub(super) type Struck = (u64, usize, usize, SpellId);

/// The short effects events started, each list capped by the registry.
#[derive(Clone, Debug)]
pub(crate) struct Effects {
    pub(super) limits: Limits,
    pub(crate) projectiles: Vec<Projectile>,
    pub(crate) impacts: Vec<Impact>,
    pub(crate) streaks: Vec<Streak>,
    pub(crate) trails: Vec<Trail>,
    /// The chains out between two units ([`super::tow`]).
    pub(crate) tows: Vec<super::tow::Tow>,
    pub(crate) flashes: Vec<Flash>,
    pub(crate) swings: Vec<Swing>,
    /// The latest clip asked of each unit's character, by actor.
    pub(super) gestures: Vec<Option<Gesture>>,
    /// The tick of each actor's last weapon blow.
    pub(super) swung: Vec<Option<u64>>,
    /// The tick each unit was last eaten by its owner's cast
    /// (`on_despawned`), and whether it burst: its body goes quickly, or at
    /// once (`unit_body`).
    pub(super) eaten: Vec<Option<(u64, bool)>>,
    /// The blows (caster, target, spell) and flashes (caster, caster,
    /// spell) already drawn, by tick.
    pub(super) struck: Vec<Struck>,
    /// Projectiles that arrived this frame, their impacts still to start.
    pub(super) arrived: Vec<Impact>,
    /// Projectiles that arrived this frame and fly back, still to start.
    pub(super) returning: Vec<Projectile>,
    /// This tick's swings of a summon (its owner, its target) and casts
    /// (caster, spell: a timed one completed, an instant one flashing),
    /// with their tick: a summon's blow that starts its owner's aura over
    /// draws no cast (The Hollow Host), and a cast that eats summons draws
    /// each flying to its caster.
    claws: Vec<(u64, usize, usize)>,
    pub(super) completed: Vec<(u64, usize, SpellId)>,
    /// The units whose absorb shield broke this tick, with the tick.
    broken: Vec<(u64, usize)>,
    /// Who was stunned as of the last frame: a blow that kills clears the
    /// stun it found.
    pub(super) stunned: Vec<bool>,
    /// This tick's strain jumps (caster, new host, spell, ADR 0116): the
    /// copy's aura draws no cast.
    pub(super) spreads: Vec<Struck>,
    /// Where each unit was last drawn, by actor: a summon eaten this tick
    /// is gone from the drawing.
    pub(super) seen: Vec<Option<Vec3>>,
    /// The order each standing companion of this player last held, by
    /// actor (its kind and owner too, so a place another unit takes
    /// starts afresh), and the tick it held until: a change bursts its
    /// order's look ([`note_orders`]).
    pub(super) orders: Vec<Option<(SummonId, usize, Order, u64)>>,
    /// The second-generation effects (ADR 0130): the particle pool and
    /// this frame's sprites and meshes.
    pub(crate) fx: Fx,
    /// The ground anchors drawn and their bursts (`anchor_markers.rs`).
    pub(crate) rifts: crate::anchor_markers::Rifts,
    /// The openings and endings of the lasting looks (ADR 0132).
    pub(crate) edges: edges::Edges,
    /// The raised walls with a look of their own ([`super::walls`]).
    pub(crate) walls: super::walls::Walls,
    /// What was drawn since the sounds last listened (ADR 0135).
    pub(crate) moments: Vec<crate::audio::Moment>,
    /// The skins on the bodies now (ADR 0171).
    pub(crate) skins: Vec<skin::Worn>,
    /// The bodies auras brought along, where they stand this frame, and the
    /// blows those auras dealt since the last (caster, bearer, spell): a claw
    /// each ([`crate::unit_body::brought`]).
    pub(crate) guests: Vec<Guest>,
    pub(crate) bites: Vec<(usize, usize, SpellId)>,
    /// Bursts at a place beside a unit, not on it: a body coming up there.
    pub(crate) spots: Vec<Spot>,
    /// This frame's tongues of flame off burning bodies ([`flames::follow`]).
    pub(crate) tongues: Vec<fx::Tongue>,
    /// How each unit's animation is frozen by a blow, by actor
    /// ([`Effects::holds`]).
    pub(super) holds: Vec<Hold>,
    /// Each unit's blade over its last cut, by actor ([`blades::follow`]).
    pub(super) blades: Vec<blades::Blade>,
    /// This frame's glowing blades that trail (ADR 0150,
    /// [`crate::weapon_glow::follow`]).
    pub(crate) glow_wakes: Vec<crate::weapon_glow::GlowWake>,
    /// Whose blows the viewer feels as their own: the player's, nobody's
    /// for a spectator.
    pub(super) own: Option<usize>,
    /// The shakes asked of the view since it was last drawn: how hard, and
    /// where.
    pub(super) shakes: Vec<(f32, Vec3)>,
    /// Where each unit's palm last was while it charged a cast (right, up
    /// and forward of its feet), and when (s): where its flash and a
    /// palm's projectile leave from, since the gesture that follows a
    /// completed cast moves the hand at once.
    pub(super) charged: Vec<Option<([f32; 3], f32)>>,
    /// The way each unit's cast down a line went as it was last drawn, and
    /// when: what it lets go runs down the strip that was shown, wherever
    /// its caster faces (Rolling Breaker).
    pub(super) aims: Vec<Option<(SpellId, Vec3, f32)>>,
}

/// Where `actor`'s cast lets go of its palm, `palm` its palm now: where
/// that palm was as its charge was last drawn ([`Effects::charged`]), if
/// that was just now ([`LET_GO`]), else where it is. It stays there (on
/// the caster's body) while what it lets go plays.
pub(super) fn let_go(
    charged: &[Option<([f32; 3], f32)>],
    actor: usize,
    palm: fx::Palm,
    now: f32,
) -> fx::Palm {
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
pub(super) struct Hold {
    pub(super) wait: f32,
    pub(super) left: f32,
}

impl Default for Effects {
    fn default() -> Self {
        Self::new(Registry::embedded().limits)
    }
}

/// Pushes `item`, dropping the oldest when `list` is at `cap`; the list
/// never grows past the capacity reserved for it.
pub(super) fn push_capped<T>(list: &mut Vec<T>, cap: usize, item: T) {
    if list.len() >= cap {
        list.remove(0);
    }
    list.push(item);
}

/// Pushes `impact`; when `list` is at `cap`, the one furthest through its
/// own life goes (the oldest of those that tie). Dropping simply the oldest
/// would cut a scorch mark short for a spark that has all but gone out, and
/// dropping the one with least left would let marks starve new sparks.
pub(super) fn push_impact(list: &mut Vec<Impact>, cap: usize, impact: Impact) {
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
    pub(super) fn shake(shakes: &mut Vec<(f32, Vec3)>, amount: f32, at: Vec3) {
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
            tows: Vec::with_capacity(limits.trails),
            flashes: Vec::with_capacity(limits.flashes),
            swings: Vec::with_capacity(limits.swings),
            gestures: vec![None; crate::MAX_ACTORS],
            swung: vec![None; crate::MAX_ACTORS],
            eaten: vec![None; crate::MAX_ACTORS],
            struck: Vec::with_capacity(limits.projectiles + limits.flashes),
            arrived: Vec::with_capacity(limits.projectiles),
            returning: Vec::with_capacity(limits.projectiles),
            claws: Vec::with_capacity(crate::MAX_ACTORS),
            completed: Vec::with_capacity(crate::MAX_ACTORS),
            guests: Vec::new(),
            bites: Vec::new(),
            spots: Vec::new(),
            holds: Vec::with_capacity(crate::MAX_ACTORS),
            blades: Vec::with_capacity(crate::MAX_ACTORS),
            glow_wakes: Vec::with_capacity(crate::weapon_glow::TRAILS),
            own: Some(0),
            shakes: Vec::with_capacity(SHAKES),
            broken: Vec::with_capacity(crate::MAX_ACTORS),
            stunned: vec![false; crate::MAX_ACTORS],
            spreads: Vec::with_capacity(crate::MAX_ACTORS),
            seen: vec![None; crate::MAX_ACTORS],
            orders: vec![None; crate::MAX_ACTORS],
            charged: vec![None; crate::MAX_ACTORS],
            aims: vec![None; crate::MAX_ACTORS],
            fx: Fx::new(limits.particles, limits.fx_sprites, limits.fx_meshes),
            rifts: Default::default(),
            edges: edges::Edges::new(limits.impacts),
            walls: super::walls::Walls::default(),
            skins: Vec::new(),
            tongues: Vec::new(),
            moments: Vec::new(),
        }
    }

    /// Notes a swing of `owner`'s summon at `target` on `tick`; older
    /// ticks' are forgotten.
    pub(super) fn note_claw(&mut self, tick: u64, owner: usize, target: usize) {
        self.claws.retain(|seen| seen.0 == tick);
        if !self.claws.contains(&(tick, owner, target)) {
            push_capped(&mut self.claws, crate::MAX_ACTORS, (tick, owner, target));
        }
    }

    /// Notes `actor`'s cast of `spell` on `tick`; older ticks' are
    /// forgotten.
    pub(super) fn note_completed(&mut self, tick: u64, actor: usize, spell: SpellId) {
        self.completed.retain(|seen| seen.0 == tick);
        if !self.completed.contains(&(tick, actor, spell)) {
            push_capped(&mut self.completed, crate::MAX_ACTORS, (tick, actor, spell));
            let released = crate::audio::Moment::Released { actor, spell };
            crate::audio::note(&mut self.moments, released);
        }
    }

    /// Notes a jump of `actor`'s strain `spell` to `to` on `tick`; older
    /// ticks' are forgotten.
    pub(super) fn note_spread(&mut self, key: Struck) {
        self.spreads.retain(|seen| seen.0 == key.0);
        if !self.spreads.contains(&key) {
            push_capped(&mut self.spreads, crate::MAX_ACTORS, key);
        }
    }

    /// Notes that a shield on `unit` broke on `tick`; older ticks' are
    /// forgotten.
    pub(super) fn note_broken(&mut self, tick: u64, unit: usize) {
        self.broken.retain(|seen| seen.0 == tick);
        if !self.broken.contains(&(tick, unit)) {
            push_capped(&mut self.broken, crate::MAX_ACTORS, (tick, unit));
        }
        // A blow told before the shield it broke.
        for impact in &mut self.impacts {
            if impact.age == 0.0 && impact.unit == unit && impact.direct {
                impact.found.shield_broken = true;
            }
        }
    }

    /// Whether a shield on `unit` broke on `tick`.
    pub(super) fn broke(&self, tick: u64, unit: usize) -> bool {
        self.broken.contains(&(tick, unit))
    }

    /// Tells the blow of `spell` on `unit` that has yet to be drawn what
    /// else it did there, for what is told after the blow itself.
    pub(super) fn also(&mut self, unit: usize, spell: SpellId, did: impl Fn(&mut Found)) {
        let last = self.impacts.iter_mut().rev().find(|impact| {
            impact.age == 0.0 && impact.unit == unit && impact.of == Of::Spell(spell)
        });
        if let Some(impact) = last {
            did(&mut impact.found);
        }
    }

    /// Whether the blow of `actor`'s that fell on `unit` this tick with a
    /// spell `of` such made an aura there hurt once more: notes it on that
    /// blow, still on its way or landing, once.
    pub(super) fn echo(
        &mut self,
        (actor, unit): (usize, usize),
        of: impl Fn(SpellId) -> bool,
    ) -> bool {
        let shot = self
            .projectiles
            .iter_mut()
            .filter(|shot| shot.age == 0.0 && (shot.actor, shot.target) == (actor, unit))
            .find(|shot| !shot.back && of(shot.spell) && !shot.found.echoed);
        if let Some(shot) = shot {
            shot.found.echoed = true;
            return true;
        }
        let impact = self
            .impacts
            .iter_mut()
            .filter(|impact| impact.age == 0.0 && impact.direct && impact.unit == unit)
            .filter(|impact| matches!(impact.of, Of::Spell(spell) if of(spell)))
            .find(|impact| !impact.found.echoed);
        let Some(impact) = impact else {
            return false;
        };
        impact.found.echoed = true;
        // One without a flight was told to the sounds as it was made.
        impact.heard_again(&mut self.moments);
        true
    }

    /// Whether a summon of `owner` struck `target` on `tick`.
    pub(super) fn clawed(&self, tick: u64, owner: usize, target: usize) -> bool {
        self.claws.contains(&(tick, owner, target))
    }

    /// Whether `key` is new this tick, remembering it; older ticks' keys
    /// are forgotten.
    pub(super) fn first(&mut self, key: Struck) -> bool {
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
    pub(super) fn covered(&self, (tick, actor, target, spell): Struck) -> bool {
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
    pub(super) fn meet_blades(&mut self, dt: f32) {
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
    pub(super) fn unlanded(&self, caster: usize, unit: usize, spell: SpellId) -> bool {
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
            && self.tows.is_empty()
            && self.flashes.is_empty()
            && self.swings.is_empty()
    }

    /// The clip last asked of `actor`'s character, and on which tick.
    pub(crate) fn gesture(&self, actor: usize) -> Option<Gesture> {
        self.gestures.get(actor).copied().flatten()
    }

    /// The tick `actor` was last eaten by its owner's cast, and whether it
    /// burst.
    pub(crate) fn eaten(&self, actor: usize) -> Option<(u64, bool)> {
        self.eaten.get(actor).copied().flatten()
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
        self.spots.retain(|spot| spot.unit != actor);
        self.streaks.retain(|streak| streak.unit != actor);
        self.trails.retain(|trail| trail.unit != actor);
        self.tows
            .retain(|tow| tow.caster != actor && tow.hooked != actor);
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
        if let Some(aim) = self.aims.get_mut(actor) {
            *aim = None;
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

    pub(super) fn swing(&mut self, unit: usize, of: Of) {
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

    pub(super) fn impact(&mut self, unit: usize, of: Of, scale: f32, seed: u32) {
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
            found: Found::default(),
        });
    }

    /// A direct blow of `actor`'s on `unit`: an impact that knows where it
    /// came from. `actor` is `None` when the viewer is not shown the
    /// caster: nothing drawn may say where a hidden one stands (ADR 0112).
    pub(super) fn blow(&mut self, actor: Option<usize>, unit: usize, of: Of, seed: u32) {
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
            found: Found::default(),
        };
        impact.heard(&mut self.moments);
        self.burst(impact);
    }

    pub(super) fn burst(&mut self, impact: Impact) {
        push_impact(&mut self.impacts, self.limits.impacts, impact);
    }
}

impl Trail {
    /// Moves the head to `point`, keeping a new point once the head is far
    /// enough from the one before; the oldest point goes when full.
    pub(super) fn sample(&mut self, point: Vec3) {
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

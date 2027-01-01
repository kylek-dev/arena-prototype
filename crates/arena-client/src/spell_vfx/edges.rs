//! When a lasting look opens and ends (ADR 0132, Openings and endings):
//! the one-off moments `aura_end`, `ground_end` and `ground_open`.
//!
//! The lasting look itself is drawn from the state and stops on the frame
//! the rules end it; what plays here is only the breaking that follows.
//! Nothing tells the client "this ended", so [`Edges`] compares what was
//! drawn last with the state now, unit by unit, and plays an edge only
//! when it knows both sides of it: a unit it has not seen before (a new
//! match or world, a slot's new holder, the first snapshot of a
//! connection, the tab back from away) is only noted.
//!
//! The sounds (ADR 0135) are told of the same edges, whether or not the
//! look draws anything for them, and of an aura's start.
use arena_sim::{
    arena::Combatant,
    arena::{Arena, Position},
    auras::Auras,
    classes::Class,
    spells::SpellId,
    zones::{GroundArea, MAX_FIGHTER_AREAS, Phase},
};
use bevy::prelude::*;

use super::{
    Drawn,
    fx::{Ctx, Fx, Place, Run},
    fx_data::{At, Burst as Moment},
    registry::{Look, Registry},
};
use crate::audio::{self, Moment as Heard};

/// An aura's look on its bearer: its spell, and whether a proc laid it
/// ([`super::aura_look`]).
pub(super) type Borne = (SpellId, bool);
/// Looks of auras kept a unit: as many as are ever drawn on one.
pub(super) const BORNE: usize = 8;

/// Ticks between two frames past which what happened between them is not
/// one event but a gap: half a second, as the sounds' `AWAY` is.
const GAP: u64 = arena_sim::TICKS_PER_SECOND / 2;

/// A ground area as it was last seen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Laid {
    spell: SpellId,
    centre: Position,
    anchor: Option<usize>,
    phase: Phase,
}

impl Laid {
    fn of(area: &GroundArea) -> Self {
        Self {
            spell: area.spell,
            centre: area.centre,
            anchor: area.anchor,
            phase: area.phase(),
        }
    }

    /// Whether `other` is this area on another tick. One laid again on the
    /// same spot is: it never stopped.
    fn same(&self, other: &Self) -> bool {
        self.spell == other.spell
            && self.anchor == other.anchor
            && (self.anchor.is_some() || self.centre == other.centre)
    }
}

/// A unit as it was last drawn.
#[derive(Clone, Copy, Debug, Default)]
struct Unit {
    /// `None` until it is first seen. Another class is another kit: what
    /// the change took away did not end.
    class: Option<Class>,
    alive: bool,
    shown: bool,
    auras: Auras,
    /// The auras' looks drawn on it: none while it was hidden or fallen.
    borne: [Option<Borne>; BORNE],
    areas: [Option<Laid>; MAX_FIGHTER_AREAS],
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Edge {
    AuraEnd { unit: usize, borne: Borne },
    GroundEnd { owner: usize, laid: Laid },
    GroundOpen { owner: usize, laid: Laid },
}

/// One moment playing.
#[derive(Clone, Copy, Debug)]
struct Burst {
    edge: Edge,
    age: f32,
    began: Option<Place>,
}

/// What lasted, as last drawn, and the moments playing for what opened and
/// ended since.
#[derive(Clone, Debug, Default)]
pub(crate) struct Edges {
    units: Vec<Unit>,
    bursts: Vec<Burst>,
    cap: usize,
    tick: u64,
    preparing: bool,
    /// The connection's first snapshot is not drawn yet ([`Self::settle`]).
    settling: bool,
    /// Nothing was drawn since it last knew nothing ([`Self::rebase`]).
    blank: bool,
    /// Summons spent by an area since the last frame ([`Self::note_spent`]).
    spent: Vec<usize>,
}

impl Edges {
    /// Room for `cap` moments at once; past it the oldest goes.
    pub(super) fn new(cap: usize) -> Self {
        Self {
            units: vec![Unit::default(); crate::MAX_ACTORS],
            bursts: Vec::with_capacity(cap),
            cap,
            blank: true,
            spent: Vec::with_capacity(crate::MAX_ACTORS),
            ..Self::default()
        }
    }

    /// Knows nothing any more: the next frame only notes what stands.
    pub(crate) fn rebase(&mut self) {
        self.units.fill(Unit::default());
        self.bursts.clear();
        self.spent.clear();
        self.blank = true;
    }

    /// Whether `arena` goes on from what was last drawn: if not, what
    /// differs did not happen just now.
    pub(crate) fn continues(&self, arena: &Arena) -> bool {
        let tick = arena.tick();
        !self.blank
            && (self.tick..self.tick + GAP).contains(&tick)
            && arena.preparing() == self.preparing
    }

    /// Told each frame of a match whether what is drawn still comes from
    /// before this connection: until its first snapshot is drawn, and on
    /// that frame, nothing has an edge.
    pub(crate) fn settle(&mut self, settling: bool) {
        if settling || self.settling {
            self.rebase();
        }
        self.settling = settling;
    }

    /// Forgets `actor`: someone else now holds that slot.
    pub(super) fn forget(&mut self, actor: usize) {
        if let Some(unit) = self.units.get_mut(actor) {
            *unit = Unit::default();
        }
        self.bursts.retain(|burst| match burst.edge {
            Edge::AuraEnd { unit, .. } => unit != actor,
            Edge::GroundEnd { owner, .. } | Edge::GroundOpen { owner, .. } => owner != actor,
        });
    }

    /// Notes a summon an area is spending as it acts (Carrion Bloom's
    /// Ghoul): the area on it ends, as one whose bearer fell does not.
    pub(super) fn note_spent(&mut self, unit: usize) {
        if !self.spent.contains(&unit) {
            super::push_capped(&mut self.spent, crate::MAX_ACTORS, unit);
        }
    }

    /// Notes the auras' looks just drawn on `actor`.
    pub(super) fn bear(&mut self, actor: usize, borne: [Option<Borne>; BORNE]) {
        if let Some(unit) = self.units.get_mut(actor) {
            unit.borne = borne;
        }
    }

    /// Whether `spell`'s aura was drawn on `actor` as it was last drawn.
    pub(super) fn bore(&self, actor: usize, spell: SpellId) -> bool {
        self.units.get(actor).is_some_and(|unit| {
            let borne = unit.borne.iter().flatten();
            borne.clone().any(|&(of, _)| of == spell)
        })
    }

    /// Whether `actor`, as last drawn, bore `spell`'s aura with nothing of
    /// its look shown: other auras had its places. Not one that came since.
    pub(crate) fn crowded_out(&self, actor: usize, spell: SpellId) -> bool {
        self.units.get(actor).is_some_and(|unit| {
            unit.alive
                && unit.shown
                && unit.auras.iter().any(|aura| aura.spell == spell)
                && !unit.borne.iter().flatten().any(|borne| borne.0 == spell)
        })
    }

    /// As if `fighters` were just drawn, each with the look `borne` names.
    #[cfg(test)]
    pub(crate) fn show_for_tests(
        &mut self,
        fighters: &[Combatant],
        borne: impl Fn(usize) -> Option<SpellId>,
    ) {
        for (actor, fighter) in fighters.iter().enumerate() {
            let mut unit = Unit {
                class: Some(fighter.class),
                alive: true,
                shown: true,
                auras: fighter.auras,
                ..Unit::default()
            };
            unit.borne[0] = borne(actor).map(|spell| (spell, false));
            self.units[actor] = unit;
        }
    }

    /// Whether `area` of `owner` is still opening in this frame of `dt`
    /// seconds: its `ground_open` plays in place of its lasting look, which
    /// follows. Asked before [`Self::play`], so one that runs out this
    /// frame has already handed over, or neither would be drawn.
    pub(super) fn opening(
        &self,
        registry: &Registry,
        owner: usize,
        area: &GroundArea,
        dt: f32,
    ) -> bool {
        let now = Laid::of(area);
        self.bursts.iter().any(|burst| {
            matches!(burst.edge, Edge::GroundOpen { owner: by, laid } if by == owner && laid.same(&now))
                && moment(registry, burst.edge)
                    .is_some_and(|(_, moment)| burst.age + dt < moment.seconds)
        })
    }

    /// Compares `arena` with what was last drawn, starting a moment for
    /// each look that opened or ended. Runs before the frame's lasting
    /// looks, which then note what they draw ([`Self::bear`]). `heard`
    /// takes each edge for the sounds.
    pub(super) fn watch(
        &mut self,
        arena: &Arena,
        registry: &Registry,
        drawn: &Drawn,
        heard: &mut Vec<Heard>,
    ) {
        // The gates opening ends every short aura at once (ADR 0119): the
        // round's start took them, nothing broke.
        if !self.continues(arena) {
            self.rebase();
        }
        (self.tick, self.preparing) = (arena.tick(), arena.preparing());
        self.blank = false;
        let fighters = arena.fighters();
        for actor in 0..self.units.len() {
            let was = std::mem::take(&mut self.units[actor]);
            let Some(fighter) = fighters.get(actor) else {
                continue;
            };
            let mut now = Unit {
                class: Some(fighter.class),
                alive: fighter.health > 0,
                shown: drawn.at(actor).is_some(),
                auras: fighter.auras,
                ..Unit::default()
            };
            for (slot, area) in now.areas.iter_mut().zip(&fighter.areas) {
                *slot = Some(Laid::of(area));
            }
            self.units[actor] = now;
            if was.class != now.class {
                continue;
            }
            self.auras(registry, (actor, fighter), (&was, &now), heard);
            self.areas(registry, fighters, actor, (&was, &now), heard);
        }
        self.spent.clear();
    }

    fn auras(
        &mut self,
        registry: &Registry,
        (actor, fighter): (usize, &Combatant),
        (was, now): (&Unit, &Unit),
        heard: &mut Vec<Heard>,
    ) {
        // A death takes its auras; on a unit hidden now nothing plays, and
        // one hidden before bore none (ADR 0112).
        if !now.alive || !now.shown {
            return;
        }
        // One it already had as it came out of hiding did not start.
        if was.alive && was.shown {
            for (i, aura) in now.auras.iter().enumerate() {
                let of = |other: &arena_sim::auras::Aura| other.spell == aura.spell;
                if !was.auras.iter().any(of) && !now.auras.iter().take(i).any(of) {
                    let moment = Heard::Aura {
                        edge: audio::Edge::Start,
                        unit: actor,
                        spell: aura.spell,
                    };
                    audio::note(heard, moment);
                }
            }
        }
        for borne in was.borne.iter().flatten().copied() {
            let held = fighter.auras.iter().any(|aura| {
                aura.spell == borne.0
                    && super::aura_look(registry, aura.spell, aura.effect).1 == borne.1
            });
            if !held {
                self.start(registry, Edge::AuraEnd { unit: actor, borne });
                if !borne.1 {
                    let moment = Heard::Aura {
                        edge: audio::Edge::End,
                        unit: actor,
                        spell: borne.0,
                    };
                    audio::note(heard, moment);
                }
            }
        }
    }

    fn areas(
        &mut self,
        registry: &Registry,
        fighters: &[Combatant],
        owner: usize,
        (was, now): (&Unit, &Unit),
        heard: &mut Vec<Heard>,
    ) {
        // A hidden owner's area is seen by everyone; whose it is, is not.
        let by = now.shown.then_some(owner);
        let mut hear = |edge, laid: &Laid| {
            let moment = Heard::Ground {
                edge,
                by,
                spell: laid.spell,
                at: crate::world(laid.centre),
            };
            audio::note(heard, moment);
        };
        let among = |list: &[Option<Laid>], laid: &Laid| {
            list.iter()
                .flatten()
                .find(|other| other.same(laid))
                .copied()
        };
        for laid in was.areas.iter().flatten().copied() {
            if among(&now.areas, &laid).is_some() {
                continue;
            }
            self.bursts.retain(
                |burst| !matches!(burst.edge, Edge::GroundOpen { owner: by, laid: of } if by == owner && of.same(&laid)),
            );
            // Taken by its owner's death, or by that of the unit it was on.
            let fell = (was.alive && !now.alive)
                || laid.anchor.is_some_and(|on| {
                    !self.spent.contains(&on)
                        && fighters.get(on).is_none_or(|unit| unit.health == 0)
                });
            if fell {
                hear(audio::Edge::Cut, &laid);
            } else {
                hear(audio::Edge::End, &laid);
                self.start(registry, Edge::GroundEnd { owner, laid });
            }
        }
        for laid in now.areas.iter().flatten().copied() {
            let before = among(&was.areas, &laid).map(|before| before.phase);
            if laid.phase == Phase::Zone && before != Some(Phase::Zone) {
                self.start(registry, Edge::GroundOpen { owner, laid });
                hear(audio::Edge::Start, &laid);
            }
        }
    }

    /// Starts `edge`'s moment, if its look has one.
    fn start(&mut self, registry: &Registry, edge: Edge) {
        if moment(registry, edge).is_some() {
            let burst = Burst {
                edge,
                age: 0.0,
                began: None,
            };
            super::push_capped(&mut self.bursts, self.cap, burst);
        }
    }

    /// Plays `dt` seconds of every moment under way.
    pub(super) fn play(
        &mut self,
        registry: &Registry,
        drawn: &Drawn,
        view: &super::View,
        fx: &mut Fx,
        dt: f32,
    ) {
        self.bursts.retain_mut(|burst| {
            let Some((look, moment)) = moment(registry, burst.edge) else {
                return false;
            };
            let before = burst.age;
            burst.age += dt;
            if burst.age >= moment.seconds {
                return false;
            }
            // The seeds of the lasting looks, so a plate breaks with the
            // grain it stood with.
            let colors = look
                .fx
                .as_ref()
                .map_or_else(Default::default, |fx| fx.colors);
            let mut ctx = match burst.edge {
                Edge::AuraEnd { unit, borne } => {
                    // Its bearer slipped into hiding, or is gone.
                    let Some(transform) = drawn.at(unit) else {
                        return false;
                    };
                    let seed = super::aura_seed(look, super::borne_salt(unit, borne.0));
                    super::on(
                        &drawn.body(registry, unit),
                        unit,
                        transform,
                        At::Feet,
                        colors,
                        seed,
                    )
                }
                Edge::GroundEnd { laid, .. } | Edge::GroundOpen { laid, .. } => {
                    let centre = crate::world(laid.centre);
                    let seed = super::ground_seed(super::place_seed(centre));
                    let mut ctx = Ctx::at(view.rising(centre), colors, seed);
                    ctx.radius = radius(laid.spell).unwrap_or(1.0);
                    ctx.intensity = look
                        .parts
                        .ground
                        .map_or(1.0, |part| super::phase_light(&part, laid.phase));
                    ctx
                }
            };
            ctx.pin = Some(*burst.began.get_or_insert_with(|| ctx.place()));
            let clock = (before, burst.age);
            fx.run(registry, &moment.emit, &ctx, clock, Run::Once);
            if let Edge::AuraEnd { unit, .. } = burst.edge {
                let candles = drawn.candles(unit);
                fx.light(registry, &moment.emit, &ctx, candles, clock, Run::Once);
            }
            true
        });
    }

    /// The moments no older than `dt`: those the last frame started, as
    /// (moment, the unit or the area's owner), for the tests.
    #[cfg(test)]
    pub(super) fn started(&self, dt: f32) -> Vec<(&'static str, usize)> {
        self.bursts
            .iter()
            .filter(|burst| burst.age <= dt)
            .map(|burst| match burst.edge {
                Edge::AuraEnd { unit, .. } => ("aura_end", unit),
                Edge::GroundEnd { owner, .. } => ("ground_end", owner),
                Edge::GroundOpen { owner, .. } => ("ground_open", owner),
            })
            .collect()
    }

    /// The moments under way, as (moment, spell), for the tests.
    #[cfg(test)]
    pub(super) fn playing(&self) -> Vec<(&'static str, SpellId)> {
        self.bursts
            .iter()
            .map(|burst| match burst.edge {
                Edge::AuraEnd { borne, .. } => ("aura_end", borne.0),
                Edge::GroundEnd { laid, .. } => ("ground_end", laid.spell),
                Edge::GroundOpen { laid, .. } => ("ground_open", laid.spell),
            })
            .collect()
    }
}

/// The radius (m) of `spell`'s circle.
fn radius(spell: SpellId) -> Option<f32> {
    crate::ground_areas::radius_of(spell).map(|mm| mm as f32 / 1000.0)
}

/// The look `edge` belongs to and its moment there, if it has one.
fn moment(registry: &Registry, edge: Edge) -> Option<(&Look, &Moment)> {
    let look = match edge {
        Edge::AuraEnd {
            borne: (spell, true),
            ..
        } => registry.proc_look(spell)?,
        Edge::AuraEnd {
            borne: (spell, false),
            ..
        } => registry.look(spell),
        Edge::GroundEnd { laid, .. } | Edge::GroundOpen { laid, .. } => registry.look(laid.spell),
    };
    let moments = look.fx.as_ref()?;
    let moment = match edge {
        Edge::AuraEnd { .. } => &moments.aura_end,
        Edge::GroundEnd { .. } => &moments.ground_end,
        Edge::GroundOpen { .. } => &moments.ground_open,
    };
    (!moment.emit.is_empty()).then_some((look, moment))
}

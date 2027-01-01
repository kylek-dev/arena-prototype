//! The arena's part of the walls that rise in a fight (ADR 0232): where a
//! cast raises one, what strikes it, and its end. [`crate::walls`] holds the
//! geometry.

use super::{
    ArenaEvent, Before, Combatant, Outcome, Slot, WallChange, damage::blow_on_wall, enemies,
};
use crate::area::{Area, Placement, Shape};
use crate::arena::{Arena, BODY_RADIUS, Position};
use crate::casting::GroundContext;
use crate::map::{Barrier, Layout};
use crate::spells::{SpellEffect, SpellId};
use crate::walls::{self, Looks, Wall};

/// Damage one tick's blows do to a wall, in the order they land.
#[derive(Clone, Copy, Debug)]
pub(super) struct WallBlow {
    pub(super) by: usize,
    /// Whose wall it strikes.
    pub(super) owner: usize,
    pub(super) amount: u32,
}

/// The wall `actor`'s `spell` raises at `point`, turned by `turn`, as things
/// stand, those of `pending` (raised by this tick's earlier casts) counted. `None` where it
/// does not fit, and for a caster whose last wall still stands.
pub(super) fn fits(
    fighters: &[Combatant],
    (slots, layout): (&[Slot], &Layout),
    pending: &[(usize, Wall)],
    (actor, spell): (usize, SpellId),
    (point, turn): (Position, u16),
    tick: u64,
    looks: &mut Looks,
) -> Option<Wall> {
    let caster = fighters.get(actor)?;
    if caster.wall.is_some() {
        return None;
    }
    let others: Vec<Barrier> = walls::all(fighters)
        .chain(pending.iter().copied())
        .map(|(owner, wall)| wall.barrier(owner))
        .collect();
    let (mut units, mut posts) = (Vec::new(), Vec::new());
    for (unit, fighter) in fighters.iter().enumerate() {
        if slots.get(unit).is_some_and(|slot| slot.occupant.is_post()) {
            posts.push(fighter.position);
        } else if fighter.health > 0 {
            units.push(fighter.position);
        }
    }
    walls::place(
        layout,
        &others,
        spell,
        (caster.position, caster.facing),
        (point, turn),
        (&units, &posts),
        (tick, looks),
    )
}

/// `seen`, the ground point of a cast of `spell`, as no open floor where the
/// spell raises a wall that does not fit there. Looked at last: only for a
/// point in the spell's reach and sight, within the `looks` this tick's casts
/// share.
pub(super) fn checked(
    seen: GroundContext,
    fighters: &[Combatant],
    world: (&[Slot], &Layout),
    pending: &[(usize, Wall)],
    (actor, spell, turn): (usize, SpellId, u16),
    tick: u64,
    looks: &mut Looks,
) -> GroundContext {
    // A cast its cooldown refuses anyway is not worth the look: pressing it
    // over and over costs the server nothing.
    let ready = fighters
        .get(actor)
        .is_some_and(|caster| caster.cooldowns[spell.index()] == 0 && caster.gcd_remaining == 0);
    let raises = ready
        && walls::rule_of(spell).is_some()
        && seen.on_floor
        && seen.has_line_of_sight
        && seen.distance_squared <= u64::from(spell.spell().range).pow(2);
    GroundContext {
        on_floor: seen.on_floor
            && (!raises
                || fits(
                    fighters,
                    world,
                    pending,
                    (actor, spell),
                    (seen.point, turn),
                    tick,
                    looks,
                )
                .is_some()),
        ..seen
    }
}

/// The enemy wall that alone stands between `from` and `to`: what `actor`'s
/// blow at a unit standing at `to` strikes. The nearest to `from` when there
/// are several; `None` when a pillar or a friend's wall is in the way too,
/// or when nothing is.
pub(super) fn between(
    fighters: &[Combatant],
    (slots, layout): (&[Slot], &Layout),
    actor: usize,
    from: Position,
    to: Position,
) -> Option<usize> {
    if layout.risen.is_empty() {
        return None;
    }
    let breakable = |wall: &Barrier| is_breakable(fighters, slots, actor, wall.owner);
    layout
        .risen
        .iter()
        .filter(|wall| breakable(wall) && wall.hides(from, to))
        .min_by_key(|wall| (wall.distance_squared(from), wall.owner))
        .filter(|_| layout.line_of_sight_past(from, to, breakable))
        .map(|wall| wall.owner)
}

fn is_breakable(fighters: &[Combatant], slots: &[Slot], actor: usize, owner: usize) -> bool {
    enemies(slots, actor, owner)
        && fighters
            .get(owner)
            .and_then(|fighter| fighter.wall)
            .is_some_and(|wall| wall.rule().health > 0)
}

/// What the instant damage of `effects` (the leaves from `first_leaf` of
/// `actor`'s `spell`) does to a wall: each as on a unit with nothing on it,
/// so a `Conditional` deals its `otherwise`.
fn damage_of(
    actor: usize,
    spell: SpellId,
    (effects, first_leaf): (&[SpellEffect], usize),
    before: Before,
) -> u32 {
    let def = spell.spell();
    let mut leaf = first_leaf;
    let mut total = 0u32;
    let mut add = |effect: &SpellEffect, leaf: usize| {
        if let SpellEffect::Damage {
            amount, categories, ..
        } = effect
        {
            let amount =
                amount.saturating_add(def.leaf(leaf).per_spent.saturating_mul(before.spent));
            total = total.saturating_add(blow_on_wall(
                &before.pre_combat[actor],
                actor,
                Some((spell, before.cast_ticks)),
                categories,
                amount,
            ));
        }
    };
    for effect in effects {
        if let SpellEffect::Conditional {
            effects, otherwise, ..
        } = effect
        {
            leaf += effects.len();
            for effect in otherwise {
                add(effect, leaf);
                leaf += 1;
            }
        } else {
            add(effect, leaf);
            leaf += effect.with_triggers().len();
        }
    }
    total
}

/// `actor`'s area of `spell` placed at each of `places` strikes every enemy
/// wall it reaches and sees, once, for its instant damage. A wall takes none
/// of the area's places for units.
pub(super) fn strike_area(
    actor: usize,
    (spell, area): (SpellId, &Area),
    effects: (&[SpellEffect], usize),
    places: &[Placement],
    before: Before,
    out: &mut Outcome,
) {
    if before.layout.risen.is_empty() || area.affects == crate::area::Side::Allies {
        return;
    }
    let amount = damage_of(actor, spell, effects, before);
    if amount == 0 {
        return;
    }
    for wall in &before.layout.risen {
        if is_breakable(before.pre_combat, before.slots, actor, wall.owner)
            && places
                .iter()
                .any(|place| reaches(&area.shape, place, before.layout, wall))
        {
            out.queued.wall_blows.push(WallBlow {
                by: actor,
                owner: wall.owner,
                amount,
            });
        }
    }
}

/// Whether `shape` placed `at` covers some of `wall`'s middle line that
/// nothing else hides from where the shape starts.
fn reaches(shape: &Shape, at: &Placement, layout: &Layout, wall: &Barrier) -> bool {
    const STEP_MM: u32 = 200;
    let from = match shape {
        Shape::Circle { .. } => at.centre,
        _ => at.origin,
    };
    let middle = |a: Position, b: Position| Position {
        x: (a.x + b.x) / 2,
        z: (a.z + b.z) / 2,
    };
    let [a, b, c, d] = wall.corners;
    let (start, end) = (middle(a, b), middle(c, d));
    let steps = (crate::forced::distance(start, end) / STEP_MM).max(1) as i32;
    (0..=steps)
        .map(|step| Position {
            x: start.x + (end.x - start.x) * step / steps,
            z: start.z + (end.z - start.z) * step / steps,
        })
        .any(|point| {
            crate::area::contains(shape, at, point)
                && (from == point
                    || layout.line_of_sight_past(from, point, |other| other.owner == wall.owner))
        })
}

/// `actor`'s cast of `spell` at a unit behind `owner`'s wall strikes the
/// wall for its instant damage; nothing else of it acts.
pub(super) fn strike_cast(
    actor: usize,
    prepared: &crate::casting::PreparedCast,
    owner: usize,
    before: Before,
    out: &mut Outcome,
) {
    let before = Before {
        spent: prepared.spent,
        ..before
    };
    let amount = damage_of(
        actor,
        prepared.spell.id,
        (&prepared.spell.effects, 0),
        before,
    );
    out.queued.wall_blows.push(WallBlow {
        by: actor,
        owner,
        amount,
    });
}

/// Raises the wall of `actor`'s cast (4z, as anchors open).
pub(super) fn raise(
    actor: usize,
    spell: SpellId,
    (point, turn): (Position, u16),
    before: Before,
    out: &mut Outcome,
) {
    let wall = fits(
        before.pre_combat,
        (before.slots, before.layout),
        &out.queued.walls,
        (actor, spell),
        (point, turn),
        before.rolls.tick,
        // Its own, not the tick's: it was checked, and its cooldown keeps it
        // rare.
        &mut Looks::default(),
    );
    out.queued.walls.extend(wall.map(|wall| (actor, wall)));
}

/// Lands what the tick's combat did to walls: blows on those that stood,
/// in order, then the walls its casts raised.
pub(super) fn apply(
    fighters: &mut [Combatant],
    blows: Vec<WallBlow>,
    raised: Vec<(usize, Wall)>,
    tick: u64,
    events: &mut Vec<ArenaEvent>,
) {
    for WallBlow { by, owner, amount } in blows {
        let Some(wall) = fighters[owner].wall.as_mut() else {
            continue;
        };
        // What breaks it takes the rest; a broken one takes no more.
        let amount = amount.min(wall.health);
        if amount == 0 {
            continue;
        }
        wall.health -= amount;
        let broken = wall.health == 0;
        if broken {
            wall.ends_at = wall
                .ends_at
                .min(tick + 1 + u64::from(wall.rule().crumble_ticks));
        }
        let spell = wall.spell;
        let mut say = |change| {
            events.push(ArenaEvent::Wall {
                actor: owner,
                spell,
                change,
            });
        };
        say(WallChange::Struck { by, amount });
        if broken {
            say(WallChange::Broken { by });
        }
    }
    for (owner, wall) in raised {
        fighters[owner].wall = Some(wall);
        events.push(ArenaEvent::Wall {
            actor: owner,
            spell: wall.spell,
            change: WallChange::Raised,
        });
    }
}

impl Arena {
    /// Takes down the walls whose time is up and puts those standing on the
    /// tick to come on the layout: after every change of the tick or the
    /// fighters, so the layout always holds exactly them.
    pub(super) fn stand_walls(&mut self, events: &mut Vec<ArenaEvent>) {
        for (actor, fighter) in self.fighters.iter_mut().enumerate() {
            if let Some(wall) = fighter.wall
                && self.tick >= wall.ends_at
            {
                fighter.wall = None;
                events.push(ArenaEvent::Wall {
                    actor,
                    spell: wall.spell,
                    change: WallChange::Gone,
                });
            }
        }
        walls::set_standing(&mut self.layout, &self.fighters, self.tick);
    }

    /// Moves every living unit that stands where a wall rises (or was put
    /// into one that stands: a swap, a teleport to an anchor under it) out
    /// of it. From halfway through the rise, an even share each tick, all
    /// that is left on the last one before the wall is solid. It is no move
    /// of the unit's own and no displacement: nothing refuses it, it
    /// interrupts no cast, and it reads only the walls, the map and that
    /// unit, so a client does the same to its own fighter.
    pub(super) fn ease_out_of_walls(&mut self) {
        let next = self.tick + 1;
        let walls: Vec<(Barrier, u64)> = walls::all(&self.fighters)
            .filter(|(_, wall)| wall.rule().blocks_walking && next < wall.ends_at)
            .map(|(owner, wall)| (wall, wall.barrier(owner)))
            .filter_map(|(wall, barrier)| {
                let left = wall.solid_at.saturating_sub(self.tick).max(1);
                (left <= u64::from(wall.rule().rise_ticks.div_ceil(2)).max(1))
                    .then_some((barrier, left))
            })
            .collect();
        if walls.is_empty() {
            return;
        }
        let barriers: Vec<Barrier> = walls.iter().map(|(barrier, _)| *barrier).collect();
        for actor in 0..self.fighters.len() {
            if self.fighters[actor].health == 0 || self.is_post(actor) {
                continue;
            }
            let (at, feet) = (self.fighters[actor].position, self.fighters[actor].height);
            if let Some(left) = walls
                .iter()
                .filter(|(wall, _)| wall.contains(at, BODY_RADIUS))
                .map(|&(_, left)| left)
                .min()
            {
                self.fighters[actor].position =
                    walls::eased_out(&self.layout, &barriers, at, feet, left);
            }
        }
    }

    /// Where `actor`'s `spell` would raise its wall at `point`, turned by
    /// `turn`, now, for drawing it before the cast; `None` where the cast
    /// would be refused for the place, or for a spell that raises none.
    pub fn wall_at(
        &self,
        actor: usize,
        spell: SpellId,
        point: Position,
        turn: u16,
    ) -> Option<Barrier> {
        walls::rule_of(spell)?;
        fits(
            &self.fighters,
            (&self.slots, &self.layout),
            &[],
            (actor, spell),
            (point, turn),
            self.tick,
            &mut Looks::default(),
        )
        .map(|wall| wall.barrier(actor))
    }
}

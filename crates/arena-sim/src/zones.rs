//! Telegraphs and ground zones (ADR 0102, matrix rows M10 and M11).
//!
//! An ability whose `area` has a `delay_ms` or a `zone` leaves a
//! [`GroundArea`] with its caster when it lands: first a **telegraph** (a
//! marker that shows where the area will act, for its delay), then, if it
//! has one, a **zone** (the area's circle, lasting its duration). Each
//! fighter holds its own areas ([`crate::arena::Combatant::areas`]), at most
//! [`MAX_FIGHTER_AREAS`] and one per spell: a new cast of the spell replaces
//! the old area. The area's place is fixed when it lands (a circle's
//! centre, a cone's or line's apex and aim), unless it is centred on a
//! unit (a summon or a companion, ADR 0111): then it follows that unit,
//! never picks it, and ends unacted when it falls.
//!
//! Timing, every tick after the one it landed on, in the arena's zone step:
//!
//! - its `remaining_ticks` falls by one;
//! - a telegraph at 0 acts: the ability's effects reach the units its area
//!   picks then (inside, in sight of the centre, its side, filters and
//!   cap), and it becomes the zone (with `remaining_ticks` its duration) or
//!   ends;
//! - a zone updates who holds its slots (units of its side inside it, at
//!   most the area's `max_targets`, or that many a side with `per_side`,
//!   [`SlotOrder`]), fires `Leave`, `Enter`,
//!   `FirstEnter` and `Inside` rules, then `Tick` rules when
//!   `remaining_ticks` is a multiple of the interval, and at 0 its `End`
//!   rules, then ends.
//!
//! So a telegraph of `D` ticks acts on the `D`th tick after it landed, and a
//! zone of `N` ticks acts on the `N` ticks after it began, its `Tick` rules
//! `N / interval` times, the last on its final tick.

use serde::Deserialize;

use crate::area::Side;
use crate::arena::{Position, ground_point_in_bounds};
use crate::spells::{SpellEffect, SpellId};

/// Most areas one fighter holds at once (and most telegraphed or zone
/// abilities in one kit, which the loader checks).
pub const MAX_FIGHTER_AREAS: usize = 4;

/// Who holds a zone's slots when more units stand inside than its cap.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
pub enum SlotOrder {
    /// Every tick, the units the area's `order` puts first (nearest to the
    /// centre by default): a nearer unit takes the place of a farther one.
    #[default]
    Nearest,
    /// The first to enter keep their slots until they leave or fall; a
    /// free slot goes to the next unit by the area's order (nearest first
    /// when several enter on one tick).
    FirstIn,
}

/// When a zone rule acts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum Trigger {
    /// On each unit holding a slot, every `interval_ms` of the zone (its
    /// hits and heals are periodic, `Source::Periodic`).
    Tick,
    /// An aura on each unit holding a slot, applied when it takes the
    /// slot, kept full while it holds it, and removed when it leaves or the
    /// zone ends (unless the rule says `linger`).
    Inside,
    /// On a unit each time it takes a slot.
    Enter,
    /// On a unit the first time it takes a slot of this zone (once per
    /// cast).
    FirstEnter,
    /// On a living unit that loses its slot (it walked out, or a nearer
    /// unit took it); not when the zone ends.
    Leave,
    /// On each unit holding a slot when the zone ends.
    End,
}

/// One rule of a zone, resolved from data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZoneRule {
    pub when: Trigger,
    /// Whose units it acts on (the area's side, or narrower).
    pub affects: Side,
    /// `Inside` only: the aura runs out its own duration after the unit
    /// leaves instead of ending at once.
    pub linger: bool,
    /// `Inside` only: it acts on the unit the zone is centred on, not on
    /// the units holding its slots (Pack Oath's hound).
    pub on_anchor: bool,
    pub effects: Vec<SpellEffect>,
    /// The aura index of its first effect among the spell's leaves
    /// ([`crate::spells::Spell::leaves`]).
    pub first_leaf: usize,
}

/// A lasting zone, resolved from data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zone {
    pub duration_ticks: u32,
    /// Ticks between `Tick` rules (0 without one).
    pub interval_ticks: u32,
    pub slots: SlotOrder,
    /// The area's `max_targets` caps allies and enemies apart (a `Both`
    /// area: Bent Haven), so twice as many units may hold slots.
    pub per_side: bool,
    pub rules: Vec<ZoneRule>,
}

impl Zone {
    /// The most units that may hold its slots at once with an area capped
    /// at `max_targets`: that many, or that many a side.
    pub fn most_holders(&self, max_targets: u8) -> u32 {
        u32::from(max_targets) * if self.per_side { 2 } else { 1 }
    }
}

/// Whether an area is still a marker or already a zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stage {
    /// Waiting out its delay; it acts when `remaining_ticks` reaches 0.
    Telegraph,
    /// A lasting zone.
    Zone,
}

/// What a client draws for an area: its stage, and for a telegraph whether
/// it is in its warning phase (the data's `warn_ms`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    Telegraph,
    /// The last `warn_ms` of a telegraph: it is about to act.
    Warning,
    Zone,
}

/// A telegraph or zone on the ground, held by its caster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroundArea {
    pub spell: SpellId,
    /// A circle's centre, or a cone's or line's apex (the caster's place
    /// when it landed).
    pub centre: Position,
    /// A cone's or line's direction as a binary angle (as a facing: 0 looks
    /// along −Z); 0 for a circle.
    pub aim: u16,
    pub stage: Stage,
    /// Ticks until it acts (a telegraph) or ends (a zone): 1 to its delay
    /// or duration between ticks.
    pub remaining_ticks: u32,
    /// The units holding a zone's slots, one bit per actor.
    pub holders: u64,
    /// The units a zone's `FirstEnter` rules have reached, one bit per
    /// actor (once per cast).
    pub entered: u64,
    /// The unit it is centred on and follows (ADR 0111: around a summon or
    /// a companion): it ends, unacted, when that unit falls, and never
    /// picks it.
    pub anchor: Option<usize>,
}

impl GroundArea {
    /// The phase a client draws.
    pub fn phase(&self) -> Phase {
        match self.stage {
            Stage::Zone => Phase::Zone,
            Stage::Telegraph => {
                let warn = self
                    .spell
                    .spell()
                    .area
                    .as_ref()
                    .map_or(0, |area| area.warn_ticks);
                if self.remaining_ticks <= warn {
                    Phase::Warning
                } else {
                    Phase::Telegraph
                }
            }
        }
    }

    /// Whether `actor` holds one of the zone's slots.
    pub const fn holds(&self, actor: usize) -> bool {
        actor < 64 && self.holders & (1 << actor) != 0
    }

    /// Renumbers the units it names through `map` (a permutation), as a
    /// client renumbering seats does.
    pub fn remap_units(&mut self, mut map: impl FnMut(usize) -> usize) {
        let mut remap = |bits: u64| {
            (0..64)
                .filter(|bit| bits & (1 << bit) != 0)
                .map(&mut map)
                .filter(|&to| to < 64)
                .fold(0u64, |acc, to| acc | (1 << to))
        };
        self.holders = remap(self.holders);
        self.entered = remap(self.entered);
        self.anchor = self.anchor.map(map);
    }

    /// Whether the rules could hold this area in a roster of `roster_len`:
    /// a spell with a telegraph or zone in its stage, time left within it,
    /// the place within bounds, an aim only on a cone or line, and slots
    /// only in a zone, on the roster and within the cap.
    pub fn is_valid(&self, roster_len: usize) -> bool {
        use crate::area::Shape;
        let def = self.spell.spell();
        let Some(area) = def.area.as_ref() else {
            return false;
        };
        let directed = matches!(area.shape, Shape::Cone { .. } | Shape::Line { .. });
        let on_roster = |bits: u64| roster_len >= 64 || bits >> roster_len == 0;
        let timed = match (self.stage, &area.zone) {
            (Stage::Telegraph, _) => {
                area.delay_ticks > 0
                    && self.remaining_ticks <= area.delay_ticks
                    && self.holders == 0
                    && self.entered == 0
            }
            (Stage::Zone, Some(zone)) => {
                self.remaining_ticks <= zone.duration_ticks
                    && self.holders.count_ones() <= zone.most_holders(area.max_targets)
                    && on_roster(self.holders)
                    && on_roster(self.entered)
            }
            (Stage::Zone, None) => false,
        };
        timed
            && self.remaining_ticks > 0
            && self.anchor.is_none_or(|anchor| {
                anchor < roster_len && matches!(area.shape, Shape::Circle { .. })
            })
            && !matches!(area.shape, Shape::Chain { .. })
            // An area around anchors waits as its anchors' flares, never
            // as a telegraph (ADR 0117).
            && !area.around_anchors()
            && (directed || self.aim == 0)
            && ground_point_in_bounds(self.centre)
    }
}

impl GroundArea {
    /// Whether a `per_side` zone's holders keep each side within the
    /// area's cap (ADR 0102 amended): `ally(unit)` says whether a unit is
    /// of the owner's side. Any other area passes ([`Self::is_valid`]
    /// counts its holders).
    pub fn sides_within_cap(&self, ally: impl Fn(usize) -> bool) -> bool {
        let def = self.spell.spell();
        let Some(area) = def.area.as_ref() else {
            return true;
        };
        if !area.zone.as_ref().is_some_and(|zone| zone.per_side) {
            return true;
        }
        let mut sides = [0u32; 2];
        for unit in (0..64).filter(|&unit| self.holders & (1 << unit) != 0) {
            sides[usize::from(ally(unit))] += 1;
        }
        sides
            .iter()
            .all(|&count| count <= u32::from(area.max_targets))
    }
}

/// Whether a fighter's `areas` are ones the rules could hold: at most
/// [`MAX_FIGHTER_AREAS`], each valid, of a spell the fighter `knows`, no
/// two of one spell.
pub fn valid_areas(
    areas: &[GroundArea],
    roster_len: usize,
    knows: impl Fn(SpellId) -> bool,
) -> bool {
    areas.len() <= MAX_FIGHTER_AREAS
        && areas.iter().enumerate().all(|(index, area)| {
            area.is_valid(roster_len)
                && knows(area.spell)
                && !areas[..index].iter().any(|other| other.spell == area.spell)
        })
}

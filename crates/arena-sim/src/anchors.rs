//! Ground anchors (ADR 0117, matrix row M62): the Riftcaller's Tears.
//!
//! An anchor is a point on the ground its owner's ability opened, of a kind
//! from the data's anchor registry (`[[anchors]]` in a class file). Each
//! fighter holds its own ([`crate::arena::Combatant::anchors`]), oldest
//! first, at most [`MAX_FIGHTER_ANCHORS`]:
//!
//! - **Opening.** An `OpenAnchor` effect opens one at the cast's point, at
//!   the caster or at the target, once per cast. Past the kind's cap
//!   (raised while the owner bears a `cap_raised_by` aura, or one landing
//!   on it this tick) the owner's oldest idle anchor of the kind closes
//!   (`Replaced`); past [`MAX_FIGHTER_ANCHORS`] its oldest idle one of any
//!   kind (its oldest flaring one only when none is idle). Flaring anchors
//!   are about to close, so they neither count toward a kind's cap nor
//!   make way for a new one.
//! - **Life.** It lasts the kind's lifetime and closes (`Expired`). It
//!   closes when its owner falls (`Dropped`), unless it is flaring. Every
//!   unit, enemy or ally, hidden or not, sees every anchor and every
//!   change to one.
//! - **Use.** An ability's `anchor` rule finds the owner's anchors of a
//!   kind that are not flaring, within `within_mm` of the caster or of the
//!   target: the newest (`Newest`), or all (`All`), as the tick began,
//!   and not already used by an earlier cast this tick (each anchor serves
//!   one cast per tick, in cast order). A
//!   rule that is `required` refuses the cast (`NoAnchor`) when it finds
//!   none. A teleport `to = "Anchor"` (the caster, or with
//!   `TeleportTarget` the target) lands on the newest found; an area
//!   `AroundAnchors` acts around each found, a unit near two only by the
//!   nearest. With `consume`, a teleport's anchor closes when the unit
//!   actually moves (`Consumed`); an area's anchors close as it acts.
//! - **Flare.** An `AroundAnchors` area with a `delay_ms` makes its anchors
//!   flare (seen by everyone) for that long; then the area acts around
//!   each and they close. A flaring anchor cannot be found or expire.

use serde::Deserialize;

use crate::arena::{Position, ground_point_in_bounds};
use crate::data::CombatData;
use crate::spells::{SpellId, kit};

/// Most anchors one fighter holds at once, of every kind together.
pub const MAX_FIGHTER_ANCHORS: usize = 4;

/// Longest lifetime an anchor kind may have.
pub const MAX_ANCHOR_LIFETIME_MS: u32 = 60_000;

/// An anchor kind of the registry: its place among every class file's
/// `[[anchors]]` ([`CombatData::anchors`]), and its number on the wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AnchorKind(pub u8);
impl AnchorKind {
    /// The kind with this data id, if the data defines one.
    pub fn named(id: &str) -> Option<Self> {
        CombatData::embedded()
            .anchor_index(id)
            .map(|index| Self(index as u8))
    }

    /// How many kinds the data defines.
    pub fn count() -> usize {
        kit().anchors.len()
    }

    /// Its place in the registry.
    pub const fn index(self) -> usize {
        self.0 as usize
    }

    /// The kind numbered `index` on the wire, if the data defines one.
    pub fn from_index(index: u8) -> Option<Self> {
        (usize::from(index) < Self::count()).then_some(Self(index))
    }

    /// Its rules.
    pub fn kit(self) -> &'static AnchorKit {
        &kit().anchors[self.index()]
    }
}

/// An anchor kind's rules, from its `[[anchors]]` entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnchorKit {
    pub id: &'static str,
    pub name: &'static str,
    /// How long one lasts, whole ticks (at least 1).
    pub lifetime_ticks: u32,
    /// Most of the kind one owner holds; one more closes the oldest.
    pub cap: u32,
    /// `(spell, add)`: the cap rises by `add` while the owner bears an
    /// aura of `spell`.
    pub cap_raised_by: Vec<(SpellId, u32)>,
    /// Its look on the client (placeholder until its art).
    pub model: &'static str,
}
impl AnchorKit {
    /// The cap while bearing `auras`: raised by each `cap_raised_by`
    /// ability one of them belongs to.
    pub fn cap_with(&self, auras: &crate::auras::Auras) -> usize {
        self.cap_where(|spell| auras.iter().any(|aura| aura.spell == spell))
    }

    /// The cap raised by each `cap_raised_by` ability `raises` says the
    /// owner bears.
    pub fn cap_where(&self, raises: impl Fn(SpellId) -> bool) -> usize {
        self.cap_raised_by
            .iter()
            .filter(|(spell, _)| raises(*spell))
            .fold(self.cap, |cap, (_, add)| cap.saturating_add(*add)) as usize
    }

    /// The highest its cap can rise.
    pub fn max_cap(&self) -> usize {
        self.cap_raised_by
            .iter()
            .fold(self.cap, |cap, (_, add)| cap.saturating_add(*add)) as usize
    }
}

/// Where an `OpenAnchor` opens its anchor (data `at`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
pub enum AnchorAt {
    /// The ground point the cast names (a `Ground` ability).
    #[default]
    Point,
    /// Where the caster stands.
    Caster,
    /// Where the cast's target stands.
    Target,
}

/// Which of the anchors found an ability uses (data `pick`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
pub enum AnchorPick {
    /// The newest.
    #[default]
    Newest,
    /// Every one.
    All,
}

/// Whose place an anchor's distance is measured from (data `from`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
pub enum AnchorFrom {
    #[default]
    Caster,
    /// The cast's target (Misplace: a Tear within 20 m of it).
    Target,
}

/// What an ability does with its caster's anchors (data `anchor`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnchorUse {
    pub kind: AnchorKind,
    pub pick: AnchorPick,
    /// Only anchors within this of `from` count; 0 for any distance.
    pub within_mm: u32,
    pub from: AnchorFrom,
    /// The anchors used close: a teleport's when its unit moves, an area's
    /// as it acts.
    pub consume: bool,
    /// Refused (`NoAnchor`) when none is found.
    pub required: bool,
}

/// A flaring anchor (ADR 0117): an `AroundAnchors` area with a delay acts
/// around it when `remaining_ticks` reaches 0, and it closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Flare {
    /// The ability whose area acts.
    pub spell: SpellId,
    /// Ticks until it acts: 1 to the area's delay between ticks.
    pub remaining_ticks: u32,
}

/// An anchor on the ground, held by its owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchor {
    pub kind: AnchorKind,
    pub centre: Position,
    /// Ticks until it expires: 1 to its kind's lifetime between ticks. A
    /// flaring anchor's stands still.
    pub remaining_ticks: u32,
    pub flare: Option<Flare>,
}
impl Anchor {
    /// Whether the rules could hold this anchor: a kind a spell that
    /// `knows` opens, its lifetime left, its place within bounds, and a
    /// flare only of an `AroundAnchors` spell with a delay, within it, that
    /// `knows`. Whether its place is open floor is the layout's
    /// ([`valid_places`]).
    pub fn is_valid(&self, knows: impl Fn(SpellId) -> bool) -> bool {
        self.kind.index() < AnchorKind::count()
            && opens(self.kind, &knows)
            && self.remaining_ticks > 0
            && self.remaining_ticks <= self.kind.kit().lifetime_ticks
            && ground_point_in_bounds(self.centre)
            && self.flare.is_none_or(|flare| {
                let delay = flare_ticks(flare.spell);
                knows(flare.spell)
                    && flare.remaining_ticks > 0
                    && flare.remaining_ticks <= delay
                    && flare_kind(flare.spell) == Some(self.kind)
            })
    }

    /// Whether it may be found by an ability (it is not flaring).
    pub const fn is_idle(&self) -> bool {
        self.flare.is_none()
    }
}

/// How long `spell`'s anchors flare before its area acts: its
/// `AroundAnchors` area's delay, 0 without one.
pub fn flare_ticks(spell: SpellId) -> u32 {
    let def = spell.spell();
    match def.area.as_ref() {
        Some(area) if area.around_anchors() => area.delay_ticks,
        _ => 0,
    }
}

/// Whether a spell that `knows` opens anchors of `kind`.
pub fn opens(kind: AnchorKind, knows: impl Fn(SpellId) -> bool) -> bool {
    SpellId::all().iter().any(|&spell| {
        knows(spell)
            && spell.spell().effects.iter().any(|effect| {
                matches!(effect, crate::spells::SpellEffect::OpenAnchor { kind: opened, .. } if *opened == kind)
            })
    })
}

/// Whether every anchor of `fighters` lies on open floor of `layout`
/// (where a body could stand, a wall risen over one aside, ADR 0232):
/// where ground casts, casters and targets open them.
pub fn valid_places(layout: &crate::map::Layout, fighters: &[crate::arena::Combatant]) -> bool {
    fighters
        .iter()
        .flat_map(|fighter| &fighter.anchors)
        .all(|anchor| layout.open_floor(anchor.centre, 0))
}

/// The kind of anchor `spell` uses, if it uses any.
pub fn flare_kind(spell: SpellId) -> Option<AnchorKind> {
    spell.spell().anchor.map(|rule| rule.kind)
}

/// Whether a fighter's `anchors` are ones the rules could hold: at most
/// [`MAX_FIGHTER_ANCHORS`], each valid, no kind with more idle anchors
/// than its highest cap (flaring ones do not count toward it).
pub fn valid_anchors(anchors: &[Anchor], knows: impl Fn(SpellId) -> bool) -> bool {
    anchors.len() <= MAX_FIGHTER_ANCHORS
        && anchors.iter().all(|anchor| {
            anchor.is_valid(&knows)
                && anchors
                    .iter()
                    .filter(|a| a.kind == anchor.kind && a.is_idle())
                    .count()
                    <= anchor.kind.kit().max_cap()
        })
}

/// The places in `anchors` that `rule` finds measured from `from`: idle
/// anchors of its kind within its reach that are not `taken` (used by an
/// earlier cast this tick); for `Newest` only the newest (the last), for
/// `All` every one, oldest first.
pub fn find(anchors: &[Anchor], rule: &AnchorUse, from: Position, taken: &[Anchor]) -> Vec<usize> {
    let reach = i64::from(rule.within_mm);
    let mut found: Vec<usize> = anchors
        .iter()
        .enumerate()
        .filter(|(_, anchor)| {
            anchor.kind == rule.kind
                && anchor.is_idle()
                && !taken.contains(anchor)
                && (rule.within_mm == 0 || anchor.centre.distance_squared(from) <= reach * reach)
        })
        .map(|(index, _)| index)
        .collect();
    if rule.pick == AnchorPick::Newest && found.len() > 1 {
        found.drain(..found.len() - 1);
    }
    found
}

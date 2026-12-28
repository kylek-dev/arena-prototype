//! Ids of spells and summons, and the attack input's spell.

use super::*;

/// What a class's attack input does (ADR 0125, the user's decision
/// 2026-12-13; `attack` in its class file): a class with a weapon engages
/// its target and swings at it (ADR 0099), a caster casts its basic spell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attack {
    /// Engage the target: the weapon swings at it while it is in reach.
    Weapon,
    /// Cast this spell of the class's kit at the target.
    Spell(SpellId),
}

/// Most abilities the combat data may define in all, across every class
/// file: spell indices fit in a `u16`, and wire decoders bound their lists by
/// it before the data's own count (ADR 0093).
pub const MAX_SPELLS: usize = 1024;

/// A spell: its index in the combat data's spell list (ADR 0093). The data
/// assigns indices: class files in [`crate::data::CLASSES`] order, then each
/// file's abilities in the order written, from 0. The stable name of a spell
/// is its data id ([`Self::key`]); the index is what the rules' tables and
/// the wire use, and it is the same on every build that embeds the same data
/// (the data version names it).
///
/// The functions without a data argument read the embedded data
/// ([`CombatData::embedded`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpellId(pub(super) u16);

impl SpellId {
    /// The spell at `index` in some data's spell list. Only the loader makes
    /// these unchecked; everything else goes through [`Self::from_index`] or
    /// a lookup by id.
    pub(crate) const fn new(index: u16) -> Self {
        Self(index)
    }

    pub const fn index(self) -> usize {
        self.0 as usize
    }

    /// How many spells the embedded data defines.
    pub fn count() -> usize {
        CombatData::embedded().spell_count()
    }

    /// The default class's basic spell (its `attack`, ADR 0125): the
    /// shorthand attack of scripts and tests. A fighter's own attack input
    /// is its class's ([`ClassKit::attack`]).
    pub fn attack() -> Self {
        kit().attack
    }

    /// Every spell of the embedded data, in index order.
    pub fn all() -> &'static [Self] {
        &kit().ids
    }

    /// The embedded spell at `index`, if there is one.
    pub fn from_index(index: usize) -> Option<Self> {
        (index < Self::count()).then_some(Self(index as u16))
    }

    /// The embedded spell with data id `key`, if there is one.
    pub fn from_key(key: &str) -> Option<Self> {
        CombatData::embedded().spell_id(key)
    }

    /// The embedded spell with data id `key`.
    ///
    /// # Panics
    ///
    /// If the embedded data defines no ability `key`: for code and tests that
    /// name a spell the shipped data must have.
    #[track_caller]
    pub fn named(key: &str) -> Self {
        Self::from_key(key).unwrap_or_else(|| panic!("the combat data defines no ability `{key}`"))
    }

    /// The ability's stable id in the combat data files.
    pub fn key(self) -> &'static str {
        &CombatData::embedded().ability(self).id
    }

    /// Its spell visual's registry key (`vfx_id`, ADR 0122), if the data
    /// names one. Presentation only: the rules never read it.
    pub fn vfx_id(self) -> Option<&'static str> {
        CombatData::embedded().ability(self).vfx_id.as_deref()
    }

    /// This spell's rules, from the combat data.
    pub fn spell(self) -> &'static Spell {
        &kit().spells[self.index()]
    }

    /// Canonical rule definition for this spell in the shared arena kit.
    pub fn definition(self) -> Spell {
        self.spell().clone()
    }

    /// Whether this spell is a weapon blow (its data's `weapon` tag,
    /// ADR 0099): disarms stop weapon blows, silences stop every other
    /// spell.
    pub fn is_weapon_blow(self) -> bool {
        self.spell().is_weapon_blow()
    }

    /// Whether this spell's effects or auras may land from an area (ADR
    /// 0118): it has an area, or some area spell lands its aura
    /// (`ApplyAura`, Fume Flask's Sallow Fever). Its events on a hidden
    /// unit are withheld as an area spell's are (ADR 0112).
    pub fn lands_from_areas(self) -> bool {
        static TABLE: OnceLock<Vec<bool>> = OnceLock::new();
        let table = TABLE.get_or_init(|| {
            let mut table: Vec<bool> = SpellId::all()
                .iter()
                .map(|spell| spell.spell().area.is_some())
                .collect();
            for spell in SpellId::all() {
                let def = spell.spell();
                if def.area.is_none() {
                    continue;
                }
                for effect in def.leaves() {
                    if let SpellEffect::ApplyAura { spell: of, .. } = effect {
                        table[of.index()] = true;
                    }
                }
            }
            table
        });
        table.get(self.index()).copied().unwrap_or(false)
    }

    /// Whether this spell's teleport turns its caster to face its target
    /// (`Teleport` to `BehindTarget`, ADR 0106: Shadeslip). A client that
    /// sends its player's heading every tick adopts the turn, or its next
    /// input would turn the caster straight back.
    pub fn teleport_faces_target(self) -> bool {
        self.spell()
            .leaves()
            .into_iter()
            .any(|effect| matches!(effect, SpellEffect::Teleport { to, .. } if to.faces_target()))
    }

    /// Whether this spell is cast at a point on the floor (`Ground`,
    /// ADR 0101): a cast of it names a point and no unit.
    pub fn targets_ground(self) -> bool {
        self.spell().target == SpellTarget::Ground
    }

    /// The radius of the circle a ground spell reaches at its point, in mm
    /// (its `AtPoint` area); `None` for every other spell.
    pub fn ground_radius(self) -> Option<u32> {
        match self.spell().area.as_ref()?.shape {
            Shape::Circle {
                centre: Centre::Point,
                radius,
            } => Some(radius),
            _ => None,
        }
    }
}

/// A unit of the registry (ADR 0110): its place among every class file's
/// `[[units]]` ([`crate::data::CombatData::units`]), and its number on the
/// wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SummonId(pub u16);

impl SummonId {
    /// The unit with this data id, if the data defines one.
    pub fn named(id: &str) -> Option<Self> {
        CombatData::embedded()
            .unit_index(id)
            .map(|index| Self(index as u16))
    }

    /// How many units the data defines.
    pub fn count() -> usize {
        kit().units.len()
    }

    /// Its place in the registry.
    pub const fn index(self) -> usize {
        self.0 as usize
    }

    /// The unit numbered `index` on the wire, if the data defines one.
    pub fn from_index(index: u16) -> Option<Self> {
        (usize::from(index) < Self::count()).then_some(Self(index))
    }

    /// Its rules.
    pub fn unit(self) -> &'static UnitKit {
        &kit().units[self.index()]
    }
}

//! Spell schools and per-school interrupt lockouts (ADR 0107, slice 1.8).
//!
//! `combat.toml` lists the schools (`[[schools]]`); every ability names one
//! (`school`), or `"None"`: Break Free, and the defensives and mobility some
//! kits keep out of every school. An interrupt that stops a cast locks the
//! stopped spell's school, for the interrupting ability's lockout, on the
//! fighter that was casting: its other schools stay castable, and its
//! schoolless abilities are never locked. Each school's lock runs on its
//! own; a new lock on a school already locked keeps the longer time.
//!
//! A school marked `silence_exempt` (Martial) is not stopped by a silence,
//! and one marked `lockable = false` (Weapon) is never locked out: an
//! interrupt stops its cast and locks nothing (both decided 2026-12-12).
//! An effect may carry its own school (Crucible Blow's Radiant hit after its
//! Weapon blow): `Spell::leaf`.
//!
//! A school marked `physical` (the Gladiator's Martial, the Sunwarden's
//! Weapon, the Nightblade's Blade) makes its abilities physical or martial
//! for dispels (ADR 0105): their effects are never dispellable.
//!
//! The functions without a data argument read the embedded data
//! ([`CombatData::embedded`]).

use crate::data::CombatData;
use crate::spells::{Hindrance, Spell};

/// Most schools the combat data may define: a fighter's lockouts are one
/// timer per school, and the wire sends a school as one byte.
pub const MAX_SCHOOLS: usize = 16;

/// A spell school: its index in `combat.toml`'s `[[schools]]` list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct School(u8);

impl School {
    /// The school at `index` of some data's list. Only the loader and the
    /// lookups below make these.
    pub(crate) const fn new(index: u8) -> Self {
        Self(index)
    }

    pub const fn index(self) -> usize {
        self.0 as usize
    }

    /// How many schools the embedded data defines.
    pub fn count() -> usize {
        CombatData::embedded().rules().schools.len()
    }

    /// Every school of the embedded data, in index order.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..Self::count() as u8).map(Self)
    }

    /// The embedded school at `index`, if there is one.
    pub fn from_index(index: usize) -> Option<Self> {
        (index < Self::count()).then_some(Self(index as u8))
    }

    /// The embedded school with id `key`, if there is one.
    pub fn from_key(key: &str) -> Option<Self> {
        CombatData::embedded().school(key)
    }

    /// The embedded school with id `key`.
    ///
    /// # Panics
    ///
    /// If the embedded data defines no school `key`.
    #[track_caller]
    pub fn named(key: &str) -> Self {
        Self::from_key(key).unwrap_or_else(|| panic!("the combat data defines no school `{key}`"))
    }

    /// The school's id in `combat.toml`.
    pub fn key(self) -> &'static str {
        &CombatData::embedded().rules().schools[self.index()].id
    }

    /// Whether its abilities are physical or martial for dispels (ADR 0105).
    pub fn physical(self) -> bool {
        CombatData::embedded().rules().schools[self.index()].physical
    }

    /// Whether a silence leaves its abilities alone (Martial; decided
    /// 2026-12-12).
    pub fn silence_exempt(self) -> bool {
        CombatData::embedded().rules().schools[self.index()].silence_exempt
    }

    /// Whether an interrupt locks it (every school but Weapon; decided
    /// 2026-12-12: Disarm covers weapon blows).
    pub fn lockable(self) -> bool {
        CombatData::embedded().rules().schools[self.index()].lockable
    }
}

/// A fighter's interrupt lockouts: the ticks left on each school, 0 for a
/// school that is not locked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lockouts([u32; MAX_SCHOOLS]);

impl Lockouts {
    /// No school locked.
    pub const EMPTY: Self = Self([0; MAX_SCHOOLS]);

    /// Ticks left on `school`'s lock (0: not locked).
    pub const fn remaining(&self, school: School) -> u32 {
        self.0[school.index()]
    }

    /// Locks `school` for `ticks`, keeping a longer lock already running.
    pub fn lock(&mut self, school: School, ticks: u32) {
        let slot = &mut self.0[school.index()];
        *slot = (*slot).max(ticks);
    }

    /// Sets `school`'s lock to exactly `ticks` (a decoder's or a test's).
    pub fn set(&mut self, school: School, ticks: u32) {
        self.0[school.index()] = ticks;
    }

    /// One tick of countdown on every lock.
    pub fn decay(&mut self) {
        for ticks in &mut self.0 {
            *ticks = ticks.saturating_sub(1);
        }
    }

    /// Whether no school is locked.
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|&ticks| ticks == 0)
    }

    /// The locked schools and their ticks left, in school order.
    pub fn active(&self) -> impl Iterator<Item = (School, u32)> + '_ {
        self.0
            .iter()
            .enumerate()
            .filter(|&(_, &ticks)| ticks > 0)
            .map(|(index, &ticks)| (School(index as u8), ticks))
    }

    /// The longest lock left, 0 when none (what a nameplate shows).
    pub fn longest(&self) -> u32 {
        self.0.iter().copied().max().unwrap_or(0)
    }

    /// The school of the longest lock (the first in school order on a
    /// tie), `None` when none is locked: the school a unit frame names.
    pub fn longest_school(&self) -> Option<School> {
        self.active()
            .fold(
                None,
                |best: Option<(School, u32)>, (school, ticks)| match best {
                    Some((_, longest)) if longest >= ticks => best,
                    _ => Some((school, ticks)),
                },
            )
            .map(|(school, _)| school)
    }

    /// The lock that stops `spell`, in ticks left: its school's, 0 when the
    /// school is not locked, the spell has no school, or it is usable
    /// through a lockout (`usable_while = ["Lockout"]`).
    pub fn against(&self, spell: &Spell) -> u32 {
        match spell.school {
            Some(school) if !spell.usable_while.contains(&Hindrance::Lockout) => {
                self.remaining(school)
            }
            _ => 0,
        }
    }

    /// Whether a lock stops `spell` ([`Self::against`]).
    pub fn blocks(&self, spell: &Spell) -> bool {
        self.against(spell) > 0
    }

    /// The raw timers, one per school index (for hashing).
    pub const fn as_array(&self) -> &[u32; MAX_SCHOOLS] {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classes::Class;
    use crate::spells::SpellId;

    fn spell(school: Option<School>, usable_while: Vec<Hindrance>) -> Spell {
        Spell {
            school,
            usable_while,
            ..Spell::active(SpellId::named("pulse"), "probe", Class::DEFAULT)
        }
    }

    #[test]
    fn a_lock_stops_only_its_own_school_and_keeps_the_longer_time() {
        let (a, b) = (School::new(0), School::new(1));
        let mut locks = Lockouts::EMPTY;
        assert!(locks.is_empty());
        locks.lock(a, 60);
        locks.lock(a, 30);
        assert_eq!(locks.remaining(a), 60);
        assert_eq!(locks.remaining(b), 0);
        assert!(locks.blocks(&spell(Some(a), vec![])));
        assert!(!locks.blocks(&spell(Some(b), vec![])));
        // Schoolless spells are never locked.
        assert!(!locks.blocks(&spell(None, vec![])));
        // `Lockout` in `usable_while` goes through any school's lock.
        assert!(!locks.blocks(&spell(Some(a), vec![Hindrance::Lockout])));
        locks.lock(b, 90);
        assert_eq!(locks.active().collect::<Vec<_>>(), [(a, 60), (b, 90)]);
        assert_eq!(locks.longest(), 90);
        assert_eq!(locks.longest_school(), Some(b));
        // A tie names the first school.
        locks.lock(a, 90);
        assert_eq!(locks.longest_school(), Some(a));
        locks.set(a, 60);
        assert_eq!(Lockouts::EMPTY.longest_school(), None);
        for _ in 0..60 {
            locks.decay();
        }
        assert_eq!(locks.active().collect::<Vec<_>>(), [(b, 30)]);
        for _ in 0..40 {
            locks.decay();
        }
        assert!(locks.is_empty());
    }

    #[test]
    fn the_embedded_schools_round_trip() {
        for school in School::all() {
            assert_eq!(School::from_index(school.index()), Some(school));
            assert_eq!(School::named(school.key()), school);
        }
        assert!(School::count() <= MAX_SCHOOLS);
        assert_eq!(School::from_index(School::count()), None);
        assert_eq!(School::from_key("None"), None);
    }
}

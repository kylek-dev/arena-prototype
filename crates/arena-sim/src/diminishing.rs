//! Diminishing returns on crowd control and displacement (ADR 0098).
//!
//! Every fighter tracks each **DR kind** on its own: how many applications of
//! that kind landed on it within the current window, and how many ticks are
//! left before the window resets. The `n`th application within a window
//! lasts (or, for a displacement, moves) `steps_percent[n]` of its full
//! amount (`diminishing_returns` in `assets/data/combat.toml`; later
//! applications use the last step, which is 0: immune). The window starts
//! over from every application that lands, and resets `reset_window_ms`
//! after the last one. An application the step makes immune does not land,
//! so it neither counts nor extends the window.
//!
//! Which DR kind each crowd control belongs to is data
//! (`diminishing_returns.kinds`): controls mapped to the same kind share one
//! counter. Knockbacks, pulls and enemy teleports share the
//! [`DrKind::Displacement`] kind (slice 1.7 applies it). Each unit hit by an
//! area effect tracks its own state, like any other target.
//! `diminishing_returns.displacement` may give that kind steps and a window
//! of its own (ADR 0231).
//!
//! Timing matches auras: an application in the combat phase of tick `t`
//! sets the window to `W` ticks; the end of every tick takes one off, and the
//! counter resets at the end of the tick the window reaches 0, so the first
//! application at tick `t + W` or later is a full one again.

use serde::Deserialize;

use crate::data::{CombatRules, DiminishingReturns};

/// A diminishing-returns category: the controls (or displacements) that
/// share one counter on a target.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
pub enum DrKind {
    Stun = 0,
    Incapacitate = 1,
    Fear = 2,
    Silence = 3,
    Root = 4,
    Disarm = 5,
    /// Knockbacks, pulls and enemy teleports (slice 1.7).
    Displacement = 6,
}
impl DrKind {
    pub const ALL: [Self; DR_KINDS] = [
        Self::Stun,
        Self::Incapacitate,
        Self::Fear,
        Self::Silence,
        Self::Root,
        Self::Disarm,
        Self::Displacement,
    ];

    /// The kind with this index, if any.
    pub const fn from_index(index: u8) -> Option<Self> {
        if (index as usize) < DR_KINDS {
            Some(Self::ALL[index as usize])
        } else {
            None
        }
    }

    pub const fn index(self) -> u8 {
        self as u8
    }
}

/// How many DR kinds there are.
pub const DR_KINDS: usize = 7;

/// One DR kind's state on one fighter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct DrEntry {
    /// Applications that landed within the current window.
    pub applications: u8,
    /// Ticks until the window resets; 0 exactly when `applications` is 0.
    pub ticks_left: u32,
}

/// What one more application of a kind does under the current state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrOutcome {
    /// It lands at this percentage of its full amount (above 0).
    Lands(u32),
    /// The target is immune to this kind for the rest of the window.
    Immune,
}

/// A fighter's diminishing-returns state, one entry per [`DrKind`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Diminishing {
    entries: [DrEntry; DR_KINDS],
}
impl Diminishing {
    pub const EMPTY: Self = Self {
        entries: [DrEntry {
            applications: 0,
            ticks_left: 0,
        }; DR_KINDS],
    };

    /// The state of one kind.
    pub const fn entry(&self, kind: DrKind) -> DrEntry {
        self.entries[kind as usize]
    }

    /// Every kind with a running window, in kind order.
    pub fn active(&self) -> impl Iterator<Item = (DrKind, DrEntry)> + '_ {
        DrKind::ALL
            .into_iter()
            .zip(self.entries)
            .filter(|(_, entry)| entry.applications > 0)
    }

    pub fn is_empty(&self) -> bool {
        self.active().next().is_none()
    }

    pub fn clear(&mut self) {
        *self = Self::EMPTY;
    }

    /// Sets one kind's state as it is (for restoring and decoding; check the
    /// result with [`Self::is_valid`]).
    pub fn set(&mut self, kind: DrKind, entry: DrEntry) {
        self.entries[kind as usize] = entry;
    }

    /// What the next application of `kind` would do, without recording it.
    pub fn outcome(&self, kind: DrKind, rules: &DiminishingReturns) -> DrOutcome {
        let (steps, _) = rules.of(kind);
        let applications = usize::from(self.entry(kind).applications);
        match steps[applications.min(steps.len() - 1)] {
            0 => DrOutcome::Immune,
            percent => DrOutcome::Lands(percent),
        }
    }

    /// Applies `kind` with a full amount of `full` (ticks of crowd control,
    /// or millimetres of displacement): records the application when it
    /// lands and returns the diminished amount (rounded up), or `None` when
    /// the target is immune (nothing recorded).
    pub fn apply(&mut self, kind: DrKind, full: u32, rules: &CombatRules) -> Option<u32> {
        let dr = &rules.diminishing_returns;
        let DrOutcome::Lands(percent) = self.outcome(kind, dr) else {
            return None;
        };
        let applications = self.entry(kind).applications;
        let amount = crate::formulas::diminished(full, percent);
        if amount == 0 {
            // A full amount so small the step rounds it to nothing: it does
            // not land, and so does not count.
            return None;
        }
        self.entries[kind as usize] = DrEntry {
            applications: applications + 1,
            ticks_left: crate::data::ticks(dr.of(kind).1),
        };
        Some(amount)
    }

    /// End-of-tick decay: every running window loses a tick, and one that
    /// reaches 0 resets its kind.
    pub fn decay(&mut self) {
        for entry in &mut self.entries {
            if entry.ticks_left > 0 {
                entry.ticks_left -= 1;
                if entry.ticks_left == 0 {
                    entry.applications = 0;
                }
            }
        }
    }

    /// Whether the rules could hold this state: each kind's count is at most
    /// the number of landing steps, a window runs exactly while the count is
    /// above 0, and no window is longer than the reset window.
    pub fn is_valid(&self, rules: &DiminishingReturns) -> bool {
        DrKind::ALL
            .into_iter()
            .zip(&self.entries)
            .all(|(kind, entry)| {
                let (steps, window_ms) = rules.of(kind);
                let landing = steps.iter().filter(|&&step| step > 0).count();
                let window = crate::data::ticks(window_ms);
                usize::from(entry.applications) <= landing
                    && (entry.applications == 0) == (entry.ticks_left == 0)
                    && entry.ticks_left <= window
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::CombatData;

    fn rules() -> CombatRules {
        let mut rules = CombatData::embedded().rules().clone();
        rules.diminishing_returns.steps_percent = vec![100, 50, 0];
        rules.diminishing_returns.reset_window_ms = 1_000;
        rules
    }

    #[test]
    fn steps_count_landed_applications_and_immunity_records_nothing() {
        let rules = rules();
        let mut dr = Diminishing::EMPTY;
        assert_eq!(dr.apply(DrKind::Stun, 61, &rules), Some(61));
        assert_eq!(dr.apply(DrKind::Stun, 61, &rules), Some(31), "half, up");
        let before = dr;
        assert_eq!(dr.apply(DrKind::Stun, 61, &rules), None);
        assert_eq!(
            dr, before,
            "an immune application neither counts nor extends"
        );
        assert!(dr.is_valid(&rules.diminishing_returns));
        // Kinds are independent; displacement is a kind like the others.
        assert_eq!(dr.apply(DrKind::Root, 40, &rules), Some(40));
        assert_eq!(dr.apply(DrKind::Displacement, 8_000, &rules), Some(8_000));
        assert_eq!(dr.apply(DrKind::Displacement, 8_000, &rules), Some(4_000));
        assert_eq!(dr.apply(DrKind::Displacement, 8_000, &rules), None);
        assert_eq!(dr.entry(DrKind::Fear), DrEntry::default());
    }

    #[test]
    fn the_window_resets_its_length_after_the_last_application() {
        let rules = rules();
        let window = crate::data::ticks(1_000);
        let mut dr = Diminishing::EMPTY;
        dr.apply(DrKind::Fear, 30, &rules);
        for _ in 0..window - 1 {
            dr.decay();
        }
        assert_eq!(dr.apply(DrKind::Fear, 30, &rules), Some(15), "still within");
        for _ in 0..window - 1 {
            dr.decay();
        }
        assert_eq!(dr.entry(DrKind::Fear).ticks_left, 1);
        dr.decay();
        assert!(dr.is_empty(), "reset {window} ticks after the last one");
        assert_eq!(dr.apply(DrKind::Fear, 30, &rules), Some(30));
    }

    /// Moved once, then not again for 15 s (ADR 0231), while controls keep
    /// their own steps.
    #[test]
    fn displacement_may_have_steps_and_a_window_of_its_own() {
        let mut rules = rules();
        rules.diminishing_returns.displacement = Some(crate::data::KindReturns {
            steps_percent: vec![100, 0],
            reset_window_ms: 15_000,
        });
        let dr_rules = &rules.diminishing_returns;
        let mut dr = Diminishing::EMPTY;
        assert_eq!(dr.apply(DrKind::Displacement, 8_000, &rules), Some(8_000));
        assert_eq!(dr.apply(DrKind::Displacement, 8_000, &rules), None);
        assert_eq!(dr.apply(DrKind::Stun, 60, &rules), Some(60));
        assert_eq!(dr.apply(DrKind::Stun, 60, &rules), Some(30));
        assert!(dr.is_valid(dr_rules));
        let window = crate::data::ticks(15_000);
        for _ in 0..window - 1 {
            dr.decay();
        }
        // A refused move in between has not put it off.
        assert_eq!(dr.apply(DrKind::Displacement, 8_000, &rules), None);
        dr.decay();
        assert_eq!(dr.apply(DrKind::Displacement, 8_000, &rules), Some(8_000));
        dr.set(
            DrKind::Displacement,
            DrEntry {
                applications: 2,
                ticks_left: 1,
            },
        );
        assert!(!dr.is_valid(dr_rules), "a second one never lands");
    }

    #[test]
    fn validation_rejects_impossible_states() {
        let dr_rules = rules().diminishing_returns;
        let window = crate::data::ticks(dr_rules.reset_window_ms);
        let bad = |entry| {
            let mut dr = Diminishing::EMPTY;
            dr.set(DrKind::Silence, entry);
            dr.is_valid(&dr_rules)
        };
        assert!(bad(DrEntry {
            applications: 2,
            ticks_left: window
        }));
        assert!(!bad(DrEntry {
            applications: 3,
            ticks_left: 1
        }));
        assert!(!bad(DrEntry {
            applications: 1,
            ticks_left: 0
        }));
        assert!(!bad(DrEntry {
            applications: 0,
            ticks_left: 5
        }));
        assert!(!bad(DrEntry {
            applications: 1,
            ticks_left: window + 1
        }));
    }
}

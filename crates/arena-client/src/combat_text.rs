//! Outgoing, non-self health changes only. Positive deltas are healing.
//! Each names what dealt it (ADR 0096), so the page can say which spell.
//! A blow a shield took whole shows as "Absorbed" (ADR 0103): the rules
//! report each `Absorbed` before its hit, so the hit can tell. A blow an
//! immunity or a parry stance took shows as "Immune" or "Parry"
//! (ADR 0104).
use arena_sim::arena::Source;
use arena_sim::data::MAX_AMOUNT;

#[derive(Default)]
pub(super) struct CombatText {
    next_id: u64,
    pub entries: Vec<Entry>,
    /// This tick's absorbs not yet matched to their hit, as (actor, target,
    /// source, amount).
    absorbs: Vec<(usize, usize, Source, u32)>,
}

pub(super) struct Entry {
    pub id: u64,
    pub target: usize,
    /// Health change; 64-bit so any 32-bit amount fits with its sign.
    pub delta: i64,
    /// What dealt it, as the rules reported.
    pub source: Source,
    /// What shields took of a blow that never reached health; 0 otherwise.
    pub absorbed: u32,
    /// How the blow was avoided whole (ADR 0104); `None` for one that
    /// landed.
    pub avoided: Option<Avoided>,
    /// It struck critically (ADR 0168): the page draws it large and bold.
    pub critical: bool,
    pub age: f32,
}

/// How a blow or harmful effect did nothing (ADR 0104).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Avoided {
    /// The target is immune to it.
    Immune,
    /// The target's parry stance took it.
    Parry,
}
impl Avoided {
    /// The page's name for it.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Immune => "immune",
            Self::Parry => "parry",
        }
    }
}

impl CombatText {
    pub fn record(
        &mut self,
        actor: usize,
        target: usize,
        delta: i64,
        source: Source,
        critical: bool,
    ) {
        if delta != 0 && self.push(actor, target, delta, source, 0, None) {
            let entry = self.entries.last_mut().expect("just pushed");
            entry.critical = critical;
        }
    }

    /// `actor`'s blow or harmful effect did nothing to `target` (ADR 0104).
    pub fn avoid(&mut self, actor: usize, target: usize, source: Source, avoided: Avoided) {
        self.push(actor, target, 0, source, 0, Some(avoided));
    }

    /// A shield took `amount` of a blow; its hit follows.
    pub fn absorb(&mut self, actor: usize, target: usize, amount: u32, source: Source) {
        if actor != 0 || target == 0 || self.absorbs.len() == 32 {
            return;
        }
        match self
            .absorbs
            .iter_mut()
            .find(|(a, t, s, _)| (*a, *t, *s) == (actor, target, source))
        {
            // The page refuses more than the data's largest amount.
            Some(pending) => pending.3 = pending.3.saturating_add(amount).min(MAX_AMOUNT),
            None => self
                .absorbs
                .push((actor, target, source, amount.min(MAX_AMOUNT))),
        }
    }

    /// A hit for `damage` to health: a number, or "Absorbed" when shields
    /// took all of it.
    pub fn hit(
        &mut self,
        actor: usize,
        target: usize,
        damage: u32,
        source: Source,
        critical: bool,
    ) {
        let absorbed = self
            .absorbs
            .iter()
            .position(|&(a, t, s, _)| (a, t, s) == (actor, target, source))
            .map_or(0, |at| self.absorbs.swap_remove(at).3);
        if damage == 0 && absorbed > 0 {
            self.push(actor, target, 0, source, absorbed, None);
        } else {
            self.record(actor, target, -i64::from(damage), source, critical);
        }
    }

    /// Whether it shows (the player's own, on another unit).
    fn push(
        &mut self,
        actor: usize,
        target: usize,
        delta: i64,
        source: Source,
        absorbed: u32,
        avoided: Option<Avoided>,
    ) -> bool {
        // Practice actor 0 is local. Never infer attribution from health snapshots.
        if actor != 0 || target == 0 {
            return false;
        }
        self.next_id += 1;
        if self.entries.len() == 32 {
            self.entries.remove(0);
        }
        self.entries.push(Entry {
            id: self.next_id,
            target,
            delta,
            source,
            absorbed,
            avoided,
            critical: false,
            age: 0.0,
        });
        true
    }

    pub fn advance(&mut self, seconds: f32) {
        // Every absorb's hit came in the same tick.
        self.absorbs.clear();
        for entry in &mut self.entries {
            entry.age += seconds;
        }
        self.entries.retain(|entry| entry.age < 1.2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena_sim::spells::SpellId;

    fn pulse() -> Source {
        Source::Spell(SpellId::named("pulse"))
    }

    #[test]
    fn only_own_outgoing_damage_and_healing_survive_until_expiry() {
        let mut text = CombatText::default();
        for delta in [-25, 30] {
            text.record(1, 0, delta, pulse(), false);
            text.record(1, 2, delta, pulse(), false);
            text.record(0, 0, delta, pulse(), false);
            text.record(0, 1, delta, pulse(), false);
        }
        text.record(0, 1, 0, pulse(), false);
        assert_eq!(text.entries.len(), 2);
        assert_eq!(text.entries[0].delta, -25);
        assert_eq!(text.entries[1].delta, 30);
        assert_ne!(text.entries[0].id, text.entries[1].id);
        text.advance(0.6);
        assert_eq!(text.entries.len(), 2);
        text.advance(0.6);
        assert!(text.entries.is_empty());
        text.record(0, 1, -25, pulse(), false);
        text = CombatText::default();
        assert!(text.entries.is_empty());
    }

    #[test]
    fn a_blow_shields_took_whole_shows_as_absorbed() {
        let mut text = CombatText::default();
        // Whole: "Absorbed" with the amount, no number.
        text.absorb(0, 1, 40, pulse());
        text.absorb(0, 1, 20, pulse());
        text.hit(0, 1, 0, pulse(), false);
        // In part: the health number only.
        text.absorb(0, 2, 40, pulse());
        text.hit(0, 2, 25, pulse(), false);
        // Not the player's: nothing.
        text.absorb(1, 0, 40, pulse());
        text.hit(1, 0, 0, pulse(), false);
        let shown: Vec<_> = text
            .entries
            .iter()
            .map(|entry| (entry.target, entry.delta, entry.absorbed))
            .collect();
        assert_eq!(shown, [(1, 0, 60), (2, -25, 0)]);
        // Never past the largest amount the page accepts.
        text.absorb(0, 3, MAX_AMOUNT, pulse());
        text.absorb(0, 3, MAX_AMOUNT, pulse());
        text.hit(0, 3, 0, pulse(), false);
        assert_eq!(text.entries[2].absorbed, MAX_AMOUNT);
        // A hit for nothing without an absorb shows nothing.
        text.hit(0, 1, 0, pulse(), false);
        assert_eq!(text.entries.len(), 3);
    }

    #[test]
    fn a_blow_an_immunity_or_parry_took_names_it() {
        let mut text = CombatText::default();
        text.avoid(0, 1, pulse(), Avoided::Immune);
        text.avoid(0, 2, Source::AutoAttack, Avoided::Parry);
        // Not the player's, or on the player: nothing.
        text.avoid(1, 0, pulse(), Avoided::Immune);
        text.avoid(0, 0, pulse(), Avoided::Parry);
        let shown: Vec<_> = text
            .entries
            .iter()
            .map(|entry| (entry.target, entry.delta, entry.absorbed, entry.avoided))
            .collect();
        assert_eq!(
            shown,
            [
                (1, 0, 0, Some(Avoided::Immune)),
                (2, 0, 0, Some(Avoided::Parry))
            ]
        );
        assert_eq!(Avoided::Immune.as_str(), "immune");
        assert_eq!(Avoided::Parry.as_str(), "parry");
    }

    #[test]
    fn critical_strikes_and_heals_are_marked_and_nothing_else_is() {
        let mut text = CombatText::default();
        text.hit(0, 1, 36, pulse(), true);
        text.record(0, 2, 15, pulse(), true);
        text.hit(0, 1, 24, pulse(), false);
        // Another's, and a critical strike shields took whole.
        text.hit(1, 2, 36, pulse(), true);
        text.absorb(0, 1, 36, pulse());
        text.hit(0, 1, 0, pulse(), true);
        let shown: Vec<_> = text
            .entries
            .iter()
            .map(|entry| (entry.delta, entry.critical))
            .collect();
        assert_eq!(shown, [(-36, true), (15, true), (-24, false), (0, false)]);
    }

    #[test]
    fn bursts_are_bounded() {
        let mut text = CombatText::default();
        for _ in 0..100 {
            text.record(0, 1, -1, pulse(), false);
        }
        assert_eq!(text.entries.len(), 32);
        assert_eq!(text.entries[0].id, 69);
    }
}

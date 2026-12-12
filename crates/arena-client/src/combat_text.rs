//! Outgoing, non-self health changes only. Positive deltas are healing.
//! Each names what dealt it (ADR 0096), so the page can say which spell.
use arena_sim::arena::Source;

#[derive(Default)]
pub(super) struct CombatText {
    next_id: u64,
    pub entries: Vec<Entry>,
}

pub(super) struct Entry {
    pub id: u64,
    pub target: usize,
    /// Health change; 64-bit so any 32-bit amount fits with its sign.
    pub delta: i64,
    /// What dealt it, as the rules reported.
    pub source: Source,
    pub age: f32,
}

impl CombatText {
    pub fn record(&mut self, actor: usize, target: usize, delta: i64, source: Source) {
        // Practice actor 0 is local. Never infer attribution from health snapshots.
        if actor != 0 || target == 0 || delta == 0 {
            return;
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
            age: 0.0,
        });
    }

    pub fn advance(&mut self, seconds: f32) {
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
            text.record(1, 0, delta, pulse());
            text.record(1, 2, delta, pulse());
            text.record(0, 0, delta, pulse());
            text.record(0, 1, delta, pulse());
        }
        text.record(0, 1, 0, pulse());
        assert_eq!(text.entries.len(), 2);
        assert_eq!(text.entries[0].delta, -25);
        assert_eq!(text.entries[1].delta, 30);
        assert_ne!(text.entries[0].id, text.entries[1].id);
        text.advance(0.6);
        assert_eq!(text.entries.len(), 2);
        text.advance(0.6);
        assert!(text.entries.is_empty());
        text.record(0, 1, -25, pulse());
        text = CombatText::default();
        assert!(text.entries.is_empty());
    }

    #[test]
    fn bursts_are_bounded() {
        let mut text = CombatText::default();
        for _ in 0..100 {
            text.record(0, 1, -1, pulse());
        }
        assert_eq!(text.entries.len(), 32);
        assert_eq!(text.entries[0].id, 69);
    }
}

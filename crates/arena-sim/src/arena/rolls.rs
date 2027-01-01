//! The deterministic rolls of a tick, drawn from the match's seed.

use super::*;

/// The salt of a removal's draws: crits and resilience use 0 to 2.
const DRAW_SALT: u8 = 3;
/// The salt and key of a weapon swing's critical strike (ADR 0168): no
/// spell's roll uses the salt.
const SWING_SALT: u8 = 4;
/// The salt of a proc's chance.
pub(super) const PROC_SALT: u8 = 5;
const SWING_KEY: &[u8] = b"auto_attack";

/// What critical strikes and resilience roll from (ADR 0098): the match
/// seed and the tick. Removals that pick at random draw from it too.
#[derive(Clone, Copy, Debug)]
pub(super) struct Rolls {
    pub(super) seed: u64,
    pub(super) tick: u64,
}

impl Rolls {
    /// A roll from 0 to 99 for one hit: the same seed, tick, hit and `salt`
    /// always roll the same, independent of command order.
    pub(super) fn percent(
        self,
        actor: usize,
        target: usize,
        spell: SpellId,
        effect: usize,
        salt: u8,
    ) -> u8 {
        (self.hash(actor, target, spell, effect, salt) % 100) as u8
    }

    /// The `index`th random draw of a removal that cannot take every aura
    /// it matches (ADR 0105, changed by the user 2026-12-12): like
    /// [`Self::percent`], salted apart from crits and resilience.
    pub(super) fn draw(
        self,
        actor: usize,
        target: usize,
        spell: SpellId,
        effect: usize,
        index: u8,
    ) -> u64 {
        let mut hash = Fnv(self.hash(actor, target, spell, effect, DRAW_SALT));
        hash.write(&[index]);
        hash.0
    }

    /// Keyed on the spell's stable data id, not its index (rules 35), so
    /// abilities added to the data before it never change its rolls.
    fn hash(self, actor: usize, target: usize, spell: SpellId, effect: usize, salt: u8) -> u64 {
        self.hash_key(actor, target, spell.key().as_bytes(), effect, salt)
    }

    fn hash_key(self, actor: usize, target: usize, key: &[u8], effect: usize, salt: u8) -> u64 {
        let mut hash = Fnv(self.seed ^ 0x9e37_79b9_7f4a_7c15);
        hash.write(&self.tick.to_le_bytes());
        hash.write(&[actor as u8, target as u8, effect as u8, salt]);
        hash.write(key);
        hash.0
    }

    /// `damage` after a critical strike rolled from `hash`: by the global
    /// chance, when the data enables it (ADR 0098), and the dealer's build
    /// (`build`, in permille, ADR 0168). The roll's last two digits decide
    /// whole percents, as [`Self::percent`] does, and the next one the
    /// tenths, so a build only ever adds critical strikes.
    /// Returns the amount and whether it struck critically.
    pub(super) fn crit(
        rules: &CombatRules,
        damage: u32,
        build: u32,
        hash: impl FnOnce() -> u64,
    ) -> (u32, bool) {
        let global = if rules.crit.enabled {
            rules.crit.chance_percent * 10
        } else {
            0
        };
        let chance = global + build;
        if chance == 0 {
            return (damage, false);
        }
        let hash = hash();
        let roll = (hash % 100 * 10 + hash / 100 % 10) as u32;
        if roll < chance {
            (crate::formulas::critical_damage(rules, damage), true)
        } else {
            (damage, false)
        }
    }

    /// A weapon swing's `damage` after its critical strike (ADR 0168); a
    /// swing has no resilience roll (ADR 0098).
    pub(super) fn swing_damage(
        self,
        rules: &CombatRules,
        damage: u32,
        actor: usize,
        target: usize,
        build: u32,
    ) -> (u32, bool) {
        Self::crit(rules, damage, build, || {
            self.hash_key(actor, target, SWING_KEY, 0, SWING_SALT)
        })
    }

    /// A direct heal's `amount` after its critical strike (ADR 0168): the
    /// roll of a direct blow, with no resilience.
    pub(super) fn heal(
        self,
        rules: &CombatRules,
        amount: u32,
        (actor, target): (usize, usize),
        spell: SpellId,
        effect: usize,
        build: u32,
    ) -> (u32, bool) {
        Self::crit(rules, amount, build, || {
            self.hash(actor, target, spell, effect, 0)
        })
    }

    /// `damage` after a critical strike ([`Self::crit`]) and resilience,
    /// which rolls only when the data enables it (off by default, ADR
    /// 0098).
    pub(super) fn damage(
        self,
        rules: &CombatRules,
        damage: u32,
        (actor, target): (usize, usize),
        spell: SpellId,
        effect: usize,
        build: u32,
    ) -> (u32, bool) {
        let (mut damage, critical) = Self::crit(rules, damage, build, || {
            self.hash(actor, target, spell, effect, 0)
        });
        if rules.resilience.enabled && rules.resilience.reduction_percent > 0 {
            let chance = self.percent(actor, target, spell, effect, 1);
            let reduction = 1 + self.percent(actor, target, spell, effect, 2)
                % rules.resilience.reduction_percent;
            damage = crate::formulas::resilient_damage(rules, damage, chance, reduction);
        }
        (damage, critical)
    }
}

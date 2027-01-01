//! The state hash two sides compare.

use super::*;

impl Arena {
    /// Deterministic 64-bit FNV-1a digest of the tick, result and every
    /// fighter, for comparing a server's state with a replay or a client's
    /// prediction. The layout is fixed per match and versioned separately.
    ///
    /// A hub world's digest also covers its slots and next fighter id; a
    /// match's is exactly [`Self::hash_state`].
    pub fn state_hash(&self) -> u64 {
        let hub = (self.rules != Rules::Match).then_some((self.slots.as_slice(), self.next_id));
        Self::hash_world(self.tick, &self.fighters, self.result, hub)
    }

    /// [`Self::state_hash`] from components: a match's (`hub` `None`) is
    /// [`Self::hash_state`]; a hub world's also covers its slots and next
    /// fighter id. A server hashing what it shows of fighters (ADR 0109)
    /// passes them as shown.
    pub fn hash_world(
        tick: u64,
        fighters: &[Combatant],
        result: Option<RoundResult>,
        hub: Option<(&[Slot], u32)>,
    ) -> u64 {
        let digest = Self::hash_state(tick, fighters, result);
        let Some((slots, next_id)) = hub else {
            return digest;
        };
        let mut hash = Fnv(digest);
        hash.write(&[0x48]);
        for slot in slots {
            hash.write(&[slot.occupant as u8]);
            hash.write(&slot.id.to_le_bytes());
            hash.write(&slot.home.x.to_le_bytes());
            hash.write(&slot.home.z.to_le_bytes());
            hash.write(&slot.home_facing.to_le_bytes());
            match slot.respawn_at {
                None => hash.write(&[0]),
                Some(at) => {
                    hash.write(&[1]);
                    hash.write(&at.to_le_bytes());
                }
            }
        }
        hash.write(&next_id.to_le_bytes());
        hash.0
    }

    /// Computes [`Self::state_hash`] directly from components without needing
    /// an [`Arena`] or cloning its layout.
    pub fn hash_state(tick: u64, fighters: &[Combatant], result: Option<RoundResult>) -> u64 {
        let mut hash = Fnv::default();
        hash.write(&tick.to_le_bytes());
        hash.write(&match result {
            None => [0, 0],
            Some(RoundResult::Won { team }) => [1, team as u8],
            Some(RoundResult::Draw) => [2, 0],
            Some(RoundResult::TimeLimitDraw) => [2, 1],
        });
        for fighter in fighters {
            // The class decides the kit and the resources (ADR 0095).
            hash.write(&[fighter.class.index()]);
            for value in [
                fighter.position.x,
                fighter.position.z,
                fighter.height,
                fighter.vertical_velocity,
                fighter.momentum.x,
                fighter.momentum.z,
            ] {
                hash.write(&value.to_le_bytes());
            }
            hash.write(&fighter.health.to_le_bytes());
            let resources = fighter.resources.as_slice();
            hash.write(&[resources.len() as u8]);
            for value in resources {
                hash.write(&value.to_le_bytes());
            }
            hash.write(&fighter.gcd_remaining.to_le_bytes());
            for ticks in fighter.lockouts.as_array() {
                hash.write(&ticks.to_le_bytes());
            }
            for cd in &fighter.cooldowns {
                hash.write(&cd.to_le_bytes());
            }
            match fighter.active_cast {
                None => hash.write(&[0]),
                Some(cast) => {
                    hash.write(&[1]);
                    hash.write_spell(cast.spell);
                    match cast.target {
                        None => hash.write(&[0]),
                        Some(target) => hash.write(&[1, target as u8]),
                    }
                    hash_point(&mut hash, cast.point);
                    hash.write(&cast.remaining_ticks.to_le_bytes());
                    hash.write(&cast.total_ticks.to_le_bytes());
                }
            }
            hash.write(&fighter.facing.to_le_bytes());
            match fighter.buffered_cast {
                None => hash.write(&[0]),
                Some(buffered) => {
                    hash.write(&[1]);
                    hash.write_spell(buffered.spell);
                    match buffered.target {
                        None => hash.write(&[0]),
                        Some(target) => hash.write(&[1, target as u8]),
                    }
                    hash_point(&mut hash, buffered.point);
                    // Only when turned, so every other state hashes as before.
                    if buffered.turn != 0 {
                        hash.write(&[0x7C]);
                        hash.write(&buffered.turn.to_le_bytes());
                    }
                }
            }
            hash.write(&[fighter.auras.len() as u8]);
            for aura in fighter.auras.iter() {
                hash.write_spell(aura.spell);
                hash.write(&[aura.effect, aura.caster as u8]);
                hash.write(&aura.remaining_ticks.to_le_bytes());
                // What a shield still holds (ADR 0103).
                hash.write(&aura.amount.to_le_bytes());
            }
            // Diminishing returns (ADR 0098): every kind with a window.
            hash.write(&[fighter.diminishing.active().count() as u8]);
            for (kind, entry) in fighter.diminishing.active() {
                hash.write(&[kind.index(), entry.applications]);
                hash.write(&entry.ticks_left.to_le_bytes());
            }
            // The swing timer and the engaged enemy (ADR 0099).
            hash.write(&fighter.swing_remaining.to_le_bytes());
            match fighter.engaged {
                None => hash.write(&[0]),
                Some(engaged) => {
                    hash.write(&[1, u8::from(engaged.chosen)]);
                    hash.write(&(engaged.actor as u32).to_le_bytes());
                }
            }
            // Ground anchors (ADR 0117), only when there are some, so a
            // world without them hashes as before.
            if !fighter.anchors.is_empty() {
                hash.write(&[0xA7, fighter.anchors.len() as u8]);
                for anchor in &fighter.anchors {
                    hash.write(&[anchor.kind.0]);
                    hash.write(&anchor.centre.x.to_le_bytes());
                    hash.write(&anchor.centre.z.to_le_bytes());
                    hash.write(&anchor.remaining_ticks.to_le_bytes());
                    match anchor.flare {
                        None => hash.write(&[0]),
                        Some(flare) => {
                            hash.write(&[1]);
                            hash.write_spell(flare.spell);
                            hash.write(&flare.remaining_ticks.to_le_bytes());
                        }
                    }
                }
            }
            // Its wall (ADR 0232), likewise.
            if let Some(wall) = fighter.wall {
                hash.write(&[0x3A]);
                hash.write_spell(wall.spell);
                hash.write(&wall.centre.x.to_le_bytes());
                hash.write(&wall.centre.z.to_le_bytes());
                hash.write(&wall.aim.to_le_bytes());
                hash.write(&wall.half_length.to_le_bytes());
                hash.write(&wall.solid_at.to_le_bytes());
                hash.write(&wall.ends_at.to_le_bytes());
                hash.write(&wall.health.to_le_bytes());
            }
            // Stat points (ADR 0168), only when there are some, likewise.
            if fighter.stats != crate::stats::StatPoints::NONE {
                let stats = fighter.stats;
                hash.write(&[
                    0x57,
                    stats.cast_speed,
                    stats.crit,
                    stats.defense,
                    stats.ruin,
                ]);
            }
            // Telegraphs and zones (ADR 0102).
            hash.write(&[fighter.areas.len() as u8]);
            for area in &fighter.areas {
                hash.write_spell(area.spell);
                hash.write(&area.centre.x.to_le_bytes());
                hash.write(&area.centre.z.to_le_bytes());
                hash.write(&area.aim.to_le_bytes());
                hash.write(&[area.stage as u8]);
                hash.write(&area.remaining_ticks.to_le_bytes());
                hash.write(&area.holders.to_le_bytes());
                hash.write(&area.entered.to_le_bytes());
                // The unit it follows (ADR 0111).
                hash.write(
                    &area
                        .anchor
                        .map_or(u32::MAX, |anchor| anchor as u32)
                        .to_le_bytes(),
                );
            }
            // A timed move (ADR 0106).
            match fighter.motion {
                None => hash.write(&[0]),
                Some(motion) => {
                    hash.write(&[1, motion.kind.index(), u8::from(motion.untargetable)]);
                    hash.write_spell(motion.spell);
                    match motion.goal {
                        MotionGoal::Point(point) => {
                            hash.write(&[0]);
                            hash.write(&point.x.to_le_bytes());
                            hash.write(&point.z.to_le_bytes());
                        }
                        MotionGoal::Unit { actor, stop_mm } => {
                            hash.write(&[1]);
                            hash.write(&(actor as u32).to_le_bytes());
                            hash.write(&stop_mm.to_le_bytes());
                        }
                    }
                    hash.write(&motion.step_mm.to_le_bytes());
                    hash.write(&motion.remaining_ticks.to_le_bytes());
                }
            }
            // Resource timing (ADR 0108): holds, then the beat.
            for hold in &fighter.tempo.holds {
                hash.write(&hold.to_le_bytes());
            }
            match fighter.tempo.beat {
                None => hash.write(&[0]),
                Some(beat) => {
                    hash.write(&[1, beat.school.index() as u8]);
                    hash.write(&beat.ticks_left.to_le_bytes());
                }
            }
            // Its time left in combat (ADR 0112).
            hash.write(&fighter.tempo.combat.to_le_bytes());
            // What the rules remember (ADR 0114): nothing when empty.
            fighter.ledger.write_hash(&mut |bytes| hash.write(bytes));
            // A summon's own state (ADR 0110).
            match fighter.unit {
                None => hash.write(&[0]),
                Some(unit) => {
                    use crate::summons::Order;
                    hash.write(&[1]);
                    hash.write(&unit.kind.0.to_le_bytes());
                    hash.write(&(unit.owner as u32).to_le_bytes());
                    hash.write(&unit.born.to_le_bytes());
                    hash.write(&unit.expires.to_le_bytes());
                    let (order, aim) = match unit.order {
                        Order::Free => (0u8, 0u32),
                        Order::Attack { target } => (1, target as u32),
                        Order::Guard { ally } => (2, ally as u32),
                        Order::Hold { target } => (3, target as u32),
                    };
                    hash.write(&[order]);
                    hash.write(&aim.to_le_bytes());
                    hash.write(&unit.order_until.to_le_bytes());
                    hash.write(&unit.swing_percent.to_le_bytes());
                    match unit.focus {
                        None => hash.write(&[0]),
                        Some(focus) => {
                            hash.write(&[1]);
                            hash.write(&(focus as u32).to_le_bytes());
                        }
                    }
                }
            }
        }
        hash.0
    }
}

pub(super) struct Fnv(pub(super) u64);

impl Default for Fnv {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Fnv {
    pub(super) fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 ^= u64::from(byte);
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    /// A spell's index as a LEB128 varint: one byte below 128 (as the old
    /// `u8` spell ids hashed), so the hash of today's spells is unchanged,
    /// and no limit on how many there are (ADR 0093).
    fn write_spell(&mut self, spell: SpellId) {
        let mut index = spell.index();
        loop {
            let byte = (index & 0x7f) as u8;
            index >>= 7;
            if index == 0 {
                self.write(&[byte]);
                break;
            }
            self.write(&[byte | 0x80]);
        }
    }
}

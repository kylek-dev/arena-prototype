//! Spell cooldowns on the wire (ADR 0093), for any number of spells.
//!
//! A cooldown list is a varint count, then `(gap, ticks)` varint pairs in
//! spell index order: `gap` is how many spell indices were skipped since the
//! previous entry (the first entry's gap is its index). A snapshot lists
//! only the spells cooling down; a delta lists the spells whose cooldown did
//! not simply count down. Decoding is bounded by the number of spells the
//! receiver holds (at most `arena_sim::spells::MAX_SPELLS`): no entry may
//! name an index past them, so a list can never hold more entries than
//! spells, and nothing is allocated from the count a sender claims.

use arena_sim::spells::SpellId;
use serde::de::{DeserializeSeed, Error as _, SeqAccess, Visitor};
use serde::ser::SerializeSeq;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::DecodeError;

/// A fighter's personal cooldowns in ticks, one per spell of the combat
/// data in index order ([`SpellId::count`]). On the wire only the nonzero
/// ones, as a cooldown list; decoding refuses a zero entry (an idle spell is
/// left out, so every state has one encoding) and any index the data does
/// not define.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WireCooldowns(pub Vec<u32>);

impl std::ops::Deref for WireCooldowns {
    type Target = [u32];

    fn deref(&self) -> &[u32] {
        &self.0
    }
}

impl std::ops::DerefMut for WireCooldowns {
    fn deref_mut(&mut self) -> &mut [u32] {
        &mut self.0
    }
}

impl Default for WireCooldowns {
    /// Every spell of the embedded data ready.
    fn default() -> Self {
        Self(vec![0; SpellId::count()])
    }
}

impl Serialize for WireCooldowns {
    /// Writes the nonzero cooldowns in one pass, without allocating (the
    /// count comes first, so they are counted before).
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let count = self.0.iter().filter(|&&ticks| ticks > 0).count();
        let mut seq = serializer.serialize_seq(Some(count))?;
        let mut next = 0usize;
        for (index, &ticks) in self.0.iter().enumerate() {
            if ticks > 0 {
                let gap = u32::try_from(index - next).map_err(serde::ser::Error::custom)?;
                seq.serialize_element(&(gap, ticks))?;
                next = index + 1;
            }
        }
        seq.end()
    }
}

impl<'de> Deserialize<'de> for WireCooldowns {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut values = vec![0; SpellId::count()];
        ListSeed {
            values: &mut values,
            zero_allowed: false,
        }
        .deserialize(deserializer)?;
        Ok(Self(values))
    }
}

/// `(index, ticks)` entries, in strictly increasing index order, written as
/// a cooldown list.
pub struct CooldownList<'a>(pub &'a [(usize, u32)]);

impl Serialize for CooldownList<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        let mut next = 0usize;
        for &(index, ticks) in self.0 {
            // Entries out of index order cannot be written as gaps.
            let gap = index
                .checked_sub(next)
                .and_then(|gap| u32::try_from(gap).ok())
                .ok_or_else(|| {
                    serde::ser::Error::custom(
                        "cooldown entries must be in strictly increasing index order",
                    )
                })?;
            seq.serialize_element(&(gap, ticks))?;
            next = index + 1;
        }
        seq.end()
    }
}

/// Reads a cooldown list from the front of `bytes` into `values` (one slot
/// per spell the receiver holds), returning how many entries it held and
/// the bytes after it. A delta's list may set a cooldown to zero
/// (`zero_allowed`); a snapshot's may not.
pub fn take_cooldown_list<'a>(
    bytes: &'a [u8],
    values: &mut [u32],
    zero_allowed: bool,
) -> Result<(usize, &'a [u8]), DecodeError> {
    let mut deserializer = postcard::Deserializer::from_bytes(bytes);
    let count = ListSeed {
        values,
        zero_allowed,
    }
    .deserialize(&mut deserializer)
    .map_err(|_| DecodeError::Malformed)?;
    let rest = deserializer
        .finalize()
        .map_err(|_| DecodeError::Malformed)?;
    Ok((count, rest))
}

/// Decodes a cooldown list into `values`; its value is the entry count.
struct ListSeed<'a> {
    values: &'a mut [u32],
    zero_allowed: bool,
}

impl<'de> DeserializeSeed<'de> for ListSeed<'_> {
    type Value = usize;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<usize, D::Error> {
        deserializer.deserialize_seq(self)
    }
}

impl<'de> Visitor<'de> for ListSeed<'_> {
    type Value = usize;

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            "cooldowns of at most {} spells, in index order",
            self.values.len()
        )
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<usize, A::Error> {
        let mut next = 0usize;
        let mut count = 0usize;
        while let Some((gap, ticks)) = seq.next_element::<(u32, u32)>()? {
            // Indices only grow, so an index in range also bounds the count.
            let index = usize::try_from(gap)
                .ok()
                .and_then(|gap| next.checked_add(gap))
                .filter(|&index| index < self.values.len())
                .ok_or_else(|| A::Error::invalid_length(count + 1, &self))?;
            if ticks == 0 && !self.zero_allowed {
                return Err(A::Error::invalid_value(
                    serde::de::Unexpected::Unsigned(0),
                    &"a spell cooling down",
                ));
            }
            self.values[index] = ticks;
            next = index + 1;
            count += 1;
        }
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A synthetic kit of `n` spells with every third cooling down.
    fn kit(n: usize) -> Vec<u32> {
        (0..n)
            .map(|i| if i % 3 == 0 { 0 } else { 30 + i as u32 })
            .collect()
    }

    fn encode(values: &[u32]) -> Vec<u8> {
        let entries: Vec<_> = values
            .iter()
            .enumerate()
            .filter(|&(_, &ticks)| ticks > 0)
            .map(|(index, &ticks)| (index, ticks))
            .collect();
        postcard::to_allocvec(&CooldownList(&entries)).unwrap()
    }

    #[test]
    fn a_kit_of_more_than_32_spells_round_trips() {
        for n in [33, 40, 200, arena_sim::spells::MAX_SPELLS] {
            let values = kit(n);
            let mut bytes = encode(&values);
            bytes.push(0xEE);
            let mut decoded = vec![0; n];
            let (count, rest) = take_cooldown_list(&bytes, &mut decoded, false).unwrap();
            assert_eq!(decoded, values);
            assert_eq!(count, values.iter().filter(|&&t| t > 0).count());
            assert_eq!(rest, [0xEE]);
        }
    }

    #[test]
    fn gaps_count_skipped_spells() {
        // Spells 1, 2 and 39 of 40: gaps 1, 0 and 36; 300 is 0xAC 0x02.
        let mut values = vec![0; 40];
        values[1] = 5;
        values[2] = 300;
        values[39] = 7;
        let bytes = encode(&values);
        assert_eq!(bytes, [3, 1, 5, 0, 0xAC, 0x02, 36, 7]);
        // A delta may set a cooldown back to zero.
        let mut base = vec![9; 40];
        let (count, rest) = take_cooldown_list(&[1, 39, 0], &mut base, true).unwrap();
        assert_eq!((count, rest), (1, &[][..]));
        assert_eq!(base[39], 0);
        assert_eq!(base[38], 9);
    }

    #[test]
    fn entries_out_of_index_order_are_an_error_not_a_wrap() {
        for entries in [&[(3, 1), (2, 1)][..], &[(3, 1), (3, 1)][..]] {
            assert!(postcard::to_allocvec(&CooldownList(entries)).is_err());
        }
        assert!(postcard::to_allocvec(&CooldownList(&[(2, 1), (3, 1)])).is_ok());
    }

    #[test]
    fn malformed_and_oversized_lists_are_refused() {
        let refused = |bytes: &[u8], n: usize, zero_allowed: bool| {
            take_cooldown_list(bytes, &mut vec![0; n], zero_allowed).is_err()
        };
        // An index past the spells, directly or by gaps.
        assert!(refused(&[1, 40, 5], 40, false));
        assert!(refused(&[2, 30, 5, 9, 5], 40, false));
        // A gap that would overflow.
        assert!(refused(
            &[2, 0, 5, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F, 5],
            40,
            false
        ));
        // A zero in a snapshot's list.
        assert!(refused(&[1, 3, 0], 40, false));
        // More entries than spells, even with every byte present.
        let mut many = vec![41];
        many.extend([0, 1].repeat(41));
        assert!(refused(&many, 40, false));
        // A count claiming more than the bytes hold, and a truncated pair.
        assert!(refused(&[0xFF, 0xFF, 0xFF, 0xFF, 0x0F], 40, false));
        assert!(refused(&[1, 3], 40, false));
        assert!(refused(&[], 40, false));
        // No spells at all: only the empty list.
        assert!(!refused(&[0], 0, false));
        assert!(refused(&[1, 0, 5], 0, false));
    }
}

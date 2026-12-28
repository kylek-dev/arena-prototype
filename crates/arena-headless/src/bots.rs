//! Bot priority lists in data (ADR 0126): for each class, an ordered list of
//! rules naming an ability of its kit, whom it is used on and when, read
//! from the TOML files in `assets/data/bots/`. The policy
//! ([`crate::policy::decide`]) walks the list every tick and uses the first
//! rule whose ability is ready and whose conditions hold. The files are
//! embedded at compile time and validated once, on first use, against the
//! embedded combat data. The format and its vocabulary are in
//! `docs/BOTS.md`.
//!
//! Bot data is not combat data: it never changes the rules or their data
//! version, and the server never reads it.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use arena_sim::TICKS_PER_SECOND;
use arena_sim::anchors::AnchorKind;
use arena_sim::arena::{CastAction, Combatant, Position};
use arena_sim::auras::AuraEffect;
use arena_sim::classes::{Class, Resource};
use arena_sim::conditions::{UnitView, holds_in};
use arena_sim::data::{CombatData, Source};
use arena_sim::spells::{Control, SpellId, SpellTarget, SummonId, class_kit};
use serde::Deserialize;

use crate::policy::Rng;

mod file;
pub use file::*;
mod resolve;
pub use resolve::*;
mod conditions;
pub use conditions::*;
mod choose;
pub use choose::*;

/// Every bot file, embedded. A class with no file of its own plays the
/// list of the first class it `includes` (the melee fixture plays the test
/// class's); every class a seat may play must have one or the other.
pub const BOT_FILES: [Source<'static>; 10] = [
    Source {
        path: "assets/data/bots/gladiator.toml",
        text: include_str!("../../../assets/data/bots/gladiator.toml"),
    },
    Source {
        path: "assets/data/bots/nightblade.toml",
        text: include_str!("../../../assets/data/bots/nightblade.toml"),
    },
    Source {
        path: "assets/data/bots/plaguedoctor.toml",
        text: include_str!("../../../assets/data/bots/plaguedoctor.toml"),
    },
    Source {
        path: "assets/data/bots/sunwarden.toml",
        text: include_str!("../../../assets/data/bots/sunwarden.toml"),
    },
    Source {
        path: "assets/data/bots/necromancer.toml",
        text: include_str!("../../../assets/data/bots/necromancer.toml"),
    },
    Source {
        path: "assets/data/bots/bloodbinder.toml",
        text: include_str!("../../../assets/data/bots/bloodbinder.toml"),
    },
    Source {
        path: "assets/data/bots/tidesinger.toml",
        text: include_str!("../../../assets/data/bots/tidesinger.toml"),
    },
    Source {
        path: "assets/data/bots/test.toml",
        text: include_str!("../../../assets/data/bots/test.toml"),
    },
    Source {
        path: "assets/data/bots/riftcaller.toml",
        text: include_str!("../../../assets/data/bots/riftcaller.toml"),
    },
    Source {
        path: "assets/data/bots/wildkeeper.toml",
        text: include_str!("../../../assets/data/bots/wildkeeper.toml"),
    },
];

/// Most rules one list may hold.
pub const MAX_RULES: usize = 64;
/// Most conditions one rule may hold.
pub const MAX_CONDITIONS: usize = 8;
/// Longest wait a condition may name (`at_least_ms`).
pub const MAX_WAIT_MS: u32 = 60_000;
/// Longest distance a condition may name, in millimetres (a spell's range
/// is a `u16`).
pub const MAX_DISTANCE_MM: u32 = u16::MAX as u32;
/// Most enemies an `EnemiesWithin` may ask for (a full team).
pub const MAX_ENEMIES: u32 = arena_sim::map::MAX_TEAM as u32;

#[cfg(test)]
mod tests;

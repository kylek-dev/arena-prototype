//! Rewards and loot (ADR 0090): what a finished match earns an account
//! (experience, Marks, Glory), the luck of its loot drop, and the
//! catalogue drops come from.
//!
//! Pure: no clocks, I/O or randomness of its own. The door passes in the
//! time and a random seed, so a drop is a function of the seed and the
//! account's luck so far, and the tests can replay any of them.
//!
//! Nothing here changes a match: every item is a look (ADR 0087).

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::results::{Kind, Player, Recorded, Standing};

pub mod store;

/// Chances are in basis points: parts of 10,000.
pub const BASIS: u32 = 10_000;

/// A match shorter than this pays nothing (ADR 0087: too short to be real).
/// 15 s since 2026-12-11, at the user's request: their 1v1s often end in
/// 17–23 s, and 30 s left most of them unpaid.
pub const MIN_SECONDS: u64 = 15;

/// Experience for any rewarded match, more for a win or a draw, and for
/// the day's first win.
pub const XP_MATCH: u64 = 100;
pub const XP_WIN: u64 = 50;
pub const XP_DRAW: u64 = 25;
pub const XP_FIRST_WIN: u64 = 200;
/// Experience from level n to n + 1: `LEVEL_BASE + LEVEL_STEP × (n − 1)`.
pub const LEVEL_BASE: u64 = 1000;
pub const LEVEL_STEP: u64 = 100;

/// Marks: for any match, more for a win, a bonus for the day's first win,
/// and for a win streak, 5 more for each win in a row after the first, up
/// to 25.
pub const MARKS_MATCH: u64 = 20;
pub const MARKS_WIN: u64 = 20;
pub const MARKS_DRAW: u64 = 10;
pub const MARKS_FIRST_WIN: u64 = 100;
pub const MARKS_STREAK_STEP: u64 = 5;
pub const MARKS_STREAK_MAX: u64 = 25;

/// Glory, ranked only, under a weekly cap (weeks start on Monday, UTC).
pub const GLORY_WIN: u64 = 30;
pub const GLORY_DRAW: u64 = 15;
pub const GLORY_LOSS: u64 = 10;
pub const GLORY_WEEKLY_CAP: u64 = 1000;

/// The chance of a drop after a loss or a draw, and after a win.
pub const DROP_CHANCE: u32 = 2_500;
pub const DROP_CHANCE_WIN: u32 = 3_500;
/// After this many rewarded matches in a row without a drop, the next one
/// drops.
pub const DRY_LIMIT: u32 = 5;
/// Of drops, the share that is epic or legendary: this much at first ...
pub const EPIC_BASE: u32 = 400;
/// ... rising by this much with every rewarded match without one, and
/// back to the start when one drops.
pub const EPIC_RISE: u32 = 50;
/// One epic-or-better drop in this many is legendary.
pub const LEGENDARY_ONE_IN: u32 = 8;
/// Below epic, drops split common : uncommon : rare in these parts.
pub const LOWER_SPLIT: [u32; 3] = [60, 25, 11];
/// An epic or legendary drops within this many rewarded matches of the
/// last (198): by then every drop is one, and a drop comes at least every
/// `DRY_LIMIT + 1` matches.
pub const EPIC_AT_MOST: u32 = (BASIS - EPIC_BASE).div_ceil(EPIC_RISE) + DRY_LIMIT + 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rarity {
    Common,
    Uncommon,
    Rare,
    Epic,
    Legendary,
}

impl Rarity {
    pub const ALL: [Self; 5] = [
        Self::Common,
        Self::Uncommon,
        Self::Rare,
        Self::Epic,
        Self::Legendary,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Common => "common",
            Self::Uncommon => "uncommon",
            Self::Rare => "rare",
            Self::Epic => "epic",
            Self::Legendary => "legendary",
        }
    }

    /// Materials a duplicate salvages into.
    pub fn salvage(self) -> u64 {
        match self {
            Self::Common => 5,
            Self::Uncommon => 15,
            Self::Rare => 40,
            Self::Epic => 120,
            Self::Legendary => 400,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Dye,
    Banner,
    Title,
    /// A spell's cast, projectile and impact in a new colour, shape or
    /// particle style; the spell plays exactly the same.
    SpellLook,
    /// A light on a held weapon's blade (ADR 0150), worn on one weapon
    /// at a time; the client's visuals registry draws the same id.
    WeaponGlow,
}

impl ItemKind {
    /// Whether a player can put it to use. Nothing wears a dye, flies a
    /// banner or shows a spell look yet, so none of those drops (ADR 0198);
    /// whoever owns one keeps it.
    pub fn usable(self) -> bool {
        match self {
            Self::Title | Self::WeaponGlow => true,
            Self::Dye | Self::Banner | Self::SpellLook => false,
        }
    }
}

/// Where a title stands beside its holder's name (ADR 0151): before it
/// ("Arena Veteran Rook") or after it ("Rook the Steady").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TitlePosition {
    Prefix,
    Suffix,
}

/// One cosmetic in the catalogue.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub id: String,
    pub kind: ItemKind,
    pub rarity: Rarity,
    pub name: String,
    /// The spell a spell look restyles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spell: Option<String>,
    /// Materials the forge asks to make it (ADR 0150); none: it is not
    /// made, only dropped (or bought).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forge: Option<u64>,
    /// Sold in the cosmetic shop for money (ADR 0087): never a legendary,
    /// which only luck or the forge gives.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shop: bool,
    /// Its painted icon under `assets/icons/`, without the size and
    /// extension: `infusions/<id>` is `assets/icons/infusions/<id>-{128,256}.webp`
    /// (ADR 0150). None yet for the other kinds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// A title's place beside the name (ADR 0151): every title has one,
    /// nothing else does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<TitlePosition>,
}

/// Every item, from `economy/catalogue.json`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalogue {
    pub items: Vec<Item>,
}

impl Catalogue {
    /// The catalogue shipped with the door.
    pub fn shipped() -> &'static Catalogue {
        static SHIPPED: OnceLock<Catalogue> = OnceLock::new();
        SHIPPED.get_or_init(|| {
            serde_json::from_str(include_str!("economy/catalogue.json"))
                .expect("the shipped catalogue parses")
        })
    }

    pub fn item(&self, id: &str) -> Option<&Item> {
        self.items.iter().find(|item| item.id == id)
    }

    /// What can drop at a rarity: the items a player can use.
    pub fn drops(&self, rarity: Rarity) -> impl Iterator<Item = &Item> {
        self.items
            .iter()
            .filter(move |item| item.rarity == rarity && item.kind.usable())
    }
}

/// How an item is come by other than as a match's drop (ADR 0150).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Made at the forge from Materials.
    Forge,
    /// Bought in the cosmetic shop: paid for in money before it is
    /// granted, so it costs nothing here.
    Shop,
    /// Given outright: a season's reward, or by an admin.
    Grant,
}

impl Source {
    /// The ledger's `reason`.
    pub fn reason(self) -> &'static str {
        match self {
            Self::Forge => "forge",
            Self::Shop => "shop",
            Self::Grant => "grant",
        }
    }
}

/// What an item costs from the wallets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Price {
    pub marks: u64,
    pub glory: u64,
    pub materials: u64,
}

impl Price {
    /// Whether `progress` can pay it.
    pub fn affordable(self, progress: &Progress) -> bool {
        progress.marks >= self.marks
            && progress.glory >= self.glory
            && progress.materials >= self.materials
    }
}

/// Why an item cannot be had from a source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unavailable {
    /// No such item.
    Unknown,
    /// The forge does not make it.
    NotMade,
    /// The shop does not sell it.
    NotSold,
}

/// What `item` costs from `source`, by the catalogue.
pub fn price(catalogue: &Catalogue, item: &str, source: Source) -> Result<Price, Unavailable> {
    let item = catalogue.item(item).ok_or(Unavailable::Unknown)?;
    match source {
        Source::Forge => item
            .forge
            .map(|materials| Price {
                materials,
                ..Price::default()
            })
            .ok_or(Unavailable::NotMade),
        Source::Shop if item.shop && item.rarity != Rarity::Legendary => Ok(Price::default()),
        Source::Shop => Err(Unavailable::NotSold),
        Source::Grant => Ok(Price::default()),
    }
}

/// The weapon a glow is worn on (ADR 0150): a class's weapon in its main
/// or its off hand, `"<class id>.main"` or `"<class id>.off"`. Weapons are
/// the class's own today; a weapon look owned apart from the class would
/// take this place.
pub fn weapon_slot(text: &str) -> Option<(arena_sim::classes::Class, bool)> {
    let (class, hand) = text.split_once('.')?;
    let class = arena_sim::classes::Class::from_id(class)?;
    match hand {
        "main" => Some((class, false)),
        "off" => Some((class, true)),
        _ => None,
    }
}

/// An account's progress, wallets and luck between matches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub experience: u64,
    pub marks: u64,
    pub glory: u64,
    pub materials: u64,
    /// Rewarded matches since the last drop.
    pub dry: u32,
    /// Rewarded matches since the last epic or legendary drop.
    pub since_epic: u32,
    /// Wins in a row.
    pub streak: u32,
    /// The last UTC day (Unix days) a first-win bonus was paid.
    pub first_win_day: Option<u64>,
    /// The week `glory_this_week` counts (Monday-based weeks since 1970).
    pub glory_week: u64,
    pub glory_this_week: u64,
}

/// A level and how far into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Level {
    pub level: u32,
    /// Experience into this level, of `needed` for the next.
    pub into: u64,
    pub needed: u64,
}

impl Level {
    pub fn of(mut experience: u64) -> Self {
        let mut level = 1u32;
        loop {
            let needed = LEVEL_BASE + LEVEL_STEP * u64::from(level - 1);
            if experience < needed || level == u32::MAX {
                return Self {
                    level,
                    into: experience,
                    needed,
                };
            }
            experience -= needed;
            level += 1;
        }
    }
}

/// A drop.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drop {
    pub item: String,
    pub rarity: Rarity,
    /// Already owned: salvaged into Materials at once.
    pub duplicate: bool,
}

/// What one match paid one account.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reward {
    pub experience: u64,
    pub marks: u64,
    pub glory: u64,
    pub materials: u64,
    pub first_win: bool,
    /// Wins in a row, this one included (0 after anything but a win).
    pub streak: u32,
    /// Glory this match would have paid beyond the weekly cap.
    pub glory_capped: bool,
    pub drop: Option<Drop>,
}

/// What a rewarded match was, for its reward.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Facts {
    pub ranked: bool,
    pub standing: Standing,
    /// When it ended, Unix seconds.
    pub at: u64,
}

/// Whether `player` of `recorded` is rewarded: a logged-in player who
/// stayed to the end of a queue match (ranked or not) whose every seat was
/// taken and which lasted [`MIN_SECONDS`]. Challenges and custom matches
/// pay nothing: two friends could farm them.
pub fn rewarded(recorded: &Recorded, player: &Player) -> bool {
    recorded.kind == Kind::Queue
        && player.account.is_some()
        && !player.left
        && recorded.players.iter().all(|seat| seat.joined)
        && recorded.ticks >= MIN_SECONDS * arena_sim::TICKS_PER_SECOND
}

/// A small, well-mixed random source (SplitMix64) from one seed.
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// A number in `0..bound` (`bound` > 0).
    pub fn below(&mut self, bound: u32) -> u32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z % u64::from(bound.max(1))) as u32
    }
}

/// The share of drops (basis points) that is epic or better after
/// `since_epic` matches without one.
pub fn epic_chance(since_epic: u32) -> u32 {
    EPIC_BASE
        .saturating_add(EPIC_RISE.saturating_mul(since_epic))
        .min(BASIS)
}

/// Whether this match drops, and which rarity: a pure function of the
/// dice and the luck so far.
pub fn roll(
    won: bool,
    dry: u32,
    since_epic: u32,
    dice: &mut impl FnMut(u32) -> u32,
) -> Option<Rarity> {
    let chance = if won { DROP_CHANCE_WIN } else { DROP_CHANCE };
    // Roll even when the drop is guaranteed, so the dice move the same way.
    let lucky = dice(BASIS) < chance;
    if !(lucky || dry >= DRY_LIMIT) {
        return None;
    }
    if dice(BASIS) < epic_chance(since_epic) {
        return Some(if dice(LEGENDARY_ONE_IN) == 0 {
            Rarity::Legendary
        } else {
            Rarity::Epic
        });
    }
    let total: u32 = LOWER_SPLIT.iter().sum();
    let mut at = dice(total);
    for (rarity, part) in [Rarity::Common, Rarity::Uncommon, Rarity::Rare]
        .into_iter()
        .zip(LOWER_SPLIT)
    {
        if at < part {
            return Some(rarity);
        }
        at -= part;
    }
    Some(Rarity::Rare)
}

/// The UTC day of Unix second `at`.
pub fn day_of(at: u64) -> u64 {
    at / 86_400
}

/// The Monday-based week of Unix second `at` (1 January 1970 was a
/// Thursday).
pub fn week_of(at: u64) -> u64 {
    (day_of(at) + 3) / 7
}

/// What a rewarded match pays an account with progress `before`, and its
/// progress after. `owned` says which items it has; `seed` is the match's
/// own randomness for this account.
pub fn reward(
    facts: Facts,
    before: &Progress,
    owned: &dyn Fn(&str) -> bool,
    seed: u64,
    catalogue: &Catalogue,
) -> (Reward, Progress) {
    let won = facts.standing == Standing::Won;
    let draw = facts.standing == Standing::Draw;
    let mut after = *before;
    let mut reward = Reward::default();

    let today = day_of(facts.at);
    reward.first_win = won && before.first_win_day != Some(today);
    if reward.first_win {
        after.first_win_day = Some(today);
    }
    after.streak = if won {
        before.streak.saturating_add(1)
    } else {
        0
    };
    reward.streak = after.streak;

    reward.experience = XP_MATCH
        + if won {
            XP_WIN
        } else if draw {
            XP_DRAW
        } else {
            0
        }
        + if reward.first_win { XP_FIRST_WIN } else { 0 };
    let streak_bonus = if won && after.streak >= 2 {
        (MARKS_STREAK_STEP * u64::from(after.streak - 1)).min(MARKS_STREAK_MAX)
    } else {
        0
    };
    reward.marks = MARKS_MATCH
        + if won {
            MARKS_WIN
        } else if draw {
            MARKS_DRAW
        } else {
            0
        }
        + if reward.first_win { MARKS_FIRST_WIN } else { 0 }
        + streak_bonus;

    if facts.ranked {
        let week = week_of(facts.at);
        if before.glory_week != week {
            after.glory_week = week;
            after.glory_this_week = 0;
        }
        let earned = if won {
            GLORY_WIN
        } else if draw {
            GLORY_DRAW
        } else {
            GLORY_LOSS
        };
        let room = GLORY_WEEKLY_CAP.saturating_sub(after.glory_this_week);
        reward.glory = earned.min(room);
        reward.glory_capped = earned > room;
        after.glory_this_week += reward.glory;
    }

    let mut dice = Dice::new(seed);
    let mut roll_die = |bound| dice.below(bound);
    let rarity = roll(won, before.dry, before.since_epic, &mut roll_die);
    if let Some(rarity) = rarity {
        let choices: Vec<&Item> = catalogue.drops(rarity).collect();
        if !choices.is_empty() {
            let len = u32::try_from(choices.len()).unwrap_or(u32::MAX);
            let item = choices[roll_die(len) as usize];
            let duplicate = owned(&item.id);
            if duplicate {
                reward.materials = rarity.salvage();
            }
            reward.drop = Some(Drop {
                item: item.id.clone(),
                rarity,
                duplicate,
            });
        }
    }
    // Luck resets only on an item actually dropped (a catalogue without
    // the rolled rarity drops nothing).
    let dropped = reward.drop.as_ref().map(|drop| drop.rarity);
    after.dry = if dropped.is_some() {
        0
    } else {
        before.dry.saturating_add(1)
    };
    after.since_epic = if dropped.is_some_and(|rarity| rarity >= Rarity::Epic) {
        0
    } else {
        before.since_epic.saturating_add(1)
    };

    after.experience = before.experience.saturating_add(reward.experience);
    after.marks = before.marks.saturating_add(reward.marks);
    after.glory = before.glory.saturating_add(reward.glory);
    after.materials = before.materials.saturating_add(reward.materials);
    (reward, after)
}

#[cfg(test)]
mod tests;

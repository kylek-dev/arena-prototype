//! The classes and resources the rules know (ADR 0091, ADR 0095). Every
//! number about a class (its health, resources and kit) lives in its data
//! file, `assets/data/classes/<id>.toml`; this module only names them.

/// A class: the roster in `docs/classes/TEMPLATE.md` and the test class of
/// effect test spells. [`Self::index`] is its number on the wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Class {
    Gladiator,
    Nightblade,
    Sunwarden,
    Necromancer,
    PlagueDoctor,
    Riftcaller,
    Wildkeeper,
    Bloodbinder,
    Tidesinger,
    /// The effect test spells plus the shared 4-spell kit, for custom
    /// matches only (its data says `custom_only = true`, slice 4.1); the
    /// class the rules seat when a setup names none ([`Self::DEFAULT`]).
    Test,
    /// A test fixture (slice 1.2, ADR 0099): the shared 4-spell kit with a
    /// melee weapon, so auto attacks can be played before any melee kit is
    /// built. Its data says `fixture = true`: seats may play it, but the
    /// class picker does not list it and bots never pick it.
    TestMelee,
}

impl Class {
    /// Every class, in wire order.
    pub const ALL: [Self; 11] = [
        Self::Gladiator,
        Self::Nightblade,
        Self::Sunwarden,
        Self::Necromancer,
        Self::PlagueDoctor,
        Self::Riftcaller,
        Self::Wildkeeper,
        Self::Bloodbinder,
        Self::Tidesinger,
        Self::Test,
        Self::TestMelee,
    ];

    /// The class the rules seat when a setup names none (ADR 0095): the
    /// test class, whose kit is every spell a fighter knew before classes.
    /// Tests, the headless runner, development matches (`/dev/match`) and
    /// hub training enemies use it; players and bots never get it by
    /// default ([`Self::PLAYER_DEFAULT`]).
    pub const DEFAULT: Self = Self::Test;

    /// The class a player or bot plays until they choose one (slice 4.1 of
    /// the class kits plan, ADR 0095 amendment): the door's seats, hub
    /// worlds and browser practice. **Proposed:** the Gladiator, the first
    /// roster class and the pilot kit; the user may choose another. The
    /// data loader checks it is offered (playable, not a fixture and not
    /// custom-only).
    pub const PLAYER_DEFAULT: Self = Self::Gladiator;

    /// The class's id in combat data files (`assets/data/classes/<id>.toml`).
    pub const fn id(self) -> &'static str {
        match self {
            Self::Gladiator => "gladiator",
            Self::Nightblade => "nightblade",
            Self::Sunwarden => "sunwarden",
            Self::Necromancer => "necromancer",
            Self::PlagueDoctor => "plaguedoctor",
            Self::Riftcaller => "riftcaller",
            Self::Wildkeeper => "wildkeeper",
            Self::Bloodbinder => "bloodbinder",
            Self::Tidesinger => "tidesinger",
            Self::Test => "test",
            Self::TestMelee => "test_melee",
        }
    }

    /// A class of the roster in `docs/classes/TEMPLATE.md`, not one of the
    /// two test classes ([`Self::Test`], [`Self::TestMelee`]).
    pub const fn on_roster(self) -> bool {
        !matches!(self, Self::Test | Self::TestMelee)
    }

    /// The class a data file id names, if any.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|class| class.id() == id)
    }

    /// The class's number on the wire: its place in [`Self::ALL`].
    pub const fn index(self) -> u8 {
        self as u8
    }

    /// The class numbered `index` on the wire, if there is one.
    pub fn from_index(index: u8) -> Option<Self> {
        Self::ALL.get(usize::from(index)).copied()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    DPS,
    Healer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Resource {
    Mana,
    Energy,
    Rage,
    Toxicity,
    Momentum,
    Dread,
    Blood,
    Suffering,
    LifeEssence,
    Zeal,
    Flux,
    Cadence,
    Souls,
}

impl Resource {
    pub const ALL: [Self; 13] = [
        Self::Mana,
        Self::Energy,
        Self::Rage,
        Self::Toxicity,
        Self::Momentum,
        Self::Dread,
        Self::Blood,
        Self::Suffering,
        Self::LifeEssence,
        Self::Zeal,
        Self::Flux,
        Self::Cadence,
        Self::Souls,
    ];

    /// The resource's id in combat data files (`assets/data`).
    pub const fn name(self) -> &'static str {
        match self {
            Self::Mana => "Mana",
            Self::Energy => "Energy",
            Self::Rage => "Rage",
            Self::Toxicity => "Toxicity",
            Self::Momentum => "Momentum",
            Self::Dread => "Dread",
            Self::Blood => "Blood",
            Self::Suffering => "Suffering",
            Self::LifeEssence => "LifeEssence",
            Self::Zeal => "Zeal",
            Self::Flux => "Flux",
            Self::Cadence => "Cadence",
            Self::Souls => "Souls",
        }
    }

    /// The resource a data file names, if it exists.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|resource| resource.name() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classes_round_trip_by_id_and_index() {
        for (index, class) in Class::ALL.into_iter().enumerate() {
            assert_eq!(usize::from(class.index()), index);
            assert_eq!(Class::from_index(class.index()), Some(class));
            assert_eq!(Class::from_id(class.id()), Some(class));
        }
        assert_eq!(Class::from_index(Class::ALL.len() as u8), None);
        assert_eq!(Class::from_index(u8::MAX), None);
        assert_eq!(Class::from_id("paladin"), None);
        assert_eq!(Class::DEFAULT, Class::Test);
        assert_eq!(Class::PLAYER_DEFAULT, Class::Gladiator);
        assert!(Class::PLAYER_DEFAULT.on_roster());
        // Nine roster classes; the two test classes are not on it.
        assert_eq!(Class::ALL.iter().filter(|c| c.on_roster()).count(), 9);
        assert!(!Class::Test.on_roster() && !Class::TestMelee.on_roster());
    }

    #[test]
    fn resources_round_trip_by_name() {
        for resource in Resource::ALL {
            assert_eq!(Resource::from_name(resource.name()), Some(resource));
        }
        assert_eq!(Resource::from_name("None"), None);
    }
}

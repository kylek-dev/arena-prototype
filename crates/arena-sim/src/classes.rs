#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Class {
    Necromancer,
    PlagueDoctor,
    Gladiator,
    Nightblade,
    Bloodbinder,
    Wildkeeper,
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
}

impl Resource {
    pub const ALL: [Self; 9] = [
        Self::Mana,
        Self::Energy,
        Self::Rage,
        Self::Toxicity,
        Self::Momentum,
        Self::Dread,
        Self::Blood,
        Self::Suffering,
        Self::LifeEssence,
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
        }
    }

    /// The resource a data file names, if it exists.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|resource| resource.name() == name)
    }
}

impl Class {
    pub fn resources(&self) -> Vec<Resource> {
        match self {
            Self::Necromancer => vec![Resource::Suffering],

            Self::PlagueDoctor => vec![Resource::Mana, Resource::Toxicity],

            Self::Gladiator => vec![Resource::Momentum],

            Self::Nightblade => vec![Resource::Energy, Resource::Dread],

            Self::Bloodbinder => vec![Resource::Blood],

            Self::Wildkeeper => vec![Resource::LifeEssence],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_class_declares_at_least_one_unique_resource() {
        let all = [
            Class::Necromancer,
            Class::PlagueDoctor,
            Class::Gladiator,
            Class::Nightblade,
            Class::Bloodbinder,
            Class::Wildkeeper,
        ];
        for class in all {
            let resources = class.resources();
            assert!(!resources.is_empty(), "{class:?}");
            let unique: std::collections::BTreeSet<_> = resources.iter().copied().collect();
            assert_eq!(unique.len(), resources.len(), "{class:?}");
        }
        assert_eq!(
            Class::PlagueDoctor.resources(),
            vec![Resource::Mana, Resource::Toxicity]
        );
    }
}

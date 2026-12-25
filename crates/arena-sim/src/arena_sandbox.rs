//! The testing zone's arena (ADR 0194): a hub world of its own on any
//! layout, for local use, whose units a tester may place, hold and change.
//!
//! It runs the same tick as every other arena. What differs is asked in
//! four places only: who may act ([`Arena::acts`]), who stands fast, who
//! never falls, and [`Arena::apply_cheats`] as a tick ends. Everything here
//! refuses (`false` or `None`, and no change) on a match or a hub world, so
//! a server, which never builds one, has no cheats to call.

use super::{
    Arena, ArenaEvent, Combatant, Occupant, Position, PositionHistory, Rules, SpellId, class_kit,
    vacant_fighter,
};
use crate::auras::{Aura, AuraEffect, AuraSpec, aura_spec, landing_amount};
use crate::classes::Class;
use crate::map::Layout;
use crate::spells::{ShieldScale, SpellEffect};

/// One unit's switches in the testing zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cheats {
    /// Stands on its mark: nothing moves or turns it, and it does not act.
    pub held: bool,
    /// Never falls, and is at full health as every tick ends.
    pub unhurt: bool,
    /// Every resource is at its maximum as every tick ends.
    pub endless: bool,
    /// Nothing but the global cooldown waits: cooldowns end with the tick.
    pub ready: bool,
    /// Walking speed in percent of the rules' own.
    pub pace_percent: u32,
    /// The health a practice post out of combat returns to: full unless set.
    pub rest_health: Option<u32>,
    /// `Some`: kept in or out of combat, whatever happens.
    pub combat: Option<bool>,
}
impl Default for Cheats {
    fn default() -> Self {
        Self {
            held: false,
            unhurt: false,
            endless: false,
            ready: false,
            pace_percent: 100,
            rest_health: None,
            combat: None,
        }
    }
}

/// The testing zone's state beside the rules': one set of switches per slot.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sandbox {
    cheats: Vec<Cheats>,
}

/// The slowest and fastest a tester may walk, in percent.
pub const PACE_PERCENT: std::ops::RangeInclusive<u32> = 25..=400;

/// An aura the testing zone can put on a unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuraChoice {
    pub spell: SpellId,
    pub effect: u8,
    pub spec: AuraSpec,
}

/// Every aura of `class`'s kit that stands on its own: not a link's end, a
/// guard order's mark, or a passive's own (its passive keeps those).
pub fn aura_choices(class: Class) -> Vec<AuraChoice> {
    let mut choices = Vec::new();
    for &spell in &class_kit(class).spells {
        let def = spell.spell();
        if def.spell_type == crate::spells::SpellType::Passive {
            continue;
        }
        for effect in 0..def.leaves().len() as u8 {
            if let Some(spec) = aura_spec(spell, effect)
                && !matches!(spec.effect, AuraEffect::Link(_) | AuraEffect::Guarded)
            {
                choices.push(AuraChoice {
                    spell,
                    effect,
                    spec,
                });
            }
        }
    }
    choices
}

impl Arena {
    /// The testing zone on `layout` with one player of `class` in slot 0 at
    /// `home`. `None` for a class no seat may play or a place nobody can
    /// stand on.
    pub fn testing_zone(layout: Layout, class: Class, home: Position, facing: u16) -> Option<Self> {
        if !class_kit(class).playable || !layout.walkable(home) {
            return None;
        }
        let mut arena = Self {
            tick: 0,
            max_round_ticks: super::MAX_ROUND_TICKS,
            preparation_ticks: 0,
            layout,
            fighters: Vec::new(),
            result: None,
            position_history: PositionHistory::default(),
            rules: Rules::Hub,
            slots: Vec::new(),
            next_id: 1,
            seed: 0,
            auto_attacks: true,
            replaying: false,
            health_permille: super::health_permille(Rules::Hub),
            sandbox: Some(Box::default()),
        };
        arena.seat_unit(Occupant::Player, class, home, facing)?;
        arena.position_history.push(&arena.fighters);
        Some(arena)
    }

    /// Whether this is the testing zone.
    pub fn is_sandbox(&self) -> bool {
        self.sandbox.is_some()
    }

    /// Whether `actor` takes commands in a hub world: players, and in the
    /// testing zone its practice units that are not held.
    pub(super) fn acts(&self, actor: usize) -> bool {
        match self.slots[actor].occupant {
            Occupant::Player => true,
            Occupant::TrainingEnemy | Occupant::HealingDummy => {
                self.sandbox.is_some() && !self.cheats_of(actor).held
            }
            _ => false,
        }
    }

    /// Whether a practice post is pinned to its place: always, but in the
    /// testing zone only while held.
    pub(super) fn stands_fast(&self, actor: usize) -> bool {
        self.sandbox.is_none() || self.cheats_of(actor).held
    }

    /// Whether blows leave `actor` its last health: every practice post,
    /// held or not, and a unit made unhurt.
    pub(super) fn never_falls(&self, actor: usize) -> bool {
        self.slots
            .get(actor)
            .is_some_and(|slot| slot.occupant.is_post())
            || self.cheats_of(actor).unhurt
    }

    /// The health a training enemy out of combat returns to.
    pub(super) fn rested_health(&self, actor: usize) -> u32 {
        let full = self.fighters[actor].max_health();
        self.cheats_of(actor)
            .rest_health
            .map_or(full, |health| health.clamp(1, full))
    }

    /// `pace` percent as the testing zone changes it for `actor`.
    pub(super) fn paced(&self, actor: usize, pace: i32) -> i32 {
        match &self.sandbox {
            None => pace,
            Some(_) => pace * self.cheats_of(actor).pace_percent as i32 / 100,
        }
    }

    fn cheats_of(&self, actor: usize) -> Cheats {
        self.sandbox
            .as_ref()
            .and_then(|sandbox| sandbox.cheats.get(actor))
            .copied()
            .unwrap_or_default()
    }

    /// The tick's last step in the testing zone: what the switches keep.
    pub(super) fn apply_cheats(&mut self) {
        if self.sandbox.is_none() {
            return;
        }
        for actor in 0..self.fighters.len() {
            let cheats = self.cheats_of(actor);
            let fighter = &mut self.fighters[actor];
            if fighter.health == 0 {
                continue;
            }
            if cheats.unhurt {
                fighter.health = fighter.max_health();
            }
            if cheats.endless {
                fill(fighter);
            }
            if cheats.ready {
                fighter.cooldowns.fill(0);
            }
            match cheats.combat {
                Some(true) => fighter.tempo.combat = crate::resources::combat_ticks(),
                Some(false) => fighter.tempo.combat = 0,
                None => {}
            }
        }
    }

    /// `actor`'s switches; `None` outside the testing zone or for a slot
    /// nobody holds.
    pub fn cheats(&self, actor: usize) -> Option<Cheats> {
        self.sandboxed(actor).then(|| self.cheats_of(actor))
    }

    /// Sets `actor`'s switches. The pace is kept within [`PACE_PERCENT`].
    pub fn set_cheats(&mut self, actor: usize, cheats: Cheats) -> bool {
        if !self.sandboxed(actor) {
            return false;
        }
        let Some(sandbox) = &mut self.sandbox else {
            return false;
        };
        if sandbox.cheats.len() <= actor {
            sandbox.cheats.resize(actor + 1, Cheats::default());
        }
        sandbox.cheats[actor] = Cheats {
            pace_percent: cheats
                .pace_percent
                .clamp(*PACE_PERCENT.start(), *PACE_PERCENT.end()),
            ..cheats
        };
        // At once, not after the next tick: time may stand still.
        self.apply_cheats();
        true
    }

    /// A place emptied or taken anew: its last holder's switches are not
    /// the next one's.
    pub(super) fn forget_cheats(&mut self, actor: usize) {
        let sandbox = self.sandbox.as_mut();
        if let Some(cheats) = sandbox.and_then(|sandbox| sandbox.cheats.get_mut(actor)) {
            *cheats = Cheats::default();
        }
    }

    fn sandboxed(&self, actor: usize) -> bool {
        self.sandbox.is_some()
            && self
                .slots
                .get(actor)
                .is_some_and(|slot| slot.occupant != Occupant::Vacant)
    }

    fn seat_unit(
        &mut self,
        occupant: Occupant,
        class: Class,
        home: Position,
        facing: u16,
    ) -> Option<usize> {
        let actor = self.occupy(occupant, home, facing)?;
        self.fighters[actor] = Combatant::of_class(class, home, facing);
        self.set_cheats(actor, Cheats::default());
        Some(actor)
    }

    /// Stands a practice unit of `class` at `home`: an enemy, or an ally
    /// that is healed as the hub's healing dummies are.
    pub fn place_unit(
        &mut self,
        ally: bool,
        class: Class,
        home: Position,
        facing: u16,
    ) -> Option<usize> {
        if self.sandbox.is_none() || !class_kit(class).playable || !self.layout.walkable(home) {
            return None;
        }
        let occupant = if ally {
            Occupant::HealingDummy
        } else {
            Occupant::TrainingEnemy
        };
        let actor = self.seat_unit(occupant, class, home, facing)?;
        if ally {
            self.fighters[actor].health = 1;
        }
        Some(actor)
    }

    /// Takes a practice unit away, with whatever aimed at it, as a player
    /// leaving a hub world goes. Never the player.
    pub fn remove_unit(&mut self, actor: usize) -> Option<Vec<ArenaEvent>> {
        if !self.sandboxed(actor) || !self.slots[actor].occupant.is_post() {
            return None;
        }
        let mut events = Vec::new();
        self.vacate(actor, &mut events);
        self.fighters[actor] = vacant_fighter();
        Some(events)
    }

    /// Puts `actor` at `to`, on the floor or on the block there, at rest.
    pub fn teleport(&mut self, actor: usize, to: Position) -> bool {
        let top = self.layout.top_at(to);
        if !self.sandboxed(actor)
            || self.fighters[actor].health == 0
            || !self.layout.walkable_at(to, top)
        {
            return false;
        }
        let fighter = &mut self.fighters[actor];
        fighter.set_motion(crate::motion::Motion::standing(to));
        fighter.height = top;
        fighter.motion = None;
        self.position_history.reset_actor(actor, to);
        true
    }

    /// Sets `actor`'s health, from 1 to its most.
    pub fn set_health(&mut self, actor: usize, health: u32) -> bool {
        if !self.sandboxed(actor) {
            return false;
        }
        let fighter = &mut self.fighters[actor];
        fighter.health = health.clamp(1, fighter.max_health());
        self.slots[actor].respawn_at = None;
        true
    }

    /// Turns `actor` where it stands, a held one too.
    pub fn turn(&mut self, actor: usize, facing: u16) -> bool {
        let known = self.sandboxed(actor);
        if known {
            self.fighters[actor].facing = facing;
        }
        known
    }

    /// Sets the resource `index` of `actor`'s class, at most its most.
    pub fn set_resource(&mut self, actor: usize, index: usize, value: u32) -> bool {
        if !self.sandboxed(actor) {
            return false;
        }
        let fighter = &mut self.fighters[actor];
        let kit = class_kit(fighter.class).resources.get(index);
        let (Some(kit), Some(held)) = (kit, fighter.resources.as_mut_slice().get_mut(index)) else {
            return false;
        };
        *held = value.min(kit.max);
        true
    }

    /// Ends `actor`'s cooldowns, the global one included.
    pub fn reset_cooldowns(&mut self, actor: usize) -> bool {
        if !self.sandboxed(actor) {
            return false;
        }
        let fighter = &mut self.fighters[actor];
        fighter.cooldowns.fill(0);
        fighter.gcd_remaining = 0;
        fighter.lockouts = super::Lockouts::EMPTY;
        true
    }

    /// Starts `actor` over where it stands: a fresh fighter of its class
    /// and build, its switches kept.
    pub fn refresh_unit(&mut self, actor: usize) -> bool {
        if !self.sandboxed(actor) || self.slots[actor].occupant == Occupant::Summon {
            return false;
        }
        let old = &self.fighters[actor];
        self.fighters[actor] = Combatant {
            stats: old.stats,
            height: old.height,
            ..Combatant::of_class(old.class, old.position, old.facing)
        };
        self.fighters[actor].health = self.rested_health(actor);
        self.slots[actor].respawn_at = None;
        true
    }

    /// Lands `caster`'s aura from `spell`'s effect number `effect` on
    /// `actor` for its whole time, past immunities and diminishing returns.
    /// Refused for an aura [`aura_choices`] leaves out.
    pub fn apply_aura(&mut self, actor: usize, caster: usize, spell: SpellId, effect: u8) -> bool {
        let Some(spec) = aura_spec(spell, effect) else {
            return false;
        };
        if !self.sandboxed(actor)
            || !self.sandboxed(caster)
            || self.fighters[actor].health == 0
            || matches!(spec.effect, AuraEffect::Link(_) | AuraEffect::Guarded)
        {
            return false;
        }
        let amount = match (spec.effect, spec.hold) {
            (AuraEffect::Shield, _) => self.shield_amount(actor, caster, spell, effect),
            (AuraEffect::Stealth(_), _) => spec.duration_ticks,
            (AuraEffect::Control(_), Some(rules)) => landing_amount(rules, spec.duration_ticks),
            _ => 0,
        };
        self.fighters[actor].auras.apply(Aura {
            spell,
            effect,
            caster,
            remaining_ticks: spec.duration_ticks,
            amount,
        });
        // A cast ends under a control that takes control away, as when a
        // spell lands one.
        if matches!(spec.effect, AuraEffect::Control(control) if control.loses_control()) {
            self.fighters[actor].end_cast_early();
        }
        true
    }

    /// What `spell`'s shield holds from `caster` on `actor`, at least 1.
    fn shield_amount(&self, actor: usize, caster: usize, spell: SpellId, effect: u8) -> u32 {
        let leaves = spell.spell().leaves();
        let Some(SpellEffect::Shield { amount, scale, .. }) = leaves.get(usize::from(effect))
        else {
            return 1;
        };
        let from = &self.fighters[caster];
        let bonus = scale.map_or(0, |scale: ShieldScale| {
            scale.bonus(
                (from.health, from.max_health()),
                self.fighters[actor].max_health(),
                0,
                0,
            )
        });
        amount
            .saturating_add(bonus)
            .clamp(1, crate::data::MAX_AMOUNT)
    }

    /// Takes every aura off `actor`.
    pub fn clear_auras(&mut self, actor: usize) -> bool {
        if !self.sandboxed(actor) {
            return false;
        }
        self.fighters[actor].auras.clear();
        true
    }
}

fn fill(fighter: &mut Combatant) {
    let kits = &class_kit(fighter.class).resources;
    for (value, kit) in fighter.resources.as_mut_slice().iter_mut().zip(kits) {
        *value = kit.max;
    }
}

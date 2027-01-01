//! A loop's round: who stands where, in what state, and who casts what.

use arena_sim::anchors::{Anchor, AnchorKind};
use arena_sim::area::{Centre, Shape};
use arena_sim::arena::{ActiveCastState, ActorInput, Arena, CastAction, Position};
use arena_sim::auras::{Aura, Auras};
use arena_sim::classes::Class;
use arena_sim::data::{CombatData, PassiveEffectData};
use arena_sim::spells::{SpellCondition, SpellEffect, SpellId, SpellTarget, SpellType};
use bevy::prelude::*;

use crate::vfx_lab::{Entry, Staging, fight, horde, walls};
use crate::{Orbit, Practice};

/// Seconds after its seating that a loop whose cast raised a mirror sends
/// a blow for it to repeat.
pub(super) const FOLLOW_AT: f32 = 2.2;

/// The seconds of a loop the enemy's blows land at with [`Staging::hits`].
pub(super) const STRIKES: [f32; 5] = [2.6, 3.6, 4.5, 4.9, 6.4];

/// The enemy's blows due between two moments of the loop: Rift Bolts, drawn
/// as any hit is, that cost nothing (the loop is no fight); on a player who
/// parries (Champion's Guard), swings that are turned.
pub(super) fn strikes(practice: &mut Practice, (before, now): (f32, f32)) {
    let bolt = arena_sim::arena::Source::Spell(SpellId::named("riftcaller_rift_bolt"));
    let turns = |aura: &Aura| {
        let effect = aura.spec().map(|spec| spec.effect);
        matches!(effect, Some(arena_sim::auras::AuraEffect::Parry { .. }))
    };
    for at in STRIKES {
        if before < at && now >= at {
            if practice.arena.fighters()[0].auras.iter().any(turns) {
                let source = arena_sim::arena::Source::AutoAttack;
                crate::spell_vfx::on_parried(practice, 1, 0, source);
            } else {
                crate::show_hit(practice, 1, 0, 1_800, bolt, false);
            }
        }
    }
}

/// What the caster of a mark (Knell) strikes its bearer with meanwhile, and
/// when in the loop: the mark counts it.
const CHARGES: [(f32, &str); 4] = [
    (2.2, "marrow_shard"),
    (3.9, "soul_spike"),
    (5.4, "requiem_spike"),
    (7.6, "marrow_shard"),
];

/// The blow due between two moments of a loop that shows the mark `spell`.
pub(super) fn charges(spell: SpellId, (before, now): (f32, f32)) -> Option<SpellId> {
    let marks = |effect: &&SpellEffect| matches!(effect, SpellEffect::Mark { .. });
    spell.spell().leaves().iter().find(|leaf| marks(leaf))?;
    let due = CHARGES.iter().find(|(at, _)| before < *at && now >= *at)?;
    SpellId::from_key(due.1)
}

/// The blow a loop's caster follows with when `entry` raised a mirror
/// (Umbral Double, ADR 0111), so that its shade is seen to repeat it: the
/// first of its abilities that reaches the one it stands by.
pub(super) fn mirrored(practice: &Practice, entry: &Entry) -> Option<SpellId> {
    let fighters = practice.arena.fighters();
    let unit = fighters
        .iter()
        .filter(|fighter| fighter.health > 0)
        .find_map(|fighter| fighter.unit.filter(|unit| unit.owner == 0))?;
    let mirror = unit.kind.unit().mirror.as_ref()?;
    if fighters[0].class != entry.class {
        return None;
    }
    let apart = fighters[0]
        .position
        .distance_squared(fighters[1].position)
        .unsigned_abs();
    mirror
        .spells
        .iter()
        .copied()
        .find(|spell| u64::from(spell.definition().range).pow(2) >= apart)
}

/// A fresh round for `entry`: the caster, its enemy and an ally placed
/// for the look, with full resources.
pub(crate) fn seat(
    practice: &mut Practice,
    orbit: &mut Orbit,
    map: &arena_map::MapFile,
    entry: &Entry,
    staging: Staging,
) {
    let apart_mm = staging.apart_for(entry.spell);
    let (caster, struck) = staging.cast_by();
    let mut classes = vec![Class::PLAYER_DEFAULT; 4];
    classes[caster] = entry.class;
    // The enemy of one that opens an anchor holds one too: both sides' edges
    // are seen at once.
    let opened = opens(entry.spell).filter(|_| !staging.foe);
    // An interrupt lands only on a cast, and draws nothing without one
    // (Unthread): the one struck is of the caster's class, or a Riftcaller
    // where that one casts nothing at an enemy, and casting.
    let interrupts = entry.spell.definition().interrupt_lockout_ticks() > 0;
    let casts = [entry.class, Class::Riftcaller];
    let casts = casts.into_iter().find(|&class| timed(class).is_some());
    let cut = casts
        .filter(|_| interrupts && !staging.plain)
        .and_then(|class| Some((class, timed(class)?)));
    if opened.is_some() {
        classes[1] = entry.class;
    }
    if let Some((class, _)) = cut {
        classes[struck] = class;
    }
    let mut fresh = Practice::seated(map, classes);
    let mut fighters = fresh.arena.fighters().to_vec();
    let half = apart_mm / 2;
    let back = staging.back_mm;
    // An area round the caster reaches its enemy, or it hits nobody and
    // draws nothing (Repulse Seam).
    let enemy_z = match reach_round_caster(entry.spell) {
        Some(reach) => half - (reach * 2 / 3).max(1_500) as i32,
        None => -half,
    };
    let places = [
        Position { x: 0, z: half },
        Position { x: 0, z: enemy_z },
        Position {
            x: 2_200,
            z: half - 1_200,
        },
        // The second enemy waits well out of the way.
        Position {
            x: -14_000,
            z: -14_000,
        },
    ];
    for (fighter, place) in fighters.iter_mut().zip(places) {
        fighter.position = Position {
            z: place.z + back,
            ..place
        };
        fighter.motion = None;
    }
    if staging.fight {
        fighters[1].position.z = fighters[0].position.z - fight::APART_MM;
        fighters[2].position.x = -13_000;
    }
    if staging.stances {
        // Alone on the floor: the others watch from the side.
        for (fighter, x) in fighters[1..].iter_mut().zip([-13_000, -15_000, -17_000]) {
            fighter.position = Position { x, z: back };
        }
    }
    // Full resources, but below any threshold that would light another
    // look in every loop (Brimming) unless that look is the one shown;
    // and the enemy low enough for an execute.
    let data = CombatData::embedded();
    if let Some(class) = data.class_of(entry.class) {
        for (value, resource) in fighters[caster]
            .resources
            .as_mut_slice()
            .iter_mut()
            .zip(&class.resources)
        {
            let below = class
                .passives
                .iter()
                .flat_map(|passive| &passive.effects)
                .filter_map(|effect| match effect {
                    PassiveEffectData::Threshold {
                        resource: of,
                        at_least,
                        ability,
                        // A stance held from 0 up is no look to keep away.
                        ..
                    } if *of == resource.id && *at_least > 0 && ability != entry.spell.key() => {
                        Some(*at_least)
                    }
                    _ => None,
                })
                .min();
            *value = below.map_or(resource.max, |at| resource.max.min(at.saturating_sub(1)));
        }
    }
    if !staging.fight && staging.horde == 0 {
        // Low enough for a finisher that asks for a fifth (Decapitate); no
        // other blow may kill, which would clear what it found.
        let low = entry.spell.spell().conditions.iter().any(finisher);
        fighters[struck].health = fighters[struck].max_health() * if low { 3 } else { 5 } / 20;
        // A mark is shown with the blows that feed it: it must outlive them.
        let marks = |effect: &&SpellEffect| matches!(effect, SpellEffect::Mark { .. });
        if entry.spell.spell().leaves().iter().any(marks) {
            fighters[struck].health = fighters[struck].max_health();
        }
    }
    fighters[struck].active_cast = cut.map(|(_, spell)| {
        let total_ticks = spell.definition().cast_ticks;
        ActiveCastState {
            spell,
            target: Some(caster),
            point: None,
            remaining_ticks: total_ticks,
            total_ticks,
        }
    });
    // A heal finds its caster wounded, and a purge a Magic buff to take (a
    // Warp Mantle the enemy laid on itself), or neither would show.
    let spell = entry.spell.spell();
    let effects = spell.leaves();
    if effects
        .iter()
        .any(|effect| matches!(effect, SpellEffect::Heal { .. }))
    {
        fighters[caster].health = fighters[caster].max_health() / 2;
        // And its ally, or a heal on a friend at full health heals nothing
        // and draws nothing (Vital Offering).
        if !staging.foe {
            fighters[2].health = fighters[2].max_health() / 2;
        }
    }
    if effects
        .iter()
        .any(|effect| matches!(effect, SpellEffect::Purge { .. }))
        && let Some(mantle) = SpellId::from_key("warp_mantle")
        && let Some(auras) = Auras::from_list(&[Aura {
            spell: mantle,
            effect: 0,
            caster: struck,
            remaining_ticks: 100,
            amount: 0,
        }])
    {
        fighters[struck].auras = auras;
    }
    if !staging.plain {
        moment(&mut fighters, entry.spell, (caster, struck));
    }
    // A spell on the bond's partner (Threadwalk) finds the caster already
    // bound to its ally by Kinbond, and one that needs its friend low
    // (Opened Artery) finds the ally that low, or the rules would refuse
    // both and the loop show nothing.
    let definition = entry.spell.definition();
    if !staging.foe {
        if definition.bond_partner
            && let Some(kinbond) = SpellId::from_key("kinbond")
            && let Some(spec) = arena_sim::auras::aura_spec(kinbond, 0)
            && let Some(auras) = Auras::from_list(&[Aura {
                spell: kinbond,
                effect: 0,
                caster,
                remaining_ticks: spec.longest_ticks,
                amount: 0,
            }])
        {
            fighters[2].auras = auras;
        }
        // A swap of health finds the ally lower than the caster, and a
        // cleanse that moves harm onto its caster (Shoulder the Wound) finds
        // the ally bleeding under the enemy's Thinned Blood, or neither has
        // anything to show.
        if effects
            .iter()
            .any(|effect| matches!(effect, SpellEffect::SwapHealth { .. }))
        {
            fighters[caster].health = fighters[caster].max_health();
            fighters[2].health = fighters[2].max_health() / 4;
        }
        if effects
            .iter()
            .any(|effect| matches!(effect, SpellEffect::Cleanse { .. }))
            && let Some(thinned) = SpellId::from_key("thinned_blood")
        {
            let harm: Vec<Aura> = (0..2)
                .filter_map(|effect| {
                    let spec = arena_sim::auras::aura_spec(thinned, effect)?;
                    Some(Aura {
                        spell: thinned,
                        effect,
                        caster: struck,
                        remaining_ticks: spec.duration_ticks,
                        amount: 0,
                    })
                })
                .collect();
            if let Some(auras) = Auras::from_list(&harm) {
                fighters[2].auras = auras;
            }
        }
        for condition in &spell.conditions {
            if let SpellCondition::TargetHealthBelow(percent) = condition
                && definition.target == SpellTarget::FriendlyNotSelf
            {
                let max = fighters[2].max_health();
                fighters[2].health = max * u32::from(*percent).saturating_sub(10).max(5) / 100;
            }
        }
    }
    // A spell that uses an anchor finds one of the caster's own beside the
    // enemy; the others are shown without its glow next to theirs.
    if entry.spell.definition().anchor.is_some()
        && let Some(tear) = AnchorKind::named("tear")
    {
        fighters[caster].anchors = vec![Anchor {
            kind: tear,
            centre: Position {
                x: 3_000,
                z: back - half + 1_000,
            },
            remaining_ticks: tear.kit().lifetime_ticks,
            flare: None,
        }];
    }
    if let Some(kind) = opened {
        fighters[1].anchors = vec![Anchor {
            kind,
            centre: beside(fighters[1].position, -BESIDE_MM),
            // It opens as the round starts.
            remaining_ticks: kind.kit().lifetime_ticks,
            flare: None,
        }];
    }
    if !staging.plain && !staging.silent() {
        let near = summons_near(&fighters, entry.spell, (caster, struck));
        fighters.extend(near);
    }
    let raised = horde::raise(&fighters, entry.class, staging.horde);
    fighters.extend(raised);
    let mut facings = crate::spawn_facings(&fighters);
    if staging.silent() {
        // Along the cameras that go with it, and at the enemy.
        facings[0] = 0.0;
    }
    if staging.foe {
        // The casting enemy and the ally trade places, the enemy turned to
        // the one it strikes.
        let ahead = crate::world(places[1]) - crate::world(places[2]);
        let enemy = fighters[1].position;
        fighters[1].position = std::mem::replace(&mut fighters[2].position, enemy);
        facings[2] = facings[1];
        facings[1] = (-ahead.x).atan2(-ahead.z);
    }
    for (fighter, facing) in fighters.iter_mut().zip(&facings) {
        fighter.facing = crate::binary_angle(*facing);
    }
    match Arena::restore(fresh.arena.layout().clone(), 0, fighters, None) {
        Some(mut arena) => {
            arena.set_auto_attacks(staging.fight || staging.horde > 0);
            fresh.arena = arena;
        }
        None => warn!("the VFX lab could not place its round"),
    }
    fresh.facing = facings[0];
    fresh.facings = facings;
    fresh.previous = crate::fighter_positions(&fresh.arena);
    fresh.selected = Some(1);
    fresh.player_class = fresh.arena.fighters()[0].class;
    *practice = fresh;
    // The distance and pitch a round starts with, turned a little so the
    // caster does not stand in front of its target.
    // A far enemy is out of that view: it looks up at it, as players do.
    let start = Orbit::default();
    *orbit = Orbit {
        yaw: practice.facing + 0.2,
        pitch: if apart_mm > 13_000 { 0.42 } else { start.pitch },
        ..start
    };
}

/// The caster's summons that `spell` spends, sends or finds beside its
/// target: at the enemy's sides for one cast at it, else at the caster's.
fn summons_near(
    fighters: &[arena_sim::arena::Combatant],
    spell: SpellId,
    (caster, struck): (usize, usize),
) -> Vec<arena_sim::arena::Combatant> {
    let definition = spell.definition();
    let spent = spell.spell().summons.map(|of| of.summon);
    let burst = definition.area.and_then(|area| match area.shape {
        Shape::Circle {
            centre: Centre::Summon { kind, .. },
            ..
        } => Some(kind),
        _ => None,
    });
    let sent = spell
        .spell()
        .leaves()
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::CommandSummons { summon, .. } => Some(*summon),
            _ => None,
        });
    let Some(kind) = spent.or(burst).or(sent) else {
        return Vec::new();
    };
    let at_enemy = definition.target == SpellTarget::Enemy;
    let of = fighters[if at_enemy { struck } else { caster }].position;
    let one = |owner: usize, x, z| {
        let place = Position {
            x: of.x + x,
            z: of.z + z,
        };
        let class = fighters[owner].class;
        arena_sim::arena::Combatant::summoned(kind, owner, class, (place, 0), 0)
    };
    // A place's parity is its team's: a fallen one of the other team's
    // stands between the two.
    let mut gone = one(struck, 0, 0);
    gone.health = 0;
    let mut near = vec![
        one(caster, -1_500, 700),
        gone.clone(),
        one(caster, 1_600, 300),
    ];
    if caster % 2 != fighters.len() % 2 {
        near.insert(0, gone);
    }
    near
}

/// Whether `condition` asks for a target low on health.
fn finisher(condition: &SpellCondition) -> bool {
    match condition {
        SpellCondition::TargetHealthBelow(_) => true,
        SpellCondition::Any(of) | SpellCondition::All(of) => of.iter().any(finisher),
        _ => false,
    }
}

/// Gives `spell` the moment it does more in: a stun on the one it strikes
/// (Crowd-Pleaser), a shield there to break (Guardbreaker), or on its caster
/// the state that empowers it (Vaulting Strike).
fn moment(
    fighters: &mut [arena_sim::arena::Combatant],
    spell: SpellId,
    (caster, struck): (usize, usize),
) {
    let rules = spell.spell();
    let asks = |wanted: SpellCondition| {
        let found = |effect: &SpellEffect| matches!(effect, SpellEffect::Conditional { condition, .. } if *condition == wanted);
        rules.effects.iter().any(found)
    };
    let breaks = |effect: &&SpellEffect| matches!(effect, SpellEffect::BreakShields);
    let mut lay = |on: usize, by: usize, id: &str, amount: u32| {
        let Some(aura) = SpellId::from_key(id) else {
            return;
        };
        let laid: Vec<Aura> = (0..aura.spell().leaves().len() as u8)
            .filter_map(|effect| {
                let spec = arena_sim::auras::aura_spec(aura, effect)?;
                Some(Aura {
                    spell: aura,
                    effect,
                    caster: by,
                    remaining_ticks: spec.duration_ticks,
                    amount,
                })
            })
            .collect();
        if let Some(auras) = Auras::from_list(&laid) {
            fighters[on].auras = auras;
        }
    };
    // One that calls an aura of its caster's to hurt again finds it there.
    for leaf in rules.leaves() {
        if let SpellEffect::TickAura { spell: of } = leaf {
            lay(struck, caster, of.key(), 0);
        }
    }
    if asks(SpellCondition::TargetIsStunned) {
        lay(struck, caster, "skull_ringer", 0);
    }
    if asks(SpellCondition::Empowered) {
        lay(caster, caster, "roar_of_the_stands", 0);
    }
    if rules.leaves().iter().any(breaks) {
        lay(struck, struck, SHIELD, 6_000);
    }
}

/// The shield a lab enemy holds up for a blow that breaks shields.
const SHIELD: &str = "clotting_ward";

/// Millimetres from the enemy to where a lab cast opens an anchor.
pub(super) const BESIDE_MM: i32 = 2_400;

pub(super) fn beside(of: Position, by: i32) -> Position {
    Position {
        x: of.x + by,
        z: of.z,
    }
}

/// The kind of anchor `spell` opens at its ground point, if it does.
pub(super) fn opens(spell: SpellId) -> Option<AnchorKind> {
    use arena_sim::data::EffectData;
    let ability = CombatData::embedded().ability(spell);
    ability.effects.iter().find_map(|effect| match effect {
        EffectData::OpenAnchor { anchor, .. } => AnchorKind::named(anchor),
        _ => None,
    })
}

/// The first spell of `class` cast over time at an enemy.
pub(super) fn timed(class: Class) -> Option<SpellId> {
    let data = CombatData::embedded().class_of(class)?;
    data.abilities
        .iter()
        .filter_map(|ability| SpellId::from_key(&ability.id))
        .find(|spell| {
            let spell = spell.definition();
            spell.cast_ticks > 0 && spell.target == SpellTarget::Enemy
        })
}

/// How far an area centred on its caster reaches, if `spell` has one.
fn reach_round_caster(spell: SpellId) -> Option<u32> {
    match spell.definition().area?.shape {
        Shape::Circle {
            centre: Centre::Caster,
            radius,
        }
        | Shape::Cone { radius, .. } => Some(radius),
        Shape::Line { length, .. } => Some(length),
        _ => None,
    }
}

/// Sends `entry`'s cast through the practice round's own inputs.
pub(super) fn cast(practice: &mut Practice, entry: &Entry, staging: Staging) {
    // A passive's look shows from its state alone (Brimming).
    if entry.spell.spell().spell_type == SpellType::Passive {
        return;
    }
    if staging.foe {
        return foe_casts(practice, entry.spell, staging);
    }
    match entry.spell.definition().target {
        SpellTarget::Ground => {
            let enemy = practice.arena.fighters()[1].position;
            if arena_sim::walls::rule_of(entry.spell).is_some() {
                let (point, turn) = walls::aimed(enemy, staging);
                practice.cast_at = Some((entry.spell, point, turn));
                return;
            }
            // An anchor beside the enemy, not inside it.
            let aside = if opens(entry.spell).is_some() {
                BESIDE_MM
            } else {
                0
            };
            practice.cast_at = Some((entry.spell, beside(enemy, aside), 0));
        }
        SpellTarget::FriendlyNotSelf => {
            practice.selected = Some(2);
            practice.cast = Some(entry.spell);
        }
        SpellTarget::Friendly if staging.ally => {
            practice.selected = Some(2);
            practice.cast = Some(entry.spell);
        }
        SpellTarget::Friendly | SpellTarget::SelfTarget => {
            practice.selected = Some(0);
            practice.cast = Some(entry.spell);
        }
        SpellTarget::NoTarget => {}
        _ => {
            practice.selected = Some(1);
            practice.cast = Some(entry.spell);
        }
    }
}

/// The enemy's cast of `spell`: practice sends only the player's inputs, so
/// this plays one tick of its own with the enemy's.
fn foe_casts(practice: &mut Practice, spell: SpellId, staging: Staging) {
    let (caster, struck) = staging.cast_by();
    let cast = |target| CastAction::Cast {
        spell,
        target: Some(target),
    };
    let action = match spell.definition().target {
        SpellTarget::Ground => {
            let at = practice.arena.fighters()[struck].position;
            let (point, turn) = match arena_sim::walls::rule_of(spell) {
                Some(_) => walls::aimed(at, staging),
                None => (at, 0),
            };
            CastAction::CastAt { spell, point, turn }
        }
        SpellTarget::FriendlyNotSelf => cast(3),
        SpellTarget::Friendly | SpellTarget::SelfTarget | SpellTarget::NoTarget => cast(caster),
        _ => cast(struck),
    };
    let mut inputs = [ActorInput::default(); 2];
    inputs[caster].action = Some(action);
    let events = practice.arena.advance(&inputs);
    crate::apply_practice_events(practice, events);
}

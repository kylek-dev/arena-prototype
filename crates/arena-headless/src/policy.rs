//! Deterministic bot RNG and combat decision policy shared between
//! `arena-headless` (zero-network balance simulations) and `arena-bot`
//! (networked server stress runs).

use std::time::Duration;

use arena_sim::arena::{ActorInput, Axes, CastAction, Combatant, Position, attack_range};
use arena_sim::auras::AuraEffect;
use arena_sim::spells::{Attack, Control, SpellId};

use crate::bots::{BotData, Choice, View, choose, pick};

/// Small deterministic generator (`xorshift64*`), so headless and bot runs
/// can be repeated bit-for-bit from the same seed.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        // Never zero, and different seeds diverge immediately.
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniform in `[0, 1)`.
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Uniform duration in `[0, limit)`.
    pub fn below(&mut self, limit: Duration) -> Duration {
        limit.mul_f64(self.unit())
    }
}

/// What one bot remembers between its decisions: the policy's only state,
/// kept by whoever drives the bot, one per actor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Memory {
    /// The tick the bot first saw itself lose control (stunned,
    /// incapacitated or feared), while it still has.
    pub lost_control_since: Option<u64>,
    /// The match's preparation phase in ticks (ADR 0119), set by whoever
    /// drives the bot (from `Welcome` or the arena); 0 for none. Before it
    /// ends the bot only buffs itself ([`prepare`]).
    pub preparation_ticks: u64,
    /// The middle of the map's floor ([`arena_sim::map::Layout::centre`]),
    /// set by whoever drives the bot: with nobody in sight the bot walks
    /// there. `None`: it stands.
    pub centre: Option<Position>,
}

impl Memory {
    /// A memory for a bot on `layout` (its floor's centre).
    pub fn on(layout: &arena_sim::map::Layout) -> Self {
        Self {
            centre: Some(layout.centre()),
            ..Self::default()
        }
    }
}

/// Computes one tick of bot intent for `actor` from authoritative fighter
/// state. Bots chase the nearest standing enemy, strafe at close range (a
/// bot whose class has a weapon closes to melee reach first, so its swings
/// land; ADR 0099), face their target and jump occasionally. Each tick a
/// bot walks its class's priority list (ADR 0126, `assets/data/bots/`)
/// and uses the first rule that fires: Break Free out of a held control
/// (ADR 0104), interrupts, defensives, gap closers, spenders and builders
/// as its data says ([`crate::bots`]). With none, it presses the attack
/// input (ADR 0125: a weapon engages the target once, a caster casts its
/// basic spell); a hold in the list presses nothing. Untargetable enemies
/// are passed by (ADR 0104), as are enemies hidden from it in stealth (ADR
/// 0112); with nobody in sight it walks to the middle of the floor. Only
/// spells of the fighter's kit are ever tried (ADR 0095).
///
/// The rules judge every action (range, line of sight, cooldowns, resources);
/// bots deliberately omit LOS checks so pillar blocks and interrupts occur
/// naturally in play.
pub fn decide(
    actor: usize,
    tick: u64,
    fighters: &[Combatant],
    rng: &mut Rng,
    memory: &mut Memory,
) -> ActorInput {
    let Some(me) = fighters.get(actor) else {
        memory.lost_control_since = None;
        return ActorInput::default();
    };
    if me.health == 0 {
        memory.lost_control_since = None;
        return ActorInput::default();
    }
    // Behind the closed gates (ADR 0119) only friendly spells may be cast:
    // buff, and try nothing harmful.
    if tick < memory.preparation_ticks {
        memory.lost_control_since = None;
        return prepare(actor, me);
    }
    // How long the bot has lost control (stunned, incapacitated or
    // feared), counted from when it first saw that, never from the
    // control's full duration: diminishing returns shorten it.
    let lost_control = me.auras.iter().any(|aura| {
        aura.spec().is_some_and(|spec| {
            matches!(
                spec.effect,
                AuraEffect::Control(Control::Stun | Control::Incapacitate | Control::Fear)
            )
        })
    });
    memory.lost_control_since = if lost_control {
        Some(memory.lost_control_since.unwrap_or(tick))
    } else {
        None
    };
    let mut view = View {
        actor,
        tick,
        fighters,
        target: None,
        lost_control_ticks: memory
            .lost_control_since
            .map(|since| tick.saturating_sub(since)),
    };
    let rules = BotData::embedded().rules_for(me.class);
    // An untargetable enemy (ADR 0104), or one hidden from the bot in
    // stealth (ADR 0112), is passed by.
    let target = fighters
        .iter()
        .enumerate()
        .filter(|&(index, _)| view.targetable(index))
        // The nearest enemy player, then the nearest summon (ADR 0110).
        .min_by_key(|(_, fighter)| {
            (
                fighter.unit.is_some(),
                me.position.distance_squared(fighter.position),
            )
        });
    let Some((index, enemy)) = target else {
        // Nobody in sight: only what the bot does for itself, walking to
        // the middle of the floor, where enemies hidden in stealth are met
        // (two veiled teams would otherwise wait out the round apart).
        if me.active_cast.is_some() {
            return ActorInput::default();
        }
        let action = choose(rules, &view, rng);
        let arrive = BotData::embedded().search_arrive_mm(me.class);
        let (Some(centre), Some(arrive)) = (memory.centre, arrive) else {
            return ActorInput {
                action,
                ..ActorInput::default()
            };
        };
        let dx = f64::from(centre.x) - f64::from(me.position.x);
        let dz = f64::from(centre.z) - f64::from(me.position.z);
        let distance = dx.hypot(dz);
        if distance <= f64::from(arrive) {
            return ActorInput {
                action,
                ..ActorInput::default()
            };
        }
        let yaw = (-dx).atan2(-dz);
        let facing =
            ((yaw / std::f64::consts::TAU).rem_euclid(1.0) * 65536.0).round() as u32 as u16;
        return ActorInput {
            movement: Some(Axes {
                x: (dx / distance * 1000.0) as i16,
                z: (dz / distance * 1000.0) as i16,
            }),
            facing: Some(facing),
            action,
            ..ActorInput::default()
        };
    };
    view.target = Some(index);
    // A bot that has lost control acts before it walks (Break Free, ADR
    // 0104), drawing nothing for a movement it cannot make, as before the
    // lists moved to data. Its draws count only if a rule fires; otherwise
    // it plays on as any bot (a weapon may still be engaged, ADR 0125).
    if view.lost_control_ticks.is_some() {
        let mut trial = rng.clone();
        if let Some(action) = choose(rules, &view, &mut trial) {
            *rng = trial;
            return ActorInput {
                action: Some(action),
                ..ActorInput::default()
            };
        }
    }

    let dx = f64::from(enemy.position.x) - f64::from(me.position.x);
    let dz = f64::from(enemy.position.z) - f64::from(me.position.z);
    let distance = dx.hypot(dz).max(1.0);
    // Planar heading: 0 faces −Z, counter-clockwise from above.
    let yaw = (-dx).atan2(-dz);
    let facing = ((yaw / std::f64::consts::TAU).rem_euclid(1.0) * 65536.0).round() as u32 as u16;
    let still = Some(Axes { x: 0, z: 0 });

    // While actively casting, stand still so timed casts complete cleanly;
    // a cast its caster may walk (a channel such as Millwheel, ADR 0115)
    // keeps after the target.
    if let Some(cast) = me.active_cast {
        let walks = me.spell(cast.spell).can_cast_while_moving;
        return ActorInput {
            movement: if walks {
                Some(chase(actor, tick, me, distance, dx, dz, rng))
            } else {
                still
            },
            facing: Some(facing),
            ..ActorInput::default()
        };
    }

    let movement = chase(actor, tick, me, distance, dx, dz, rng);

    // The class's priority list (ADR 0126). A timed cast that must stand
    // still is cast standing; a hold keeps the bot moving with nothing
    // pressed.
    let chosen = match pick(rules, &view, rng) {
        Some(Choice::Hold) => {
            return ActorInput {
                movement: Some(movement),
                facing: Some(facing),
                ..ActorInput::default()
            };
        }
        Some(Choice::Act(action)) => Some(action),
        None => None,
    };
    if let Some(action) = chosen {
        let stands = match action {
            CastAction::Cast { spell, .. } | CastAction::CastAt { spell, .. } => {
                let def = me.spell(spell);
                def.cast_ticks > 0 && !def.can_cast_while_moving
            }
            CastAction::Cancel | CastAction::Attack { .. } => false,
        };
        return ActorInput {
            movement: if stands { still } else { Some(movement) },
            facing: Some(facing),
            action: Some(action),
            ..ActorInput::default()
        };
    }

    // The attack input (ADR 0125): a weapon engages the target it chases
    // (once: its swings then stay on it), a caster casts its basic spell.
    let action = match arena_sim::spells::class_kit(me.class).attack {
        Some(Attack::Weapon) => {
            let engaged = me
                .engaged
                .is_some_and(|engaged| engaged.actor == index && engaged.chosen);
            (!engaged).then_some(CastAction::Attack { target: index })
        }
        Some(Attack::Spell(attack)) => (distance <= f64::from(attack.spell().range)
            && !me.lockouts.blocks(attack.spell())
            && me.gcd_remaining == 0
            && me.cooldowns[attack.index()] == 0
            && can_afford(me, attack))
        .then_some(CastAction::Cast {
            spell: attack,
            target: Some(index),
        }),
        None => None,
    };
    ActorInput {
        movement: Some(movement),
        facing: Some(facing),
        jump: rng.unit() < 1.0 / 90.0,
        action,
        rewind_ticks: 0,
        cast_buffer_ticks: 0,
    }
}

/// Where a bot walks toward its target `distance` away (`dx`, `dz`): a
/// fighter with a weapon fights inside melee reach (ADR 0099), others keep
/// to most of their attack's range and step back inside 2.5 m; close
/// enough, it orbits its target instead of standing still, and farther it
/// closes in with a little wander so it rounds pillars.
fn chase(
    actor: usize,
    tick: u64,
    me: &Combatant,
    distance: f64,
    dx: f64,
    dz: f64,
    rng: &mut Rng,
) -> Axes {
    let (ux, uz) = (dx / distance, dz / distance);
    let melee = arena_sim::spells::class_kit(me.class).auto_attack.is_some();
    let (close_at, back_off) = if melee {
        let reach = f64::from(
            arena_sim::data::CombatData::embedded()
                .rules()
                .melee_reach_mm,
        );
        (reach * 0.8, reach * 0.4)
    } else {
        (f64::from(attack_range()) * 0.8, 2_500.0)
    };
    if distance < close_at {
        // Orbit/strafe around the target instead of standing frozen during GCDs or lockouts.
        let sign = if (actor + (tick / 45) as usize).is_multiple_of(2) {
            1.0
        } else {
            -1.0
        };
        let (mut sx, mut sz) = (-uz * sign, ux * sign);
        if distance < back_off {
            sx -= ux * 0.35;
            sz -= uz * 0.35;
            let len = sx.hypot(sz).max(1e-6);
            sx /= len;
            sz /= len;
        }
        Axes {
            x: (sx * 1000.0) as i16,
            z: (sz * 1000.0) as i16,
        }
    } else {
        // Wander a little so bots round pillars instead of sticking to them.
        let wobble = (rng.unit() - 0.5) * 0.6;
        let (sin, cos) = wobble.sin_cos();
        let (mx, mz) = (ux * cos - uz * sin, ux * sin + uz * cos);
        Axes {
            x: (mx * 1000.0) as i16,
            z: (mz * 1000.0) as i16,
        }
    }
}

/// One tick of a bot in the preparation phase (ADR 0119): it stands in its
/// start room and casts the first spell of its kit that the phase allows
/// ([`arena_sim::spells::Spell::friendly_only`]) on itself, leaves a buff
/// it does not bear yet from itself, needs no ground point, summons, bond
/// or companion, and is ready and affordable. Nothing harmful is tried.
pub fn prepare(actor: usize, me: &Combatant) -> ActorInput {
    let still = ActorInput {
        movement: Some(Axes { x: 0, z: 0 }),
        ..ActorInput::default()
    };
    if me.active_cast.is_some() || me.gcd_remaining > 0 {
        return still;
    }
    let buff = me.kit().iter().copied().find(|&id| {
        let spell = id.spell();
        use arena_sim::spells::{Polarity, SpellTarget};
        spell.friendly_only()
            && matches!(
                spell.target,
                SpellTarget::SelfTarget | SpellTarget::Friendly
            )
            && spell.area.is_none()
            && spell.summons.is_none()
            && spell.relay.is_none()
            && spell.anchor.is_none()
            && !spell.bond_partner
            && spell.conditions.is_empty()
            && spell
                .leaves()
                .iter()
                .any(|effect| effect.polarity() == Some(Polarity::Buff))
            && !me
                .auras
                .iter()
                .any(|aura| aura.spell == id && aura.caster == actor)
            && !me.lockouts.blocks(spell)
            && me.cooldowns[id.index()] == 0
            && can_afford(me, id)
    });
    ActorInput {
        action: buff.map(|spell| CastAction::Cast {
            spell,
            target: Some(actor),
        }),
        ..still
    }
}

/// Whether `spell` is in `me`'s kit (ADR 0095) and `me` holds enough of
/// every resource it costs (ADR 0094: a fighter carries all its class's
/// resources).
fn can_afford(me: &Combatant, spell: SpellId) -> bool {
    me.knows(spell)
        && spell
            .spell()
            .resource_costs
            .iter()
            .all(|cost| me.resource(cost.resource) >= cost.amount)
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena_sim::arena::{ActiveCastState, Position, max_health};

    /// The default class's Break Free reaction time from its bot list
    /// (ADR 0126), in ticks.
    fn break_free_ticks() -> u32 {
        BotData::embedded()
            .rules_for(arena_sim::classes::Class::DEFAULT)
            .iter()
            .filter(|rule| rule.ability == Some(SpellId::named("break_free")))
            .flat_map(|rule| &rule.when)
            .find_map(|condition| match condition {
                crate::bots::Condition::LostControlFor { ticks } => Some(*ticks as u32),
                _ => None,
            })
            .expect("the default class's bots break free")
    }

    /// A fighter with `health` percent of the pool.
    fn fighter(x: i32, z: i32, health_percent: u32) -> Combatant {
        let mut c = Combatant::new(Position { x, z }, 0);
        c.health = max_health(arena_sim::classes::Class::DEFAULT) * health_percent / 100;
        c
    }

    #[test]
    fn rng_is_deterministic_and_bounded() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..64 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        assert_ne!(Rng::new(42).next_u64(), Rng::new(43).next_u64());
        let mut rng = Rng::new(7);
        assert!((0..10_000).all(|_| (0.0..1.0).contains(&rng.unit())));
        assert_eq!(rng.below(Duration::ZERO), Duration::ZERO);
    }

    /// `fighter` stunned by actor 1's Test Bash with `remaining` ticks left.
    fn stunned(mut c: Combatant, remaining: u32) -> Combatant {
        c.auras = arena_sim::auras::Auras::from_list(&[arena_sim::auras::Aura {
            spell: SpellId::named("test_bash"),
            effect: 0,
            caster: 1,
            remaining_ticks: remaining,
            amount: 0,
        }])
        .unwrap();
        c
    }

    #[test]
    fn a_controlled_bot_breaks_free_after_its_reaction_window() {
        let mut rng = Rng::new(1);
        let mut memory = Memory::default();
        let full = arena_sim::auras::aura_spec(SpellId::named("test_bash"), 0)
            .unwrap()
            .duration_ticks;
        let enemy = fighter(6_000, 0, 100);
        let break_free = Some(CastAction::Cast {
            spell: SpellId::named("break_free"),
            target: Some(0),
        });
        // Just stunned: not yet, and the bot remembers when.
        let early = stunned(fighter(0, 0, 100), full - 1);
        assert_ne!(
            decide(0, 100, &[early, enemy.clone()], &mut rng, &mut memory).action,
            break_free
        );
        assert_eq!(memory.lost_control_since, Some(100));
        // Past the reaction window: Break Free.
        let late = stunned(fighter(0, 0, 100), full - break_free_ticks());
        let window = u64::from(break_free_ticks());
        assert_eq!(
            decide(
                0,
                100 + window,
                &[late.clone(), enemy.clone()],
                &mut rng,
                &mut memory
            )
            .action,
            break_free
        );
        // Not while it cools down.
        let mut cooling = late;
        cooling.cooldowns[SpellId::named("break_free").index()] = 1;
        assert_ne!(
            decide(
                0,
                100 + window,
                &[cooling, enemy.clone()],
                &mut rng,
                &mut memory
            )
            .action,
            break_free
        );
        // Control ends: forgotten.
        decide(0, 200, &[fighter(0, 0, 100), enemy], &mut rng, &mut memory);
        assert_eq!(memory.lost_control_since, None);
    }

    /// A stun shortened by diminishing returns arrives with far less than
    /// its full duration left; the bot still waits its reaction window from
    /// the tick it first saw the stun, not from the full duration.
    #[test]
    fn a_shortened_control_does_not_trigger_break_free_at_once() {
        let mut rng = Rng::new(1);
        let mut memory = Memory::default();
        let full = arena_sim::auras::aura_spec(SpellId::named("test_bash"), 0)
            .unwrap()
            .duration_ticks;
        let enemy = fighter(6_000, 0, 100);
        let break_free = Some(CastAction::Cast {
            spell: SpellId::named("break_free"),
            target: Some(0),
        });
        // Half duration (one DR step): `full - remaining` is already past
        // the window on the first tick it is seen.
        let half = full / 2;
        assert!(full - half >= break_free_ticks());
        for step in 0..u64::from(break_free_ticks()) {
            let held = stunned(fighter(0, 0, 100), half - step as u32);
            assert_ne!(
                decide(0, 50 + step, &[held, enemy.clone()], &mut rng, &mut memory).action,
                break_free,
                "pressed after {step} ticks"
            );
        }
        let window = u64::from(break_free_ticks());
        let held = stunned(fighter(0, 0, 100), half - break_free_ticks());
        assert_eq!(
            decide(0, 50 + window, &[held, enemy], &mut rng, &mut memory).action,
            break_free
        );
    }

    #[test]
    fn enemies_hidden_in_stealth_are_passed_by() {
        let mut rng = Rng::new(1);
        let veil = SpellId::named("test_veil");
        let effect = (0..8)
            .find(|&effect| arena_sim::auras::aura_spec(veil, effect).is_some())
            .unwrap();
        let stealthed = |x: i32| {
            let mut unit = fighter(x, 0, 100);
            unit.auras = arena_sim::auras::Auras::from_list(&[arena_sim::auras::Aura {
                spell: veil,
                effect,
                caster: 1,
                remaining_ticks: 300,
                amount: 300,
            }])
            .unwrap();
            unit
        };
        // Beyond its detection radius: nothing to do.
        assert_eq!(
            decide(
                0,
                1,
                &[fighter(0, 0, 100), stealthed(20_000)],
                &mut rng,
                &mut Memory::default()
            ),
            ActorInput::default()
        );
        // Within it, the bot sees and fights it.
        let near = [fighter(0, 0, 100), stealthed(1_000)];
        assert!((0..200).any(
            |tick| decide(0, tick, &near, &mut rng, &mut Memory::default())
                != ActorInput::default()
        ));
    }

    #[test]
    fn untargetable_enemies_are_passed_by() {
        let mut rng = Rng::new(1);
        let mut hidden = fighter(3_000, 0, 100);
        hidden.auras = arena_sim::auras::Auras::from_list(&[arena_sim::auras::Aura {
            spell: SpellId::named("test_interstice"),
            effect: 0,
            caster: 1,
            remaining_ticks: 30,
            amount: 0,
        }])
        .unwrap();
        // Its only enemy untargetable: nothing to do.
        assert_eq!(
            decide(
                0,
                1,
                &[fighter(0, 0, 100), hidden.clone()],
                &mut rng,
                &mut Memory::default()
            ),
            ActorInput::default()
        );
        // With another, the other is the target, though farther.
        let fighters = [
            fighter(0, 0, 100),
            hidden,
            fighter(0, 0, 100),
            fighter(6_000, 0, 100),
        ];
        for tick in 0..200 {
            if let Some(CastAction::Cast { target, .. }) =
                decide(0, tick, &fighters, &mut rng, &mut Memory::default()).action
            {
                assert_eq!(target, Some(3));
            }
        }
    }

    #[test]
    fn dead_or_missing_actor_is_idle() {
        let mut rng = Rng::new(1);
        let fighters = [fighter(0, 0, 0), fighter(3_000, 0, 100)];
        assert_eq!(
            decide(0, 1, &fighters, &mut rng, &mut Memory::default()),
            ActorInput::default()
        );
        assert_eq!(
            decide(5, 1, &fighters, &mut rng, &mut Memory::default()),
            ActorInput::default()
        );
    }

    #[test]
    fn active_cast_stands_still_and_quell_waits_for_reaction_window() {
        let mut rng = Rng::new(1);
        let mut caster = fighter(0, 0, 100);
        caster.active_cast = Some(ActiveCastState {
            spell: SpellId::named("rift_bolt"),
            target: Some(1),
            point: None,
            remaining_ticks: 20,
            total_ticks: 45,
        });
        let fighters = [caster, fighter(8_000, 0, 100)];
        let input = decide(0, 1, &fighters, &mut rng, &mut Memory::default());
        assert_eq!(input.movement, Some(Axes { x: 0, z: 0 }));
        assert_eq!(input.action, None);

        // Enemy just started casting (elapsed = 2 < 14): do not kick yet.
        let mut enemy_early = fighter(6_000, 0, 100);
        enemy_early.active_cast = Some(ActiveCastState {
            spell: SpellId::named("rift_bolt"),
            target: Some(0),
            point: None,
            remaining_ticks: 43,
            total_ticks: 45,
        });
        let early = decide(
            0,
            1,
            &[fighter(0, 0, 100), enemy_early],
            &mut rng,
            &mut Memory::default(),
        );
        assert_ne!(
            early.action,
            Some(CastAction::Cast {
                spell: SpellId::named("quell"),
                target: Some(1),
            })
        );

        // Enemy past reaction window (elapsed = 25 >= 14): kick with Quell.
        let mut enemy_late = fighter(6_000, 0, 100);
        enemy_late.active_cast = Some(ActiveCastState {
            spell: SpellId::named("rift_bolt"),
            target: Some(0),
            point: None,
            remaining_ticks: 20,
            total_ticks: 45,
        });
        let late = decide(
            0,
            1,
            &[fighter(0, 0, 100), enemy_late],
            &mut rng,
            &mut Memory::default(),
        );
        assert_eq!(
            late.action,
            Some(CastAction::Cast {
                spell: SpellId::named("quell"),
                target: Some(1),
            })
        );
    }

    /// Bots read their fighter's kit (ADR 0095): a spell outside it is
    /// never affordable, whatever the fighter holds.
    #[test]
    fn spells_outside_the_kit_are_never_tried() {
        use arena_sim::classes::Class;
        let pd = Combatant::of_class(Class::PlagueDoctor, Position { x: 0, z: 0 }, 0);
        let test = Combatant::of_class(Class::Test, Position { x: 0, z: 0 }, 0);
        for key in ["pulse", "rift_bolt", "quell", "mend"] {
            assert!(can_afford(&pd, SpellId::named(key)), "{key}");
        }
        assert!(!can_afford(&pd, SpellId::named("haft_strike")));
        assert!(can_afford(&test, SpellId::named("haft_strike")));
    }

    /// A bot with a weapon closes to melee reach before it strafes (ADR
    /// 0099); a caster at the same distance already strafes (between the
    /// two close-in distances, 80% of each reach: melee reach is shorter
    /// than Pulse's range).
    #[test]
    fn bots_with_a_weapon_close_to_melee_reach() {
        use arena_sim::classes::Class;
        let reach = arena_sim::data::CombatData::embedded()
            .rules()
            .melee_reach_mm as i32;
        assert!(reach < attack_range(), "melee reach is the shorter");
        let at = |class| Combatant::of_class(class, Position { x: 0, z: 0 }, 0);
        let enemy = Combatant::of_class(
            Class::Test,
            Position {
                x: 0,
                z: -(reach + attack_range()) * 2 / 5,
            },
            0,
        );
        let mut rng = Rng::new(3);
        let melee = decide(
            0,
            1,
            &[at(Class::TestMelee), enemy.clone()],
            &mut rng,
            &mut Memory::default(),
        );
        let caster = decide(
            0,
            1,
            &[at(Class::Test), enemy.clone()],
            &mut rng,
            &mut Memory::default(),
        );
        // Toward the enemy (−Z), give or take the wander.
        let toward = |input: ActorInput| input.movement.is_some_and(|m| m.z < -700);
        assert!(toward(melee), "{melee:?}");
        assert!(!toward(caster), "{caster:?}");
        // Inside reach it strafes and keeps within it.
        let close = Combatant::of_class(
            Class::Test,
            Position {
                x: 0,
                z: -reach / 2,
            },
            0,
        );
        let input = decide(
            0,
            1,
            &[at(Class::TestMelee), close],
            &mut rng,
            &mut Memory::default(),
        );
        assert!(input.movement.is_some_and(|m| m.x.abs() > 700), "{input:?}");
    }

    /// The attack input (ADR 0125): a bot with a weapon engages the enemy
    /// it chases, once (no press while it is chosen), and a caster casts
    /// its basic spell.
    #[test]
    fn bots_press_their_classs_attack_input() {
        use arena_sim::auto_attacks::Engaged;
        use arena_sim::classes::Class;
        let mut melee = Combatant::of_class(Class::TestMelee, Position { x: 0, z: 0 }, 0);
        let enemy = Combatant::of_class(Class::Test, Position { x: 0, z: -1_000 }, 0);
        // Its rolls stay off Rift Bolt: try ticks until the attack shows.
        let attacked = (0..20).any(|tick| {
            decide(
                0,
                tick,
                &[melee.clone(), enemy.clone()],
                &mut Rng::new(tick),
                &mut Memory::default(),
            )
            .action
                == Some(CastAction::Attack { target: 1 })
        });
        assert!(attacked);
        melee.engaged = Some(Engaged {
            actor: 1,
            chosen: true,
        });
        for tick in 0..20 {
            let input = decide(
                0,
                tick,
                &[melee.clone(), enemy.clone()],
                &mut Rng::new(tick),
                &mut Memory::default(),
            );
            assert!(
                !matches!(input.action, Some(CastAction::Attack { .. })),
                "engaged already: {input:?}"
            );
        }
        let caster = Combatant::of_class(Class::Test, Position { x: 0, z: 0 }, 0);
        let pulsed = (0..20).any(|tick| {
            decide(
                0,
                tick,
                &[caster.clone(), enemy.clone()],
                &mut Rng::new(tick),
                &mut Memory::default(),
            )
            .action
                == ActorInput::pulse(1)
        });
        assert!(pulsed);
    }

    /// Before the gates open (ADR 0119) a bot stands still and buffs
    /// itself with spells the phase allows, each once, then fights as
    /// ever once the round runs.
    #[test]
    fn a_bot_buffs_itself_behind_the_gates_and_tries_nothing_harmful() {
        let mut rng = Rng::new(3);
        let mut memory = Memory {
            preparation_ticks: 100,
            ..Memory::default()
        };
        let mut me = fighter(0, 0, 100);
        let enemy = fighter(0, -3_000, 100);
        let first = decide(0, 0, &[me.clone(), enemy.clone()], &mut rng, &mut memory);
        assert_eq!(first.movement, Some(Axes { x: 0, z: 0 }));
        let Some(CastAction::Cast {
            spell,
            target: Some(0),
        }) = first.action
        else {
            panic!("no buff: {first:?}");
        };
        assert!(spell.spell().friendly_only(), "{spell:?}");
        // Bearing that buff from itself, it picks another or none, never
        // the same one again and never a harmful one.
        me.auras = arena_sim::auras::Auras::from_list(&[arena_sim::auras::Aura {
            spell,
            effect: 0,
            caster: 0,
            remaining_ticks: 90,
            amount: 0,
        }])
        .unwrap();
        for tick in 1..100 {
            let input = decide(0, tick, &[me.clone(), enemy.clone()], &mut rng, &mut memory);
            if let Some(CastAction::Cast { spell: next, .. }) = input.action {
                assert_ne!(next, spell);
                assert!(next.spell().friendly_only(), "{next:?}");
            }
            assert!(!matches!(input.action, Some(CastAction::CastAt { .. })));
        }
        // The round runs: the bot plays as one told of no phase.
        let mut same = rng.clone();
        let fight = decide(0, 100, &[me.clone(), enemy.clone()], &mut rng, &mut memory);
        let plain = decide(0, 100, &[me, enemy], &mut same, &mut Memory::default());
        assert_eq!(fight, plain);
        assert_eq!(memory.preparation_ticks, 100, "the phase is remembered");
    }

    /// With nobody in sight a bot walks to the middle of the floor, where
    /// enemies hidden in stealth are met, and stops there.
    #[test]
    fn a_bot_with_nobody_in_sight_walks_to_the_middle() {
        let mut rng = Rng::new(1);
        let veil = SpellId::named("test_veil");
        let effect = (0..8)
            .find(|&effect| arena_sim::auras::aura_spec(veil, effect).is_some())
            .unwrap();
        let mut hidden = fighter(-20_000, 0, 100);
        hidden.auras = arena_sim::auras::Auras::from_list(&[arena_sim::auras::Aura {
            spell: veil,
            effect,
            caster: 1,
            remaining_ticks: 300,
            amount: 300,
        }])
        .unwrap();
        let layout = arena_map::colosseum().layout;
        let centre = layout.centre();
        let arrive = BotData::embedded()
            .search_arrive_mm(arena_sim::classes::Class::DEFAULT)
            .unwrap() as i32;
        let input = decide(
            0,
            1,
            &[fighter(centre.x + 10_000, centre.z, 100), hidden.clone()],
            &mut rng,
            &mut Memory::on(&layout),
        );
        let movement = input.movement.expect("walks");
        assert!(movement.x < -900 && movement.z.abs() < 100, "{input:?}");
        assert_eq!(input.action, None);
        // Arrived, or told of no map: it stands.
        let input = decide(
            0,
            1,
            &[fighter(centre.x + arrive, centre.z, 100), hidden.clone()],
            &mut rng,
            &mut Memory::on(&layout),
        );
        assert_eq!(input, ActorInput::default());
        let input = decide(
            0,
            1,
            &[fighter(centre.x + 10_000, centre.z, 100), hidden],
            &mut rng,
            &mut Memory::default(),
        );
        assert_eq!(input, ActorInput::default());
    }

    /// A hold (ADR 0126): a Nightblade in its Veil keeps after its target
    /// and presses nothing, not even its attack input, until its ambush
    /// is in reach.
    #[test]
    fn a_held_bot_moves_and_presses_nothing() {
        use arena_sim::classes::Class;
        let veil = SpellId::named("draw_the_veil");
        let effect = (0..8)
            .find(|&effect| {
                arena_sim::auras::aura_spec(veil, effect)
                    .is_some_and(|spec| matches!(spec.effect, AuraEffect::Stealth(_)))
            })
            .unwrap();
        let mut me = Combatant::of_class(Class::Nightblade, Position { x: 0, z: 0 }, 0);
        me.auras = arena_sim::auras::Auras::from_list(&[arena_sim::auras::Aura {
            spell: veil,
            effect,
            caster: 0,
            remaining_ticks: 300,
            amount: 300,
        }])
        .unwrap();
        // Shadeslip spent, the target 0.6 m beyond the blades' reach.
        me.cooldowns[SpellId::named("shadeslip").index()] = 100;
        let reach = SpellId::named("twinfang_cut").spell().range as i32;
        let enemy = Combatant::of_class(
            Class::Gladiator,
            Position {
                x: 0,
                z: -reach - 600,
            },
            0,
        );
        for tick in 0..20 {
            let input = decide(
                0,
                tick,
                &[me.clone(), enemy.clone()],
                &mut Rng::new(tick),
                &mut Memory::default(),
            );
            assert_eq!(input.action, None, "{input:?}");
            assert!(input.movement.is_some_and(|m| m.z < -500), "{input:?}");
        }
    }
}

//! Deterministic bot RNG and combat decision policy shared between
//! `arena-headless` (zero-network balance simulations) and `arena-bot`
//! (networked server stress runs).

use std::time::Duration;

use arena_sim::arena::{ActorInput, Axes, CastAction, Combatant, attack_range};
use arena_sim::auras::AuraEffect;
use arena_sim::spells::{Attack, Control, SpellId};

/// Human-like reaction delay (ticks, ~0.47 s at 30 Hz) before attempting an
/// off-GCD `Quell` interrupt on a casting enemy so cast bars remain readable.
pub const QUELL_REACTION_TICKS: u32 = 14;

/// Reaction delay (ticks, ~0.67 s at 30 Hz) a bot that has lost control
/// (stunned, incapacitated or feared) waits before pressing Break Free
/// (ADR 0104), so the control is seen to land first. Proposed, user to tune.
pub const BREAK_FREE_REACTION_TICKS: u32 = 20;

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
}

/// Computes one tick of bot intent for `actor` from authoritative fighter
/// state. Bots chase the nearest standing enemy, strafe at close range (a
/// bot whose class has a weapon closes to melee reach first, so its swings
/// land; ADR 0099), cast
/// timed `RiftBolt`, press the attack input (ADR 0125: a weapon engages the
/// target once, a caster casts its basic spell, `Pulse`), interrupt casting enemies with
/// off-GCD `Quell`, face their target, and jump occasionally. A bot that
/// has lost control presses Break Free [`BREAK_FREE_REACTION_TICKS`] after
/// it first saw that (`memory`),
/// and untargetable enemies are passed by (ADR 0104), as are enemies
/// hidden from it in stealth (ADR 0112). They play the
/// shared 4-spell kit, and only the parts of it their class's kit holds
/// (ADR 0095): a spell outside the kit is never tried.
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
    // Break Free (ADR 0104) out of a loss of control that has held a
    // reaction's time, when the kit has it and it is ready. The time is
    // counted from when the bot first saw itself lose control, never from
    // the control's full duration: diminishing returns shorten it.
    let break_free = SpellId::named("break_free");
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
    let held = memory
        .lost_control_since
        .map(|since| tick.saturating_sub(since));
    if held.is_some_and(|ticks| ticks >= u64::from(BREAK_FREE_REACTION_TICKS))
        && me.cooldowns[break_free.index()] == 0
        && can_afford(me, break_free)
    {
        return ActorInput {
            action: Some(CastAction::Cast {
                spell: break_free,
                target: Some(actor),
            }),
            ..ActorInput::default()
        };
    }
    // An untargetable enemy (ADR 0104), or one hidden from the bot in
    // stealth (ADR 0112), is passed by.
    let targetable = |index: usize, fighter: &Combatant| {
        index % 2 != actor % 2
            && fighter.health > 0
            && !fighter.untargetable()
            && !arena_sim::stealth::hidden_from(me, fighter)
    };
    let target = fighters
        .iter()
        .enumerate()
        .filter(|&(index, fighter)| targetable(index, fighter))
        // The nearest enemy player, then the nearest summon (ADR 0110).
        .min_by_key(|(_, fighter)| {
            (
                fighter.unit.is_some(),
                me.position.distance_squared(fighter.position),
            )
        });
    let Some((index, enemy)) = target else {
        return ActorInput::default();
    };

    let dx = f64::from(enemy.position.x) - f64::from(me.position.x);
    let dz = f64::from(enemy.position.z) - f64::from(me.position.z);
    let distance = dx.hypot(dz).max(1.0);
    // Planar heading: 0 faces −Z, counter-clockwise from above.
    let yaw = (-dx).atan2(-dz);
    let facing = ((yaw / std::f64::consts::TAU).rem_euclid(1.0) * 65536.0).round() as u32 as u16;

    // While actively casting, stand still so timed casts complete cleanly.
    if me.active_cast.is_some() {
        return ActorInput {
            movement: Some(Axes { x: 0, z: 0 }),
            facing: Some(facing),
            jump: false,
            action: None,
            rewind_ticks: 0,
            cast_buffer_ticks: 0,
        };
    }

    let (ux, uz) = (dx / distance, dz / distance);
    // A fighter with a weapon fights inside melee reach (ADR 0099); others
    // keep to most of Pulse's range and step back inside 2.5 m.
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
    let close = distance < close_at;
    let movement = if close {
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
    };

    // Interrupt a casting enemy within Quell range after a reaction window.
    let casting_enemy = fighters
        .iter()
        .enumerate()
        .find(|&(idx, fighter)| {
            targetable(idx, fighter)
                && fighter.active_cast.is_some_and(|cast| {
                    cast.total_ticks.saturating_sub(cast.remaining_ticks) >= QUELL_REACTION_TICKS
                })
                && me.position.distance_squared(fighter.position)
                    <= i64::from(SpellId::named("quell").spell().range).pow(2)
        })
        .map(|(idx, _)| idx);
    if let Some(victim) = casting_enemy
        && !me.lockouts.blocks(SpellId::named("quell").spell())
        && me.cooldowns[SpellId::named("quell").index()] == 0
        && can_afford(me, SpellId::named("quell"))
    {
        return ActorInput {
            movement: Some(movement),
            facing: Some(facing),
            jump: false,
            action: Some(CastAction::Cast {
                spell: SpellId::named("quell"),
                target: Some(victim),
            }),
            rewind_ticks: 0,
            cast_buffer_ticks: 0,
        };
    }

    // Stagger Rift Bolt casts across mid-range and combat so bots weave visible timed casts.
    let can_bolt = distance <= f64::from(SpellId::named("rift_bolt").spell().range)
        && me.height == 0
        && !me.lockouts.blocks(SpellId::named("rift_bolt").spell())
        && me.gcd_remaining == 0
        && me.cooldowns[SpellId::named("rift_bolt").index()] == 0
        && can_afford(me, SpellId::named("rift_bolt"));
    let bolt_chance = if distance > f64::from(attack_range()) {
        0.06
    } else {
        0.04
    };
    if can_bolt && rng.unit() < bolt_chance {
        return ActorInput {
            movement: Some(Axes { x: 0, z: 0 }),
            facing: Some(facing),
            jump: false,
            action: Some(CastAction::Cast {
                spell: SpellId::named("rift_bolt"),
                target: Some(index),
            }),
            rewind_ticks: 0,
            cast_buffer_ticks: 0,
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
        let late = stunned(fighter(0, 0, 100), full - BREAK_FREE_REACTION_TICKS);
        let window = u64::from(BREAK_FREE_REACTION_TICKS);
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
        assert!(full - half >= BREAK_FREE_REACTION_TICKS);
        for step in 0..u64::from(BREAK_FREE_REACTION_TICKS) {
            let held = stunned(fighter(0, 0, 100), half - step as u32);
            assert_ne!(
                decide(0, 50 + step, &[held, enemy.clone()], &mut rng, &mut memory).action,
                break_free,
                "pressed after {step} ticks"
            );
        }
        let window = u64::from(BREAK_FREE_REACTION_TICKS);
        let held = stunned(fighter(0, 0, 100), half - BREAK_FREE_REACTION_TICKS);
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
    /// 0099); a caster at the same distance already strafes.
    #[test]
    fn bots_with_a_weapon_close_to_melee_reach() {
        use arena_sim::classes::Class;
        let reach = arena_sim::data::CombatData::embedded()
            .rules()
            .melee_reach_mm as i32;
        let at = |class| Combatant::of_class(class, Position { x: 0, z: 0 }, 0);
        let enemy = Combatant::of_class(
            Class::Test,
            Position {
                x: 0,
                z: -2 * reach,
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
}

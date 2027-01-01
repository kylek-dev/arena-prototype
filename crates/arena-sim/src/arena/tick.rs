//! One tick of the arena, [`Arena::advance`]: the order of its steps is the
//! game's rule (see [`crate::arena`]), so they stay together here.

use super::*;

impl Arena {
    /// Advances one tick. `inputs[i]` is actor `i`'s intent; missing slots
    /// are idle and extra non-idle slots are rejected as invalid actors.
    /// Events are ordered by phase, then actor index.
    pub fn advance(&mut self, inputs: &[ActorInput]) -> Vec<ArenaEvent> {
        let mut events = Vec::new();
        // A hub world's roster changes as the tick begins, before anything
        // counts it: the fallen whose time is up stand up, pets gone by the
        // last tick leave their slots, then players who lack their
        // companion get it (ADR 0110 amended).
        if self.rules == Rules::Hub && self.result.is_none() {
            self.stand_up_the_fallen(&mut events);
            self.release_gone_pets(&mut events);
            self.raise_hub_companions(&mut events);
        }
        // A player who left a hub world, or a wall set up by hand.
        self.stand_walls(&mut events);
        // Who is in a toggle's own stealth as the tick starts (ADR 0146
        // amended): however it ends this tick (pressed again, cancelled,
        // broken, run out), the toggle then waits its toggle cooldown in
        // place of any other.
        let toggled: Vec<(usize, SpellId)> = self
            .fighters
            .iter()
            .enumerate()
            .flat_map(|(actor, fighter)| {
                fighter
                    .auras
                    .iter()
                    .filter(move |aura| aura.caster == actor && aura.spell.spell().toggle.is_some())
                    .filter(move |aura| own_stealth_age(fighter, actor, aura.spell).is_some())
                    .map(move |aura| (actor, aura.spell))
            })
            .collect();
        let count = self.fighters.len();
        for (actor, input) in inputs.iter().enumerate().skip(count) {
            if !input.is_idle() {
                events.push(ArenaEvent::Rejected {
                    actor,
                    reason: Rejection::InvalidActor,
                });
            }
        }
        let inputs = &inputs[..inputs.len().min(count)];
        let reject = |events: &mut Vec<ArenaEvent>, actor, reason| {
            events.push(ArenaEvent::Rejected { actor, reason });
        };
        if self.result.is_some() {
            for (actor, input) in inputs.iter().enumerate() {
                for _ in 0..input.command_count() {
                    reject(&mut events, actor, Rejection::MatchOver);
                }
            }
            self.tick = self.tick.saturating_add(1);
            self.stand_walls(&mut events);
            return events;
        }
        // In a hub world only players act: inputs for training enemies and
        // vacant slots are refused, command by command.
        let mut accepted = [ActorInput::default(); MAX_ROSTER];
        let inputs = if self.rules == Rules::Hub {
            for (actor, input) in inputs.iter().enumerate() {
                if self.acts(actor) {
                    accepted[actor] = *input;
                } else {
                    for _ in 0..input.command_count() {
                        reject(&mut events, actor, Rejection::InvalidActor);
                    }
                }
            }
            &accepted[..inputs.len()]
        } else {
            inputs
        };
        // Summons (ADR 0110) take no inputs: the pet AI steers them, by the
        // state as the tick begins, and engages their swings.
        let mut steered = [ActorInput::default(); MAX_ROSTER];
        let inputs = if self.fighters.iter().any(|fighter| fighter.unit.is_some()) {
            steered[..inputs.len()].copy_from_slice(inputs);
            let enemies = |a: usize, b: usize| friendly(&self.slots, a, b) == Some(false);
            let steers: Vec<(usize, crate::summons::Steer)> = (0..count)
                .filter(|&actor| self.fighters[actor].unit.is_some())
                .map(|actor| {
                    (
                        actor,
                        crate::summons::steer(&self.fighters, actor, self.tick, enemies),
                    )
                })
                .collect();
            for (actor, steer) in steers {
                for _ in 0..steered[actor].command_count() {
                    reject(&mut events, actor, Rejection::InvalidActor);
                }
                steered[actor] = ActorInput {
                    movement: steer.movement,
                    facing: steer.facing,
                    ..ActorInput::default()
                };
                if self.auto_attacks && self.fighters[actor].health > 0 {
                    self.fighters[actor].engaged = steer.engaged;
                }
            }
            &steered[..count]
        } else {
            inputs
        };

        // Closed gates (ADR 0119): in a round's preparation phase each unit
        // standing in a start room as the tick begins stays behind its
        // gate, in the room's gated region, through every move of the tick.
        let preparing = self.preparing();
        let mut gates = [None::<crate::map::Rect>; MAX_ROSTER];
        if preparing {
            for (gate, fighter) in gates.iter_mut().zip(&self.fighters) {
                *gate = self
                    .layout
                    .room_holding(fighter.position)
                    .map(|room| self.layout.gated_region(room));
            }
        }

        let mut moving = [false; MAX_ROSTER];
        // Where everyone stands once airborne bodies have carried: a feared
        // fighter runs from where its fearer stood then, so phase 2 stays
        // order independent.
        let mut carried = [Position { x: 0, z: 0 }; MAX_ROSTER];

        // 1. Timed moves (ADR 0106) go one step toward their goals, a
        // charge's goal read where its target stood as the tick began (so
        // actor order never matters); a unit moved so carries no momentum
        // and walks, flees and jumps nowhere this tick. Then existing
        // airborne momentum resolves. Ground momentum expires without a
        // Move, preventing stale running jumps. The motion itself is
        // shared with the hub (`crate::motion`).
        let mut forced = [false; MAX_ROSTER];
        let mut goals = [None::<Position>; MAX_ROSTER];
        for (actor, fighter) in self.fighters.iter().enumerate() {
            let Some(motion) = fighter.motion else {
                continue;
            };
            forced[actor] = true;
            // A charge, leap or dash a root stops ends when a root, or a
            // control that stops walking, holds its unit (ADR 0106); a
            // knockback or pull a root refuses at its start (`apply_move`,
            // the user's decision 2026-12-12) carries on through one that
            // lands during it, its own cast's `after_move` root included.
            if motion.kind.is_own()
                && motion.spell.spell().blocked_by_root()
                && fighter.auras.controls().cannot_walk()
            {
                continue;
            }
            goals[actor] = match motion.goal {
                MotionGoal::Point(point) => Some(point),
                // A charge ends when its target falls or turns
                // untargetable to it.
                MotionGoal::Unit {
                    actor: unit,
                    stop_mm,
                } => self
                    .fighters
                    .get(unit)
                    .filter(|target| {
                        target.health > 0
                            && !(friendly(&self.slots, actor, unit) == Some(false)
                                && (target.untargetable()
                                    || crate::stealth::hidden_from(fighter, target)))
                    })
                    .map(|target| {
                        crate::forced::short_of(fighter.position, target.position, stop_mm)
                    }),
            };
        }
        let layout = &self.layout;
        for (actor, fighter) in self.fighters.iter_mut().enumerate() {
            if let Some(mut motion) = fighter.motion {
                let ended = match goals[actor] {
                    None => true,
                    Some(goal) => {
                        // The last tick of a move to a point takes up to a
                        // second step, so per-tick rounding never leaves it
                        // short of its point.
                        let step = if motion.remaining_ticks == 1
                            && matches!(motion.goal, MotionGoal::Point(_))
                        {
                            (motion.step_mm * 2).min(crate::forced::MAX_MOTION_STEP_MM)
                        } else {
                            motion.step_mm
                        };
                        let (next, arrived) =
                            crate::forced::advance(layout, fighter.position, goal, step);
                        if next != fighter.position {
                            moving[actor] = true;
                        }
                        fighter.position = next;
                        arrived
                    }
                };
                fighter.momentum = Position { x: 0, z: 0 };
                motion.remaining_ticks = motion.remaining_ticks.saturating_sub(1);
                fighter.motion = (!ended && motion.remaining_ticks > 0).then_some(motion);
                carried[actor] = fighter.position;
                continue;
            }
            let mut motion = fighter.motion();
            let gate = gates[actor];
            let slides = slides_round(fighter);
            if motion.carry(&Gated {
                layout,
                gate,
                slides,
            }) {
                moving[actor] = true;
            }
            fighter.set_motion(motion);
            carried[actor] = fighter.position;
        }

        // 2. Movement and facing. Crowd control (ADR 0064) silently ignores
        // what it stops, since held keys keep sending: a stunned,
        // incapacitated or feared fighter neither walks nor turns, a rooted
        // one does not walk, and a feared one runs from its fearer instead.
        for (actor, moved) in moving.iter_mut().enumerate().take(count) {
            let input = inputs.get(actor).copied().unwrap_or_default();
            let alive = self.fighters[actor].health > 0;
            let controls = self.fighters[actor].auras.controls();
            // Whom a control makes it run from (ADR 0118), unless another
            // holds it still.
            let fear = self.fighters[actor]
                .auras
                .flight()
                .copied()
                .filter(|_| !self.fighters[actor].auras.held_still())
                .map(|flight| flees_from(&self.fighters, &flight));
            // An immunity may hold its bearer in place (ADR 0104).
            let held = self.fighters[actor].auras.immunity().cannot_move;
            if let Some(Axes { x, z }) = input.movement {
                // The way it looks once this tick is over: what is behind it
                // is settled by the heading sent with the step (ADR 0174).
                let facing = input
                    .facing
                    .filter(|_| !controls.lost_control())
                    .unwrap_or(self.fighters[actor].facing);
                let speed = self.paced(
                    actor,
                    self.fighters[actor].pace_percent_along(
                        Axes { x, z },
                        facing,
                        &carried[..count],
                    ),
                );
                if !alive {
                    reject(&mut events, actor, Rejection::InvalidActor);
                } else if !(-AXIS_LIMIT..=AXIS_LIMIT).contains(&x)
                    || !(-AXIS_LIMIT..=AXIS_LIMIT).contains(&z)
                {
                    reject(&mut events, actor, Rejection::InvalidMovement);
                } else if !self.airborne(actor)
                    && !controls.cannot_walk()
                    && !held
                    && !forced[actor]
                {
                    if self.walk(actor, Axes { x, z }, speed, gates[actor]) {
                        *moved = true;
                    }
                    events.push(ArenaEvent::Moved { actor });
                } else if !controls.cannot_walk()
                    && !held
                    && !forced[actor]
                    && self.nudge(actor, Axes { x, z }, speed, gates[actor])
                {
                    // A standing jump moves while a direction is held (ADR 0141).
                    *moved = true;
                    events.push(ArenaEvent::Moved { actor });
                }
            }
            // A control holding it still (a stun, incapacitate or root by
            // default) keeps a feared fighter in place (above), and a
            // training enemy never runs (ADR 0075).
            if let Some(from) = fear
                && alive
                && !self.is_post(actor)
                && !self.airborne(actor)
                && !held
                && !forced[actor]
            {
                let at = self.fighters[actor].position;
                let away = carried
                    .get(from)
                    .copied()
                    .filter(|_| from < count)
                    .unwrap_or(at);
                if let Some((axes, facing)) = flee(away, at) {
                    // Driven, not chosen: it runs, whichever way it looked.
                    let speed = self.fighters[actor].speed_percent_along(axes, &carried[..count]);
                    if self.walk(actor, axes, speed, gates[actor]) {
                        *moved = true;
                    }
                    self.fighters[actor].facing = facing;
                    events.push(ArenaEvent::Moved { actor });
                }
            }
            // Turning is free while alive and in control, including in the
            // air; the dead keep the heading they fell with.
            if let Some(facing) = input.facing
                && alive
                && !controls.lost_control()
            {
                self.fighters[actor].facing = facing;
            }
        }

        // 3. Jumps.
        for (actor, input) in inputs.iter().enumerate() {
            if !input.jump {
                continue;
            }
            let fighter = &mut self.fighters[actor];
            if fighter.health == 0 {
                reject(&mut events, actor, Rejection::InvalidActor);
            } else if fighter.auras.controls().lost_control() {
                reject(&mut events, actor, Rejection::Stunned);
            } else if fighter.auras.immunity().cannot_move {
                reject(&mut events, actor, Rejection::CannotAct);
            } else if forced[actor] {
                // A unit under a timed move (ADR 0106) does not jump; the
                // key held through it is ignored, as crowd control ignores
                // walking.
            } else {
                let mut motion = fighter.motion();
                if motion.jump(&self.layout) {
                    fighter.set_motion(motion);
                    moving[actor] = true;
                    events.push(ArenaEvent::Jumped { actor });
                } else {
                    reject(&mut events, actor, Rejection::Airborne);
                }
            }
        }

        // 3b. Buffs cancelled by their bearers (ADR 0146), before combat
        // judges anything: a stealth cancelled now is gone for this tick's
        // casts. Only what the bearer may cancel ends; anything else (a
        // debuff, a link, a `no_cancel` buff, or nothing of the spell) is
        // left as it is, without a refusal.
        for (actor, input) in inputs.iter().enumerate() {
            let Some(spell) = input.cancel_aura else {
                continue;
            };
            if self.fighters[actor].health == 0 {
                reject(&mut events, actor, Rejection::InvalidActor);
                continue;
            }
            cancel_auras(
                &mut self.fighters[actor],
                actor,
                |aura| aura.spell == spell && crate::auras::cancellable(aura.spell, aura.effect),
                &mut events,
            );
        }

        // 4. Combat, validated against one shared post-movement state and
        // applied together so actor order never breaks ties.
        let pre_combat = self.fighters.clone();
        let pre_combat = &pre_combat[..count];

        let mut queued = Queued::default();
        // What looking for room for this tick's walls may cost (ADR 0232).
        let mut wall_looks = crate::walls::Looks::default();
        // Every heal of this tick's casts (an area heal one per ally it
        // reaches, ADR 0100) and every healing-over-time pulse, in order.
        let mut heals: Vec<QueuedHeal> = Vec::new();
        let mut applications: Vec<(usize, Aura)> = Vec::new();
        let mut still_casting_after_4a = [false; MAX_ROSTER];
        let mut interrupts = [None::<Interrupter>; MAX_ROSTER];

        // Health paid for spells (ADR 0108: Lifeprice's Blood) and every
        // spell completed this tick (the beat, `NoSpellCompleted` decay and
        // `OnSpellCompleted`), in order.
        let mut paid: Vec<(usize, SpellId, u32)> = Vec::new();
        // Each cast that took some of a resource from its caster (ADR 0231).
        let mut vented: Vec<(usize, SpellId, Resource)> = Vec::new();
        // (actor, spell, ticks the cast took: 0 for an instant one).
        let mut completed: Vec<(usize, SpellId, u32)> = Vec::new();

        // 4a. Explicit cancellations and in-progress timed casts.
        // Collect completed casts first so `still_casting_after_4a` is finalized
        // across every actor before any completion effects are queued.
        let mut completed_casts: Vec<(usize, PreparedCast, u32)> = Vec::new();
        // Whose wall stands between each of them and its target (ADR 0232).
        let mut at_walls = [None::<usize>; MAX_ROSTER];
        // Channels acting this tick (ADR 0115): `(actor, cast, pulse,
        // complete)`, queued after the completed casts.
        let mut channel_acts: Vec<(usize, PreparedCast, bool, bool)> = Vec::new();
        for actor in 0..count {
            if inputs
                .get(actor)
                .is_some_and(|input| matches!(input.action, Some(CastAction::Cancel)))
            {
                if self.fighters[actor].health == 0 {
                    reject(&mut events, actor, Rejection::InvalidActor);
                } else if let Some(active) = self.fighters[actor].end_cast_early() {
                    events.push(ArenaEvent::CastInterrupted {
                        actor,
                        spell: active.spell,
                        reason: InterruptReason::Cancelled,
                        by: None,
                    });
                } else if self.fighters[actor].buffered_cast.take().is_some() {
                    // Cancelling with only a buffered spell drops it.
                } else {
                    reject(&mut events, actor, Rejection::NotCasting);
                }
                continue;
            }

            let Some(active) = self.fighters[actor].active_cast else {
                continue;
            };
            // A channel (ADR 0115) pulses as it runs and ends early only
            // for what stops its caster: its target, range and costs were
            // judged as it began.
            if let Some(channel) = active.spell.spell().channel.as_ref() {
                let remaining = active.remaining_ticks.saturating_sub(1);
                // A client replaying its own movement only counts it down.
                if self.replaying {
                    self.fighters[actor].active_cast = (remaining > 0).then_some(ActiveCastState {
                        remaining_ticks: remaining,
                        ..active
                    });
                    continue;
                }
                let def = self.fighters[actor].spell(active.spell);
                let mut health = self.fighters[actor].health;
                let mut resources = self.fighters[actor].resource_map();
                let caster_auras = self.fighters[actor].auras;
                let caster = CasterContext {
                    id: actor,
                    health: &mut health,
                    max_health: self.fighters[actor].max_health(),
                    resources: &mut resources,
                    known_spells: self.fighters[actor].kit(),
                    auras: &caster_auras,
                    is_stunned: self.fighters[actor]
                        .auras
                        .controls()
                        .against(active.spell)
                        .lost_control(),
                    cannot_cast: self.fighters[actor].auras.immunity().cannot_cast,
                    silence_blocks_spell: silence_blocks(&self.fighters[actor], active.spell),
                    disarm_blocks_spell: disarm_blocks(&self.fighters[actor], active.spell),
                    is_moving: moving[actor],
                    ground: None,
                };
                if let Err(error) = crate::casting::check_channel(&def, &caster) {
                    self.fighters[actor].end_cast_early();
                    events.push(ArenaEvent::CastInterrupted {
                        actor,
                        spell: active.spell,
                        reason: interrupt_reason_from(error),
                        by: None,
                    });
                    continue;
                }
                let pulse = channel.pulses_at(remaining, active.total_ticks);
                let prepared = PreparedCast {
                    spell: def,
                    caster_id: actor,
                    target_id: active.target,
                    point: active.point,
                    turn: 0,
                    spent: 0,
                    consumed: 0,
                };
                if remaining == 0 {
                    // Run its full length: it completes (the beat, gains
                    // on completed spells) and its `on_complete` acts.
                    completed.push((actor, active.spell, active.total_ticks));
                    self.fighters[actor].active_cast = None;
                    events.push(ArenaEvent::CastCompleted {
                        actor,
                        spell: active.spell,
                        target: active.target,
                    });
                    channel_acts.push((actor, prepared, pulse, true));
                } else {
                    self.fighters[actor].active_cast = Some(ActiveCastState {
                        remaining_ticks: remaining,
                        ..active
                    });
                    still_casting_after_4a[actor] = true;
                    if pulse {
                        channel_acts.push((actor, prepared, true, false));
                    }
                }
                continue;
            }
            let (mut combat, mut casting) = hydrate_casting(&self.fighters[actor], actor);
            let mut health = self.fighters[actor].health;
            let mut resources = self.fighters[actor].resource_map();
            let caster_auras = self.fighters[actor].auras;
            let mut caster = CasterContext {
                id: actor,
                health: &mut health,
                max_health: self.fighters[actor].max_health(),
                resources: &mut resources,
                known_spells: self.fighters[actor].kit(),
                auras: &caster_auras,
                is_stunned: self.fighters[actor]
                    .auras
                    .controls()
                    .against(active.spell)
                    .lost_control(),
                cannot_cast: self.fighters[actor].auras.immunity().cannot_cast,
                silence_blocks_spell: silence_blocks(&self.fighters[actor], active.spell),
                disarm_blocks_spell: disarm_blocks(&self.fighters[actor], active.spell),
                is_moving: moving[actor],
                // The point is rechecked from where the caster stands now.
                ground: active.point.map(|point| {
                    ground_context(&self.layout, self.fighters[actor].position, point)
                }),
            };
            // A relayed cast is checked from the companion again (ADR 0111),
            // an area around a summon by the summon's reach.
            let target_ctx = active.target.and_then(|t| {
                if around_summon(active.spell).is_some() {
                    summon_area_context(pre_combat, (&self.slots, &self.layout), actor, t)
                } else {
                    relayed_context(
                        pre_combat,
                        (&self.slots, &self.layout),
                        actor,
                        t,
                        active.spell,
                    )
                }
            });
            // An enemy's wall risen in the way takes its blow (ADR 0232).
            let wall = target_ctx
                .as_ref()
                .and_then(|seen| self.wall_struck(pre_combat, actor, active.spell, seen));
            let target_ctx = target_ctx.map(|seen| TargetContext {
                has_line_of_sight: seen.has_line_of_sight || wall.is_some(),
                ..seen
            });
            // A veil put on its enemy target since the cast began dropped
            // the caster's aim (ADR 0112): it fails as it would complete.
            let target_ctx = target_ctx.map(|mut ctx| {
                if !ctx.is_friendly
                    && crate::stealth::veiled_since(
                        ctx.auras,
                        active.total_ticks.saturating_sub(active.remaining_ticks),
                    )
                {
                    ctx.untargetable = true;
                }
                ctx
            });
            let ticked = casting.tick(&mut combat, &mut caster, target_ctx.as_ref());
            // A cast that must go through its companion fails as it would
            // complete when the companion is gone or out of reach (ADR
            // 0111): the relay is out of range.
            let ticked = match ticked {
                Ok(Some(_)) if companion_refusal(pre_combat, actor, active.spell).is_some() => {
                    Err(CastError::OutOfRange)
                }
                other => other,
            };
            match ticked {
                Ok(Some(prepared)) => {
                    // Timed casts pay their costs only when they complete.
                    let cost = self.fighters[actor].health.saturating_sub(health);
                    if cost > 0 {
                        paid.push((actor, active.spell, cost));
                    }
                    completed.push((actor, active.spell, active.total_ticks));
                    self.fighters[actor].health = health;
                    let took = self.fighters[actor].store_resource_map(&resources);
                    vented.extend(took.into_iter().map(|of| (actor, active.spell, of)));
                    self.fighters[actor].active_cast = None;
                    let at_enemy = prepared
                        .target_id
                        .filter(|&target| friendly(&self.slots, actor, target) == Some(false));
                    after_cast(
                        &mut self.fighters[actor],
                        &prepared.spell,
                        (!crate::procs::skips_cooldown(
                            &caster_auras,
                            active.spell,
                            active.total_ticks,
                        ))
                        .then(|| combat.cooldown_remaining(active.spell)),
                        at_enemy,
                        None,
                    );
                    events.push(ArenaEvent::CastCompleted {
                        actor,
                        spell: active.spell,
                        target: prepared.target_id,
                    });
                    at_walls[actor] = wall;
                    completed_casts.push((actor, prepared, active.total_ticks));
                }
                Ok(None) => {
                    if let Some(updated) = combat.active_cast() {
                        self.fighters[actor].active_cast = Some(ActiveCastState {
                            spell: active.spell,
                            target: active.target,
                            point: active.point,
                            remaining_ticks: updated.remaining_ticks,
                            total_ticks: updated.total_ticks,
                        });
                        still_casting_after_4a[actor] = true;
                    } else {
                        self.fighters[actor].active_cast = None;
                    }
                }
                Err(error) => {
                    self.fighters[actor].end_cast_early();
                    events.push(ArenaEvent::CastInterrupted {
                        actor,
                        spell: active.spell,
                        reason: interrupt_reason_from(error),
                        by: None,
                    });
                }
            }
        }
        let rolls = Rolls {
            seed: self.seed,
            tick: self.tick,
        };
        // Telegraphs and zones this tick's casts put down (ADR 0102): they
        // join their casters' areas after the zone step, so they first act
        // on the next tick.
        let mut placed: Vec<(usize, GroundArea)> = Vec::new();
        let from_behind_4a: Vec<(usize, SpellId)> = completed_casts
            .iter()
            .filter(|(actor, prepared, _)| {
                prepared.target_id.is_some_and(|target| {
                    friendly(&self.slots, *actor, target) == Some(false)
                        && behind_target(pre_combat, *actor, target)
                })
            })
            .map(|(actor, prepared, _)| (*actor, prepared.spell.id))
            .collect();
        for (actor, prepared, took) in &completed_casts {
            let before = Before {
                pre_combat,
                slots: &self.slots,
                layout: &self.layout,
                rolls,
                still_casting: &still_casting_after_4a,
                anchor: None,
                spent: 0,
                consumed: 0,
                ambush: false,
                percent: 0,
                trigger: 0,
                fired: false,
                cast_target: None,
                cast_ticks: *took,
            };
            let mut out = Outcome {
                queued: &mut queued,
                heals: &mut heals,
                interrupts: &mut interrupts,
                applications: &mut applications,
                events: &mut events,
            };
            match at_walls[*actor] {
                Some(wall) => wall_step::strike_cast(*actor, prepared, wall, before, &mut out),
                None => queue_spell_effects(*actor, prepared, before, &mut out, &mut placed),
            }
        }
        for (actor, prepared, pulse, complete) in &channel_acts {
            let before = Before {
                pre_combat,
                slots: &self.slots,
                layout: &self.layout,
                rolls,
                still_casting: &still_casting_after_4a,
                anchor: None,
                spent: 0,
                consumed: 0,
                ambush: false,
                percent: 0,
                trigger: 0,
                fired: false,
                cast_target: None,
                cast_ticks: 0,
            };
            let mut out = Outcome {
                queued: &mut queued,
                heals: &mut heals,
                interrupts: &mut interrupts,
                applications: &mut applications,
                events: &mut events,
            };
            queue_channel_effects(*actor, prepared, (*pulse, *complete), before, &mut out);
        }

        // Summons this tick's casts spend (ADR 0110), and the enemies
        // players cast hostile spells at (their summons' focus).
        let mut consumed: Vec<usize> = Vec::new();
        let mut focused: Vec<(usize, usize)> = Vec::new();
        // Ambushes and casts at an enemy's back (ADR 0112), for the gain
        // rules.
        let mut ambushes: Vec<(usize, SpellId)> = Vec::new();
        let mut from_behind: Vec<(usize, SpellId)> = from_behind_4a;
        // 4b. New spell intents, and buffered spells whose wait is over. A
        // press replaces any buffered spell; a buffered spell fires only on a
        // tick with no press (one combat action per tick). Every fighter is
        // visited: a held spell fires on ticks its player sends nothing.
        for (actor, &actor_moving) in moving.iter().enumerate().take(count) {
            let input = inputs.get(actor).copied().unwrap_or_default();
            // The attack input (ADR 0125): a caster's casts its basic
            // spell, exactly as a press of it; a weapon's engages the
            // target (the swings of 4s go to it) and casts nothing: for the
            // rest of this tick it is no press, so a buffered spell whose
            // wait is over still fires.
            let action = match input.action {
                Some(CastAction::Attack { target }) => {
                    match self.fighters[actor].class_kit().attack {
                        Some(Attack::Spell(spell)) => Some(CastAction::Cast {
                            spell,
                            target: Some(target),
                        }),
                        Some(Attack::Weapon) => {
                            match self.engagement_refusal(actor, target) {
                                Some(reason) => reject(&mut events, actor, reason),
                                None => {
                                    self.fighters[actor].engaged = Some(Engaged {
                                        actor: target,
                                        chosen: true,
                                    });
                                }
                            }
                            None
                        }
                        None => {
                            reject(&mut events, actor, Rejection::NotInKit);
                            None
                        }
                    }
                }
                other => other,
            };
            // An auto attack follows its player's selection (ADR 0099
            // amended): to the enemy it selects now, and off with nobody
            // it may attack selected. Selecting alone never turns it on. After
            // the attack input: inputs folded into one tick leave the last
            // selection standing.
            if let Some(selected) = input.selected
                && let Some(engaged) = self.fighters[actor].engaged
                && self.fighters[actor].unit.is_none()
                && selected != Some(engaged.actor)
            {
                self.fighters[actor].engaged = selected
                    .filter(|&target| self.engagement_refusal(actor, target).is_none())
                    .map(|target| Engaged {
                        actor: target,
                        chosen: true,
                    });
            }
            let (spell, target, point, turn, rewind_ticks, buffer_ticks) = match action {
                Some(CastAction::Cast { spell, target }) => {
                    self.fighters[actor].buffered_cast = None;
                    let buffer = input.cast_buffer_ticks.min(max_cast_buffer_ticks());
                    (spell, target, None, 0, input.rewind_ticks, buffer)
                }
                // A ground cast (ADR 0101): a point, never a unit; the point
                // stands still, so no rewind applies to it.
                Some(CastAction::CastAt { spell, point, turn }) => {
                    self.fighters[actor].buffered_cast = None;
                    let buffer = input.cast_buffer_ticks.min(max_cast_buffer_ticks());
                    (spell, None, Some(point), turn, 0, buffer)
                }
                _ => match self.fighters[actor].buffered_cast {
                    Some(buffered)
                        if self.fighters[actor].ticks_until_free(buffered.spell) == 0 =>
                    {
                        self.fighters[actor].buffered_cast = None;
                        (
                            buffered.spell,
                            buffered.target,
                            buffered.point,
                            buffered.turn,
                            0,
                            0,
                        )
                    }
                    _ => continue,
                },
            };
            // A spell outside the fighter's kit is refused at once, never held
            // (ADR 0095): a held spell is always one the fighter may cast.
            if !self.fighters[actor].knows(spell) {
                reject(&mut events, actor, Rejection::NotInKit);
                continue;
            }
            // A spell at the bond partner (ADR 0113: Threadwalk) targets the
            // caster's partner, whatever the cast named.
            let target = if spell.spell().bond_partner {
                match crate::links::bond_partner(&self.fighters, actor) {
                    Some(partner) => Some(partner),
                    None => {
                        reject(&mut events, actor, Rejection::NoBond);
                        continue;
                    }
                }
            } else {
                target
            };
            // Before the round only friendly spells, at friends (ADR 0119);
            // nothing else is held for the round either.
            if preparing && let Err(reason) = self.preparation_gate(actor, spell, target, point) {
                reject(&mut events, actor, reason);
                continue;
            }
            // A recast of an immunity that cancels (ADR 0104) ends the
            // caster's own auras of the spell instead: no cooldown, GCD or
            // cost, and nothing that stops casting stops it.
            if spell.spell().cancels_on_recast()
                && self.fighters[actor].health > 0
                && self.fighters[actor].auras.iter().any(|aura| {
                    aura.spell == spell
                        && aura.caster == actor
                        && matches!(
                            aura.spec().map(|spec| spec.effect),
                            Some(AuraEffect::Immunity(_))
                        )
                })
            {
                cancel_auras(
                    &mut self.fighters[actor],
                    actor,
                    |aura| aura.spell == spell && aura.caster == actor,
                    &mut events,
                );
                continue;
            }
            // A toggle pressed in its own stealth (ADR 0146: Draw the Veil)
            // ends that stealth the way a cancel does, once it has lasted
            // long enough (refused `Cooldown` before): no GCD, cost or cast,
            // and nothing that stops casting stops it. The end of the tick
            // gives it its toggle cooldown, as for every other way out.
            if let Some(toggle) = spell.spell().toggle
                && self.fighters[actor].health > 0
                && let Some(age) = own_stealth_age(&self.fighters[actor], actor, spell)
            {
                if age < toggle.after_ticks {
                    reject(&mut events, actor, Rejection::Cooldown);
                } else {
                    let fighter = &mut self.fighters[actor];
                    cancel_auras(
                        fighter,
                        actor,
                        |aura| aura.spell == spell && aura.caster == actor,
                        &mut events,
                    );
                }
                continue;
            }
            // Held when only the GCD or the active cast blocks it now and that
            // wait ends within the sender's buffer. Nothing else is judged yet:
            // range, movement, costs and the rest are checked when it fires,
            // as for a press made on that tick.
            // A cast that ignores its cooldown at a marked unit (ADR 0114)
            // waits only for the cast and the GCD.
            let free = free_cast(&self.fighters, actor, spell, target);
            let wait = if free.is_some() {
                self.fighters[actor].ticks_until_free_of_cooldown(spell)
            } else {
                self.fighters[actor].ticks_until_free(spell)
            };
            // Only a well-formed cast is held: a point for a ground spell
            // alone, within the bounds (the wire checks the same).
            if self.fighters[actor].health > 0
                && wait > 0
                && wait <= u32::from(buffer_ticks)
                && valid_point(spell, target, point)
            {
                self.fighters[actor].buffered_cast = Some(BufferedCast {
                    spell,
                    target,
                    point,
                    turn,
                });
                // A press at the selected enemy turns the auto attack on at
                // once (ADR 0099): the spell may fire on a tick with no
                // input, which says nothing of the selection.
                if self.auto_attacks
                    && class_kit(self.fighters[actor].class).auto_attack.is_some()
                    && !spell.spell().applies_breakable_control()
                    && input.selected == Some(target)
                    && let Some(enemy) = target
                    && self.engagement_refusal(actor, enemy).is_none()
                {
                    self.fighters[actor].engaged = Some(Engaged {
                        actor: enemy,
                        chosen: true,
                    });
                }
                continue;
            }
            if let Err(reason) = self.fighters[actor].movement_gate(spell) {
                reject(&mut events, actor, reason);
                continue;
            }
            let def = self.fighters[actor].spell_now(spell);
            // A press the rules accept, judged as if its caster's channel
            // were not running, ends that channel (ADR 0115); one they
            // refuse leaves it running. In its last cast buffer a channel
            // blocks like a cast instead (held above, or refused below).
            let breaking = self.fighters[actor].breakable_channel().is_some();
            let (mut combat, mut casting) = if breaking {
                hydrate_casting(
                    &Combatant {
                        active_cast: None,
                        ..self.fighters[actor].clone()
                    },
                    actor,
                )
            } else {
                hydrate_casting(&self.fighters[actor], actor)
            };
            if free.is_some() {
                combat.reset_spell_cooldown(spell);
            }
            let mut health = self.fighters[actor].health;
            let mut resources = self.fighters[actor].resource_map();
            let caster_auras = self.fighters[actor].auras;
            let mut caster = CasterContext {
                id: actor,
                health: &mut health,
                max_health: self.fighters[actor].max_health(),
                resources: &mut resources,
                known_spells: self.fighters[actor].kit(),
                auras: &caster_auras,
                is_stunned: self.fighters[actor]
                    .auras
                    .controls()
                    .against(spell)
                    .lost_control(),
                cannot_cast: self.fighters[actor].auras.immunity().cannot_cast,
                silence_blocks_spell: silence_blocks(&self.fighters[actor], spell),
                disarm_blocks_spell: disarm_blocks(&self.fighters[actor], spell),
                is_moving: actor_moving,
                // A wall must fit there, with those raised this tick (ADR
                // 0232).
                ground: point.map(|point| {
                    wall_step::checked(
                        ground_context(&self.layout, self.fighters[actor].position, point),
                        pre_combat,
                        (&self.slots, &self.layout),
                        &queued.walls,
                        (actor, spell, turn),
                        self.tick,
                        &mut wall_looks,
                    )
                }),
            };
            // A relayed spell sees from its companion where it actually
            // reaches through it (ADR 0111), as things stand now; an area
            // around a summon measures its range to the summon, not the
            // target. Otherwise the lag-compensated view.
            let target_ctx = target.and_then(|t| {
                if around_summon(spell).is_some() {
                    summon_area_context(pre_combat, (&self.slots, &self.layout), actor, t)
                } else if relay_via(pre_combat, &self.layout, actor, t, spell).is_some() {
                    relayed_context(pre_combat, (&self.slots, &self.layout), actor, t, spell)
                } else {
                    target_context_with_lag_comp(
                        pre_combat,
                        &self.slots,
                        &self.position_history,
                        &self.layout,
                        actor,
                        t,
                        (def.range, def.must_face),
                        rewind_ticks,
                    )
                }
            });
            // A blow at an enemy behind an enemy's wall strikes the wall
            // (ADR 0232).
            let wall = target_ctx
                .as_ref()
                .and_then(|seen| self.wall_struck(pre_combat, actor, spell, seen));
            let target_ctx = target_ctx.map(|seen| TargetContext {
                has_line_of_sight: seen.has_line_of_sight || wall.is_some(),
                ..seen
            });
            // A spell cast at an enemy turns the auto attack on at it (ADR
            // 0099), if it is the one the player has selected: a buffered
            // spell may fire after the player turned elsewhere. One that
            // applies a control damage breaks (an incapacitate) turns it
            // off instead, so the fighter's own swings do not break it.
            let pressed = matches!(
                action,
                Some(CastAction::Cast { .. } | CastAction::CastAt { .. })
            );
            let engage = (self.auto_attacks
                && class_kit(self.fighters[actor].class).auto_attack.is_some())
            .then_some(target_ctx.as_ref())
            .flatten()
            .filter(|seen| !seen.is_friendly)
            .and_then(|seen| {
                let aimed = match input.selected {
                    Some(selected) => selected == Some(seen.id),
                    None => pressed,
                };
                if spell.spell().applies_breakable_control() {
                    let engaged = self.fighters[actor].engaged;
                    engaged
                        .is_some_and(|engaged| engaged.actor == seen.id)
                        .then_some(None)
                } else {
                    aimed.then_some(Some(Engaged {
                        actor: seen.id,
                        chosen: true,
                    }))
                }
            });
            // A two-sided spell is hostile at an enemy only (ADR 0106).
            let at_enemy = target_ctx.as_ref().is_some_and(|seen| !seen.is_friendly);
            // A spell that needs the caster's summons (ADR 0110) is refused
            // without enough of them, before anything is paid.
            if let Some(uses) = def.summons
                && self.owned(actor, uses.summon).count() < uses.at_least as usize
            {
                reject(&mut events, actor, Rejection::NoSummons);
                continue;
            }
            // A relayed spell needs its companion, an area around a summon
            // one in range (ADR 0111), before anything is paid.
            if let Some(reason) = companion_refusal(pre_combat, actor, spell) {
                reject(&mut events, actor, reason);
                continue;
            }
            let anchor = area_anchor(pre_combat, actor, spell, target);
            if around_summon(spell).is_some() && anchor.is_none() {
                reject(&mut events, actor, Rejection::NoSummons);
                continue;
            }
            // A spell that needs one of the caster's ground anchors (ADR
            // 0117) is refused without one in reach, before anything is
            // paid.
            if let Some(reason) =
                anchor_refusal(pre_combat, actor, spell, target, &queued.taken_anchors)
            {
                reject(&mut events, actor, reason);
                continue;
            }
            let tried = casting.try_cast(&mut combat, &mut caster, &def, target_ctx.as_ref());
            if breaking
                && tried.is_ok()
                && let Some(active) = self.fighters[actor].end_cast_early()
            {
                events.push(ArenaEvent::CastInterrupted {
                    actor,
                    spell: active.spell,
                    reason: InterruptReason::Cancelled,
                    by: None,
                });
            }
            // What its cooldown came out at, unless a buff lets it go
            // without one.
            let fresh = (!crate::procs::skips_cooldown(&caster_auras, spell, 0))
                .then(|| combat.cooldown_remaining(spell));
            match tried {
                Err(error) => {
                    reject(&mut events, actor, rejection_from(error));
                }
                Ok(None) => {
                    let pending_target = casting.pending_target_id();
                    let active = combat.active_cast().copied().expect("timed cast started");
                    if at_enemy && let Some(target) = pending_target {
                        focused.push((actor, target));
                    }
                    let fighter = &mut self.fighters[actor];
                    if def.is_hostile_at(at_enemy) {
                        end_on_hostile(fighter, actor, &mut events);
                        // A hostile cast breaks stealth as it starts (ADR
                        // 0112); only an instant one is an ambush.
                        if !def.keeps_stealth {
                            break_stealth(fighter, actor, &mut events);
                        }
                    }
                    if let Some(engaged) = engage {
                        fighter.engaged = engaged;
                    }
                    // A channel (ADR 0115) pays, and starts its cooldown,
                    // as it starts; one whose pulses stay keeps where its
                    // caster stood as its point.
                    let mut point = point;
                    if let Some(channel) = def.channel.as_ref() {
                        let cost = fighter.health.saturating_sub(health);
                        if cost > 0 {
                            paid.push((actor, spell, cost));
                        }
                        after_cast(
                            fighter,
                            &def,
                            fresh,
                            pending_target.filter(|_| at_enemy),
                            None,
                        );
                        if !channel.follow && point.is_none() {
                            point = Some(fighter.position);
                        }
                    }
                    fighter.health = health;
                    fighter.store_resource_map(&resources);
                    fighter.gcd_remaining = combat.gcd_remaining();
                    fighter.active_cast = Some(ActiveCastState {
                        spell,
                        target: pending_target,
                        point,
                        remaining_ticks: active.remaining_ticks,
                        total_ticks: active.total_ticks,
                    });
                    events.push(ArenaEvent::CastStarted {
                        actor,
                        spell,
                        target: pending_target,
                        duration_ticks: active.total_ticks,
                    });
                }
                Ok(Some(mut prepared)) => {
                    prepared.turn = turn;
                    // It spends the caster's summons as it is cast (ADR
                    // 0110: such a spell is instant), the nearest first;
                    // they go in 4c and their count scales its effects.
                    // Like every scaling, the count is of the state as the
                    // tick began: a summon killed this same tick counts,
                    // then dies (scored, `OnPetDeath`) rather than going.
                    if let Some(uses) = def.summons
                        && uses.consume > 0
                    {
                        let at = self.fighters[actor].position;
                        let mut owned: Vec<usize> = self.owned(actor, uses.summon).collect();
                        owned.sort_by_key(|&unit| {
                            (at.distance_squared(self.fighters[unit].position), unit)
                        });
                        owned.truncate(uses.consume.min(MAX_ROSTER as u32) as usize);
                        prepared.consumed = owned.len() as u32;
                        consumed.extend(owned);
                    }
                    // An area around a summon that acts at once spends it
                    // (ADR 0111); a telegraph spends it as it acts.
                    if around_summon(spell) == Some(true)
                        && spell
                            .spell()
                            .area
                            .as_ref()
                            .is_some_and(|area| !area.lingers())
                    {
                        consumed.extend(anchor);
                    }
                    if at_enemy && let Some(target) = prepared.target_id {
                        focused.push((actor, target));
                    }
                    let fighter = &mut self.fighters[actor];
                    // An instant hostile ability that breaks its caster's
                    // stealth is an ambush (ADR 0112, M48).
                    let mut ambush = false;
                    if def.is_hostile_at(at_enemy) {
                        end_on_hostile(fighter, actor, &mut events);
                        if !def.keeps_stealth && break_stealth(fighter, actor, &mut events) {
                            ambush = true;
                            ambushes.push((actor, spell));
                        }
                    }
                    if at_enemy
                        && let Some(target) = prepared.target_id
                        && behind_target(pre_combat, actor, target)
                    {
                        from_behind.push((actor, spell));
                    }
                    if let Some(engaged) = engage {
                        fighter.engaged = engaged;
                    }
                    let cost = fighter.health.saturating_sub(health);
                    if cost > 0 {
                        paid.push((actor, spell, cost));
                    }
                    completed.push((actor, spell, 0));
                    fighter.health = health;
                    let took = fighter.store_resource_map(&resources);
                    vented.extend(took.into_iter().map(|of| (actor, spell, of)));
                    fighter.gcd_remaining = combat.gcd_remaining();
                    after_cast(
                        fighter,
                        &def,
                        fresh,
                        prepared.target_id.filter(|_| at_enemy),
                        free,
                    );
                    events.push(ArenaEvent::CastCompleted {
                        actor,
                        spell,
                        target: prepared.target_id,
                    });
                    let before = Before {
                        pre_combat,
                        slots: &self.slots,
                        layout: &self.layout,
                        rolls,
                        still_casting: &still_casting_after_4a,
                        anchor: None,
                        spent: 0,
                        consumed: 0,
                        ambush,
                        percent: 0,
                        trigger: 0,
                        fired: false,
                        cast_target: None,
                        cast_ticks: 0,
                    };
                    let mut out = Outcome {
                        queued: &mut queued,
                        heals: &mut heals,
                        interrupts: &mut interrupts,
                        applications: &mut applications,
                        events: &mut events,
                    };
                    match wall {
                        Some(wall) => {
                            wall_step::strike_cast(actor, &prepared, wall, before, &mut out);
                        }
                        None => {
                            queue_spell_effects(actor, &prepared, before, &mut out, &mut placed);
                        }
                    }
                }
            }
        }

        // A player's summons take the enemy it cast at as their focus (ADR
        // 0110).
        for &(owner, target) in &focused {
            for fighter in &mut self.fighters {
                if let Some(unit) = &mut fighter.unit
                    && unit.owner == owner
                    && fighter.health > 0
                {
                    unit.focus = Some(target);
                }
            }
        }

        // 4p. Damage and healing over time pulse from auras already on their
        // bearers (ADR 0064), against the same pre-damage state.
        for (target, bearer) in pre_combat.iter().enumerate() {
            if bearer.health == 0 {
                continue;
            }
            // An immunity may pause damage over time (ADR 0104): it does
            // not pulse, and its time stands still (phase 6).
            let immunity = bearer.auras.immunity();
            for aura in bearer.auras.iter() {
                match aura.spec().map(|spec| spec.effect) {
                    Some(AuraEffect::DamageOverTime { interval, .. })
                        if aura.remaining_ticks.is_multiple_of(interval)
                            && !bearer.auras.pauses(aura) =>
                    {
                        aura_step::pulse_damage(
                            pre_combat,
                            self.tick,
                            target,
                            aura,
                            &mut events,
                            &mut queued.hit_categories,
                        );
                    }
                    // A mark's end (ADR 0231), on its last tick: its own
                    // damage and its share of what its caster dealt, which
                    // already held the modifiers of its time.
                    Some(AuraEffect::Mark { amount, percent })
                        if aura.remaining_ticks == 0
                            && (amount > 0 || percent > 0)
                            && !bearer.auras.pauses(aura) =>
                    {
                        let leaves = aura.spell.spell().leaves();
                        let categories = match leaves.get(usize::from(aura.effect)).copied() {
                            Some(SpellEffect::Mark { categories, .. }) => &categories[..],
                            _ => &[],
                        };
                        if immunity.refuses_damage(categories) {
                            events.push(ArenaEvent::Immune {
                                actor: aura.caster,
                                target,
                                source: Source::Periodic(aura.spell),
                            });
                            continue;
                        }
                        let share = u64::from(aura.amount) * u64::from(percent) / 100;
                        land_blow(
                            pre_combat,
                            self.tick,
                            Landing {
                                dealer: aura.caster,
                                taker: target,
                                spell: Some(aura.spell),
                                extra: 0,
                                categories,
                                amount,
                                settled: share.min(u64::from(crate::data::MAX_AMOUNT)) as u32,
                                source: Source::Periodic(aura.spell),
                                roll: None,
                                spare: None,
                                modified: false,
                                zero_hits: false,
                            },
                            &mut events,
                            &mut queued.hit_categories,
                        );
                    }
                    Some(AuraEffect::HealOverTime {
                        per_pulse,
                        interval,
                    }) if aura.remaining_ticks.is_multiple_of(interval) => {
                        heals.push(QueuedHeal {
                            actor: aura.caster,
                            target,
                            amount: per_pulse,
                            done: healing_done(pre_combat, aura.caster),
                            source: Source::Periodic(aura.spell),
                            echoes: true,
                            critical: false,
                        });
                    }
                    _ => {}
                }
            }
        }

        // 4z. Telegraphs and ground zones (ADR 0102), by caster then in the
        // order they landed, against the same pre-damage state; then the
        // areas this tick's casts put down join their casters.
        {
            let before = Before {
                pre_combat,
                slots: &self.slots,
                layout: &self.layout,
                rolls,
                still_casting: &still_casting_after_4a,
                anchor: None,
                spent: 0,
                consumed: 0,
                ambush: false,
                percent: 0,
                trigger: 0,
                fired: false,
                cast_target: None,
                cast_ticks: 0,
            };
            let mut out = Outcome {
                queued: &mut queued,
                heals: &mut heals,
                interrupts: &mut interrupts,
                applications: &mut applications,
                events: &mut events,
            };
            zone_step::step(&mut self.fighters, before, &mut out);
            zone_step::place(&mut self.fighters, placed, &mut out);
            // Ground anchors (ADR 0117): they count down, flares act, and
            // what this tick's casts did to anchors lands.
            anchor_step::step(&mut self.fighters, before, &mut out);
            let changes = std::mem::take(&mut out.queued.anchors);
            anchor_step::apply(&mut self.fighters, changes, out.applications, out.events);
        }

        // 4s. Auto attacks (ADR 0099): every fighter whose class has a weapon
        // and whose timer is ready swings at the enemy it is engaged with
        // (its player's auto attack is on at it, or a summon's AI chose it)
        // and at no other (a summon with nobody to go for strikes the
        // nearest in reach), against the same pre-damage state, unless it is
        // casting after this tick's casts, disarmed or out of control. An
        // enemy under a control a swing would break (anyone's) pauses the
        // swings, still engaged (the user's decision, 2026-12-12). Nobody
        // swings before the round starts (ADR 0119).
        if self.auto_attacks && !preparing {
            let reach = crate::data::CombatData::embedded().rules().melee_reach_mm;
            let state = Before {
                pre_combat,
                slots: &self.slots,
                layout: &self.layout,
                rolls,
                still_casting: &still_casting_after_4a,
                anchor: None,
                spent: 0,
                consumed: 0,
                ambush: false,
                percent: 0,
                trigger: 0,
                fired: false,
                cast_target: None,
                cast_ticks: 0,
            };
            let hub_rules = &crate::data::CombatData::embedded().rules().hub;
            for (actor, before) in pre_combat.iter().enumerate() {
                // A tank dummy swings on the world's clock, every
                // `hub.tank_dummy_swing_ms`, at whoever is nearest (the
                // user's request of 2026-12-21); it keeps no swing timer.
                let tank = self
                    .slots
                    .get(actor)
                    .is_some_and(|slot| slot.occupant == Occupant::TankDummy);
                if tank
                    && !self
                        .tick
                        .is_multiple_of(u64::from(hub_rules.tank_dummy_swing_ticks()))
                {
                    continue;
                }
                // A summon swings by its kind (ADR 0110): its reach, time,
                // damage and categories, an order's haste included.
                let (swing_ticks, damage, reach, categories): (u32, u32, u32, &[_]) = if tank {
                    (
                        0,
                        hub_rules.tank_dummy_damage,
                        hub_rules.tank_dummy_reach_mm,
                        &crate::auto_attacks::SWING_CATEGORIES,
                    )
                } else {
                    match before.unit {
                        Some(unit) => {
                            let def = unit.kind.unit();
                            (
                                unit.swing_ticks(self.tick),
                                def.damage,
                                def.reach_mm,
                                &def.categories,
                            )
                        }
                        None => match before.class_kit().auto_attack {
                            Some(attack) => (
                                attack.swing_ticks,
                                attack.damage,
                                reach,
                                &crate::auto_attacks::SWING_CATEGORIES,
                            ),
                            None => continue,
                        },
                    }
                };
                let owner = before.unit.map(|unit| unit.owner);
                // An enemy turning untargetable ends the engagement with
                // it (ADR 0104).
                // So does one hiding from it in stealth (ADR 0112).
                if let Some(engaged) = self.fighters[actor].engaged
                    && friendly(&self.slots, actor, engaged.actor) == Some(false)
                    && (pre_combat
                        .get(engaged.actor)
                        .is_some_and(Combatant::untargetable)
                        || hidden_from(&self.slots, pre_combat, actor, engaged.actor))
                {
                    self.fighters[actor].engaged = None;
                }
                if before.health == 0
                    || before.unit.is_some_and(|unit| !unit.swings(self.tick))
                    || self.fighters[actor].swing_remaining > 0
                    || self.fighters[actor].active_cast.is_some()
                    || before.auras.controls().blocks_swings()
                    || before.auras.immunity().stops_swings()
                    // A stealthed weapon waits (ADR 0112).
                    || crate::stealth::is_stealthed(&before.auras)
                {
                    continue;
                }
                let aim = self.fighters[actor].engaged.map(|engaged| engaged.actor);
                let walled = |target: usize| {
                    wall_step::between(
                        pre_combat,
                        (&self.slots, &self.layout),
                        actor,
                        before.position,
                        pre_combat[target].position,
                    )
                };
                let in_reach = |target: usize| {
                    let seen = target_context(pre_combat, &self.slots, &self.layout, actor, target)
                        .filter(|_| target != actor)
                        // A player's swing waits until it faces its enemy
                        // (ADR 0167); a summon turns to its own, and a tank
                        // dummy, fixed to its post, strikes all round.
                        .filter(|seen| seen.faced || tank || before.unit.is_some())?;
                    let aimed = Candidate {
                        friendly: seen.is_friendly,
                        alive: seen.health > 0,
                        distance_squared: seen.distance_squared,
                        // An enemy's wall in the way takes the blow (ADR
                        // 0232).
                        in_sight: seen.has_line_of_sight || walled(target).is_some(),
                        // A summon leaves alone what its owner holds under a
                        // fear or an incapacitate (ADR 0110).
                        breakable: seen.auras.under_breakable_control()
                            || owner.is_some_and(|owner| {
                                crate::summons::held_by(&pre_combat[target], owner)
                            }),
                        untargetable: seen.untargetable,
                    };
                    swing_reaches(aimed, reach).then_some((seen.distance_squared, target))
                };
                let target = match aim {
                    // A tank dummy is never engaged: it strikes the nearest
                    // enemy in reach, ties to the lowest actor.
                    _ if tank => (0..count).filter_map(in_reach).min(),
                    Some(target) => in_reach(target),
                    // A summon its AI sends at nobody (a guard, ADR 0110)
                    // strikes the nearest enemy in reach, ties to the lowest
                    // actor. A player's weapon never picks.
                    None if before.unit.is_some() => (0..count).filter_map(in_reach).min(),
                    None => None,
                };
                let Some((_, target)) = target else {
                    continue;
                };
                // An immune target or a parry facing the swing takes
                // nothing (ADR 0104); else a swing is a Physical blow
                // (ADR 0103) without passives (a summon's, of its kind's
                // categories, ADR 0110).
                let swing = categories;
                let wall = walled(target);
                match blow_outcome(state, (actor, target), swing, true)
                    .event(actor, target, Source::AutoAttack)
                    .filter(|_| wall.is_none())
                {
                    Some(event) => events.push(event),
                    None if let Some(owner) = wall => {
                        queued.wall_blows.push(wall_step::WallBlow {
                            by: actor,
                            owner,
                            amount: blow_on_wall(before, actor, None, swing, damage),
                        });
                    }
                    // Links move part of it (ADR 0113).
                    None => {
                        land_blow(
                            pre_combat,
                            self.tick,
                            Landing {
                                dealer: actor,
                                taker: target,
                                spell: None,
                                extra: 0,
                                categories: swing,
                                amount: damage,
                                settled: 0,
                                source: Source::AutoAttack,
                                roll: Some(Roll::Swing(rolls)),
                                spare: None,
                                modified: false,
                                zero_hits: true,
                            },
                            &mut events,
                            &mut queued.hit_categories,
                        );
                    }
                }
                // The timer restarts and the target stays engaged; the
                // swing's `OnSwing` gains come with the tick's other gains
                // (ADR 0108).
                if tank {
                    continue;
                }
                let fighter = &mut self.fighters[actor];
                fighter.swing_remaining = swing_ticks;
                fighter.engaged = fighter.engaged.or(Some(Engaged {
                    actor: target,
                    chosen: false,
                }));
            }
        }

        // 4w. What the tick did to walls (ADR 0232): blows on those
        // standing, then the new ones begin to rise.
        wall_step::apply(
            &mut self.fighters,
            std::mem::take(&mut queued.wall_blows),
            std::mem::take(&mut queued.walls),
            self.tick,
            &mut events,
        );

        // Record this tick's authoritative post-movement positions so subsequent
        // ticks can perform bounded server-side targeting lag compensation.
        self.position_history.push(pre_combat);

        // 4c. Apply interrupts, damage, healing, death interrupts, and check round end.
        for (target, pending) in interrupts[..count].iter().enumerate() {
            if let Some(by) = *pending
                && let Some(active) = self.fighters[target].end_cast_early()
            {
                // The stopped spell's school is locked (ADR 0107); a
                // schoolless cast is stopped but locks nothing.
                // A school no interrupt locks (Weapon, decided 2026-12-12)
                // is stopped but not locked.
                if let Some(school) = active.spell.spell().school
                    && school.lockable()
                {
                    self.fighters[target]
                        .lockouts
                        .lock(school, by.lockout_ticks);
                }
                events.push(ArenaEvent::CastInterrupted {
                    actor: target,
                    spell: active.spell,
                    reason: InterruptReason::Interrupted,
                    by: Some(by),
                });
            }
        }
        // 4c-s. Shields (ADR 0103): this tick's removals land first, in the
        // order queued (their events before the first hit on the unit);
        // then each hit, in event order, drains its target's shields before
        // health, and what reaches health is capped at the target's health
        // before this tick's damage. Depleted and removed shields fire
        // their triggers (not on a bearer this tick's damage fells), which
        // queue like any effect.
        let mut fired: Vec<(Aura, usize, Fired)> = Vec::new();
        let mut strips: Vec<(usize, ArenaEvent)> = Vec::new();
        // A purge's per-removal effects: (actor, spell, leaf, target).
        let mut purged: Vec<(usize, SpellId, usize, usize)> = Vec::new();
        for &(actor, spell, leaf, target) in &queued.purges {
            let fighter = &mut self.fighters[target];
            if fighter.health == 0 {
                continue;
            }
            let leaves = spell.spell().leaves();
            // A shield break (ADR 0105, the user's decision 2026-12-13):
            // every absorb shield, whatever its dispel type; not a dispel.
            if let Some(SpellEffect::BreakShields) = leaves.get(leaf).copied() {
                let broken: Vec<Aura> = fighter
                    .auras
                    .iter()
                    .copied()
                    .filter(|aura| aura.is_shield())
                    .collect();
                fighter.auras.remove_where(|aura| aura.is_shield());
                for aura in broken {
                    strips.push((
                        target,
                        ArenaEvent::AuraRemoved {
                            actor: aura.caster,
                            target,
                            spell: aura.spell,
                            effect: aura.effect,
                            reason: AuraRemoval::Broken,
                        },
                    ));
                    fired.push((aura, target, Fired::Removed));
                }
                continue;
            }
            let Some(SpellEffect::Purge { rule, .. }) = leaves.get(leaf).copied() else {
                continue;
            };
            let taken = rule.pick(&fighter.auras, |index| {
                rolls.draw(actor, target, spell, leaf, index)
            });
            for aura in taken {
                purged.push((actor, spell, leaf, target));
                // What its spell left beside it goes as the same removal.
                let mut whole = vec![aura];
                whole.extend(rule.companions(&aura, &fighter.auras));
                fighter.auras.remove_where(|aura| whole.contains(aura));
                for aura in whole {
                    strips.push((
                        target,
                        ArenaEvent::AuraRemoved {
                            actor: aura.caster,
                            target,
                            spell: aura.spell,
                            effect: aura.effect,
                            reason: AuraRemoval::Dispelled,
                        },
                    ));
                    if aura.is_shield() {
                        fired.push((aura, target, Fired::Removed));
                    }
                }
                strips.push((
                    target,
                    ArenaEvent::Dispelled {
                        actor,
                        target,
                        spell,
                        aura_caster: aura.caster,
                        aura: aura.spell,
                    },
                ));
            }
        }
        let order = crate::data::CombatData::embedded()
            .rules()
            .shields
            .consume_order;
        let mut incoming_damage = [0u32; MAX_ROSTER];
        // A hub world's training enemies never fall (the user's request of
        // 2026-12-15): each blow's number is its whole amount, as on a
        // unit with health to spare, and their health stops at 1 below.
        let spared: [bool; MAX_ROSTER] =
            std::array::from_fn(|actor| self.rules == Rules::Hub && self.never_falls(actor));
        // The first unit whose blow struck each target, absorbed or not.
        let mut struck = [None::<usize>; MAX_ROSTER];
        // Whether an enemy's blow struck each target (stealth, ADR 0112:
        // its own or a friend's damage does not break it).
        let mut struck_by_enemy = [false; MAX_ROSTER];
        // What every other unit's blow on each target struck, absorbed or
        // not: a threshold control counts it (ADR 0118).
        let mut struck_damage = [0u32; MAX_ROSTER];
        // The part of it that was damage over time (counted toward a
        // control's `periodic_percent`, the user's decision 2026-12-21).
        let mut struck_periodic = [0u32; MAX_ROSTER];
        let mut drained = Vec::with_capacity(events.len());
        for event in events.drain(..) {
            let ArenaEvent::Hit {
                actor,
                target,
                damage,
                source,
                critical,
            } = event
            else {
                drained.push(event);
                continue;
            };
            // A strip on this unit reads before the first blow on it.
            if strips.iter().any(|&(unit, _)| unit == target) {
                let (theirs, rest): (Vec<_>, Vec<_>) =
                    strips.into_iter().partition(|&(unit, _)| unit == target);
                drained.extend(theirs.into_iter().map(|(_, event)| event));
                strips = rest;
            }
            // A unit's own damage never breaks or wears down the controls
            // on it (ADR 0118 amended, proposed): Brimming's burn.
            if actor != target {
                if damage > 0 && struck[target].is_none() {
                    struck[target] = Some(actor);
                }
                if source.is_periodic() {
                    struck_periodic[target] = struck_periodic[target].saturating_add(damage);
                } else {
                    struck_damage[target] = struck_damage[target].saturating_add(damage);
                }
            }
            if damage > 0 && friendly(&self.slots, actor, target) == Some(false) {
                struck_by_enemy[target] = true;
            }
            let auras = &mut self.fighters[target].auras;
            auras.count_dealt(actor, damage);
            let mut left = damage;
            for slot in auras.shields_in_order(order) {
                if left == 0 {
                    break;
                }
                let shield = auras.get_mut(slot).expect("a shield's slot");
                let taken = left.min(shield.amount);
                shield.amount -= taken;
                left -= taken;
                drained.push(ArenaEvent::Absorbed {
                    actor,
                    target,
                    amount: taken,
                    source,
                    shield_caster: shield.caster,
                    shield: shield.spell,
                });
            }
            let mut depleted = Vec::new();
            auras.remove_where(|aura| {
                let gone = aura.is_shield() && aura.amount == 0;
                if gone {
                    depleted.push(*aura);
                }
                gone
            });
            for aura in depleted {
                drained.push(ArenaEvent::AuraRemoved {
                    actor: aura.caster,
                    target,
                    spell: aura.spell,
                    effect: aura.effect,
                    reason: AuraRemoval::Broken,
                });
                fired.push((aura, target, Fired::Depleted));
            }
            let damage = if spared[target] {
                left
            } else {
                left.min(pre_combat[target].health)
            };
            incoming_damage[target] = incoming_damage[target].saturating_add(damage);
            drained.push(ArenaEvent::Hit {
                actor,
                target,
                damage,
                source,
                critical,
            });
        }
        drained.extend(strips.into_iter().map(|(_, event)| event));
        events = drained;
        for (aura, bearer, why) in fired {
            // A bearer this tick's damage fells fires nothing: death clears
            // its auras without their triggers.
            if self.fighters[bearer].health <= incoming_damage[bearer] {
                continue;
            }
            let Some((trigger, first_leaf)) = shield_trigger(aura, why) else {
                continue;
            };
            let recipient = match trigger.to {
                crate::data::Recipient::Caster => aura.caster,
                crate::data::Recipient::Bearer => bearer,
            };
            if recipient >= count {
                continue;
            }
            let before = Before {
                pre_combat,
                slots: &self.slots,
                layout: &self.layout,
                rolls,
                still_casting: &still_casting_after_4a,
                anchor: None,
                spent: 0,
                consumed: 0,
                ambush: false,
                percent: 0,
                trigger: 0,
                fired: false,
                cast_target: None,
                cast_ticks: 0,
            };
            let mut out = Outcome {
                queued: &mut queued,
                heals: &mut heals,
                interrupts: &mut interrupts,
                applications: &mut applications,
                events: &mut events,
            };
            queue_effects_on(
                aura.caster,
                aura.spell,
                (&trigger.effects, first_leaf),
                recipient,
                Source::Spell(aura.spell),
                before,
                &mut out,
            );
        }
        // A purge's `on_each` fires once per aura it took (ADR 0105), for
        // a recipient this tick's damage does not fell.
        for (actor, spell, leaf, target) in purged {
            for (trigger, first_leaf) in dispel_triggers(spell, leaf) {
                let recipient = match trigger.to {
                    crate::data::Recipient::Caster => actor,
                    crate::data::Recipient::Bearer => target,
                };
                if self.fighters[recipient].health <= incoming_damage[recipient] {
                    continue;
                }
                let before = Before {
                    pre_combat,
                    slots: &self.slots,
                    layout: &self.layout,
                    rolls,
                    still_casting: &still_casting_after_4a,
                    anchor: None,
                    spent: 0,
                    consumed: 0,
                    ambush: false,
                    percent: 0,
                    trigger: 0,
                    fired: false,
                    cast_target: None,
                    cast_ticks: 0,
                };
                let mut out = Outcome {
                    queued: &mut queued,
                    heals: &mut heals,
                    interrupts: &mut interrupts,
                    applications: &mut applications,
                    events: &mut events,
                };
                queue_effects_on(
                    actor,
                    spell,
                    (&trigger.effects, first_leaf),
                    recipient,
                    Source::Spell(spell),
                    before,
                    &mut out,
                );
            }
        }
        // 4c-p. Procs (ADR 0114) answer the tick's blows, parries,
        // interrupts and controls; what they fire lands with the rest.
        {
            let before = Before {
                pre_combat,
                slots: &self.slots,
                layout: &self.layout,
                rolls,
                still_casting: &still_casting_after_4a,
                anchor: None,
                spent: 0,
                consumed: 0,
                ambush: false,
                percent: 0,
                trigger: 0,
                fired: false,
                cast_target: None,
                cast_ticks: 0,
            };
            let landing = applications.len();
            let mut out = Outcome {
                queued: &mut queued,
                heals: &mut heals,
                interrupts: &mut interrupts,
                applications: &mut applications,
                events: &mut events,
            };
            proc_step::fire_procs(
                &mut self.fighters,
                (before, self.tick),
                landing,
                &incoming_damage[..count],
                &mut out,
            );
        }
        for ((fighter, &damage), &spare) in self
            .fighters
            .iter_mut()
            .zip(&incoming_damage[..count])
            .zip(&spared[..count])
        {
            fighter.health = fighter.health.saturating_sub(damage);
            // A training enemy keeps its last health (see `spared`), so it
            // is never taken for fallen later in the tick: its auras still
            // land and its consumes and procs still run.
            if spare && damage > 0 {
                fighter.health = fighter.health.max(1);
            }
        }
        // Heals, in the order queued; each one's overflow and echoes
        // (ADR 0113) land right after it and never move again.
        for &heal in &heals {
            self.land_heal(pre_combat, heal, &mut events);
        }
        // Health swaps (ADR 0113), after the tick's damage and healing,
        // between two units still standing.
        let mut swapped: Vec<crate::resources::Paid> = Vec::new();
        for &(actor, target, spell, mode) in &queued.swaps {
            self.swap_health((actor, target, spell), mode, &mut swapped, &mut events);
        }
        // Stealth breaks (ADR 0112) on an enemy's blow struck once its
        // grace is over (a shield taking it or not), and on damage its bearer
        // deals to an enemy: not its damage over time, nor an ability that
        // keeps stealth.
        for unit in 0..count {
            if self.fighters[unit].health == 0
                || !crate::stealth::is_stealthed(&self.fighters[unit].auras)
            {
                continue;
            }
            let struck_late =
                struck_by_enemy[unit] && !crate::stealth::in_grace(&pre_combat[unit].auras);
            let dealt = events.iter().any(|event| match *event {
                ArenaEvent::Hit {
                    actor,
                    target,
                    source,
                    ..
                }
                | ArenaEvent::Absorbed {
                    actor,
                    target,
                    source,
                    ..
                } => {
                    actor == unit
                        && friendly(&self.slots, actor, target) == Some(false)
                        && match source {
                            Source::Spell(spell) => !spell.spell().keeps_stealth,
                            Source::Periodic(_) => false,
                            _ => true,
                        }
                }
                _ => false,
            });
            if struck_late || dealt {
                break_stealth(&mut self.fighters[unit], unit, &mut events);
            }
        }
        // Blows that struck, a shield taking them or not (ADR 0103), break
        // the controls they may break (ADR 0118): one breaking on any blow
        // goes; a threshold counts what struck once its grace is over and
        // goes when the count reaches its share of the bearer's health.
        // Then this tick's auras land, refreshing or adding. The fallen
        // lose every aura below, so nothing breaks or lands on them.
        for (target, &by) in struck[..count].iter().enumerate() {
            if by.is_none() || self.fighters[target].health == 0 {
                continue;
            }
            let max_health = self.fighters[target].max_health();
            let (direct, periodic) = (struck_damage[target], struck_periodic[target]);
            let auras = &mut self.fighters[target].auras;
            let mut broken = Vec::new();
            for slot in 0..auras.len() {
                let aura = auras.get_mut(slot).expect("a held slot");
                let Some(spec) = aura.spec() else {
                    continue;
                };
                let (AuraEffect::Control(control), Some(rules)) = (spec.effect, spec.hold) else {
                    continue;
                };
                match crate::auras::struck_control(aura, rules, direct, periodic, max_health) {
                    Some(amount) => aura.amount = amount,
                    None => broken.push((*aura, control)),
                }
            }
            auras.remove_where(|aura| broken.iter().any(|(gone, _)| gone == aura));
            for (aura, control) in broken {
                events.push(ArenaEvent::AuraRemoved {
                    actor: aura.caster,
                    target,
                    spell: aura.spell,
                    effect: aura.effect,
                    reason: AuraRemoval::Broken,
                });
                events.push(ArenaEvent::ControlBroken {
                    actor: aura.caster,
                    target,
                    spell: aura.spell,
                    control,
                    by,
                });
            }
        }
        // Crowd control diminishes per target and DR kind (ADR 0098), in
        // the fixed order the applications were queued (completed casts,
        // then new casts, each by actor): a later one of the same kind on
        // the same target this tick counts the earlier ones.
        // Direct casts of strains at their host cap move them (ADR 0116);
        // an aura an immunity refuses (as below) does not count.
        let refused: Vec<bool> = applications
            .iter()
            .map(|&(target, aura)| {
                aura.spec().is_some_and(|spec| {
                    friendly(&self.slots, aura.caster, target) == Some(false)
                        && pre_combat[target].auras.immunity().refuses(spec)
                })
            })
            .collect();
        self.cap_direct_casts(&applications, &refused, &mut events);
        let combat_rules = crate::data::CombatData::embedded().rules();
        let state = Before {
            pre_combat,
            slots: &self.slots,
            layout: &self.layout,
            rolls,
            still_casting: &still_casting_after_4a,
            anchor: None,
            spent: 0,
            consumed: 0,
            ambush: false,
            percent: 0,
            trigger: 0,
            fired: false,
            cast_target: None,
            cast_ticks: 0,
        };
        let mut entered: Vec<usize> = Vec::new();
        // `(caster, spell)` of each cast that renewed an aura this tick.
        let mut renewed: Vec<(usize, SpellId)> = Vec::new();
        for &(target, mut aura) in &applications {
            if self.fighters[target].health == 0 {
                continue;
            }
            // An immune target refuses an enemy's harmful aura before it
            // counts toward diminishing returns (ADR 0104).
            if let Some(spec) = aura.spec()
                && refuses_aura(state, aura.caster, target, spec)
            {
                events.push(match spec.effect {
                    AuraEffect::Control(control) => ArenaEvent::ControlResisted {
                        actor: aura.caster,
                        target,
                        spell: aura.spell,
                        control,
                        reason: Resisted::Immune,
                    },
                    _ => ArenaEvent::Immune {
                        actor: aura.caster,
                        target,
                        source: Source::Spell(aura.spell),
                    },
                });
                continue;
            }
            if let Some(AuraEffect::Control(control)) = aura.spec().map(|spec| spec.effect) {
                let kind = combat_rules.diminishing_returns.kinds.of(control);
                match self.fighters[target].diminishing.apply(
                    kind,
                    aura.remaining_ticks,
                    combat_rules,
                ) {
                    Some(ticks) => {
                        // A refresh of the caster's own control never
                        // shortens it: a diminished reapplication keeps
                        // the longer of what is left and its new duration
                        // (it still counts toward diminishing returns).
                        let held = self.fighters[target]
                            .auras
                            .iter()
                            .find(|held| {
                                held.spell == aura.spell
                                    && held.effect == aura.effect
                                    && held.caster == aura.caster
                            })
                            .map_or(0, |held| held.remaining_ticks);
                        aura.remaining_ticks = ticks.max(held);
                    }
                    None => {
                        events.push(ArenaEvent::ControlResisted {
                            actor: aura.caster,
                            target,
                            spell: aura.spell,
                            control,
                            reason: Resisted::Diminished,
                        });
                        continue;
                    }
                }
                // A threshold's grace runs from the landing (ADR 0118).
                if let Some(rules) = aura.spec().and_then(|spec| spec.hold) {
                    aura.amount = crate::auras::landing_amount(rules, aura.remaining_ticks);
                }
            }
            if aura.is_shield() {
                // A recast of the caster's shield adds to what is left
                // (`Add`) or starts over (`Replace`), at most the shield's
                // own `max_percent`; then a unit's shields hold at most
                // their cap together (ADR 0103): a new one holds the room
                // left, a refreshed one the room beside the others; without
                // room it does not land. A refreshed shield moves to the
                // end of the list, so it drains as the newest.
                let fighter = &mut self.fighters[target];
                let max_health = fighter.max_health();
                // Of the branches of a `Conditional` one shield at most: the
                // later takes the earlier's place (ADR 0231).
                let branches = conditional_shields(aura.spell);
                let same = |held: &Aura| {
                    held.spell == aura.spell
                        && held.caster == aura.caster
                        && (held.effect == aura.effect
                            || (branches.contains(&held.effect) && branches.contains(&aura.effect)))
                };
                let held = fighter.auras.iter().find(|held| same(held)).copied();
                let (stack, max_percent) = shield_stacking(aura);
                if let Some(held) = held
                    && stack == crate::data::ShieldStack::Add
                {
                    aura.amount = aura.amount.saturating_add(held.amount);
                }
                if let Some(percent) = max_percent {
                    aura.amount = aura.amount.min(percent_of_health(max_health, percent));
                }
                let others = fighter
                    .auras
                    .iter()
                    .filter(|held| held.is_shield() && !same(held))
                    .fold(0u32, |sum, held| sum.saturating_add(held.amount));
                aura.amount = aura
                    .amount
                    .min(shield_cap(max_health).saturating_sub(others))
                    .min(crate::data::MAX_AMOUNT);
                if aura.amount == 0 {
                    continue;
                }
                if let Some(held) = held {
                    fighter.auras.remove_where(same);
                    let landed = if held.effect == aura.effect {
                        Landed::Refreshed
                    } else {
                        events.push(ArenaEvent::AuraRemoved {
                            actor: held.caster,
                            target,
                            spell: held.spell,
                            effect: held.effect,
                            reason: AuraRemoval::Cancelled,
                        });
                        Landed::Added
                    };
                    fighter.auras.apply(aura);
                    push_landed(&mut events, target, aura, landed);
                    continue;
                }
            }
            // A bond is on one unit at a time (ADR 0113): landing on
            // another moves it, ending the caster's bond elsewhere.
            if crate::links::link_of(&aura).is_some_and(|link| link.one_per_caster) {
                for (unit, fighter) in self.fighters.iter_mut().enumerate() {
                    if unit != target {
                        cancel_auras(
                            fighter,
                            unit,
                            |held| {
                                held.caster == aura.caster
                                    && held.spell == aura.spell
                                    && held.effect == aura.effect
                            },
                            &mut events,
                        );
                    }
                }
            }
            // An aura on one unit at a time per caster (ADR 0118, M63:
            // Bloodless Swoon): landing ends the caster's auras of its spell
            // elsewhere.
            if aura.spell.spell().one_target {
                for (unit, fighter) in self.fighters.iter_mut().enumerate() {
                    if unit != target {
                        cancel_auras(
                            fighter,
                            unit,
                            |held| held.caster == aura.caster && held.spell == aura.spell,
                            &mut events,
                        );
                    }
                }
            }
            // A recast in the aura's last ticks renews it: its full duration
            // on top of what it had left. Only the cast itself does, never
            // another ability putting the aura on.
            if let Some(renew) = &aura.spell.spell().renew
                && aura
                    .spell
                    .spell()
                    .leaves()
                    .get(usize::from(aura.effect))
                    .is_some_and(|effect| effect.renews())
                && completed
                    .iter()
                    .any(|&(actor, spell, _)| (actor, spell) == (aura.caster, aura.spell))
                && let Some(left) = self.fighters[target]
                    .auras
                    .held_ticks(&aura)
                    .filter(|&left| left <= renew.within_ticks)
            {
                aura.remaining_ticks = aura.remaining_ticks.saturating_add(left);
                if !renewed.contains(&(aura.caster, aura.spell)) {
                    renewed.push((aura.caster, aura.spell));
                }
            }
            let landed = self.fighters[target].auras.apply(aura);
            push_landed(&mut events, target, aura, landed);
            // A control that cures its caster's own strains on landing
            // (ADR 0118, M63: Slumber Phial), so they do not break it: each
            // of the caster's damage over time on the unit, with the rest
            // of its spell's auras there.
            if aura
                .spec()
                .and_then(|spec| spec.hold)
                .is_some_and(|rules| rules.cure_own_periodic)
            {
                let strains: Vec<SpellId> = self.fighters[target]
                    .auras
                    .iter()
                    .filter(|held| {
                        held.caster == aura.caster
                            && matches!(
                                held.spec().map(|spec| spec.effect),
                                Some(AuraEffect::DamageOverTime { .. })
                            )
                    })
                    .map(|held| held.spell)
                    .collect();
                let mut cured = Vec::new();
                self.fighters[target].auras.remove_where(|held| {
                    let cures = held.caster == aura.caster && strains.contains(&held.spell);
                    if cures {
                        cured.push(*held);
                    }
                    cures
                });
                for held in cured {
                    events.push(ArenaEvent::AuraRemoved {
                        actor: held.caster,
                        target,
                        spell: held.spell,
                        effect: held.effect,
                        reason: AuraRemoval::Dispelled,
                    });
                }
            }
            if matches!(
                aura.spec().map(|spec| spec.effect),
                Some(AuraEffect::Stealth(_))
            ) {
                entered.push(target);
            }
        }
        for &(caster, spell) in &renewed {
            if let Some(renew) = &spell.spell().renew {
                grant(
                    &mut self.fighters,
                    (caster, caster),
                    &renew.effects,
                    &mut queued.gains,
                    &mut events,
                );
            }
        }
        // Stealth put on (ADR 0112) drops every enemy's aim at its bearer:
        // their weapons' engagements and their summons' focus and orders.
        // Casts at it fail as they go on (unseen beyond its radius).
        for &unit in &entered {
            drop_enemy_aims(&mut self.fighters, &self.slots, unit);
        }
        // An effect's refresh starts the caster's auras of its spell on the
        // target over at their full duration (ADR 0103), after this tick's
        // auras land.
        for &(target, caster, spell) in &queued.refreshes {
            let fighter = &mut self.fighters[target];
            if fighter.health == 0 {
                continue;
            }
            let mut refreshed = Vec::new();
            fighter.auras.refresh(
                |held| held.caster == caster && held.spell == spell,
                |held| refreshed.push(*held),
            );
            for aura in refreshed {
                push_landed(&mut events, target, aura, Landed::Refreshed);
            }
        }
        // Removal effects (ADR 0104) take crowd control, slows or damage
        // over time off their targets after this tick's auras land, so one
        // landing this tick goes too.
        // A cleanse (ADR 0105) picks by its rule; a transfer takes only
        // what its receiver, the caster, would take: nothing for a fallen
        // caster, nothing its immunity refuses (by the state as the tick
        // began). What it takes moves to the caster with part of its time;
        // `on_each` fires once per removal: what one spell left of one
        // dispel type goes as one.
        let mut later_gains = Vec::new();
        for &(actor, spell, target, removal) in &queued.cleanses {
            if self.fighters[target].health == 0 {
                continue;
            }
            let taken: Vec<Aura> = match removal {
                Removal::Dispel { rule, leaf } => {
                    let receiver_down = self.fighters[actor].health == 0;
                    rule.pick(
                        &self.fighters[target].auras,
                        |aura| {
                            rule.transfer_percent.is_some()
                                && (receiver_down
                                    || aura.spec().is_some_and(|spec| {
                                        refuses_aura(state, aura.caster, actor, spec)
                                    }))
                        },
                        |index| rolls.draw(actor, target, spell, leaf, index),
                    )
                }
                _ => self.fighters[target]
                    .auras
                    .iter()
                    .filter(|aura| removal.takes(aura))
                    .copied()
                    .collect(),
            };
            // Every aura that goes: each one taken, then its companions.
            let mut gone: Vec<Aura> = Vec::with_capacity(taken.len());
            for aura in &taken {
                let first = gone.len();
                gone.push(*aura);
                if let Removal::Dispel { rule, .. } = removal {
                    gone.extend(rule.companions(aura, &self.fighters[target].auras));
                }
                for aura in &gone[first..] {
                    events.push(ArenaEvent::AuraRemoved {
                        actor: aura.caster,
                        target,
                        spell: aura.spell,
                        effect: aura.effect,
                        reason: AuraRemoval::Dispelled,
                    });
                }
                events.push(ArenaEvent::Dispelled {
                    actor,
                    target,
                    spell,
                    aura_caster: aura.caster,
                    aura: aura.spell,
                });
            }
            self.fighters[target]
                .auras
                .remove_where(|aura| gone.contains(aura));
            let Removal::Dispel { rule, leaf } = removal else {
                continue;
            };
            // A mark dispelled gives its caster its reward (ADR 0231).
            for aura in &gone {
                if let Some(SpellEffect::Mark { on_dispel, .. }) = aura
                    .spell
                    .spell()
                    .leaves()
                    .get(usize::from(aura.effect))
                    .copied()
                {
                    aura_step::grant(
                        &mut self.fighters,
                        (aura.caster, aura.caster),
                        on_dispel,
                        &mut later_gains,
                        &mut events,
                    );
                }
            }
            if let Some(percent) = rule.transfer_percent {
                for &aura in &taken {
                    // Its caster stays its caster, so damage over time keeps
                    // ticking as theirs; an aura left no whole tick ends.
                    let moved = Aura {
                        remaining_ticks: crate::dispel::transferred_ticks(
                            aura.remaining_ticks,
                            percent,
                        ),
                        ..aura
                    };
                    // A mark dispelled is over: it has paid its caster.
                    if moved.remaining_ticks == 0
                        || matches!(
                            moved.spec().map(|spec| spec.effect),
                            Some(AuraEffect::Mark { .. })
                        )
                    {
                        continue;
                    }
                    let auras = &mut self.fighters[actor].auras;
                    // The same caster's aura already there keeps the longer
                    // time.
                    let held = auras
                        .iter()
                        .find(|held| {
                            held.spell == moved.spell
                                && held.effect == moved.effect
                                && held.caster == moved.caster
                        })
                        .map(|held| held.remaining_ticks);
                    if held.is_some_and(|left| left >= moved.remaining_ticks) {
                        continue;
                    }
                    let landed = auras.apply(moved);
                    push_landed(&mut events, actor, moved, landed);
                }
            }
            for _ in &taken {
                for (trigger, _) in dispel_triggers(spell, leaf) {
                    let recipient = match trigger.to {
                        crate::data::Recipient::Caster => actor,
                        crate::data::Recipient::Bearer => target,
                    };
                    if self.fighters[recipient].health == 0 {
                        continue;
                    }
                    for effect in &trigger.effects {
                        match *effect {
                            SpellEffect::Heal { amount, .. } => {
                                let amount = healing(pre_combat, actor, recipient, amount);
                                let max = self.fighters[recipient].max_health();
                                let restored = effects::apply_heal(
                                    &mut self.fighters[recipient].health,
                                    max,
                                    amount,
                                );
                                if restored > 0 {
                                    events.push(ArenaEvent::Healed {
                                        actor,
                                        target: recipient,
                                        amount: restored,
                                        source: Source::Spell(spell),
                                        critical: false,
                                    });
                                }
                            }
                            SpellEffect::GainResource { resource, amount } => {
                                later_gains.push((recipient, resource, amount));
                            }
                            // Validation allows nothing else (ADR 0105).
                            _ => {}
                        }
                    }
                }
            }
        }
        queued.gains.extend(later_gains);
        // Consumes (ADR 0116) take the caster's auras whose remaining
        // damage their casts dealt (by effect: not one first landing this
        // tick), after this tick's auras land.
        for &(actor, target, of, counted) in &queued.consumes {
            if self.fighters[target].health == 0 {
                continue;
            }
            let mut taken = Vec::new();
            self.fighters[target].auras.remove_where(|aura| {
                let take = aura.caster == actor
                    && aura.spell == of
                    && counted & (1u64 << (aura.effect % 64)) != 0;
                if take {
                    taken.push(*aura);
                }
                take
            });
            for aura in taken {
                events.push(ArenaEvent::AuraRemoved {
                    actor,
                    target,
                    spell: aura.spell,
                    effect: aura.effect,
                    reason: AuraRemoval::Consumed,
                });
            }
        }
        // Cooldown changes (ADR 0114), after this tick's auras.
        self.land_cooldowns(&queued.cooldowns, &applications);
        // Strains spread (ADR 0116) once this tick's auras are in place; a
        // client replaying its own movement leaves that to the server.
        if !self.replaying {
            self.spread_strains(&mut events);
        }
        // Moves (ADR 0106), in the order queued, after this tick's damage
        // and auras, for the living.
        for &queued_move in &queued.moves {
            self.apply_move(queued_move, pre_combat, &mut events);
        }
        // Summons (ADR 0110), after this tick's moves: those the casts
        // spent go, then the queued summons rise (none in a place that
        // fell this tick), then orders land. A summon gone this way did
        // not die.
        let mut gone = [false; MAX_ROSTER];
        for &unit in consumed.iter().chain(&queued.consumed) {
            self.despawn(unit, Despawn::Consumed, &mut events, &mut gone);
        }
        for summon in &queued.summons {
            for _ in 0..summon.count {
                self.raise(summon, pre_combat, &mut events, &mut gone);
            }
        }
        for command in &queued.commands {
            self.command(command);
        }
        // A hub world's training enemies never fall (the user's request of
        // 2026-12-15: a fall broke a rotation spammed on one): once every
        // blow of the tick has landed, before anyone is counted dead, they
        // keep their last health. They heal to full out of combat.
        if self.rules == Rules::Hub {
            self.spare_posts();
        }
        // Resources (ADR 0108), once everything else of the tick's combat
        // has landed: beats, gains earned by the tick's events and the
        // spells' own gains, then the holds of waiting decays.
        // Summons killed this tick (ADR 0110), for `OnPetDeath`.
        let pet_deaths: Vec<(usize, usize)> = pre_combat
            .iter()
            .enumerate()
            .filter(|&(actor, before)| {
                before.unit.is_some()
                    && before.health > 0
                    && self.fighters[actor].health == 0
                    && !gone[actor]
            })
            .filter_map(|(actor, before)| {
                killing_blow(&events, actor, before.health).map(|(killer, _)| (actor, killer))
            })
            .collect();
        self.spend_modifiers(pre_combat, &completed, &mut events);
        let completed_spells: Vec<(usize, SpellId)> = completed
            .iter()
            .map(|&(actor, spell, _)| (actor, spell))
            .collect();
        self.resource_step(
            pre_combat,
            &events,
            &queued.gains,
            (&paid, &completed_spells, &queued.blows, &pet_deaths),
            (&ambushes, &from_behind, &swapped),
        );
        // Kill refunds (ADR 0114) for those who die this tick.
        let died: Vec<usize> = (0..count)
            .filter(|&actor| {
                pre_combat[actor].health > 0 && self.fighters[actor].health == 0 && !gone[actor]
            })
            .collect();
        self.pay_refunds(&died);
        for (actor, before) in pre_combat.iter().enumerate() {
            if before.health > 0 && self.fighters[actor].health == 0 && !gone[actor] {
                let blow = killing_blow(&events, actor, before.health);
                events.push(ArenaEvent::Died {
                    actor,
                    killer: blow.map(|(killer, _)| killer),
                    source: blow.map(|(_, source)| source),
                });
                // The auras the death clears (ADR 0123), for the combat
                // log and the death recap, each marked with the enemies the
                // fallen was hidden from as the tick began or as it fell
                // (ADR 0112): they never saw its auras.
                let concealed_from = (0..count.min(64))
                    .filter(|&observer| {
                        hidden_from(&self.slots, pre_combat, observer, actor)
                            || hidden_from(&self.slots, &self.fighters, observer, actor)
                    })
                    .fold(0u64, |mask, observer| mask | 1 << observer);
                events.extend(self.fighters[actor].auras.iter().map(|aura| {
                    ArenaEvent::AuraCleared {
                        actor: aura.caster,
                        target: actor,
                        spell: aura.spell,
                        effect: aura.effect,
                        remaining_ticks: aura.remaining_ticks,
                        concealed_from,
                    }
                }));
            }
            let fighter = &mut self.fighters[actor];
            // A companion killed this tick regrows once its time is up
            // (ADR 0111).
            if before.health > 0
                && fighter.health == 0
                && !gone[actor]
                && let Some(unit) = &mut fighter.unit
                && let Some(companion) = unit.kind.unit().companion
            {
                unit.expires = self
                    .tick
                    .saturating_add(1)
                    .saturating_add(u64::from(companion.regrow_ticks))
                    .max(unit.born.saturating_add(1));
            }
            if fighter.health == 0 {
                fighter.buffered_cast = None;
                fighter.auras.clear();
                // The fallen remember nothing (ADR 0114).
                fighter.ledger = crate::procs::Ledger::default();
                fighter.diminishing.clear();
                fighter.engaged = None;
                fighter.motion = None;
                // The fallen are out of combat (ADR 0112).
                fighter.tempo.combat = 0;
            }
            if fighter.health == 0
                && let Some(active) = fighter.end_cast_early()
            {
                events.push(ArenaEvent::CastInterrupted {
                    actor,
                    spell: active.spell,
                    reason: InterruptReason::CasterDead,
                    by: None,
                });
            }
        }

        // Summons die with their owners (ADR 0110), and their companions
        // waiting to regrow never do (ADR 0111).
        for actor in 0..self.fighters.len() {
            if let Some(unit) = self.fighters[actor].unit
                && self.fighters[unit.owner].health == 0
            {
                if self.fighters[actor].health > 0 {
                    self.despawn(actor, Despawn::OwnerDied, &mut events, &mut gone);
                } else if let Some(unit) = &mut self.fighters[actor].unit
                    && unit.kind.unit().is_companion()
                {
                    unit.expires = unit.born;
                }
            }
        }

        // An auto attack ends with its enemy (ADR 0099): not on whoever the
        // player selects next, nor on this one standing up again.
        for actor in 0..self.fighters.len() {
            if self.fighters[actor].unit.is_none()
                && let Some(engaged) = self.fighters[actor].engaged
                && self.fighters[engaged.actor].health == 0
            {
                self.fighters[actor].engaged = None;
            }
        }

        if self.rules == Rules::Hub {
            // A hub world never ends; the fallen stand up again later.
            self.count_the_fallen();
        } else {
            self.finish_round_if_over(&mut events);
            if self.result.is_some() {
                self.tick = self.tick.saturating_add(1);
                self.stand_walls(&mut events);
                return events;
            }
        }

        // 4w. Whoever stands where a wall rises is moved out of it (ADR
        // 0232), wherever this tick's walking and moves left them.
        self.ease_out_of_walls();

        // 5. Vertical motion: landing on the floor or on a block whose top
        // the feet were above (ADR 0141).
        for fighter in &mut self.fighters {
            let mut motion = fighter.motion();
            motion.fall(&self.layout);
            fighter.set_motion(motion);
        }
        // Whatever moved a practice post this tick, it ends it on its post.
        self.pin_posts();
        // Whatever moved a unit this tick (a teleport, a charge, a leap), a
        // closed gate holds it in its start room (ADR 0119).
        self.hold_behind_gates(&gates, &mut events);

        // 6. End-of-tick timer decay and passive resource regeneration and
        // decay, each resource by its own rates (ADR 0094).
        let next_tick = self.tick.saturating_add(1);
        let due = |rate: Option<crate::spells::Regen>| {
            rate.filter(|rate| next_tick.is_multiple_of(rate.every_ticks))
                .map_or(0, |rate| rate.amount)
        };
        let health_regen = &crate::data::CombatData::embedded().rules().health_regen;
        let health_permille = self.health_permille;
        // Never in a client's replay: its health is what the server sent.
        let health_step = health_permille > 0
            && !self.replaying
            && next_tick.is_multiple_of(u64::from(crate::data::ticks(health_regen.every_ms)));
        // Threshold auras (ADR 0108) by the resources the tick's combat
        // left, before the auras count down.
        self.hold_thresholds(&mut events);
        // Summons whose time is up dissolve (ADR 0110); a companion has no
        // lifetime, and one waiting regrows once its time is up (ADR 0111).
        // A mirror fades once the unit it stands by is down or farther
        // than its leash from its owner, and a companion's harrying ends
        // there too. Guarding a fallen ally ends: a unit goes free, a
        // companion back to heel. A guard whose mark went this tick
        // (purged, run out or pushed out) ends too: `(owner, ally, kind)`.
        let unmarked: Vec<(usize, usize, crate::spells::SummonId)> = events
            .iter()
            .filter_map(|event| match *event {
                ArenaEvent::AuraRemoved {
                    actor,
                    target,
                    spell,
                    effect,
                    ..
                } => match spell.spell().leaves().get(usize::from(effect)) {
                    Some(SpellEffect::CommandSummons {
                        summon, mark: true, ..
                    }) => Some((actor, target, *summon)),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        let mut gone = [false; MAX_ROSTER];
        for actor in 0..self.fighters.len() {
            let Some(unit) = self.fighters[actor].unit else {
                continue;
            };
            let def = unit.kind.unit();
            let owner = &self.fighters[unit.owner];
            let beyond = |aim: usize| {
                self.fighters.get(aim).is_none_or(|aimed| {
                    aimed.health == 0
                        || owner
                            .position
                            .distance_squared(aimed.position)
                            .unsigned_abs()
                            > u64::from(def.leash_mm).pow(2)
                })
            };
            let lapsed = match unit.order {
                crate::summons::Order::Attack { target } => beyond(target),
                _ => false,
            };
            if let crate::summons::Order::Guard { ally } = unit.order
                && self.fighters[actor].health > 0
                && (self.fighters.get(ally).is_none_or(|ally| ally.health == 0)
                    || unmarked.contains(&(unit.owner, ally, unit.kind)))
            {
                let state = self.fighters[actor].unit.as_mut().expect("a unit");
                state.order = crate::summons::Order::Free;
                state.order_until = 0;
                state.swing_percent = 0;
            }
            if def.is_companion() {
                if unit.awaits_regrowth(self.fighters[actor].health) && next_tick >= unit.expires {
                    self.regrow(actor, next_tick, &mut events);
                } else if lapsed && self.fighters[actor].health > 0 {
                    let state = self.fighters[actor].unit.as_mut().expect("a unit");
                    state.order = crate::summons::Order::Free;
                    state.order_until = 0;
                    state.swing_percent = 0;
                }
            } else if next_tick >= unit.expires || (def.mirror.is_some() && lapsed) {
                self.despawn(actor, Despawn::Expired, &mut events, &mut gone);
            }
        }
        // Leashed links (ADR 0113) count the ticks their ends stand apart
        // and break at their break time, or when their caster is down.
        self.hold_leashes(&mut events);
        // Auras with a proc that ran out (ADR 0114: `OnExpire`).
        let mut expired: Vec<(usize, Aura)> = Vec::new();
        // A capped gain's window is a second of the match clock.
        let new_second = next_tick.is_multiple_of(crate::TICKS_PER_SECOND);
        for (target, fighter) in self.fighters.iter_mut().enumerate() {
            fighter.ledger.count_down();
            if new_second {
                fighter.ledger.window = [0; crate::spells::MAX_RESOURCES];
            }
            fighter.gcd_remaining = fighter.gcd_remaining.saturating_sub(1);
            fighter.lockouts.decay();
            fighter.swing_remaining = fighter.swing_remaining.saturating_sub(1);
            for cd in &mut fighter.cooldowns {
                *cd = cd.saturating_sub(1);
            }
            fighter.diminishing.decay();
            // Damage over time an immunity paused (ADR 0104) keeps its time,
            // by the bearer's auras as this tick began.
            let bearer = pre_combat.get(target);
            let frozen = |aura: &Aura| bearer.is_some_and(|bearer| bearer.auras.pauses(aura));
            for aura in fighter.auras.decay_except(frozen).iter() {
                if matches!(aura.spec().map(|spec| spec.effect), Some(AuraEffect::Proc)) {
                    expired.push((target, *aura));
                }
                events.push(ArenaEvent::AuraRemoved {
                    actor: aura.caster,
                    target,
                    spell: aura.spell,
                    effect: aura.effect,
                    reason: AuraRemoval::Expired,
                });
            }
            // Health out of combat (ADR 0191): players' fighters only, never
            // in stealth, changed by healing taken like a heal. No event: it
            // is neither logged nor drawn as a heal.
            if fighter.health > 0
                && fighter.unit.is_none()
                && !fighter.tempo.in_combat()
                && !self
                    .slots
                    .get(target)
                    .is_some_and(|slot| slot.occupant.is_post())
                && health_step
                && !crate::stealth::is_stealthed(&fighter.auras)
            {
                let max = fighter.max_health();
                let step = crate::auras::rated(
                    health_regen.step(max, health_permille),
                    fighter.auras.healing_taken_percent(),
                );
                effects::apply_heal(&mut fighter.health, max, step);
            }
            // Regeneration, at the rate of being in or out of combat (ADR
            // 0191) and scaled by `ResourceRates` auras, then decay
            // unless it waits (its hold runs) or an aura pauses it
            // (ADR 0108); then the holds and the beat count down.
            if fighter.health > 0 {
                for (slot, kit) in fighter.class_kit().resources.iter().enumerate() {
                    let value = &mut fighter.resources.as_mut_slice()[slot];
                    let rate = if fighter.tempo.in_combat() {
                        kit.regen
                    } else {
                        kit.regen_out_of_combat
                    };
                    let regen =
                        crate::auras::rated(due(rate), fighter.auras.regen_percent(kit.resource));
                    effects::gain_resource(value, kit.max, regen);
                    let waits =
                        fighter.tempo.holds[slot] > 0 || fighter.auras.decay_paused(kit.resource);
                    if !waits {
                        let left = value.saturating_sub(due(kit.decay));
                        *value = fighter.auras.kept(kit.resource, *value, left);
                    }
                }
            }
            fighter.tempo.count_down();
        }
        self.fire_expiries(&expired, pre_combat, &mut events);
        // Counters (ADR 0231), by all the tick did; the server's alone.
        if !self.replaying {
            self.count_levels(pre_combat, (&completed_spells, &vented), &mut events);
        }
        // An expiring proc's teleport (to the companion) is held too.
        self.hold_behind_gates(&gates, &mut events);
        // The gates open with the next tick (ADR 0119): the round starts.
        if preparing && next_tick == self.preparation_ticks {
            self.start_round(&mut events);
        }
        // After the combat timers counted down: a training enemy that has
        // just left combat is full as the tick ends.
        // Last, once nothing else this tick may change a healing dummy's
        // health: its wait runs exactly while it is full.
        if self.rules == Rules::Hub {
            self.heal_resting_training_enemies();
            self.time_healing_dummies();
            self.apply_cheats();
        }
        for (actor, spell) in toggled {
            if let Some(fighter) = self.fighters.get_mut(actor)
                && let Some(toggle) = spell.spell().toggle
                && own_stealth_age(fighter, actor, spell).is_none()
            {
                fighter.cooldowns[spell.index()] = toggle.cooldown_ticks;
            }
        }
        self.tick = next_tick;
        self.stand_walls(&mut events);
        events
    }
}

//! Walking, how a body meets its terrain, and moves by spells
//! (ADR 0106): charges, leaps, pushes, pulls and fear.

use super::*;

/// 7.2 m/s at 30 Hz.
pub const MOVE_PER_TICK: i32 = 240;
/// Millimetres/tick and millimetres/tick² (30 Hz): 0.83 s airtime, 1.56 m apex
/// (ADR 0175).
pub const JUMP_SPEED: i32 = 240;
pub const GRAVITY: i32 = 20;

impl Arena {
    /// Applies one queued move (ADR 0106). An enemy's knockback, pull,
    /// teleport or swap is refused by displacement immunity (and immunity
    /// to crowd control or harmful effects), as the tick began, and counts
    /// toward the unit's Displacement diminishing returns: a diminished one
    /// moves its share of the way, an immune step not at all (a swap moves
    /// fully or not at all). A friend's move and the caster's own count
    /// neither. A knockback or a pull, anyone's, is refused by a root the
    /// unit held as the tick began (the user's decision, 2026-12-12), after
    /// immunity and before diminishing returns, so it counts no DR; a root
    /// landing this tick (the same cast's `after_move` root) or during the
    /// move does not stop it, and teleports and swaps ignore roots. A
    /// timed move replaces any move in progress; a teleport ends it. Each
    /// move that lands sends `Displaced`, each refusal
    /// `DisplacementResisted`.
    pub(super) fn apply_move(
        &mut self,
        QueuedMove {
            actor,
            spell,
            unit,
            what,
        }: QueuedMove,
        pre_combat: &[Combatant],
        events: &mut Vec<ArenaEvent>,
    ) {
        use crate::diminishing::DrKind;
        use crate::forced::{distance, toward, travel};
        let rules = crate::data::CombatData::embedded().rules();
        let moved = match what {
            Moving::Swap { with } => with,
            _ => unit,
        };
        if self.fighters[unit].health == 0 || self.fighters[moved].health == 0 {
            return;
        }
        // A hub's training enemies stand on their posts (ADR 0075): nothing
        // moves them, a swap included, and nothing says it did.
        if self.is_post(moved) || self.is_post(unit) {
            return;
        }
        let from = self.fighters[moved].position;
        // Whether a root holds this move's unit (knockbacks and pulls).
        let held = match what {
            Moving::Timed { kind, .. } => {
                matches!(kind, Displacement::Knockback | Displacement::Pull)
                    && moved != actor
                    && pre_combat[moved].auras.controls().has(Control::Root)
            }
            _ => false,
        };
        // How far a move of `full` mm may go: `None` refused.
        let allowed = |full: u32, fighters: &mut [Combatant], events: &mut Vec<ArenaEvent>| {
            let enemy = moved != actor && friendly(&self.slots, actor, moved) == Some(false);
            if !enemy && !held {
                return Some(full);
            }
            let reason = if enemy && pre_combat[moved].auras.immunity().refuses_displacement() {
                Resisted::Immune
            } else if held {
                Resisted::Rooted
            } else if let Some(share) =
                fighters[moved]
                    .diminishing
                    .apply(DrKind::Displacement, full.max(1), rules)
            {
                return Some(share.min(full));
            } else {
                Resisted::Diminished
            };
            events.push(ArenaEvent::DisplacementResisted {
                actor,
                target: moved,
                spell,
                reason,
            });
            None
        };
        match what {
            Moving::Timed {
                kind,
                goal,
                length,
                pace,
                untargetable,
            } => {
                let Some(share) = allowed(length, &mut self.fighters, events) else {
                    return;
                };
                let (goal, to) = match goal {
                    MotionGoal::Point(point) => {
                        let end = toward(from, point, share);
                        (MotionGoal::Point(end), end)
                    }
                    MotionGoal::Unit { actor: target, .. } => {
                        (goal, self.fighters[target].position)
                    }
                };
                let (step_mm, mut remaining_ticks) = pace.plan(share);
                // A charge at a speed follows its target until it arrives,
                // however it runs, for at most the longest move.
                if matches!(goal, MotionGoal::Unit { .. }) && matches!(pace, Pace::Step(_)) {
                    remaining_ticks = crate::forced::MAX_MOTION_TICKS;
                }
                let fighter = &mut self.fighters[moved];
                fighter.motion = Some(ForcedMotion {
                    kind,
                    spell,
                    goal,
                    step_mm,
                    remaining_ticks,
                    untargetable,
                });
                fighter.momentum = Position { x: 0, z: 0 };
                // Crowd control this cast put on the unit it moves, timed
                // from the landing (`after_move`): it waits out the move.
                if moved != actor {
                    hold_through_move(&mut fighter.auras, spell, actor, remaining_ticks);
                }
                events.push(ArenaEvent::Displaced {
                    actor,
                    target: moved,
                    spell,
                    kind,
                    from,
                    to,
                });
            }
            Moving::Teleport { to, face, used } => {
                let full = distance(from, to);
                let Some(share) = allowed(full, &mut self.fighters, events) else {
                    return;
                };
                // A diminished teleport lands its share of the way, or as
                // near it as the walls let it: walked to that point from
                // the full landing and from the start, whichever gets
                // nearer (the start on a tie). Never past a wall into a
                // building, even onto open floor there.
                let to = if share >= full {
                    to
                } else {
                    let part = toward(from, to, share);
                    let back = travel(&self.layout, to, part);
                    let out = travel(&self.layout, from, part);
                    if distance(back, part) < distance(out, part) {
                        back
                    } else {
                        out
                    }
                };
                let fighter = &mut self.fighters[moved];
                put_down(fighter, to, &self.layout);
                if let Some(face) = face {
                    fighter.facing = face;
                }
                events.push(ArenaEvent::Displaced {
                    actor,
                    target: moved,
                    spell,
                    kind: Displacement::Teleport,
                    from,
                    to,
                });
                // The anchor it landed on closes (ADR 0117), only once
                // the unit has moved.
                if let Some((owner, anchor)) = used {
                    anchor_step::consume_moved(&mut self.fighters, owner, spell, anchor, events);
                }
            }
            Moving::Swap { with } => {
                let mine = self.fighters[unit].position;
                if allowed(distance(mine, from), &mut self.fighters, events).is_none() {
                    return;
                }
                for (who, from, to) in [(unit, mine, from), (with, from, mine)] {
                    let fighter = &mut self.fighters[who];
                    put_down(fighter, to, &self.layout);
                    events.push(ArenaEvent::Displaced {
                        actor,
                        target: who,
                        spell,
                        kind: Displacement::Teleport,
                        from,
                        to,
                    });
                }
            }
        }
    }

    /// One tick of `actor` walking along `axes` at `speed` percent
    /// (ADR 0064), kept within `gate` while its start room's gate is closed
    /// (ADR 0119). `true` when they walked or were asked to.
    pub(super) fn walk(
        &mut self,
        actor: usize,
        axes: Axes,
        speed: i32,
        gate: Option<crate::map::Rect>,
    ) -> bool {
        let layout = &self.layout;
        let fighter = &mut self.fighters[actor];
        let mut motion = fighter.motion();
        let slides = slides_round(fighter);
        let walked = motion.walk_at(
            axes,
            speed,
            &Gated {
                layout,
                gate,
                slides,
            },
        );
        fighter.set_motion(motion);
        walked
    }

    /// `actor`'s move this tick in the air after leaving the ground standing
    /// still ([`crate::motion::Motion::nudge`]), kept within `gate`.
    pub(super) fn nudge(
        &mut self,
        actor: usize,
        axes: Axes,
        speed: i32,
        gate: Option<crate::map::Rect>,
    ) -> bool {
        let layout = &self.layout;
        let fighter = &mut self.fighters[actor];
        let mut motion = fighter.motion();
        let slides = slides_round(fighter);
        let moved = motion.nudge(
            axes,
            speed,
            &Gated {
                layout,
                gate,
                slides,
            },
        );
        fighter.set_motion(motion);
        moved
    }
}

/// The layout as a body moves through it, kept [`behind`] a closed gate.
pub(super) struct Gated<'a> {
    pub(super) layout: &'a Layout,
    pub(super) gate: Option<crate::map::Rect>,
    /// Slides round whatever it runs into ([`slides_round`]).
    pub(super) slides: bool,
}

/// Whether nobody steers `fighter`: a summon, which walks straight at what
/// it is after, and one driven by fear. They slide round what is in their
/// way; a player's own step stops at it (ADR 0190).
pub(super) fn slides_round(fighter: &Combatant) -> bool {
    fighter.unit.is_some() || fighter.auras.flight().is_some()
}

impl crate::motion::Terrain for Gated<'_> {
    fn slide(&self, at: Position, by: Position, feet: i32) -> Position {
        if self.slides {
            return behind(self.gate, self.layout.slide_at(at, by, feet));
        }
        let to = self.layout.step_at(at, by, feet);
        let kept = behind(self.gate, to);
        // Straight into the closed gate: it stops there too.
        if kept != to && crate::map::head_on(at, by, kept) {
            return crate::map::along(at, by, |p| behind(self.gate, p) == p);
        }
        kept
    }

    fn ground(&self, at: Position, feet: i32) -> i32 {
        self.layout.ground(at, feet)
    }
}

/// Puts `fighter` at `to` at once (a teleport or a swap, ADR 0106): on the
/// highest surface there (the floor, or the block a swapped unit stood on,
/// ADR 0141), out of any jump and any timed move, so it may jump again
/// on the next tick (the user's requests, 2026-12-15 for Shadeslip and
/// 2026-12-18 for every other). One still on the ground keeps a jump
/// pressed this tick: its rise starts in this tick's fall step.
pub(super) fn put_down(fighter: &mut Combatant, to: Position, layout: &Layout) {
    if fighter.height > layout.ground(fighter.position, fighter.height) {
        fighter.vertical_velocity = 0;
    }
    fighter.position = to;
    fighter.height = layout.top_at(to);
    fighter.momentum = Position { x: 0, z: 0 };
    fighter.motion = None;
}

/// What a [`QueuedMove`] does.
#[derive(Clone, Copy, Debug)]
pub(super) enum Moving {
    /// A timed move toward `goal`, `length` mm long at full strength.
    Timed {
        kind: Displacement,
        goal: MotionGoal,
        length: u32,
        pace: crate::forced::Pace,
        untargetable: bool,
    },
    /// An instant move to `to` (reached from where it starts or from its
    /// anchor, so never inside a wall), turning to `face`. Onto `used`,
    /// `(owner, anchor as the tick began)`, a ground anchor its spell may
    /// consume once the unit has moved (ADR 0117).
    Teleport {
        to: Position,
        face: Option<u16>,
        used: Option<(usize, crate::anchors::Anchor)>,
    },
    /// The unit and `with` trade places.
    Swap { with: usize },
}

/// Where `actor`'s knockback, pull or target teleport `effect` sends
/// `target` (ADR 0106), by the positions after this tick's movement: a
/// knockback `distance_mm` straight away from the caster, the area's
/// centre or along the caster's facing; a pull toward the caster, the
/// point in front of it or the area's centre, at most `distance_mm` and
/// `stop_mm` short; a teleport to the point in front of the caster that
/// the walls let it reach. `None` when it would not move.
pub(super) fn forced_move(
    actor: usize,
    spell: SpellId,
    effect: &SpellEffect,
    target: usize,
    before: Before,
    taken: &[(usize, crate::anchors::Anchor)],
) -> Option<Moving> {
    use crate::forced::{KnockFrom, MotionGoal, PullTo, along, distance, short_of, toward};
    let caster = &before.pre_combat[actor];
    let at = before.pre_combat[target].position;
    let facing = crate::area::facing_direction(caster.facing);
    let centre = before.anchor.unwrap_or(caster.position);
    let timed = |kind, goal: Position, pace| {
        let length = distance(at, goal);
        (length > 0).then_some(Moving::Timed {
            kind,
            goal: MotionGoal::Point(goal),
            length,
            pace,
            untargetable: false,
        })
    };
    match *effect {
        SpellEffect::Knockback {
            distance_mm,
            from,
            pace,
        } => {
            let direction = match from {
                KnockFrom::Facing => facing,
                KnockFrom::Caster => {
                    crate::area::direction_to(caster.position, at).unwrap_or(facing)
                }
                KnockFrom::Centre => crate::area::direction_to(centre, at).unwrap_or(facing),
            };
            timed(
                Displacement::Knockback,
                along(at, direction, i64::from(distance_mm)),
                pace,
            )
        }
        SpellEffect::Pull {
            to,
            distance_mm,
            stop_mm,
            pace,
        } => {
            let end = match to {
                PullTo::Caster => short_of(at, caster.position, stop_mm),
                PullTo::CasterFront => along(caster.position, facing, i64::from(stop_mm)),
                PullTo::Centre => short_of(at, centre, stop_mm),
            };
            timed(Displacement::Pull, toward(at, end, distance_mm), pace)
        }
        SpellEffect::TeleportTarget {
            to: crate::forced::TargetTo::Anchor,
            ..
        } => {
            // Onto the newest anchor the spell finds (ADR 0117: Misplace).
            let used = newest_anchor(before.pre_combat, actor, spell, Some(target), taken)?;
            (used.1.centre != at).then_some(Moving::Teleport {
                to: used.1.centre,
                face: None,
                used: Some(used),
            })
        }
        SpellEffect::TeleportTarget { offset_mm, .. } => {
            let wanted = along(caster.position, facing, i64::from(offset_mm));
            let to = crate::forced::travel(before.layout, caster.position, wanted);
            (to != at).then_some(Moving::Teleport {
                to,
                face: None,
                used: None,
            })
        }
        _ => None,
    }
}

/// Queues `actor`'s own move from `prepared` (ADR 0106): a charge at its
/// target, a leap or dash (to the cast's point, or in the direction it
/// walked this tick, else by its facing), a teleport (to the point,
/// forward, behind or beside its target, as far as walls let it), or a
/// swap with its target.
pub(super) fn queue_caster_move(
    actor: usize,
    prepared: &PreparedCast,
    effect: &SpellEffect,
    before: Before,
    out: &mut Outcome,
) {
    use crate::forced::{
        SelfGoal, Standing, TeleportTo, along, backward, distance, heading, travel,
    };
    // The caster's companion (ADR 0111): it leaps for a companion's move,
    // and is the place of a teleport to it or a swap with it.
    let companion = prepared
        .spell
        .relay
        .and_then(|relay| relay_companion(before.pre_combat, actor, relay));
    let mover = match *effect {
        SpellEffect::SelfMove {
            companion: true, ..
        } => match companion {
            Some(companion) => companion,
            None => return,
        },
        _ => actor,
    };
    let caster = &before.pre_combat[mover];
    let at = caster.position;
    let facing = crate::area::facing_direction(caster.facing);
    // Nothing moves to itself; a companion's move may go to its owner
    // (Stand Over on the keeper, decided 2026-12-14, proposed).
    let target = prepared.target_id.filter(|&target| target != mover);
    let what = match *effect {
        SpellEffect::SelfMove {
            kind,
            goal,
            pace,
            untargetable,
            ..
        } => {
            let (goal, length) = match goal {
                SelfGoal::Target { stop_mm } => {
                    let Some(target) = target else {
                        return;
                    };
                    let length =
                        distance(at, before.pre_combat[target].position).saturating_sub(stop_mm);
                    (
                        MotionGoal::Unit {
                            actor: target,
                            stop_mm,
                        },
                        length,
                    )
                }
                SelfGoal::Point => {
                    let Some(point) = prepared.point else {
                        return;
                    };
                    (MotionGoal::Point(point), distance(at, point))
                }
                SelfGoal::Movement {
                    distance_mm,
                    standing,
                } => {
                    let direction = heading(caster.momentum).unwrap_or(match standing {
                        Standing::Facing => facing,
                        Standing::Backward => backward(caster.facing),
                    });
                    (
                        MotionGoal::Point(along(at, direction, i64::from(distance_mm))),
                        distance_mm,
                    )
                }
            };
            if length == 0 {
                return;
            }
            Moving::Timed {
                kind,
                goal,
                length,
                pace,
                untargetable,
            }
        }
        SpellEffect::Teleport {
            to,
            distance_mm,
            offset_mm,
            ..
        } => match to {
            TeleportTo::Point => {
                let Some(point) = prepared.point else {
                    return;
                };
                Moving::Teleport {
                    to: point,
                    face: None,
                    used: None,
                }
            }
            TeleportTo::Forward => Moving::Teleport {
                to: travel(before.layout, at, along(at, facing, i64::from(distance_mm))),
                face: None,
                used: None,
            },
            // To the newest anchor found (ADR 0117: Stepthrough), else
            // forward as far as walls let it, if the data says how far.
            TeleportTo::Anchor => {
                match newest_anchor(
                    before.pre_combat,
                    actor,
                    prepared.spell.id,
                    prepared.target_id,
                    &out.queued.taken_anchors,
                ) {
                    Some(used) => {
                        // It serves one cast this tick.
                        out.queued.taken_anchors.push(used);
                        Moving::Teleport {
                            to: used.1.centre,
                            face: None,
                            used: Some(used),
                        }
                    }
                    None if distance_mm > 0 => Moving::Teleport {
                        to: travel(before.layout, at, along(at, facing, i64::from(distance_mm))),
                        face: None,
                        used: None,
                    },
                    None => return,
                }
            }
            TeleportTo::BehindTarget | TeleportTo::BesideTarget => {
                let Some(target) = target else {
                    return;
                };
                let unit = &before.pre_combat[target];
                let Some(landing) = beside_unit(before.layout, unit, at, to, offset_mm) else {
                    return;
                };
                // Behind it, it turns to face the target, wherever a wall
                // made it land.
                let face = to.faces_target().then(|| {
                    binary_atan2(
                        i64::from(landing.x) - i64::from(unit.position.x),
                        i64::from(landing.z) - i64::from(unit.position.z),
                    )
                });
                Moving::Teleport {
                    to: landing,
                    face,
                    used: None,
                }
            }
            // Beside the caster's companion (ADR 0111), as beside an ally.
            TeleportTo::Companion => {
                let Some(companion) = companion else {
                    return;
                };
                let unit = &before.pre_combat[companion];
                let Some(landing) =
                    beside_unit(before.layout, unit, at, TeleportTo::BesideTarget, offset_mm)
                else {
                    return;
                };
                Moving::Teleport {
                    to: landing,
                    face: None,
                    used: None,
                }
            }
        },
        // With its companion (ADR 0111) or its target.
        SpellEffect::Swap {
            companion: true, ..
        } => {
            let Some(with) = companion else {
                return;
            };
            Moving::Swap { with }
        }
        SpellEffect::Swap { .. } => {
            let Some(with) = target else {
                return;
            };
            Moving::Swap { with }
        }
        _ => return,
    };
    out.queued.moves.push(QueuedMove {
        actor,
        spell: prepared.spell.id,
        unit: mover,
        what,
    });
}

/// Where a teleport `offset_mm` behind (or beside) `unit` lands (ADR 0106):
/// behind it (beside it on the caster's side, standing at `caster`), else
/// on its flanks, else on the caster's side, the first that walls leave
/// room for without the two bodies overlapping; with none, the roomiest.
/// `None` when no way out from the unit is open at all.
pub(super) fn beside_unit(
    layout: &Layout,
    unit: &Combatant,
    caster: Position,
    to: crate::forced::TeleportTo,
    offset_mm: u32,
) -> Option<Position> {
    use crate::area::{QUARTER_TURN, direction_to, facing_direction};
    use crate::forced::{TeleportTo, along, backward, distance, travel};
    let caster_side = direction_to(unit.position, caster);
    let first = match to {
        TeleportTo::BehindTarget => Some(backward(unit.facing)),
        _ => caster_side.or_else(|| Some(backward(unit.facing))),
    };
    let flank = |turn: u16| Some(facing_direction(unit.facing.wrapping_add(turn)));
    let room = (2 * BODY_RADIUS as u32).min(offset_mm);
    let mut roomiest: Option<(u32, Position)> = None;
    for direction in [
        first,
        flank(QUARTER_TURN),
        flank(QUARTER_TURN.wrapping_neg()),
        caster_side,
    ]
    .into_iter()
    .flatten()
    {
        let landing = travel(
            layout,
            unit.position,
            along(unit.position, direction, i64::from(offset_mm)),
        );
        let gap = distance(unit.position, landing);
        if gap >= room {
            return Some(landing);
        }
        if roomiest.is_none_or(|(best, _)| gap > best) {
            roomiest = Some((gap, landing));
        }
    }
    roomiest
        .filter(|&(gap, _)| gap > 0)
        .map(|(_, landing)| landing)
}

/// Lengthens the crowd control `caster`'s `spell` left on a unit by the
/// `ticks` of the move it starts on that unit, for each effect marked
/// `after_move` (ADR 0106): a root that lasts its full time after the pull
/// lands, not from the cast. An aura's time stays within
/// [`crate::auras::AuraSpec::longest_ticks`].
fn hold_through_move(auras: &mut crate::auras::Auras, spell: SpellId, caster: usize, ticks: u32) {
    let leaves = spell.spell().leaves();
    for slot in 0..auras.len() {
        let Some(aura) = auras.get_mut(slot) else {
            continue;
        };
        let after_move = leaves.get(usize::from(aura.effect)).is_some_and(|effect| {
            matches!(
                effect,
                SpellEffect::CrowdControl {
                    after_move: true,
                    ..
                }
            )
        });
        if aura.spell == spell && aura.caster == caster && after_move {
            aura.remaining_ticks = aura.remaining_ticks.saturating_add(ticks);
        }
    }
}

/// Whom a fleeing unit under `flight` runs from (ADR 0118): its caster, or
/// for `Companion` the companion its ability is relayed through while
/// that one stands (the caster while it is down).
pub(super) fn flees_from(fighters: &[Combatant], flight: &Aura) -> usize {
    let rules = flight.spec().and_then(|spec| spec.hold);
    match rules.map(|rules| rules.flee_from) {
        Some(crate::spells::FleeFrom::Companion) => flight
            .spell
            .spell()
            .relay
            .and_then(|relay| companion_of(fighters, flight.caster, relay.summon))
            .unwrap_or(flight.caster),
        _ => flight.caster,
    }
}

/// A feared fighter at `at` runs straight away from `from` at full stick,
/// facing where it runs (ADR 0064). `None` when they stand on one spot.
pub(super) fn flee(from: Position, at: Position) -> Option<(Axes, u16)> {
    let dx = i64::from(at.x) - i64::from(from.x);
    let dz = i64::from(at.z) - i64::from(from.z);
    // Squares of i32 differences fit in i128 (and their root in i64).
    let length = ((dx as i128 * dx as i128 + dz as i128 * dz as i128) as u128).isqrt() as i64;
    if length == 0 {
        return None;
    }
    let limit = i64::from(AXIS_LIMIT);
    let axes = Axes {
        x: (dx * limit / length) as i16,
        z: (dz * limit / length) as i16,
    };
    // Facing angle θ looks along (−sin θ, −cos θ).
    Some((axes, binary_atan2(-dx, -dz)))
}

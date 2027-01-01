//! What a session sends: inputs, actions and pings.

use arena_protocol::{ClientMessage, InputFrame, WireAction, WireSpell};
use arena_sim::arena::{ActorInput, Axes, CastAction};
use arena_sim::spells::SpellId;

use crate::network::view::place;
use crate::network::{Phase, Session};

/// Inputs sent in one rendered frame at most. After a stall (a tab back
/// from the background) the fixed clock catches up with a burst; the rest
/// of the burst is neither sent nor predicted, so both sides agree.
const MAX_INPUTS_PER_FRAME: u32 = 2;

impl Session {
    /// The input frame for this tick, if joined. `attack` is a local index.
    #[cfg(test)]
    pub fn input(
        &mut self,
        movement: [i16; 2],
        facing: u16,
        jump: bool,
        attack: Option<usize>,
        now: f64,
    ) -> Option<Vec<u8>> {
        self.input_action(
            movement,
            facing,
            jump,
            attack.map(|target| CastAction::Cast {
                spell: SpellId::named("pulse"),
                target: Some(target),
            }),
            None,
            now,
        )
    }

    /// Sets the cast buffer (in ticks) sent with later casts.
    pub fn set_cast_buffer(&mut self, ticks: u8) {
        self.cast_buffer = ticks;
    }

    /// Cancels the player's own buffs of `spell` with the next input sent
    /// (ADR 0146). The server's snapshot shows the result; nothing is
    /// predicted.
    pub fn cancel_aura(&mut self, spell: SpellId) {
        self.cancel_aura = Some(spell);
    }

    /// The input frame for this tick with any spell or cast-cancel action.
    /// Target indices inside `action` and `selected`, the unit the player has
    /// selected, are local indices (0 = local player).
    pub fn input_action(
        &mut self,
        movement: [i16; 2],
        facing: u16,
        jump: bool,
        action: Option<CastAction>,
        selected: Option<usize>,
        now: f64,
    ) -> Option<Vec<u8>> {
        if !self.joined() {
            return None;
        }
        self.steps.push_back(now);
        while self.steps.front().is_some_and(|at| now - at >= 1.0) {
            self.steps.pop_front();
        }
        self.stats.steps_per_second = self.steps.len();
        if self.frame_inputs.0 == now {
            if self.frame_inputs.1 >= MAX_INPUTS_PER_FRAME {
                self.stats.skipped_inputs += 1;
                return None;
            }
            self.frame_inputs.1 += 1;
        } else {
            self.frame_inputs = (now, 1);
        }
        self.seq += 1;
        self.sends.push_back(now);
        while self.sends.front().is_some_and(|at| now - at >= 1.0) {
            self.sends.pop_front();
        }
        self.stats.sent_per_second = self.sends.len();
        self.unacked.push_back((self.seq, now));
        // A stalled server must not grow this without bound.
        if self.unacked.len() > 256 {
            self.unacked.pop_front();
        }
        {
            // Move at once; the server's snapshots will confirm or correct.
            // Inputs sent while waiting are recorded too: the match may start
            // before they arrive, and then the server applies them.
            let predicted = self.predictor.apply(
                self.seq,
                ActorInput {
                    movement: Some(Axes {
                        x: movement[0],
                        z: movement[1],
                    }),
                    facing: Some(facing),
                    jump,
                    action: None,
                    rewind_ticks: 0,
                    cast_buffer_ticks: 0,
                    selected: None,
                    cancel_aura: None,
                },
            );
            if let (Some(predicted), Some(own)) = (predicted, self.own.as_mut()) {
                own.previous = own.current;
                own.current = place(&predicted);
            }
            self.stats.predicted_ticks = self.predictor.pending();
        }
        let wire_action = match action {
            None => WireAction::None,
            Some(CastAction::Cancel) => WireAction::CancelCast,
            Some(CastAction::Cast { spell, target }) => match target {
                None => WireAction::Cast {
                    spell: spell.into(),
                    target: None,
                },
                // A player by the order, a summon by its place (ADR 0111:
                // summons may be targeted).
                Some(local) => self
                    .server_actor(local)
                    .and_then(|actor| u8::try_from(actor).ok())
                    .map_or(WireAction::None, |server_actor| WireAction::Cast {
                        spell: spell.into(),
                        target: Some(server_actor),
                    }),
            },
            // A ground point is a world position: no local index to map
            // (ADR 0101). The aim keeps it within the wire's bounds.
            Some(CastAction::CastAt { spell, point, turn })
                if arena_sim::arena::ground_point_in_bounds(point) =>
            {
                WireAction::CastAt {
                    spell: spell.into(),
                    point: point.into(),
                    turn,
                }
            }
            Some(CastAction::CastAt { .. }) => WireAction::None,
            // The attack input (ADR 0125): the server resolves the class's
            // attack, so only the target crosses.
            Some(CastAction::Attack { target }) => self
                .server_actor(target)
                .and_then(|actor| u8::try_from(actor).ok())
                .map_or(WireAction::None, |target| WireAction::Attack { target }),
        };
        let target = selected
            .and_then(|local| self.server_actor(local))
            .and_then(|actor| u8::try_from(actor).ok());
        Some(
            ClientMessage::Input(InputFrame {
                seq: self.seq,
                movement,
                facing,
                jump,
                action: wire_action,
                view_tick: self.last_view_tick,
                cast_buffer: if matches!(
                    wire_action,
                    WireAction::Cast { .. } | WireAction::CastAt { .. } | WireAction::Attack { .. }
                ) {
                    self.cast_buffer
                } else {
                    0
                },
                target,
                cancel_aura: self.cancel_aura.take().map(WireSpell::from),
            })
            .encode(),
        )
    }

    /// A ping once a second while connected (seated players and spectators alike).
    pub fn ping(&mut self, now: f64) -> Option<Vec<u8>> {
        let active = self.joined()
            || (self.spectator && matches!(self.phase, Phase::Waiting | Phase::Playing));
        if !active || self.last_ping.is_some_and(|last| now - last < 1.0) {
            return None;
        }
        self.last_ping = Some(now);
        self.nonce = self.nonce.wrapping_add(1);
        self.pings.push_back((self.nonce, now, false));
        if self.pings.len() > 8 {
            self.pings.pop_front();
        }
        Some(ClientMessage::Ping { nonce: self.nonce }.encode())
    }
}

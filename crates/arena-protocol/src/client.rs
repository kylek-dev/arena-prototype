//! What a client sends: [`ClientMessage`], its input frame and the values
//! in it.

use super::*;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClientMessage {
    /// Must stay variant 0; see [`PROTOCOL_VERSION`].
    Hello {
        protocol: u16,
        ticket: Vec<u8>,
        /// Optional locked character look choice for this seat. Boxed so the
        /// per-tick `Input` messages stay small; the wire bytes are the same.
        appearance: Option<Box<WireAppearance>>,
        /// The class the player chose (ADR 0128): a hub world seats them
        /// as it, and refuses a class it does not offer with
        /// `ClassNotOffered` (protocol 44); a match ignores it.
        class: Option<WireClass>,
        /// The build the player chose (ADR 0168): a hub world seats them
        /// with it, none being the default build; a match plays the build
        /// its ticket names and ignores it.
        stats: Option<WireStats>,
    },
    Input(InputFrame),
    Ping {
        nonce: u32,
    },
    /// The class this player chose (ADR 0128): a hub world swaps their
    /// fighter to it at once when it offers the class, and otherwise
    /// closes the connection with `ClassNotOffered` (protocol 44); a match
    /// plays the class its ticket names and ignores it.
    SetClass {
        class: WireClass,
    },
    /// The look this player changed to (protocol 46, ADR 0057 amended
    /// 2026-12-17): a hub world relays it to everyone as the player's
    /// fresh `Member` entry, at most once a cooldown (the latest look
    /// winning); a match keeps the look locked at join and ignores it.
    /// Checked as `Hello.appearance` is. Boxed so the per-tick `Input`
    /// messages stay small; the wire bytes are the same.
    SetLook {
        appearance: Box<WireAppearance>,
    },
    /// The player's cosmetics changed (protocol 51, ADR 0151): a fresh hub
    /// ticket from the front door for the same world and player, whose
    /// signed display name, title and weapon glows a hub world relays to
    /// everyone as the player's fresh `Member` entry. A ticket for another
    /// world or player, or one that does not verify, is ignored; a match
    /// ignores it (cosmetics stay as the seat joined).
    Restyle {
        ticket: Vec<u8>,
    },
    /// The build this player changed to (protocol 54, ADR 0168): a hub
    /// world applies it; a match ignores it.
    SetStats {
        stats: WireStats,
    },
    /// This connection's client has loaded the match's map and can see it
    /// (protocol 59, ADR 0201). It only decides when a waiting match starts:
    /// nothing is gained by saying it too early. Ignored in a hub world,
    /// from a spectator, and once the match runs.
    Loaded,
}

/// Wire identifier for a spell: its [`SpellId`] index in the combat data
/// (ADR 0093), a varint. Decoding refuses an index the data does not define,
/// so a decoded `WireSpell` always names a real spell. Server and client
/// embed the same data (`Welcome.data` names its version).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WireSpell(pub(super) u16);

impl Serialize for WireSpell {
    /// The index on the wire; the data id in the JSON debug dump.
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match SpellId::from_index(usize::from(self.0)) {
            Some(spell) if serializer.is_human_readable() => serializer.serialize_str(spell.key()),
            _ => serializer.serialize_u16(self.0),
        }
    }
}

impl WireSpell {
    /// The spell's index in the combat data.
    pub const fn index(self) -> u16 {
        self.0
    }

    /// The embedded spell with data id `key` ([`SpellId::named`]).
    #[track_caller]
    pub fn named(key: &str) -> Self {
        SpellId::named(key).into()
    }
}

impl<'de> Deserialize<'de> for WireSpell {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let index = u16::deserialize(deserializer)?;
        SpellId::from_index(usize::from(index))
            .map(Self::from)
            .ok_or_else(|| {
                serde::de::Error::invalid_value(
                    serde::de::Unexpected::Unsigned(u64::from(index)),
                    &"a spell index the combat data defines",
                )
            })
    }
}

impl From<WireSpell> for SpellId {
    fn from(spell: WireSpell) -> Self {
        Self::from_index(usize::from(spell.0)).expect("decoded spells are in range")
    }
}

impl From<SpellId> for WireSpell {
    fn from(spell: SpellId) -> Self {
        Self(spell.index() as u16)
    }
}

/// A point on the floor in millimetres, for a ground cast (ADR 0101): two
/// zigzag varints. Decoding refuses a coordinate beyond
/// [`MAX_GROUND_COORD`](arena_sim::arena::MAX_GROUND_COORD) either way, so
/// a decoded point is always in bounds; the rules then judge it against the
/// map and the caster's range.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct WirePoint {
    pub x: i32,
    pub z: i32,
}

impl<'de> Deserialize<'de> for WirePoint {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename = "WirePoint")]
        struct Raw {
            x: i32,
            z: i32,
        }
        let Raw { x, z } = Raw::deserialize(deserializer)?;
        let point = Position { x, z };
        if ground_point_in_bounds(point) {
            Ok(Self { x, z })
        } else {
            Err(serde::de::Error::custom(
                "a ground point beyond MAX_GROUND_COORD",
            ))
        }
    }
}

impl From<Position> for WirePoint {
    fn from(point: Position) -> Self {
        Self {
            x: point.x,
            z: point.z,
        }
    }
}

impl From<WirePoint> for Position {
    fn from(point: WirePoint) -> Self {
        Self {
            x: point.x,
            z: point.z,
        }
    }
}

/// One combat intent carried in an [`InputFrame`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WireAction {
    #[default]
    None,
    Cast {
        spell: WireSpell,
        target: Option<u8>,
    },
    CancelCast,
    /// A ground spell cast at a point on the floor (protocol 23, ADR 0101).
    /// Decoding refuses it for any other spell, and a `Cast` of a ground
    /// spell (which needs a point).
    CastAt {
        spell: WireSpell,
        point: WirePoint,
        /// How far the wall the spell raises is turned, a binary angle
        /// (protocol 61, ADR 0232): any value is in range, 0 for every other
        /// spell. The rules judge the turned wall.
        turn: u16,
    },
    /// The attack input at a target (protocol 42, ADR 0125): the server
    /// resolves the sender's class's `attack` (its weapon engages the
    /// target, or its basic spell is cast at it).
    Attack {
        target: u8,
    },
}

impl WireAction {
    /// Whether this action names a point exactly when its spell is a
    /// ground spell (ADR 0101).
    pub fn is_valid(self) -> bool {
        match self {
            Self::None | Self::CancelCast | Self::Attack { .. } => true,
            Self::Cast { spell, .. } => !SpellId::from(spell).targets_ground(),
            Self::CastAt { spell, .. } => SpellId::from(spell).targets_ground(),
        }
    }
}

/// One input message. Several may arrive between ticks; the server merges
/// them into the sender's slot with [`InputFrame::merge_into`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputFrame {
    /// Increases by one per message; repeats and regressions are dropped.
    pub seq: u32,
    /// Planar axes, each in ±1000; the rules reject anything else.
    pub movement: [i16; 2],
    /// Binary angle, as `Combatant::facing`.
    pub facing: u16,
    pub jump: bool,
    /// Spell cast or explicit cast cancellation for this tick.
    pub action: WireAction,
    /// Authoritative server tick of the remote fighters rendered on the client
    /// when this intent was generated (`0` = unspecified / present tick only).
    /// Never trusted directly: the server clamps it monotonically to at most
    /// `MAX_LAG_COMP_TICKS` behind the current tick and validates only against
    /// server-recorded target positions.
    pub view_tick: u64,
    /// The player's cast buffer in ticks for this frame's `Cast` (`0` = off;
    /// the rules cap it at `max_cast_buffer_ticks()`).
    pub cast_buffer: u8,
    /// The unit the player has selected, if any (protocol 49): its auto
    /// attack follows it, and ends without one (ADR 0099 amended 2026-12-18).
    pub target: Option<u8>,
    /// Cancel the sender's own buffs of this spell (protocol 50, ADR
    /// 0146): a right-click on one of its buffs. The rules end only what
    /// its bearer may cancel.
    pub cancel_aura: Option<WireSpell>,
}

impl InputFrame {
    /// Convenience action for the default Pulse attack against `target`.
    pub fn pulse(target: u8) -> WireAction {
        WireAction::Cast {
            spell: WireSpell::named("pulse"),
            target: Some(target),
        }
    }

    /// Folds this frame into the slot for the next tick: the latest movement,
    /// facing, selection and non-empty combat action win, and a jump from any
    /// frame is kept, so a one-shot press is never lost between ticks and the
    /// rules still see at most one command of each kind.
    pub fn merge_into(&self, slot: &mut ActorInput) {
        slot.movement = Some(Axes {
            x: self.movement[0],
            z: self.movement[1],
        });
        slot.facing = Some(self.facing);
        slot.jump |= self.jump;
        slot.selected = Some(self.target.map(usize::from));
        // The latest cancel wins, and a frame without one keeps an earlier
        // frame's (a press is never lost between ticks).
        if let Some(spell) = self.cancel_aura {
            slot.cancel_aura = Some(spell.into());
        }
        match self.action {
            WireAction::None => {}
            WireAction::Cast { spell, target } => {
                slot.action = Some(CastAction::Cast {
                    spell: spell.into(),
                    target: target.map(usize::from),
                });
                slot.cast_buffer_ticks = self.cast_buffer.min(max_cast_buffer_ticks());
            }
            WireAction::CastAt { spell, point, turn } => {
                slot.action = Some(CastAction::CastAt {
                    spell: spell.into(),
                    point: point.into(),
                    turn,
                });
                slot.cast_buffer_ticks = self.cast_buffer.min(max_cast_buffer_ticks());
            }
            WireAction::CancelCast => {
                slot.action = Some(CastAction::Cancel);
            }
            // A caster's attack casts its basic spell, so the buffer
            // applies to it as to any cast.
            WireAction::Attack { target } => {
                slot.action = Some(CastAction::Attack {
                    target: usize::from(target),
                });
                slot.cast_buffer_ticks = self.cast_buffer.min(max_cast_buffer_ticks());
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    Empty,
    Oversized,
    /// Undecodable, truncated, an unknown variant, or trailing bytes.
    Malformed,
    /// Well formed but over a field limit (ticket, welcome fields, fighters, events, result team, or combat invariants).
    OverLimit,
}

impl ClientMessage {
    pub fn encode(&self) -> Vec<u8> {
        encode(self)
    }
    pub fn decode(frame: &[u8]) -> Result<Self, DecodeError> {
        let message: Self = decode(frame, MAX_CLIENT_FRAME)?;
        match &message {
            Self::Hello {
                ticket, appearance, ..
            } if ticket.len() > MAX_TICKET
                || !appearance.as_deref().is_none_or(WireAppearance::is_valid) =>
            {
                Err(DecodeError::OverLimit)
            }
            Self::SetLook { appearance } if !appearance.is_valid() => Err(DecodeError::OverLimit),
            Self::Restyle { ticket } if ticket.len() > MAX_TICKET => Err(DecodeError::OverLimit),
            // A point exactly for a ground spell (ADR 0101).
            Self::Input(frame) if !frame.action.is_valid() => Err(DecodeError::OverLimit),
            _ => Ok(message),
        }
    }
    pub fn to_debug_json(&self) -> String {
        debug_json(self)
    }
}

/// Reads the protocol version from a `Hello` frame of any version, so a
/// server can answer `VersionMismatch` instead of `Malformed`. `None` when
/// the frame is not a `Hello`.
pub fn peek_hello_protocol(frame: &[u8]) -> Option<u16> {
    if frame.len() > MAX_CLIENT_FRAME {
        return None;
    }
    let (variant, rest) = postcard::take_from_bytes::<u32>(frame).ok()?;
    if variant != 0 {
        return None;
    }
    postcard::take_from_bytes::<u16>(rest)
        .ok()
        .map(|(protocol, _)| protocol)
}

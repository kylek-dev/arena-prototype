//! One fighter as sent, [`FighterState`], and the wire form of each part of
//! it: cast, class, stats, resources, auras, areas, anchors, timers.

use super::*;

/// Wire representation of a cast waiting for the GCD or a cast to end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireBufferedCast {
    pub spell: WireSpell,
    pub target: Option<u8>,
    /// A ground spell's point (protocol 23, ADR 0101).
    pub point: Option<WirePoint>,
    /// How far its wall is turned (protocol 61, ADR 0232).
    pub turn: u16,
}

impl From<BufferedCast> for WireBufferedCast {
    fn from(cast: BufferedCast) -> Self {
        Self {
            spell: cast.spell.into(),
            target: cast.target.map(|t| t as u8),
            point: cast.point.map(WirePoint::from),
            turn: cast.turn,
        }
    }
}

impl From<WireBufferedCast> for BufferedCast {
    fn from(cast: WireBufferedCast) -> Self {
        Self {
            spell: cast.spell.into(),
            target: cast.target.map(usize::from),
            point: cast.point.map(Position::from),
            turn: cast.turn,
        }
    }
}

/// Wire representation of an in-progress timed cast.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireCast {
    pub spell: WireSpell,
    pub target: Option<u8>,
    /// A ground spell's point (protocol 23, ADR 0101).
    pub point: Option<WirePoint>,
    pub remaining_ticks: u32,
    pub total_ticks: u32,
}

impl From<ActiveCastState> for WireCast {
    fn from(cast: ActiveCastState) -> Self {
        Self {
            spell: cast.spell.into(),
            target: cast.target.map(|t| t as u8),
            point: cast.point.map(WirePoint::from),
            remaining_ticks: cast.remaining_ticks,
            total_ticks: cast.total_ticks,
        }
    }
}

impl From<WireCast> for ActiveCastState {
    fn from(cast: WireCast) -> Self {
        Self {
            spell: cast.spell.into(),
            target: cast.target.map(usize::from),
            point: cast.point.map(Position::from),
            remaining_ticks: cast.remaining_ticks,
            total_ticks: cast.total_ticks,
        }
    }
}

/// A fighter's class on the wire (ADR 0095): its [`Class::index`], one byte.
/// Decoding refuses an index past the last class; whether the class may be
/// seated is checked with the rest of the fighter by [`Combatant::is_valid`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WireClass(pub Class);

impl Default for WireClass {
    fn default() -> Self {
        Self(Class::DEFAULT)
    }
}

impl Serialize for WireClass {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(self.0.index())
    }
}

impl<'de> Deserialize<'de> for WireClass {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let index = u8::deserialize(deserializer)?;
        Class::from_index(index).map(WireClass).ok_or_else(|| {
            serde::de::Error::invalid_value(
                serde::de::Unexpected::Unsigned(u64::from(index)),
                &"a class index",
            )
        })
    }
}

/// A build on the wire (ADR 0168): cast speed, critical strike, defense
/// and Ruin (protocol 56) points, one byte each. Decoding refuses one over the budget.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WireStats(pub StatPoints);

impl Serialize for WireStats {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        (self.0.cast_speed, self.0.crit, self.0.defense, self.0.ruin).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for WireStats {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let (cast_speed, crit, defense, ruin) = <(u8, u8, u8, u8)>::deserialize(deserializer)?;
        let stats = StatPoints {
            cast_speed,
            crit,
            defense,
            ruin,
        };
        if !stats.is_valid() {
            return Err(serde::de::Error::custom("stat points over the budget"));
        }
        Ok(Self(stats))
    }
}

/// A fighter's resources on the wire (ADR 0094): a sequence of at most
/// [`MAX_RESOURCES`] varint values, one per resource of the fighter's class in
/// the class file's order. Decoding refuses longer lists; whether the count
/// and each value fit the class is checked with the rest of the fighter by
/// [`Combatant::is_valid`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WireResources(pub Resources);

impl Serialize for WireResources {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.0.as_slice())
    }
}

impl<'de> Deserialize<'de> for WireResources {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visit;
        impl<'de> serde::de::Visitor<'de> for Visit {
            type Value = WireResources;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                write!(f, "at most {MAX_RESOURCES} resource values")
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                let mut values = [0u32; MAX_RESOURCES];
                let mut len = 0;
                while let Some(value) = seq.next_element::<u32>()? {
                    if len == MAX_RESOURCES {
                        return Err(serde::de::Error::invalid_length(len + 1, &self));
                    }
                    values[len] = value;
                    len += 1;
                }
                Resources::from_slice(&values[..len])
                    .map(WireResources)
                    .ok_or_else(|| serde::de::Error::invalid_length(len, &self))
            }
        }
        deserializer.deserialize_seq(Visit)
    }
}

/// A fighter's auras on the wire (ADR 0064): a sequence of at most
/// [`MAX_AURAS`] `(spell, effect, caster, remaining_ticks, amount)`, in the
/// order the rules hold them (`amount`: what a shield still holds, ADR
/// 0103; 0 for other auras). Decoding refuses longer lists; what each aura may be is
/// checked with the rest of the fighter by [`Combatant::is_valid`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WireAuras(pub Auras);

#[derive(Serialize, Deserialize)]
struct WireAura {
    pub(super) spell: WireSpell,
    pub(super) effect: u8,
    pub(super) caster: u8,
    pub(super) remaining_ticks: u32,
    amount: u32,
}

impl Serialize for WireAuras {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for aura in self.0.iter() {
            seq.serialize_element(&WireAura {
                spell: aura.spell.into(),
                effect: aura.effect,
                caster: aura.caster as u8,
                remaining_ticks: aura.remaining_ticks,
                amount: aura.amount,
            })?;
        }
        seq.end()
    }
}

impl<'de> Deserialize<'de> for WireAuras {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visit;
        impl<'de> serde::de::Visitor<'de> for Visit {
            type Value = WireAuras;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                write!(f, "at most {MAX_AURAS} auras")
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                let mut list = [Aura {
                    spell: SpellId::named("pulse"),
                    effect: 0,
                    caster: 0,
                    remaining_ticks: 0,
                    amount: 0,
                }; MAX_AURAS];
                let mut len = 0;
                while let Some(aura) = seq.next_element::<WireAura>()? {
                    if len == MAX_AURAS {
                        return Err(serde::de::Error::invalid_length(len + 1, &self));
                    }
                    list[len] = Aura {
                        spell: aura.spell.into(),
                        effect: aura.effect,
                        caster: usize::from(aura.caster),
                        remaining_ticks: aura.remaining_ticks,
                        amount: aura.amount,
                    };
                    len += 1;
                }
                Auras::from_list(&list[..len])
                    .map(WireAuras)
                    .ok_or_else(|| serde::de::Error::invalid_length(len, &self))
            }
        }
        deserializer.deserialize_seq(Visit)
    }
}

/// A fighter's telegraphs and zones on the wire (ADR 0102): a sequence of
/// at most [`MAX_FIGHTER_AREAS`] `(spell, x, z, aim, stage, remaining_ticks,
/// holders, entered, anchor)`, in the order the rules hold them; `anchor`
/// is the unit the area follows (ADR 0111, protocol 33). Decoding refuses
/// longer lists and unknown stages; what each area may be is checked with
/// the rest of the fighter by [`Combatant::is_valid`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WireAreas(pub Vec<GroundArea>);

#[derive(Serialize, Deserialize)]
struct WireArea {
    pub(super) spell: WireSpell,
    pub(super) x: i32,
    pub(super) z: i32,
    aim: u16,
    /// 0 a telegraph, 1 a zone.
    stage: u8,
    pub(super) remaining_ticks: u32,
    pub(super) holders: u64,
    pub(super) entered: u64,
    pub(super) anchor: Option<u8>,
}

impl Serialize for WireAreas {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for area in &self.0 {
            seq.serialize_element(&WireArea {
                spell: area.spell.into(),
                x: area.centre.x,
                z: area.centre.z,
                aim: area.aim,
                stage: match area.stage {
                    Stage::Telegraph => 0,
                    Stage::Zone => 1,
                },
                remaining_ticks: area.remaining_ticks,
                holders: area.holders,
                entered: area.entered,
                anchor: area
                    .anchor
                    .map(|anchor| u8::try_from(anchor).unwrap_or(u8::MAX)),
            })?;
        }
        seq.end()
    }
}

impl<'de> Deserialize<'de> for WireAreas {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visit;
        impl<'de> serde::de::Visitor<'de> for Visit {
            type Value = WireAreas;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                write!(f, "at most {MAX_FIGHTER_AREAS} areas")
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                let mut list = Vec::new();
                while let Some(area) = seq.next_element::<WireArea>()? {
                    if list.len() == MAX_FIGHTER_AREAS {
                        return Err(serde::de::Error::invalid_length(list.len() + 1, &self));
                    }
                    let stage = match area.stage {
                        0 => Stage::Telegraph,
                        1 => Stage::Zone,
                        other => {
                            return Err(serde::de::Error::invalid_value(
                                serde::de::Unexpected::Unsigned(u64::from(other)),
                                &"a stage (0 or 1)",
                            ));
                        }
                    };
                    list.push(GroundArea {
                        spell: area.spell.into(),
                        centre: Position {
                            x: area.x,
                            z: area.z,
                        },
                        aim: area.aim,
                        stage,
                        remaining_ticks: area.remaining_ticks,
                        holders: area.holders,
                        entered: area.entered,
                        anchor: area.anchor.map(usize::from),
                    });
                }
                Ok(WireAreas(list))
            }
        }
        deserializer.deserialize_seq(Visit)
    }
}

/// A fighter's ground anchors on the wire (ADR 0117, protocol 38): a
/// sequence of at most [`MAX_FIGHTER_ANCHORS`] `(kind, x, z,
/// remaining_ticks, flare)`, oldest first, `flare` the `(spell,
/// remaining_ticks)` of a flaring anchor. Decoding refuses longer lists;
/// what each anchor may be is checked with the rest of the fighter by
/// [`Combatant::is_valid`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WireAnchors(pub Vec<Anchor>);

#[derive(Serialize, Deserialize)]
struct WireAnchor {
    pub(super) kind: u8,
    pub(super) x: i32,
    pub(super) z: i32,
    pub(super) remaining_ticks: u32,
    pub(super) flare: Option<(WireSpell, u32)>,
}

impl Serialize for WireAnchors {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for anchor in &self.0 {
            seq.serialize_element(&WireAnchor {
                kind: anchor.kind.0,
                x: anchor.centre.x,
                z: anchor.centre.z,
                remaining_ticks: anchor.remaining_ticks,
                flare: anchor
                    .flare
                    .map(|flare| (flare.spell.into(), flare.remaining_ticks)),
            })?;
        }
        seq.end()
    }
}

/// The wall a fighter raised, on the wire (ADR 0232). Its ticks are the
/// arena's own (as [`crate::Snapshot::tick`]), not countdowns: a client is
/// told once when it turns solid and when it goes, and each step of its
/// replay knows which side of them it is on. What a wall may be is checked
/// with the rest of the fighter by [`Combatant::is_valid`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireWall {
    pub spell: WireSpell,
    pub x: i32,
    pub z: i32,
    pub aim: u16,
    pub half_length: u32,
    pub solid_at: u64,
    pub ends_at: u64,
    pub health: u32,
}

impl WireWall {
    fn of(wall: arena_sim::walls::Wall) -> Self {
        Self {
            spell: wall.spell.into(),
            x: wall.centre.x,
            z: wall.centre.z,
            aim: wall.aim,
            half_length: wall.half_length,
            solid_at: wall.solid_at,
            ends_at: wall.ends_at,
            health: wall.health,
        }
    }

    fn wall(self) -> arena_sim::walls::Wall {
        arena_sim::walls::Wall {
            spell: self.spell.into(),
            centre: Position {
                x: self.x,
                z: self.z,
            },
            aim: self.aim,
            half_length: self.half_length,
            solid_at: self.solid_at,
            ends_at: self.ends_at,
            health: self.health,
        }
    }
}

impl<'de> Deserialize<'de> for WireAnchors {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visit;
        impl<'de> serde::de::Visitor<'de> for Visit {
            type Value = WireAnchors;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                write!(f, "at most {MAX_FIGHTER_ANCHORS} anchors")
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                let mut list = Vec::new();
                while let Some(anchor) = seq.next_element::<WireAnchor>()? {
                    if list.len() == MAX_FIGHTER_ANCHORS {
                        return Err(serde::de::Error::invalid_length(list.len() + 1, &self));
                    }
                    list.push(Anchor {
                        kind: AnchorKind(anchor.kind),
                        centre: Position {
                            x: anchor.x,
                            z: anchor.z,
                        },
                        remaining_ticks: anchor.remaining_ticks,
                        flare: anchor.flare.map(|(spell, remaining_ticks)| Flare {
                            spell: spell.into(),
                            remaining_ticks,
                        }),
                    });
                }
                Ok(WireAnchors(list))
            }
        }
        deserializer.deserialize_seq(Visit)
    }
}

/// The enemy a fighter's weapon is engaged with (ADR 0099): its actor and
/// whether the fighter chose it by casting at it. The roster checks it
/// (an enemy, a fighter with a weapon, none in a hub world).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireEngaged {
    pub actor: u8,
    pub chosen: bool,
}

impl WireEngaged {
    pub(super) fn of(engaged: Engaged) -> Self {
        Self {
            actor: u8::try_from(engaged.actor).unwrap_or(u8::MAX),
            chosen: engaged.chosen,
        }
    }
    pub(super) fn engaged(self) -> Engaged {
        Engaged {
            actor: usize::from(self.actor),
            chosen: self.chosen,
        }
    }
}

/// A summon's own state (ADR 0110, protocol 32): its kind, owner, the
/// ticks it rose and dissolves, its order and how long it lasts, the
/// order's swing haste and its owner's focus. [`Combatant::is_valid`] and
/// the roster check it against the rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireUnit {
    pub kind: u16,
    pub owner: u8,
    pub born: u64,
    pub expires: u64,
    pub order: WireOrder,
    pub order_until: u64,
    pub swing_percent: u16,
    pub focus: Option<u8>,
}

/// A summon's order (ADR 0110); `Hold` stands on its target without
/// swinging (ADR 0111, protocol 33).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WireOrder {
    Free,
    Attack(u8),
    Guard(u8),
    Hold(u8),
}

impl WireUnit {
    pub(super) fn of(unit: arena_sim::summons::Unit) -> Self {
        use arena_sim::summons::Order;
        let actor = |index: usize| u8::try_from(index).unwrap_or(u8::MAX);
        Self {
            kind: unit.kind.0,
            owner: actor(unit.owner),
            born: unit.born,
            expires: unit.expires,
            order: match unit.order {
                Order::Free => WireOrder::Free,
                Order::Attack { target } => WireOrder::Attack(actor(target)),
                Order::Guard { ally } => WireOrder::Guard(actor(ally)),
                Order::Hold { target } => WireOrder::Hold(actor(target)),
            },
            order_until: unit.order_until,
            swing_percent: u16::try_from(unit.swing_percent).unwrap_or(u16::MAX),
            focus: unit.focus.map(actor),
        }
    }
    pub(super) fn unit(self) -> arena_sim::summons::Unit {
        use arena_sim::summons::Order;
        arena_sim::summons::Unit {
            kind: arena_sim::spells::SummonId(self.kind),
            owner: usize::from(self.owner),
            born: self.born,
            expires: self.expires,
            order: match self.order {
                WireOrder::Free => Order::Free,
                WireOrder::Attack(target) => Order::Attack {
                    target: usize::from(target),
                },
                WireOrder::Guard(ally) => Order::Guard {
                    ally: usize::from(ally),
                },
                WireOrder::Hold(target) => Order::Hold {
                    target: usize::from(target),
                },
            },
            order_until: self.order_until,
            swing_percent: u32::from(self.swing_percent),
            focus: self.focus.map(usize::from),
        }
    }
}

/// A timed move in progress (ADR 0106, protocol 28): its kind and spell,
/// where it goes (a point, or a charge's unit and how far short of it to
/// stop), how far it goes each tick, the ticks it has left at most, and
/// whether it makes its unit untargetable. [`Combatant::is_valid`] checks
/// it against the rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireMotion {
    pub kind: WireDisplacement,
    pub spell: WireSpell,
    pub goal: WireMotionGoal,
    pub step_mm: u32,
    pub remaining_ticks: u32,
    pub untargetable: bool,
}

/// Where a [`WireMotion`] goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WireMotionGoal {
    /// A point on the floor, `[x, z]` in mm.
    Point([i32; 2]),
    /// A unit followed as it moves (a charge), stopping `stop_mm` short.
    Unit { actor: u8, stop_mm: u32 },
}

impl WireMotion {
    pub(super) fn of(motion: arena_sim::forced::ForcedMotion) -> Self {
        use arena_sim::forced::MotionGoal;
        Self {
            kind: motion.kind.into(),
            spell: motion.spell.into(),
            goal: match motion.goal {
                MotionGoal::Point(point) => WireMotionGoal::Point([point.x, point.z]),
                MotionGoal::Unit { actor, stop_mm } => WireMotionGoal::Unit {
                    actor: u8::try_from(actor).unwrap_or(u8::MAX),
                    stop_mm,
                },
            },
            step_mm: motion.step_mm,
            remaining_ticks: motion.remaining_ticks,
            untargetable: motion.untargetable,
        }
    }
    pub(super) fn motion(self) -> arena_sim::forced::ForcedMotion {
        use arena_sim::forced::MotionGoal;
        arena_sim::forced::ForcedMotion {
            kind: self.kind.into(),
            spell: self.spell.into(),
            goal: match self.goal {
                WireMotionGoal::Point([x, z]) => MotionGoal::Point(Position { x, z }),
                WireMotionGoal::Unit { actor, stop_mm } => MotionGoal::Unit {
                    actor: usize::from(actor),
                    stop_mm,
                },
            },
            step_mm: self.step_mm,
            remaining_ticks: self.remaining_ticks,
            untargetable: self.untargetable,
        }
    }
}

/// A fighter's interrupt lockouts on the wire (ADR 0107, protocol 29):
/// every locked school, in school order, as `(school, ticks_left)`; no
/// locked school is one byte (an empty list). Decoding refuses a school the
/// data lacks, schools out of order or repeated, and a lock of 0 ticks;
/// [`Combatant::is_valid`] checks that each school is one of the fighter's
/// kit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WireLockouts(pub Lockouts);

impl Serialize for WireLockouts {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.0.active().count()))?;
        for (school, ticks) in self.0.active() {
            seq.serialize_element(&(school.index() as u8, ticks))?;
        }
        seq.end()
    }
}

impl<'de> Deserialize<'de> for WireLockouts {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visit;
        impl<'de> serde::de::Visitor<'de> for Visit {
            type Value = WireLockouts;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                write!(
                    f,
                    "the data's schools in order, each locked for a tick or more"
                )
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                let mut locks = Lockouts::EMPTY;
                let mut next = 0usize;
                while let Some((school, ticks)) = seq.next_element::<(u8, u32)>()? {
                    let Some(school) =
                        School::from_index(usize::from(school)).filter(|s| s.index() >= next)
                    else {
                        return Err(serde::de::Error::invalid_value(
                            serde::de::Unexpected::Unsigned(u64::from(school)),
                            &self,
                        ));
                    };
                    if ticks == 0 {
                        return Err(serde::de::Error::invalid_value(
                            serde::de::Unexpected::Unsigned(0),
                            &self,
                        ));
                    }
                    locks.set(school, ticks);
                    next = school.index() + 1;
                }
                Ok(WireLockouts(locks))
            }
        }
        deserializer.deserialize_seq(Visit)
    }
}

/// A fighter's resource timing on the wire (ADR 0108, protocol 30): its
/// holds (ticks before each waiting decay may run) in resource order with
/// trailing zeros dropped, then its beat as `(school, ticks_left)` if any,
/// then its ticks left in combat (ADR 0112, protocol 35). A fighter with
/// none of them is three bytes. Decoding refuses more holds than
/// `MAX_RESOURCES`, a school the data lacks and a beat of 0 ticks;
/// [`Combatant::is_valid`] checks the rest against the fighter's class.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WireTempo(pub Tempo);

impl Serialize for WireTempo {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let holds = &self.0.holds;
        let used = holds
            .iter()
            .rposition(|&hold| hold > 0)
            .map_or(0, |last| last + 1);
        let beat = self
            .0
            .beat
            .map(|beat| (beat.school.index() as u8, beat.ticks_left));
        (&holds[..used], beat, self.0.combat).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for WireTempo {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        /// At most `MAX_RESOURCES` holds, read without allocating.
        struct Holds([u32; MAX_RESOURCES]);
        impl<'de> Deserialize<'de> for Holds {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                struct Visit;
                impl<'de> serde::de::Visitor<'de> for Visit {
                    type Value = Holds;
                    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                        write!(f, "at most {MAX_RESOURCES} resource holds")
                    }
                    fn visit_seq<A: serde::de::SeqAccess<'de>>(
                        self,
                        mut seq: A,
                    ) -> Result<Self::Value, A::Error> {
                        let mut holds = [0; MAX_RESOURCES];
                        let mut count = 0;
                        while let Some(hold) = seq.next_element::<u32>()? {
                            let slot = holds
                                .get_mut(count)
                                .ok_or_else(|| A::Error::invalid_length(count + 1, &self))?;
                            *slot = hold;
                            count += 1;
                        }
                        Ok(Holds(holds))
                    }
                }
                deserializer.deserialize_seq(Visit)
            }
        }
        let (Holds(holds), beat, combat) =
            <(Holds, Option<(u8, u32)>, u32)>::deserialize(deserializer)?;
        let beat = match beat {
            None => None,
            Some((school, ticks_left)) => {
                let school = School::from_index(usize::from(school)).ok_or_else(|| {
                    D::Error::invalid_value(
                        serde::de::Unexpected::Unsigned(u64::from(school)),
                        &"a school of the data",
                    )
                })?;
                if ticks_left == 0 {
                    return Err(D::Error::invalid_value(
                        serde::de::Unexpected::Unsigned(0),
                        &"a beat of a tick or more",
                    ));
                }
                Some(Beat { school, ticks_left })
            }
        };
        Ok(WireTempo(Tempo {
            holds,
            beat,
            combat,
        }))
    }
}

/// A fighter's diminishing returns on the wire (ADR 0098): every DR kind
/// with a running window, in kind order, as `(kind, applications,
/// ticks_left)`. Decoding refuses unknown kinds, kinds out of order or
/// repeated, and entries without an application; [`Combatant::is_valid`]
/// checks the counts and windows against the rules.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WireDiminishing(pub Diminishing);

impl Serialize for WireDiminishing {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(self.0.active().count()))?;
        for (kind, entry) in self.0.active() {
            seq.serialize_element(&(kind.index(), entry.applications, entry.ticks_left))?;
        }
        seq.end()
    }
}

impl<'de> Deserialize<'de> for WireDiminishing {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visit;
        impl<'de> serde::de::Visitor<'de> for Visit {
            type Value = WireDiminishing;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                write!(
                    f,
                    "at most {DR_KINDS} DR kinds in order, each with an application"
                )
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                let mut dr = Diminishing::EMPTY;
                let mut next = 0u8;
                while let Some((kind, applications, ticks_left)) =
                    seq.next_element::<(u8, u8, u32)>()?
                {
                    let Some(kind) = DrKind::from_index(kind).filter(|kind| kind.index() >= next)
                    else {
                        return Err(serde::de::Error::invalid_value(
                            serde::de::Unexpected::Unsigned(u64::from(kind)),
                            &self,
                        ));
                    };
                    if applications == 0 {
                        return Err(serde::de::Error::invalid_value(
                            serde::de::Unexpected::Unsigned(0),
                            &self,
                        ));
                    }
                    dr.set(
                        kind,
                        DrEntry {
                            applications,
                            ticks_left,
                        },
                    );
                    next = kind.index() + 1;
                }
                Ok(WireDiminishing(dr))
            }
        }
        deserializer.deserialize_seq(Visit)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FighterState {
    /// The fighter's class (ADR 0095): with the combat data it names the
    /// fighter's kit, health pool and resources, so every client knows what
    /// every fighter may cast.
    pub class: WireClass,
    pub x: i32,
    pub z: i32,
    pub height: i32,
    pub vertical_velocity: i32,
    pub momentum: [i32; 2],
    /// Health (ADR 0094: 32-bit, a varint on the wire).
    pub health: u32,
    /// Every resource of the fighter's class (ADR 0094).
    pub resources: WireResources,
    pub gcd_remaining: u32,
    /// Interrupt lockouts per school (ADR 0107, protocol 29; was one
    /// `lockout_remaining`).
    pub lockouts: WireLockouts,
    /// Personal cooldowns, one per spell; only the nonzero ones are sent
    /// (ADR 0093).
    pub cooldowns: WireCooldowns,
    pub active_cast: Option<WireCast>,
    pub facing: u16,
    /// Cast waiting for this fighter's GCD or active cast to end (ADR 0058).
    pub buffered_cast: Option<WireBufferedCast>,
    /// Timed buffs and debuffs (ADR 0064), at most `MAX_AURAS`.
    pub auras: WireAuras,
    /// Diminishing returns per DR kind (ADR 0098).
    pub diminishing: WireDiminishing,
    /// Ticks until the fighter's weapon may swing again (ADR 0099); 0 for a
    /// class without a weapon.
    pub swing_remaining: u32,
    /// The enemy the fighter's weapon is engaged with (ADR 0099).
    pub engaged: Option<WireEngaged>,
    /// The fighter's telegraphs and ground zones (ADR 0102).
    pub areas: WireAreas,
    /// The fighter's knockback, pull, charge, leap or dash in progress
    /// (ADR 0106, protocol 28).
    pub motion: Option<WireMotion>,
    /// The fighter's resource timing (ADR 0108, protocol 30).
    pub tempo: WireTempo,
    /// A summon's own state (ADR 0110, protocol 32); `None` for a player.
    pub unit: Option<WireUnit>,
    /// The fighter's ground anchors (ADR 0117, protocol 38), sent to
    /// everyone, its hidden form included.
    pub anchors: WireAnchors,
    /// The player's stat points (ADR 0168, protocol 54), sent to everyone.
    pub stats: WireStats,
    /// The wall it raised (ADR 0232), rising or standing, sent to everyone,
    /// its hidden form included: everyone's way is stopped by it.
    pub wall: Option<WireWall>,
    /// Whether this fighter's player is attached. A disconnected fighter
    /// stands idle (no forfeit) and its player may rejoin with the same
    /// ticket; clients show it as disconnected. Not part of the rules or
    /// `hash`.
    pub connected: bool,
    /// A stealthed enemy of the recipient beyond its detection radius
    /// (ADR 0112, protocol 35), sent in its hidden form
    /// ([`FighterState::hide`]): nothing of where it is or what it does.
    /// Clients show it nowhere.
    pub hidden: bool,
}

impl FighterState {
    /// The rule state this describes (without `connected`).
    pub fn combatant(&self) -> Combatant {
        Combatant {
            class: self.class.0,
            position: Position {
                x: self.x,
                z: self.z,
            },
            height: self.height,
            vertical_velocity: self.vertical_velocity,
            momentum: Position {
                x: self.momentum[0],
                z: self.momentum[1],
            },
            health: self.health,
            resources: self.resources.0,
            gcd_remaining: self.gcd_remaining,
            lockouts: self.lockouts.0,
            cooldowns: self.cooldowns.0.clone(),
            active_cast: self.active_cast.map(ActiveCastState::from),
            buffered_cast: self.buffered_cast.map(BufferedCast::from),
            facing: self.facing,
            auras: self.auras.0,
            diminishing: self.diminishing.0,
            swing_remaining: self.swing_remaining,
            engaged: self.engaged.map(WireEngaged::engaged),
            areas: self.areas.0.clone(),
            anchors: self.anchors.0.clone(),
            motion: self.motion.map(WireMotion::motion),
            tempo: self.tempo.0,
            unit: self.unit.map(WireUnit::unit),
            // Never sent (ADR 0114): a client remembers nothing.
            ledger: arena_sim::procs::Ledger::default(),
            stats: self.stats.0,
            wall: self.wall.map(WireWall::wall),
        }
    }
    pub fn new(fighter: &Combatant, connected: bool) -> Self {
        Self {
            class: WireClass(fighter.class),
            x: fighter.position.x,
            z: fighter.position.z,
            height: fighter.height,
            vertical_velocity: fighter.vertical_velocity,
            momentum: [fighter.momentum.x, fighter.momentum.z],
            health: fighter.health,
            resources: WireResources(fighter.resources),
            gcd_remaining: fighter.gcd_remaining,
            lockouts: WireLockouts(fighter.lockouts),
            cooldowns: WireCooldowns(fighter.cooldowns.clone()),
            active_cast: fighter.active_cast.map(WireCast::from),
            facing: fighter.facing,
            buffered_cast: fighter.buffered_cast.map(WireBufferedCast::from),
            auras: WireAuras(fighter.auras),
            diminishing: WireDiminishing(fighter.diminishing),
            swing_remaining: fighter.swing_remaining,
            engaged: fighter.engaged.map(WireEngaged::of),
            areas: WireAreas(fighter.areas.clone()),
            motion: fighter.motion.map(WireMotion::of),
            tempo: WireTempo(fighter.tempo),
            unit: fighter.unit.map(WireUnit::of),
            stats: WireStats(fighter.stats),
            anchors: WireAnchors(fighter.anchors.clone()),
            wall: fighter.wall.map(WireWall::of),
            connected,
            hidden: false,
        }
    }
}

impl FighterState {
    /// This fighter as every recipient but its own player is sent it
    /// ([`conceal`], ADR 0109).
    pub fn conceal(&mut self) {
        conceal_cooldowns(&mut self.cooldowns.0);
        self.buffered_cast = None;
    }

    /// This fighter in its hidden form ([`hide`], ADR 0112), marked
    /// `hidden`.
    pub fn hide(&mut self) {
        let mut fighter = self.combatant();
        hide(&mut fighter);
        let connected = self.connected;
        *self = Self::new(&fighter, connected);
        self.hidden = true;
    }

    /// Whether this is exactly a hidden form ([`hide`]).
    pub fn is_hidden_form(&self) -> bool {
        let mut fighter = self.combatant();
        hide(&mut fighter);
        fighter == self.combatant()
    }

    /// Whether this holds nothing only its own player is sent: what every
    /// fighter of a snapshot but the recipient's own is (ADR 0109).
    pub fn is_concealed(&self) -> bool {
        is_concealed(&self.cooldowns.0, self.buffered_cast.is_some())
    }
}

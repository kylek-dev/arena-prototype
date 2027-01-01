//! The Proving Ground (ADR 0194): a testing zone that lives in this browser
//! alone. It is a practice world of its own ([`Arena::testing_zone`]) on a
//! measured floor, with practice units at exact distances, and the switches
//! of the admin panel, which reach it as [`Command`]s. No command here
//! reaches a server: joining a match or a hub world closes the zone.
//!
//! The panel's overlays ([`overlays`]) also draw over a match or a hub
//! world, from what this client already knows; they change nothing there.
mod arrange;
mod drawing;
pub(crate) mod glyphs;
pub(crate) mod marks;
mod overlays;
mod report;
mod scene;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use arena_sim::{
    area::Shape,
    arena::{
        AXIS_LIMIT, ActorInput, Arena, Axes, CastAction, HALF_TURN, Position, sandbox::Cheats,
    },
    classes::Class,
    data::CombatData,
    map::{Block, Layout, Pillar, Rect},
    spells::{SpellId, SpellTarget},
};
use bevy::prelude::*;
use serde::Deserialize;

use crate::{Net, Orbit, Practice, binary_angle, platform};

pub(crate) use drawing::Detail;
pub(crate) use overlays::Overlays;
pub(crate) use scene::{ZoneEntity, make_ink, stage};

pub(crate) static GROUND: crate::live::Data<Ground> = crate::live::Data::new(
    "assets/data/proving.toml",
    include_str!("../../../../assets/data/proving.toml"),
    Ground::parse,
);

/// `assets/data/proving.toml`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Ground {
    name: String,
    half_mm: i32,
    fan: Fan,
    shapes: Shapes,
    units: Vec<UnitSpec>,
    pillars: Vec<PillarSpec>,
    blocks: Vec<BlockSpec>,
    spots: Vec<Spot>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fan {
    from_degrees: f64,
    to_degrees: f64,
}

impl Fan {
    /// Where the dummy on ring `index` of `count` stands: turn about on
    /// either side and closing in, so near neighbours stay clear of each
    /// other.
    fn bearing(&self, index: usize, count: usize) -> f64 {
        let step = (self.to_degrees - self.from_degrees) / (count.max(2) - 1) as f64;
        let turned = step * (index / 2) as f64;
        if index.is_multiple_of(2) {
            self.to_degrees - turned
        } else {
            self.from_degrees + turned
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Shapes {
    circles: Station,
    cones: Station,
    lanes: Station,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Station {
    at: [i32; 2],
    #[serde(default)]
    faces: f64,
    room_mm: u32,
    /// Between neighbours laid side by side; 0 for shapes about one spot.
    #[serde(default)]
    apart_mm: u32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct UnitSpec {
    /// The spot with the same id is where one comes to it from.
    id: String,
    name: String,
    at: [i32; 2],
    #[serde(default)]
    faces: f64,
    /// The class of a body that acts; none for a wooden dummy.
    class: Option<String>,
    #[serde(default)]
    does: Does,
    #[serde(default)]
    watch_mm: u32,
    #[serde(default)]
    ally: bool,
    #[serde(default = "whole")]
    rest_percent: u32,
    round: Option<Round>,
    row: Option<Row>,
    /// Where its name lies on the floor, from its place; before it unless
    /// given.
    note: Option<[i32; 2]>,
}

fn whole() -> u32 {
    100
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Round {
    count: u32,
    radius_mm: i32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    count: i32,
    step: [i32; 2],
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PillarSpec {
    at: [i32; 2],
    half_mm: [i32; 2],
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BlockSpec {
    name: String,
    from: [i32; 2],
    to: [i32; 2],
    top_mm: i32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Spot {
    id: String,
    name: String,
    at: [i32; 2],
    faces: f64,
}

fn place([x, z]: [i32; 2]) -> Position {
    Position { x, z }
}

/// A compass bearing (0 north, 90 east) as a rules facing, which turns the
/// other way.
fn facing(bearing: f64) -> u16 {
    ((-bearing / 360.0).rem_euclid(1.0) * 65_536.0).round() as u32 as u16
}

/// The place `reach` mm from the origin at `bearing`, never past it: both
/// parts round toward the origin, so a unit on a range ring is in range.
fn along(bearing: f64, reach: u32) -> Position {
    let (sin, cos) = bearing.to_radians().sin_cos();
    Position {
        x: (sin * f64::from(reach)) as i32,
        z: (-cos * f64::from(reach)) as i32,
    }
}

/// The most units the zone stands at once, so the player's own summons
/// always have places left.
const MOST_UNITS: usize = 44;

impl Ground {
    pub(crate) fn get() -> &'static Self {
        GROUND.get()
    }

    fn parse(text: &str) -> Result<Self, String> {
        let ground: Self = toml::from_str(text).map_err(|error| error.to_string())?;
        for unit in &ground.units {
            if let Some(class) = &unit.class
                && Class::from_id(class).is_none()
            {
                return Err(format!("`{}`: no class `{class}`", unit.id));
            }
        }
        let arrival = ground.spots.first().ok_or("no spots")?;
        Arena::testing_zone(ground.layout(), Class::DEFAULT, place(arrival.at), 0)
            .ok_or("nobody can stand at the first spot")?;
        Ok(ground)
    }

    fn layout(&self) -> Layout {
        Layout {
            half_x: self.half_mm,
            half_z: self.half_mm,
            pillars: self
                .pillars
                .iter()
                .map(|pillar| Pillar {
                    center: place(pillar.at),
                    half_x: pillar.half_mm[0],
                    half_z: pillar.half_mm[1],
                })
                .collect(),
            rooms: Vec::new(),
            areas: Vec::new(),
            blocks: self
                .blocks
                .iter()
                .map(|block| Block {
                    rect: Rect {
                        min: place(block.from),
                        max: place(block.to),
                    },
                    top: block.top_mm,
                    hides: false,
                })
                .collect(),
            rounds: Vec::new(),
            risen: Vec::new(),
        }
    }

    fn arrival(&self) -> &Spot {
        &self.spots[0]
    }
}

/// Every range the offered classes' abilities have, in mm, nearest first.
fn ranges() -> Vec<u32> {
    let found: BTreeSet<u32> = offered_spells()
        .map(|spell| u32::from(spell.spell().range))
        .filter(|&range| range > 0)
        .collect();
    found.into_iter().collect()
}

/// Every area shape the offered classes' abilities have, once each.
fn shapes() -> Vec<Shape> {
    let mut found: Vec<Shape> = Vec::new();
    for spell in offered_spells() {
        if let Some(area) = &spell.spell().area
            && !found.iter().any(|shape| same_size(*shape, area.shape))
        {
            found.push(area.shape);
        }
    }
    found
}

fn same_size(a: Shape, b: Shape) -> bool {
    size(a) == size(b)
}

/// What tells two shapes' outlines apart: their kind and two sizes.
fn size(shape: Shape) -> (u8, u32, u32) {
    match shape {
        Shape::Circle { radius, .. } => (0, radius, 0),
        Shape::Cone {
            radius, half_angle, ..
        } => (1, radius, u32::from(half_angle)),
        Shape::Line { length, width, .. } => (2, length, width),
        Shape::Chain { jump_radius } => (3, jump_radius, 0),
    }
}

fn offered() -> impl Iterator<Item = Class> {
    let data = CombatData::embedded();
    Class::ALL
        .into_iter()
        .filter(|&class| data.is_offered(class))
}

fn offered_spells() -> impl Iterator<Item = SpellId> {
    offered().flat_map(|class| {
        arena_sim::spells::class_kit(class)
            .spells
            .iter()
            .copied()
            .filter(|spell| spell.spell().spell_type != arena_sim::spells::SpellType::Passive)
    })
}

/// A length for a label: whole metres without decimals.
fn length_text(mm: u32) -> String {
    if mm.is_multiple_of(1_000) {
        format!("{} m", mm / 1_000)
    } else {
        format!("{:.1} m", f64::from(mm) / 1_000.0)
    }
}

/// What a practice unit does on its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Does {
    /// Stands on its mark, and walks back to it once out of combat.
    #[default]
    Stand,
    /// Side to side across its mark, looking ahead.
    Strafe,
    /// Comes at the player and swings.
    Attack,
    /// Casts its class's first timed attack at the player.
    Cast,
}

impl Does {
    fn id(self) -> &'static str {
        match self {
            Does::Stand => "stand",
            Does::Strafe => "strafe",
            Does::Attack => "attack",
            Does::Cast => "cast",
        }
    }
}

/// Which way a unit that neither attacks nor casts looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Look {
    /// As it was placed.
    #[default]
    Keep,
    Toward,
    Away,
}

impl Look {
    fn id(self) -> &'static str {
        match self {
            Look::Keep => "keep",
            Look::Toward => "toward",
            Look::Away => "away",
        }
    }
}

/// How far to each side a strafing unit goes, and how far one that attacks
/// follows the player from its mark (mm).
const STRAFE_MM: i32 = 4_000;
const FOLLOW_MM: i64 = 14_000;
/// How near its mark a unit walking back is put on it (mm): a tick's walk.
const HOME_MM: i64 = 300;

#[derive(Clone, Debug)]
struct Unit {
    actor: usize,
    name: String,
    home: Position,
    facing: u16,
    does: Does,
    watch_mm: i64,
    /// Drawn as a body rather than a wooden dummy.
    body: bool,
    /// Named on the floor: its plate shows only while it is the target or
    /// under the cursor.
    quiet: bool,
    look: Look,
    /// Which way a strafing unit is going.
    way: i32,
}

/// The zone's side of a practice round: who its units are.
#[derive(Clone, Debug, Default)]
pub(crate) struct Zone {
    units: Vec<Unit>,
    /// Units placed by hand so far, for their names.
    placed: u32,
}

/// The timed attack a class casts when told to.
fn timed_attack(class: Class) -> Option<SpellId> {
    arena_sim::spells::class_kit(class)
        .spells
        .iter()
        .copied()
        .find(|spell| {
            let def = spell.spell();
            def.cast_ticks > 0 && def.channel.is_none() && def.target == SpellTarget::Enemy
        })
}

impl Zone {
    /// The zone as it opens: the player of `class` at the arrival spot and
    /// everyone of the ground's file in place.
    fn open(class: Class) -> (Arena, Self) {
        let ground = Ground::get();
        let arrival = ground.arrival();
        let mut arena = Arena::testing_zone(
            ground.layout(),
            class,
            place(arrival.at),
            facing(arrival.faces),
        )
        .expect("an offered class and an open arrival");
        let mut zone = Self::default();
        for spec in &ground.units {
            let middle = place(spec.at);
            let mut places = vec![middle];
            if let Some(round) = &spec.round {
                places.extend((0..round.count).map(|step| {
                    let off = along(
                        360.0 * f64::from(step) / f64::from(round.count),
                        round.radius_mm.unsigned_abs(),
                    );
                    Position {
                        x: middle.x + off.x,
                        z: middle.z + off.z,
                    }
                }));
            }
            if let Some(row) = &spec.row {
                places.extend((1..row.count).map(|step| Position {
                    x: middle.x + step * row.step[0],
                    z: middle.z + step * row.step[1],
                }));
            }
            let many = places.len() > 1;
            for (index, at) in places.into_iter().enumerate() {
                let name = if many {
                    format!("{} {}", spec.name, index + 1)
                } else {
                    spec.name.clone()
                };
                zone.stand(&mut arena, spec, name, at, facing(spec.faces));
            }
        }
        let ranges = ranges();
        for (index, &range) in ranges.iter().enumerate() {
            let bearing = ground.fan.bearing(index, ranges.len());
            zone.add(
                &mut arena,
                (false, Class::DEFAULT),
                Unit {
                    actor: 0,
                    name: length_text(range),
                    home: along(bearing, range),
                    facing: facing(bearing + 180.0),
                    does: Does::Stand,
                    watch_mm: 0,
                    body: false,
                    quiet: true,
                    way: 1,
                    look: Look::Keep,
                },
            );
        }
        (arena, zone)
    }

    fn stand(
        &mut self,
        arena: &mut Arena,
        spec: &UnitSpec,
        name: String,
        home: Position,
        facing: u16,
    ) {
        let class = spec
            .class
            .as_deref()
            .map(|id| Class::from_id(id).expect("proving.toml names a class"));
        let Some(actor) = self.add(
            arena,
            (spec.ally, class.unwrap_or(Class::DEFAULT)),
            Unit {
                actor: 0,
                name,
                home,
                facing,
                does: spec.does,
                watch_mm: i64::from(spec.watch_mm),
                body: class.is_some(),
                quiet: false,
                way: 1,
                look: Look::Keep,
            },
        ) else {
            return;
        };
        arena.set_cheats(
            actor,
            Cheats {
                rest_health: (spec.rest_percent < 100)
                    .then(|| arena.fighters()[actor].max_health() * spec.rest_percent / 100),
                ..tireless(spec.does)
            },
        );
        arena.refresh_unit(actor);
        if spec.ally {
            arena.set_health(actor, 1);
        }
    }

    fn add(
        &mut self,
        arena: &mut Arena,
        (ally, class): (bool, Class),
        unit: Unit,
    ) -> Option<usize> {
        if self.units.len() >= MOST_UNITS {
            return None;
        }
        let actor = arena.place_unit(ally, class, unit.home, unit.facing)?;
        self.units.push(Unit { actor, ..unit });
        Some(actor)
    }

    fn unit(&self, actor: usize) -> Option<&Unit> {
        self.units.iter().find(|unit| unit.actor == actor)
    }

    fn unit_mut(&mut self, actor: usize) -> Option<&mut Unit> {
        self.units.iter_mut().find(|unit| unit.actor == actor)
    }

    /// The name on `actor`'s plate and frame.
    pub(crate) fn name(&self, actor: usize) -> Option<&str> {
        self.unit(actor).map(|unit| unit.name.as_str())
    }

    /// Whether the floor names `actor`, so that its plate need not.
    pub(crate) fn quiet(&self, actor: usize) -> bool {
        self.unit(actor).is_some_and(|unit| unit.quiet)
    }

    /// Whether `actor` is drawn as a wooden dummy.
    pub(crate) fn wooden(&self, actor: usize) -> bool {
        self.unit(actor).is_some_and(|unit| !unit.body)
    }

    /// The units' own commands this tick, after the player's in `inputs`.
    pub(crate) fn steer(&mut self, arena: &Arena, inputs: &mut Vec<ActorInput>) {
        inputs.resize(arena.fighters().len(), ActorInput::default());
        for unit in &mut self.units {
            if arena.cheats(unit.actor).is_some_and(|cheats| !cheats.held) {
                inputs[unit.actor] = unit.intent(arena);
            }
        }
    }

    /// As a tick ends: units turn to or from the player as told, frozen
    /// ones too, and those walking back are put on their marks once a step
    /// away.
    pub(crate) fn settle(&self, arena: &mut Arena) {
        let player = arena.fighters()[0].position;
        for unit in &self.units {
            let from = arena.fighters()[unit.actor].position;
            if unit.turns() && from != player {
                let toward = look(from, player);
                let away = toward.wrapping_add(HALF_TURN);
                let facing = if unit.look == Look::Toward {
                    toward
                } else {
                    away
                };
                arena.turn(unit.actor, facing);
            }
            let fighter = &arena.fighters()[unit.actor];
            let away = fighter.position.distance_squared(unit.home);
            if unit.does == Does::Stand
                && away > 0
                && away <= HOME_MM * HOME_MM
                && !fighter.tempo.in_combat()
                && fighter.motion.is_none()
            {
                arena.teleport(unit.actor, unit.home);
            }
        }
    }
}

/// The switches a unit that does `does` starts with: one that casts never
/// runs dry.
fn tireless(does: Does) -> Cheats {
    Cheats {
        endless: does == Does::Cast,
        ready: does == Does::Cast,
        ..Cheats::default()
    }
}

/// The walk from `from` toward `to`.
fn step(from: Position, to: Position) -> Option<Axes> {
    let way = Vec2::new((to.x - from.x) as f32, (to.z - from.z) as f32).try_normalize()?;
    Some(Axes {
        x: (way.x * f32::from(AXIS_LIMIT)) as i16,
        z: (way.y * f32::from(AXIS_LIMIT)) as i16,
    })
}

/// The facing from `from` toward `to`.
fn look(from: Position, to: Position) -> u16 {
    binary_angle((-(to.x - from.x) as f32).atan2(-(to.z - from.z) as f32))
}

impl Unit {
    /// Whether the panel's look, not what it does, turns it.
    fn turns(&self) -> bool {
        self.look != Look::Keep && matches!(self.does, Does::Stand | Does::Strafe)
    }

    /// The facing it asks for; none while its look turns it.
    fn faces(&self, facing: u16) -> Option<u16> {
        (!self.turns()).then_some(facing)
    }

    fn intent(&mut self, arena: &Arena) -> ActorInput {
        let me = &arena.fighters()[self.actor];
        let player = &arena.fighters()[0];
        let near = |reach: i64, from: Position| {
            player.health > 0 && from.distance_squared(player.position) <= reach * reach
        };
        let mut input = ActorInput {
            selected: Some(None),
            ..ActorInput::default()
        };
        match self.does {
            Does::Strafe => {
                let ahead = marks::toward(self.facing);
                let across = Vec2::new(-ahead.y, ahead.x);
                let off = marks::metres(me.position) - marks::metres(self.home);
                let gone = (off.dot(across) * 1000.0) as i32;
                if gone.abs() >= STRAFE_MM {
                    self.way = -gone.signum();
                }
                let goal = across * (self.way * STRAFE_MM) as f32 * 1.1;
                input.movement = step(
                    me.position,
                    Position {
                        x: self.home.x + goal.x as i32,
                        z: self.home.z + goal.y as i32,
                    },
                );
                input.facing = self.faces(self.facing);
                return input;
            }
            Does::Attack if near(self.watch_mm.max(FOLLOW_MM), self.home) => {
                let engaged = me.engaged.is_some_and(|engaged| engaged.actor == 0);
                if engaged || near(self.watch_mm, me.position) {
                    let reach = i64::from(CombatData::embedded().rules().melee_reach_mm);
                    if !near(reach * 2 / 3, me.position) {
                        input.movement = step(me.position, player.position);
                    }
                    input.facing = Some(look(me.position, player.position));
                    input.selected = Some(Some(0));
                    if !engaged {
                        input.action = Some(CastAction::Attack { target: 0 });
                    }
                    return input;
                }
            }
            Does::Cast if near(self.watch_mm, me.position) => {
                input.facing = Some(look(me.position, player.position));
                input.selected = Some(Some(0));
                if let Some(spell) = timed_attack(me.class)
                    && arena.can_cast(self.actor, spell, Some(0)).is_ok()
                {
                    input.action = Some(CastAction::Cast {
                        spell,
                        target: Some(0),
                    });
                }
                return input;
            }
            _ => {}
        }
        // Nothing to do: back to its mark, and as it was placed.
        if me.tempo.in_combat() && self.does == Does::Stand {
            return input;
        }
        if me.position.distance_squared(self.home) > HOME_MM * HOME_MM {
            input.movement = step(me.position, self.home);
            input.facing = self.faces(look(me.position, self.home));
        } else {
            input.facing = self.faces(self.facing);
        }
        input
    }
}

/// What the panel asks, one JSON object each (`web/src/state/proving.ts`).
/// Without an `actor` it is about the player.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub(crate) enum Command {
    /// The panel is open: send it what it shows.
    Watch {
        on: bool,
    },
    Enter,
    Leave,
    /// The zone as it opened, everyone in place.
    Reset,
    Spot {
        id: String,
    },
    /// What the next click on the floor puts there; none calls it off.
    Place {
        what: Option<Placing>,
    },
    /// One of a unit's switches.
    Cheat {
        actor: usize,
        switch: Switch,
        on: bool,
    },
    /// Kept in (`true`) or out of combat, or as the rules say.
    Combat {
        actor: usize,
        on: Option<bool>,
    },
    Pace {
        percent: u32,
    },
    /// Exactly `value`; a practice unit also rests at it from now on.
    Health {
        actor: usize,
        value: u32,
    },
    /// The resource `index` of the unit's class.
    Resource {
        actor: usize,
        index: usize,
        value: u32,
    },
    Look {
        actor: usize,
        look: Look,
    },
    Cooldowns {
        actor: usize,
    },
    /// Starts a unit over where it stands.
    Refresh {
        actor: usize,
    },
    Aura {
        actor: usize,
        caster: usize,
        spell: String,
        effect: u8,
    },
    ClearAuras {
        actor: usize,
    },
    Does {
        actor: usize,
        does: Does,
    },
    Remove {
        actor: usize,
    },
    /// Holds every unit, or lets them all go.
    Freeze {
        on: bool,
    },
    Pause {
        on: bool,
    },
    Speed {
        percent: u32,
    },
    Step,
    Overlay {
        layer: overlays::Layer,
        on: bool,
    },
    /// How much of its drawing the floor has.
    Floor {
        detail: Detail,
    },
    /// The spell whose shape is drawn; none follows the player's casts.
    Shape {
        spell: Option<String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Placing {
    Player,
    Dummy,
    Ally,
    Attacker,
    Caster,
    Strafer,
}

impl Placing {
    fn id(self) -> &'static str {
        match self {
            Placing::Player => "player",
            Placing::Dummy => "dummy",
            Placing::Ally => "ally",
            Placing::Attacker => "attacker",
            Placing::Caster => "caster",
            Placing::Strafer => "strafer",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Switch {
    Held,
    Unhurt,
    Endless,
    Ready,
}

/// The slowest the zone's time runs, in percent.
const SLOWEST: u32 = 10;

/// The panel's side of the engine: what it asked for that outlives a round.
#[derive(Resource, Debug)]
pub(crate) struct Panel {
    /// The panel is open.
    watched: bool,
    pub(crate) placing: Option<Placing>,
    paused: bool,
    /// The zone's time, in percent of the clock's.
    speed: u32,
    /// One tick to run while paused.
    step: bool,
    /// The clock was changed and has to be put back.
    clocked: bool,
    /// The zone opens once this hub world's connection is gone.
    entering: Option<Entering>,
    pub(crate) overlays: Overlays,
}

impl Default for Panel {
    fn default() -> Self {
        Self {
            watched: false,
            placing: None,
            paused: false,
            speed: 100,
            step: false,
            clocked: false,
            entering: None,
            overlays: Overlays::default(),
        }
    }
}

/// A zone asked for in a hub world, whose connection the page is closing.
#[derive(Debug)]
struct Entering {
    /// The connection being left; another one is a new match or world.
    generation: Option<u32>,
    /// When it is given up (s, on the real clock).
    until: f64,
}

/// How long leaving a hub world may take (s).
const LEAVING: f64 = 5.0;

impl Panel {
    /// The panel opened or closed; what it had begun ends with it.
    fn watch(&mut self, on: bool) {
        self.watched = on;
        if !on {
            self.placing = None;
            self.entering = None;
        }
    }

    /// Whether a click puts something down. Placing ends with the zone.
    pub(crate) fn places(&mut self, practice: &Practice) -> bool {
        if practice.zone.is_none() {
            self.placing = None;
        }
        self.placing.is_some()
    }

    /// Opens the zone as soon as the hub world `session` is in has been
    /// left; a match is not left for it.
    fn enter_after(&mut self, session: &crate::network::Session, now: f64) {
        self.entering = session.is_hub().then(|| Entering {
            generation: session.generation(),
            until: now + LEAVING,
        });
    }
}

/// Opens the zone in the frame the hub world's session ends, before the
/// venue settles, so the arena is never drawn between the two.
pub(crate) fn arrive(
    mut panel: ResMut<Panel>,
    mut practice: ResMut<Practice>,
    mut orbit: ResMut<Orbit>,
    net: Res<Net>,
    time: Res<Time<Real>>,
) {
    let Some(entering) = &panel.entering else {
        return;
    };
    match &net.session {
        None => {
            panel.entering = None;
            enter(&mut practice, &mut orbit);
        }
        Some(session)
            if session.generation() != entering.generation
                || time.elapsed_secs_f64() > entering.until =>
        {
            panel.entering = None;
        }
        Some(_) => {}
    }
}

/// Puts the player in a fresh zone, as the class and build they play.
pub(crate) fn enter(practice: &mut Practice, orbit: &mut Orbit) {
    let (class, stats, buffer) = (
        crate::practice_class(practice.player_class),
        practice.player_stats,
        practice.cast_buffer_ticks,
    );
    let (arena, zone) = Zone::open(class);
    *practice = Practice::of(arena);
    practice.zone = Some(zone);
    practice.cast_buffer_ticks = buffer;
    practice.player_class = class;
    practice.set_player_stats(stats);
    practice.feedback = "Proving Ground";
    *orbit = Orbit {
        yaw: practice.facing,
        ..default()
    };
}

/// Hands the panel's commands to the zone and the overlays. Runs before the
/// round is read, so a command and its first tick share a frame.
pub(crate) fn command(
    mut panel: ResMut<Panel>,
    mut practice: ResMut<Practice>,
    mut orbit: ResMut<Orbit>,
    map: Res<crate::ActiveMap>,
    (net, time): (Res<Net>, Res<Time<Real>>),
    mut report: ResMut<report::Report>,
) {
    let Some(json) = platform::read_admin() else {
        return;
    };
    let commands: Vec<Command> = match serde_json::from_str(&json) {
        Ok(commands) => commands,
        Err(error) => {
            warn!("admin panel: {error}");
            return;
        }
    };
    report.stale();
    for command in commands {
        match command {
            Command::Watch { on } => panel.watch(on),
            Command::Overlay { layer, on } => panel.overlays.set(layer, on),
            Command::Shape { spell } => {
                panel.overlays.spell = spell.as_deref().and_then(SpellId::from_key);
            }
            Command::Floor { detail } => panel.overlays.floor = detail,
            // A match or a hub world is the server's: nothing here may touch
            // it.
            command if let Some(session) = &net.session => {
                if matches!(command, Command::Enter) {
                    panel.enter_after(session, time.elapsed_secs_f64());
                }
            }
            Command::Enter => enter(&mut practice, &mut orbit),
            Command::Leave if practice.zone.is_some() => {
                crate::restart(&mut practice, &mut orbit, &map.0, 1);
            }
            command => {
                if practice.zone.is_some() {
                    obey(command, &mut panel, &mut practice, &mut orbit);
                }
            }
        }
    }
}

/// One command to the open zone.
fn obey(command: Command, panel: &mut Panel, practice: &mut Practice, orbit: &mut Orbit) {
    let Practice { arena, zone, .. } = practice;
    let Some(zone) = zone else {
        return;
    };
    match command {
        Command::Reset => enter(practice, orbit),
        Command::Spot { id } => {
            if let Some(spot) = Ground::get().spots.iter().find(|spot| spot.id == id)
                && arena.teleport(0, place(spot.at))
            {
                turn(practice, orbit, facing(spot.faces));
            }
        }
        Command::Place { what } => panel.placing = what,
        Command::Cheat { actor, switch, on } => {
            if let Some(mut cheats) = arena.cheats(actor) {
                *match switch {
                    Switch::Held => &mut cheats.held,
                    Switch::Unhurt => &mut cheats.unhurt,
                    Switch::Endless => &mut cheats.endless,
                    Switch::Ready => &mut cheats.ready,
                } = on;
                arena.set_cheats(actor, cheats);
            }
        }
        Command::Combat { actor, on } => {
            if let Some(cheats) = arena.cheats(actor) {
                arena.set_cheats(
                    actor,
                    Cheats {
                        combat: on,
                        ..cheats
                    },
                );
            }
        }
        Command::Pace { percent } => {
            if let Some(cheats) = arena.cheats(0) {
                arena.set_cheats(
                    0,
                    Cheats {
                        pace_percent: percent,
                        ..cheats
                    },
                );
            }
        }
        Command::Look { actor, look } => {
            if let Some(unit) = zone.unit_mut(actor) {
                unit.look = look;
            }
        }
        Command::Health { actor, value } => {
            if let Some(cheats) = arena.cheats(actor) {
                arena.set_cheats(
                    actor,
                    Cheats {
                        rest_health: Some(value),
                        ..cheats
                    },
                );
            }
            arena.set_health(actor, value);
        }
        Command::Resource {
            actor,
            index,
            value,
        } => {
            arena.set_resource(actor, index, value);
        }
        Command::Cooldowns { actor } => {
            arena.reset_cooldowns(actor);
        }
        Command::Refresh { actor } => {
            arena.refresh_unit(actor);
        }
        Command::Aura {
            actor,
            caster,
            spell,
            effect,
        } => {
            if let Some(spell) = SpellId::from_key(&spell) {
                arena.apply_aura(actor, caster, spell, effect);
            }
        }
        Command::ClearAuras { actor } => {
            arena.clear_auras(actor);
        }
        Command::Does { actor, does } => {
            if let Some(unit) = zone.unit_mut(actor) {
                unit.does = does;
                unit.watch_mm = unit.watch_mm.max(PLACED_WATCH_MM);
                if let Some(cheats) = arena.cheats(actor) {
                    arena.set_cheats(
                        actor,
                        Cheats {
                            endless: does == Does::Cast,
                            ready: does == Does::Cast,
                            ..cheats
                        },
                    );
                }
            }
        }
        Command::Remove { actor } => remove(practice, actor),
        Command::Freeze { on } => {
            for unit in &zone.units {
                if let Some(cheats) = arena.cheats(unit.actor) {
                    arena.set_cheats(unit.actor, Cheats { held: on, ..cheats });
                }
            }
        }
        Command::Pause { on } => panel.paused = on,
        Command::Speed { percent } => panel.speed = percent.clamp(SLOWEST, 100),
        Command::Step => panel.step = panel.paused,
        Command::Watch { .. }
        | Command::Enter
        | Command::Leave
        | Command::Overlay { .. }
        | Command::Shape { .. }
        | Command::Floor { .. } => {}
    }
}

/// How near the player must come to a unit placed by hand before it acts.
const PLACED_WATCH_MM: i64 = 16_000;

fn turn(practice: &mut Practice, orbit: &mut Orbit, facing: u16) {
    let yaw = marks::radians(facing);
    practice.facing = yaw;
    practice.previous = crate::fighter_positions(&practice.arena);
    orbit.yaw = yaw;
    orbit.eye = None;
}

fn remove(practice: &mut Practice, actor: usize) {
    let Practice {
        arena,
        zone: Some(zone),
        selected,
        ..
    } = practice
    else {
        return;
    };
    if zone.unit(actor).is_none() {
        return;
    }
    let events = arena.remove_unit(actor).unwrap_or_default();
    zone.units.retain(|unit| unit.actor != actor);
    if *selected == Some(actor) {
        *selected = None;
    }
    crate::apply_practice_events(practice, events);
}

/// A click on the floor while something is being placed. The player keeps
/// placing dummies until they call it off; a jump is once.
pub(crate) fn placed(panel: &mut Panel, practice: &mut Practice, orbit: &mut Orbit, at: Position) {
    let Some(what) = panel.placing else {
        return;
    };
    let Practice {
        arena,
        zone: Some(zone),
        ..
    } = practice
    else {
        panel.placing = None;
        return;
    };
    if what == Placing::Player {
        if arena.teleport(0, at) {
            panel.placing = None;
            practice.previous = crate::fighter_positions(&practice.arena);
            orbit.eye = None;
        } else {
            practice.feedback = "No room to stand there";
        }
        return;
    }
    let does = match what {
        Placing::Attacker => Does::Attack,
        Placing::Caster => Does::Cast,
        Placing::Strafer => Does::Strafe,
        _ => Does::Stand,
    };
    // The same class as the ground's own unit that does it.
    let class = Ground::get()
        .units
        .iter()
        .find(|spec| spec.does == does)
        .and_then(|spec| Class::from_id(spec.class.as_deref()?));
    let ally = what == Placing::Ally;
    let facing = look(at, arena.fighters()[0].position);
    zone.placed += 1;
    let name = format!("Placed {}", zone.placed);
    let added = zone.add(
        arena,
        (ally, class.unwrap_or(Class::DEFAULT)),
        Unit {
            actor: 0,
            name,
            home: at,
            facing,
            does,
            watch_mm: PLACED_WATCH_MM,
            body: class.is_some(),
            quiet: false,
            way: 1,
            look: Look::Keep,
        },
    );
    match added {
        Some(actor) => {
            arena.set_cheats(actor, tireless(does));
            practice.previous = crate::fighter_positions(&practice.arena);
        }
        None => {
            zone.placed -= 1;
            practice.feedback = "No room for a unit there";
        }
    }
}

/// Runs the zone's time at the panel's pace: paused, slowed, or one tick at
/// a time. Everywhere else the clock is left as it was.
pub(crate) fn clock(
    mut panel: ResMut<Panel>,
    practice: Res<Practice>,
    mut virt: ResMut<Time<Virtual>>,
    mut time: ResMut<Time>,
    fixed: Res<Time<Fixed>>,
) {
    if practice.zone.is_none() {
        if panel.clocked {
            virt.unpause();
            virt.set_relative_speed(1.0);
            (panel.clocked, panel.paused, panel.step) = (false, false, false);
            panel.speed = 100;
        }
        return;
    }
    let speed = panel.speed as f32 / 100.0;
    if virt.is_paused() != panel.paused || virt.relative_speed() != speed {
        panel.clocked = true;
        virt.set_relative_speed(speed);
        if panel.paused {
            virt.pause();
        } else {
            virt.unpause();
        }
    }
    if panel.step {
        panel.step = false;
        if virt.is_paused() {
            virt.advance_by(fixed.timestep());
            *time = virt.as_generic();
        }
    }
}

pub(crate) struct ProvingPlugin;

impl Plugin for ProvingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Panel>()
            .init_resource::<report::Report>()
            .add_plugins(scene::ScenePlugin)
            .add_systems(
                PostUpdate,
                (overlays::draw, report::send.after(crate::publish)).chain(),
            );
    }
}

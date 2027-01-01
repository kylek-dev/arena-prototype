//! Walls that rise in a fight (ADR 0232).
//!
//! A `RaiseWall` effect puts a thin box across its caster's aim at the
//! cast's point. Each fighter holds at most one ([`Wall`]); everyone is
//! sent it the tick it is cast, with the tick it will be solid, so every
//! client's own replay stops at it on the same tick as the server:
//!
//! - **Rising.** Until [`Wall::solid_at`] nothing is stopped or hidden. Who
//!   stands on its line is moved out a little each tick ([`way_out`]) and is
//!   clear of it on the tick it turns solid.
//! - **Standing.** From then it is part of the arena's layout
//!   ([`Layout::risen`]): bodies, charges and sight meet it by the code of
//!   the map's pillars, for both teams. Walking and sight are separate rules
//!   ([`WallRule`]).
//! - **Falling.** Broken, it stands [`WallRule::crumble_ticks`] more and
//!   then goes, so its end is known ahead as its start is.
//!
//! [`place`] decides where one fits. Integers only, no clocks.

use std::collections::VecDeque;

use crate::area::{QUARTER_TURN, UNIT, facing_direction};
use crate::arena::{BODY_RADIUS, Combatant, Position, binary_atan2, ground_point_in_bounds};
use crate::forced::{along, distance};
use crate::map::{Barrier, Layout};
use crate::spells::{SpellEffect, SpellId};

/// Widest wall the loader accepts, in millimetres.
pub const MAX_WALL_WIDTH_MM: u32 = 20_000;
/// Thickest wall the loader accepts.
pub const MAX_WALL_THICKNESS_MM: u32 = 2_000;
/// Lowest and highest wall: taller than a jump's 1.56 m rise, as a wall
/// stops bodies at every height.
pub const MIN_WALL_HEIGHT_MM: u32 = 1_600;
pub const MAX_WALL_HEIGHT_MM: u32 = 10_000;

/// Step a wall's ends are found with.
const TRIM_STEP_MM: i32 = 100;
/// Cell of the grid that asks whether the floor stays in one piece: under a
/// tick's walk, so what is joined on it can be walked.
const CELL_MM: i32 = 200;
/// Cells looked at before a place is refused as cutting the floor in two: a
/// wall that leaves a way round finds it in far fewer.
const MAX_CELLS: usize = 12_000;
/// How far [`way_out`] looks.
const MAX_WAY_OUT_MM: i32 = 3_000;

/// A `RaiseWall` effect's rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WallRule {
    pub width: u32,
    pub thickness: u32,
    /// How high it looks; it stops bodies at every height.
    pub height: u32,
    /// Trimmed narrower than this it does not rise.
    pub min_width: u32,
    pub rise_ticks: u32,
    /// How long it stands once solid.
    pub stand_ticks: u32,
    /// How long it still stands once broken.
    pub crumble_ticks: u32,
    /// Damage it takes before it breaks; 0 for one nothing breaks.
    pub health: u32,
    pub blocks_walking: bool,
    pub blocks_sight: bool,
}

/// The wall `spell` raises, if it raises one.
pub fn rule_of(spell: SpellId) -> Option<&'static WallRule> {
    spell
        .spell()
        .effects
        .iter()
        .find_map(|effect| match effect {
            SpellEffect::RaiseWall(rule) => Some(rule),
            _ => None,
        })
}

/// A wall in the arena, held by the fighter that raised it. It outlives a
/// fallen caster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wall {
    pub spell: SpellId,
    pub centre: Position,
    /// The way its caster aimed, a binary angle: it stands across it.
    pub aim: u16,
    /// Half its length, after trimming.
    pub half_length: u32,
    /// The first tick it is solid on.
    pub solid_at: u64,
    /// The first tick it is gone on.
    pub ends_at: u64,
    /// What is left of it; 0 once broken.
    pub health: u32,
}

impl Wall {
    pub fn rule(&self) -> &'static WallRule {
        rule_of(self.spell).expect("a wall's spell raises it")
    }

    /// Whether it stands on `tick`.
    pub const fn is_solid(&self, tick: u64) -> bool {
        self.solid_at <= tick && tick < self.ends_at
    }

    /// Whether damage broke it: it falls at [`Wall::ends_at`].
    pub fn is_broken(&self) -> bool {
        self.health == 0 && self.rule().health > 0
    }

    /// The box it fills, `owner`'s.
    pub fn barrier(&self, owner: usize) -> Barrier {
        let rule = self.rule();
        let out = facing_direction(self.aim);
        let side = facing_direction(self.aim.wrapping_add(QUARTER_TURN));
        let (long, thick) = (i64::from(self.half_length), i64::from(rule.thickness / 2));
        let corner = |s: i64, o: i64| Position {
            x: self.centre.x + ((side.0 * long * s + out.0 * thick * o) / UNIT) as i32,
            z: self.centre.z + ((side.1 * long * s + out.1 * thick * o) / UNIT) as i32,
        };
        Barrier {
            corners: [corner(1, -1), corner(1, 1), corner(-1, 1), corner(-1, -1)],
            owner,
            blocks_walking: rule.blocks_walking,
            blocks_sight: rule.blocks_sight,
        }
    }

    /// Whether the rules could hold this wall: of a spell that `knows` and
    /// raises one, no longer, healthier or lasting more than it makes them.
    pub fn is_valid(&self, knows: impl Fn(SpellId) -> bool) -> bool {
        knows(self.spell)
            && rule_of(self.spell).is_some_and(|rule| {
                ground_point_in_bounds(self.centre)
                    && self.half_length > 0
                    && self.half_length <= rule.width.div_ceil(2)
                    && self.half_length * 2 + 1 >= rule.min_width
                    && self.health <= rule.health
                    && self.ends_at > self.solid_at
                    && self.ends_at - self.solid_at <= u64::from(rule.stand_ticks)
            })
    }
}

/// The walls of `fighters` that stand on `tick`, in actor order.
pub fn standing(fighters: &[Combatant], tick: u64) -> impl Iterator<Item = Barrier> + '_ {
    all(fighters)
        .filter(move |(_, wall)| wall.is_solid(tick))
        .map(|(owner, wall)| wall.barrier(owner))
}

/// Every wall with its owner, rising ones too, in actor order.
pub fn all(fighters: &[Combatant]) -> impl Iterator<Item = (usize, Wall)> + '_ {
    fighters
        .iter()
        .enumerate()
        .filter_map(|(owner, fighter)| Some((owner, fighter.wall?)))
}

/// Puts the walls of `fighters` standing on `tick` on `layout` in place of
/// those it had, without allocating when there are none.
pub fn set_standing(layout: &mut Layout, fighters: &[Combatant], tick: u64) {
    layout.risen.clear();
    layout.risen.extend(standing(fighters, tick));
}

/// Where `spell`, cast on `tick` by a fighter standing at `from` and facing
/// `facing`, raises its wall at `point`, or `None` where it does not fit.
///
/// It stands across the line from the caster to the point. Each half ends
/// where it meets a pillar, a wall or the edge of the floor; what is left
/// must be at least the rule's `min_width`. Refused too: a wall that would
/// cut any part of the floor off from the rest (so nobody is ever shut in,
/// wherever they walk while it rises), one over a place of `posts` (units
/// that cannot be moved), and one on a unit with no way out of it.
///
/// `layout` is the map's (walls on it are not read), `others` the walls
/// already there, rising ones too, `units` where the living stand.
pub fn place(
    layout: &Layout,
    others: &[Barrier],
    spell: SpellId,
    (from, facing): (Position, u16),
    point: Position,
    (units, posts): (&[Position], &[Position]),
    tick: u64,
) -> Option<Wall> {
    let rule = rule_of(spell)?;
    let aim = if from == point {
        facing
    } else {
        binary_atan2(
            i64::from(from.x) - i64::from(point.x),
            i64::from(from.z) - i64::from(point.z),
        )
    };
    let side = facing_direction(aim.wrapping_add(QUARTER_TURN));
    let bare =
        |p: Position| layout.bare_floor(p) && !others.iter().any(|other| other.contains(p, 0));
    if !bare(point) {
        return None;
    }
    let half = (rule.width / 2) as i32;
    // How far each half runs: up to what it meets.
    let run = |way: i64| {
        let mut reach = 0;
        while reach < half {
            reach = (reach + TRIM_STEP_MM).min(half);
            if !bare(along(point, side, i64::from(reach) * way)) {
                break;
            }
        }
        reach
    };
    let (ahead, back) = (run(1), run(-1));
    if ahead + back < rule.min_width as i32 {
        return None;
    }
    let solid_at = tick + 1 + u64::from(rule.rise_ticks);
    let wall = Wall {
        spell,
        centre: along(point, side, i64::from((ahead - back) / 2)),
        aim,
        half_length: ((ahead + back) / 2) as u32,
        solid_at,
        ends_at: solid_at + u64::from(rule.stand_ticks),
        health: rule.health,
    };
    if !rule.blocks_walking {
        return Some(wall);
    }
    let barrier = wall.barrier(0);
    if posts
        .iter()
        .any(|&post| barrier.contains(post, BODY_RADIUS))
    {
        return None;
    }
    let mut walls: Vec<Barrier> = others
        .iter()
        .filter(|other| other.blocks_walking)
        .copied()
        .collect();
    if cuts_off(layout, &walls, &barrier) {
        return None;
    }
    walls.push(barrier);
    units
        .iter()
        .all(|&unit| {
            !barrier.contains(unit, BODY_RADIUS) || way_out(layout, &walls, unit, 0).is_some()
        })
        .then_some(wall)
}

/// What [`cuts_off`] knows of a cell.
#[derive(Clone, Copy)]
enum Cell {
    Unknown,
    /// Nobody can stand there.
    Closed,
    /// Open until the new wall takes it.
    Taken,
    /// Open, and reached by this patch.
    Patch(usize),
}

/// The cells of a map's floor. Made zeroed, so only what is looked at costs
/// anything.
struct Grid {
    least: (i32, i32),
    wide: usize,
    deep: usize,
    cells: Vec<u32>,
}

impl Grid {
    fn over(layout: &Layout) -> Self {
        let floor = layout.floor_bounds();
        let cell = |mm: i32| mm.div_euclid(CELL_MM);
        let least = (cell(floor.min.x), cell(floor.min.z));
        let wide = (cell(floor.max.x) - least.0 + 2) as usize;
        let deep = (cell(floor.max.z) - least.1 + 2) as usize;
        Self {
            least,
            wide,
            deep,
            cells: vec![0; wide * deep],
        }
    }

    fn index(&self, (x, z): (i32, i32)) -> Option<usize> {
        let x = usize::try_from(x - self.least.0).ok()?;
        let z = usize::try_from(z - self.least.1).ok()?;
        (x < self.wide && z < self.deep).then_some(z * self.wide + x)
    }

    fn at(&self, cell: (i32, i32)) -> Cell {
        match self.index(cell).map(|index| self.cells[index]) {
            None | Some(1) => Cell::Closed,
            Some(0) => Cell::Unknown,
            Some(2) => Cell::Taken,
            Some(patch) => Cell::Patch(patch as usize - 3),
        }
    }

    fn set(&mut self, cell: (i32, i32), to: Cell) {
        if let Some(index) = self.index(cell) {
            self.cells[index] = match to {
                Cell::Unknown => 0,
                Cell::Closed => 1,
                Cell::Taken => 2,
                Cell::Patch(patch) => patch as u32 + 3,
            };
        }
    }
}

/// Whether `new` beside `walls` would leave some floor beside it that
/// nobody could walk to any more.
///
/// The floor was whole before, so a cut shows right beside the wall: every
/// open cell around it spreads over a grid, all at once, until they have all
/// met (not cut) or one patch has nowhere left to go (cut off). The work is
/// that of the way round or of the small side, never of the whole map.
fn cuts_off(layout: &Layout, walls: &[Barrier], new: &Barrier) -> bool {
    let centre = |(x, z): (i32, i32)| Position {
        x: x * CELL_MM,
        z: z * CELL_MM,
    };
    let open = |cell| {
        let p = centre(cell);
        layout.open_floor(p, 0) && !walls.iter().any(|wall| wall.contains(p, BODY_RADIUS))
    };
    let taken = |cell| new.contains(centre(cell), BODY_RADIUS);

    fn root(parents: &[usize], mut at: usize) -> usize {
        while parents[at] != at {
            at = parents[at];
        }
        at
    }
    // Each patch: its parent once joined to another, how many of its cells
    // have not spread yet, and whether the new wall took floor beside it.
    let mut parents: Vec<usize> = Vec::new();
    let mut waiting: Vec<usize> = Vec::new();
    let mut beside: Vec<bool> = Vec::new();
    let mut grid = Grid::over(layout);
    let mut seen = 0usize;
    let mut queue: VecDeque<(i32, i32)> = VecDeque::new();

    let reach = BODY_RADIUS + 2 * CELL_MM;
    let xs = new.corners.map(|corner| corner.x);
    let zs = new.corners.map(|corner| corner.z);
    let span = |values: [i32; 4]| {
        let (least, most) = values
            .iter()
            .fold((i32::MAX, i32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
        (least - reach).div_euclid(CELL_MM)..=(most + reach).div_euclid(CELL_MM) + 1
    };
    for x in span(xs) {
        for z in span(zs) {
            let cell = (x, z);
            if new.contains(centre(cell), reach) && !taken(cell) && open(cell) {
                grid.set(cell, Cell::Patch(parents.len()));
                seen += 1;
                parents.push(parents.len());
                waiting.push(1);
                beside.push(false);
                queue.push_back(cell);
            }
        }
    }
    let mut patches = parents.len();
    while patches > 1 {
        let Some(cell) = queue.pop_front() else {
            return false;
        };
        let mine = match grid.at(cell) {
            Cell::Patch(patch) => root(&parents, patch),
            _ => continue,
        };
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let next = (cell.0 + dx, cell.1 + dz);
            match grid.at(next) {
                Cell::Patch(other) => {
                    let other = root(&parents, other);
                    if other != mine {
                        parents[other] = mine;
                        waiting[mine] += waiting[other];
                        beside[mine] |= beside[other];
                        patches -= 1;
                    }
                }
                Cell::Closed => {}
                Cell::Taken => beside[mine] = true,
                Cell::Unknown if !open(next) => grid.set(next, Cell::Closed),
                Cell::Unknown if taken(next) => {
                    grid.set(next, Cell::Taken);
                    beside[mine] = true;
                }
                Cell::Unknown => {
                    grid.set(next, Cell::Patch(mine));
                    seen += 1;
                    waiting[mine] += 1;
                    queue.push_back(next);
                }
            }
        }
        waiting[mine] -= 1;
        if waiting[mine] == 0 && patches > 1 {
            // A patch that never touched the wall's floor was apart before
            // it (a nook the grid alone sees as closed).
            if beside[mine] {
                return true;
            }
            patches -= 1;
        }
        if seen > MAX_CELLS {
            return true;
        }
    }
    false
}

/// The nearest place to `p` clear of `walls` that a body there, its feet at
/// `feet`, reaches in a straight line over the map's open floor without
/// crossing a wall it is not already in. `p` itself when it is clear; `None`
/// with no way within [`MAX_WAY_OUT_MM`]. It reads nothing but the walls, the
/// map and the body, so a client finds the same way for its own fighter.
pub fn way_out(layout: &Layout, walls: &[Barrier], p: Position, feet: i32) -> Option<Position> {
    const TURNS: u16 = 32;
    const STEP_MM: i32 = 50;
    let clear = |q: Position, except: &dyn Fn(&Barrier) -> bool| {
        layout.open_floor(q, feet)
            && !walls
                .iter()
                .any(|wall| wall.blocks_walking && !except(wall) && wall.contains(q, BODY_RADIUS))
    };
    let inside = |wall: &Barrier| wall.contains(p, BODY_RADIUS);
    let first = walls
        .iter()
        .find(|wall| wall.blocks_walking && inside(wall));
    let Some(first) = first else {
        return Some(p);
    };
    // Start from its faces, so the way straight off one is among those tried.
    let [_, a, b, _] = first.corners;
    let face = binary_atan2(
        i64::from(a.z) - i64::from(b.z),
        i64::from(b.x) - i64::from(a.x),
    );
    let directions: Vec<(i64, i64)> = (0..TURNS)
        .map(|turn| facing_direction(face.wrapping_add(turn * (u16::MAX / TURNS + 1))))
        .collect();
    let mut open = vec![true; directions.len()];
    for reach in (STEP_MM..=MAX_WAY_OUT_MM).step_by(STEP_MM as usize) {
        for (direction, open) in directions.iter().zip(&mut open) {
            if !*open {
                continue;
            }
            let q = along(p, *direction, i64::from(reach));
            if clear(q, &|_| false) {
                return Some(q);
            }
            // The map or another wall ends this way.
            *open = clear(q, &inside);
        }
    }
    None
}

/// Where a body at `p` is after one tick of being moved out of the walls it
/// stands in: an even share of its [`way_out`] for each of the `left` ticks
/// until the wall is solid, all of what remains on the last.
pub fn eased_out(
    layout: &Layout,
    walls: &[Barrier],
    p: Position,
    feet: i32,
    left: u64,
) -> Position {
    let Some(out) = way_out(layout, walls, p, feet) else {
        return p;
    };
    let share = u64::from(distance(p, out)).div_ceil(left.max(1));
    crate::forced::toward(p, out, share as u32)
}

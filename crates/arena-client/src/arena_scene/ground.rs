//! The drawn floor's heights, which the rules do not know: bodies and ground
//! marks are drawn up or down by them. The server, prediction, ranges and
//! sight have a flat floor at 0, and so has every map without a scene of its
//! own (the hub, the Colosseum, the Proving Ground) and every scene without
//! water, where this gives 0.
//!
//! The table is written by `scripts/arenas/cathedral_floor.py` with the
//! floor's model, from the same slabs.
use std::sync::OnceLock;

use bevy::prelude::*;

use super::Front;
use crate::FighterVisual;

/// The table's points, one a `STEP`, west to east and then north to south.
pub(crate) const ACROSS: usize = 353;
pub(crate) const DOWN: usize = 257;
pub(crate) const STEP: f32 = 0.25;
/// Half the floor (m).
pub(crate) const HALF: Vec2 = Vec2::new(
    (ACROSS - 1) as f32 * STEP / 2.0,
    (DOWN - 1) as f32 * STEP / 2.0,
);
/// Points a side of the blocks whose highest is kept, for wide marks.
const BLOCK: usize = 8;

const BYTES: &[u8] =
    include_bytes!("../../../../assets/arenas/drowned-cathedral/floor-heights.bin");

/// The floor's heights and the water on it.
pub(crate) struct Table {
    /// How high a sole stands (mm).
    soles: &'static [u8],
    /// How deep the water is over the stone (mm), reaching a step under the
    /// slabs that hold it in.
    pub(crate) water: &'static [u8],
    /// The water's surface (m).
    surface: f32,
    /// The highest point in each block (m), over the water's surface.
    blocks: Vec<f32>,
}

const fn blocks(points: usize) -> usize {
    points.div_ceil(BLOCK)
}

impl Table {
    fn of(surface: f32) -> &'static Self {
        static TABLE: OnceLock<Table> = OnceLock::new();
        TABLE.get_or_init(|| {
            let (soles, water) = BYTES.split_at(ACROSS * DOWN);
            assert_eq!(water.len(), soles.len());
            let mut table = Self {
                soles,
                water,
                surface,
                blocks: vec![surface; blocks(ACROSS) * blocks(DOWN)],
            };
            for j in 0..DOWN {
                for i in 0..ACROSS {
                    let height = table.point(i, j);
                    let block = &mut table.blocks[j / BLOCK * blocks(ACROSS) + i / BLOCK];
                    *block = block.max(height);
                }
            }
            table
        })
    }

    /// The water's surface (m).
    pub(crate) fn surface(&self) -> f32 {
        self.surface
    }

    fn point(&self, i: usize, j: usize) -> f32 {
        f32::from(self.soles[j * ACROSS + i] as i8) / 1000.0
    }

    /// 0 off the floor: the start rooms are level.
    fn height(&self, x: f32, z: f32) -> f32 {
        let at = (Vec2::new(x, z) + HALF) / STEP;
        let most = Vec2::new((ACROSS - 1) as f32, (DOWN - 1) as f32);
        if !(at.cmpge(Vec2::ZERO).all() && at.cmple(most).all()) {
            return 0.0;
        }
        let corner = at.floor().min(most - 1.0);
        let (i, j) = (corner.x as usize, corner.y as usize);
        let t = at - corner;
        let row = |j| self.point(i, j).lerp(self.point(i + 1, j), t.x);
        row(j).lerp(row(j + 1), t.y)
    }

    fn mark(&self, x: f32, z: f32, reach: f32) -> f32 {
        // A small mark goes with a body, so its height follows smoothly: the
        // highest of the same few places about it.
        if reach <= 1.0 {
            let ring = (0..8).map(|k| Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4));
            return ring
                .flat_map(|way| [way * reach, way * reach * 0.5])
                .chain([Vec2::ZERO])
                .map(|off| self.height(x + off.x, z + off.y))
                .fold(self.surface, f32::max);
        }
        let block = |at: f32, half: f32, points: usize| {
            let at = ((at + half) / STEP / BLOCK as f32).floor().max(0.0);
            (at as usize).min(blocks(points) - 1)
        };
        let mut most = self.surface;
        for j in block(z - reach, HALF.y, DOWN)..=block(z + reach, HALF.y, DOWN) {
            for i in block(x - reach, HALF.x, ACROSS)..=block(x + reach, HALF.x, ACROSS) {
                most = most.max(self.blocks[j * blocks(ACROSS) + i]);
            }
        }
        most
    }
}

/// The floor in front of the player: level at 0 unless a scene with water is.
#[derive(Resource, Clone, Copy, Default)]
pub(crate) struct Ground(Option<&'static Table>);

impl std::fmt::Debug for Ground {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() {
            "Ground(drawn)"
        } else {
            "Ground(level)"
        })
    }
}

impl Ground {
    pub(crate) fn of(front: Front) -> Self {
        let water = front.0.and_then(|scene| scene.water);
        Self(water.map(|water| Table::of(water.surface)))
    }

    pub(crate) fn table(self) -> Option<&'static Table> {
        self.0
    }

    /// How high a body's soles are drawn at a place (m): under the water's
    /// surface where it wades.
    pub(crate) fn height(self, x: f32, z: f32) -> f32 {
        self.0.map_or(0.0, |table| table.height(x, z))
    }

    /// How high a level mark `reach` metres about `at` lies (m), so that no
    /// slab under it covers it: never under the water's surface.
    pub(crate) fn mark(self, at: Vec3, reach: f32) -> f32 {
        self.0.map_or(0.0, |table| table.mark(at.x, at.z, reach))
    }
}

/// What a system draws by: the resource, or level ground without it.
pub(crate) fn under(ground: Option<Res<Ground>>) -> Ground {
    ground.map_or_else(Ground::default, |ground| *ground)
}

pub(crate) struct GroundPlugin;

impl Plugin for GroundPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Ground>()
            .add_systems(PreUpdate, follow)
            // Last of what places bodies: their animation reads a body over
            // the rules' floor as one in the air.
            .add_systems(Update, stand.after(crate::lightning::tag_hands));
    }
}

fn follow(front: Res<Front>, mut ground: ResMut<Ground>) {
    let now = Ground::of(*front);
    if now.0.is_some() != ground.0.is_some() {
        *ground = now;
    }
}

/// Sets every body on the drawn floor, with all it holds and wears.
/// `present` put it on the rules' floor earlier in the frame.
fn stand(ground: Res<Ground>, mut bodies: Query<&mut Transform, With<FighterVisual>>) {
    if ground.0.is_none() {
        return;
    }
    for mut body in &mut bodies {
        let at = body.translation;
        body.translation.y += ground.height(at.x, at.z);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::arena_scene::Scene;

    pub(crate) fn cathedral() -> Ground {
        Ground::of(Front(Scene::of("drowned-cathedral")))
    }

    #[test]
    fn the_floor_is_shallow_gentle_and_the_same_half_turned() {
        let ground = cathedral();
        let table = ground.table().unwrap();
        for j in 0..DOWN {
            for i in 0..ACROSS {
                let height = table.point(i, j);
                assert!((-0.12..=0.03).contains(&height), "{height}");
                assert_eq!(height, table.point(ACROSS - 1 - i, DOWN - 1 - j));
                let here = j * ACROSS + i;
                assert_eq!(table.water[here], table.water[ACROSS * DOWN - 1 - here]);
                let rise = STEP / 5.0 + 1e-5;
                if i + 1 < ACROSS {
                    assert!((table.point(i + 1, j) - height).abs() <= rise);
                }
                if j + 1 < DOWN {
                    assert!((table.point(i, j + 1) - height).abs() <= rise);
                }
            }
        }
    }

    #[test]
    fn the_nave_and_the_corners_are_flooded_and_the_ways_in_are_dry() {
        let ground = cathedral();
        let table = ground.table().unwrap();
        let wet = table.water.iter().filter(|&&depth| depth > 0).count();
        let share = wet as f32 / table.water.len() as f32;
        // Counting the step under the slabs.
        assert!((0.25..0.38).contains(&share), "{share}");
        for x in [-40.0, -20.0, 20.0, 40.0] {
            assert!(ground.height(x, 1.0) < -0.09, "the nave at {x}");
        }
        for (x, z) in [(-38.5, -26.5), (38.5, -26.5), (-38.5, 26.5), (38.5, 26.5)] {
            assert!(ground.height(x, z) < -0.06, "the corner {x}, {z}");
        }
        for step in 0..12 {
            let z = 32.0 - step as f32 * 0.6;
            for x in [-24.0, -21.0, -18.0] {
                assert!(ground.height(x, z) > -0.03, "the gate's way {x}, {z}");
            }
        }
    }

    #[test]
    fn a_mark_lies_over_every_slab_under_it_and_never_under_the_water() {
        let ground = cathedral();
        for k in 0..400 {
            let at = Vec3::new(
                (k * 37 % 860) as f32 / 10.0 - 43.0,
                0.0,
                (k * 53 % 620) as f32 / 10.0 - 31.0,
            );
            for reach in [0.6, 3.0, 8.0] {
                let mark = ground.mark(at, reach);
                assert!((-0.03..=0.03).contains(&mark), "{mark}");
                assert!(mark >= ground.height(at.x, at.z));
                if reach > 1.0 {
                    for turn in 0..16 {
                        let p = Vec2::from_angle(turn as f32) * reach * (turn as f32 / 16.0);
                        assert!(mark >= ground.height(at.x + p.x, at.z + p.y) - 1e-6);
                    }
                }
            }
        }
    }

    /// The hub, the Proving Ground and the Colosseum have no scene.
    #[test]
    fn without_a_scene_the_floor_is_level_and_no_body_moves() {
        let ground = Ground::of(Front(None));
        for at in [Vec3::ZERO, Vec3::new(20.0, 0.0, 1.0)] {
            assert_eq!(ground.height(at.x, at.z), 0.0);
            assert_eq!(ground.mark(at, 0.6), 0.0);
            assert_eq!(ground.mark(at, 8.0), 0.0);
        }
        let drawn = |front| {
            let mut app = App::new();
            app.insert_resource(Front(front))
                .init_resource::<Ground>()
                .add_systems(Update, (follow, stand).chain());
            let place = Transform::from_xyz(20.0, 0.5, 1.0);
            let body = app.world_mut().spawn((FighterVisual(0), place)).id();
            app.update();
            app.world().get::<Transform>(body).unwrap().translation.y
        };
        assert_eq!(drawn(None), 0.5);
        let mut dry = Scene::of("drowned-cathedral").unwrap().clone();
        dry.water = None;
        assert_eq!(drawn(Some(Box::leak(Box::new(dry)))), 0.5);
        // In the cathedral's nave the same body wades, in a jump too.
        let waded = drawn(Scene::of("drowned-cathedral"));
        assert!((0.38..0.42).contains(&waded), "{waded}");
    }
}

//! Ground aiming (ADR 0101): how a ground spell's key press, the mouse and
//! Escape become a cast at a point on the floor. Presentation-side intent
//! only: the server judges the point (range, open floor, sight).
//!
//! The convention:
//! - Pressing a ground spell's key starts aiming it: a reticle the size of
//!   its area follows the cursor on the floor.
//! - A left click on the game, or the same key again, casts it at the
//!   cursor's point and ends aiming.
//! - A right click, Escape (the page's stop-cast press) or pressing another
//!   spell's key ends aiming without casting it (another spell is cast as
//!   usual).
//! - While a spell that raises a wall is aimed, each notch of the mouse wheel
//!   turns the wall (ADR 0232) and the camera keeps its distance.
//! - With "Cast ground spells at the cursor" on in the page's settings, the
//!   key casts at the cursor's point at once, without aiming.
use arena_sim::arena::{MAX_GROUND_COORD, Position};
use arena_sim::spells::SpellId;
use arena_sim::walls;
use bevy::prelude::Ray3d;

/// Wheel notches in a full turn of an aimed wall: 15 degrees each.
const NOTCHES: i32 = 24;

/// What a spell key press asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Press {
    /// Nothing yet: aiming started (or moved to another ground spell).
    Aiming,
    /// A spell cast as usual, at the selected unit.
    Cast(SpellId),
    /// The ground spell cast at the point under the cursor.
    AtCursor(SpellId),
}

/// The ground spell being aimed, if any.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Aim {
    spell: Option<SpellId>,
    /// How far its wall is turned, in notches under a full turn.
    notches: i32,
}

impl Aim {
    /// The ground spell being aimed.
    pub(crate) fn spell(self) -> Option<SpellId> {
        self.spell
    }

    /// A press of `spell`'s key, `quick` when the player casts ground
    /// spells at the cursor at once. A ground spell starts aiming, or casts
    /// when it is already being aimed (or `quick`); any other spell ends
    /// aiming and casts as usual. Aiming continues after `AtCursor` until
    /// [`Self::end`]: a cast needs a point, and with none under the cursor
    /// the player keeps aiming.
    pub(crate) fn press(&mut self, spell: SpellId, quick: bool) -> Press {
        if !spell.targets_ground() {
            self.spell = None;
            return Press::Cast(spell);
        }
        if quick || self.spell == Some(spell) {
            return Press::AtCursor(spell);
        }
        *self = Self {
            spell: Some(spell),
            notches: 0,
        };
        Press::Aiming
    }

    /// Whether the spell being aimed raises a wall: the wheel turns it.
    pub(crate) fn turns(self) -> bool {
        self.spell
            .is_some_and(|spell| walls::rule_of(spell).is_some())
    }

    /// Turns the aimed wall by `notches` of the wheel, if one is aimed.
    pub(crate) fn turn_by(&mut self, notches: i32) {
        if self.turns() {
            self.notches = (self.notches + notches % NOTCHES).rem_euclid(NOTCHES);
        }
    }

    /// How far a cast of `spell` turns its wall, a binary angle: 0 unless it
    /// is the one being aimed.
    pub(crate) fn turn(self, spell: SpellId) -> u16 {
        if self.spell == Some(spell) {
            (self.notches * 65_536 / NOTCHES) as u16
        } else {
            0
        }
    }

    /// A left click on the game while aiming: the spell to cast at the
    /// clicked point. `None` when not aiming (the click selects as usual).
    pub(crate) fn click(self) -> Option<SpellId> {
        self.spell
    }

    /// Ends aiming (a cast sent, a right click, Escape, or the game moving
    /// on). Returns whether a spell was being aimed, so the press that ended
    /// it does nothing else.
    pub(crate) fn end(&mut self) -> bool {
        self.spell.take().is_some()
    }
}

/// The point where `ray` meets the floor (the plane at height 0, metres),
/// in the rules' millimetres; `None` when it looks level or up. Kept within
/// the wire's bounds, which refuse anything farther.
pub(crate) fn floor_point(ray: Ray3d) -> Option<Position> {
    let down = -ray.direction.y;
    if down <= 1e-4 || ray.origin.y < 0.0 {
        return None;
    }
    let distance = ray.origin.y / down;
    let hit = ray.origin + *ray.direction * distance;
    let mm = |metres: f32| {
        let limit = MAX_GROUND_COORD as f32;
        (metres * 1000.0).round().clamp(-limit, limit) as i32
    };
    (hit.x.is_finite() && hit.z.is_finite()).then(|| Position {
        x: mm(hit.x),
        z: mm(hit.z),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::{Dir3, Vec3};

    fn ground() -> SpellId {
        SpellId::named("test_ground_blast")
    }

    #[test]
    fn a_ground_key_aims_then_the_same_key_casts_at_the_cursor() {
        let mut aim = Aim::default();
        assert_eq!(aim.press(ground(), false), Press::Aiming);
        assert_eq!(aim.spell(), Some(ground()));
        // The same key again: cast at the cursor, still aiming until a
        // point is found and the cast is sent.
        assert_eq!(aim.press(ground(), false), Press::AtCursor(ground()));
        assert_eq!(aim.spell(), Some(ground()));
        assert!(aim.end());
        assert_eq!(aim.spell(), None);
        assert!(!aim.end(), "ending twice ends nothing");
    }

    #[test]
    fn a_click_confirms_and_cancelling_casts_nothing() {
        let mut aim = Aim::default();
        assert_eq!(aim.click(), None, "not aiming: a click selects");
        aim.press(ground(), false);
        assert_eq!(aim.click(), Some(ground()));
        // A right click or Escape ends aiming: nothing is cast.
        assert!(aim.end());
        assert_eq!(aim.click(), None);
    }

    #[test]
    fn another_ground_key_moves_the_aim_and_a_unit_spell_ends_it() {
        let mut aim = Aim::default();
        let other = SpellId::named("test_ground_mend");
        aim.press(ground(), false);
        assert_eq!(aim.press(other, false), Press::Aiming);
        assert_eq!(aim.spell(), Some(other));
        let pulse = SpellId::attack();
        assert_eq!(aim.press(pulse, false), Press::Cast(pulse));
        assert_eq!(aim.spell(), None);
        // Unit spells never aim.
        assert_eq!(aim.press(pulse, false), Press::Cast(pulse));
        assert_eq!(aim.spell(), None);
    }

    #[test]
    fn the_wheel_turns_an_aimed_wall_and_each_aim_starts_across() {
        let wall = SpellId::named("test_wall");
        let mut aim = Aim::default();
        aim.turn_by(3);
        assert_eq!(aim.turn(wall), 0, "nothing aimed");
        aim.press(wall, false);
        assert!(aim.turns());
        assert_eq!(aim.turn(wall), 0);
        aim.turn_by(6);
        assert_eq!(aim.turn(wall), 16_384, "six notches are a quarter");
        assert_eq!(aim.turn(ground()), 0, "another spell's cast is not turned");
        // The key again casts it as turned.
        assert_eq!(aim.press(wall, false), Press::AtCursor(wall));
        assert_eq!(aim.turn(wall), 16_384);
        aim.turn_by(-7);
        assert_eq!(aim.turn(wall), (65_536 * 23 / 24) as u16);
        aim.turn_by(1);
        assert_eq!(aim.turn(wall), 0, "a full circle comes back");
        for far in [i32::MAX, i32::MIN] {
            aim.turn_by(far);
        }
        aim.turn_by(5);
        aim.end();
        aim.press(wall, false);
        assert_eq!(aim.turn(wall), 0, "a new aim");
        // A spell without a wall is never turned.
        aim.press(ground(), false);
        assert!(!aim.turns());
        aim.turn_by(5);
        assert_eq!(aim.turn(ground()), 0);
    }

    #[test]
    fn quick_casting_skips_aiming() {
        let mut aim = Aim::default();
        assert_eq!(aim.press(ground(), true), Press::AtCursor(ground()));
        assert_eq!(aim.spell(), None);
    }

    #[test]
    fn the_cursor_ray_meets_the_floor_in_millimetres() {
        let ray = Ray3d::new(
            Vec3::new(1.0, 10.0, 2.0),
            Dir3::new(Vec3::new(1.0, -1.0, 0.0)).unwrap(),
        );
        assert_eq!(
            floor_point(ray),
            Some(Position {
                x: 11_000,
                z: 2_000
            })
        );
        // Straight down from 3.25 m above (-4.5, 7.125).
        let down = Ray3d::new(Vec3::new(-4.5, 3.25, 7.125), Dir3::NEG_Y);
        assert_eq!(
            floor_point(down),
            Some(Position {
                x: -4_500,
                z: 7_125
            })
        );
        // Level or upward rays, and an eye under the floor, never meet it.
        assert_eq!(floor_point(Ray3d::new(Vec3::Y, Dir3::X)), None);
        assert_eq!(floor_point(Ray3d::new(Vec3::Y, Dir3::Y)), None);
        assert_eq!(floor_point(Ray3d::new(-Vec3::Y, Dir3::NEG_Y)), None);
        // A grazing ray far out is held within the wire's bounds.
        let grazing = Ray3d::new(
            Vec3::new(0.0, 100.0, 0.0),
            Dir3::new(Vec3::new(1.0, -0.000_2, 0.0)).unwrap(),
        );
        assert_eq!(
            floor_point(grazing),
            Some(Position {
                x: MAX_GROUND_COORD,
                z: 0
            })
        );
    }
}

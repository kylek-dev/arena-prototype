//! The flames off a burning body (ADR 0171, amended 2026-12-25): tongues
//! rooted on the limbs of a bearer whose look has `flames`, most on
//! shoulders, forearms and calves. Data: `fx_data::FlamesFile`.
//!
//! A tongue is where its fire has been: each point up its spine left the
//! root a little earlier, from where that root then was, and has risen
//! since. So flames trail behind a runner, whip round with a swung arm and
//! stand up on one who stops, with no wind of their own to tune. They catch
//! as the skin's burning front passes their root, blaze, settle, swell when
//! the bearer is struck and gutter out as the skin ends.
//!
//! They lie a little behind the body as the eye sees it, so they burn round
//! its outline and not over it. Drawn with every other effect
//! ([`super::fx::Tongue`]). Presentation only; a body without these bones
//! (a summon, the stand-in) has none.
use bevy::prelude::*;

use super::fx::{SPINE, Tongue, hash};
use crate::{FighterVisual, Practice};

/// The joints flames are rooted between, by their names in the kits, left
/// then right; the chest has one.
const JOINTS: [&str; 13] = [
    "spine_03",
    "upperarm_l",
    "upperarm_r",
    "lowerarm_l",
    "lowerarm_r",
    "hand_l",
    "hand_r",
    "thigh_l",
    "thigh_r",
    "calf_l",
    "calf_r",
    "foot_l",
    "foot_r",
];
const CHEST: usize = 0;
const UPPER_ARM: usize = 1;
const FOREARM: usize = 3;
const HAND: usize = 5;
const THIGH: usize = 7;
const CALF: usize = 9;
const FOOT: usize = 11;

/// A root: `along` of the way from one joint to another (each the left
/// one's place, the right's follows it), metres out from the body's middle
/// and behind it, and its shares of the look's length and width.
#[derive(Clone, Copy)]
struct Root {
    from: usize,
    to: usize,
    along: f32,
    out: f32,
    back: f32,
    long: f32,
    wide: f32,
}

const fn root(
    from: usize,
    to: usize,
    along: f32,
    (out, back): (f32, f32),
    size: (f32, f32),
) -> Root {
    Root {
        from,
        to,
        along,
        out,
        back,
        long: size.0,
        wide: size.1,
    }
}

/// On each side of the body.
const ROOTS: [Root; 9] = [
    root(UPPER_ARM, FOREARM, 0.0, (0.03, 0.02), (1.0, 1.0)),
    root(UPPER_ARM, CHEST, 0.45, (0.0, 0.12), (0.8, 0.9)),
    root(UPPER_ARM, FOREARM, 0.6, (0.04, 0.03), (0.6, 0.7)),
    root(FOREARM, HAND, 0.15, (0.03, 0.02), (0.85, 0.85)),
    root(FOREARM, HAND, 0.8, (0.03, 0.0), (0.95, 0.8)),
    root(THIGH, CALF, 0.45, (0.08, 0.05), (0.5, 0.75)),
    root(CALF, FOOT, 0.2, (0.05, 0.06), (0.75, 0.8)),
    root(CALF, FOOT, 0.7, (0.04, 0.05), (0.6, 0.65)),
    root(FOOT, FOOT, 0.0, (0.03, 0.06), (0.4, 0.6)),
];
const TONGUES: usize = ROOTS.len() * 2;

/// Seconds back a tongue's tip left its root, for one as long as the look
/// says; a shorter one's less.
const RISE: f32 = 0.4;
/// How much of the way its root has gone since fire keeps, the air dragging
/// the rest along, and the most a tongue is drawn out by it, in its lengths.
const LAG: f32 = 0.5;
const DRAWN_OUT: f32 = 0.9;
/// Places a root is remembered at, and the least time between two (s).
const PLACES: usize = 24;
const APART: f32 = 0.02;
/// A root that jumped this far (m) since it was last seen starts anew: a
/// teleport leaves no flame across the arena.
const JUMP: f32 = 2.0;
/// Seconds a tongue takes to catch once the front has reached it, and to go
/// out once the skin ends.
const CATCH: f32 = 0.22;
const GO_OUT: f32 = 0.45;
/// Metres it lies further from the eye than its root.
const BEHIND: f32 = 0.09;

/// Where one root was, newest first, and when (s).
#[derive(Clone, Copy, Debug)]
struct Past {
    places: [(f32, Vec3); PLACES],
    len: usize,
}

impl Default for Past {
    fn default() -> Self {
        Self {
            places: [(0.0, Vec3::ZERO); PLACES],
            len: 0,
        }
    }
}

impl Past {
    fn see(&mut self, now: f32, at: Vec3) {
        if self.len > 0 && self.places[0].1.distance(at) > JUMP {
            self.len = 0;
        }
        // The newest is where it is now; it stays only once it is old enough
        // beside the one before.
        if self.len < 2 || self.places[0].0 - self.places[1].0 >= APART {
            self.places.copy_within(..PLACES - 1, 1);
            self.len = (self.len + 1).min(PLACES);
        }
        self.places[0] = (now, at);
    }

    /// Where it was `ago` seconds before it was last seen.
    fn ago(&self, ago: f32) -> Vec3 {
        let places = &self.places[..self.len];
        let Some(&(now, newest)) = places.first() else {
            return Vec3::ZERO;
        };
        let then = now - ago;
        for pair in places.windows(2) {
            let ((late, to), (early, from)) = (pair[0], pair[1]);
            if early <= then {
                return from.lerp(
                    to,
                    ((then - early) / (late - early).max(1e-4)).clamp(0.0, 1.0),
                );
            }
        }
        places.last().map_or(newest, |place| place.1)
    }
}

/// The flames of one worn skin: where each root was.
#[derive(Clone, Debug, Default)]
pub(crate) struct Burning(Vec<Past>);

/// A joint flames are rooted at: which of [`JOINTS`], and the character it
/// belongs to once that is known.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct Limb {
    joint: usize,
    actor: Option<usize>,
}

/// Where the limbs of the characters now burning are this frame (world).
#[derive(Resource, Default, Debug)]
pub(crate) struct Limbs(Vec<[Option<Vec3>; JOINTS.len()]>);

/// Marks the joints of every model as they appear.
pub(crate) fn find(mut commands: Commands, added: Query<(Entity, &Name), Added<Name>>) {
    for (entity, name) in &added {
        if let Some(joint) = JOINTS.iter().position(|joint| *joint == name.as_str()) {
            commands.entity(entity).insert(Limb { joint, actor: None });
        }
    }
}

/// Finds the limbs of those who burn: after the transforms are propagated,
/// before the effects are built. Nothing is read while nobody does.
pub(crate) fn track(
    practice: Res<Practice>,
    mut limbs: ResMut<Limbs>,
    mut joints: Query<(
        Entity,
        &mut Limb,
        &GlobalTransform,
        Option<&InheritedVisibility>,
    )>,
    parents: Query<&ChildOf>,
    visuals: Query<&FighterVisual>,
) {
    if limbs.0.is_empty() && practice.vfx.skins.is_empty() {
        return;
    }
    limbs.0.clear();
    if !practice
        .vfx
        .skins
        .iter()
        .any(|worn| worn.flames().is_some())
    {
        return;
    }
    limbs
        .0
        .resize(practice.arena.fighters().len(), [None; JOINTS.len()]);
    for (entity, mut limb, transform, shown) in &mut joints {
        if limb.actor.is_none() {
            limb.actor = parents
                .iter_ancestors(entity)
                .find_map(|ancestor| visuals.get(ancestor).ok())
                .map(|visual| visual.0);
        }
        // A kit still loading, or the one it replaced, is hidden.
        if let Some(actor) = limb.actor
            && shown.is_none_or(|shown| shown.get())
            && let Some(found) = limbs.0.get_mut(actor)
        {
            found[limb.joint] = Some(transform.translation());
        }
    }
}

/// Burns the tongues of every worn skin that has them, into this frame's
/// list ([`super::Effects`]).
pub(crate) fn follow(
    mut practice: ResMut<Practice>,
    limbs: Res<Limbs>,
    statures: Res<crate::stature::Statures>,
    time: Res<Time>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
) {
    if practice.vfx.skins.is_empty() && practice.vfx.tongues.is_empty() {
        return;
    }
    let vfx = &mut practice.vfx;
    vfx.tongues.clear();
    let Ok(camera) = cameras.single() else {
        return;
    };
    for worn in &mut vfx.skins {
        let actor = worn.actor();
        let Some(flames) = worn.flames() else {
            continue;
        };
        let Some(limbs) = limbs.0.get(actor) else {
            continue;
        };
        let (age, spread, ending) = worn.ages();
        let state = State {
            age,
            spread,
            ending: ending.unwrap_or(0.0),
            flare: worn.flare(),
            seed: worn.seed(),
        };
        burn(
            &mut worn.burning,
            &flames,
            limbs,
            &state,
            (time.elapsed_secs(), camera.translation()),
            statures.factor(actor),
            &mut vfx.tongues,
        );
    }
}

/// How a skin's flames stand: how long it has been on, how long it takes to
/// cover the body and how long it has been ending (s), how much of a blow
/// still glows, and its number.
struct State {
    age: f32,
    spread: f32,
    ending: f32,
    flare: f32,
    seed: u32,
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn burn(
    burning: &mut Burning,
    flames: &super::fx_data::Flames,
    limbs: &[Option<Vec3>; JOINTS.len()],
    state: &State,
    (now, eye): (f32, Vec3),
    stature: f32,
    out: &mut Vec<Tongue>,
) {
    let (Some(chest), Some(left), Some(right)) =
        (limbs[CHEST], limbs[UPPER_ARM], limbs[UPPER_ARM + 1])
    else {
        return;
    };
    burning.0.resize(TONGUES, Past::default());
    let floor = [FOOT, FOOT + 1]
        .iter()
        .filter_map(|&foot| limbs[foot])
        .fold(chest.y, |low, foot| low.min(foot.y));
    let tall = (left.y.max(right.y) - floor).max(0.3);
    let back = Vec3::Y.cross(left - right).normalize_or(Vec3::Z);
    let back = Vec3::new(back.x, 0.0, back.z);
    for (index, past) in burning.0.iter_mut().enumerate() {
        let root = ROOTS[index / 2];
        let side = index % 2;
        let place = |joint: usize| limbs[if joint == CHEST { CHEST } else { joint + side }];
        let (Some(from), Some(to)) = (place(root.from), place(root.to)) else {
            continue;
        };
        let bone = from.lerp(to, root.along);
        let level = Vec3::new(bone.x - chest.x, 0.0, bone.z - chest.z);
        let outward = level.normalize_or(back);
        let at = bone + (outward * root.out + back * root.back) * stature;
        past.see(now, at);

        // Each its own: how long it is this time, and how it gutters.
        let own = |salt: u32| (hash(state.seed ^ salt, index as u32) & 0xffff) as f32 / 65535.0;
        let (a, b, c) = (own(0x51a6), own(0x9e37), own(0x2f1d));
        // It catches as the front passes, a body's height in `spread`.
        let height = ((at.y - floor) / tall).clamp(0.0, 1.0);
        let caught = state.age - state.spread * (0.1 + 0.75 * height);
        let out_by = smooth(0.0, GO_OUT * (0.6 + 0.4 * c), state.ending);
        let alive = smooth(0.0, CATCH, caught) * (1.0 - out_by);
        if alive <= 0.0 {
            continue;
        }
        let blaze = 1.0
            + (flames.surge - 1.0)
                * if flames.settle > 0.0 {
                    (-(caught.max(0.0) / flames.settle).powi(2) * 3.0).exp()
                } else {
                    0.0
                };
        let gutter = 0.5
            + 0.3 * (now * (2.3 + 2.1 * a) + b * 40.0).sin()
            + 0.2 * (now * (5.9 + 3.7 * c) + a * 40.0).sin();
        let vigour = (0.55 + 0.6 * gutter) * (0.7 + 0.55 * b);
        let long = flames.length
            * root.long
            * stature
            * (vigour * blaze + 0.4 * state.flare)
            * (0.35 + 0.65 * alive);
        let wide = flames.width * root.wide * stature * (0.8 + 0.4 * a) * (0.85 + 0.15 * blaze);

        // What stands between the eye and the body stays low and thin.
        let to_eye = Vec3::new(eye.x - at.x, 0.0, eye.z - at.z).normalize_or(back);
        let before = smooth(0.35, 0.95, outward.dot(to_eye));
        let away = (at - eye).normalize_or(Vec3::NEG_Z) * BEHIND * stature;
        let took = RISE
            * (long / (flames.length * stature).max(0.05))
                .clamp(0.3, 1.3)
                .sqrt();
        let lag_at = |h: f32| (past.ago(took * h) - at) * LAG;
        let most = lag_at(1.0).length();
        let held = if most > long * DRAWN_OUT {
            long * DRAWN_OUT / most
        } else {
            1.0
        };
        // A long lag lays it down: it rises less.
        let laid = 1.0 - 0.45 * (most * held / long.max(0.05)).min(1.0);
        let lean = outward * (0.12 + 0.3 * c) + back * 0.1;
        let spine = std::array::from_fn(|k| {
            let h = k as f32 / (SPINE - 1) as f32;
            let sway = (now * (3.1 + a) - h * 3.4 + b * 30.0).sin() * 0.09 * h;
            at + away
                + Vec3::Y * long * (h * laid - 0.05)
                + lag_at(h) * held
                + lean * long * h.powf(1.4)
                + back.cross(Vec3::Y) * sway * long
        });
        out.push(Tongue {
            spine,
            width: wide,
            length: long * (1.0 + 0.4 * most * held / long.max(0.05)),
            body: flames.body,
            hot: flames.hot,
            strength: (alive * (0.7 + 0.45 * gutter) * (1.0 - 0.7 * before)).clamp(0.0, 1.0),
            cover: flames.cover,
            seed: a + index as f32 * 0.37,
            clock: now % 600.0,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spell_vfx::fx_data::Flames;

    const FLAMES: Flames = Flames {
        length: 0.6,
        width: 0.3,
        body: Vec3::ONE,
        hot: Vec3::ONE,
        cover: 0.8,
        surge: 1.5,
        settle: 1.0,
    };

    /// A body standing at `x`, its front to -Z, arms at its sides.
    fn body(x: f32) -> [Option<Vec3>; JOINTS.len()] {
        let mut limbs = [None; JOINTS.len()];
        limbs[CHEST] = Some(Vec3::new(x, 1.3, 0.0));
        for (joint, across, up) in [
            (UPPER_ARM, 0.18, 1.45),
            (FOREARM, 0.28, 1.15),
            (HAND, 0.32, 0.9),
            (THIGH, 0.1, 0.95),
            (CALF, 0.12, 0.5),
            (FOOT, 0.13, 0.08),
        ] {
            limbs[joint] = Some(Vec3::new(x - across, up, 0.0));
            limbs[joint + 1] = Some(Vec3::new(x + across, up, 0.0));
        }
        limbs
    }

    fn state(age: f32, ending: f32) -> State {
        State {
            age,
            spread: 0.5,
            ending,
            flare: 0.0,
            seed: 7,
        }
    }

    const EYE: Vec3 = Vec3::new(0.0, 2.0, 9.0);

    fn frame(burning: &mut Burning, x: f32, now: f32, state: &State) -> Vec<Tongue> {
        let mut out = Vec::new();
        burn(burning, &FLAMES, &body(x), state, (now, EYE), 1.0, &mut out);
        out
    }

    #[test]
    fn flames_climb_with_the_front_and_go_out_with_the_skin() {
        let mut burning = Burning::default();
        assert!(frame(&mut burning, 0.0, 0.0, &state(0.0, 0.0)).is_empty());
        let low = frame(&mut burning, 0.0, 0.1, &state(0.12, 0.0));
        assert!(
            !low.is_empty() && low.iter().all(|t| t.spine[0].y < 0.7),
            "{low:?}"
        );
        let all = frame(&mut burning, 0.0, 1.0, &state(1.0, 0.0));
        assert_eq!(all.len(), TONGUES);
        assert!(frame(&mut burning, 0.0, 1.5, &state(1.5, GO_OUT)).is_empty());
    }

    #[test]
    fn flames_stand_on_a_still_body_and_trail_a_running_one() {
        let lean = |speed: f32| {
            let mut burning = Burning::default();
            let mut last = Vec::new();
            for k in 0..60 {
                let now = k as f32 / 60.0;
                last = frame(&mut burning, speed * now, now, &state(2.0 + now, 0.0));
            }
            last.iter()
                .map(|t| t.spine[SPINE - 1].x - t.spine[0].x)
                .sum::<f32>()
                / last.len() as f32
        };
        assert!(lean(0.0).abs() < 0.06, "{}", lean(0.0));
        assert!(lean(7.0) < -0.2, "{}", lean(7.0));
        assert!(lean(7.0) > -1.2, "{}", lean(7.0));
    }

    #[test]
    fn a_teleport_leaves_no_flame_between_the_two_places() {
        let mut burning = Burning::default();
        for k in 0..30 {
            frame(&mut burning, 0.0, k as f32 / 60.0, &state(2.0, 0.0));
        }
        for tongue in frame(&mut burning, 12.0, 0.52, &state(2.5, 0.0)) {
            assert!(tongue.spine.iter().all(|p| (p.x - 12.0).abs() < 1.5));
        }
    }

    #[test]
    fn a_body_without_these_bones_has_no_flames() {
        let mut out = Vec::new();
        burn(
            &mut Burning::default(),
            &FLAMES,
            &[None; JOINTS.len()],
            &state(2.0, 0.0),
            (1.0, EYE),
            1.0,
            &mut out,
        );
        assert!(out.is_empty());
    }
}

use super::*;
use crate::unit_body::{CLIPS, Model, NODES};
use arena_sim::{arena::Arena, classes::Class, data::CombatData};

const DT: f32 = 1.0 / 30.0;

/// Everyone is a Necromancer: 0 and 2 against 1 and 3.
fn app() -> App {
    let mut app = App::new();
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    let layout = arena_map::colosseum().layout;
    practice.arena = Arena::seated(layout, &[Class::Necromancer; 4]).unwrap();
    let ghoul = Model {
        asset: default(),
        scene: Some(default()),
        graph: default(),
        nodes: [None; NODES],
        lengths: [1.0; CLIPS.len()],
        failed: false,
    };
    let kind = SummonId::named("test_ghoul").unwrap();
    app.insert_resource(practice)
        .insert_resource(UnitModels {
            kinds: [(kind, ghoul)].into_iter().collect(),
            hides: Vec::new(),
        })
        .init_resource::<Time>()
        .init_resource::<Time<Fixed>>()
        .add_systems(Update, follow);
    for actor in 0..4 {
        app.world_mut()
            .spawn((FighterVisual(actor), Transform::default()));
    }
    app
}

fn starved() -> SpellId {
    CombatData::embedded();
    SpellId::from_key("unleash_the_starved").unwrap()
}

/// Steps one tick with actor 1 at `bearer` (m) bearing the aura of each of
/// `casters`.
fn step(app: &mut App, bearer: Vec3, casters: &[usize]) {
    let list: Vec<Aura> = casters
        .iter()
        .map(|&caster| Aura {
            spell: starved(),
            effect: 0,
            caster,
            remaining_ticks: 100,
            amount: 0,
        })
        .collect();
    let mut practice = app.world_mut().resource_mut::<Practice>();
    let mut fighters = practice.arena.fighters().to_vec();
    fighters[1].auras = Auras::from_list(&list).unwrap();
    let tick = practice.arena.tick() + 1;
    assert!(practice.arena.restore_in_place(tick, &fighters, None));
    let mut visuals = app.world_mut().query::<(&FighterVisual, &mut Transform)>();
    for (visual, mut transform) in visuals.iter_mut(app.world_mut()) {
        if visual.0 == 1 {
            transform.translation = bearer;
        }
    }
    (app.world_mut().resource_mut::<Time>()).advance_by(std::time::Duration::from_secs_f32(DT));
    app.update();
}

/// Where each body stands that still claws, and whether any is ending.
fn bodies(app: &mut App) -> (Vec<Vec3>, usize) {
    let mut of = app.world_mut().query::<&Brought>();
    let (mut claws, mut over) = (Vec::new(), 0);
    for body in of.iter(app.world()) {
        match &body.role {
            Role::Claws(one) if one.over.is_none() => claws.push(one.at),
            Role::Claws(_) => over += 1,
            Role::Warms(_) => {}
        }
    }
    (claws, over)
}

fn level(a: Vec3, b: Vec3) -> f32 {
    (a - b).with_y(0.0).length()
}

const OPEN: Vec3 = Vec3::new(0.0, 0.0, 0.0);

#[test]
fn it_comes_up_beside_its_bearer_once_and_keeps_up_with_it() {
    let mut app = app();
    step(&mut app, OPEN, &[0]);
    let (up, _) = bodies(&mut app);
    assert_eq!(up.len(), 1);
    assert!((level(up[0], OPEN) - REACH).abs() < 0.01, "{up:?}");
    let risen = app.world().resource::<Practice>().vfx.spots.len();
    assert_eq!(risen, 1, "soil where it breaks out");
    // Its bearer runs 7 m a second for 1.5 s after it is out.
    let mut at = OPEN;
    for _ in 0..30 {
        step(&mut app, at, &[0]);
    }
    for _ in 0..45 {
        at.x += 7.0 * DT;
        step(&mut app, at, &[0]);
    }
    let (near, _) = bodies(&mut app);
    assert_eq!(near.len(), 1);
    let apart = level(near[0], at);
    assert!((NEAR - 0.1..REACH + 0.6).contains(&apart), "{apart}");
}

#[test]
fn it_falls_and_sinks_when_the_aura_is_over() {
    let mut app = app();
    for _ in 0..40 {
        step(&mut app, OPEN, &[0]);
    }
    step(&mut app, OPEN, &[]);
    assert_eq!(bodies(&mut app), (Vec::new(), 1), "it ends where it stood");
    // A new cast meanwhile brings another; the old one goes on ending.
    step(&mut app, OPEN, &[0]);
    let (new, old) = bodies(&mut app);
    assert_eq!((new.len(), old), (1, 1));
    for _ in 0..120 {
        step(&mut app, OPEN, &[]);
    }
    assert_eq!(bodies(&mut app), (Vec::new(), 0));
}

#[test]
fn whoever_does_not_see_the_bearer_sees_none() {
    let mut app = app();
    step(&mut app, OPEN, &[0]);
    app.world_mut().resource_mut::<Practice>().hidden = vec![false, true, false, false];
    step(&mut app, OPEN, &[0]);
    assert_eq!(bodies(&mut app), (Vec::new(), 0), "gone at once");
    step(&mut app, OPEN, &[0]);
    assert_eq!(bodies(&mut app), (Vec::new(), 0));
}

#[test]
fn two_casters_have_one_each_apart_from_each_other() {
    let mut app = app();
    for _ in 0..60 {
        step(&mut app, OPEN, &[0, 2]);
    }
    let (both, _) = bodies(&mut app);
    assert_eq!(both.len(), 2);
    assert!(level(both[0], both[1]) > 0.9, "{both:?}");
    step(&mut app, OPEN, &[2]);
    let (left, over) = bodies(&mut app);
    assert_eq!((left.len(), over), (1, 1));
}

/// Wherever its bearer can stand, the Ghoul stands on open floor and out of
/// its bearer, with no wall between them.
#[test]
fn it_never_stands_in_a_wall_or_in_its_bearer() {
    let map = arena_map::colosseum();
    let (mut tried, mut beside_wall) = (0, 0);
    for x in (-300..=300).map(|x| x as f32 * 0.1) {
        for z in (-30..=30).map(|z| z as f32) {
            let bearer = Vec3::new(x, 0.0, z);
            if !map.layout.walkable_at(place_of(bearer), 0) {
                continue;
            }
            tried += 1;
            let Some(at) = beside(&map.layout, bearer, Vec3::Z, &[], 1.0) else {
                continue;
            };
            assert!(map.layout.walkable_at(place_of(at), 0), "{bearer} {at}");
            assert!(map.layout.line_of_sight(place_of(bearer), place_of(at)));
            assert!(level(at, bearer) >= NEAR - 0.01);
            let first = bearer + Quat::from_rotation_y(PLACES[0].to_radians()) * Vec3::Z * REACH;
            beside_wall += usize::from(level(at, first) > 0.1);
        }
    }
    assert!(tried > 1_000 && beside_wall > 0, "{tried} {beside_wall}");
}

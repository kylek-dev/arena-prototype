use super::*;

const SET: &str = r#"{"set":{"glow":"glow-crimson-oath","all":false,
    "weapon":"weapons/gladiator-greatsword.glb","background":"pale","shade":true,
    "motion":"run","speed":0.25,"paused":true,"view":[0.5,0.2,1.5],
    "swings":1,"steps":2,"restarts":3}}"#;

#[test]
fn the_pages_messages_are_read_whole_or_refused() {
    let Ok(page::Message::Set(wish)) = page::parse(SET) else {
        panic!("{:?}", page::parse(SET));
    };
    assert_eq!(wish.glow.as_deref(), Some("glow-crimson-oath"));
    assert_eq!(wish.background, Background::Pale);
    assert_eq!(wish.motion, Motion::Run);
    assert_eq!((wish.swings, wish.steps, wish.restarts), (1, 2, 3));
    assert_eq!(
        page::parse(r#"{"asset":"textures/infusions/ice-data.png"}"#),
        Ok(page::Message::Asset(
            "textures/infusions/ice-data.png".into()
        ))
    );
    for bad in [
        "",
        "{}",
        r#"{"set":{}}"#,
        &SET.replace("pale", "brown"),
        &SET.replace("\"steps\"", "\"stepz\""),
    ] {
        assert!(page::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn every_infusion_is_shown_once_in_rows_that_do_not_touch() {
    let registry = Registry::embedded();
    let wish = Wish {
        all: true,
        ..default()
    };
    let all = shown(&wish, registry);
    assert_eq!(all.len(), registry.glows().len());
    assert!(all.len() <= weapon_glow::TRAILS);
    for reach in [UNKNOWN, [-0.31, 1.04]] {
        let places: Vec<Vec3> = (0..all.len()).map(|k| place(k, all.len(), reach)).collect();
        for (k, a) in places.iter().enumerate() {
            assert!(a.y + reach[0] > 0.0, "in the floor: {a}");
            for b in &places[k + 1..] {
                let apart = (*a - *b).abs();
                assert!(apart.x > 0.25 || apart.y > reach[1] - reach[0], "{a} {b}");
            }
        }
        // The camera looks at their middle, and every row is in it.
        let mean = places.iter().sum::<Vec3>() / places.len() as f32;
        let (low, high) = (places.last().unwrap().y, places[0].y);
        let middle = middle(all.len(), reach);
        assert!(mean.x.abs() < 1e-3);
        assert!(((low + high + reach[0] + reach[1]) * 0.5 - middle.y).abs() < 1e-3);
    }
    let one = Wish {
        glow: Some("glow-hollow-star".into()),
        ..default()
    };
    assert_eq!(shown(&one, registry), [Some("glow-hollow-star".to_owned())]);
    assert_eq!(place(0, 1, UNKNOWN), Vec3::Y * HAND);
}

/// The fastest (m/s) a blade's tip `long` m from the grip goes in `motion`.
fn fastest(motion: Motion, long: f32) -> f32 {
    let dt = 1.0 / 240.0;
    let tip = |k: u32| motion.at(k as f32 * dt).transform_point(Vec3::Y * long);
    (0..240 * 6)
        .map(|k| tip(k).distance(tip(k + 1)) / dt)
        .fold(0.0, f32::max)
}

#[test]
fn only_a_swing_is_fast_enough_for_a_trail() {
    // The two weapons' tips, and the speeds their trails start at
    // (`weapon_glow::swing_speed` of the infusions' 7.5 m/s).
    for (long, speed) in [(0.43, 7.5 * 1.06), (1.04, 7.5 * 1.76)] {
        assert_eq!(fastest(Motion::Still, long), 0.0);
        assert!(fastest(Motion::Sway, long) < 0.5);
        assert!(fastest(Motion::Run, long) < speed * 0.8, "{long}");
        assert!(fastest(Motion::Swing, long) > speed * 1.3, "{long}");
    }
    // A single swing starts and ends at rest.
    for t in [0.0, motion::SWING] {
        let at = motion::swing(t);
        assert!(at.translation.length() < 1e-4 && at.rotation.is_near_identity());
    }
}

#[test]
fn the_camera_goes_round_the_weapon_and_stays_over_the_floor() {
    let middle = Vec3::Y;
    let front = eye([0.0, 0.0, 2.0], middle);
    assert!(front.translation.distance(Vec3::new(0.0, 1.0, 2.0)) < 1e-5);
    let side = eye([std::f32::consts::FRAC_PI_2, 0.0, 2.0], middle);
    assert!(side.translation.distance(Vec3::new(2.0, 1.0, 0.0)) < 1e-5);
    let under = eye([0.0, -1.4, 13.0], middle);
    assert!(under.translation.y > 0.0);
}

/// The lab is a page's to ask for; natively, and on the game's page, it is
/// not.
#[test]
fn nothing_asks_for_the_lab_by_itself() {
    assert!(!asked());
}

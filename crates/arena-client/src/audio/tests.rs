use super::mixer::{COMMAND, PLACE, SILENCE, START, STOP};
use super::sounds::{EMBEDDED, Kind};
use super::*;
use arena_sim::arena::{ActiveCastState, Arena, ArenaEvent, InterruptReason, Source};
use arena_sim::auras::{Aura, Auras};
use arena_sim::classes::Class;
use arena_sim::spells::SpellId;

const DT: f32 = 1.0 / 60.0;
const ME: usize = 0;
const ENEMY: usize = 1;
const PLACES: [Vec3; 2] = [Vec3::ZERO, Vec3::new(0.0, 0.0, -8.0)];

fn sounds() -> &'static Sounds {
    Sounds::embedded()
}

fn lance() -> SpellId {
    SpellId::named("sundering_lance")
}

/// The shipped data with `from` written as `to`.
fn with(from: &str, to: &str) -> Result<Sounds, Vec<String>> {
    assert!(EMBEDDED.contains(from), "the data has no `{from}`");
    Sounds::parse(&EMBEDDED.replacen(from, to, 1))
}

/// Two units 8 m apart, the player's camera behind it looking at the enemy.
fn frame() -> Frame {
    Frame {
        dt: DT,
        me: Some(ME),
        ear: Vec3::ZERO,
        eye: Vec3::new(0.0, 6.0, 10.0),
        right: Vec3::X,
        places: PLACES.map(Place::Shown).to_vec(),
        ..default()
    }
}

fn cast(actor: usize, target: usize, left: f32) -> Cast {
    Cast {
        actor,
        spell: lance(),
        target: Some(target),
        left,
    }
}

fn landed(from: usize, unit: usize) -> Moment {
    Moment::Landed {
        unit,
        from: Some(from),
        spell: lance(),
    }
}

/// A command as the page reads it.
type Command = [f32; COMMAND];

fn run(mixer: &mut Mixer, frame: &mut Frame) -> Vec<Command> {
    let commands = mixer
        .advance(sounds(), frame)
        .as_chunks::<COMMAND>()
        .0
        .to_vec();
    frame.moments.clear();
    commands
}

fn of(commands: &[Command], kind: f32) -> Vec<Command> {
    commands.iter().copied().filter(|c| c[0] == kind).collect()
}

/// The name of the sound a start command plays.
fn name(command: &Command) -> &'static str {
    &sounds().names[command[2] as usize]
}

fn names(commands: &[Command]) -> Vec<&'static str> {
    of(commands, START).iter().map(name).collect()
}

/// `seconds` of frames of the enemy's cast counting down from `left`.
fn casting(mixer: &mut Mixer, frame: &mut Frame, mut left: f32, seconds: f32) -> Vec<Command> {
    let mut all = Vec::new();
    for _ in 0..(seconds / DT).round() as usize {
        frame.casts = vec![cast(ENEMY, ME, left)];
        all.extend(run(mixer, frame));
        left -= DT;
    }
    all
}

#[test]
fn the_shipped_sounds_resolve_and_sundering_lance_has_its_cues() {
    let sounds = sounds();
    for kind in [Kind::Charge, Kind::Release, Kind::Hit, Kind::Aftermath] {
        assert!(sounds.cue(lance(), kind).is_some(), "{kind:?}");
    }
    assert!(sounds.cue(lance(), Kind::Flight).is_none());
    assert!(sounds.cue(SpellId::named("pulse"), Kind::Hit).is_none());
    // Its charge is as long as its cast, so the usual cast plays it whole.
    let cast = lance().spell().cast_ticks as f32 / arena_sim::TICKS_PER_SECOND as f32;
    for layer in &sounds.cue(lance(), Kind::Charge).unwrap().layers {
        for &sound in &layer.sounds {
            assert_eq!(sounds.lengths[usize::from(sound)], cast);
        }
    }
    let setup: serde_json::Value = serde_json::from_str(&sounds.setup_json()).unwrap();
    assert_eq!(
        setup["sounds"].as_array().unwrap().len(),
        sounds.names.len()
    );
}

#[test]
fn a_bad_entry_is_refused_naming_its_key() {
    for (from, to, wanted) in [
        ("voices = 32", "voices = 0", "limits.voices"),
        ("pan = 0.75", "pan = 1.5", "mix.pan"),
        (
            "others = { gain = 0.7",
            "others = { gain = 9.0",
            "mix.others.gain",
        ),
        ("pan = 0.75", "pan = nan", "mix.pan"),
        ("hide_ms = 60", "hide_ms = 0", "fades.hide_ms"),
        ("resync_ms = 160", "resync_ms = 20", "fades.resync_ms"),
        ("drive = 1.1", "drive = 11.0", "master.drive"),
        ("pause_ms = 120", "pause_ms = -1", "loading.pause_ms"),
        (
            "{ length_ms = 963 }",
            "{ length_ms = 0 }",
            "sundering-lance/release-1\".length_ms",
        ),
        (
            "\"sundering-lance/hit-1\" = ",
            "\"../hit\" = ",
            "sounds.\"../hit\"",
        ),
        (
            "sounds = [\"sundering-lance/hit-1\"]",
            "sounds = [\"nope\"]",
            "hit.layers[0].sounds: no \"nope\"",
        ),
        (
            "sounds = [\"sundering-lance/hit-1\"]",
            "sounds = []",
            "hit.layers[0].sounds",
        ),
        (
            "gain = 0.6,",
            "gain = 60,",
            "spells.sundering_lance.hit.layers[1].gain",
        ),
        (
            "delay_ms = 620",
            "delay_ms = 62000",
            "aftermath.layers[0].delay_ms",
        ),
        ("pitch = 0.02", "pitch = 0.5", "hit.layers[0].pitch"),
        (
            "gain = 0.55 }",
            "gain = 0.55, pitch = 0.1 }",
            "charge.layers[0] follows its cast",
        ),
        (
            "far = 85",
            "far = 3",
            "spells.sundering_lance.hit.far must be more than near",
        ),
        (
            "priority = 55",
            "priority = 101",
            "spells.sundering_lance.hit.priority",
        ),
        (
            "[spells.sundering_lance.hit]",
            "[spells.sundering_spoon.hit]",
            "spells.sundering_spoon is no ability",
        ),
    ] {
        let errors = with(from, to)
            .err()
            .unwrap_or_else(|| panic!("`{to}` was accepted"));
        assert!(
            errors.iter().any(|error| error.contains(wanted)),
            "`{to}` gave {errors:?}"
        );
    }
    // A misspelt key is refused, and so is a sound nothing plays.
    let errors = with("cancel_ms", "cancle_ms").unwrap_err();
    assert!(errors[0].contains("cancle_ms"), "{errors:?}");
    let errors = with("[sounds]\n", "[sounds]\n\"spare\" = { length_ms = 10 }\n").unwrap_err();
    assert!(errors[0].contains("\"spare\" is in no cue"), "{errors:?}");
    // An instant has nothing to charge.
    let instant = SpellId::all()
        .iter()
        .find(|spell| spell.spell().cast_ticks == 0)
        .unwrap();
    let errors = with(
        "[spells.sundering_lance.charge]",
        &format!("[spells.{}.charge]", instant.key()),
    )
    .unwrap_err();
    assert!(errors[0].contains("no cast time"), "{errors:?}");
}

#[test]
fn variations_take_turns_and_never_repeat_back_to_back() {
    let mut mixer = Mixer::new(sounds());
    let mut frame = frame();
    let mut last = "";
    let mut heard = std::collections::BTreeSet::new();
    let mut speeds = Vec::new();
    for _ in 0..200 {
        frame.dt = 6.0;
        run(&mut mixer, &mut frame);
        frame.dt = DT;
        frame.moments = vec![landed(ME, ENEMY)];
        let commands = run(&mut mixer, &mut frame);
        let crack = names(&commands)
            .into_iter()
            .find(|name| name.contains("crack"))
            .unwrap();
        assert_ne!(crack, last);
        last = crack;
        heard.insert(crack);
        speeds.extend(of(&commands, START).iter().map(|command| command[7]));
    }
    assert_eq!(heard.len(), 3);
    // Slightly different each time, within the data's share.
    assert!(speeds.iter().all(|speed| (speed - 1.0).abs() <= 0.04));
    assert!(speeds.iter().any(|speed| (speed - 1.0).abs() > 0.01));
}

#[test]
fn a_hit_plays_its_layers_at_once_at_the_approved_levels_and_its_aftermath_later() {
    let mut mixer = Mixer::new(sounds());
    let mut frame = frame();
    frame.moments = vec![landed(ME, ENEMY)];
    let starts = of(&run(&mut mixer, &mut frame), START);
    assert_eq!(starts.len(), 3);
    for (start, (gain, delay, db)) in
        starts
            .iter()
            .zip([(1.0, 0.0, 0.5), (0.6, 0.0, 1.0), (0.3, 0.62, 1.0f32)])
    {
        let stray = 10f32.powf(db / 20.0) + 1e-4;
        assert!(
            (gain / stray..=gain * stray).contains(&start[5]),
            "{start:?}"
        );
        assert_eq!(start[3], delay);
        assert_eq!((start[4], start[8]), (0.0, 0.0));
        // Straight ahead.
        assert_eq!(start[6], 0.0);
    }
}

#[test]
fn a_charge_ends_with_its_cast_whatever_the_casts_length_and_at_its_own_pitch() {
    for (length, offset) in [(2.0, 0.0), (1.5, 0.5), (0.8, 1.2)] {
        let mut mixer = Mixer::new(sounds());
        let mut frame = frame();
        let commands = casting(&mut mixer, &mut frame, length, length - DT);
        let starts = of(&commands, START);
        assert_eq!(starts.len(), 2, "{length} s: base and grit, once");
        for start in &starts {
            assert!((start[4] - offset).abs() < 1e-4, "{start:?}");
            assert_eq!(start[7], 1.0);
        }
        assert!(of(&commands, STOP).is_empty());
        // Completed: cut short under the release.
        frame.casts.clear();
        frame.moments = vec![Moment::Released {
            actor: ENEMY,
            spell: lance(),
        }];
        let commands = run(&mut mixer, &mut frame);
        assert_eq!(names(&commands), ["sundering-lance/release-1"]);
        for stop in of(&commands, STOP) {
            assert_eq!(stop[2], sounds().fades.finish);
        }
    }
}

#[test]
fn a_cast_pushed_back_crosses_its_charge_to_where_they_end_together() {
    let mut mixer = Mixer::new(sounds());
    let mut frame = frame();
    casting(&mut mixer, &mut frame, 2.0, 1.0);
    // Half a second back: 1.5 s to go.
    let commands = casting(&mut mixer, &mut frame, 1.5, 1.5 - DT);
    let (stops, starts) = (of(&commands, STOP), of(&commands, START));
    assert_eq!((stops.len(), starts.len()), (2, 2), "one crossing each");
    for (stop, start) in stops.iter().zip(&starts) {
        assert_eq!(stop[2], sounds().fades.crossfade);
        assert_eq!(start[8], sounds().fades.crossfade);
        assert!((start[4] - 0.5).abs() < 1e-3, "{start:?}");
        assert_eq!(start[7], 1.0, "never by its pitch");
    }
    // A snapshot's tick of jitter does not.
    let mut mixer = Mixer::new(sounds());
    let mut commands = Vec::new();
    for i in 0..100 {
        let left = 2.0 - (i as f32 * DT * 30.0).floor() / 30.0;
        frame.casts = vec![cast(ENEMY, ME, left)];
        commands.extend(run(&mut mixer, &mut frame));
    }
    assert_eq!(of(&commands, START).len(), 2);
    // A cast longer than the sound still ends with it.
    let mut mixer = Mixer::new(sounds());
    let commands = casting(&mut mixer, &mut frame, 2.6, 2.6 - DT);
    let last = *of(&commands, START).last().unwrap();
    assert!(last[4] < 0.2, "{last:?}");
    assert!(mixer.playing() >= 2);
}

#[test]
fn an_interrupted_cast_fades_its_charge_and_releases_nothing() {
    let mut mixer = Mixer::new(sounds());
    let mut frame = frame();
    casting(&mut mixer, &mut frame, 2.0, 0.7);
    assert_eq!(mixer.playing(), 2);
    frame.casts.clear();
    let commands = run(&mut mixer, &mut frame);
    let stops = of(&commands, STOP);
    assert_eq!(stops.len(), 2);
    assert!(stops.iter().all(|stop| stop[2] == sounds().fades.cancel));
    assert!(of(&commands, START).is_empty());
    assert_eq!(mixer.playing(), 0);
    // The same spell again straight after is a new charge from its start.
    let commands = casting(&mut mixer, &mut frame, 2.0, 0.1);
    assert!(of(&commands, START).iter().all(|start| start[4] == 0.0));
    // And so is one begun on the very frame the last completed.
    let mut mixer = Mixer::new(sounds());
    casting(&mut mixer, &mut frame, 2.0, 2.0 - DT);
    frame.casts = vec![cast(ENEMY, ME, 2.0)];
    frame.moments = vec![Moment::Released {
        actor: ENEMY,
        spell: lance(),
    }];
    let commands = run(&mut mixer, &mut frame);
    assert_eq!(of(&commands, START).len(), 3, "a release and a new charge");
}

#[test]
fn a_unit_that_hides_goes_silent_and_starts_nothing() {
    let mut mixer = Mixer::new(sounds());
    let mut frame = frame();
    casting(&mut mixer, &mut frame, 2.0, 0.5);
    frame.moments = vec![landed(ME, ENEMY)];
    run(&mut mixer, &mut frame);
    assert_eq!(mixer.playing(), 5);
    // Everything of it stops, its aftermath still to come included, though
    // its cast and a blow on it were still reported.
    frame.places[ENEMY] = Place::Hidden;
    frame.moments = vec![
        landed(ME, ENEMY),
        Moment::Released {
            actor: ENEMY,
            spell: lance(),
        },
    ];
    let commands = run(&mut mixer, &mut frame);
    let stops = of(&commands, STOP);
    assert_eq!(stops.len(), 5);
    assert!(stops.iter().all(|stop| stop[2] == sounds().fades.hide));
    assert_eq!(commands.len(), 5, "nothing starts or moves");
    for _ in 0..30 {
        frame.casts = vec![cast(ENEMY, ME, 1.0)];
        assert!(run(&mut mixer, &mut frame).is_empty());
    }
}

#[test]
fn a_fallen_units_last_blow_rings_out_but_nothing_new_starts() {
    let mut mixer = Mixer::new(sounds());
    let mut frame = frame();
    frame.moments = vec![landed(ME, ENEMY)];
    run(&mut mixer, &mut frame);
    frame.places[ENEMY] = Place::Gone;
    frame.moments = vec![landed(ME, ENEMY)];
    let commands = run(&mut mixer, &mut frame);
    assert!(of(&commands, STOP).is_empty() && of(&commands, START).is_empty());
    assert_eq!(mixer.playing(), 3);
}

#[test]
fn sounds_fall_off_with_distance_from_the_player_and_side_with_the_view() {
    let gain_pan = |at: Vec3, from: usize| {
        let mut mixer = Mixer::new(sounds());
        let mut frame = frame();
        frame.places[ENEMY] = Place::Shown(at);
        frame.moments = vec![Moment::Released {
            actor: from,
            spell: lance(),
        }];
        of(&run(&mut mixer, &mut frame), START)
            .first()
            .map(|start| (start[5], start[6]))
    };
    let near = gain_pan(Vec3::new(0.0, 0.0, -8.0), ENEMY).unwrap();
    let far = gain_pan(Vec3::new(0.0, 0.0, -40.0), ENEMY).unwrap();
    assert!(far.0 > 0.0 && far.0 < near.0 * 0.5, "{near:?} {far:?}");
    assert_eq!(gain_pan(Vec3::new(0.0, 0.0, -70.0), ENEMY), None);
    let (_, right) = gain_pan(Vec3::new(8.0, 0.0, -2.0), ENEMY).unwrap();
    let (_, left) = gain_pan(Vec3::new(-8.0, 0.0, -2.0), ENEMY).unwrap();
    assert!(right > 0.2 && right <= sounds().mix.pan);
    assert!((left + right).abs() < 1e-5);
    // Your own are more present than another's at the same place.
    let own = gain_pan(Vec3::ZERO, ME).unwrap();
    let others = gain_pan(Vec3::ZERO, ENEMY).unwrap();
    assert!(own.0 > others.0 * 1.2, "{own:?} {others:?}");
}

#[test]
fn a_playing_sound_follows_the_camera_without_a_command_every_frame() {
    let mut mixer = Mixer::new(sounds());
    let mut frame = frame();
    frame.places[ENEMY] = Place::Shown(Vec3::new(6.0, 0.0, -6.0));
    frame.moments = vec![landed(ME, ENEMY)];
    run(&mut mixer, &mut frame);
    let still: Vec<_> = (0..20).flat_map(|_| run(&mut mixer, &mut frame)).collect();
    assert!(still.is_empty(), "nothing moved: {still:?}");
    let mut turning = 0;
    for i in 0..30 {
        frame.right = Quat::from_rotation_y(i as f32 * 0.05) * Vec3::X;
        turning += of(&run(&mut mixer, &mut frame), PLACE).len();
    }
    // Three voices at most 20 times a second.
    assert!((3..=33).contains(&turning), "{turning}");
}

#[test]
fn a_cue_never_plays_more_than_its_share_the_oldest_goes_first() {
    let mut mixer = Mixer::new(sounds());
    let mut frame = frame();
    let hit = sounds().cue(lance(), Kind::Hit).unwrap();
    let mut stopped = Vec::new();
    for _ in 0..hit.voices + 2 {
        frame.moments = vec![landed(ME, ENEMY)];
        let commands = run(&mut mixer, &mut frame);
        stopped.extend(of(&commands, STOP));
        assert!(names(&commands).contains(&"sundering-lance/hit-1"));
    }
    assert!(!stopped.is_empty());
    let after = sounds().cue(lance(), Kind::Aftermath).unwrap();
    assert_eq!(mixer.playing(), hit.voices * 2 + after.voices);
}

#[test]
fn the_voices_are_capped_and_a_cast_at_you_outranks_the_rest() {
    let few = with("voices = 32", "voices = 8").unwrap();
    let run = |mixer: &mut Mixer, frame: &mut Frame| -> Vec<Command> {
        let commands = mixer.advance(&few, frame).as_chunks::<COMMAND>().0.to_vec();
        frame.moments.clear();
        commands
    };
    let mut mixer = Mixer::new(&few);
    let mut frame = frame();
    // Others fighting each other fill every voice.
    frame
        .places
        .extend([Place::Shown(Vec3::X * 5.0), Place::Shown(Vec3::X * -5.0)]);
    for _ in 0..6 {
        frame.moments = vec![landed(2, 3)];
        run(&mut mixer, &mut frame);
        assert!(mixer.playing() <= 8);
    }
    // An enemy starts casting at the player: room is made.
    frame.casts = vec![cast(ENEMY, ME, 2.0)];
    let commands = run(&mut mixer, &mut frame);
    assert_eq!(of(&commands, START).len(), 2);
    assert!(!of(&commands, STOP).is_empty());
    assert!(mixer.playing() <= 8);
    // However much the others do, its charge keeps playing.
    let charge: Vec<f32> = of(&commands, START).iter().map(|start| start[1]).collect();
    for i in 0..60 {
        frame.casts = vec![cast(ENEMY, ME, 2.0 - i as f32 * DT)];
        frame.moments = vec![landed(2, 3), landed(3, 2)];
        let commands = run(&mut mixer, &mut frame);
        assert!(mixer.playing() <= 8);
        let stopped = of(&commands, STOP);
        assert!(stopped.iter().all(|stop| !charge.contains(&stop[1])));
    }
}

#[test]
fn what_happened_while_the_tab_was_away_is_not_played_at_once() {
    let mut mixer = Mixer::new(sounds());
    let mut frame = frame();
    frame.dt = 3.0;
    frame.moments = vec![landed(ME, ENEMY); 10];
    assert!(run(&mut mixer, &mut frame).is_empty());
}

#[test]
fn a_world_left_is_silenced_once() {
    let mut mixer = Mixer::new(sounds());
    let mut frame = frame();
    frame.moments = vec![landed(ME, ENEMY)];
    run(&mut mixer, &mut frame);
    assert_eq!(mixer.silence(sounds())[0], SILENCE);
    assert!(mixer.silence(sounds()).is_empty());
    assert_eq!(mixer.playing(), 0);
}

#[test]
fn steady_play_sends_its_commands_from_the_same_buffers() {
    let mut mixer = Mixer::new(sounds());
    let mut frame = frame();
    frame.places.push(Place::Shown(Vec3::X * 5.0));
    let mut commands = std::ptr::null();
    for i in 0..6_000 {
        let left = 2.0 - (i % 120) as f32 * DT;
        frame.casts.clear();
        frame.casts.push(cast(ENEMY, ME, left));
        frame.casts.push(cast(2, ENEMY, left));
        frame.moments.clear();
        if i % 20 == 0 {
            frame.moments.push(landed(ME, ENEMY));
        }
        let sent = mixer.advance(sounds(), &frame).as_ptr();
        if i == 600 {
            commands = sent;
        }
        assert!(i <= 600 || sent == commands, "the buffer grew at {i}");
    }
}

/// A practice round of two Riftcallers, heard through the real events,
/// visuals and [`listen`].
struct Round {
    practice: Practice,
    mixer: Mixer,
    frame: Frame,
    walls: Walls,
}

impl Round {
    fn new() -> Self {
        let riftcaller = Class::from_id("riftcaller").unwrap();
        Self {
            practice: Practice::seated(&arena_map::colosseum(), vec![riftcaller; 2]),
            mixer: Mixer::new(sounds()),
            frame: frame(),
            walls: Walls::default(),
        }
    }

    fn hear(&mut self) -> Vec<Command> {
        let drawn = PLACES.into_iter().enumerate();
        listen(&mut self.practice, 30.0, drawn, &mut self.frame);
        run(&mut self.mixer, &mut self.frame)
    }

    /// The visuals' next second: a projectile arrives.
    fn fly(&mut self) {
        crate::spell_vfx::step_for_tests(&mut self.practice, &PLACES, 0.001);
        crate::spell_vfx::step_for_tests(&mut self.practice, &PLACES, 1.0);
    }

    fn enemy_casts(&mut self, remaining_ticks: u32) {
        let mut fighters = self.practice.arena.fighters().to_vec();
        fighters[ENEMY].active_cast = (remaining_ticks > 0).then_some(ActiveCastState {
            spell: lance(),
            target: Some(ME),
            point: None,
            remaining_ticks,
            total_ticks: 60,
        });
        let layout = arena_map::colosseum().layout;
        self.practice.arena =
            arena_sim::arena::Arena::restore(layout, 100, fighters, None).unwrap();
    }

    fn apply(&mut self, events: Vec<ArenaEvent>) {
        crate::apply_practice_events(&mut self.practice, events);
    }
}

fn completed() -> Vec<ArenaEvent> {
    vec![
        ArenaEvent::CastCompleted {
            actor: ENEMY,
            spell: lance(),
            target: Some(ME),
        },
        ArenaEvent::Hit {
            actor: ENEMY,
            target: ME,
            damage: 100,
            source: Source::Spell(lance()),
            critical: false,
        },
    ]
}

#[test]
fn a_real_cast_is_heard_to_charge_release_and_land_when_its_projectile_does() {
    let mut round = Round::new();
    round.enemy_casts(30);
    let charge = round.hear();
    assert_eq!(charge.len(), 2);
    assert!((charge[0][4] - 1.0).abs() < 1e-4, "a second of it is past");
    round.enemy_casts(0);
    round.apply(completed());
    let release = names(&round.hear());
    assert_eq!(release, ["sundering-lance/release-1"], "no hit yet");
    assert_eq!(round.practice.vfx.projectiles.len(), 1);
    // Nothing more until the visuals bring the projectile home.
    assert!(names(&round.hear()).is_empty());
    round.fly();
    let hit = names(&round.hear());
    assert_eq!(hit.len(), 3, "{hit:?}");
    assert_eq!(hit[0], "sundering-lance/hit-1");
    // A pulse over time is not a blow.
    round.apply(vec![ArenaEvent::Hit {
        actor: ENEMY,
        target: ME,
        damage: 1,
        source: Source::Periodic(lance()),
        critical: false,
    }]);
    assert!(names(&round.hear()).is_empty());
}

#[test]
fn a_spell_without_a_flight_is_heard_to_land_as_its_cast_completes() {
    let fold = SpellId::named("fold_shut");
    let mut round = Round::new();
    round.apply(vec![
        ArenaEvent::CastCompleted {
            actor: ENEMY,
            spell: fold,
            target: Some(ME),
        },
        ArenaEvent::Hit {
            actor: ENEMY,
            target: ME,
            damage: 1,
            source: Source::Spell(fold),
            critical: false,
        },
    ]);
    crate::spell_vfx::step_for_tests(&mut round.practice, &PLACES, 0.001);
    let heard = names(&round.hear());
    assert!(heard.contains(&"fold-shut/hit-3"), "{heard:?}");
}

/// Hollow Rend puts Gloomscar on and Twinfang Cut starts it over: each
/// press is one sound, and Gloomscar cast by itself has its own.
#[test]
fn an_aura_another_spell_lays_is_not_heard_beside_it() {
    let named = SpellId::named;
    let laid = |spell: &str, fresh: bool| {
        let (actor, target, spell) = (ME, ENEMY, named(spell));
        let (effect, duration_ticks) = (0, 300);
        if fresh {
            ArenaEvent::AuraApplied {
                actor,
                target,
                spell,
                effect,
                duration_ticks,
            }
        } else {
            ArenaEvent::AuraRefreshed {
                actor,
                target,
                spell,
                effect,
                duration_ticks,
            }
        }
    };
    let cut = ArenaEvent::Hit {
        actor: ME,
        target: ENEMY,
        damage: 1,
        source: Source::Spell(named("twinfang_cut")),
        critical: false,
    };
    for (events, only) in [
        (
            vec![laid("hollow_rend", true), laid("gloomscar", true)],
            "hollow-rend/hit-slash",
        ),
        (
            vec![cut, laid("gloomscar", false)],
            "twinfang-cut/hit-steel",
        ),
        (vec![laid("gloomscar", true)], "gloomscar/hit-rend"),
    ] {
        let mut round = Round::new();
        round.apply(events);
        assert_eq!(names(&round.hear()), [only]);
    }
}

/// Umbral Double's shade repeats its owner's blow in the same tick: seen
/// twice, heard once.
#[test]
fn a_mirrored_blow_is_heard_once() {
    let cut = |actor| ArenaEvent::Hit {
        actor,
        target: ENEMY,
        damage: 1,
        source: Source::Spell(SpellId::named("twinfang_cut")),
        critical: false,
    };
    let mut round = Round::new();
    let mut fighters = round.practice.arena.fighters().to_vec();
    let kind = arena_sim::spells::SummonId::named("umbral_shade").unwrap();
    let nightblade = Class::from_id("nightblade").unwrap();
    let at = (fighters[ENEMY].position, fighters[ME].facing);
    fighters.push(arena_sim::arena::Combatant::summoned(
        kind, ME, nightblade, at, 0,
    ));
    let layout = arena_map::colosseum().layout;
    round.practice.arena = arena_sim::arena::Arena::restore(layout, 100, fighters, None).unwrap();
    round.apply(vec![cut(ME), cut(2)]);
    let struck = round.practice.vfx.moments.iter();
    let struck = struck.filter(|moment| matches!(moment, Moment::Landed { .. }));
    assert_eq!(struck.count(), 2, "the visuals draw both");
    assert_eq!(names(&round.hear()), ["twinfang-cut/hit-steel"]);
}

#[test]
fn a_real_interrupt_cuts_the_charge() {
    let mut round = Round::new();
    round.enemy_casts(30);
    round.hear();
    round.enemy_casts(0);
    round.apply(vec![ArenaEvent::CastInterrupted {
        actor: ENEMY,
        spell: lance(),
        reason: InterruptReason::Moved,
        by: None,
    }]);
    let commands = round.hear();
    assert_eq!(of(&commands, STOP).len(), 2);
    assert!(names(&commands).is_empty());
}

#[test]
fn a_stealthed_enemy_is_never_heard_by_a_viewer_who_is_not_shown_it() {
    // Shown, the same round is heard, so this proves the hiding.
    let mut round = Round::new();
    round.enemy_casts(30);
    assert!(!round.hear().is_empty());
    let mut round = Round::new();
    round.practice.hidden = vec![false, true];
    // Even if its cast, its release and its blows reached this client.
    round.enemy_casts(30);
    assert!(round.hear().is_empty());
    round.enemy_casts(0);
    round.apply(vec![completed().remove(0)]);
    assert!(round.hear().is_empty());
    // A blow on it is not heard either: it would tell where it stands.
    round.apply(vec![ArenaEvent::Hit {
        actor: ME,
        target: ENEMY,
        damage: 100,
        source: Source::Spell(lance()),
        critical: false,
    }]);
    round.fly();
    assert!(round.hear().is_empty());
    assert_eq!(round.frame.places[ENEMY], Place::Hidden);
    // Slipping into hiding mid-cast cuts the charge at once.
    let mut round = Round::new();
    round.enemy_casts(30);
    round.hear();
    round.practice.hidden = vec![false, true];
    let commands = round.hear();
    assert_eq!(of(&commands, STOP).len(), 2);
    assert!(names(&commands).is_empty());
    // A hidden caster's blow on the player is heard at the player, as it
    // is drawn there: from no one.
    round.apply(completed());
    let moments = round.practice.vfx.moments.clone();
    assert!(moments.contains(&Moment::Landed {
        unit: ME,
        from: None,
        spell: lance()
    }));
}

/// The shipped sounds and mix with cues of the tests' own for what lasts,
/// opens and goes through, whatever the shipped spells have.
fn lasting() -> &'static Sounds {
    static SOUNDS: std::sync::OnceLock<Sounds> = std::sync::OnceLock::new();
    SOUNDS.get_or_init(|| Sounds::parse(&own_cues(&LASTING)).unwrap())
}

/// The shipped data with only the cues `list` names (what, its sound), and
/// some that play every sound, as each must be used.
fn own_cues(list: &[(&str, &str)]) -> String {
    let spells = EMBEDDED.find("\n[spells.").unwrap();
    // A cue holds 8 layers of 16 sounds.
    let every: Vec<_> = sounds().names.chunks(8 * 16).collect();
    let hits = [
        "sundering_lance",
        "sweeping_cut",
        "anvil_blow",
        "decapitate",
    ];
    assert!(every.len() <= hits.len(), "name another ability's hit here");
    let every: String = hits
        .iter()
        .zip(every)
        .map(|(spell, names)| {
            let layers: String = names
                .chunks(16)
                .map(|names| format!("{{ sounds = {names:?}, gain = 0.5 }},"))
                .collect();
            format!(
                "\n[spells.{spell}.hit]\nnear = 10\nfar = 60\npriority = 30\nvoices = 2\nlayers = [{layers}]\n"
            )
        })
        .collect();
    [&EMBEDDED[..spells], &every, &cues(list)].concat()
}

const LASTING: [(&str, &str); 21] = [
    ("spells.misplace.leave", "rift-bolt/release-1"),
    ("spells.misplace.arrive", "rift-bolt/hit-1"),
    ("spells.brimming.aura_start", "rift-bolt/charge-1"),
    ("spells.warp_mantle.aura_end", "sundering-lance/hit-1"),
    ("spells.ashfall_breach.ground_open", "fold-shut/aftermath-3"),
    ("spells.ashfall_breach.hit", "sundering-lance/hit-crack-1"),
    ("spells.bent_haven.ground_end", "fold-shut/hit-3"),
    ("spells.seam_collapse.flare", "fold-shut/charge-3"),
    ("spells.seam_collapse.crush", "sundering-lance/hit-crack-2"),
    ("spells.coldstare.aura_start", "rift-bolt/charge-1"),
    ("spells.coldstare.stance_off", "rift-bolt/hit-1"),
    ("spells.knell.toll", "sundering-lance/hit-1"),
    ("spells.marrow_shard.echo", "fold-shut/hit-3"),
    ("spells.ossuary.wall_rise", "fold-shut/hit-3"),
    ("spells.ossuary.wall_break", "fold-shut/charge-3"),
    ("spells.ossuary.wall_crumble", "fold-shut/aftermath-3"),
    ("anchors.tear.open", "sundering-lance/release-1"),
    ("anchors.tear.close", "sundering-lance/hit-crack-3"),
    ("swings.nightblade.hit", "twinfang-cut/hit-steel"),
    ("interrupts.release", "rift-bolt/release-1"),
    ("parries.hit", "rift-bolt/hit-1"),
];

fn cues(list: &[(&str, &str)]) -> String {
    let cue = |(key, sound): &(&str, &str)| {
        format!(
            "\n[{key}]\nnear = 10\nfar = 60\npriority = 30\nvoices = 2\nlayers = [{{ sounds = [\"{sound}\"], gain = 0.5 }}]\n"
        )
    };
    list.iter().map(cue).collect()
}

/// The sound [`LASTING`] gives `key`.
fn sound_of(key: &str) -> &'static str {
    LASTING.iter().find(|(of, _)| *of == key).unwrap().1
}

#[test]
fn a_cue_for_a_moment_its_ability_never_has_is_refused() {
    for (key, wanted) in [
        ("spells.stretched_mile.leave", "neither teleports nor swaps"),
        ("spells.unthread.ground_open", "has no lasting area"),
        ("spells.unthread.ground_end", "has no lasting area"),
        ("spells.vaulting_strike.ground_open", "has no lasting area"),
        ("spells.misplace.aura_end", ""),
        ("spells.pare_away.aura_start", "lays no aura"),
        ("spells.misplace.flare", "makes no anchor flare"),
        ("spells.soulwither.toll", "leaves no mark"),
        ("spells.pallid_bolt.echo", "makes no aura hurt once more"),
        ("spells.soulwither.stance_off", "is no stance"),
        ("spells.soulwither.wall_rise", "raises no wall"),
        ("spells.misplace.charge", "has no cast time"),
        ("anchors.nothing.open", "is no anchor kind's id"),
        ("anchors.tear.hit", "unknown field `hit`"),
    ] {
        let parsed = Sounds::parse(&own_cues(&[(key, "rift-bolt/hit-1")]));
        if wanted.is_empty() {
            assert!(parsed.is_ok(), "{key}");
            continue;
        }
        let errors = parsed.expect_err(key).join("\n");
        let id = key.rsplit_once('.').unwrap().0.rsplit_once('.').unwrap().1;
        assert!(errors.contains(wanted), "{key}: {errors}");
        assert!(errors.contains(id), "{key}: {errors}");
    }
}

#[test]
fn an_anchor_sounds_where_it_stands_and_louder_for_its_owner() {
    use super::mixer::AnchorEdge;
    let seam = SpellId::named("seam_collapse");
    let tear = arena_sim::anchors::AnchorKind::named("tear").unwrap();
    let at = Vec3::new(6.0, 0.0, -6.0);
    let play = |edge, by| {
        let mut frame = frame();
        // Nobody need be there, or be shown.
        frame.places = vec![Place::Shown(Vec3::ZERO), Place::Hidden];
        frame.moments = vec![Moment::Anchor {
            edge,
            by,
            kind: tear,
            at,
        }];
        let mut mixer = Mixer::new(lasting());
        let started = mixer.advance(lasting(), &frame).as_chunks::<COMMAND>().0;
        assert_eq!(started.len(), 1, "{edge:?}");
        // Its owner slipping into hiding does not cut it: it tells nothing.
        let start = started[0];
        frame.moments.clear();
        assert!(mixer.advance(lasting(), &frame).is_empty());
        start
    };
    for (edge, key) in [
        (AnchorEdge::Open, "anchors.tear.open"),
        (AnchorEdge::Close, "anchors.tear.close"),
        (AnchorEdge::Flare(seam), "spells.seam_collapse.flare"),
        (AnchorEdge::Crush(seam), "spells.seam_collapse.crush"),
    ] {
        let (own, theirs) = (play(edge, Some(ME)), play(edge, None));
        assert_eq!(name(&own), sound_of(key));
        assert!(own[5] > theirs[5] * 1.2, "{own:?} {theirs:?}");
        assert!(own[6] > 0.1, "to the right, where it stands");
    }
}

impl Round {
    /// Both riftcallers standing on `tick`, as `change` leaves them.
    fn on(&mut self, tick: u64, change: impl FnOnce(&mut Vec<arena_sim::arena::Combatant>)) {
        let mut fighters = self.practice.arena.fighters().to_vec();
        change(&mut fighters);
        let layout = arena_map::colosseum().layout;
        self.practice.arena =
            arena_sim::arena::Arena::restore(layout, tick, fighters, None).unwrap();
    }

    /// Draws a frame of `dt` seconds and names what is heard of it, with
    /// [`lasting`]'s cues, and how many sounds it stops.
    fn lasts(&mut self, dt: f32) -> (Vec<&'static str>, usize) {
        crate::spell_vfx::step_for_tests(&mut self.practice, &PLACES, dt);
        let drawn = PLACES.into_iter().enumerate();
        listen(&mut self.practice, 30.0, drawn, &mut self.frame);
        self.frame.dt = dt;
        let commands = self.mixer.advance(lasting(), &self.frame);
        let commands = commands.as_chunks::<COMMAND>().0.to_vec();
        (names(&commands), of(&commands, STOP).len())
    }
}

fn aura(id: &str, remaining_ticks: u32) -> arena_sim::auras::Aura {
    arena_sim::auras::Aura {
        spell: SpellId::named(id),
        effect: 0,
        caster: ENEMY,
        remaining_ticks,
        amount: 0,
    }
}

fn bear(fighter: &mut arena_sim::arena::Combatant, auras: &[arena_sim::auras::Aura]) {
    fighter.auras = arena_sim::auras::Auras::from_list(auras).unwrap();
}

fn zone(id: &str, remaining_ticks: u32) -> arena_sim::zones::GroundArea {
    arena_sim::zones::GroundArea {
        spell: SpellId::named(id),
        centre: arena_sim::arena::Position { x: 0, z: -4_000 },
        aim: 0,
        stage: arena_sim::zones::Stage::Zone,
        remaining_ticks,
        holders: 0,
        entered: 0,
        anchor: None,
    }
}

const DRAWN: f32 = 1.0 / 30.0;
type Nothing = (Vec<&'static str>, usize);
const NOTHING: Nothing = (Vec::new(), 0);

/// The enemy stands with a Warp Mantle and no power brimming yet, drawn
/// once: what it had then did not start.
fn warded() -> Round {
    let mut round = Round::new();
    round.mixer = Mixer::new(lasting());
    round.on(100, |fighters| {
        bear(&mut fighters[ENEMY], &[aura("warp_mantle", 60)]);
    });
    assert_eq!(round.lasts(DRAWN), NOTHING);
    round
}

#[test]
fn an_aura_is_heard_as_it_starts_and_ends_and_not_as_it_goes_on() {
    let start = vec![sound_of("spells.brimming.aura_start")];
    let end = vec![sound_of("spells.warp_mantle.aura_end")];
    let mut round = warded();
    let both = [aura("warp_mantle", 59), aura("brimming", 30)];
    round.on(101, |fighters| bear(&mut fighters[ENEMY], &both));
    assert_eq!(round.lasts(DRAWN), (start.clone(), 0));
    // Laid again before it ran out (Brimming, every second): the same one.
    let again = [aura("warp_mantle", 58), aura("brimming", 30)];
    round.on(102, |fighters| bear(&mut fighters[ENEMY], &again));
    assert_eq!(round.lasts(DRAWN), NOTHING);
    round.on(103, |fighters| {
        bear(&mut fighters[ENEMY], &[aura("brimming", 29)]);
    });
    assert_eq!(round.lasts(DRAWN), (end, 0));
    assert_eq!(round.lasts(DRAWN), NOTHING, "once");
    // A death takes them without a sound.
    round.on(104, |fighters| {
        bear(&mut fighters[ENEMY], &[]);
        fighters[ENEMY].health = 0;
    });
    assert_eq!(round.lasts(DRAWN), NOTHING);
}

#[test]
fn nothing_is_heard_of_a_hidden_units_auras_then_or_as_it_comes_out() {
    let mut round = warded();
    round.practice.hidden = vec![false, true];
    round.on(101, |fighters| {
        bear(&mut fighters[ENEMY], &[aura("brimming", 30)]);
    });
    assert_eq!(round.lasts(DRAWN), NOTHING);
    // Shown again with it: it did not start now.
    round.practice.hidden = vec![false, false];
    round.on(102, |_| {});
    assert_eq!(round.lasts(DRAWN), NOTHING);
    // Shown all the while, the same change is heard.
    let mut round = warded();
    round.on(101, |fighters| {
        bear(&mut fighters[ENEMY], &[aura("brimming", 30)]);
    });
    assert_eq!(round.lasts(DRAWN).0.len(), 2);
}

#[test]
fn a_new_round_or_the_tab_returning_is_no_burst_of_endings() {
    let change = |fighters: &mut Vec<arena_sim::arena::Combatant>| {
        bear(&mut fighters[ENEMY], &[aura("brimming", 30)]);
        fighters[ENEMY].areas = vec![zone("ashfall_breach", 100)];
    };
    // The tick runs back, or jumps; or the frame itself took that long.
    for (tick, dt) in [(5, DRAWN), (900, DRAWN), (101, AWAY * 2.0)] {
        let mut round = warded();
        round.on(tick, change);
        assert_eq!(round.lasts(dt), NOTHING, "{tick} {dt}");
        round.on(tick + 1, |_| {});
        assert_eq!(round.lasts(DRAWN), NOTHING, "nor after");
    }
}

#[test]
fn an_area_is_heard_where_it_opens_and_ends_even_a_hidden_owners() {
    let open = sound_of("spells.ashfall_breach.ground_open");
    let end = sound_of("spells.bent_haven.ground_end");
    for hidden in [false, true] {
        let mut round = warded();
        round.practice.hidden = vec![false, hidden];
        round.lasts(DRAWN);
        round.on(101, |fighters| {
            fighters[ENEMY].areas = vec![zone("ashfall_breach", 120), zone("bent_haven", 180)];
        });
        assert_eq!(round.lasts(DRAWN), (vec![open], 0));
        // Everyone sees it there; a hidden owner is never named.
        let by: Vec<_> = round
            .frame
            .moments
            .iter()
            .filter_map(|moment| match *moment {
                Moment::Ground { by, at, .. } => Some((by, at)),
                _ => None,
            })
            .collect();
        let at = Vec3::new(0.0, 0.0, -4.0);
        assert_eq!(by, [((!hidden).then_some(ENEMY), at); 2]);
        round.on(102, |fighters| {
            fighters[ENEMY].areas = vec![zone("ashfall_breach", 119)];
        });
        assert_eq!(round.lasts(DRAWN), (vec![end], 0));
        // Its owner's death ends it: the sound of its opening goes too.
        round.on(103, |fighters| {
            bear(&mut fighters[ENEMY], &[]);
            fighters[ENEMY].areas.clear();
            fighters[ENEMY].health = 0;
        });
        assert_eq!(round.lasts(DRAWN), (vec![], 1));
    }
}

#[test]
fn each_fall_of_a_zone_is_heard_as_a_blow() {
    let hit = || ArenaEvent::Hit {
        actor: ENEMY,
        target: ME,
        damage: 100,
        source: Source::Spell(SpellId::named("ashfall_breach")),
        critical: false,
    };
    let mut round = warded();
    let blow = sound_of("spells.ashfall_breach.hit");
    for (tick, left) in [(130, 90), (160, 60), (190, 30)] {
        round.on(tick - 1, |fighters| {
            fighters[ENEMY].areas = vec![zone("ashfall_breach", left + 1)];
        });
        round.lasts(DRAWN);
        round.on(tick, |fighters| {
            fighters[ENEMY].areas = vec![zone("ashfall_breach", left)];
        });
        round.apply(vec![hit()]);
        assert_eq!(round.lasts(DRAWN).0, [blow], "{tick}");
    }
    // A hidden unit struck by one is not.
    round.practice.hidden = vec![true, false];
    round.apply(vec![hit()]);
    assert_eq!(round.lasts(DRAWN).0, [""; 0]);
}

/// A weapon that connects is heard, one turned aside or of a unit nobody
/// draws is not, and the shade's repeat of it is not heard beside it.
#[test]
fn a_swing_is_heard_as_it_connects() {
    let swing = |target| ArenaEvent::Hit {
        actor: ME,
        target,
        damage: 1,
        source: Source::AutoAttack,
        critical: false,
    };
    let nightblade = Class::from_id("nightblade").unwrap();
    let mut round = Round::new();
    round.practice = Practice::seated(&arena_map::colosseum(), vec![nightblade; 2]);
    round.lasts(0.03);
    round.apply(vec![swing(ENEMY)]);
    assert_eq!(
        round.lasts(0.03).0,
        [sound_of("swings.nightblade.hit")],
        "it connects"
    );
    // A link takes its share of the same blow: still one sound.
    round.apply(vec![swing(ENEMY), swing(ENEMY)]);
    assert_eq!(round.lasts(0.03).0.len(), 1);
    round.apply(vec![ArenaEvent::Parried {
        actor: ME,
        target: ENEMY,
        source: Source::AutoAttack,
    }]);
    assert!(round.lasts(0.03).0.is_empty(), "it is parried");
    round.practice.hidden = vec![false, true];
    round.apply(vec![swing(ENEMY)]);
    assert!(round.lasts(0.03).0.is_empty(), "nobody is shown there");
}

/// Every class has an interrupt but the Sunwarden and the Necromancer, whose
/// redesigned kits have none (ADR 0231), and all are known by one sound as
/// they are cast, whether or not they stop anything.
#[test]
fn every_interrupt_shares_a_sound_at_its_caster() {
    let interrupts: Vec<SpellId> = SpellId::all()
        .iter()
        .copied()
        .filter(|spell| spell.spell().interrupt_lockout_ticks() > 0)
        .collect();
    for class in Class::ALL.into_iter().filter(|class| class.on_roster()) {
        let of_class = |spell: &&SpellId| spell.spell().class == Some(class);
        let expected = usize::from(!["sunwarden", "necromancer"].contains(&class.id()));
        let found = interrupts.iter().filter(of_class).count();
        assert_eq!(found, expected, "{class:?}");
    }
    let shared = sound_of("interrupts.release");
    let cast = |spell: SpellId, hidden: bool| {
        let mut round = Round::new();
        round.lasts(0.03);
        round.practice.hidden = vec![false, hidden];
        round.apply(vec![ArenaEvent::CastCompleted {
            actor: ENEMY,
            spell,
            target: Some(ME),
        }]);
        let (heard, _) = round.lasts(0.03);
        heard.iter().filter(|&&sound| sound == shared).count()
    };
    for spell in interrupts {
        assert_eq!(cast(spell, false), 1, "{}", spell.key());
        assert_eq!(cast(spell, true), 0, "{} of a hidden unit", spell.key());
    }
    assert_eq!(cast(SpellId::named("hiltfall"), false), 0);
}

/// A blow a stance turns rings at the one who turned it, for both of them,
/// and the swing itself, which struck nobody, is not heard.
#[test]
fn a_parry_is_heard_by_both() {
    let gladiator = Class::from_id("gladiator").unwrap();
    let guard = SpellId::named("champions_guard");
    let parry = sound_of("parries.hit");
    let turned = |actor: usize, target: usize, guarded: bool, hidden: usize| {
        let mut round = Round::new();
        round.practice = Practice::seated(&arena_map::colosseum(), vec![gladiator; 2]);
        if guarded {
            let mut fighters = round.practice.arena.fighters().to_vec();
            let aura = Aura {
                spell: guard,
                effect: 0,
                caster: target,
                remaining_ticks: 90,
                amount: 0,
            };
            fighters[target].auras = Auras::from_list(&[aura]).unwrap();
            let layout = round.practice.arena.layout().clone();
            round.practice.arena = Arena::restore(layout, 0, fighters, None).unwrap();
        }
        round.lasts(0.03);
        round.practice.hidden = (0..2).map(|unit| unit == hidden).collect();
        round.apply(vec![ArenaEvent::Parried {
            actor,
            target,
            source: Source::AutoAttack,
        }]);
        round.lasts(DRAWN).0
    };
    const NOBODY: usize = 9;
    assert_eq!(turned(ME, ENEMY, true, NOBODY), [parry], "the attacker");
    assert_eq!(turned(ENEMY, ME, true, NOBODY), [parry], "the parrier");
    assert_eq!(turned(ENEMY, ME, true, ENEMY), [parry], "by one unseen");
    assert_eq!(turned(ME, ENEMY, true, ENEMY), [""; 0], "of one unseen");
    assert_eq!(
        turned(ME, ENEMY, false, NOBODY),
        [""; 0],
        "without a stance"
    );
    // The stance itself, as it is taken, is no parry.
    let mut round = Round::new();
    round.apply(vec![ArenaEvent::CastCompleted {
        actor: ENEMY,
        spell: guard,
        target: None,
    }]);
    assert!(!round.lasts(DRAWN).0.contains(&parry));
}

#[test]
fn a_weapons_cue_names_a_class_with_one() {
    for (class, wanted) in [
        ("necromancer", "has no weapon"),
        ("nobody", "no class's id"),
    ] {
        let key = format!("swings.{class}.hit");
        let errors = Sounds::parse(&own_cues(&[(&key, "twinfang-cut/hit-steel")])).unwrap_err();
        assert!(errors.join("\n").contains(wanted), "{errors:?}");
    }
}

#[test]
fn going_through_is_heard_at_both_ends() {
    let displaced = || ArenaEvent::Displaced {
        actor: ENEMY,
        target: ME,
        spell: SpellId::named("misplace"),
        kind: arena_sim::arena::Displacement::Teleport,
        from: arena_sim::arena::Position { x: 9_000, z: 0 },
        to: arena_sim::arena::Position { x: 0, z: 0 },
    };
    let both = [
        sound_of("spells.misplace.leave"),
        sound_of("spells.misplace.arrive"),
    ];
    let mut round = warded();
    round.apply(vec![displaced()]);
    assert_eq!(round.lasts(DRAWN).0, both);
    assert!(round.frame.moments.contains(&Moment::Passed {
        unit: ME,
        by: Some(ENEMY),
        spell: SpellId::named("misplace"),
        at: Vec3::new(9.0, 0.0, 0.0),
    }));
    // By a hidden caster: heard, from no one. On a hidden unit: not at all.
    let mut round = warded();
    round.practice.hidden = vec![false, true];
    round.apply(vec![displaced()]);
    assert_eq!(round.lasts(DRAWN).0, both);
    assert!(
        round
            .frame
            .moments
            .iter()
            .any(|moment| { matches!(moment, Moment::Passed { by: None, .. }) })
    );
    let mut round = warded();
    round.practice.hidden = vec![true, false];
    round.apply(vec![displaced()]);
    assert_eq!(round.lasts(DRAWN).0, [""; 0]);
}

/// A duel of two Soultakers by the rules themselves, heard with
/// [`lasting`]'s cues.
fn soultakers() -> Round {
    let mut round = Round::new();
    let class = Class::from_id("necromancer").unwrap();
    round.practice = Practice::seated(&arena_map::colosseum(), vec![class; 2]);
    round.mixer = Mixer::new(lasting());
    let mut fighters = round.practice.arena.fighters().to_vec();
    for (fighter, z) in fighters.iter_mut().zip([0, -8_000]) {
        fighter.position = arena_sim::arena::Position { x: 0, z };
    }
    let layout = arena_map::colosseum().layout;
    round.practice.arena = arena_sim::arena::Arena::restore(layout, 100, fighters, None).unwrap();
    round.ticks(&[], 2);
    round
}

impl Round {
    /// `commands` on the first of `ticks` ticks, each drawn and heard: what
    /// played, and how many ticks in.
    fn ticks(
        &mut self,
        commands: &[arena_sim::arena::ArenaCommand],
        ticks: u32,
    ) -> Vec<(u32, &'static str)> {
        let mut heard = Vec::new();
        for tick in 0..ticks {
            let events = (self.practice.arena).step(if tick == 0 { commands } else { &[] });
            self.apply(events);
            crate::spell_vfx::step_for_tests(&mut self.practice, &PLACES, DRAWN);
            listen(
                &mut self.practice,
                30.0,
                PLACES.into_iter().enumerate(),
                &mut self.frame,
            );
            self.walls.hear(&self.practice.arena, &mut self.frame);
            self.frame.dt = DRAWN;
            let commands = self.mixer.advance(lasting(), &self.frame);
            let played = names(commands.as_chunks::<COMMAND>().0);
            heard.extend(played.into_iter().map(|name| (tick, name)));
        }
        heard
    }
}

fn cast_on(actor: usize, spell: &str, target: Option<usize>) -> arena_sim::arena::ArenaCommand {
    arena_sim::arena::ArenaCommand::Cast {
        actor,
        spell: SpellId::named(spell),
        target,
    }
}

#[test]
fn a_swap_of_stance_sounds_as_the_one_it_takes() {
    for actor in [ME, ENEMY] {
        let mut round = soultakers();
        for key in ["aura_start", "stance_off", "aura_start"] {
            let heard = round.ticks(&[cast_on(actor, "coldstare", None)], 100);
            let heard: Vec<_> = heard.iter().map(|&(_, name)| name).collect();
            assert_eq!(heard, [sound_of(&format!("spells.coldstare.{key}"))]);
        }
    }
    let mut round = soultakers();
    round.practice.hidden = vec![false, true];
    for _ in 0..2 {
        let swap = [cast_on(ENEMY, "coldstare", None)];
        assert!(round.ticks(&swap, 100).is_empty(), "hidden");
    }
}

/// A mark's own blow is the last pulse of its aura to the rules; it is heard
/// once, also through a shield, and not when the mark was dispelled.
#[test]
fn a_mark_tolls_once_as_its_time_is_up() {
    let toll = sound_of("spells.knell.toll");
    let knell = SpellId::named("knell");
    let lasts = knell.spell().leaves()[0].aura_duration().unwrap();
    for shielded in [false, true] {
        let mut round = soultakers();
        let heard = round.ticks(&[cast_on(ME, "knell", Some(ENEMY))], lasts - 30);
        assert!(heard.is_empty(), "{heard:?}");
        let guard = [cast_on(ENEMY, "wall_of_flesh", Some(ENEMY))];
        let heard = round.ticks(if shielded { &guard } else { &[] }, 60);
        assert_eq!(heard.len(), 1, "{heard:?}");
        assert_eq!(heard[0].1, toll);
        assert!((28..=32).contains(&heard[0].0), "{heard:?}");
    }
    let pulse = |source| ArenaEvent::Hit {
        actor: ME,
        target: ENEMY,
        damage: 100,
        source,
        critical: false,
    };
    let mut round = soultakers();
    // Partly absorbed: both events, one toll.
    let part = ArenaEvent::Absorbed {
        actor: ME,
        target: ENEMY,
        shield_caster: ENEMY,
        shield: SpellId::named("wall_of_flesh"),
        amount: 10,
        source: Source::Periodic(knell),
    };
    round.apply(vec![part, pulse(Source::Periodic(knell))]);
    assert_eq!(round.lasts(DRAWN).0, [toll]);
    // An ordinary pulse is no toll.
    let soulwither = SpellId::named("soulwither");
    round.apply(vec![pulse(Source::Periodic(soulwither))]);
    assert!(round.lasts(DRAWN).0.is_empty());
}

/// Marrow Shard's burst is heard as the splinter lands on a unit with its
/// caster's Soulwither, once, and never without it.
#[test]
fn a_blow_is_heard_again_only_when_it_made_an_aura_hurt_once_more() {
    let burst = sound_of("spells.marrow_shard.echo");
    let shard = [cast_on(ME, "marrow_shard", Some(ENEMY))];
    let mut round = soultakers();
    assert!(round.ticks(&shard, 60).is_empty(), "no Soulwither");
    for hidden in [false, true] {
        let mut round = soultakers();
        let wither = [cast_on(ME, "soulwither", Some(ENEMY))];
        assert!(round.ticks(&wither, 60).is_empty());
        round.practice.hidden = vec![false, hidden];
        let heard = round.ticks(&shard, 60);
        if hidden {
            assert!(heard.is_empty(), "{heard:?}");
            continue;
        }
        assert_eq!(heard.len(), 1, "{heard:?}");
        // As it lands, not as it is thrown.
        assert!(heard[0].1 == burst && heard[0].0 > 3, "{heard:?}");
    }
    // By a caster who is not shown nothing flies: heard at once, from no one.
    let mut round = soultakers();
    round.practice.hidden = vec![false, true];
    let hit = |source| ArenaEvent::Hit {
        actor: ENEMY,
        target: ME,
        damage: 100,
        source,
        critical: false,
    };
    let (shard, wither) = ("marrow_shard", "soulwither");
    round.apply(vec![
        hit(Source::Spell(SpellId::named(shard))),
        hit(Source::Periodic(SpellId::named(wither))),
    ]);
    assert_eq!(round.lasts(DRAWN).0, [burst]);
}

#[test]
fn a_wall_is_heard_to_rise_and_to_break_or_crumble() {
    let sound = |key: &str| sound_of(&format!("spells.ossuary.{key}"));
    let wall = SpellId::named("ossuary");
    let rule = arena_sim::walls::rule_of(wall).unwrap();
    let raise = [arena_sim::arena::ArenaCommand::CastAt {
        actor: ME,
        spell: wall,
        point: arena_sim::arena::Position { x: 0, z: -4_000 },
    }];
    let all = rule.rise_ticks + rule.stand_ticks + rule.crumble_ticks + 10;
    // Left alone it crumbles; a hidden owner's wall is there for everyone.
    for hidden in [false, true] {
        let mut round = soultakers();
        round.practice.hidden = vec![hidden, false];
        let heard = round.ticks(&raise, all);
        let (ticks, names): (Vec<_>, Vec<_>) = heard.into_iter().unzip();
        assert_eq!(names, [sound("wall_rise"), sound("wall_crumble")]);
        assert_eq!(ticks[0], 0);
        assert!(ticks[1] >= rule.rise_ticks + rule.stand_ticks);
    }
    // Broken it sounds at once, and not again as it goes.
    let mut round = soultakers();
    round.ticks(&raise, rule.rise_ticks + 5);
    let mut fighters = round.practice.arena.fighters().to_vec();
    let tick = round.practice.arena.tick();
    let standing = fighters[ME].wall.as_mut().unwrap();
    standing.health = 0;
    standing.ends_at = tick + 1 + u64::from(rule.crumble_ticks);
    let layout = arena_map::colosseum().layout;
    round.practice.arena = arena_sim::arena::Arena::restore(layout, tick, fighters, None).unwrap();
    let names: Vec<_> = (round.ticks(&[], all).into_iter())
        .map(|(_, name)| name)
        .collect();
    assert_eq!(names, [sound("wall_break")]);
    // One that stood before the world was first heard did not rise now.
    let mut round = soultakers();
    round.ticks(&raise, rule.rise_ticks + 5);
    round.walls = Walls::default();
    assert!(round.ticks(&[], 5).is_empty());
}

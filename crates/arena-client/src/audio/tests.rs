use super::mixer::{COMMAND, PLACE, SILENCE, START, STOP};
use super::sounds::{EMBEDDED, Kind};
use super::*;
use arena_sim::arena::{ActiveCastState, ArenaEvent, InterruptReason, Source};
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
    assert!(errors[0].contains("\"spare\" is in no spell"), "{errors:?}");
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
}

impl Round {
    fn new() -> Self {
        let riftcaller = Class::from_id("riftcaller").unwrap();
        Self {
            practice: Practice::seated(&arena_map::colosseum(), vec![riftcaller; 2]),
            mixer: Mixer::new(sounds()),
            frame: frame(),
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
        },
    ]);
    crate::spell_vfx::step_for_tests(&mut round.practice, &PLACES, 0.001);
    let heard = names(&round.hear());
    assert!(heard.contains(&"fold-shut/hit-3"), "{heard:?}");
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

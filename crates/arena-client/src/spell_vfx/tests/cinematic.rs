//! The second generation's cinematic extensions: what a moment's start,
//! a blow's line and the new emitter kinds draw. Each test runs its own
//! emitters in Rift Bolt's moments, so none of them ships.
use super::*;

/// Rift Bolt's impact as shipped, which the tests' emitters join.
const IMPACT: &str = "impact = { emit = [\"rc-hit-flare\", \"rc-hit-sparks\", \"rc-hit-embers\"], duration_ms = 320 }";
/// Its flight's emitters.
const FLIGHT: &str = "projectile = { emit = [\"rc-bolt-core\", \"rc-bolt-tail\", \"rc-bolt-flame\", \"rc-bolt-sparks\"]";
/// Its hand flash's.
const FLASH: &str = "flash = [\"rc-slit\", \"rc-flash-sparks\"], flash_ms = 260 }\nprojectile = { emit = [\"rc-bolt-core\"";

/// The shipped file with `emitters` added, `impact` the names that join
/// Rift Bolt's impact for `ms`, with `more` of its fields.
fn text(emitters: &str, impact: &str, ms: u32, more: &str) -> String {
    assert_eq!(EMBEDDED.matches(IMPACT).count(), 1);
    let joined = format!(
        "impact = {{ emit = [\"rc-hit-flare\", \"rc-hit-sparks\", \"rc-hit-embers\", {impact}], duration_ms = {ms}{more} }}"
    );
    format!("{}\n{emitters}\n", EMBEDDED.replacen(IMPACT, &joined, 1))
}

/// A registry of `text`, and each emitter of `names`' number in it.
fn demo<const N: usize>(text: &str, names: [&str; N]) -> (Registry, [u16; N]) {
    let registry = Registry::parse(text, CombatData::embedded())
        .unwrap_or_else(|errors| panic!("{}", errors.join("\n")));
    let file: registry::File = toml::from_str(text).unwrap();
    let index = names.map(|name| file.emitters.keys().position(|key| key == name).unwrap() as u16);
    (registry, index)
}

/// Every problem `text` is refused for.
fn refused(text: &str) -> String {
    Registry::parse(text, CombatData::embedded())
        .expect_err("must be refused")
        .join("\n")
}

/// Two units in practice, the first's bolt having just struck the second.
fn struck() -> Practice {
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    let bolt = spell("riftcaller_rift_bolt");
    practice
        .vfx
        .blow(Some(0), 1, Of::Spell(bolt), seed(1, 0, 1, bolt));
    practice
}

/// One frame of `practice` drawn with `registry`, its units at `drawn`.
fn step(practice: &mut Practice, registry: &Registry, drawn: &mut Drawn, dt: f32) {
    let mut out = Geometry::default();
    build(practice, registry, drawn, view(), (dt, 1.0), &mut out);
}

#[test]
fn a_delayed_emitter_starts_that_long_after_its_moment() {
    let text = text(
        r#"
[emitters.t-late-burst]
kind = "particles"
sprite = "spark"
burst = 7
life = [2.0, 2.0]
size = [0.1]
delay_ms = 100

[emitters.t-late-stream]
kind = "particles"
sprite = "spark"
rate = 100
emit_ms = 50
life = [2.0, 2.0]
size = [0.1]
delay_ms = 200

[emitters.t-late-sprite]
kind = "sprite"
sprite = "glow"
life = [0.1, 0.1]
size = [1.0]
delay_ms = 100

[emitters.t-late-mesh]
kind = "mesh"
mesh = "ring"
sprite = "energy"
life = [0.1, 0.1]
size = [1.0]
delay_ms = 100
"#,
        r#""t-late-burst", "t-late-stream", "t-late-sprite", "t-late-mesh""#,
        600,
        "",
    );
    let (registry, [burst, stream, sprite, mesh]) = demo(
        &text,
        [
            "t-late-burst",
            "t-late-stream",
            "t-late-sprite",
            "t-late-mesh",
        ],
    );
    let mut practice = struck();
    let mut drawn = drawn();
    let born = |practice: &Practice, index: u16| {
        practice
            .vfx
            .fx
            .particles()
            .filter(|p| p.emitter() == index)
            .count()
    };
    for i in 1..=50 {
        step(&mut practice, &registry, &mut drawn, 0.01);
        // Frame i ends at i × 10 ms; mind the sums' rounding at each edge.
        let (bursts, streams) = (born(&practice, burst), born(&practice, stream));
        let shown = practice.vfx.fx.queued(sprite).len();
        assert_eq!(shown, practice.vfx.fx.queued(mesh).len(), "{i}");
        match i {
            ..=9 => assert_eq!((bursts, shown), (0, 0), "{i}"),
            12..=18 => assert_eq!((bursts, shown), (7, 1), "{i}"),
            22.. => assert_eq!((bursts, shown), (7, 0), "{i}"),
            _ => {}
        }
        match i {
            ..=20 => assert_eq!(streams, 0, "{i}"),
            27.. => assert!((4..=5).contains(&streams), "{i}: {streams}"),
            _ => {}
        }
    }
}

#[test]
fn a_delay_or_a_pin_needs_a_moment_with_a_start() {
    let late = "\n[emitters.t-late]\nkind = \"sprite\"\nsprite = \"glow\"\nsize = [1.0]\ndelay_ms = 100\npin = true\n";
    // A flight, a cast's glow, an aura and a ground area last with none.
    let flight = EMBEDDED.replacen(
        FLIGHT,
        &FLIGHT.replace("\"rc-bolt-core\"", "\"t-late\", \"rc-bolt-core\""),
        1,
    );
    let errors = refused(&format!("{flight}{late}"));
    assert!(
        errors.contains("projectile.emit` `t-late`: `delay_ms`"),
        "{errors}"
    );
    assert!(
        errors.contains("projectile.emit` `t-late`: `pin`"),
        "{errors}"
    );
    // A hand flash takes both.
    assert_eq!(EMBEDDED.matches(FLASH).count(), 1);
    let flash = EMBEDDED.replacen(
        FLASH,
        &FLASH.replacen("\"rc-slit\"", "\"t-late\", \"rc-slit\"", 1),
        1,
    );
    demo(&format!("{flash}{late}"), ["t-late"]);
    // A delay past its moment would never draw; following and staying do
    // not go together.
    let errors = refused(&text(late, "\"t-late\"", 90, ""));
    assert!(errors.contains("never draw"), "{errors}");
    let errors = refused(&text(
        &format!("{late}space = \"local\"\n"),
        "\"t-late\"",
        300,
        "",
    ));
    assert!(
        errors.contains("`pin`") && errors.contains("local"),
        "{errors}"
    );
}

/// A sprite at the strike's origin, and one at each end of its line.
const MARKS: &str = r#"
[emitters.t-mark]
kind = "sprite"
sprite = "glow"
life = [2.0, 2.0]
size = [1.0]

[emitters.t-pinned]
kind = "sprite"
sprite = "glow"
at = "feet"
life = [2.0, 2.0]
size = [1.0]
pin = true

[emitters.t-pinned-motes]
kind = "particles"
sprite = "mote"
at = "feet"
rate = 50
emit_ms = 1500
life = [0.1, 0.1]
size = [0.1]
pin = true
"#;

#[test]
fn a_blow_knows_where_it_came_from_and_keeps_that_line() {
    let text = text(MARKS, r#""t-mark", "t-pinned", "t-pinned-motes""#, 1500, "");
    let (registry, [mark, _, _]) = demo(&text, ["t-mark", "t-pinned", "t-pinned-motes"]);
    let mut practice = struck();
    let mut units = drawn();
    step(&mut practice, &registry, &mut units, 0.01);
    let [right, up, forward] = registry.body.hand;
    let hand = Vec3::new(right, up, -forward);
    let chest = Vec3::new(0.0, registry.body.chest, -6.0);
    let (_, away, path) = practice.vfx.fx.queued(mark)[0];
    assert!(path.0.abs_diff_eq(hand, 1e-4), "{path:?}");
    assert!(path.1.abs_diff_eq(chest, 1e-4), "{path:?}");
    // Away from the caster, level: behind the struck unit.
    assert_eq!(away.y, 0.0);
    assert!(away.z < -0.99 && away.is_normalized(), "{away}");
    // The caster walks off, then hides: the line stays the strike's.
    for hide in [false, true] {
        let mut units = drawn();
        units.0[0] = (!hide).then(|| GlobalTransform::from_xyz(9.0, 0.0, 9.0));
        step(&mut practice, &registry, &mut units, 0.01);
        assert_eq!(practice.vfx.fx.queued(mark)[0].2, path);
        assert_eq!(practice.vfx.fx.queued(mark)[0].1, away);
    }
}

#[test]
fn a_pulse_or_a_hidden_casters_blow_gives_no_line_away() {
    let text = text(MARKS, r#""t-mark", "t-pinned", "t-pinned-motes""#, 1500, "");
    let (registry, [mark, _, _]) = demo(&text, ["t-mark", "t-pinned", "t-pinned-motes"]);
    let bolt = spell("riftcaller_rift_bolt");
    // As today: the struck unit's own facing, and a line of no length at
    // its chest.
    let unmarked = |practice: &mut Practice, units: &mut Drawn| {
        step(practice, &registry, units, 0.01);
        let (at, forward, path) = practice.vfx.fx.queued(mark)[0];
        assert!(at.abs_diff_eq(Vec3::new(0.0, registry.body.chest, -6.0), 1e-4));
        assert!(forward.abs_diff_eq(Vec3::Z, 1e-4), "{forward}");
        assert_eq!(path.0, path.1);
    };
    // A pulse over time.
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    practice.vfx.impact(1, Of::Spell(bolt), 0.5, 7);
    unmarked(&mut practice, &mut drawn());
    // A caster gone into hiding before the blow is first drawn.
    let mut practice = struck();
    let mut units = drawn();
    units.0[0] = None;
    unmarked(&mut practice, &mut units);
    // And once drawn without one, its caster shown later adds none.
    unmarked(&mut practice, &mut drawn());
    // The events of a hidden caster's blow name no caster at all.
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    practice.hidden = vec![false, true];
    apply(&mut practice, vec![hit(1, 0, Source::Spell(bolt))]);
    assert_eq!(practice.vfx.impacts.len(), 1);
    assert_eq!(practice.vfx.impacts[0].actor, None);
}

#[test]
fn a_pinned_emitter_stays_where_its_moment_began() {
    let text = text(MARKS, r#""t-mark", "t-pinned", "t-pinned-motes""#, 1500, "");
    let (registry, [mark, pinned, motes]) = demo(&text, ["t-mark", "t-pinned", "t-pinned-motes"]);
    let mut practice = struck();
    for i in 0..60 {
        let mut units = drawn();
        let x = i as f32 * 0.1;
        units.0[1] = Some(GlobalTransform::from_xyz(x, 0.0, -6.0));
        step(&mut practice, &registry, &mut units, 0.016);
        let fx = &practice.vfx.fx;
        assert!((fx.queued(mark)[0].0.x - x).abs() < 1e-4);
        assert!(
            fx.queued(pinned)[0]
                .0
                .abs_diff_eq(Vec3::new(0.0, 0.0, -6.0), 1e-4)
        );
        assert!(
            fx.particles()
                .filter(|p| p.emitter() == motes)
                .all(|p| p.position().x.abs() < 1e-4)
        );
    }
    assert!(practice.vfx.fx.particles().any(|p| p.emitter() == motes));
    // Its unit slipping into hiding still ends it (ADR 0112).
    let mut units = drawn();
    units.0[1] = None;
    step(&mut practice, &registry, &mut units, 0.016);
    assert!(practice.vfx.fx.queued(pinned).is_empty());
    assert_eq!(practice.vfx.fx.particle_count(), 0);
}

/// The shipped file with two sheets named in `[fx_assets]`.
fn with_sheets(text: &str, sheets: &str) -> String {
    // Once the shipped file names sheets of its own, these replace them.
    let start = text.find("[fx_assets]").unwrap();
    let end = start + text[start..].find("\n\n").unwrap();
    let assets: String = text[start..end]
        .lines()
        .filter(|line| !line.starts_with("sheet"))
        .map(|line| format!("{line}\n"))
        .collect();
    format!("{}{assets}{sheets}{}", &text[..start], &text[end..])
}

const SHEETS: &str = "sheets = \"vfx/sheets.png\"\nsheet_size = 2048\nsheet_layers = [{ name = \"t-fire\", grid = 4 }, { name = \"t-smoke\", grid = 8 }]\n";

#[test]
fn an_emitter_may_play_a_flipbook_sheet() {
    let emitters = r#"
[emitters.t-puff]
kind = "sprite"
sprite = "t-smoke"
blend = "alpha"
size = [1.0]
life = [1.0, 1.0]
"#;
    let whole = with_sheets(&text(emitters, "\"t-puff\"", 600, ""), SHEETS);
    let (registry, [puff]) = demo(&whole, ["t-puff"]);
    let emitter = &registry.emitters()[usize::from(puff)];
    assert_eq!((emitter.layer, emitter.grid, emitter.frames), (1, 8, 1));
    // Every painted layer's emitter keeps its layer.
    for (id, e) in &toml::from_str::<registry::File>(&whole).unwrap().emitters {
        let (_, [index]) = demo(&whole, [id.as_str()]);
        let resolved = &registry.emitters()[usize::from(index)];
        if id != "t-puff" && resolved.grid == 0 {
            let layers = &registry.fx_assets().unwrap().layers;
            assert_eq!(layers[usize::from(resolved.layer)], e.sprite, "{id}");
        }
    }
}

#[test]
fn bad_sheets_are_refused_naming_each_problem() {
    let emitters = r#"
[emitters.t-puff]
kind = "sprite"
sprite = "t-smoke"
size = [1.0]
"#;
    let base = text(emitters, "\"t-puff\"", 600, "");
    for (from, to, problem) in [
        ("grid = 8", "grid = 5", "`grid` 5 must be 4 or 8"),
        ("2048", "1000", "`fx_assets.sheet_size` 1000"),
        ("\"t-fire\"", "\"glow\"", "`glow` is already the name"),
        ("\"t-fire\"", "\"t-smoke\"", "`t-smoke` is already the name"),
        ("vfx/sheets.png", "../sheets.png", "fx_assets.sheets"),
        ("sheets = \"vfx/sheets.png\"\n", "", "come together"),
        ("\"t-smoke\"", "\"t-steam\"", "nor a sheet"),
    ] {
        assert!(SHEETS.contains(from), "{from}");
        let errors = refused(&with_sheets(&base, &SHEETS.replacen(from, to, 1)));
        assert!(errors.contains(problem), "{problem}: {errors}");
    }
    // A sheet has its own cells.
    let errors = refused(&with_sheets(&format!("{base}frames = 4\n"), SHEETS));
    assert!(errors.contains("has its own cells"), "{errors}");
}

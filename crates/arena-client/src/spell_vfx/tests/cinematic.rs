//! The second generation's cinematic extensions: what a moment's start,
//! a blow's line and the new emitter kinds draw. Each test runs its own
//! emitters in Rift Bolt's moments, so none of them ships.
use super::*;

/// A look of the tests' own for Rift Bolt, so retuning the shipped one
/// breaks none of them.
const LOOK: &str = r#"[fx.rift-bolt]
role = "damage"
tint = { core = "gold-6", glow = "ember-4", accent = "gold-4" }
clip = "cast"
cast = { emit = ["t-own"], flash = ["t-own"], flash_ms = 260 }
projectile = { emit = ["t-own"], speed = 34.0, max_flight_ms = 360, arc = 0.1 }
impact = { emit = ["t-own"], duration_ms = 320 }
"#;
const OWN: &str =
    "\n[emitters.t-own]\nkind = \"particles\"\nsprite = \"spark\"\nburst = 1\nsize = [0.1]\n";
/// Its moments' lists, which the tests' emitters join.
const IMPACT: &str = "impact = { emit = [\"t-own\"], duration_ms = 320 }";
const FLIGHT: &str = "projectile = { emit = [";
/// The same in the whole file, where other looks have flights too.
const OWN_FLIGHT: &str = "projectile = { emit = [\"t-own\"";
const FLASH: &str = "flash = [";

/// The shipped file with [`LOOK`] for Rift Bolt, less the emitters only
/// the shipped one ran.
fn base() -> &'static str {
    static BASE: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        let start = EMBEDDED.find("[fx.rift-bolt]\n").unwrap();
        let end = start + EMBEDDED[start..].find("\n\n").unwrap() + 1;
        let whole = format!("{}{LOOK}{}{OWN}", &EMBEDDED[..start], &EMBEDDED[end..]);
        let Err(errors) = Registry::parse(&whole, CombatData::embedded()) else {
            return whole;
        };
        let file: registry::File = toml::from_str(&whole).unwrap();
        let mut text = whole;
        for id in file.emitters.keys() {
            let dead = format!("`emitters.{id}` is run by no look");
            if errors.iter().any(|error| error.contains(&dead)) {
                let start = text.find(&format!("[emitters.{id}]\n")).unwrap();
                let end = text[start..]
                    .find("\n\n")
                    .map_or(text.len(), |length| start + length + 1);
                text.replace_range(start..end, "");
            }
        }
        text
    });
    &BASE
}

/// [`base`] with `emitters` added, `impact` the names that join its
/// impact for `ms`, with `more` of its fields.
fn text(emitters: &str, impact: &str, ms: u32, more: &str) -> String {
    let joined = format!("impact = {{ emit = [\"t-own\", {impact}], duration_ms = {ms}{more} }}");
    format!("{}\n{emitters}\n", with(IMPACT, &joined))
}

/// [`base`] with `part` of [`LOOK`] replaced.
fn with(part: &str, by: &str) -> String {
    assert_eq!(LOOK.matches(part).count(), 1);
    base().replacen(LOOK, &LOOK.replacen(part, by, 1), 1)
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
sprite = "ribbon-energy"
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
    let flight = with(FLIGHT, "projectile = { emit = [\"t-late\", ");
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
    let flash = with(FLASH, "flash = [\"t-late\", ");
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
    let start = text.find("\n[fx_assets]\n").unwrap() + 1;
    let end = start + text[start..].find("\n\n").unwrap();
    // They come last in the table.
    let own = text[start..end].find("sheets = ").unwrap();
    format!("{}{sheets}{}", &text[..start + own], &text[end..])
}

const SHEETS: &str = "sheets = \"vfx/sheets.png\"\nsheet_size = 2048\nsheet_layers = [{ name = \"fire-burst\", grid = 4 }, { name = \"fire-lick\", grid = 8 }, { name = \"smoke-puff\", grid = 4 }, { name = \"dust-roll\", grid = 4 }, { name = \"shatter\", grid = 4 }, { name = \"fog-well\", grid = 4 }, { name = \"fog-curl\", grid = 4 }, { name = \"fume\", grid = 4 }, { name = \"ink-billow\", grid = 4 }, { name = \"coal-billow\", grid = 4 }, { name = \"thunderhead\", grid = 4 }, { name = \"signs\", grid = 4 }]\n";

#[test]
fn an_emitter_may_play_a_flipbook_sheet() {
    let emitters = r#"
[emitters.t-puff]
kind = "sprite"
sprite = "fire-lick"
blend = "alpha"
size = [1.0]
life = [1.0, 1.0]
"#;
    let whole = with_sheets(&text(emitters, "\"t-puff\"", 600, ""), SHEETS);
    let (registry, [puff]) = demo(&whole, ["t-puff"]);
    let emitter = &registry.emitters()[usize::from(puff)];
    assert_eq!((emitter.layer, emitter.grid, emitter.frames), (1, 8, 1));
    // Every painted layer's emitter keeps its layer.
    let file: registry::File = toml::from_str(&whole).unwrap();
    assert_eq!(file.emitters.len(), registry.emitters().len());
    // In the file's order, as `demo` numbers them; read once, not per emitter.
    for ((id, e), resolved) in file.emitters.iter().zip(registry.emitters()) {
        if !e.sprite.is_empty() && resolved.grid == 0 {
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
sprite = "fire-lick"
size = [1.0]
"#;
    let base = text(emitters, "\"t-puff\"", 600, "");
    for (from, to, problem) in [
        ("grid = 8", "grid = 5", "`grid` 5 must be 4 or 8"),
        ("2048", "1000", "`fx_assets.sheet_size` 1000"),
        ("\"fire-burst\"", "\"glow\"", "`glow` is already the name"),
        (
            "\"fire-burst\"",
            "\"fire-lick\"",
            "`fire-lick` is already the name",
        ),
        ("vfx/sheets.png", "../sheets.png", "fx_assets.sheets"),
        ("sheets = \"vfx/sheets.png\"\n", "", "come together"),
        ("\"fire-lick\"", "\"t-steam\"", "nor a sheet"),
    ] {
        assert!(SHEETS.contains(from), "{from}");
        let errors = refused(&with_sheets(&base, &SHEETS.replacen(from, to, 1)));
        assert!(errors.contains(problem), "{problem}: {errors}");
    }
    // A sheet has its own cells.
    let errors = refused(&with_sheets(&format!("{base}frames = 4\n"), SHEETS));
    assert!(errors.contains("has its own cells"), "{errors}");
}

/// The points down the middle of the one ribbon in `out`, head first, and
/// its width at each.
fn strip(out: &fx::FxGeometry) -> Vec<(Vec3, f32)> {
    out.positions
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let (a, b) = (Vec3::from(pair[0]), Vec3::from(pair[1]));
            (a.midpoint(b), a.distance(b))
        })
        .collect()
}

/// What `list` of `registry` draws for one lasting or one-off moment at
/// `ctx`, `age` seconds in.
fn drawn_once(registry: &Registry, list: &[u16], ctx: &Ctx, age: f32, run: Run) -> fx::FxGeometry {
    let mut fx = Fx::new(64, 8, 8);
    fx.run(registry, list, ctx, (age - 0.01, age), run);
    let mut out = fx::FxGeometry::default();
    let view = fx::View {
        eye: Vec3::new(8.0, 5.0, 0.0),
        right: Vec3::NEG_Z,
        up: Vec3::Y,
        ground: Default::default(),
    };
    fx.write(registry, &fx::Shapes::default(), &view, age, &mut out);
    out
}

const RIBBONS: &str = r#"
[emitters.t-strand]
kind = "ribbon"
sprite = "streak"
length = 2.0
size = [0.0, 0.4, 0.2, 0.0]
tail_dissolve = 1.0
uv_metres = 0.5

[emitters.t-whole]
kind = "ribbon"
sprite = "streak"
size = [0.3]
wobble = 0.5

[emitters.t-sweep]
kind = "ribbon"
sprite = "streak"
at = "chest"
arc = 180.0
radius = 2.0
size = [0.3]
life = [1.0, 1.0]
"#;

#[test]
fn a_ribbon_follows_its_flights_arc_back_from_the_head() {
    let text = text(RIBBONS, r#""t-strand", "t-whole", "t-sweep""#, 600, "");
    let (registry, [strand, whole, _]) = demo(&text, ["t-strand", "t-whole", "t-sweep"]);
    let flight = fx::Flight {
        from: Vec3::new(0.0, 1.0, 4.0),
        to: Vec3::new(0.0, 1.0, -4.0),
        arc: 1.5,
        sweep: 0.0,
        at: 0.5,
    };
    let mut ctx = Ctx::at(flight.point(0.5), [Vec3::ONE; 3], 3);
    ctx.path = (flight.from, ctx.origin);
    ctx.flight = Some(flight);
    let points = strip(&drawn_once(&registry, &[strand], &ctx, 0.1, Run::Lasting));
    assert!(points.len() > 24, "at least 24 segments");
    // From the head, at the top of the arc, 2 m back, each point on it.
    assert!(points[0].0.abs_diff_eq(Vec3::new(0.0, 2.5, 0.0), 1e-3));
    for (point, _) in &points {
        let t = (4.0 - point.z) / 8.0;
        assert!(point.abs_diff_eq(flight.point(t), 1e-3), "{point}");
    }
    let long: f32 = points.windows(2).map(|p| p[0].0.distance(p[1].0)).sum();
    assert!((1.8..2.2).contains(&long), "{long}");
    // Pointed at both ends, widest between.
    let widest = points.iter().map(|p| p.1).fold(0.0, f32::max);
    assert!(points[0].1 < 1e-4 && points[points.len() - 1].1 < 1e-4 && widest > 0.35);
    // Without a length, the whole way back to the caster; its wander is
    // none at the head and at most its metres at the tail.
    let points = strip(&drawn_once(&registry, &[whole], &ctx, 0.1, Run::Lasting));
    assert!(points[0].0.abs_diff_eq(flight.point(0.5), 1e-3));
    let tail = points[points.len() - 1].0;
    let strayed = tail.distance(flight.from);
    assert!(strayed > 0.0 && strayed < 0.75, "{strayed}");
}

#[test]
fn a_ribbon_lies_along_a_blows_line_and_draws_nothing_without_one() {
    let text = text(RIBBONS, r#""t-strand", "t-whole", "t-sweep""#, 600, "");
    let (registry, [_, whole, _]) = demo(&text, ["t-strand", "t-whole", "t-sweep"]);
    let mut ctx = Ctx::at(Vec3::Y, [Vec3::ONE; 3], 3);
    assert!(drawn_once(&registry, &[whole], &ctx, 0.1, Run::Once).is_empty());
    ctx.strike_from(Vec3::new(0.0, 1.3, 6.0), Vec3::new(0.0, 1.2, 0.0));
    let points = strip(&drawn_once(&registry, &[whole], &ctx, 0.1, Run::Once));
    // The head at the struck chest, the tail at the caster's hand.
    assert!(points[0].0.abs_diff_eq(Vec3::new(0.0, 1.2, 0.0), 1e-3));
    assert!((points[points.len() - 1].0.z - 6.0).abs() < 0.1);
}

#[test]
fn a_swept_ribbon_leads_with_its_head_and_its_tail_catches_up() {
    let text = text(RIBBONS, r#""t-strand", "t-whole", "t-sweep""#, 600, "");
    let (registry, [_, _, sweep]) = demo(&text, ["t-strand", "t-whole", "t-sweep"]);
    let ctx = Ctx::on(
        0,
        &GlobalTransform::IDENTITY,
        (At::Feet, Vec3::ZERO),
        &registry.body,
        [Vec3::ONE; 3],
        3,
    );
    // Where its ends are: 90° to the right of forward to 90° to the left.
    let ends = |age: f32| {
        let points = strip(&drawn_once(&registry, &[sweep], &ctx, age, Run::Once));
        for (point, _) in &points {
            let flat = Vec2::new(point.x, point.z);
            assert!((flat.length() - 2.0).abs() < 0.05, "{point}");
            assert!((point.y - registry.body.chest).abs() < 0.05);
        }
        let angle = |p: Vec3| p.x.atan2(-p.z).to_degrees();
        (angle(points[0].0), angle(points[points.len() - 1].0))
    };
    let (head, tail) = ends(0.3);
    assert!(
        (head - 0.0).abs() < 2.0 && (tail - 90.0).abs() < 2.0,
        "{head} {tail}"
    );
    let (head, tail) = ends(0.8);
    assert!(
        (head + 90.0).abs() < 2.0 && (-60.0..0.0).contains(&tail),
        "{head} {tail}"
    );
}

#[test]
fn an_instant_cast_may_name_only_its_flash_but_not_nothing() {
    // The shipped Moonless Hour, an instant.
    let moments = registry().look(spell("moonless_hour")).fx.clone().unwrap();
    assert!(moments.cast.is_empty() && !moments.flash.is_empty());
    // Rift Bolt takes time to cast, and must show it.
    let cast = "cast = { emit = [\"t-own\"], flash = [\"t-own\"], flash_ms = 260 }";
    let errors = refused(&with(
        cast,
        "cast = { flash = [\"t-own\"], flash_ms = 260 }",
    ));
    assert!(errors.contains("needs `emit`"), "{errors}");
    let errors = refused(&with(cast, "cast = { flash_ms = 260 }"));
    assert!(errors.contains("cast.emit"), "{errors}");
}

#[test]
fn a_ribbon_is_refused_where_it_has_no_line() {
    let strand = "\n[emitters.t-strand]\nkind = \"ribbon\"\nsprite = \"streak\"\nsize = [0.2]\n";
    let flash = with(FLASH, "flash = [\"t-strand\", ");
    let errors = refused(&format!("{flash}{strand}"));
    assert!(errors.contains("lies along its moment's line"), "{errors}");
    // With an arc it goes round its point, and may.
    demo(
        &format!("{flash}{strand}arc = 120.0\nradius = 1.5\n"),
        ["t-strand"],
    );
    for (more, problem) in [
        ("arc = 120.0\n", "needs a `radius`"),
        ("at = \"feet\"\n", "`at` places only one with an `arc`"),
        ("mesh = \"ring\"\n", "names a `mesh`"),
        ("tail_dissolve = 2.0\n", "tail_dissolve` 2"),
        ("wash = 0.5\n", "needs `blend"),
        ("facet = 0.5\n", "`facet` lights the faces of a mesh"),
        ("crumble = true\n", "`crumble` breaks a mesh"),
    ] {
        let errors = refused(&text(&format!("{strand}{more}"), "\"t-strand\"", 600, ""));
        assert!(errors.contains(problem), "{problem}: {errors}");
    }
    let sprite =
        "\n[emitters.t-sprite]\nkind = \"sprite\"\nsprite = \"glow\"\nsize = [0.2]\nwobble = 0.1\n";
    let errors = refused(&text(sprite, "\"t-sprite\"", 600, ""));
    assert!(
        errors.contains("only `kind = \"ribbon\"` takes `wobble`"),
        "{errors}"
    );
}

#[test]
fn what_covers_is_drawn_back_to_front_before_what_only_adds() {
    let sprite = |id: &str, depth: f32, more: &str| {
        format!(
            "\n[emitters.{id}]\nkind = \"sprite\"\nsprite = \"glow\"\nsize = [1.0]\noffset = [0.0, 0.0, {depth}]\n{more}\n"
        )
    };
    let emitters = [
        sprite("t-near-add", 4.0, ""),
        sprite("t-near-cover", 3.0, "cover = 0.5"),
        sprite("t-mid-smoke", 2.0, "blend = \"alpha\""),
        sprite("t-far-cover", 1.0, "cover = 1.0"),
        sprite("t-far-add", 0.0, ""),
        sprite("t-floor-glow", 5.0, "align = \"ground\""),
        sprite(
            "t-floor-soot",
            6.0,
            "align = \"ground\"\nblend = \"alpha\"\nwash = 0.25",
        ),
    ]
    .concat();
    let names = [
        "t-near-add",
        "t-near-cover",
        "t-mid-smoke",
        "t-far-cover",
        "t-far-add",
        "t-floor-glow",
        "t-floor-soot",
    ];
    let listed = names.map(|name| format!("\"{name}\"")).join(", ");
    let (registry, list) = demo(&text(&emitters, &listed, 600, ""), names);
    // Forward is toward the camera, so a larger offset is nearer.
    let mut ctx = Ctx::at(Vec3::Y, [Vec3::ONE; 3], 3);
    ctx.forward = Vec3::Z;
    let mut fx = Fx::new(64, 16, 8);
    fx.run(&registry, &list, &ctx, (0.0, 0.1), Run::Once);
    let mut out = fx::FxGeometry::default();
    let view = fx::View {
        eye: Vec3::new(0.0, 1.0, 20.0),
        right: Vec3::X,
        up: Vec3::Y,
        ground: Default::default(),
    };
    fx.write(&registry, &fx::Shapes::default(), &view, 0.1, &mut out);
    let order: Vec<(f32, f32)> = out
        .positions
        .as_chunks::<4>()
        .0
        .iter()
        .zip(out.params.as_chunks::<4>().0)
        .map(|(quad, params)| {
            let z = quad.iter().map(|p| p[2]).sum::<f32>() / 4.0;
            (z.round(), params[0][3])
        })
        .collect();
    // The floor first, soot under glow; then what covers, farthest first;
    // then what only adds. Each says how much it covers, the soot how much
    // light it takes.
    assert_eq!(
        order,
        [
            (6.0, 2.25),
            (5.0, 0.0),
            (1.0, 1.0),
            (2.0, 2.0),
            (3.0, 0.5),
            (4.0, 0.0),
            (0.0, 0.0),
        ]
    );
    // Paint covers in full already, and no element covers more than that.
    for (more, problem) in [
        ("cover = 0.5\nblend = \"alpha\"", "covers in full already"),
        ("cover = 1.5", "cover` 1.5"),
    ] {
        let bad = text(&sprite("t-bad", 0.0, more), "\"t-bad\"", 600, "");
        let errors = refused(&bad);
        assert!(errors.contains(problem), "{errors}");
    }
}

#[test]
fn a_scar_lies_on_the_floor_under_its_blows_line() {
    let scar = "\n[emitters.t-scar]\nkind = \"sprite\"\nsprite = \"streak\"\nblend = \"alpha\"\nalign = \"path\"\nsize = [0.8]\nuv_metres = 2.0\nlife = [4.0, 4.0]\n";
    let whole = text(scar, "\"t-scar\"", 4500, "");
    let (registry, [index]) = demo(&whole, ["t-scar"]);
    let mut ctx = Ctx::at(Vec3::Y, [Vec3::ONE; 3], 3);
    assert!(drawn_once(&registry, &[index], &ctx, 0.1, Run::Once).is_empty());
    // From a hand at 1.3 m to a chest 6 m off, in the air.
    ctx.strike_from(Vec3::new(1.0, 1.3, 6.0), Vec3::new(1.0, 2.8, 0.0));
    let out = drawn_once(&registry, &[index], &ctx, 3.9, Run::Once);
    assert_eq!(out.positions.len(), 4);
    let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for p in &out.positions {
        lo = lo.min(Vec3::from(*p));
        hi = hi.max(Vec3::from(*p));
    }
    assert!(
        (0.0..0.1).contains(&lo.y) && lo.y == hi.y,
        "flat on the floor"
    );
    assert!((lo.x - 0.6).abs() < 1e-3 && (hi.x - 1.4).abs() < 1e-3);
    assert!(lo.z.abs() < 1e-3 && (hi.z - 6.0).abs() < 1e-3);
    // Two metres a tile along it, the start of the sprite at the caster.
    for (p, uv) in out.positions.iter().zip(&out.uvs) {
        assert!((uv[0] - (6.0 - p[2]) / 2.0).abs() < 1e-3, "{p:?} {uv:?}");
    }
    // Only a sprite lies so, and only where there is a line.
    let errors = refused(&whole.replace(
        "\"streak\"\nblend = \"alpha\"\nalign = \"path\"",
        "\"streak\"\nat = \"feet\"\nblend = \"alpha\"\nalign = \"path\"",
    ));
    assert!(errors.contains("lays a sprite along"), "{errors}");
}

#[test]
fn a_mark_left_behind_lies_on_the_floor_though_its_unit_was_in_the_air() {
    let mark = |pin: bool| {
        format!(
            "\n[emitters.t-mark]\nkind = \"sprite\"\nsprite = \"scorch-round\"\nalign = \"ground\"\nat = \"feet\"\npin = {pin}\nsize = [1.0]\n"
        )
    };
    for pin in [true, false] {
        let (registry, [index]) = demo(&text(&mark(pin), "\"t-mark\"", 900, ""), ["t-mark"]);
        let mut ctx = Ctx::on(
            0,
            &GlobalTransform::from_xyz(0.0, 1.4, 0.0),
            (At::Chest, Vec3::ZERO),
            &registry.body,
            [Vec3::ONE; 3],
            3,
        );
        ctx.pin = Some(ctx.place());
        let out = drawn_once(&registry, &[index], &ctx, 0.1, Run::Once);
        assert_eq!(out.positions[0][1] < 0.1, pin);
    }
}

#[test]
fn a_long_mark_neither_starves_new_impacts_nor_is_cut_short_by_them() {
    let cap = registry().limits.impacts;
    let of = single_target(|look| look.parts.impact.is_some() && look.parts.projectile.is_none());
    let life = registry().look(of).parts.impact.unwrap().duration_ms as f32 / 1000.0;
    let mut practice = Practice::new(&arena_map::colosseum(), 1);
    apply(&mut practice, vec![hit(0, 1, Source::Spell(of))]);
    let Some(first) = practice.vfx.impacts.first().cloned() else {
        // It flies first: give it one to copy.
        panic!("{of:?} strikes at once");
    };
    let room = practice.vfx.impacts.capacity();
    assert!(room >= cap);
    let aged = |share: f32, seed: u32| Impact {
        age: life * share,
        seed,
        ..first
    };
    let mut list = Vec::with_capacity(cap);
    // The oldest is barely begun (a long mark); one further on is nearly
    // through.
    for i in 0..cap {
        push_impact(
            &mut list,
            cap,
            aged(if i == 5 { 0.9 } else { 0.1 }, i as u32),
        );
    }
    push_impact(&mut list, cap, aged(0.0, 900));
    assert_eq!(list.len(), cap);
    assert!(list.iter().all(|impact| impact.seed != 5));
    assert!(list.iter().any(|impact| impact.seed == 0));
    // With nothing to choose between them, the oldest goes; the new one is
    // always let in.
    push_impact(&mut list, cap, aged(0.0, 901));
    assert!(list.iter().all(|impact| impact.seed != 0));
    assert_eq!(list.last().unwrap().seed, 901);
    assert_eq!(list.capacity(), cap);
}

#[test]
fn a_light_shines_by_its_curves_and_the_brightest_win_the_pool() {
    let light = "\n[emitters.t-light]\nkind = \"light\"\nsize = [6.0, 4.0]\nbrightness = [2.0, 0.0]\ncolor = [\"glow\"]\nlife = [1.0, 1.0]\ndelay_ms = 100\n";
    let (registry, [index]) = demo(&text(light, "\"t-light\"", 1200, ""), ["t-light"]);
    let mut ctx = Ctx::at(Vec3::Y, [Vec3::ONE, Vec3::new(4.0, 2.0, 0.0), Vec3::ONE], 3);
    let mut fx = Fx::new(64, 8, 8);
    fx.run(&registry, &[index], &ctx, (0.0, 0.05), Run::Once);
    assert!(fx.lights().is_empty(), "not yet");
    fx.run(&registry, &[index], &ctx, (0.5, 0.6), Run::Once);
    let [glow] = fx.lights() else { panic!() };
    assert_eq!(glow.at, Vec3::Y);
    assert!((glow.intensity - 1.0).abs() < 1e-3 && (glow.range - 5.0).abs() < 1e-3);
    // Its colour is a hue: how bright it is comes from `brightness` alone.
    assert!(glow.color.abs_diff_eq(Vec3::new(1.0, 0.5, 0.0), 1e-3));
    assert_eq!(fx.draws(), (0, 0), "it draws nothing");
    // More than the pool: the dimmest give way, whatever their order.
    for k in 0..20 {
        ctx.intensity = [0.2, 3.0, 0.5, 2.0][k % 4] + k as f32 * 0.001;
        fx.run(&registry, &[index], &ctx, (0.5, 0.6), Run::Once);
    }
    assert_eq!(fx.lights().len(), fx::LIGHTS);
    assert!(fx.lights().iter().all(|glow| glow.intensity > 1.9));
    fx.update(0.01, registry.emitters(), |_, _, _, _| None);
    assert!(fx.lights().is_empty(), "asked for anew each frame");
    let errors = refused(&text(
        &light.replace("\"light\"", "\"light\"\nsprite = \"glow\""),
        "\"t-light\"",
        1200,
        "",
    ));
    assert!(errors.contains("a light draws nothing"), "{errors}");
}

const WARPS: &str = r#"
[emitters.t-near-warp]
kind = "sprite"
sprite = "glow"
blend = "warp"
at = "hand"
size = [1.0]
distort = 0.2
life = [1.0, 1.0]

[emitters.t-tinted-warp]
kind = "particles"
sprite = "shard"
blend = "warp"
burst = 3
size = [0.4]
brightness = [0.5]
life = [1.0, 1.0]

[emitters.t-plain]
kind = "sprite"
sprite = "glow"
size = [1.0]
life = [1.0, 1.0]
"#;

#[test]
fn a_warp_is_drawn_apart_from_the_rest_or_faintly_where_nothing_can_bend() {
    let text = text(
        WARPS,
        r#""t-near-warp", "t-tinted-warp", "t-plain""#,
        900,
        "",
    );
    let names = ["t-near-warp", "t-tinted-warp", "t-plain"];
    let (registry, list) = demo(&text, names);
    let ctx = Ctx::at(Vec3::Y, [Vec3::ONE; 3], 3);
    let view = fx::View {
        eye: Vec3::new(0.0, 1.0, 9.0),
        right: Vec3::X,
        up: Vec3::Y,
        ground: Default::default(),
    };
    let frame = |fx: &mut Fx| {
        fx.run(&registry, &list, &ctx, (0.0, 0.1), Run::Once);
        let mut both = [fx::FxGeometry::default(), fx::FxGeometry::default()];
        let [plain, warps] = &mut both;
        fx.write(&registry, &fx::Shapes::default(), &view, 0.1, plain);
        fx.write_warps(&registry, &fx::Shapes::default(), &view, 0.1, warps);
        both
    };
    let [plain, warps] = frame(&mut Fx::new(64, 8, 8));
    assert_eq!((plain.positions.len(), warps.positions.len()), (4, 16));
    // How far each tints what it bends: not at all unless it says so.
    let mut tints: Vec<f32> = warps.params.chunks(4).map(|quad| quad[0][3]).collect();
    tints.sort_by(f32::total_cmp);
    assert_eq!(tints, [0.0, 0.5, 0.5, 0.5]);
    // Without bending, all in the one mesh, the warps as faint added light.
    let [plain, warps] = frame(&mut Fx::new(64, 8, 8).without_bending());
    assert!(warps.is_empty());
    assert_eq!(plain.positions.len(), 20);
    assert!(plain.params.iter().all(|params| params[3] == 0.0), "adds");
    let mut bright: Vec<f32> = plain.bodies.chunks(4).map(|quad| quad[0][0]).collect();
    bright.sort_by(f32::total_cmp);
    assert!(bright[0] > 0.0 && bright[0] < 0.3, "{bright:?}");
    assert!(bright[1] > bright[0] && bright[3] < bright[4], "{bright:?}");
    // Another layer may be what bends: packed above the sprite's own.
    let glassy = WARPS.replace("distort = 0.2", "distort = 0.2\nbend = \"crack\"");
    let listed = r#""t-near-warp", "t-tinted-warp", "t-plain""#;
    let (registry, [near, _, _]) = demo(&super::cinematic::text(&glassy, listed, 900, ""), names);
    let layers = &registry.fx_assets().unwrap().layers;
    let number = |name: &str| layers.iter().position(|layer| layer == name).unwrap();
    let out = {
        let mut fx = Fx::new(64, 8, 8);
        fx.run(&registry, &[near], &ctx, (0.0, 0.1), Run::Once);
        let mut out = fx::FxGeometry::default();
        fx.write_warps(&registry, &fx::Shapes::default(), &view, 0.1, &mut out);
        out
    };
    assert_eq!(
        out.params[0][0] as usize,
        number("glow") + 256 * number("crack")
    );
    for (bend, problem) in [
        ("lens", "`bend` `lens`"),
        ("crack\"\nblend = \"add", "duplicate"),
    ] {
        let bad = glassy.replacen("crack", bend, 1);
        let errors = refused(&super::cinematic::text(&bad, listed, 900, ""));
        assert!(errors.contains(problem), "{errors}");
    }
    // The shader bends only where it may read the scene.
    let shader = include_str!("../fx.wesl");
    for line in shader
        .lines()
        .filter(|line| line.contains("view_transmission"))
    {
        assert!(!line.starts_with("@group"), "{line}");
    }
    assert!(shader.contains("@if(WARP) import"));
}

/// Practice as `struck`, with `fields` in the impact of the look drawn.
fn landed(fields: &str) -> (Practice, Registry) {
    let whole = with(IMPACT, &IMPACT.replace("320 }", &format!("320{fields} }}")));
    let registry = Registry::parse(&whole, CombatData::embedded())
        .unwrap_or_else(|errors| panic!("{}", errors.join("\n")));
    (struck(), registry)
}

#[test]
fn a_hit_pause_holds_both_characters_animation_and_nothing_else() {
    let (mut practice, registry) = landed(", hit_pause_ms = 90");
    let before = practice.arena.fighters().to_vec();
    assert!(!practice.vfx.holds(0) && !practice.vfx.holds(1));
    let mut held = 0;
    for i in 0..20 {
        step(&mut practice, &registry, &mut drawn(), 0.01);
        assert_eq!(practice.vfx.holds(0), practice.vfx.holds(1));
        if practice.vfx.holds(1) {
            assert_eq!(held, i, "at once, and once");
            held += 1;
        }
    }
    assert!((9..=10).contains(&held), "{held} frames of 10 ms");
    assert_eq!(practice.arena.fighters().to_vec(), before);
    // A pulse over time holds nobody.
    let bolt = spell("riftcaller_rift_bolt");
    practice.vfx.impact(1, Of::Spell(bolt), 1.0, 7);
    step(&mut practice, &registry, &mut drawn(), 0.01);
    assert!(!practice.vfx.holds(1));
    // A hidden caster is not held: that would show it struck.
    let (mut practice, registry) = landed(", hit_pause_ms = 90");
    let mut units = drawn();
    units.0[0] = None;
    step(&mut practice, &registry, &mut units, 0.01);
    assert!(practice.vfx.holds(1) && !practice.vfx.holds(0));
    let errors = refused(&with(
        IMPACT,
        &IMPACT.replace("320 }", "320, hit_pause_ms = 300, shake = 2.0 }"),
    ));
    assert!(errors.contains("hit_pause_ms` 300") && errors.contains("impact.shake` 2"));
}

#[test]
fn a_blow_shakes_the_view_once_where_it_lands() {
    let (mut practice, registry) = landed(", shake = 0.6");
    let chest = Vec3::new(0.0, registry.body.chest, -6.0);
    for _ in 0..5 {
        step(&mut practice, &registry, &mut drawn(), 0.01);
    }
    let [(amount, at)] = practice.vfx.shakes[..] else {
        panic!("{:?}", practice.vfx.shakes);
    };
    assert_eq!(amount, 0.6);
    assert!(at.abs_diff_eq(chest, 1e-4), "{at}");
    // A pulse by its share; and never more kept than one frame may use.
    let bolt = spell("riftcaller_rift_bolt");
    practice.vfx.shakes.clear();
    let room = practice.vfx.shakes.capacity();
    for seed in 0..40 {
        practice.vfx.impact(1, Of::Spell(bolt), 0.5, seed);
    }
    step(&mut practice, &registry, &mut drawn(), 0.01);
    assert!(practice.vfx.shakes.iter().all(|shake| shake.0 == 0.3));
    assert_eq!(practice.vfx.shakes.len(), SHAKES);
    assert_eq!(practice.vfx.shakes.capacity(), room);
    // No shake asked, none given.
    let (mut practice, registry) = landed("");
    step(&mut practice, &registry, &mut drawn(), 0.01);
    assert!(practice.vfx.shakes.is_empty());
}

#[test]
fn steady_play_of_the_new_kinds_reuses_its_buffers() {
    let emitters = format!(
        "{RIBBONS}{WARPS}\n[emitters.t-light]\nkind = \"light\"\nsize = [5.0]\n\n[emitters.t-scar]\nkind = \"sprite\"\nsprite = \"streak\"\nalign = \"path\"\ncover = 0.5\nsize = [0.5]\n"
    );
    let names = [
        "t-strand",
        "t-whole",
        "t-sweep",
        "t-near-warp",
        "t-tinted-warp",
        "t-plain",
        "t-light",
        "t-scar",
    ];
    let listed = names.map(|name| format!("\"{name}\"")).join(", ");
    let (registry, list) = demo(&text(&emitters, &listed, 900, ""), names);
    let mut fx = Fx::new(64, 24, 24);
    let mut out = [fx::FxGeometry::default(), fx::FxGeometry::default()];
    let room = |fx: &Fx, out: &[fx::FxGeometry; 2]| {
        let [plain, warps] = out;
        (
            fx.capacity(),
            [plain, warps].map(|out| (out.positions.capacity(), out.indices.capacity())),
        )
    };
    let view = fx::View {
        eye: Vec3::new(8.0, 5.0, 0.0),
        right: Vec3::NEG_Z,
        up: Vec3::Y,
        ground: Default::default(),
    };
    let mut warm = None;
    // A blow a second by eight units at once, more lights than the pool.
    for i in 0..600 {
        let now = i as f32 / 60.0;
        let age = now.fract();
        fx.update(1.0 / 60.0, registry.emitters(), |_, _, _, _| None);
        for unit in 0..8 {
            let mut ctx = Ctx::at(Vec3::Y, [Vec3::ONE; 3], unit);
            ctx.strike_from(Vec3::new(0.0, 1.0, 5.0), Vec3::Y);
            fx.run(&registry, &list, &ctx, (age - 1.0 / 60.0, age), Run::Once);
        }
        let [plain, warps] = &mut out;
        plain.clear();
        warps.clear();
        fx.write(&registry, &fx::Shapes::default(), &view, now, plain);
        fx.write_warps(&registry, &fx::Shapes::default(), &view, now, warps);
        if i == 120 {
            warm = Some(room(&fx, &out));
        }
    }
    assert_eq!(warm, Some(room(&fx, &out)));
    assert!(warm.unwrap().1.iter().all(|buffers| buffers.0 > 0));
}

/// Where a unit at the first one's place, facing −Z, has `point` of its body.
fn on_caster([right, up, forward]: [f32; 3]) -> Vec3 {
    Vec3::new(right, up, -forward)
}

#[test]
fn a_performers_effects_are_at_its_hands_held_then_striking() {
    let mark = "\n[emitters.t-mark]\nkind = \"sprite\"\nsprite = \"glow\"\nat = \"hand\"\nlife = [1.0, 1.0]\nsize = [1.0]\n";
    let emitters = format!("{mark}{}", mark.replace("t-mark", "t-held"))
        + "\n[emitters.t-line]\nkind = \"ribbon\"\nsprite = \"streak\"\nsize = [0.2]\n"
        + "\n[emitters.t-motes]\nkind = \"particles\"\nsprite = \"mote\"\nat = \"hand\"\nspace = \"local\"\nburst = 1\nspeed = [0.0, 0.0]\nlife = [1.0, 1.0]\nsize = [0.1]\n";
    let whole = text(&emitters, "\"t-line\"", 600, "")
        .replacen(
            "clip = \"cast\"\ncast = { emit = [\"t-own\"], flash = [\"t-own\"]",
            "clip = \"cast_throw\"\ncast = { emit = [\"t-own\", \"t-held\"], flash = [\"t-own\", \"t-mark\", \"t-motes\"]",
            1,
        )
        .replacen(OWN_FLIGHT, &format!("{FLIGHT}\"t-line\", \"t-own\""), 1);
    let names = ["t-mark", "t-held", "t-line", "t-motes"];
    let (registry, [flash, held, line, motes]) = demo(&whole, names);
    let grip = registry.body.grip(Some(ClipName::CastThrow)).unwrap();
    let bolt = spell("riftcaller_rift_bolt");
    // A model with the performances, and one without.
    for (performs, hold, strike) in [
        (true, grip.hold, grip.strike),
        (false, registry.body.hand, registry.body.hand),
    ] {
        let (hold, strike) = (on_caster(hold), on_caster(strike));
        let units = || {
            let mut units = drawn();
            units.1 = vec![performs, false];
            units
        };
        let mut practice = riftcaller::riftcallers();
        tidesinger::changed(&mut practice, |fighters| {
            fighters[0].active_cast = Some(ActiveCastState {
                spell: bolt,
                target: Some(1),
                point: None,
                remaining_ticks: 10,
                total_ticks: 45,
            });
        });
        step(&mut practice, &registry, &mut units(), 0.01);
        let at = practice.vfx.fx.queued(held)[0].0;
        assert!(at.abs_diff_eq(hold, 1e-4), "{performs}: {at}");
        // Loosed: the flash, its following motes and the flight's start.
        let mut practice = Practice::new(&arena_map::colosseum(), 1);
        on_completed(&mut practice, 0, None, bolt);
        practice.vfx.projectiles.push(Projectile {
            actor: 0,
            target: 1,
            spell: bolt,
            seed: 1,
            age: 0.0,
            flight: None,
            back: false,
            empty: false,
            palm: None,
            found: default(),
        });
        step(&mut practice, &registry, &mut units(), 0.01);
        let at = practice.vfx.fx.queued(flash)[0].0;
        assert!(at.abs_diff_eq(strike, 1e-4), "{performs}: {at}");
        let path = practice.vfx.fx.queued(line)[0].2;
        assert!(path.0.abs_diff_eq(strike, 1e-4), "{performs}: {path:?}");
        step(&mut practice, &registry, &mut units(), 0.01);
        let mote = practice.vfx.fx.particles().find(|p| p.emitter() == motes);
        let at = mote.unwrap().position();
        assert!(at.abs_diff_eq(strike, 1e-4), "{performs}: {at}");
        // Landed: the blow's line starts there too.
        let mut practice = struck();
        step(&mut practice, &registry, &mut units(), 0.01);
        let path = practice.vfx.fx.queued(line)[0].2;
        assert!(path.0.abs_diff_eq(strike, 1e-4), "{performs}: {path:?}");
    }
    let far = with("clip", "clip").replacen("hold = [0.49", "hold = [5.0", 1);
    let errors = refused(&far);
    assert!(
        errors.contains("body.hands.cast_throw.hold right"),
        "{errors}"
    );
}

/// A blow's chest, a crown over the head and the hand sit on a unit as high
/// as it is drawn: a 6 ft man's and a 5 ft 8 in woman's own, not the file's
/// 1.9 m body's (ADR 0040, amended).
#[test]
fn effects_on_a_body_sit_as_high_as_it_is_drawn() {
    let sprite = |name: &str, at: &str, offset: &str| {
        format!(
            "\n[emitters.{name}]\nkind = \"sprite\"\nsprite = \"glow\"\nat = \"{at}\"\noffset = {offset}\nlife = [1.0, 1.0]\nsize = [1.0]\n"
        )
    };
    let emitters = sprite("t-chest", "chest", "[0.0, 0.0, 0.0]")
        + &sprite("t-crown", "head", "[0.0, 0.3, 0.0]")
        + &sprite("t-hand", "hand", "[0.0, 0.0, 0.0]");
    let whole = text(&emitters, "\"t-chest\", \"t-crown\", \"t-hand\"", 600, "");
    let names = ["t-chest", "t-crown", "t-hand"];
    let (registry, [chest, crown, hand]) = demo(&whole, names);
    let body = registry.body;
    let stature = body.stature;
    for height in [1.9, 1.83, 1.73] {
        let factor = height / stature;
        let mut units = drawn();
        // The struck unit (the second) is that tall; its caster's own
        // height has no say in where the blow lands on it.
        units.2 = vec![0.8, factor];
        let mut practice = struck();
        step(&mut practice, &registry, &mut units, 0.01);
        let y = |index: u16| practice.vfx.fx.queued(index)[0].0.y;
        assert!((y(chest) - body.chest * factor).abs() < 1e-4, "{height}");
        assert!(
            (y(crown) - (body.head + 0.3) * factor).abs() < 1e-4,
            "{height}"
        );
        assert!((y(hand) - body.hand[1] * factor).abs() < 1e-4, "{height}");
        // The body points themselves follow: chest, head and every hand.
        let scaled = units.body(&registry, 1);
        assert!((scaled.stature - height).abs() < 1e-4);
        assert!((scaled.head - body.head * factor).abs() < 1e-5);
        let grip = scaled.grip(Some(ClipName::CastThrow)).unwrap();
        let file = body.grip(Some(ClipName::CastThrow)).unwrap();
        assert!((grip.strike[1] - file.strike[1] * factor).abs() < 1e-5);
        assert!((grip.hold[2] - file.hold[2] * factor).abs() < 1e-5);
    }
}

#[test]
fn a_filling_cast_gathers_at_its_target_only_while_that_is_shown() {
    let mark = "\n[emitters.t-there]\nkind = \"sprite\"\nsprite = \"glow\"\nat = \"to\"\nlife = [1.0, 1.0]\nsize = [1.0]\n";
    let whole = text(mark, "\"t-own\"", 600, "").replacen(
        "cast = { emit = [\"t-own\"]",
        "cast = { emit = [\"t-own\", \"t-there\"]",
        1,
    );
    let (registry, [there]) = demo(&whole, ["t-there"]);
    // (The target, whether it is shown, whether the mark is drawn.)
    for (target, shown, marked) in [
        (Some(1), true, true),
        (Some(1), false, false),
        (None, true, false),
        (Some(0), true, false),
    ] {
        let mut practice = riftcaller::riftcallers();
        tidesinger::changed(&mut practice, |fighters| {
            fighters[0].active_cast = Some(ActiveCastState {
                spell: spell("riftcaller_rift_bolt"),
                target,
                point: None,
                remaining_ticks: 10,
                total_ticks: 45,
            });
        });
        practice.hidden = vec![false, !shown];
        let mut units = drawn();
        let chest = units.at(1).unwrap().translation() + Vec3::Y * registry.body.chest;
        step(&mut practice, &registry, &mut units, 0.01);
        let queued = practice.vfx.fx.queued(there);
        assert_eq!(!queued.is_empty(), marked, "{target:?} {shown}");
        if marked {
            assert!(queued[0].0.abs_diff_eq(chest, 1e-4), "{}", queued[0].0);
        }
    }
}

#[test]
fn what_gathers_at_a_target_goes_the_moment_either_unit_hides() {
    let dust = "\n[emitters.t-dust]\nkind = \"particles\"\nsprite = \"mote\"\nat = \"to\"\nrate = 100\nlife = [1.0, 1.0]\nsize = [0.1]\n";
    let whole = text(dust, "\"t-own\"", 600, "").replacen(
        "cast = { emit = [\"t-own\"]",
        "cast = { emit = [\"t-own\", \"t-dust\"]",
        1,
    );
    let (registry, [dust]) = demo(&whole, ["t-dust"]);
    let alive = |practice: &Practice| {
        let particles = practice.vfx.fx.particles();
        particles.filter(|p| p.emitter() == dust).count()
    };
    for hidden in [vec![false, true], vec![true, false]] {
        let mut practice = riftcaller::riftcallers();
        tidesinger::changed(&mut practice, |fighters| {
            fighters[0].active_cast = Some(ActiveCastState {
                spell: spell("riftcaller_rift_bolt"),
                target: Some(1),
                point: None,
                remaining_ticks: 10,
                total_ticks: 45,
            });
        });
        practice.hidden = vec![false, false];
        step(&mut practice, &registry, &mut drawn(), 0.1);
        assert!(alive(&practice) > 0);
        practice.hidden = hidden.clone();
        step(&mut practice, &registry, &mut drawn(), 0.01);
        assert_eq!(alive(&practice), 0, "{hidden:?}");
    }
}

#[test]
fn a_burst_starts_on_the_frame_its_projectile_lands_however_long_that_was() {
    let mark = "\n[emitters.t-mark]\nkind = \"sprite\"\nsprite = \"glow\"\nlife = [1.0, 1.0]\nsize = [1.0]\n";
    let (registry, [mark]) = demo(&text(mark, "\"t-mark\"", 600, ""), ["t-mark"]);
    for dt in [0.2, 5.0] {
        let mut practice = Practice::new(&arena_map::colosseum(), 1);
        practice.vfx.projectiles.push(Projectile {
            actor: 0,
            target: 1,
            spell: spell("riftcaller_rift_bolt"),
            seed: 1,
            age: 0.0,
            flight: None,
            back: false,
            empty: false,
            palm: None,
            found: default(),
        });
        step(&mut practice, &registry, &mut drawn(), dt);
        assert!(practice.vfx.projectiles.is_empty());
        assert_eq!(practice.vfx.fx.queued(mark).len(), 1, "{dt}");
        let age = practice.vfx.impacts[0].age;
        assert!((0.0..=LANDED + 1e-4).contains(&age), "{dt}: {age}");
        // Its own burst of particles too, once.
        let born = practice.vfx.fx.particle_count();
        step(&mut practice, &registry, &mut drawn(), 0.01);
        assert_eq!((born, practice.vfx.fx.particle_count()), (1, 1), "{dt}");
    }
}

/// `at = "palm"` follows the caster's real hand as the gesture moves it
/// (the left for the shared Cast), a hand-width before it; the flash and a
/// projectile `from = "palm"` leave where the palm was as the charge was
/// last drawn, though the hand drops at once; a body without hand bones
/// keeps its hand point.
#[test]
fn a_palm_follows_the_casting_hand_and_lets_go_where_it_was() {
    let palm = |name: &str| {
        format!(
            "\n[emitters.{name}]\nkind = \"sprite\"\nsprite = \"glow\"\nat = \"palm\"\noffset = [0.0, 0.0, 0.1]\nlife = [1.0, 1.0]\nsize = [1.0]\n"
        )
    };
    let emitters = palm("t-bead")
        + &palm("t-let")
        + "\n[emitters.t-pull]\nkind = \"particles\"\nsprite = \"mote\"\nat = \"palm\"\nspace = \"local\"\nrate = 200.0\nspeed = [0.0, 0.0]\nlife = [1.0, 1.0]\nsize = [0.1]\n"
        + "\n[emitters.t-line]\nkind = \"ribbon\"\nsprite = \"streak\"\nsize = [0.2]\n";
    let whole = text(&emitters, "\"t-line\"", 600, "")
        .replacen(
            "cast = { emit = [\"t-own\"], flash = [\"t-own\"]",
            "cast = { emit = [\"t-own\", \"t-bead\", \"t-pull\"], flash = [\"t-own\", \"t-let\"]",
            1,
        )
        .replacen(OWN_FLIGHT, &format!("{FLIGHT}\"t-line\", \"t-own\""), 1)
        .replacen("360, arc = 0.1 }", "360, arc = 0.1, from = \"palm\" }", 1);
    let names = ["t-bead", "t-let", "t-pull", "t-line"];
    let (registry, [bead, let_go, pull, line]) = demo(&whole, names);
    let bolt = spell("riftcaller_rift_bolt");
    // The caster stands at the origin facing −Z: a hand-width before the
    // palm is 0.1 m further along −Z.
    let ahead = Vec3::new(0.0, 0.0, -0.1);
    let raised = Vec3::new(-0.3, 1.4, -0.5);
    let units = |left: Option<Vec3>| {
        let mut units = drawn();
        units.3 = left
            .map(|left| vec![Some([left, Vec3::new(0.3, 1.0, 0.0)])])
            .unwrap_or_default();
        units
    };
    let casting = |practice: &mut Practice, casting: bool| {
        tidesinger::changed(practice, |fighters| {
            fighters[0].active_cast = casting.then_some(ActiveCastState {
                spell: bolt,
                target: Some(1),
                point: None,
                remaining_ticks: 10,
                total_ticks: 45,
            });
        });
    };
    let mut practice = riftcaller::riftcallers();
    casting(&mut practice, true);
    step(&mut practice, &registry, &mut units(Some(raised)), 0.01);
    let at = practice.vfx.fx.queued(bead)[0].0;
    assert!(at.abs_diff_eq(raised + ahead, 1e-4), "{at}");
    // The hand moves on; the bead and the motes drawn in go with it.
    let moved = Vec3::new(-0.1, 1.6, -0.6);
    step(&mut practice, &registry, &mut units(Some(moved)), 0.01);
    let at = practice.vfx.fx.queued(bead)[0].0;
    assert!(at.abs_diff_eq(moved + ahead, 1e-4), "{at}");
    let mote = practice.vfx.fx.particles().find(|p| p.emitter() == pull);
    assert!(mote.unwrap().position().abs_diff_eq(moved, 1e-4));
    // It completes: the hand drops to the hip as the gesture starts over,
    // but the flash and the flight leave where the charge last was.
    casting(&mut practice, false);
    on_completed(&mut practice, 0, None, bolt);
    practice.vfx.projectiles.push(Projectile {
        actor: 0,
        target: 1,
        spell: bolt,
        seed: 1,
        age: 0.0,
        flight: None,
        back: false,
        empty: false,
        palm: None,
        found: default(),
    });
    let hip = Vec3::new(-0.25, 0.9, 0.0);
    step(&mut practice, &registry, &mut units(Some(hip)), 0.01);
    let at = practice.vfx.fx.queued(let_go)[0].0;
    assert!(at.abs_diff_eq(moved + ahead, 1e-4), "{at}");
    let path = practice.vfx.fx.queued(line)[0].2;
    assert!(path.0.abs_diff_eq(moved, 1e-4), "{path:?}");
    // A body with no hand bones (a summon, the stand-in): its hand point.
    let mut practice = riftcaller::riftcallers();
    casting(&mut practice, true);
    step(&mut practice, &registry, &mut units(None), 0.01);
    let at = practice.vfx.fx.queued(bead)[0].0;
    let hand = on_caster(registry.body.hand);
    assert!(at.abs_diff_eq(hand + ahead, 1e-4), "{at}");
}

#[test]
fn a_palm_is_refused_where_no_caster_casts_and_with_a_pin() {
    let palm = "\n[emitters.t-palm]\nkind = \"sprite\"\nsprite = \"glow\"\nat = \"palm\"\nlife = [0.2, 0.2]\nsize = [1.0]\n";
    let errors = refused(&text(palm, "\"t-palm\"", 600, ""));
    assert!(
        errors.contains("impact.emit` `t-palm`: `at = \"palm\"`"),
        "{errors}"
    );
    let flash = with(FLASH, "flash = [\"t-palm\", ");
    demo(&format!("{flash}{palm}"), ["t-palm"]);
    let errors = refused(&format!("{flash}{palm}pin = true\n"));
    assert!(
        errors.contains("`pin`") && errors.contains("follows the hand"),
        "{errors}"
    );
    let errors = refused(&with("arc = 0.1 }", "arc = 0.1, from = \"chest\" }"));
    assert!(
        errors.contains("hand") && errors.contains("palm"),
        "{errors}"
    );
}

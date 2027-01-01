//! The second generation's schema (ADR 0130): `[fx_assets]`, `[emitters]`
//! and `[fx]` as the registry checks them, and the shipped files they name.
use super::*;

/// The registry refuses `EMBEDDED` with `from` (which must occur once)
/// replaced by `to`, and every error it gives.
fn refused(from: &str, to: &str) -> Vec<String> {
    let (text, _) = Registry::with_old_infusions();
    assert_eq!(text.matches(from).count(), 1, "{from:?} must occur once");
    Registry::parse(&text.replacen(from, to, 1), CombatData::embedded())
        .expect_err("must be refused")
}

fn mentions(errors: &[String], parts: &[&str]) {
    assert!(
        errors.iter().any(|e| parts.iter().all(|p| e.contains(p))),
        "no error mentions all of {parts:?}: {errors:#?}"
    );
}

#[test]
fn unknown_keys_are_refused_in_every_new_table() {
    // An emitter, a look, a moment and the assets each refuse a key they
    // do not know, naming it.
    let errors = refused(
        "[emitters.rb-palm-core]\nkind = \"mesh\"",
        "[emitters.rb-palm-core]\nkind = \"mesh\"\nglitter = 2",
    );
    mentions(&errors, &["glitter"]);
    let errors = refused(
        "[fx.unthread]\nrole = \"control\"",
        "[fx.unthread]\nrole = \"control\"\nsparkle = true",
    );
    mentions(&errors, &["sparkle"]);
    let errors = refused(
        "\"rk-mend-light\"], duration_ms = 760, periodic = 0.4 }",
        "\"rk-mend-light\"], duration_ms = 760, periodic = 0.4, shards = 3 }",
    );
    mentions(&errors, &["shards"]);
    let errors = refused(
        "shapes = \"vfx/shapes.glb\"",
        "shapes = \"vfx/shapes.glb\"\natlas = \"vfx/atlas.png\"",
    );
    mentions(&errors, &["atlas"]);
    // And words they do not know where they take a word.
    let errors = refused(
        "[fx.unthread]\nrole = \"control\"",
        "[fx.unthread]\nrole = \"stealth\"",
    );
    mentions(&errors, &["stealth"]);
    let errors = refused(
        "[emitters.rb-palm-core]\nkind = \"mesh\"",
        "[emitters.rb-palm-core]\nkind = \"strand\"",
    );
    mentions(&errors, &["strand"]);
}

#[test]
fn numbers_out_of_range_are_refused_naming_the_field() {
    let cases: [(&str, &str, &[&str]); 9] = [
        // A size curve of more than four keys, a negative size.
        (
            "size = [0.08, 0.2, 0.36]\ncolor = [\"gold-2\"]\nhot = \"gold-5\"\nbrightness = [2.0, 4.0, 7.0]",
            "size = [0.3, 0.65, 0.7, 0.8, 0.9]\ncolor = [\"gold-2\"]\nhot = \"gold-5\"\nbrightness = [2.0, 4.0, 7.0]",
            &["rb-palm-core", "size"],
        ),
        (
            "size = [0.08, 0.2, 0.36]\ncolor = [\"gold-2\"]\nhot = \"gold-5\"\nbrightness = [2.0, 4.0, 7.0]",
            "size = [-0.3, 0.65]\ncolor = [\"gold-2\"]\nhot = \"gold-5\"\nbrightness = [2.0, 4.0, 7.0]",
            &["rb-palm-core", "size"],
        ),
        // Brightness past the HDR ceiling, an alpha past 1, a dissolve past 1.
        (
            "size = [0.08, 0.2, 0.36]\ncolor = [\"gold-2\"]\nhot = \"gold-5\"\nbrightness = [2.0, 4.0, 7.0]",
            "size = [0.08, 0.2, 0.36]\ncolor = [\"gold-2\"]\nhot = \"gold-5\"\nbrightness = [1.6, 99.0]",
            &["rb-palm-core", "brightness"],
        ),
        (
            "color = [\"night-1\"]\nhot = \"night-3\"\nalpha = [0.0, 0.5, 0.0]",
            "color = [\"night-1\"]\nhot = \"night-3\"\nalpha = [0.0, 1.5, 0.0]",
            &["ew-dark", "alpha"],
        ),
        (
            "brightness = [14.0, 10.0, 3.0, 0.0]\ndissolve = [0.0, 0.0, 0.4, 0.95]",
            "brightness = [14.0, 10.0, 3.0, 0.0]\ndissolve = [0.0, 0.0, 0.4, 1.9]",
            &["sr-open-seam", "dissolve"],
        ),
        // A rate past the cap, a life of nothing, a burst past the cap.
        (
            "rate = 46\nlife = [0.35, 0.5]",
            "rate = 30000\nlife = [0.35, 0.5]",
            &["sl-gather-sparks", "rate"],
        ),
        (
            "rate = 70\nlife = [0.04, 0.055]",
            "rate = 70\nlife = [0.0, 0.055]",
            &["rb-gather-sparks", "life"],
        ),
        (
            "burst = 24\ndirection = \"forward\"",
            "burst = 3200\ndirection = \"forward\"",
            &["rb-hit-sparks", "burst"],
        ),
        // A flipbook of three cells.
        (
            "align = \"velocity\"\nfps = 26\nsize = [0.18, 0.36, 0.2]",
            "align = \"velocity\"\nframes = 3\nfps = 26\nsize = [0.18, 0.36, 0.2]",
            &["rb-palm-fire", "frames"],
        ),
    ];
    for (from, to, parts) in cases {
        mentions(&refused(from, to), parts);
    }
    // The new limits too.
    mentions(
        &refused("particles = 2400", "particles = 0"),
        &["limits.particles"],
    );
    mentions(
        &refused("fx_meshes = 96", "fx_meshes = 100000"),
        &["limits.fx_meshes"],
    );
}

#[test]
fn missing_textures_shapes_emitters_and_swatches_are_refused() {
    // A sprite no layer of the texture holds: a missing texture.
    let errors = refused(
        "[emitters.rb-palm-core]\nkind = \"mesh\"\nmesh = \"shell\"\nround = true\nsprite = \"flash\"",
        "[emitters.rb-palm-core]\nkind = \"mesh\"\nmesh = \"shell\"\nround = true\nsprite = \"lens-flare\"",
    );
    mentions(&errors, &["rb-palm-core", "lens-flare"]);
    // A layer list that does not start with the noise, a repeated layer.
    let errors = refused(
        "layers = [\"noise\", \"glow\",",
        "layers = [\"glow\", \"glow\",",
    );
    mentions(&errors, &["noise"]);
    // A texture or shapes file outside vfx/, or of the wrong kind.
    mentions(
        &refused(
            "texture = \"vfx/effects.png\"",
            "texture = \"../effects.png\"",
        ),
        &["texture"],
    );
    mentions(
        &refused("shapes = \"vfx/shapes.glb\"", "shapes = \"vfx/shapes.obj\""),
        &["shapes"],
    );
    // A mesh emitter without its mesh, a shape the GLB lacks.
    let errors = refused(
        "kind = \"mesh\"\nmesh = \"beam\"\nsprite = \"rift-cut\"\nat = \"to\"\noffset = [0.0, -1.55, 0.0]",
        "kind = \"mesh\"\nsprite = \"rift-cut\"\nat = \"to\"\noffset = [0.0, -1.55, 0.0]",
    );
    mentions(&errors, &["fs-cage", "mesh"]);
    let errors = refused(
        "kind = \"mesh\"\nmesh = \"beam\"\nsprite = \"rift-cut\"\nat = \"to\"\noffset = [0.0, -1.55, 0.0]",
        "kind = \"mesh\"\nmesh = \"teapot\"\nsprite = \"rift-cut\"\nat = \"to\"\noffset = [0.0, -1.55, 0.0]",
    );
    mentions(&errors, &["teapot"]);
    // A look running an emitter that does not exist; an emitter no look runs.
    let errors = refused(
        "aura = { emit = [\"rs-drag-floor\", \"rs-drag-ring\", \"rs-drag-glass\"] }",
        "aura = { emit = [\"rs-drag-floor\", \"rs-drag-ring\", \"rs-drag-glitter\"] }",
    );
    mentions(&errors, &["repulse-seam", "rs-drag-glitter"]);
    mentions(&errors, &["rs-drag-glass", "no look"]);
    // A colour that is no swatch.
    let errors = refused(
        "size_jitter = 0.7\ncolor = [\"night-3\"]",
        "size_jitter = 0.7\ncolor = [\"#ff00ff\"]",
    );
    mentions(&errors, &["rs-shards", "#ff00ff"]);
    // A cast's progress drives nothing but the cast.
    let errors = refused(
        "\"bh-held-flecks\"] }",
        "\"bh-held-flecks\", \"rb-palm-core\"] }",
    );
    mentions(&errors, &["bent-haven", "progress"]);
    // One id in both forms.
    let errors = refused(
        "[fx.unthread]\nrole = \"control\"",
        "[vfx.unthread]\ntint = { core = \"sky-8\", glow = \"sky-4\" }\n\n[fx.unthread]\nrole = \"control\"",
    );
    mentions(&errors, &["unthread"]);
    // And no `[fx_assets]` at all while looks need it.
    let start = EMBEDDED.find("\n[fx_assets]\n").unwrap() + 1;
    let end = start + EMBEDDED[start..].find("\n\n").unwrap();
    let errors = Registry::parse(
        &format!("{}{}", &EMBEDDED[..start], &EMBEDDED[end..]),
        CombatData::embedded(),
    )
    .expect_err("must be refused");
    mentions(&errors, &["fx_assets"]);
}

/// The PNG's width and height, from its header.
fn png_size(bytes: &[u8]) -> (u32, u32) {
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    let word = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap());
    (word(16), word(20))
}

#[test]
fn the_shipped_texture_and_shapes_hold_what_the_looks_name() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/");
    let assets = registry()
        .fx_assets()
        .expect("the shipped looks draw")
        .clone();
    // The texture: the layers stacked, each square.
    let png = std::fs::read(format!("{root}{}", assets.texture)).unwrap();
    assert_eq!(
        png_size(&png),
        (
            assets.layer_size,
            assets.layer_size * assets.layers.len() as u32
        )
    );
    // Painted by the script in the same order.
    let script = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../scripts/vfx/make_effect_textures.py"
    ))
    .unwrap();
    let start = script.find("LAYERS = [").unwrap();
    let end = start + script[start..].find(']').unwrap();
    let painted: Vec<String> = script[start..end]
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect();
    assert_eq!(painted, assets.layers);
    assert!(script.contains(&format!("LAYER_SIZE = {}", assets.layer_size)));
    // The shapes: a GLB with a mesh of every shape's name.
    let glb = std::fs::read(format!("{root}{}", assets.shapes)).unwrap();
    assert_eq!(&glb[..4], b"glTF");
    let length = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    let json: serde_json::Value = serde_json::from_slice(&glb[20..20 + length]).unwrap();
    let names: Vec<&str> = json["meshes"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|mesh| mesh["name"].as_str())
        .collect();
    for shape in fx_data::ShapeName::ALL {
        if crate::spell_vfx::fx::made(shape) {
            continue;
        }
        assert!(names.contains(&shape.name()), "{}: {names:?}", shape.name());
    }
    // The flipbook sheets, when there are any: stacked, each square.
    if let Some(sheets) = &assets.sheets {
        let png = std::fs::read(format!("{root}{sheets}")).unwrap();
        assert_eq!(
            png_size(&png),
            (
                assets.sheet_size,
                assets.sheet_size * assets.sheet_layers.len() as u32
            )
        );
    }
    // Small enough for the web build: the 512 px layers come to under 4.3 MB.
    // The rough glass ones are busy all over and pack worst. The shapes are
    // 0.47 MB since the Necromancer's hands, ribs and cloth (ADR 0226), and
    // 0.76 with its two emblems and its candles. The emblems' two layers are
    // pictures in full colour: 0.58 MB.
    assert!(png.len() < 4_300_000 && glb.len() < 770_000);
}

#[test]
fn a_picture_is_painted_on_a_solid_mesh_with_no_other_light() {
    let eye = "[emitters.co-eye-in]\nkind = \"mesh\"\nmesh = \"emblem_eye\"\nsprite = \"emblem-eye\"\npaint = \"picture\"\nblend = \"alpha\"\nsolid = true";
    for (from, to) in [
        ("solid = true", "solid = false"),
        ("blend = \"alpha\"", "blend = \"add\""),
        ("solid = true", "solid = true\nfacet = 0.5"),
    ] {
        let errors = refused(eye, &eye.replace(from, to));
        mentions(&errors, &["co-eye", "picture"]);
    }
}

#[test]
fn an_infusion_sheds_from_its_line_and_holds_only_what_fits() {
    // What a blade sheds is born on its line, in the world.
    let errors = refused(
        "[emitters.gw-forge-sparks]\nkind = \"particles\"\nsprite = \"spark-streak\"\nshape = \"line\"",
        "[emitters.gw-forge-sparks]\nkind = \"particles\"\nsprite = \"spark-streak\"\nshape = \"sphere\"",
    );
    mentions(
        &errors,
        &[
            "glows.glow-ember-temper.shed[0].emit",
            "gw-forge-sparks",
            "line",
        ],
    );
    // Only particles are shed; studs are meshes or sprites; a strike has no
    // light; an unknown emitter is named.
    let errors = refused(
        "shed = [{ emit = [\"gw-forge-sparks\", \"gw-soot\"] }]\n\n# Rime",
        "shed = [{ emit = [\"gw-arc-bolt\"] }]\n\n# Rime",
    );
    mentions(&errors, &["glow-ember-temper.shed[0]", "gw-arc-bolt"]);
    let errors = refused(
        "studs = { emit = [\"gw-geode-shard\"], count = 7,",
        "studs = { emit = [\"gw-geode-glints\"], count = 13,",
    );
    mentions(&errors, &["glow-geodeheart.studs.emit", "gw-geode-glints"]);
    mentions(&errors, &["glow-geodeheart.studs.count", "13"]);
    let errors = refused(
        "strike = { emit = [\"gw-arc-bolt\", \"gw-arc-core\", \"gw-arc-splash\"]",
        "strike = { emit = [\"gw-arc-bolt\", \"gw-nobody\", \"gw-arc-splash\"]",
    );
    mentions(&errors, &["glow-thunder-vein.strike.emit", "gw-nobody"]);
    // Spans run heel to tip, in order; numbers stay in range.
    let errors = refused(
        "{ emit = [\"gw-venom-drip\"], from = 0.9 }",
        "{ emit = [\"gw-venom-drip\"], from = 1.2 }",
    );
    mentions(&errors, &["glow-adders-weep.shed[1].from", "1.2"]);
    mentions(&errors, &["glow-adders-weep.shed[1]", "past `to`"]);
    let errors = refused(
        "light = { brightness = 0.014, range = 2.8,",
        "light = { brightness = 3.0, range = 30.0,",
    );
    mentions(&errors, &["glow-vigil-dawn.light.brightness"]);
    mentions(&errors, &["glow-vigil-dawn.light.range"]);
    let errors = refused(
        "orbit = { emit = [\"gw-moon\", \"gw-moon-dust\"], count = 4,",
        "orbit = { emit = [\"gw-moon\", \"gw-moon-dust\"], count = 9,",
    );
    mentions(&errors, &["glow-wandering-moons.orbit.count", "9"]);
    // A pattern is one the shader draws.
    let errors = refused("pattern = \"storm\"", "pattern = \"tornado\"");
    mentions(&errors, &["tornado"]);
}

/// The faults the user refused (ADR 0180) stay out by the numbers: a sheet
/// of light over the metal, a halo that swells the blade, and mist or drops
/// that fall over the legs.
#[test]
fn an_infusions_air_is_no_rim_and_what_it_sheds_stays_off_the_legs() {
    let errors = refused(
        "outer = \"cerulean-1\"\npattern = \"frost\"",
        "outer = \"ice\"\npattern = \"frost\"",
    );
    mentions(&errors, &["glow-hoarfrost-creep.outer", "ice"]);
    // Too wide, it washes over the body; too narrow, it draws the blade's
    // outline again.
    let crimson = "halo = 1.9\nhalo_width = 0.28\n";
    let errors = refused(crimson, "halo = 1.9\nhalo_width = 0.5\n");
    mentions(&errors, &["glow-crimson-oath.halo_width", "0.5"]);
    let errors = refused(crimson, "halo = 1.9\nhalo_width = 0.03\n");
    mentions(
        &errors,
        &["glow-crimson-oath.halo_width", "a rim round the blade"],
    );
    let frost = "veil = 0.96\nheart = 0.9\n";
    let errors = refused(frost, "veil = 1.8\nheart = -1.0\n");
    mentions(&errors, &["glow-hoarfrost-creep.veil", "1.8"]);
    mentions(&errors, &["glow-hoarfrost-creep.heart", "-1"]);
    // What stands in the air keeps to its room (ADR 0200).
    let ropes = "air = { form = \"clots\", side = 0.24,";
    let errors = refused(ropes, "air = { form = \"clots\", side = 0.9,");
    mentions(&errors, &["glow-crimson-oath.air.side", "0.9"]);
    let errors = refused(ropes, "air = { form = \"clots\", side = 0.0,");
    mentions(&errors, &["glow-crimson-oath.air", "needs room"]);
    let skin = "skin = 0.075, at = [0.4,";
    let errors = refused(skin, "skin = 0.3, at = [0.4,");
    mentions(&errors, &["glow-crimson-oath.air.skin", "0.3"]);
    let errors = refused(skin, "at = [0.4,");
    mentions(&errors, &["glow-crimson-oath.air.skin", "wear one"]);
    let drops = "[emitters.gw-venom-drops]\nkind = \"particles\"\nsprite = \"ember\"\nblend = \"alpha\"\nshape = \"line\"\nradius = 0.008\ndirection = \"down\"\ncone = 10.0\nrate = 5\nlife = [0.2, 0.28]";
    let errors = refused(drops, &drops.replace("0.28", "0.6"));
    mentions(&errors, &["gw-venom-drops", "falls 1.14 m"]);
    let errors = refused(drops, &drops.replace("0.28", "1.2"));
    mentions(&errors, &["gw-venom-drops", "at most 0.9 s"]);
}

#[test]
fn a_look_says_how_its_areas_decal_and_its_links_tether_are_drawn() {
    use super::fx_data::{DecalStyle, TetherStyle};
    let registry = Registry::embedded();
    let look = |spell: &str| registry.look(SpellId::named(spell));
    // The Bloodbinder's pools draw the rules' ring as an outline alone, its
    // Kinbond a strand of blood and its Communion no line at all.
    assert_eq!(look("crimson_font").decal, DecalStyle::Outline);
    assert_eq!(look("congealing_pool").decal, DecalStyle::Outline);
    assert_eq!(look("kinbond").tether, TetherStyle::Blood);
    assert_eq!(look("communion_of_blood").tether, TetherStyle::Hidden);
    // Every other look keeps the full decal and the plain line.
    assert_eq!(look("threadwalk").tether, TetherStyle::Line);
    assert_eq!(look("crimson_font").tether, TetherStyle::Line);
    assert_eq!(look("test_ground_font").decal, DecalStyle::Full);
    assert_eq!(look("test_kinbond").tether, TetherStyle::Line);
    // Only on a look whose abilities lay the mark it changes.
    let errors = refused(
        "clip = \"cast\"\ntether = \"blood\"",
        "clip = \"cast\"\ntether = \"blood\"\ndecal = \"outline\"",
    );
    mentions(&errors, &["fx.kinbond.decal", "`kinbond`", "ground area"]);
    let errors = refused(
        "decal = \"outline\"\ncast = { flash = [\"cf-squeeze\"",
        "decal = \"outline\"\ntether = \"blood\"\ncast = { flash = [\"cf-squeeze\"",
    );
    mentions(
        &errors,
        &["fx.crimson-font.tether", "`crimson_font`", "link"],
    );
    // And words they know.
    mentions(
        &refused(
            "clip = \"cast\"\ntether = \"hidden\"",
            "clip = \"cast\"\ntether = \"rope\"",
        ),
        &["rope"],
    );
    mentions(
        &refused(
            "decal = \"outline\"\ncast = { flash = [\"cf-squeeze\"",
            "decal = \"dotted\"\ncast = { flash = [\"cf-squeeze\"",
        ),
        &["dotted"],
    );
}

#[test]
fn the_torn_paint_is_for_ribbons_and_its_fields_for_it() {
    const WAKE: &str = "[emitters.gw-arc-bolt]\nkind = \"ribbon\"";
    let with = |fields: &str| {
        let (old, _) = Registry::with_old_infusions();
        let text = old.replacen(WAKE, &format!("{WAKE}\n{fields}"), 1);
        assert_ne!(text, *old);
        Registry::parse(&text, CombatData::embedded())
    };
    let whole = "paint = \"torn\"\nstreaks = 0.8\nlip = 0.5\nprofile = 1.0\ntail_dissolve = 0.4";
    with(whole).unwrap();
    for (fields, named) in [
        ("streaks = 2.0", "streaks"),
        ("lip = 0.5", "lip"),
        ("profile = 0.5", "profile"),
        ("paint = \"torn\"\nstreaks = 9.0", "streaks"),
        ("paint = \"torn\"\nlip = 1.5", "lip"),
        ("paint = \"torn\"\nprofile = -0.5", "profile"),
        ("paint = \"silk\"", "silk"),
    ] {
        mentions(&with(fields).expect_err(fields), &[named]);
    }
    let errors = refused(
        "[emitters.dv-dusk]\nkind = \"sprite\"",
        "[emitters.dv-dusk]\nkind = \"sprite\"\npaint = \"torn\"",
    );
    mentions(&errors, &["dv-dusk", "paint", "ribbon"]);
    // Every other emitter that ships is painted as it was.
    let sprite = fx_data::Paint::Sprite;
    let emitters = Registry::embedded().emitters();
    assert!(
        emitters
            .iter()
            .all(|e| e.paint != sprite || e.profile == 0.0)
    );
}

#[test]
fn the_shader_takes_every_gradient_before_it_tells_paints_apart() {
    // A browser refuses a shader that takes one where neighbouring pixels
    // may have gone different ways; native builds do not say so.
    let shader = include_str!("../fx.wesl");
    let body = &shader[shader.find("fn fragment(").unwrap()..];
    let branch = body.find("if in.sheet.x == 0u").unwrap();
    let torn = &shader[shader.find("fn torn(").unwrap()..];
    let torn = &torn[..torn.find("\n}\n").unwrap()];
    for taken in ["textureSample(", "dpdx(", "dpdy(", "fwidth("] {
        assert!(!body[branch..].contains(taken), "{taken} after the branch");
        assert!(!torn.contains(taken), "{taken} in `torn`");
    }
}

#[test]
fn a_blows_mark_is_a_wound_that_goes_with_its_impact() {
    let marked = |mark: &str| {
        refused(
            "\"rk-mend-light\"], duration_ms = 760, periodic = 0.4 }",
            &format!(
                "\"rk-mend-light\"], duration_ms = 760, periodic = 0.4, mark = {{ {mark} }} }}"
            ),
        )
    };
    let errors = marked("regions = [\"chest\"], pattern = \"plain\"");
    mentions(&errors, &["impact.mark", "wound"]);
    let errors = marked("regions = [\"chest\"], pattern = \"wound\"");
    mentions(&errors, &["impact.mark", "go together"]);
    let cut = "regions = [\"chest\"], pattern = \"wound\", wound = { length = 0.5, width = 0.06";
    let errors = marked(&format!("{cut} }}, fade_ms = 900"));
    mentions(&errors, &["impact.mark.fade_ms", "900"]);
    for (field, value) in [
        ("length", "3.0"),
        ("count", "9"),
        ("runs", "2.0"),
        ("stitches", "13"),
    ] {
        let other = cut.replace("length = 0.5", "length = 0.4");
        let cut = if field == "length" {
            cut.replace("0.5", value)
        } else {
            format!("{other}, {field} = {value}")
        };
        let errors = marked(&format!("{cut} }}"));
        mentions(&errors, &[&format!("impact.mark.wound.{field}")]);
    }
    // A burn's stamp goes to the shader where a wound's stitches do.
    let burn = cut.replace("\"wound\"", "\"burn\"");
    mentions(
        &marked(&format!("{burn}, stitches = 3 }}")),
        &["a burn takes no"],
    );
}

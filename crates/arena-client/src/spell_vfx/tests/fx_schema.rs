//! The second generation's schema (ADR 0130): `[fx_assets]`, `[emitters]`
//! and `[fx]` as the registry checks them, and the shipped files they name.
use super::*;

/// The registry refuses `EMBEDDED` with `from` (which must occur once)
/// replaced by `to`, and every error it gives.
fn refused(from: &str, to: &str) -> Vec<String> {
    assert_eq!(
        EMBEDDED.matches(from).count(),
        1,
        "{from:?} must occur once"
    );
    Registry::parse(&EMBEDDED.replacen(from, to, 1), CombatData::embedded())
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
        "[emitters.rb-palm-core]\nkind = \"sprite\"",
        "[emitters.rb-palm-core]\nkind = \"sprite\"\nglitter = 2",
    );
    mentions(&errors, &["glitter"]);
    let errors = refused(
        "[fx.unthread]\nrole = \"control\"",
        "[fx.unthread]\nrole = \"control\"\nsparkle = true",
    );
    mentions(&errors, &["sparkle"]);
    let errors = refused(
        "impact = { emit = [\"rc-mend-glow\", \"rc-mend-seams\", \"rc-mend-motes\"], duration_ms = 420, periodic = 0.4 }",
        "impact = { emit = [\"rc-mend-glow\", \"rc-mend-seams\", \"rc-mend-motes\"], duration_ms = 420, periodic = 0.4, shards = 3 }",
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
        "[emitters.rb-palm-core]\nkind = \"sprite\"",
        "[emitters.rb-palm-core]\nkind = \"strand\"",
    );
    mentions(&errors, &["strand"]);
}

#[test]
fn numbers_out_of_range_are_refused_naming_the_field() {
    let cases: [(&str, &str, &[&str]); 9] = [
        // A size curve of more than four keys, a negative size.
        (
            "size = [0.08, 0.2, 0.36]\nspin = [2.5, 2.5]\ncolor = [\"gold-2\"]\nhot = \"gold-5\"\nbrightness = [2.0, 4.0, 7.0]",
            "size = [0.3, 0.65, 0.7, 0.8, 0.9]\nspin = [2.5, 2.5]\ncolor = [\"gold-2\"]\nhot = \"gold-5\"\nbrightness = [2.0, 4.0, 7.0]",
            &["rb-palm-core", "size"],
        ),
        (
            "size = [0.08, 0.2, 0.36]\nspin = [2.5, 2.5]\ncolor = [\"gold-2\"]\nhot = \"gold-5\"\nbrightness = [2.0, 4.0, 7.0]",
            "size = [-0.3, 0.65]\nspin = [2.5, 2.5]\ncolor = [\"gold-2\"]\nhot = \"gold-5\"\nbrightness = [2.0, 4.0, 7.0]",
            &["rb-palm-core", "size"],
        ),
        // Brightness past the HDR ceiling, an alpha past 1, a dissolve past 1.
        (
            "size = [0.08, 0.2, 0.36]\nspin = [2.5, 2.5]\ncolor = [\"gold-2\"]\nhot = \"gold-5\"\nbrightness = [2.0, 4.0, 7.0]",
            "size = [0.08, 0.2, 0.36]\nspin = [2.5, 2.5]\ncolor = [\"gold-2\"]\nhot = \"gold-5\"\nbrightness = [1.6, 99.0]",
            &["rb-palm-core", "brightness"],
        ),
        (
            "color = [\"night-1\"]\nhot = \"night-3\"\nalpha = [0.62]",
            "color = [\"night-1\"]\nhot = \"night-3\"\nalpha = [1.5]",
            &["ew-dark", "alpha"],
        ),
        (
            "brightness = [4.5, 3.0, 0.0]\ndissolve = [0.0, 0.25, 0.9]",
            "brightness = [4.5, 3.0, 0.0]\ndissolve = [0.0, 0.25, 1.9]",
            &["rc-slit", "dissolve"],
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
            "burst = 12\nlife = [0.2, 0.4]",
            "burst = 3200\nlife = [0.2, 0.4]",
            &["rc-cold-sparks", "burst"],
        ),
        // A flipbook of three cells.
        (
            "frames = 4\nfps = 16",
            "frames = 3\nfps = 16",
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
        "[emitters.rb-palm-core]\nkind = \"sprite\"\nsprite = \"flash\"",
        "[emitters.rb-palm-core]\nkind = \"sprite\"\nsprite = \"lens-flare\"",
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
        "kind = \"mesh\"\nmesh = \"seam\"\nsprite = \"energy\"\nat = \"hand\"\noffset = [0.0, -0.3, 0.15]",
        "kind = \"mesh\"\nsprite = \"energy\"\nat = \"hand\"\noffset = [0.0, -0.3, 0.15]",
    );
    mentions(&errors, &["rc-slit", "mesh"]);
    let errors = refused(
        "kind = \"mesh\"\nmesh = \"seam\"\nsprite = \"energy\"\nat = \"hand\"\noffset = [0.0, -0.3, 0.15]",
        "kind = \"mesh\"\nmesh = \"teapot\"\nsprite = \"energy\"\nat = \"hand\"\noffset = [0.0, -0.3, 0.15]",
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
        "color = [\"night-3\"]\nhot = \"sky-7\"",
        "color = [\"#ff00ff\"]\nhot = \"sky-7\"",
    );
    mentions(&errors, &["rs-shards", "#ff00ff"]);
    // A cast's progress drives nothing but the cast.
    let errors = refused(
        "aura = { emit = [\"rc-bend-motes\"] }",
        "aura = { emit = [\"rc-bend-motes\", \"rb-palm-core\"] }",
    );
    mentions(&errors, &["bent-haven", "progress"]);
    // One id in both forms.
    let errors = refused(
        "[fx.unthread]\nrole = \"control\"",
        "[vfx.unthread]\ntint = { core = \"sky-8\", glow = \"sky-4\" }\n\n[fx.unthread]\nrole = \"control\"",
    );
    mentions(&errors, &["unthread"]);
    // And no `[fx_assets]` at all while looks need it.
    let start = EMBEDDED.find("[fx_assets]").unwrap();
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
    // Small enough for the web build: the 512 px layers come to under 3.6 MB.
    // The rough glass ones are busy all over and pack worst.
    assert!(png.len() < 3_600_000 && glb.len() < 300_000);
}

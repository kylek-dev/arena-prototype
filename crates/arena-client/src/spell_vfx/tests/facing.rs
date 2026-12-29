//! No layer of an effect turns with the eye (ADR 0219): the user's word on
//! the Gladiator and the Sunwarden, 2026-12-28. The older classes are not
//! held to it.
use crate::spell_vfx::fx_data::{Align, EmitterFile, Kind, Orient, ShapeName};
use crate::spell_vfx::registry::{EMBEDDED, File};
use crate::spell_vfx::visual_files::parts;

/// The largest (m) a particle that faces the eye may grow: above it one
/// reads as a picture, and is seen to turn.
const LARGEST: f32 = 0.7;
/// Fewer than this many at once are pictures too, unless they are small (m).
const FEW: f32 = 3.0;
const SMALL: f32 = 0.3;

/// Why `e` is seen to turn with the eye; `None` when it is not.
fn turns(e: &EmitterFile) -> Option<&'static str> {
    let size = e.size.iter().copied().fold(0.0, f32::max);
    // A thing of its own that flies (a sliver of glass) has every side.
    let faces =
        e.mesh.is_none() && matches!(e.align, Align::Camera | Align::Upright | Align::Velocity);
    match e.kind {
        Kind::Sprite if faces => Some(
            "one picture turned to the eye; a wound is the impact's `mark` or a `skin`, a flash of an edge the mesh `cut`, a knock a burst of small sparks",
        ),
        Kind::Mesh if e.orient == Orient::Camera => Some("a mesh turned to the eye"),
        Kind::Mesh
            if e.orient == Orient::Path
                && matches!(e.mesh, Some(ShapeName::Seam | ShapeName::Pane)) =>
        {
            Some("a flat mesh along a line turns round it to the eye; use `cut` or a round one")
        }
        Kind::Ribbon if size > SMALL && e.planes < 2 => {
            Some("a ribbon this wide is a sheet turned to the eye")
        }
        Kind::Particles if faces && size > LARGEST => {
            Some("a particle this large reads as a picture; use more and smaller ones")
        }
        Kind::Particles if faces && size > SMALL && e.burst as f32 + e.rate * e.life[1] < FEW => {
            Some("so few of this size read as single pictures")
        }
        _ => None,
    }
}

/// Holds the looks in `assets/data/visuals/CLASS/` to it, all but those in
/// `left`: what is still to be redone, which may only grow shorter.
pub(super) fn none_turns(class: &str, left: &[&str]) {
    let mut wrong = Vec::new();
    let mut found = Vec::new();
    let mut any = false;
    for part in parts(EMBEDDED) {
        if !part.path.contains(&format!("/{class}/")) {
            continue;
        }
        let file: toml::Table = toml::from_str(part.text).unwrap();
        let Some(names) = file.get("emitters").and_then(toml::Value::as_table) else {
            continue;
        };
        let whole: File = toml::from_str(EMBEDDED).unwrap();
        for name in names.keys() {
            any = true;
            let Some(why) = turns(&whole.emitters[name]) else {
                continue;
            };
            if left.contains(&name.as_str()) {
                found.push(name.clone());
            } else {
                wrong.push(format!("{}: `{name}`: {why}", part.path));
            }
        }
    }
    assert!(any, "no emitters of {class}");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let done: Vec<_> = left
        .iter()
        .filter(|name| !found.iter().any(|of| of == *name))
        .collect();
    assert!(
        done.is_empty(),
        "redone or gone, take off the list: {done:?}"
    );
}

#[test]
fn a_picture_turned_to_the_eye_is_told_from_what_stands_in_the_world() {
    let e = |text: &str| -> EmitterFile { toml::from_str(text).unwrap() };
    for turning in [
        "kind='sprite'\nsprite='cleft'\nsize=[0.2]",
        "kind='sprite'\nsprite='cleft'\nalign='upright'\nsize=[0.2]",
        "kind='mesh'\nmesh='ring'\nsprite='ring'\norient='camera'\nsize=[1]",
        "kind='mesh'\nmesh='seam'\nsprite='ring'\norient='path'\nsize=[1]",
        "kind='ribbon'\nsprite='streak'\nsize=[0.5]",
        "kind='particles'\nsprite='smoke-puff'\nburst=20\nsize=[0.3, 0.9]",
        "kind='particles'\nsprite='smoke-puff'\nburst=1\nsize=[0.6]",
    ] {
        assert!(turns(&e(turning)).is_some(), "{turning}");
    }
    for standing in [
        "kind='sprite'\nsprite='crater'\nalign='ground'\nsize=[3]",
        "kind='mesh'\nmesh='cut'\nsprite='rift-cut'\nsize=[2]",
        "kind='particles'\nsprite='rift-cut'\nalign='along'\nrate=20\nsize=[1.3]",
        "kind='particles'\nsprite='smoke-puff'\nburst=20\nsize=[0.3, 0.6]",
        "kind='particles'\nsprite='ember'\nburst=1\nsize=[0.1]",
        "kind='ribbon'\nsprite='streak'\nsize=[0.1]",
        "kind='ribbon'\nsprite='streak'\nsize=[0.9]\nplanes=2",
        "kind='particles'\nmesh='sliver'\nsprite='rough-glass'\nburst=2\nsize=[0.9]",
        "kind='mesh'\nmesh='rift'\nsprite='seam-line'\nsize=[8]",
        "kind='mesh'\nmesh='shell'\nround=true\nsprite='glow'\nsize=[3]",
    ] {
        assert_eq!(turns(&e(standing)), None, "{standing}");
    }
}

//! The lab's fighters in the real character kits (native only). In the
//! browser the page resolves each fighter's look against the kit manifest
//! (`web/src/domain/appearance.ts`, `renderSpec`) and hands the client the
//! result; a native run has no page, so nothing asked for a kit and every
//! fighter kept its procedural stand-in. This builds the same specs from
//! the same prepared manifest, for a few fixed looks.
use std::path::Path;

use bevy::prelude::*;
use serde_json::{Value, json};

use crate::palette;

/// One fighter's look: an option id per group the kit offers (a group not
/// named takes its first option with nothing on, or its first), and the
/// palette swatches its skin and hair are tinted to.
pub(super) struct Look {
    body: &'static str,
    options: &'static [(&'static str, &'static str)],
    skin: palette::Swatch,
    hair: palette::Swatch,
}

/// The caster (the game's default look), its enemy, its ally and the enemy
/// out of the way.
pub(super) const LOOKS: [Look; 4] = [
    Look {
        body: "male",
        options: &[("hair", "Hair_SweptBack"), ("brows", "Brows_Natural")],
        skin: palette::SKIN_NATURAL,
        hair: palette::HAIR_AUBURN,
    },
    Look {
        body: "male",
        options: &[
            ("hair", "Hair_CloseCrop"),
            ("brows", "Brows_Bold"),
            ("beard", "Beard_Full"),
            ("face", "broad"),
        ],
        skin: palette::SKIN_TAN,
        hair: palette::HAIR_BLACK,
    },
    Look {
        body: "male",
        options: &[("hair", "Hair_TiedBack"), ("brows", "Brows_Fine")],
        skin: palette::SKIN_FAIR,
        hair: palette::HAIR_BLONDE,
    },
    Look {
        body: "male",
        options: &[("hair", "Hair_CloseCrop"), ("brows", "Brows_Natural")],
        skin: palette::SKIN_BROWN,
        hair: palette::HAIR_BLACK,
    },
];

/// The caster in the female kit ([`super::Staging::female`]).
const FEMALE: Look = Look {
    body: "female",
    options: &[("hair", "Hair_Waves"), ("brows", "Brows_Natural")],
    skin: palette::SKIN_NATURAL,
    hair: palette::HAIR_AUBURN,
};

/// The average colour of the atlases a tint multiplies, as in
/// `appearance.ts` (`skinAtlas`, `hairAtlas`, `irisAtlas`).
const SKIN_ATLAS: [f32; 3] = [0.86, 0.62, 0.48];
const HAIR_ATLAS: [f32; 3] = [0.8, 0.8, 0.78];
const IRIS_ATLAS: [f32; 3] = [0.59, 0.59, 0.59];

fn tint(swatch: palette::Swatch, atlas: [f32; 3]) -> Value {
    // Divided in linear light, as the engine multiplies.
    let rgb = Color::srgb_from_array(swatch.srgb()).to_linear();
    let atlas = Color::srgb_from_array(atlas).to_linear();
    let tint = Srgba::from(LinearRgba {
        red: rgb.red / atlas.red,
        green: rgb.green / atlas.green,
        blue: rgb.blue / atlas.blue,
        alpha: 1.0,
    });
    json!([tint.red, tint.green, tint.blue])
}

/// The roster the client's appearance channel takes, from the manifest
/// `scripts/prepare_character.py` writes, for `fighters` of them: past the
/// fourth the looks come round again.
pub(super) fn roster(
    assets: &Path,
    fighters: usize,
    female: &[Option<usize>],
    (undead, hair): (bool, Option<usize>),
) -> Result<String, String> {
    let path = assets.join("character.json");
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let manifest: Value =
        serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    let kits = manifest["kits"].as_array().map_or(&[][..], Vec::as_slice);
    let specs = LOOKS
        .iter()
        .cycle()
        .take(fighters)
        .enumerate()
        .map(|(actor, look)| {
            let look = if female.contains(&Some(actor)) {
                &FEMALE
            } else {
                look
            };
            let ancestry = if undead && actor == 0 {
                "undead"
            } else {
                "human"
            };
            let kit = kits
                .iter()
                .find(|kit| kit["ancestry"] == ancestry && kit["body"] == look.body)
                .ok_or_else(|| format!("{}: no {ancestry} {} kit", path.display(), look.body))?;
            Ok(spec(kit, look, hair.filter(|_| actor == 0)))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(json!({ "specs": specs }).to_string())
}

/// `renderSpec` for a look with no outfit pieces (the shipped kits have
/// none): the chosen options' nodes and the uncovered body show. `hair` is
/// one of the kit's styles by its place, instead of the look's.
fn spec(kit: &Value, look: &Look, hair: Option<usize>) -> Value {
    let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
    let mut shown = list(&kit["regions"]);
    let mut parts: Vec<(Value, bool)> = Vec::new();
    let mut weights = Value::Null;
    for (group, options) in kit["groups"].as_object().into_iter().flatten() {
        let options = list(options);
        let wanted = look.options.iter().find(|(name, _)| name == group);
        let placed = hair
            .filter(|_| group == "hair")
            .and_then(|i| options.get(i));
        let chosen = placed
            .or_else(|| {
                options
                    .iter()
                    .find(|option| wanted.is_some_and(|(_, id)| option["id"] == *id))
            })
            .or_else(|| options.iter().find(|option| option["id"] == "none"))
            .or_else(|| options.first());
        if let Some(chosen) = chosen {
            shown.extend(list(&chosen["nodes"]));
            if group == "face" {
                weights = chosen["weights"].clone();
            }
        }
        for option in &options {
            parts.extend(list(&option["nodes"]).into_iter().map(|node| (node, false)));
        }
    }
    parts.extend(list(&kit["regions"]).into_iter().map(|node| (node, false)));
    for (node, on) in &mut parts {
        *on = shown.contains(node);
    }
    let materials: Vec<Value> = kit["materials"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(name, material)| {
            let tint = match material["tint"].as_str() {
                Some("skin") => tint(look.skin, SKIN_ATLAS),
                Some("hair" | "brows" | "facialHair") => tint(look.hair, HAIR_ATLAS),
                Some("eyes") => tint(palette::EYE_BROWN, IRIS_ATLAS),
                _ => json!([1.0, 1.0, 1.0]),
            };
            let texture = material["variants"][0]["texture"].clone();
            json!({ "name": name, "tint": tint, "texture": texture })
        })
        .collect();
    let morphs: Vec<Value> = if weights.is_array() {
        list(&kit["morphNodes"])
            .into_iter()
            .map(|node| {
                let targets = node.as_str().map(|name| &kit["faceTargets"][name]);
                let Some(targets) = targets.and_then(Value::as_array) else {
                    return json!({ "node": node, "weights": weights });
                };
                let targets: Vec<_> = targets.iter().filter_map(Value::as_u64).collect();
                let mut placed =
                    vec![json!(0.0); targets.iter().max().map_or(0, |t| *t as usize + 1)];
                for (target, weight) in targets.iter().zip(list(&weights)) {
                    placed[*target as usize] = weight;
                }
                json!({ "node": node, "weights": placed })
            })
            .collect()
    } else {
        Vec::new()
    };
    json!({
        "kit": {
            "id": kit["id"],
            "path": kit["path"],
            "sole": kit["sole"],
            "top": kit["top"],
            "ancestry": kit["ancestry"],
            "body": kit["body"],
        },
        "parts": parts,
        "materials": materials,
        "morph": null,
        "morphs": morphs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every look names options the shipped kit has, and its spec is one
    /// the client accepts.
    #[test]
    fn the_labs_looks_resolve_against_the_shipped_kit() {
        for look in LOOKS.iter().chain([&FEMALE]) {
            let path = format!(
                "{}/../../assets/characters/kits/meshy-human-{}/kit.json",
                env!("CARGO_MANIFEST_DIR"),
                look.body
            );
            let kit: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
            for (group, id) in look.options {
                assert!(
                    kit["groups"][group]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|option| option["id"] == *id),
                    "{group} {id}"
                );
            }
            let parsed = crate::appearance::Spec::from_value(&spec(&kit, look, None)).unwrap();
            assert_eq!(parsed.visible("Body_Head"), Some(true));
            assert_eq!(parsed.visible(look.options[0].1), Some(true));
            let hair = parsed
                .parts
                .iter()
                .filter(|(part, on)| part.starts_with("Hair_") && *on)
                .count();
            assert_eq!(hair, 1);
        }
    }
}

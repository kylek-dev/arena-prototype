//! Bevy's shading without the work that shows in no pixel
//! ([ADR 0229](../../../docs/decisions/0229-a-quicker-hub.md)).
//!
//! Two of its shaders, for surfaces and for the air, are changed as they load,
//! before any pipeline is made of them, as `character_light.rs` changes another:
//!
//! - **Lamps** (`lamp_light.wesl`): one out of a point's reach, or behind it,
//!   is left at once, and what all of them share is computed once.
//! - **The sun behind a surface** is left before its shadow is looked up.
//! - **The mist's sun**: Bevy looks the shadow up again for every pixel to
//!   colour the mist before it. It is left out where the sun would add less
//!   than [`UNSEEN`], and so is a copy of the whole light for each pixel.
//! - **The marched air** was marched three times over: for the sun, for the
//!   fill, which casts no shadow and gives the air nothing, and for lamps, none
//!   of which are marked to light the air. Once is enough.
//!
//! The picture is the same but for rounding and [`UNSEEN`]. That holds for the
//! lights this game has: point lights with no size and no shadow, and one light in
//! the air, the sun; a test looks for others. Presentation only.
use bevy::{
    asset::AssetEventSystems,
    prelude::*,
    shader::{Shader, Source},
};

/// The least light, exposed (1 is white), worth a look at the shadow map:
/// an eighth of a step of the screen's 256 in the middle of its range.
const UNSEEN: &str = "0.0005";
const LAMPS: &str = include_str!("lamp_light.wesl");

/// What lamps with more to them than ours are made of: these keep Bevy's loop.
const PLAIN: &str = "!STANDARD_MATERIAL_CLEARCOAT && !STANDARD_MATERIAL_ANISOTROPY \
    && !STANDARD_MATERIAL_DIFFUSE_TRANSMISSION && !LIGHTMAP && !LIGHT_TEXTURES && !CONTACT_SHADOWS";

type Change = fn(&str) -> Option<String>;

/// Bevy's shaders and what is done to each.
const CHANGES: [(&str, Change); 2] = [
    ("embedded://bevy_pbr/render/pbr_functions.wesl", surfaces),
    (
        "embedded://bevy_pbr/volumetric_fog/volumetric_fog.wesl",
        air,
    ),
];

pub(crate) struct QuickShadingPlugin;

impl Plugin for QuickShadingPlugin {
    fn build(&self, app: &mut App) {
        // Before the render world takes this frame's shaders.
        app.add_systems(PostUpdate, change.before(AssetEventSystems));
    }
}

/// Changes each of Bevy's shaders once, as soon as it has loaded.
fn change(
    mut done: Local<[bool; CHANGES.len()]>,
    server: Option<Res<AssetServer>>,
    shaders: Option<ResMut<Assets<Shader>>>,
) {
    if done.iter().all(|done| *done) {
        return;
    }
    let (Some(server), Some(mut shaders)) = (server, shaders) else {
        return;
    };
    for ((path, change), done) in CHANGES.iter().zip(done.iter_mut()) {
        if *done {
            continue;
        }
        let Some(handle) = server.get_handle::<Shader>(*path) else {
            continue;
        };
        let Some(mut shader) = shaders.get_mut(&handle) else {
            continue;
        };
        *done = true;
        let changed = match &shader.source {
            Source::Wesl(source) => change(source),
            _ => None,
        };
        match changed {
            Some(source) => shader.source = Source::Wesl(source.into()),
            None => error!("Bevy's {path} has changed; it draws as it came, slower"),
        }
    }
}

/// `text` with its only `from` made `to`.
fn once(text: &str, from: &str, to: &str) -> Option<String> {
    (text.matches(from).count() == 1).then(|| text.replacen(from, to, 1))
}

fn surfaces(source: &str) -> Option<String> {
    // The loop over lamps, whole: from its comment to the next loop's.
    let from = source.find("    // Point lights (direct)\n")?;
    let to = from + source[from..].find("    // Spot lights (direct)\n")?;
    let bevys = &source[from..to];
    let text = format!(
        "{}@if({PLAIN}) {{\n{LAMPS}}}\n@else {{\n{bevys}}}\n{}",
        &source[..from],
        &source[to..]
    );
    // The suns: `continue` before the shadow and the light.
    let text = once(
        &text,
        "        let light = &view_bindings::lights.directional_lights[i];\n",
        &format!(
            "        let light = &view_bindings::lights.directional_lights[i];\n\
             @if({PLAIN})\n        if dot(in.N, (*light).direction_to_light.xyz) <= 0.0 {{ continue; }}\n"
        ),
    )?;
    // The mist.
    let text = once(
        &text,
        "    if fog_params.directional_light_color.a > 0.0 {\n",
        "    // The most of the sun's colour that shows at this distance.\n    \
             let thick = distance * fog_params.be.x;\n    \
             let share = select(1.0, 1.0 - exp(-thick * thick), \
             fog_params.mode == mesh_view_types::FOG_MODE_EXPONENTIAL_SQUARED)\n        \
             * fog_params.directional_light_color.a;\n    \
             if share > 0.0 {\n",
    )?;
    let text = once(
        &text,
        "            let light = view_bindings::lights.directional_lights[i];\n",
        "            let light = &view_bindings::lights.directional_lights[i];\n            \
             if dot(view_to_world_normalized, (*light).direction_to_light) <= 0.0 { continue; }\n",
    )?;
    let text = once(
        &text,
        "dot(view_to_world_normalized, light.direction_to_light),",
        "dot(view_to_world_normalized, (*light).direction_to_light),",
    )?;
    let text = once(
        &text,
        ") * light.color.rgb * view_bindings::view.exposure;\n",
        &format!(
            ") * (*light).color.rgb * view_bindings::view.exposure;\n            \
             if max(scattering_contribution.r, max(scattering_contribution.g, scattering_contribution.b))\n                \
             * share < {UNSEEN} {{ continue; }}\n"
        ),
    )?;
    once(
        &text,
        "if ((light.flags & mesh_view_types::DIRECTIONAL",
        "if (((*light).flags & mesh_view_types::DIRECTIONAL",
    )
}

fn air(source: &str) -> Option<String> {
    // A light of no cascade is outside every shadow map, where Bevy gives the
    // air nothing of it.
    let text = once(
        source,
        "        let L = (*light).direction_to_light.xyz;\n",
        "        if (*light).num_cascades == 0u { continue; }\n        \
             let L = (*light).direction_to_light.xyz;\n",
    )?;
    once(
        &text,
        "    // Point lights and Spot lights\n",
        "    // No lamp lights the air; `step_count` only keeps what follows reachable.\n    \
             if step_count > 0u {\n        \
             return vec4(accumulated_color, 1.0 - background_alpha);\n    }\n\n    \
             // Point lights and Spot lights\n",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bevy's own files, as this build has them.
    fn bevys(file: &str) -> String {
        let home = std::env::var_os("CARGO_HOME").map_or_else(
            || std::path::PathBuf::from(std::env::var_os("HOME").unwrap()).join(".cargo"),
            Into::into,
        );
        std::fs::read_dir(home.join("registry/src"))
            .unwrap()
            .find_map(|index| {
                let source = index.unwrap().path().join("bevy_pbr-0.20.1/src").join(file);
                std::fs::read_to_string(source).ok()
            })
            .expect("Bevy's source is where cargo keeps it")
    }

    #[test]
    fn every_change_finds_its_place_in_bevys_shaders_and_strangers_are_left_alone() {
        for (path, change) in CHANGES {
            let file = path.strip_prefix("embedded://bevy_pbr/").unwrap();
            let source = bevys(file);
            let changed = change(&source).expect(path);
            assert!(changed.len() > source.len());
            // Bevy's own loop is still there for the lamps ours is not for.
            assert_eq!(
                changed.matches("lighting::point_light(").count(),
                source.matches("lighting::point_light(").count()
            );
            assert!(change("fn fragment() {}").is_none());
        }
    }

    /// `lamp_light.wesl` leaves out a lamp's size and shadow, and the air
    /// every light but the sun.
    #[test]
    fn no_lamp_has_a_size_or_a_shadow_and_only_the_haze_lights_the_air() {
        let sources = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut folders = vec![sources];
        let mut lamps = 0;
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                    continue;
                }
                if path.extension().is_none_or(|kind| kind != "rs") {
                    continue;
                }
                if path
                    .file_name()
                    .is_some_and(|name| name == "quick_shading.rs")
                {
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap();
                for lamp in text.split("PointLight {").skip(1) {
                    let lamp = &lamp[..lamp.find("..default()").unwrap_or(0)];
                    lamps += usize::from(!lamp.is_empty());
                    assert!(!lamp.contains("radius:"), "{path:?}");
                    assert!(!lamp.contains("shadow_maps_enabled: true"), "{path:?}");
                }
                assert!(
                    !text.contains("VolumetricLight") || path.ends_with("haze.rs"),
                    "{path:?}"
                );
            }
        }
        assert!(lamps >= 4);
    }
}

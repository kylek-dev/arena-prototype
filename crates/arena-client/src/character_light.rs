//! Light for characters in the shade ([ADR 0186](../../../docs/decisions/0186-light-on-characters-in-the-shade.md)).
//!
//! A fighter's body, gear and held weapons are drawn a little brighter where
//! little light reaches them and get a faint rim from the sky, and their
//! darkest tones keep a share there of what the grade's contrast cuts to black;
//! it fades with light and is gone at `characterLiftUntil`, about the hub's
//! full sun. How much is data (`characterLift`, `characterLiftUntil`,
//! `characterRim` and `characterBlacks` in assets/lighting.json, live through
//! the page's lighting callback).
//!
//! Bevy's lights cannot be kept to some meshes, so this is done in the
//! material: every material worn under a [`FighterBody`] carries the lighting
//! pass id [`PASS`] and the lift's numbers in its attenuation colour. Both are
//! already in `StandardMaterial`'s uniform on every backend and unused by
//! opaque things drawn forward, so there is no new material type, pipeline,
//! texture, light or draw. Bevy's fragment shader gets one branch for that id
//! ([`patched`]); everything else is drawn as before. Bodies drawn as shadows
//! (`shade.rs`) have a material and shader of their own and are not lifted.
//! Presentation only.
use bevy::{asset::AssetEventSystems, prelude::*, shader::Source};

use crate::{appearance::FighterBody, unit_body::brought::Brought};

/// The lighting pass of characters' materials; Bevy's own is 1.
const PASS: u8 = 2;

/// Bevy's fragment shader for `StandardMaterial`.
const BEVYS: &str = "embedded://bevy_pbr/render/pbr.wesl";
/// The line of it where a lit surface has its colour.
const LIT: &str = "out.color = apply_pbr_lighting(pbr_input);";
/// What the lift uses of that file's imports.
const NEEDS: &str = "pbr_types,";
const LIFT: &str = include_str!("character_light.wesl");

/// The lift, as the lighting preset or the page has it now.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct CharacterLight {
    /// How much of its own colour the deepest shade gives back again.
    pub lift: f32,
    /// The exposed light at which nothing is added any longer.
    pub until: f32,
    pub rim: f32,
    /// Added in the deepest shade, exposed; less than the grade cuts.
    pub blacks: f32,
}

impl CharacterLight {
    fn packed(self) -> Color {
        Color::LinearRgba(LinearRgba::new(
            self.lift,
            self.until,
            self.rim,
            self.blacks,
        ))
    }
}

pub(crate) struct CharacterLightPlugin;

impl Plugin for CharacterLightPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CharacterLight>().add_systems(
            PostUpdate,
            // Before the render world takes this frame's shaders and materials.
            (teach, wear).before(AssetEventSystems),
        );
    }
}

/// `source`, Bevy's shader, with the lift for materials of [`PASS`]; `None`
/// if it is not the shader this was written for.
fn patched(source: &str) -> Option<String> {
    if source.matches(LIT).count() != 1 || !source.contains(NEEDS) {
        return None;
    }
    let branch = format!(
        "{LIT}\n        if pbr_input.material.deferred_lighting_pass_id == {PASS}u {{\n            \
         out.color = character_light(pbr_input, out.color);\n        }}"
    );
    let body = source.replacen(LIT, &branch, 1);
    Some(format!("{body}\n{LIFT}"))
}

/// Adds the lift to Bevy's shader as soon as it has loaded, before any
/// pipeline is made of it.
fn teach(
    mut done: Local<bool>,
    server: Option<Res<AssetServer>>,
    shaders: Option<ResMut<Assets<bevy::shader::Shader>>>,
) {
    if *done {
        return;
    }
    let (Some(server), Some(mut shaders)) = (server, shaders) else {
        return;
    };
    let Some(handle) = server.get_handle::<bevy::shader::Shader>(BEVYS) else {
        return;
    };
    let Some(mut shader) = shaders.get_mut(&handle) else {
        return;
    };
    *done = true;
    let taught = match &shader.source {
        Source::Wesl(source) => patched(source),
        _ => None,
    };
    match taught {
        Some(source) => shader.source = Source::Wesl(source.into()),
        None => error!("Bevy's shader has changed; characters get no light of their own in shade"),
    }
}

/// Marks what fighters wear, once per material, and follows the page.
#[allow(clippy::type_complexity)]
fn wear(
    light: Res<CharacterLight>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    worn: Query<(Entity, &MeshMaterial3d<StandardMaterial>)>,
    changed: Query<Entity, Changed<MeshMaterial3d<StandardMaterial>>>,
    parents: Query<&ChildOf>,
    bodies: Query<(), Or<(With<FighterBody>, With<Brought>)>>,
) {
    let packed = light.packed();
    let mut mark = |entity: Entity| {
        let Ok((_, material)) = worn.get(entity) else {
            return;
        };
        let stale = materials.get(material.id()).is_some_and(|material| {
            material.deferred_lighting_pass_id != PASS || material.attenuation_color != packed
        });
        if stale
            && parents.iter_ancestors(entity).any(|at| bodies.contains(at))
            && let Some(mut material) = materials.get_mut(material.id())
        {
            material.deferred_lighting_pass_id = PASS;
            material.attenuation_color = packed;
        }
    };
    if light.is_changed() {
        worn.iter().for_each(|(entity, _)| mark(entity));
    } else {
        changed.iter().for_each(mark);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lighting::Settings;

    fn preset() -> CharacterLight {
        Settings::default().character()
    }

    /// The most `character_light.wesl`'s `form` gives: facing up and the viewer.
    const FORM: f32 = 1.2;

    /// What `character_light.wesl` makes of a white matte point with this much
    /// exposed light, where it lifts most, its rim and blacks apart.
    fn drawn(light: f32, with: CharacterLight) -> f32 {
        light * (1.0 + with.lift * FORM * shade(light, with))
    }

    fn shade(light: f32, with: CharacterLight) -> f32 {
        let t = (light / with.until.max(0.001)).clamp(0.0, 1.0);
        1.0 - t * t * (3.0 - 2.0 * t)
    }

    #[test]
    fn shade_is_lifted_sun_is_not_and_more_light_never_looks_darker() {
        let light = preset();
        assert!(light.lift > 0.0 && light.rim >= 0.0);
        let mut last = 0.0;
        for step in 1..=400 {
            let at = step as f32 / 100.0;
            let shown = drawn(at, light);
            assert!(shown > last, "{at}: {shown} after {last}");
            assert!(shown >= at);
            last = shown;
        }
        assert_eq!(drawn(light.until, light), light.until);
        assert_eq!(drawn(3.0, light), 3.0);
        // Nor at the most the page may ask.
        let most = CharacterLight {
            lift: Settings::MAX_LIFT,
            ..light
        };
        let shown: Vec<f32> = (0..200).map(|i| drawn(i as f32 / 100.0, most)).collect();
        assert!(shown.windows(2).all(|pair| pair[0] < pair[1]));
    }

    /// The grade as Bevy applies it to the darkest tones, before its gamma.
    fn graded(tone: f32) -> f32 {
        let contrast = Settings::default().contrast();
        (0.5 + (tone - 0.5) * contrast).max(0.0)
    }

    #[test]
    fn the_darkest_skin_in_the_hubs_shade_keeps_its_hue_and_black_stays_black() {
        let light = preset();
        assert_eq!(graded(light.blacks), 0.0, "black is lifted to grey");
        let skin = crate::palette::color(crate::palette::SKIN_EBONY)
            .to_linear()
            .to_vec3();
        // What it sends back there, exposed (ADR 0186): its own colour's
        // share of the light, and the ambient light's sheen (300 cd/m² by
        // Bevy's 0.45 and 0.66 for a reflectance of 0.04, at EV 10).
        let sheen = 300.0 * 0.45 * 0.66 * 0.04 / (1.2 * 1024.0);
        let lit = skin * 0.26 + sheen;
        assert_eq!(graded(lit.y), 0.0, "without it, green is cut to nothing");
        let given = skin * (drawn(0.26, light) - 0.26);
        let shown = (lit + given + light.blacks * shade(0.26, light))
            .to_array()
            .map(graded);
        assert!(shown[0] > shown[1] && shown[1] > shown[2] && shown[2] > 0.0);
        assert!(shown[0] < skin.x, "still in shade");
    }

    /// The ACES curve as Bevy fits it (`tonemapping.wesl`), of one grey tone,
    /// in the screen's 0 to 255.
    fn filmed(tone: f32) -> f32 {
        let shown = (tone * (tone + 0.024_578_6) - 0.000_090_537)
            / (tone * (0.983_729 * tone + 0.432_951) + 0.238_081);
        Color::linear_rgb(shown.max(0.0), 0.0, 0.0).to_srgba().red * 255.0
    }

    /// A dark map's curve takes far more from the darkest tones than the
    /// preset's; what characters get back makes up for it (the hub's shade
    /// shows Ebony as 33, 20, 14 and black cloth as 4, ADR 0186).
    #[test]
    fn the_darkest_skin_is_clear_in_a_dark_maps_shade() {
        let scene = crate::arena_scene::Scene::of("drowned-cathedral").unwrap();
        let light = Settings::default().in_scene(scene).character();
        let skin = crate::palette::color(crate::palette::SKIN_EBONY)
            .to_linear()
            .to_vec3();
        // The church's shade on an upright white surface, exposed, and its
        // sheen: worked out from its ambient light and its sky's mean, by
        // what ADR 0186 measured of the Colosseum's.
        let (at, sheen) = (0.39, 0.004);
        let shown = |with: CharacterLight| {
            (skin * drawn(at, with) + sheen + with.blacks * shade(at, with))
                .to_array()
                .map(filmed)
        };
        let (with, without) = (shown(light), shown(CharacterLight::default()));
        assert!(with[0] > with[1] && with[1] > with[2], "{with:?}");
        assert!(with[0] > 28.0 && with[2] > 12.0, "{with:?}");
        assert!(without[0] < 16.0, "{without:?}");
        assert!(filmed(light.blacks) < 6.0, "black is lifted to grey");
        // Nor does more light look darker with this lift.
        let tones: Vec<f32> = (0..300).map(|i| drawn(i as f32 / 100.0, light)).collect();
        assert!(tones.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn bevys_shader_gets_one_branch_and_an_unknown_one_is_left_alone() {
        let bevys =
            format!("import package::render::{{pbr_types, a}};\nfn fragment() {{\n    {LIT}\n}}\n");
        let taught = patched(&bevys).unwrap();
        assert_eq!(taught.matches(LIT).count(), 1);
        assert_eq!(taught.matches("fn character_light(").count(), 1);
        assert!(taught.contains("deferred_lighting_pass_id == 2u"));
        assert!(patched("import package::pbr_types, fragment").is_none());
        assert!(patched(LIT).is_none());
        assert!(patched(&format!("pbr_types,{LIT}{LIT}")).is_none());
    }

    #[test]
    fn only_what_a_fighter_wears_is_marked_and_it_follows_the_page() {
        let mut app = App::new();
        app.init_resource::<Assets<StandardMaterial>>()
            .insert_resource(preset())
            .add_systems(Update, wear);
        let mut paint = || {
            app.world_mut()
                .resource_mut::<Assets<StandardMaterial>>()
                .add(StandardMaterial::default())
        };
        let (skin, wall, blade) = (paint(), paint(), paint());
        let world = app.world_mut();
        let body = world.spawn(FighterBody(0)).id();
        let socket = world.spawn(ChildOf(body)).id();
        world.spawn((ChildOf(body), MeshMaterial3d(skin.clone())));
        world.spawn(MeshMaterial3d(wall.clone()));
        app.update();
        // A weapon that comes to hand later.
        app.world_mut()
            .spawn((ChildOf(socket), MeshMaterial3d(blade.clone())));
        app.update();
        let state = |app: &App, handle: &Handle<StandardMaterial>| {
            let materials = app.world().resource::<Assets<StandardMaterial>>();
            let material = materials.get(handle).unwrap();
            (
                material.deferred_lighting_pass_id,
                material.attenuation_color,
            )
        };
        let plain = StandardMaterial::default();
        let untouched = (plain.deferred_lighting_pass_id, plain.attenuation_color);
        assert_ne!(untouched.0, PASS);
        assert_eq!(state(&app, &skin), (PASS, preset().packed()));
        assert_eq!(state(&app, &blade), (PASS, preset().packed()));
        assert_eq!(state(&app, &wall), untouched);
        let off = CharacterLight::default();
        *app.world_mut().resource_mut::<CharacterLight>() = off;
        app.update();
        assert_eq!(state(&app, &skin), (PASS, off.packed()));
        assert_eq!(state(&app, &wall), untouched);
    }
}

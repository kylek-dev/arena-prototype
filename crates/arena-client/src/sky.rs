//! The painted skies: original cubemaps rendered offline by `arena-textures`
//! (see `crates/arena-textures/src/sky.rs`) and shipped as vertically
//! stacked PNGs: the arena's day, or the sky of the map's own scene
//! (`arena_scene`), and the hub's dusk (ADR 0195). The hub shows its
//! mountains (`peaks`, ADR 0224) and takes only its light from the dusk,
//! which then never goes to the graphics card. Loading them
//! is presentation only; if one fails, the lighting panel's background
//! colour shows instead.
use bevy::asset::RenderAssetUsages;
use bevy::image::{
    ImageAddressMode, ImageArrayLayout, ImageFilterMode, ImageLoaderSettings, ImageSampler,
    ImageSamplerDescriptor,
};
use bevy::light::{EnvironmentMapLight, Skybox};
use bevy::prelude::*;
use bevy::render::render_resource::{TextureViewDescriptor, TextureViewDimension};

use crate::peaks::Peaks;

pub(crate) const PATH: &str = "textures/sky.png";
pub(crate) const DUSK_PATH: &str = "textures/sky-dusk.png";
/// Skybox luminance in cd/m²; with the arena's ~EV 9–10 exposure this keeps
/// the painted colours near their authored values after tonemapping.
pub(crate) const BRIGHTNESS: f32 = 1000.0;
/// How bright the lit floor is beside the palette's sand, as the sky light
/// sees it from below.
const GROUND_BOUNCE: f32 = 0.9;
/// The same of the hub's dark flagstones.
const DUSK_BOUNCE: f32 = 0.6;

/// One painted sky and the light it casts.
#[derive(Default)]
struct Look {
    image: Option<Handle<Image>>,
    /// Viewed as a cube, or failed to load.
    done: bool,
    failed: bool,
    light: Option<(Handle<Image>, Handle<Image>)>,
}

impl Look {
    /// `usage`: a sky read only for its light stays off the card.
    fn load(server: &AssetServer, path: &'static str, usage: RenderAssetUsages) -> Self {
        let image = server
            .load_builder()
            .with_settings(move |settings: &mut ImageLoaderSettings| {
                settings.asset_usage = usage;
                settings.array_layout = Some(ImageArrayLayout::RowCount { rows: 6 });
                settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                    address_mode_u: ImageAddressMode::ClampToEdge,
                    address_mode_v: ImageAddressMode::ClampToEdge,
                    address_mode_w: ImageAddressMode::ClampToEdge,
                    mag_filter: ImageFilterMode::Linear,
                    min_filter: ImageFilterMode::Linear,
                    ..default()
                });
            })
            .load(path);
        Self {
            image: Some(image),
            ..default()
        }
    }

    fn waiting(&self, id: AssetId<Image>) -> bool {
        !self.done && self.image.as_ref().is_some_and(|image| image.id() == id)
    }

    /// Views the loaded six-layer array as a cube and works out its light;
    /// `true` once, when that is done (or it failed to load).
    fn settle(
        &mut self,
        server: &AssetServer,
        images: &mut Assets<Image>,
        held: &mut crate::textures::MipQueue,
        ground: Vec3,
    ) -> bool {
        let Some(handle) = self.image.as_ref().filter(|_| !self.done) else {
            return false;
        };
        let id = handle.id();
        if server
            .get_load_state(id)
            .is_some_and(|state| state.is_failed())
        {
            warn!("Sky texture failed to load; keeping the background colour");
            self.done = true;
            self.failed = true;
            return true;
        }
        let Some(mut image) = images.get_mut(id) else {
            return false;
        };
        make_cube(&mut image);
        // Sent to the GPU once, as a cube (it was 25 MB twice).
        held.release(&mut image, id);
        let light = crate::skylight::bake(&image, ground);
        drop(image);
        if light.is_none() {
            warn!("Sky texture is not a stacked cube; the sky casts no light");
        }
        self.light = light.map(|(diffuse, specular)| (images.add(diffuse), images.add(specular)));
        self.done = true;
        true
    }
}

/// The sky the camera shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Shown {
    #[default]
    None,
    Day,
    Dusk,
}

#[derive(Resource, Default)]
pub(crate) struct Sky {
    day: Look,
    /// Loaded as soon as no arena map is in front, and kept.
    dusk: Look,
    /// What is seen in its place, asked for with it.
    peaks: Option<Peaks>,
    /// Everything of [`Self::peaks`] is in, or never will be.
    peaks_settled: bool,
}

impl Sky {
    /// Whether the hub's own sky is in place.
    pub(crate) fn dusk_ready(&self) -> bool {
        self.dusk.done && self.peaks_settled
    }
    pub(crate) fn peaks(&self) -> Option<&Peaks> {
        self.peaks.as_ref()
    }
    /// Whether `id` is a sky's image, not yet viewed as a cube: it is
    /// kept from the GPU until then (`textures::hold_until_prepared`).
    pub(crate) fn waiting(&self, id: AssetId<Image>, images: &Assets<Image>) -> bool {
        let peaks = self.peaks.as_ref();
        self.day.waiting(id)
            || self.dusk.waiting(id)
            || peaks.is_some_and(|peaks| peaks.waiting(id, images))
    }
    /// Whether the sky over what is in front is in place: the day with an
    /// arena map (`map`), else the dusk.
    pub(crate) fn ready_over(&self, map: bool) -> bool {
        if map {
            self.day.done
        } else {
            self.dusk_ready()
        }
    }
    /// The day comes and goes with the arena map under it (`map_package`).
    /// `path` is the Colosseum's ([`PATH`]) or that of the map's scene.
    pub(crate) fn load_day(&mut self, server: &AssetServer, path: &'static str) {
        self.day = Look::load(server, path, RenderAssetUsages::default());
    }
    pub(crate) fn drop_day(&mut self) {
        self.day = Look::default();
    }
    /// The day alone, without a map under it (the infusion lab, ADR 0206):
    /// once, when it is in, what hangs it on a camera.
    pub(crate) fn settle_day(
        &mut self,
        server: &AssetServer,
        images: &mut Assets<Image>,
        held: &mut crate::textures::MipQueue,
    ) -> Option<(Skybox, Option<EnvironmentMapLight>)> {
        if !self.day.settle(server, images, held, sand()) || self.day.failed {
            return None;
        }
        let skybox = Skybox {
            image: self.day.image.clone(),
            brightness: BRIGHTNESS,
            ..default()
        };
        let light = self.day.light.as_ref();
        let light = light.map(|(diffuse, specular)| EnvironmentMapLight {
            diffuse_map: diffuse.clone(),
            specular_map: specular.clone(),
            intensity: crate::lighting::Settings::default().sky(),
            ..default()
        });
        Some((skybox, light))
    }
    /// The day's textures: the painted sky and the light it casts.
    pub(crate) fn day_images(&self) -> impl Iterator<Item = AssetId<Image>> + '_ {
        let light = self.day.light.iter();
        let light = light.flat_map(|(diffuse, specular)| [diffuse.id(), specular.id()]);
        self.day.image.iter().map(Handle::id).chain(light)
    }
}

fn bounce(swatch: crate::palette::Swatch, share: f32) -> Vec3 {
    crate::palette::color(swatch).to_linear().to_vec3() * share
}

/// The arena's lit sand, as the sky's light sees it from below.
fn sand() -> Vec3 {
    bounce(crate::palette::SAND_6, GROUND_BOUNCE)
}

/// Prepares each sky as it loads and hangs the one that belongs to where the
/// player is: the arena's day over an arena map, the hub's dusk elsewhere.
/// With neither in place the camera shows none, so it never keeps the day of
/// a map that has gone. The camera only gains `Skybox` once
/// the view is a cube, so the renderer never binds the image with the wrong
/// dimension.
#[allow(clippy::too_many_arguments)]
pub(crate) fn attach(
    mut commands: Commands,
    server: Res<AssetServer>,
    package: Res<crate::map_package::Package>,
    (hub, front): (
        Option<Res<crate::hub::Hub>>,
        Option<Res<crate::arena_scene::Front>>,
    ),
    mut sky: ResMut<Sky>,
    mut images: ResMut<Assets<Image>>,
    mut held: ResMut<crate::textures::MipQueue>,
    cameras: Query<Entity, With<Camera3d>>,
    mut shown: Local<Shown>,
) {
    let over_map = package.wanted() && !hub.as_deref().is_some_and(crate::hub::Hub::active);
    if sky.dusk.image.is_none() && hub.is_some() && !over_map {
        sky.dusk = Look::load(&server, DUSK_PATH, RenderAssetUsages::MAIN_WORLD);
        sky.peaks = Some(Peaks::load(&server));
    }
    // The lit ground's bounce: what walls and undersides see below the
    // horizon in place of the painted sky's underside.
    let sand = sand();
    let flags = bounce(crate::palette::NIGHT_8, DUSK_BOUNCE);
    let scene = front.as_ref().and_then(|front| front.0);
    let ground = if scene.is_some() { flags } else { sand };
    // Another scene, or the same tried in another light (`still`).
    let mut changed = front.as_ref().is_some_and(|front| front.is_changed());
    // Looked at untouched first, so a settled sky is not marked changed.
    if (sky.day.image.is_some() && !sky.day.done) || (sky.dusk.image.is_some() && !sky.dusk.done) {
        let sky = &mut *sky;
        changed |= sky.day.settle(&server, &mut images, &mut held, ground);
        changed |= sky.dusk.settle(&server, &mut images, &mut held, flags);
    }
    if !sky.peaks_settled
        && let Some(peaks) = &sky.peaks
    {
        if peaks.waiting(peaks.painting.id(), &images)
            && let Some(mut image) = images.get_mut(&peaks.painting)
        {
            make_cube(&mut image);
            held.release(&mut image, peaks.painting.id());
        }
        if sky.dusk.done && peaks.settled(&server) {
            // Without its mountains the hub has the dusk it is lit by.
            if peaks.failed(&server)
                && let Some(dusk) = &sky.dusk.image
                && let Some(mut image) = images.get_mut(dusk)
            {
                image.asset_usage = RenderAssetUsages::default();
            }
            sky.peaks_settled = true;
            changed = true;
        }
    }
    let usable = |look: &Look| look.done && !look.failed;
    let show = if over_map && usable(&sky.day) {
        Shown::Day
    } else if !over_map && usable(&sky.dusk) && sky.peaks_settled {
        Shown::Dusk
    } else {
        Shown::None
    };
    if !changed && show == *shown {
        return;
    }
    *shown = show;
    let (look, brightness, intensity) = if show == Shown::Dusk {
        let look = crate::hub::Look::get();
        (&sky.dusk, look.sky_brightness, look.sky_light)
    } else if let Some(scene) = scene {
        let light = scene.light;
        (&sky.day, light.sky_brightness, light.sky_light)
    } else {
        (
            &sky.day,
            BRIGHTNESS,
            crate::lighting::Settings::default().sky(),
        )
    };
    let mountains = (show == Shown::Dusk)
        .then_some(sky.peaks.as_ref())
        .flatten();
    let seen = mountains
        .filter(|peaks| peaks.painted(&images))
        .map(|peaks| peaks.painting.clone())
        .or_else(|| look.image.clone());
    for camera in &cameras {
        let mut camera = commands.entity(camera);
        if show == Shown::None {
            camera.remove::<(Skybox, EnvironmentMapLight)>();
            continue;
        }
        camera.insert(Skybox {
            image: seen.clone(),
            brightness,
            ..default()
        });
        if let Some((diffuse, specular)) = &look.light {
            camera.insert(EnvironmentMapLight {
                diffuse_map: diffuse.clone(),
                specular_map: specular.clone(),
                intensity,
                ..default()
            });
        }
    }
}

fn make_cube(image: &mut Image) {
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

    #[test]
    fn stacked_faces_become_a_cube_view() {
        let mut image = Image::new_fill(
            Extent3d {
                width: 4,
                height: 24,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            &[255, 255, 255, 255],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        );
        image.reinterpret_stacked_2d_as_array(6).unwrap();
        make_cube(&mut image);
        assert_eq!(image.texture_descriptor.size.depth_or_array_layers, 6);
        assert_eq!(image.width(), image.height());
        assert_eq!(
            image.texture_view_descriptor.unwrap().dimension,
            Some(TextureViewDimension::Cube)
        );
    }
}

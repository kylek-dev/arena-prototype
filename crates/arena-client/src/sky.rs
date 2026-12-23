//! The painted sky: an original 6×1024² cubemap rendered offline by
//! `arena-textures` (see `crates/arena-textures/src/sky.rs`) and shipped as a
//! vertically stacked PNG. Loading it is presentation only; if it fails, the
//! lighting panel's background colour shows instead.
use bevy::image::{
    ImageAddressMode, ImageArrayLayout, ImageFilterMode, ImageLoaderSettings, ImageSampler,
    ImageSamplerDescriptor,
};
use bevy::light::{EnvironmentMapLight, Skybox};
use bevy::prelude::*;
use bevy::render::render_resource::{TextureViewDescriptor, TextureViewDimension};

pub(crate) const PATH: &str = "textures/sky.png";
/// Skybox luminance in cd/m²; with the arena's ~EV 9–10 exposure this keeps
/// the painted colours near their authored values after tonemapping.
pub(crate) const BRIGHTNESS: f32 = 1000.0;
/// How bright the lit floor is beside the palette's sand, as the sky light
/// sees it from below.
const GROUND_BOUNCE: f32 = 0.9;

#[derive(Resource)]
pub(crate) struct Sky {
    image: Handle<Image>,
    done: bool,
}

impl Sky {
    pub(crate) fn ready(&self) -> bool {
        self.done
    }
    /// Whether `id` is the sky's image, not yet viewed as a cube: it is
    /// kept from the GPU until then (`textures::hold_until_prepared`).
    pub(crate) fn waiting(&self, id: AssetId<Image>) -> bool {
        !self.done && self.image.id() == id
    }
    pub(crate) fn load(server: &AssetServer) -> Self {
        let image = server
            .load_builder()
            .with_settings(|settings: &mut ImageLoaderSettings| {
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
            .load(PATH);
        Self { image, done: false }
    }
}

/// Views the loaded six-layer array as a cube, then attaches the skybox. The
/// camera only gains `Skybox` once the view is a cube, so the renderer never
/// binds the image with the wrong dimension.
pub(crate) fn attach(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut sky: ResMut<Sky>,
    mut images: ResMut<Assets<Image>>,
    mut held: ResMut<crate::textures::MipQueue>,
    cameras: Query<Entity, With<Camera3d>>,
) {
    if sky.done {
        return;
    }
    if server
        .get_load_state(sky.image.id())
        .is_some_and(|state| state.is_failed())
    {
        warn!("Sky texture failed to load; keeping the background colour");
        sky.done = true;
        return;
    }
    let Some(mut image) = images.get_mut(sky.image.id()) else {
        return;
    };
    make_cube(&mut image);
    // Sent to the GPU once, as a cube (it was 25 MB twice).
    held.release(&mut image, sky.image.id());
    // The lit floor's bounce, a warm sand: what walls and undersides see
    // below the horizon in place of the painted sky's dark underside.
    let ground = crate::palette::color(crate::palette::SAND_6)
        .to_linear()
        .to_vec3()
        * GROUND_BOUNCE;
    let light = crate::skylight::bake(&image, ground);
    drop(image);
    let light = light.map(|(diffuse, specular)| EnvironmentMapLight {
        diffuse_map: images.add(diffuse),
        specular_map: images.add(specular),
        intensity: crate::lighting::Settings::default().sky(),
        ..default()
    });
    if light.is_none() {
        warn!("Sky texture is not a stacked cube; the sky casts no light");
    }
    for camera in &cameras {
        let mut camera = commands.entity(camera);
        camera.insert(Skybox {
            image: Some(sky.image.clone()),
            brightness: BRIGHTNESS,
            ..default()
        });
        if let Some(light) = &light {
            camera.insert(light.clone());
        }
    }
    sky.done = true;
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
    use bevy::asset::RenderAssetUsages;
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

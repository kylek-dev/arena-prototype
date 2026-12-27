//! Ambient occlusion baked into imported models ([ADR 0069](../../../docs/decisions/0069-lighting-pass-and-graphics-quality.md)).
//!
//! Bevy's screen-space occlusion needs compute features that neither browser
//! backend gives it in 0.20, so the hub's models carry occlusion baked
//! offline (`scripts/hub/build_hub_models.py`) as their glTF occlusion map.
//! Bevy darkens only indirect light with it, the sky's and the ambient, as
//! the creases, eaves and window recesses of a real building would be.
//!
//! The Ambient occlusion graphics preference switches it: turned off, each
//! material's map is set aside here and put back when it is turned on again.
//! Presentation only.
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

#[derive(Resource)]
pub(crate) struct Baked {
    /// What the graphics preference asks for.
    pub enabled: bool,
    /// What the materials currently show.
    shown: bool,
    /// Maps set aside while occlusion is off.
    stashed: HashMap<AssetId<StandardMaterial>, Handle<Image>>,
}

impl Default for Baked {
    fn default() -> Self {
        Self {
            enabled: true,
            shown: true,
            stashed: HashMap::default(),
        }
    }
}

impl Baked {
    /// Lets go of the maps set aside for materials that have gone with
    /// their arena map.
    pub(crate) fn forget(&mut self, images: &std::collections::HashSet<AssetId<Image>>) {
        self.stashed
            .retain(|_, image| !images.contains(&image.id()));
    }
}

/// Brings materials in line with the preference: all of them when it
/// changes, and each newly loaded one while it is off.
pub(crate) fn apply(
    mut baked: ResMut<Baked>,
    mut events: MessageReader<AssetEvent<StandardMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let added: Vec<AssetId<StandardMaterial>> = events
        .read()
        .filter_map(|event| match event {
            AssetEvent::Added { id } => Some(*id),
            // A map's material may have used a map it shares with the hub.
            AssetEvent::Removed { id } => {
                baked.stashed.remove(id);
                None
            }
            _ => None,
        })
        .collect();
    if baked.enabled {
        if !baked.shown {
            for (id, image) in baked.stashed.drain() {
                if let Some(mut material) = materials.get_mut(id) {
                    material.occlusion_texture = Some(image);
                }
            }
            baked.shown = true;
        }
        return;
    }
    let ids: Vec<AssetId<StandardMaterial>> = if baked.shown {
        materials.ids().collect()
    } else {
        added
    };
    for id in ids {
        if materials
            .get(id)
            .is_some_and(|material| material.occlusion_texture.is_some())
            && let Some(mut material) = materials.get_mut(id)
            && let Some(image) = material.occlusion_texture.take()
        {
            baked.stashed.insert(id, image);
        }
    }
    baked.shown = false;
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn turning_occlusion_off_sets_maps_aside_and_on_puts_them_back() {
        let mut world = World::new();
        world.init_resource::<Baked>();
        world.init_resource::<Messages<AssetEvent<StandardMaterial>>>();
        let mut materials = Assets::<StandardMaterial>::default();
        let map = Handle::<Image>::default();
        let baked = materials.add(StandardMaterial {
            occlusion_texture: Some(map.clone()),
            ..default()
        });
        let plain = materials.add(StandardMaterial::default());
        world.insert_resource(materials);
        let occlusion = |world: &World, handle: &Handle<StandardMaterial>| {
            world
                .resource::<Assets<StandardMaterial>>()
                .get(handle)
                .unwrap()
                .occlusion_texture
                .clone()
        };

        world.run_system_once(apply).unwrap();
        assert_eq!(
            occlusion(&world, &baked),
            Some(map.clone()),
            "on by default"
        );

        world.resource_mut::<Baked>().enabled = false;
        world.run_system_once(apply).unwrap();
        assert_eq!(occlusion(&world, &baked), None);
        assert_eq!(occlusion(&world, &plain), None);

        // A model loaded while it is off loses its map as it arrives.
        let late = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                occlusion_texture: Some(map.clone()),
                ..default()
            });
        world.write_message(AssetEvent::Added { id: late.id() });
        world.run_system_once(apply).unwrap();
        assert_eq!(occlusion(&world, &late), None);

        world.resource_mut::<Baked>().enabled = true;
        world.run_system_once(apply).unwrap();
        assert_eq!(occlusion(&world, &baked), Some(map.clone()));
        assert_eq!(occlusion(&world, &late), Some(map));
        assert_eq!(occlusion(&world, &plain), None);
    }
}

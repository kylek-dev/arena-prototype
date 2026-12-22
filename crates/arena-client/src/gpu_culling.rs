//! GPU occlusion culling on the game camera, from `assets/data/culling.toml`
//! (ADR 0161). Off by default: Bevy 0.20.1 culls on the GPU only when the
//! device has the `immediates` and `indirect-first-instance` features and
//! twelve storage textures a shader stage. wgpu 30's browser backend never
//! offers `immediates`, so in the WebGPU build the component would be
//! ignored and only its depth prepass would be paid for. WebGL2 has no GPU
//! preprocessing at all, so it is never switched on there.
use bevy::core_pipeline::prepass::DepthPrepass;
use bevy::prelude::*;
use bevy::render::occlusion_culling::OcclusionCulling;

const CULLING_TOML: &str = include_str!("../../../assets/data/culling.toml");

#[derive(serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Settings {
    pub occlusion_culling: bool,
}

impl Settings {
    fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|error| error.to_string())
    }

    pub(crate) fn get() -> Settings {
        // Native measuring can switch it without a rebuild
        // (`ARENA_OCCLUSION_CULLING=1` or `0`); never in the web build.
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(value) = std::env::var_os("ARENA_OCCLUSION_CULLING") {
            return Settings {
                occlusion_culling: value == "1",
            };
        }
        static SETTINGS: std::sync::OnceLock<Settings> = std::sync::OnceLock::new();
        *SETTINGS
            .get_or_init(|| Self::parse(CULLING_TOML).expect("assets/data/culling.toml is valid"))
    }

    /// Whether this build culls: asked for, and never on WebGL2.
    pub(crate) fn culls(self, webgl2: bool) -> bool {
        self.occlusion_culling && !webgl2
    }
}

/// Gives the camera occlusion culling and the depth prepass it needs, or
/// takes the culling away. Runs after the anti-aliasing setting, which
/// removes the depth prepass when TAA is off.
pub(crate) fn apply(camera: &mut EntityCommands) {
    if Settings::get().culls(crate::graphics::webgl2()) {
        camera.insert((DepthPrepass, OcclusionCulling));
    } else {
        camera.remove::<OcclusionCulling>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_file_is_valid_and_off() {
        let settings = Settings::parse(CULLING_TOML).unwrap();
        assert!(!settings.occlusion_culling);
    }

    #[test]
    fn webgl2_never_culls() {
        let on = Settings {
            occlusion_culling: true,
        };
        assert!(on.culls(false));
        assert!(!on.culls(true));
        let off = Settings {
            occlusion_culling: false,
        };
        assert!(!off.culls(false));
    }
}

//! GPU occlusion culling on the game camera, from `assets/data/culling.toml`
//! (ADR 0161). Off by default: Bevy 0.20.1 culls on the GPU only when the
//! device has the `immediates` and `indirect-first-instance` features and
//! twelve storage textures a shader stage. wgpu 30's browser backend never
//! offers `immediates`, so in the WebGPU build the component would be
//! ignored and only its depth prepass would be paid for. WebGL2 has no GPU
//! preprocessing at all, so it is never switched on there.
//!
//! The depth prepass alone is on where MSAA is (`depth_first`, ADR 0229):
//! hidden surfaces are then not shaded. WebGL2 goes without it too.
use bevy::core_pipeline::prepass::DepthPrepass;
use bevy::prelude::*;
use bevy::render::occlusion_culling::OcclusionCulling;

const CULLING_TOML: &str = include_str!("../../../assets/data/culling.toml");
pub(crate) static CULLING: crate::live::Data<Settings> =
    crate::live::Data::new("assets/data/culling.toml", CULLING_TOML, Settings::parse);

#[derive(serde::Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Settings {
    pub occlusion_culling: bool,
    /// Depth first, before MSAA's colours (ADR 0229).
    pub depth_first: bool,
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
                ..*CULLING.get()
            };
        }
        *CULLING.get()
    }

    /// Whether this build culls: asked for, and never on WebGL2.
    pub(crate) fn culls(self, webgl2: bool) -> bool {
        self.occlusion_culling && !webgl2
    }
}

/// Gives the camera occlusion culling and the depth prepass it needs, or
/// takes the culling away. Runs after the anti-aliasing setting, which
/// removes the depth prepass when TAA is off.
pub(crate) fn apply(camera: &mut EntityCommands, msaa: Msaa) {
    let settings = Settings::get();
    if settings.depth_first && msaa != Msaa::Off && !crate::graphics::webgl2() {
        camera.insert(DepthPrepass);
    }
    if settings.culls(crate::graphics::webgl2()) {
        camera.insert((DepthPrepass, OcclusionCulling));
    } else {
        camera.remove::<OcclusionCulling>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_file_culls_nothing_and_draws_depth_first() {
        let settings = Settings::parse(CULLING_TOML).unwrap();
        assert!(!settings.occlusion_culling);
        assert!(settings.depth_first);
    }

    #[test]
    fn webgl2_never_culls() {
        let on = Settings {
            occlusion_culling: true,
            depth_first: false,
        };
        assert!(on.culls(false));
        assert!(!on.culls(true));
        let off = Settings {
            occlusion_culling: false,
            depth_first: false,
        };
        assert!(!off.culls(false));
    }
}

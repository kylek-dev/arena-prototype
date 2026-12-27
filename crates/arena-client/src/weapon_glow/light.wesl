// The scene's light on an infused blade (ADR 0200), for every `blade.wesl`:
// Bevy's own. In WebGL2 the browser needs over three seconds for each shader
// that holds all of it (lamps in clusters, shadow maps), with the game
// standing still, and each infusion is a shader. There the blade gets the
// sun, the sky and the ambient light, by Bevy's own functions, and neither
// lamps nor shadows.
import bevy_pbr::render::{pbr_functions, pbr_types::PbrInput};
@if(WEBGL2) import bevy_pbr::render::{
    clustered_forward::ClusterableObjectIndexRanges,
    mesh_view_bindings::{lights, view},
    pbr_ambient::ambient_light,
    pbr_lighting,
    pbr_lighting::{LightingInput, LAYER_BASE},
};
@if(WEBGL2 && ENVIRONMENT_MAP) import bevy_pbr::light_probe::environment_map::environment_map_light;

@if(!WEBGL2)
fn lit(pbr: PbrInput) -> vec4<f32> {
    return pbr_functions::apply_pbr_lighting(pbr);
}

@if(WEBGL2)
fn lit(pbr: PbrInput) -> vec4<f32> {
    let base = pbr.material.base_color.rgb;
    let metallic = pbr.material.metallic;
    let rough = pbr.material.perceptual_roughness;
    let reflectance = pbr.material.reflectance;
    let facing = max(dot(pbr.N, pbr.V), 0.0001);
    var input: LightingInput;
    input.layers[LAYER_BASE].NdotV = facing;
    input.layers[LAYER_BASE].N = pbr.N;
    input.layers[LAYER_BASE].R = reflect(-pbr.V, pbr.N);
    input.layers[LAYER_BASE].perceptual_roughness = rough;
    input.layers[LAYER_BASE].roughness = pbr_lighting::perceptualRoughnessToRoughness(rough);
    input.P = pbr.world_position.xyz;
    input.V = pbr.V;
    input.diffuse_color = base * (1.0 - metallic);
    input.metallic = metallic;
    input.F0_dielectric = pbr_functions::calculate_F0_dielectric(reflectance);
    input.F0_metallic = base;
    input.F_ab = pbr_lighting::F_AB(rough, facing);

    var light = ambient_light(pbr.world_position, pbr.N, pbr.V, facing, input.diffuse_color,
        pbr_functions::calculate_F0(base, metallic, reflectance), rough, pbr.diffuse_occlusion);
    if (lights.n_directional_lights > 0u) {
        light += pbr_lighting::directional_light(0u, &input, true);
    }
    @if(ENVIRONMENT_MAP) {
        // Only for the call: with one sky and no probes it is not read.
        var none: ClusterableObjectIndexRanges;
        let sky = environment_map_light(&input, &none, false);
        light += sky.diffuse * pbr.diffuse_occlusion + sky.specular * pbr.specular_occlusion;
    }
    return vec4<f32>(light * view.exposure, pbr.material.base_color.a);
}

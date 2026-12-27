// Added to Bevy's own fragment shader (render/pbr.wesl) by character_light.rs:
// what a character gets where little light reaches it (ADR 0186).
// `character_light.rs` has the same maths in Rust, for its tests; keep the
// two alike.
//
// The numbers are in the material's attenuation colour, which only glass uses:
// x how much of its own colour the deepest shade gives back again (1 = as much
//   again as the light there makes of it),
// y the light at which nothing is added any longer (1 = a white surface
//   as bright as the exposure calls white), z the rim's strength,
// w what is added in the deepest shade so that the grade's contrast, which cuts the
//   darkest to black, leaves dark skin its colour. Always less than the cut:
//   black stays black.
//
// Bare metal gets none of it, and gives back more than half of the flat ambient
// light too: metal has no colour of its own to light, only what it mirrors. The
// sky's map says what that is, dark sides and all; the same light from
// everywhere on top of it turned dark steel into pale, dull plate. Only armor has metal in its texture: skin, hair,
// cloth, leather and the weapons (metallic 0) are drawn exactly as before.
const METAL_GIVES_BACK: f32 = 0.55;

@if(!PREPASS_PIPELINE)
fn character_light(in: pbr_types::PbrInput, lit: vec4<f32>) -> vec4<f32> {
    let lift = in.material.attenuation_color;
    let own = in.material.base_color.rgb;
    let luma = vec3<f32>(0.2126, 0.7152, 0.0722);
    // The light on this point, whatever its own colour: what it sends back
    // over what it can. 0.04 is the sheen even black cloth and hair have.
    let light = dot(lit.rgb, luma) / (dot(own, luma) + 0.04);
    let shade = 1.0 - smoothstep(0.0, max(lift.y, 0.001), light);
    // As from the sky: more on what faces up, less on what turns away.
    let up = in.N.y * 0.5 + 0.5;
    let toward = saturate(dot(in.N, in.V));
    let form = mix(0.5, 1.2, up) * mix(0.6, 1.0, toward);
    // More of the same light on its own colour, and none of the grey sheen:
    // hue and the shading's form stay, where an even fill would flatten them.
    let given = own * light * lift.x * form;
    // The sky behind catches the outline of what faces up.
    let edge = pow(1.0 - toward, 3.0);
    let rim = (own + 0.01) * lift.z * edge * up * in.diffuse_occlusion;
    let metal = in.material.metallic;
    let lifted = lit.rgb + shade * (given + rim + lift.w) * (1.0 - metal);
    if metal <= 0.0 {
        return vec4<f32>(lifted, lit.a);
    }
    // As Bevy's `ambient_light` adds it for a metal of this colour.
    let mirrored = package::render::pbr_lighting::EnvBRDFApprox(own,
        package::render::pbr_lighting::F_AB(in.material.perceptual_roughness, max(dot(in.N, in.V), 0.0001)));
    let flat_light = METAL_GIVES_BACK * mirrored * metal * in.diffuse_occlusion
        * package::render::mesh_view_bindings::lights.ambient_color.rgb
        * package::render::mesh_view_bindings::view.exposure;
    return vec4<f32>(max(lifted - flat_light, vec3<f32>(0.0)), lit.a);
}

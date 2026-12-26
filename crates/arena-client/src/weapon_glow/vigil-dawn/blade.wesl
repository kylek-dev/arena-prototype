// Vigil Dawn: the blade (ADR 0200, `blade.rs`), scorched gilding over a blade
// full of light, as Bevy's own material, lit by the scene. The light lies deep
// under the leaf, so it slides behind the torn lips as the blade turns, and
// swells slowly from the guard to the point. Data painting
// (scripts/vfx/vigil_dawn_pack.py): R how high the leaf stands, G the light in
// its cracks, B how near a crack is.
import arena_client::weapon_glow::light::lit as lit_by_scene;
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
    pbr_bindings::{base_color_texture, base_color_sampler, emissive_texture, emissive_sampler},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
};

struct Inside {
    // How bright the light under the leaf, how bright the leaf by it, how high
    // the leaf stands, how deep the light.
    look: vec4<f32>,
    // Seconds a swell takes along the blade; the rest is the air's.
    extra: vec4<f32>,
};
@group(3) @binding(100) var<uniform> inside: Inside;

// The strip, in texels.
const TEXELS: vec2<f32> = vec2<f32>(768.0, 2400.0);
// How deep the light lies under the leaf, in strip widths.
const DEEP: f32 = 0.045;

// Where a place on the strip lies in the paintings: two strips side by side,
// one going on where the other ends.
fn packed(uv: vec2<f32>) -> vec2<f32> {
    let second = floor(fract(uv.y * 0.5) * 2.0);
    return vec2<f32>((clamp(uv.x, 0.004, 0.996) + second) * 0.5, uv.y);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // Every derivative first: browsers refuse one after a branch.
    let dx = dpdx(in.world_position.xyz);
    let dy = dpdy(in.world_position.xyz);
    let ux = dpdx(in.uv);
    let uy = dpdy(in.uv);
    let gx = ux * vec2<f32>(0.5, 1.0);
    let gy = uy * vec2<f32>(0.5, 1.0);
    var pbr = pbr_input_from_standard_material(in, is_front);
    // The blade's own faces, so that its ridge and bevels still part the light.
    let round = normalize(in.world_normal);
    let face = cross(dx, dy);
    let flat_way = face * sign(dot(face, round)) / max(length(face), 1e-12);
    let normal = normalize(mix(round, flat_way, 0.75));
    // The strip's own ways over the surface: a step of 1 across and along.
    let r1 = cross(dy, normal);
    let r2 = cross(normal, dx);
    let area = dot(dx, r1);
    let across = (ux.x * r1 + uy.x * r2) / select(area, 1e-12, abs(area) < 1e-12);
    let along = (ux.y * r1 + uy.y * r2) / select(area, 1e-12, abs(area) < 1e-12);
    let a = across / max(length(across), 1e-6);
    let b = along / max(length(along), 1e-6);

    let slide = vec2<f32>(dot(pbr.V, a), dot(pbr.V, b)) / max(dot(pbr.V, normal), 0.4);
    let top = textureSampleGrad(emissive_texture, emissive_sampler, packed(in.uv), gx, gy);
    let under = in.uv - slide * vec2<f32>(1.0, TEXELS.x / TEXELS.y / 1.9) * DEEP * inside.look.w * top.g;
    let low = textureSampleGrad(emissive_texture, emissive_sampler, packed(under), gx, gy);
    let art = textureSampleGrad(base_color_texture, base_color_sampler, packed(in.uv), gx, gy).rgb;

    let texel = max(length(ux * TEXELS), length(uy * TEXELS) * 0.6);
    let near = smoothstep(7.0, 1.5, texel);
    let step = 1.5 / TEXELS;
    let h = vec2<f32>(
        textureSampleGrad(emissive_texture, emissive_sampler, packed(in.uv + vec2<f32>(step.x, 0.0)), gx, gy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, packed(in.uv - vec2<f32>(step.x, 0.0)), gx, gy).r,
        textureSampleGrad(emissive_texture, emissive_sampler, packed(in.uv + vec2<f32>(0.0, step.y)), gx, gy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, packed(in.uv - vec2<f32>(0.0, step.y)), gx, gy).r,
    );
    pbr.N = normalize(normal - (a * h.x + b * h.y) * 2.4 * inside.look.z * near);
    // Worn leaf shines, scorched leaf does not.
    let gold = smoothstep(0.08, 0.4, art.r);
    // Yellow metal, not amber: darker than it is painted, in the same hue.
    let bright = dot(art, vec3<f32>(0.3, 0.6, 0.1));
    pbr.material.base_color = vec4<f32>(art * pow(bright, 0.42) * vec3<f32>(1.75, 1.66, 1.2), 1.0);
    pbr.material.metallic = 0.82 * gold;
    pbr.material.perceptual_roughness = mix(0.9, 0.3, gold);
    let lit = lit_by_scene(pbr);

    let t = globals.time;
    let far = in.uv_b.x;
    // It swells from the guard on, never the same in two places, and never out.
    let swell = 0.5 + 0.5 * sin((far * 0.8 - t / max(inside.extra.x, 0.5)) * 6.2832);
    let uneven = 0.5 + 0.5 * sin(in.uv.y * 11.0 + in.uv.x * 5.0 + t * 0.43) * sin(in.uv.y * 6.3 - t * 0.31 + in.uv.x * 9.0);
    let much = 0.55 + 0.5 * swell + 0.35 * uneven + 0.45 * smoothstep(0.35, 0.0, far);
    let open = mix(low.g, max(low.g, top.g * 0.6), 0.5);
    // White at its heart, amber where the leaf is thin over it.
    let white = vec3<f32>(7.5, 6.2, 3.9) * smoothstep(0.35, 0.85, open);
    let amber = vec3<f32>(2.2, 0.95, 0.16) * smoothstep(0.06, 0.6, open);
    let crack = (white + amber) * much * mix(1.35, 1.0, near);
    // What stands by a crack is lit from it, its raised lips most of all.
    let lip = clamp(top.r - 0.45, 0.0, 0.5) * 2.0;
    let by = pow(art, vec3<f32>(1.3)) * vec3<f32>(3.4, 2.5, 1.05) * pow(top.b, 1.3) * (1.0 - top.g) * (0.35 + 1.5 * lip) * much;
    let edge = smoothstep(0.86, 1.0, abs(in.uv_b.y));
    // Its last few centimeters stay dark: no glowing dot at the point.
    let tip = smoothstep(0.96, 0.84, far);
    let light = tip * (crack * inside.look.x + by * inside.look.y
        + vec3<f32>(1.5, 0.85, 0.25) * edge * (0.12 + 0.5 * top.b) * much * inside.look.y);

    var out: FragmentOutput;
    out.color = vec4<f32>(lit.rgb + light, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}

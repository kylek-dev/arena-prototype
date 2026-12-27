// Thunder Vein: the blade (ADR 0200, `blade.rs`), bright steel cracked by the
// storm in it, as Bevy's own material, lit by the scene. Data painting: R
// height, G how near a crack is, B a net of arcs, of which a few stretches
// burn at a time, each a moment, then others elsewhere.
import arena_client::weapon_glow::light::lit as lit_by_scene;
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
    pbr_bindings::{base_color_texture, base_color_sampler, emissive_texture, emissive_sampler},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
};

struct Inside {
    // How bright the light in it, how bright the edges, how high the relief,
    // how deep it looks.
    look: vec4<f32>,
    extra: vec4<f32>,
};
@group(3) @binding(100) var<uniform> inside: Inside;

// The strip, in texels.
const TEXELS: vec2<f32> = vec2<f32>(768.0, 2400.0);
// How deep the light lies under the surface, in strip widths.
const DEEP: f32 = 0.05;
const BLUE: vec3<f32> = vec3<f32>(0.10, 0.34, 1.0);
const VIOLET: vec3<f32> = vec3<f32>(0.42, 0.16, 1.0);
const TEAL: vec3<f32> = vec3<f32>(0.08, 0.72, 0.95);

fn rand(a: f32, b: f32) -> f32 {
    var p = fract(vec3<f32>(a, b, a + 3.7) * vec3<f32>(0.1031, 0.1030, 0.0973));
    p += dot(p, p.yzx + 33.33);
    return fract((p.x + p.y) * p.z);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // Every derivative first: browsers refuse one after a branch.
    let dx = dpdx(in.world_position.xyz);
    let dy = dpdy(in.world_position.xyz);
    let ux = dpdx(in.uv);
    let uy = dpdy(in.uv);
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

    let top = textureSampleGrad(emissive_texture, emissive_sampler, in.uv, ux, uy);
    // Down in a crack the light lies deeper than the steel.
    let ray = refract(-pbr.V, normal, 1.0 / 1.4);
    let slide = vec2<f32>(dot(ray, a), dot(ray, b)) / max(-dot(ray, normal), 0.35);
    let under = in.uv + slide * vec2<f32>(1.0, TEXELS.x / TEXELS.y) * DEEP * inside.look.w * 0.35;
    let low = textureSampleGrad(emissive_texture, emissive_sampler, under, ux, uy);
    let art = textureSampleGrad(base_color_texture, base_color_sampler, in.uv, ux, uy).rgb;

    // The painting's own relief; from afar it is smooth.
    let texel = max(length(ux * TEXELS), length(uy * TEXELS));
    let near = smoothstep(7.0, 1.5, texel);
    let hop = 1.5 / TEXELS;
    let h = vec2<f32>(
        textureSampleGrad(emissive_texture, emissive_sampler, in.uv + vec2<f32>(hop.x, 0.0), ux, uy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, in.uv - vec2<f32>(hop.x, 0.0), ux, uy).r,
        textureSampleGrad(emissive_texture, emissive_sampler, in.uv + vec2<f32>(0.0, hop.y), ux, uy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, in.uv - vec2<f32>(0.0, hop.y), ux, uy).r,
    );
    pbr.N = normalize(normal - (a * h.x + b * h.y) * 1.6 * inside.look.z * near);

    let along_blade = in.uv_b.x;
    let side = abs(in.uv_b.y);
    let t = globals.time;
    // Arcs on the steel: three at a time, each on its own clock, each a
    // stretch of the net laid elsewhere and turned about.
    var arcs = 0.0;
    var near_arc = 0.0;
    for (var k = 0; k < 3; k++) {
        let own = f32(k) * 17.0;
        let every = 0.31 + 0.11 * f32(k);
        let clock = t / every + f32(k) * 0.37;
        let n = floor(clock) % 997.0;
        let age = fract(clock);
        let place = rand(n, own + 1.0);
        let reach = 0.13 + 0.17 * rand(n, own + 2.0);
        let window = smoothstep(reach, reach * 0.55, abs(along_blade - place));
        let turned = select(in.uv.x, 1.0 - in.uv.x, rand(n, own + 3.0) > 0.5);
        let where_at = vec2<f32>(turned + (rand(n, own + 4.0) - 0.5) * 0.16, in.uv.y + rand(n, own + 5.0));
        let net = textureSampleGrad(emissive_texture, emissive_sampler, where_at, ux, uy).b;
        let burn = exp(-age * 4.5) + 0.7 * step(0.45, age) * exp(-(age - 0.45) * 7.0);
        arcs += net * window * burn;
        near_arc += window * burn;
    }

    let crack = low.g;
    pbr.material.base_color = vec4<f32>(art * mix(1.0, 0.06, smoothstep(0.6, 0.95, top.g)), 1.0);
    pbr.material.metallic = 0.85;
    pbr.material.perceptual_roughness = clamp(0.5 - 0.35 * (top.r - 0.55), 0.3, 0.8);
    let lit = lit_by_scene(pbr);

    // The cracks smoulder; where an arc passes they flare.
    let tint = mix(BLUE, VIOLET, 0.5 + 0.5 * sin(in.uv.y * 7.0 + 1.0));
    let flare = 0.16 + 1.5 * near_arc;
    let deep = tint * (crack * crack * 0.9 + pow(crack, 8.0) * 2.2) * flare
        + vec3<f32>(0.8, 0.9, 1.0) * pow(crack, 14.0) * 2.0 * near_arc;
    let line = smoothstep(0.3, 0.8, arcs);
    let arc = mix(tint, vec3<f32>(0.85, 0.94, 1.0), line) * (arcs * arcs * 2.2 + line * 4.0)
        + TEAL * smoothstep(0.03, 0.35, arcs) * 0.35;
    let rim = mix(BLUE, TEAL, 0.4) * (0.03 * smoothstep(0.4, 1.0, side) + 0.4 * smoothstep(0.88, 1.0, side))
        * (0.35 + 0.65 * min(near_arc, 1.0));
    let light = (deep + arc) * inside.look.x + rim * inside.look.y + tint * near_arc * 0.05 * inside.look.x;

    var out: FragmentOutput;
    out.color = vec4<f32>(lit.rgb + light, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}

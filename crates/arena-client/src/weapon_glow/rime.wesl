// A blade under frosted ice (ADR 0200, `rime.rs`): the painted strip as
// Bevy's own material, lit by the scene. The frost on top stands up from the
// blade; the coloured depths lie under it, so they shift behind it as the
// blade turns; light comes out of them and out of the frozen edges.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
    pbr_bindings::{base_color_texture, base_color_sampler, emissive_texture, emissive_sampler},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct Inside {
    // How bright the depths, how bright the edges, how high the frost, how
    // deep the ice.
    look: vec4<f32>,
};
@group(3) @binding(100) var<uniform> inside: Inside;

// The strip, in texels.
const TEXELS: vec2<f32> = vec2<f32>(768.0, 2400.0);
// How deep the coloured light lies under the frost, in strip widths.
const DEEP: f32 = 0.09;
const ICE: vec3<f32> = vec3<f32>(0.25, 0.78, 1.0);
// The arena's sun is warm: the ice takes less of its red.
const COLD: vec3<f32> = vec3<f32>(0.58, 0.84, 1.0);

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
    // Where the eye's ray, bent by the ice, meets what lies deep.
    let ray = refract(-pbr.V, normal, 1.0 / 1.31);
    let slide = vec2<f32>(dot(ray, a), dot(ray, b)) / max(-dot(ray, normal), 0.35);
    let under = in.uv + slide * vec2<f32>(1.0, TEXELS.x / TEXELS.y) * DEEP * inside.look.w * (1.0 - top.b);
    let low = textureSampleGrad(emissive_texture, emissive_sampler, under, ux, uy);
    let art_top = textureSampleGrad(base_color_texture, base_color_sampler, in.uv, ux, uy).rgb;
    let art_low = textureSampleGrad(base_color_texture, base_color_sampler, under, ux, uy).rgb;
    let frost = top.b;
    let art = mix(art_low, art_top, clamp(0.35 + frost, 0.0, 1.0));

    // The frost's own relief. From afar a pixel holds many needles, and it is
    // smooth.
    let texel = max(length(ux * TEXELS), length(uy * TEXELS));
    let near = smoothstep(7.0, 1.5, texel);
    let step = 1.5 / TEXELS;
    let h = vec2<f32>(
        textureSampleGrad(emissive_texture, emissive_sampler, in.uv + vec2<f32>(step.x, 0.0), ux, uy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, in.uv - vec2<f32>(step.x, 0.0), ux, uy).r,
        textureSampleGrad(emissive_texture, emissive_sampler, in.uv + vec2<f32>(0.0, step.y), ux, uy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, in.uv - vec2<f32>(0.0, step.y), ux, uy).r,
    );
    pbr.N = normalize(normal - (a * h.x + b * h.y) * 1.6 * inside.look.z * near);

    let glow = low.g * (1.0 - 0.75 * frost);
    let needle = abs(in.uv_b.y) > 1.5;
    let steel = clamp(1.0 - 1.6 * glow - 1.4 * frost, 0.0, 1.0);
    // Milky where the ice is thick: its darkest is steel seen through it, not
    // black.
    let milk = mix(vec3<f32>(0.10, 0.20, 0.27), vec3<f32>(0.22, 0.42, 0.50), low.r);
    let body = mix(art, max(art, milk), 0.22);
    pbr.material.base_color = vec4<f32>(body * COLD * mix(0.9, 1.1, frost), 1.0);
    pbr.material.metallic = 0.55 * steel;
    pbr.material.perceptual_roughness = mix(mix(0.2, 0.42, steel), 0.8, frost);
    if (needle) {
        pbr.N = normal;
        pbr.material.base_color = vec4<f32>(0.42, 0.66, 0.8, 1.0);
        pbr.material.metallic = 0.0;
        pbr.material.perceptual_roughness = 0.35;
    }
    let lit = apply_pbr_lighting(pbr);

    let side = min(abs(in.uv_b.y), 1.0);
    let t = globals.time;
    // Slow, and never the same in two places.
    let breath = 0.85 + 0.15 * sin(t * 0.8 + in.uv.y * 9.0) * sin(t * 0.53 + in.uv.y * 4.0 + 1.0);
    // Its own colour, purer where it is light and not paint.
    let least = min(art_low.r, min(art_low.g, art_low.b));
    let pure = max(art_low - least * 0.75, vec3<f32>(0.0));
    // Cold light runs in along the edge, brightest on the very edge.
    let rim = (0.35 * smoothstep(0.45, 1.0, side) + 1.3 * smoothstep(0.82, 1.0, side)) * (0.45 + 0.55 * max(frost, 1.0 - near));
    let violet = smoothstep(0.02, 0.14, art_low.b - art_low.g) * (1.0 - frost) * 0.2 * breath;
    let graze = pow(1.0 - clamp(dot(pbr.N, pbr.V), 0.0, 1.0), 3.0);
    let light = mix(pure, ICE * 0.4, 0.25) * glow * 2.4 * breath * inside.look.x
        + mix(ICE, vec3<f32>(0.85, 0.96, 1.0), 0.2) * rim * inside.look.y
        + ICE * 0.05 * inside.look.x
        // The painting's quiet violet, which the light would drown.
        + vec3<f32>(0.62, 0.34, 1.0) * violet * inside.look.x
        + ICE * graze * 0.12 * inside.look.y;

    // A needle on the edge: clear at its foot, white and bright to its point,
    // its own edges lit.
    let up = clamp(abs(in.uv_b.y) - 2.0, 0.0, 1.0);
    let clear = pow(1.0 - clamp(dot(normal, pbr.V), 0.0, 1.0), 2.0);
    let spark = mix(ICE, vec3<f32>(0.85, 0.96, 1.0), 0.25 + 0.5 * up)
        * (0.3 + 0.5 * up + 0.6 * clear) * inside.look.y;
    let shine = select(light, spark, needle);

    var out: FragmentOutput;
    out.color = vec4<f32>(lit.rgb + shine, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}

// Pale Procession: the blade (ADR 0200, `blade.rs`), a blade gone to old bone,
// as Bevy's own material, lit by the scene. A dead green light wells from the
// marrow line up its middle; it brightens in a slow wave from the guard to the
// point. It is pitted at its edges, by the guard and at the point (the alpha of
// its painting). Data painting (scripts/vfx/pale_procession_pack.py): R height, G the light in the cracks,
// B how near such a crack is.
import arena_client::weapon_glow::light::lit as lit_by_scene;
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
    pbr_bindings::{base_color_texture, base_color_sampler, emissive_texture, emissive_sampler},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
};

struct Inside {
    // How bright the light in its cracks, how bright its edges, how high the
    // bone's grain, how deep the light.
    look: vec4<f32>,
    // Seconds a wave of light takes along the blade, how many go at once.
    extra: vec4<f32>,
};
@group(3) @binding(100) var<uniform> inside: Inside;

// The strip, in texels.
const TEXELS: vec2<f32> = vec2<f32>(768.0, 2400.0);
// How deep the light lies under the bone, in strip widths.
const DEEP: f32 = 0.05;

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
    let bone = textureSampleGrad(base_color_texture, base_color_sampler, packed(in.uv), gx, gy);
    let far = in.uv_b.x;
    let side = abs(in.uv_b.y);
    let wavy = 0.12 * sin(in.uv.y * 17.0) * sin(in.uv.y * 7.0 + 1.3);
    let porous = max(smoothstep(0.45, 0.9, side + wavy), max(smoothstep(0.28, 0.02, far + wavy * 0.4), smoothstep(0.72, 0.98, far + wavy * 0.4))) * (1.0 - top.g);
    let art = bone.rgb * (1.0 - 0.9 * smoothstep(0.0, 0.7, bone.a) * porous);

    let texel = max(length(ux * TEXELS), length(uy * TEXELS) * 0.6);
    let near = smoothstep(7.0, 1.5, texel);
    let step = 1.5 / TEXELS;
    var h = vec2<f32>(
        textureSampleGrad(emissive_texture, emissive_sampler, packed(in.uv + vec2<f32>(step.x, 0.0)), gx, gy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, packed(in.uv - vec2<f32>(step.x, 0.0)), gx, gy).r,
        textureSampleGrad(emissive_texture, emissive_sampler, packed(in.uv + vec2<f32>(0.0, step.y)), gx, gy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, packed(in.uv - vec2<f32>(0.0, step.y)), gx, gy).r,
    );
    h -= vec2<f32>(
        textureSampleGrad(base_color_texture, base_color_sampler, packed(in.uv + vec2<f32>(step.x, 0.0)), gx, gy).a
            - textureSampleGrad(base_color_texture, base_color_sampler, packed(in.uv - vec2<f32>(step.x, 0.0)), gx, gy).a,
        textureSampleGrad(base_color_texture, base_color_sampler, packed(in.uv + vec2<f32>(0.0, step.y)), gx, gy).a
            - textureSampleGrad(base_color_texture, base_color_sampler, packed(in.uv - vec2<f32>(0.0, step.y)), gx, gy).a,
    ) * 0.9 * porous;
    pbr.N = normalize(normal - (a * h.x + b * h.y) * 2.8 * inside.look.z * near);
    pbr.material.base_color = vec4<f32>(art * vec3<f32>(0.86, 0.9, 0.98), 1.0);
    pbr.material.metallic = 0.0;
    // Worn smooth where it stands high.
    pbr.material.perceptual_roughness = mix(0.9, 0.5, smoothstep(0.5, 0.75, top.r));
    let lit = lit_by_scene(pbr);

    let t = globals.time;
    // The light goes up in a wave, and sinks behind it.
    let walk = fract((t / max(inside.extra.x, 0.5) - far) * max(inside.extra.y, 1.0));
    let pass_ = exp(-walk * 3.5) + exp(-(1.0 - walk) * 14.0);
    let gutters = 0.6 + 0.4 * sin(t * 2.3 + in.uv.y * 21.0) * sin(t * 1.4 - in.uv.y * 13.0 + in.uv.x * 8.0);
    let much = 0.35 + 1.0 * pass_ + 0.3 * gutters;
    let open = max(low.g, top.g * 0.4);
    let crack = vec3<f32>(0.34, 1.2, 0.56) * smoothstep(0.04, 0.6, open) + vec3<f32>(1.2, 1.8, 1.3) * smoothstep(0.55, 1.0, open);
    // From afar the thin line would break into dots: a steady glow up the
    // blade's middle stands in for it.
    let steady = vec3<f32>(0.32, 0.95, 0.47) * smoothstep(0.25, 0.03, side) * smoothstep(8.0, 24.0, texel);
    let by = (0.02 + art) * vec3<f32>(0.26, 0.9, 0.44) * top.b * (1.0 - top.g);
    // The fire's own light on the edges it burns from.
    let edge = vec3<f32>(0.22, 0.68, 0.34) * smoothstep(0.8, 1.0, side) * art * 0.8;
    // Its last few centimeters stay dark: no glowing dot at the point.
    let tip = smoothstep(0.96, 0.84, far);
    let light = (tip * max(crack * mix(1.5, 1.0, near), steady) + by) * mix(0.85, much, mix(0.4, 1.0, near)) * inside.look.x + edge * (0.5 + 0.7 * pass_) * inside.look.y;

    var out: FragmentOutput;
    out.color = vec4<f32>(lit.rgb + light, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}

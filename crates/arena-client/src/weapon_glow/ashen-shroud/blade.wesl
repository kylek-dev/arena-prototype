// Ashen Shroud: the blade (ADR 0200, `blade.rs`): burnt to charcoal, split into
// small squares (scripts/vfx/fire_strips.py), white ash on what stands high.
// Deep in some of its cracks the fire is not quite out: it brightens and sinks
// as if something breathed on it, never in two places at once. Data painting:
// R height, G how deep in a crack, B white ash.
import arena_client::weapon_glow::light::lit as lit_by_scene;
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions::get_tag,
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

fn chance(n: f32) -> f32 {
    return fract(sin(n * 12.9898 + 4.13) * 43758.547);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), fract(p));
    let n = i.x * 17.0 + i.y * 5.3;
    return mix(
        mix(chance(n), chance(n + 17.0), f.x),
        mix(chance(n + 5.3), chance(n + 22.3), f.x),
        f.y,
    );
}

// How much fire is awake at a place (in blade widths, across from the middle
// and along): scattered spots of all sizes, toward one edge or the other. Each
// wakes slowly, lives a while and goes cold; the next time it is elsewhere.
fn awake(spot: vec2<f32>, t: f32) -> f32 {
    var most = 0.0;
    let k = floor(spot.y / 1.15);
    for (var j = -1.0; j < 1.5; j += 1.0) {
        let n = k + j;
        let turn = t / (8.0 + 7.0 * chance(n)) + chance(n + 40.0);
        let which = floor(turn) * 7.3 + n * 3.1;
        let at = vec2<f32>((chance(which + 2.0) - 0.5) * 0.85, (n + 0.5 + (chance(which) - 0.5) * 0.9) * 1.15);
        let off = (spot - at) / vec2<f32>(0.13 + 0.2 * chance(which + 1.0), 0.18 + 0.5 * chance(which + 3.0));
        let life = sin(3.1416 * fract(turn));
        most = max(most, exp(-dot(off, off)) * sqrt(life) * step(0.3, chance(which + 4.0)));
    }
    return most;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // Every derivative first: browsers refuse one after a branch.
    let dx = dpdx(in.world_position.xyz);
    let dy = dpdy(in.world_position.xyz);
    // Where on the blade, in blade widths.
    let spot = vec2<f32>(in.uv.x - 0.5, in.uv.y * 5.9375);
    // Shorter than the strip is laid: small squares, not the bark of a tree.
    let uv = vec2<f32>(
        in.uv.x + 0.06 * sin(in.uv.y * 2.1 + 0.5) * (1.0 - abs(in.uv_b.y)),
        in.uv.y * 1.6 + 0.16 * sin(in.uv.y * 3.1),
    )
        // Pulled about, so that the squares are no wall of bricks: some large,
        // some small, their rows askew.
        + (vec2<f32>(noise(spot * vec2<f32>(2.6, 1.7) + 3.0), noise(spot * vec2<f32>(3.1, 1.9) + 47.0)) - 0.5) * vec2<f32>(0.15, 0.075)
        + (vec2<f32>(noise(spot * 6.5 + 13.0), noise(spot * 7.5 + 71.0)) - 0.5) * vec2<f32>(0.045, 0.02);
    let ux = dpdx(uv);
    let uy = dpdy(uv);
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
    let t = globals.time + f32(get_tag(in.instance_index) & 1023u) * 0.731;

    let data = textureSampleGrad(emissive_texture, emissive_sampler, uv, ux, uy);
    let art = textureSampleGrad(base_color_texture, base_color_sampler, uv, ux, uy).rgb;
    let scale = data.b;
    let texel = max(length(ux * TEXELS), length(uy * TEXELS));
    let near = smoothstep(7.0, 1.5, texel);
    let step = 1.5 / TEXELS;
    let h = vec2<f32>(
        textureSampleGrad(emissive_texture, emissive_sampler, uv + vec2<f32>(step.x, 0.0), ux, uy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, uv - vec2<f32>(step.x, 0.0), ux, uy).r,
        textureSampleGrad(emissive_texture, emissive_sampler, uv + vec2<f32>(0.0, step.y), ux, uy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, uv - vec2<f32>(0.0, step.y), ux, uy).r,
    );
    pbr.N = normalize(normal - (a * h.x + b * h.y) * 4.2 * inside.look.z * near);

    let crack = data.g;
    let ash = data.b;
    // Where the fire still lives.
    let place = in.uv_b.x;
    let grain = noise(spot * 4.3 + 9.0);
    let patch_here = smoothstep(0.12, 0.7, awake(spot, t) * (0.6 + 0.8 * grain)) * smoothstep(1.0, 0.85, abs(in.uv_b.y));
    let breath = 0.5 + 0.5 * sin(t * 0.85 - place * 4.0 + spot.x * 5.0);
    let alive = patch_here * (0.6 + 0.4 * breath);
    // The crack's own light, and what of it falls on the blocks beside it.
    let beside = textureSampleGrad(emissive_texture, emissive_sampler, uv,
        vec2<f32>(14.0, 0.0) / TEXELS, vec2<f32>(0.0, 14.0) / TEXELS).g;
    let core = pow(crack, 1.1) * alive;
    // From afar no crack is left to see: the spot itself glows, dull.
    let afar = smoothstep(12.0, 26.0, texel);
    let glow = (vec3<f32>(1.0, 0.09 + 0.16 * core, 0.012) * core * core * mix(2.4, 5.0, smoothstep(3.0, 9.0, texel))
        + vec3<f32>(0.07, 0.006, 0.001) * beside * alive * (1.0 - crack)
        + vec3<f32>(0.42, 0.05, 0.006) * alive * alive * grain * afar) * inside.look.x;

    // Charcoal is black and silky; ash is dull and pale, thicker along the
    // edges.
    // (Broken: caked thick in places, burnt off in others.)
    let caked = smoothstep(0.42, 0.72, noise(vec2<f32>(select(3.0, 90.0, in.uv_b.y > 0.0), spot.y * 1.1)) * 0.75 + 0.25 * grain);
    let rim = smoothstep(0.95 - 0.4 * caked, 1.0, abs(in.uv_b.y)) * caked;
    let bare = smoothstep(0.6, 0.9, abs(in.uv_b.y)) * (1.0 - caked);
    let powder = clamp(ash * mix(0.65 + 0.55 * sin(place * 7.7 + 2.0) * sin(place * 17.0 + 0.5), 1.25, rim) + rim * 0.3 * smoothstep(0.42, 0.7, data.r), 0.0, 1.0) * (1.0 - 0.9 * bare) * inside.look.y;
    let coal = vec3<f32>(dot(art, vec3<f32>(0.333))) * vec3<f32>(0.93, 0.98, 1.05) * (0.05 + 0.5 * art.g) * (1.0 - 0.85 * crack);
    pbr.material.base_color = vec4<f32>(mix(coal, vec3<f32>(0.5, 0.495, 0.48) * (0.45 + 0.75 * art.g), clamp(powder, 0.0, 1.0)), 1.0);
    pbr.material.metallic = 0.0;
    pbr.material.reflectance = vec3<f32>(mix(0.45, 0.15, powder));
    pbr.material.perceptual_roughness = mix(0.55, 0.95, max(powder, crack));
    let lit = lit_by_scene(pbr);

    var out: FragmentOutput;
    out.color = vec4<f32>(lit.rgb + glow, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}

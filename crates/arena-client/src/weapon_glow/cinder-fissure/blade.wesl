// Cinder Fissure: the blade (ADR 0200, `blade.rs`): plates of basalt that do
// not fit, painted (scripts/vfx/fire_strips.py), as Bevy's own material. The
// eye's ray goes down into the gaps step by step, so the plates hide what lies
// behind their rims as the blade turns. One river of melt runs from the guard to
// near the tip, drawn here and not painted, so that no blade has the same bend
// twice: wide in three places, with side arms that run out between the plates.
// It creeps along, its skin tears and closes again, and its light falls on the
// banks. Data painting: R height, G how hot the painted melt, B rock rather
// than what lies in a gap.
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
// How deep the gaps are, in strip widths, and in how many steps the eye's ray
// goes down into them.
const DEEP: f32 = 0.11;
const STEPS: i32 = 9;

// The strip's length on a blade, in blade widths (`blade.rs`).
const LONG: f32 = 5.9375;

fn chance(n: vec2<f32>) -> f32 {
    return fract(sin(dot(n, vec2<f32>(12.9898, 78.233))) * 43758.547);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    return mix(
        mix(chance(i), chance(i + vec2<f32>(1.0, 0.0)), f.x),
        mix(chance(i + vec2<f32>(0.0, 1.0)), chance(i + vec2<f32>(1.0, 1.0)), f.x),
        f.y,
    );
}

// Where the river crosses the blade at each bend: to and fro, near and far.
fn bend(k: f32) -> f32 {
    return (0.03 + 0.22 * chance(vec2<f32>(k, 3.0))) * (1.0 - 4.0 * fract(k * 0.5));
}

// The bends do not come at even steps: long reaches and short ones.
fn reach(y: f32) -> f32 {
    return y + 0.42 * sin(y * 1.13 + 0.6) + 0.3 * sin(y * 0.47 + 2.0);
}

// A wide place in it: it drifts to and fro, fills and runs low.
fn swell(place: f32, at: f32, long: f32, t: f32) -> f32 {
    let off = (place - at - 0.035 * sin(t * 0.13 + at * 40.0)) / long;
    return exp(-off * off) * (0.78 + 0.3 * sin(t * 0.31 + at * 23.0));
}

// How far inside the river a point is, below 0 on the rock beside it, in blade
// widths. `p`: across from the middle, along from the guard.
fn river(spot: vec2<f32>, place: f32, t: f32) -> f32 {
    // Broken banks, not brushed ones.
    var p = spot + vec2<f32>(
        (noise(spot * 5.0) - 0.5) * 0.12 + (noise(spot * 14.0 + 7.0) - 0.5) * 0.045,
        (noise(spot * 6.0 + 19.0) - 0.5) * 0.16,
    );
    p.y = reach(p.y);
    let k = floor(p.y);
    let middle = mix(bend(k), bend(k + 1.0), p.y - k);
    // One large, one long and lean, one small: not at even steps either.
    let pools = max(swell(place, 0.16, 0.055, t), max(0.72 * swell(place, 0.5, 0.11, t), 0.9 * swell(place, 0.7, 0.04, t)));
    let wide = 0.032 + 0.115 * pools - 0.09 * smoothstep(0.86, 0.95, place);
    var inside_it = wide - abs(p.x - middle) * 0.85;
    // An arm from most bends, thinner the further out.
    for (var j = -1.0; j < 2.5; j += 1.0) {
        let n = k + j;
        let start = vec2<f32>(bend(n), n);
        let way = vec2<f32>(sign(start.x) * 0.55 - start.x, (chance(vec2<f32>(n, 8.0)) - 0.35) * 1.2);
        let far = clamp(dot(p - start, way) / dot(way, way), 0.0, 1.0);
        let thick = (0.02 + 0.016 * chance(vec2<f32>(n, 5.0))) * (1.0 - 0.75 * far) - 0.07 * smoothstep(0.84, 0.92, place);
        inside_it = max(inside_it, thick - length(p - start - way * far));
    }
    return inside_it;
}

// What heat looks like: dead black, blood red, orange, yellow, nearly white.
fn hot(heat: f32) -> vec3<f32> {
    let h = clamp(heat, 0.0, 1.0);
    return vec3<f32>(
        2.4 * smoothstep(0.0, 0.6, h),
        1.5 * pow(h, 3.2),
        0.55 * pow(h, 8.0),
    );
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // Every derivative first: browsers refuse one after a branch.
    let dx = dpdx(in.world_position.xyz);
    let dy = dpdy(in.world_position.xyz);
    // The plates shorter than the strip is laid: thicker lumps. Drawn together
    // here and out there, so that on a long blade none comes twice alike.
    var uv = vec2<f32>(
        in.uv.x + (0.05 * sin(in.uv.y * 4.1) + 0.09 * sin(in.uv.y * 1.7 + 0.8)) * (1.0 - abs(in.uv_b.y)),
        in.uv.y * 1.15 + 0.07 * sin(in.uv.y * 5.3 + 1.0) + 0.2 * sin(in.uv.y * 2.3),
    );
    var ux = dpdx(uv);
    var uy = dpdy(uv);
    // The painting is shorter than a long blade. So the blade is broken into
    // pieces of uneven length, each with its own part of it, turned over or not
    // and larger or smaller; where two meet is one more crack.
    let cut = in.uv.y * LONG * 0.42 + 0.5 * sin(in.uv.y * LONG * 0.5 + 1.0) + 0.09 * (noise(in.uv * vec2<f32>(6.0, 30.0)) - 0.5);
    let piece = floor(cut);
    let seam = smoothstep(0.012, 0.05, min(cut - piece, piece + 1.0 - cut));
    let turned = select(1.0, -1.0, chance(vec2<f32>(piece, 21.0)) > 0.5);
    // (Across never past the painting's own sides.)
    let size = chance(vec2<f32>(piece, 22.0));
    let larger = vec2<f32>(turned * mix(0.76, 0.96, size), mix(0.8, 1.2, size));
    uv = (uv - vec2<f32>(0.5, 0.0)) * larger + vec2<f32>(0.5, chance(vec2<f32>(piece, 23.0)));
    ux *= larger;
    uy *= larger;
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

    // Down along the eye's ray until it meets rock.
    let slope = vec2<f32>(dot(-pbr.V, a), dot(-pbr.V, b)) / max(dot(pbr.V, normal), 0.55)
        * vec2<f32>(1.0, TEXELS.x / TEXELS.y) * DEEP * inside.look.w;
    // The same place in blade widths, and what a step into the gap is there.
    let spot = vec2<f32>(in.uv.x - 0.5, in.uv.y * LONG);
    let into = slope * vec2<f32>(turned, LONG);
    let place = in.uv_b.x;
    var at = in.uv;
    var deep = 0.0;
    var last = 0.0;
    var over = 0.0;
    for (var k = 0; k < STEPS; k++) {
        let bank = 1.0 - smoothstep(-0.03, 0.01, river(spot + into * deep, place, t));
        let floor_here = 0.72 - bank * seam * textureSampleGrad(emissive_texture, emissive_sampler, uv + slope * deep, ux, uy).r;
        if (floor_here <= deep) {
            // Between the last two steps, where they cross.
            let under = deep - floor_here;
            deep = mix(last, deep, clamp(over / max(over + under, 1e-4), 0.0, 1.0));
            break;
        }
        over = floor_here - deep;
        last = deep;
        deep += 0.72 / f32(STEPS);
    }
    at = uv + slope * deep;
    let here = textureSampleGrad(emissive_texture, emissive_sampler, at, ux, uy);
    let art = textureSampleGrad(base_color_texture, base_color_sampler, at, ux, uy).rgb;
    let rock = here.b;

    let wet = river(spot + into * deep, place, t);
    let beside = min(wet, 0.0);
    let stream = smoothstep(-0.006, 0.004, wet);

    // The melt creeps toward the tip: the grain on it is drawn along a little
    // and starts anew, twice over and half a turn apart, so that neither start
    // is seen.
    let turn = vec2<f32>(fract(t * 0.09), fract(t * 0.09 + 0.5));
    let much = abs(turn.x * 2.0 - 1.0);
    let flow = spot + into * deep;
    let one = flow - vec2<f32>(0.0, 0.5 * (turn.x - 0.5));
    let two = flow - vec2<f32>(0.0, 0.5 * (turn.y - 0.5)) + 31.0;
    let skin = mix(
        noise(one * vec2<f32>(11.0, 6.0)) * 0.6 + noise(one * vec2<f32>(29.0, 17.0)) * 0.4,
        noise(two * vec2<f32>(11.0, 6.0)) * 0.6 + noise(two * vec2<f32>(29.0, 17.0)) * 0.4,
        much,
    );
    // Its wrinkles, from the painted rock's grain.
    let grain = textureSampleGrad(base_color_texture, base_color_sampler,
        at * vec2<f32>(1.7, 2.3) + vec2<f32>(0.0, -t * 0.006), ux * 2.0, uy * 2.0).g;
    let surge = 0.5 + 0.5 * sin(t * 0.7 + flow.y * 1.9) * sin(t * 0.43 - flow.y * 0.8 + flow.x * 4.0);
    // Heat comes down the seam in slow, uneven waves.
    let pulse = 0.5 + 0.3 * sin(flow.y * 1.7 - t * 0.55) + 0.2 * sin(flow.y * 3.9 - t * 0.83 + 2.0);
    // Deep red at the banks, white-yellow in the middle of a wide place, and
    // dark scabs that drift on it.
    let scab = smoothstep(0.5, 0.68, skin + 0.1 * surge) * (1.0 - 0.45 * smoothstep(0.05, 0.12, wet));
    let run = 0.42 * smoothstep(-0.006, 0.014, wet) + 0.36 * smoothstep(0.008, 0.045, wet) + 0.3 * smoothstep(0.04, 0.11, wet);
    // In the painted gaps near it something still glows.
    let bed = smoothstep(0.5, 0.05, rock) * smoothstep(0.42, 0.12, here.r);
    let close = smoothstep(-0.26, -0.02, beside);
    let seep = max(here.g * 0.55, bed * (0.2 + 0.4 * surge * smoothstep(0.03, 0.2, grain))) * close * close;
    let heat = max(run * (1.0 - 0.62 * scab) * (0.58 + 0.52 * pulse) + (grain - 0.2) * 0.12 * stream, seep * (1.0 - stream));

    // The rock's own relief; from afar it is smooth.
    let texel = max(length(ux * TEXELS), length(uy * TEXELS));
    let near = smoothstep(7.0, 1.5, texel);
    let step = 1.5 / TEXELS;
    let h = vec2<f32>(
        textureSampleGrad(emissive_texture, emissive_sampler, at + vec2<f32>(step.x, 0.0), ux, uy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, at - vec2<f32>(step.x, 0.0), ux, uy).r,
        textureSampleGrad(emissive_texture, emissive_sampler, at + vec2<f32>(0.0, step.y), ux, uy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, at - vec2<f32>(0.0, step.y), ux, uy).r,
    );
    pbr.N = normalize(normal - (a * h.x + b * h.y) * 4.5 * inside.look.z * near);

    // Little of the arena's light gets down there.
    let open_sky = smoothstep(0.6, 0.0, deep);
    // The painted melt is no pale stone: only what is as dark as rock is lit.
    let painted = mix(vec3<f32>(0.05), art, clamp(rock * 1.5, 0.0, 1.0) * (1.0 - stream));
    let ground = vec3<f32>(min(min(painted.r, painted.g * 1.1), painted.b * 1.2)) * smoothstep(0.75, 0.45, max(painted.r, painted.g));
    pbr.material.base_color = vec4<f32>(ground * ground * vec3<f32>(8.0, 8.1, 8.4) * mix(0.12, 1.0, open_sky), 1.0);
    pbr.material.metallic = 0.0;
    pbr.material.reflectance = vec3<f32>(0.3);
    pbr.material.perceptual_roughness = 0.72;
    let lit = lit_by_scene(pbr);

    let breath = 0.82 + 0.18 * sin(t * 0.9 + uv.y * 7.0) * sin(t * 0.57 + 2.0);
    let glow = hot(heat) * (0.45 + 0.85 * heat) * breath * inside.look.x;
    // Its light on the banks: strong on the walls down in the gap and on the
    // rims that face it, gone a quarter of a blade away.
    let walls = vec3<f32>(1.0, 0.2, 0.03) * (0.05 + art * rock)
        * (exp(beside * 42.0) * 3.4 + exp(beside * 13.0) * 0.5) * (0.6 + 0.8 * smoothstep(0.02, 0.4, deep))
        * (1.0 - stream) * smoothstep(0.97, 0.85, place) * breath * inside.look.y;

    var out: FragmentOutput;
    out.color = vec4<f32>(lit.rgb + glow + walls, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}

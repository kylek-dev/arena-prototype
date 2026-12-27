// What every `carved.wesl` needs: clouds in the weapon's own space, which know
// no seam, the cracks of its map, and what a place of the weapon is.
import arena_client::weapon_glow::light::lit as lit_by_scene;
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_functions::get_tag,
    mesh_view_bindings::globals,
    pbr_bindings::{base_color_texture, base_color_sampler, emissive_texture, emissive_sampler},
    pbr_functions::main_pass_post_lighting_processing,
    pbr_types::PbrInput,
};

fn chance(p: vec3<f32>) -> f32 {
    var q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn lump(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let e = vec2<f32>(0.0, 1.0);
    return mix(
        mix(mix(chance(i), chance(i + e.yxx), u.x), mix(chance(i + e.xyx), chance(i + e.yyx), u.x), u.y),
        mix(mix(chance(i + e.xxy), chance(i + e.yxy), u.x), mix(chance(i + e.xyy), chance(i + e.yyy), u.x), u.y),
        u.z,
    );
}

// 0 to 1, mostly about a half.
fn cloud(p: vec3<f32>) -> f32 {
    return (lump(p) * 4.0 + lump(p * 2.03 + 7.1) * 2.0 + lump(p * 4.11 + 3.7)) / 7.0;
}

// 1 in a crack of the map's `far` from one, `wide` of what it knows; never
// thinner than the picture can show (`blur`), only fainter.
fn crack(far: f32, wide: f32, blur: f32) -> f32 {
    let w = max(wide, blur * 1.6);
    return smoothstep(w, 0.0, far) * min(1.0, wide / w + 0.25);
}

struct Place {
    // The weapon's own color here, and where here is in its space (m).
    steel: vec3<f32>,
    here: vec3<f32>,
    // How far from the emblem (m), and from the nearest crack (1: 12 mm).
    far: f32,
    split: f32,
    blur: f32,
    // 1 in the emblem's carving, and in the grooves off it; 1 close beside it.
    full: f32,
    groove: f32,
    close: f32,
    // Uneven, slow to change: where cracks are awake.
    uneven: f32,
    // 1 where the carved place is a broad one, not an emblem.
    broad: f32,
    // Seconds, another beginning for each weapon.
    t: f32,
};

fn place(in: VertexOutput) -> Place {
    let map = textureSample(emissive_texture, emissive_sampler, in.uv);
    var p: Place;
    p.steel = textureSample(base_color_texture, base_color_sampler, in.uv).rgb;
    p.here = in.color.xyz;
    p.far = map.g * 0.25;
    p.split = map.b;
    p.blur = fwidth(map.b);
    p.full = smoothstep(0.3, 0.75, map.r);
    p.groove = smoothstep(0.08, 0.35, map.r) * (1.0 - p.full);
    p.close = smoothstep(0.024, 0.0, p.far) * (1.0 - p.full);
    p.t = globals.time + f32(get_tag(in.instance_index) & 1023u) * 0.731;
    p.broad = 1.0 - in.color.w;
    p.uneven = cloud(p.here * 13.0 + vec3<f32>(0.0, p.t * 0.035, 0.0));
    return p;
}

// How awake the cracks are here: by the emblem most, `reach` 1 as far as made.
fn awake(p: Place, reach: f32) -> f32 {
    return smoothstep(0.0, 0.42, 0.40 * reach - p.far * 1.9 + (p.uneven - 0.5) * 0.75);
}

// The normal `n` where the surface stands `height` (m) up from the steel.
fn raised(in: VertexOutput, n: vec3<f32>, height: f32) -> vec3<f32> {
    let dx = dpdx(in.world_position.xyz);
    let dy = dpdy(in.world_position.xyz);
    let r1 = cross(dy, n);
    let r2 = cross(n, dx);
    let area = dot(dx, r1);
    let slope = (dpdx(height) * r1 + dpdy(height) * r2) * sign(area);
    return normalize(max(abs(area), 1e-9) * n - slope);
}

// Of a broad place's light: thin bright currents in it and dark between them,
// so that it is matter with depths and not a lamp. An emblem's stays whole.
fn currents(p: Place, light: vec3<f32>) -> vec3<f32> {
    let bend = cloud(p.here * 21.0 + vec3<f32>(0.0, -p.t * 0.05, p.t * 0.03)) - 0.5;
    let flow = cloud(p.here * 58.0 + bend * vec3<f32>(2.2, -1.6, 1.9) + vec3<f32>(p.t * 0.05, -p.t * 0.09, 0.0));
    let wisp = cloud(p.here * 96.0 - bend * vec3<f32>(3.1, 2.4, -2.7) + vec3<f32>(9.1, -p.t * 0.16, 3.3));
    let thread = pow(1.0 - clamp(abs(wisp - 0.5) * 5.0, 0.0, 1.0), 3.0);
    let deep = smoothstep(0.32, 0.74, flow);
    let depth = 0.07 + 0.42 * deep * deep + 0.55 * thread * (0.25 + deep);
    // Pale only where it is brightest.
    let peak = max(max(light.r, light.g), max(light.b, 0.001));
    let deeper = mix(light * light / peak, light, smoothstep(0.45, 0.95, depth)) * depth;
    return mix(light, deeper, p.broad * p.full);
}

fn finish(pbr: PbrInput, light: vec3<f32>) -> vec4<f32> {
    let lit = lit_by_scene(pbr);
    return main_pass_post_lighting_processing(pbr, vec4<f32>(lit.rgb + light, 1.0));
}

// The nearest of the crystals packed at `p`: a way it looks, and how far its
// border is (0 on it).
fn crystal(p: vec3<f32>) -> vec4<f32> {
    let i = floor(p);
    let f = p - i;
    var best = vec2<f32>(9.0, 9.0);
    var own = vec3<f32>(0.0);
    for (var k = 0; k < 27; k++) {
        let o = vec3<f32>(f32(k % 3), f32((k / 3) % 3), f32(k / 9)) - 1.0;
        let c = i + o;
        let at = vec3<f32>(chance(c), chance(c + 31.7), chance(c + 73.1));
        let d = o + at - f;
        let away = dot(d, d);
        if (away < best.x) {
            best = vec2<f32>(away, best.x);
            own = at;
        } else if (away < best.y) {
            best.y = away;
        }
    }
    return vec4<f32>(normalize(own * 2.0 - 1.0 + 0.001), sqrt(best.y) - sqrt(best.x));
}

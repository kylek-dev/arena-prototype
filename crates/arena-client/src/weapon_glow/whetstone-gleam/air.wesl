// Whetstone Gleam: a blade on the wheel (ADR 0200, `air.rs`). Flat steel filings
// drift at six depths round the blade and flash one after another as they turn,
// in a thin dark smoke of the finest of them; sparks fly off the edge where the
// stone bites. The picture (scripts/vfx/whetstone_gleam_dust.py) goes round both
// ways: R haze, G filings, B when each flashes, A haze from afar.
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_previous_world_from_local, get_tag};
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Air {
    // How bright, how many cards.
    look: vec4<f32>,
    extra: vec4<f32>,
};
@group(3) @binding(0) var<uniform> air: Air;
@group(3) @binding(1) var art: texture_2d<f32>;
@group(3) @binding(2) var art_sampler: sampler;

struct Vertex {
    @builtin(instance_index) instance: u32,
    // The blade's heel, and the way from there to its tip (m).
    @location(0) heel: vec3<f32>,
    @location(1) blade: vec3<f32>,
    // Which corner, -1 to 1; which card and of how many.
    @location(2) corner: vec2<f32>,
    @location(3) card: vec2<f32>,
    // The way across to the blade's edge (half its width, m); w: half its
    // thickness.
    @location(4) across: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    // Across, -1 to 1; along the blade, 0 the guard, 1 the point. A spark: its
    // own corner.
    @location(0) at: vec2<f32>,
    // 1 before the blade, 0 behind it, 2 a spark; which card; how far it reaches
    // to each side and the blade's length (m).
    @location(1) @interpolate(flat) ring: vec4<f32>,
    // How much of it is there, a number for each weapon. A spark: its age.
    @location(2) @interpolate(flat) now: vec2<f32>,
};

// How large the picture is for a blade of half a meter (m); a longer one's
// filings are larger, as it is wider.
const TILE: f32 = 0.42;
// The first cards are the dust, behind the blade and before it; the rest are
// one spark each.
const BEHIND: f32 = 4.0;
const DUST: f32 = 6.0;

fn chance(n: f32) -> f32 {
    return fract(sin(n * 12.9898 + 4.13) * 43758.547);
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let blade = (model * vec4<f32>(v.blade, 0.0)).xyz;
    let edge = (model * vec4<f32>(v.across.xyz, 0.0)).xyz;
    let long = max(length(blade), 1e-4);
    let k = v.card.x;
    let own = f32(get_tag(v.instance) & 1023u) * 0.731;
    let t = globals.time + own;
    var place = v.corner.y * 0.80 + 0.54;
    var out: VertexOutput;

    // A spark: when it began, where on the edge, and how it flies.
    let lasts = 0.16 + 0.15 * chance(k * 3.1);
    let turn = t / lasts + chance(k * 5.7);
    let age = fract(turn);
    let me = floor(turn) * 1.37 + k * 7.9 + own;
    let bites = mix(0.06, 0.96, chance(me));
    let spark = k > DUST - 0.5;
    if (spark) { place = bites; }

    let local = v.heel + v.blade * place;
    let root = (model * vec4<f32>(local, 1.0)).xyz;
    let was = (get_previous_world_from_local(v.instance) * vec4<f32>(local, 1.0)).xyz;
    let moved = (root - was) / max(globals.delta_time, 0.004);
    let fast = length(moved);
    let eye = normalize(view.world_position - root);
    var world: vec3<f32>;
    if (spark) {
        // Off the edge in a narrow spray, bent down by its weight; a swing leaves
        // them behind as a fan.
        let swung = smoothstep(3.0, 7.0, fast);
        let start = root + edge * 0.95;
        let aside = cross(normalize(edge), blade / long);
        let throws = normalize(edge) * (0.55 + 0.5 * chance(me + 2.0)) + blade / long * (0.75 * chance(me + 3.0) - 0.15)
            + aside * 0.7 * (chance(me + 4.0) - 0.5);
        let speed = throws * (0.35 + 0.75 * chance(me + 5.0)) - moved * (0.12 + 0.25 * chance(me + 6.0)) * swung;
        let s = age * lasts;
        let at = start + speed * s + vec3<f32>(0.0, -3.2 * s * s, 0.0);
        let goes = speed + vec3<f32>(0.0, -6.4 * s, 0.0);
        let far = distance(view.world_position, at);
        let thin = (0.0005 + 0.0005 * chance(me + 7.0)) * max(far / 1.6, 1.0) * (1.0 - 0.5 * age);
        let across = normalize(cross(goes, eye) + vec3<f32>(1e-5, 0.0, 0.0));
        world = at + goes * (0.016 + 0.012 * chance(me + 8.0)) * v.corner.y * min(age * 6.0, 1.0) + across * thin * 2.0 * v.corner.x + eye * 0.01;
        out.at = v.corner;
        out.ring = vec4<f32>(2.0, 0.0, 0.0, 0.0);
        out.now = vec2<f32>(age, 0.0);
    } else {
        let near = step(BEHIND - 0.5, k);
        let radius = (0.30 + 0.02 * k - 0.05 * near) * pow(long / 0.5, 0.12);
        let out_way = cross(blade, eye);
        let side = out_way / max(length(out_way), 1e-5);
        // At a run it hangs back, the furthest most.
        let back = -moved / max(fast, 1e-3) * min(fast * (0.014 + 0.007 * k), 0.17);
        world = root + side * v.corner.x * radius + back + eye * mix(-0.025 - 0.045 * k, 0.04 + 0.05 * (k - BEHIND), near);
        out.at = vec2<f32>(v.corner.x, place);
        out.ring = vec4<f32>(near, k, radius, long);
        out.now = vec2<f32>(mix(1.0, 0.4, smoothstep(9.0, 20.0, fast)), own);
    }
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    return out;
}

fn dust(at: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    return textureSampleGrad(art, art_sampler, fract(at), dx, dy);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let dx = dpdx(in.at);
    let dy = dpdy(in.at);
    if (in.ring.x > 1.5) {
        // White hot at its head, orange behind, and out in an instant.
        let body = (1.0 - in.at.x * in.at.x) * smoothstep(-1.0, 0.7, in.at.y) * (1.0 - smoothstep(0.8, 1.0, in.at.y));
        let heat = 1.0 - in.now.x;
        let glows = body * smoothstep(0.0, 0.25, heat);
        return vec4<f32>(mix(vec3<f32>(3.2, 0.85, 0.10), vec3<f32>(7.0, 4.2, 1.7), body * heat) * glows * air.look.x, glows * 0.5);
    }
    let t = globals.time + in.now.y;
    let near = in.ring.x;
    let k = in.ring.y;
    let radius = in.ring.z;
    let along = in.at.y * in.ring.w;
    let tile = TILE * pow(in.ring.w / 0.5, 0.75);
    // Each depth drifts its own slow way and turns a little on it.
    let sway = 0.018 * vec2<f32>(sin(along * 9.0 + t * 0.5 + k * 2.0), sin(in.at.x * 3.0 + t * 0.41 + k));
    let p = (vec2<f32>(in.at.x * radius + t * 0.016 * (k % 2.0 * 2.0 - 1.0), along - t * 0.011) + sway) / tile + k * vec2<f32>(0.137, 0.271);
    let gx = vec2<f32>(dx.x * radius, dx.y * in.ring.w) / tile;
    let gy = vec2<f32>(dy.x * radius, dy.y * in.ring.w) / tile;
    let here = dust(p, gx, gy);
    let drift = dust(p * 0.43 + vec2<f32>(0.31, 0.17), gx * 0.43, gy * 0.43).a;
    let texels = max(length(gx), length(gy)) * 1024.0;
    // Further off the filings seen are larger and fewer.
    let large = dust(p * 0.37 + 0.5, gx * 0.37, gy * 0.37);
    let mid = smoothstep(3.0, 6.5, texels);

    // It has no outline: how far it reaches is as uneven as itself.
    let q = vec2<f32>(in.at.x + 0.22 * sin(k * 2.4 + 0.6), (in.at.y - 0.54) / 0.72 + 0.16 * sin(k * 3.7));
    let off = length(q * vec2<f32>(1.1, 0.85)) + 0.16 * sin(in.at.y * 9.0 + k * 2.1 + t * 0.23) * sin(in.at.x * 4.0 + k);
    let reach = 1.0 - smoothstep(0.02, 0.86, off - (drift * 0.6 + here.a * 0.4 - 0.45) * 1.1);
    // It is gone well before the card ends, nowhere along a straight line.
    let rim = vec2<f32>(abs(in.at.x), abs(in.at.y - 0.54) / 0.80);
    let sides = (1.0 - smoothstep(0.35, 0.95, length(rim * rim) + (0.5 - drift) * 0.7)) * (1.0 - smoothstep(0.75, 0.97, max(rim.x, rim.y)));
    let body = reach * sides * in.now.x;

    // The finest of it: a thin dark smoke of steel.
    let much = smoothstep(0.12, 1.0, here.a * 0.62 + drift * 0.55);
    let haze = much * (0.5 + 0.6 * mix(here.r / max(here.a, 0.08), 0.6, mid)) * body * mix(1.55, 0.12, near);

    // Flat filings: gray, and for an instant, as one turns its face, a flash.
    let faces = clamp(0.5 + 0.5 * cos(6.2832 * (here.b * 9.0 + t * (0.45 + 0.5 * here.b))), 0.001, 1.0);
    let faces_large = clamp(0.5 + 0.5 * cos(6.2832 * (large.b * 9.0 + t * (0.4 + 0.4 * large.b))), 0.001, 1.0);
    let there = smoothstep(0.01, 0.2, body);
    let steel = here.g * there * (1.0 - mid) * mix(0.85, 0.6, near);
    let steel_large = large.g * there * mid * mix(0.95, 0.7, near);
    let flash = steel * (pow(faces, 90.0) * 16.0 + pow(faces, 8.0) * 0.6) + steel_large * (pow(faces_large, 60.0) * 16.0 + pow(faces_large, 6.0) * 0.8);

    // Lit by the sparks, now here, now there along the edge.
    let lit = smoothstep(0.1, 1.0, sin(in.at.y * 11.0 + t * 1.3) * sin(in.at.y * 6.0 - t * 0.83 + 1.0) + 0.25) * exp(-in.at.x * in.at.x * 9.0)
        * (0.31 + 0.12 * sin(t * 13.0 + sin(t * 7.1) * 2.0)) * smoothstep(0.15, 0.8, here.a);
    let amber = vec3<f32>(1.0, 0.44, 0.12) * lit;
    // Dark, but pale in patches where it catches the light.
    let catches = smoothstep(0.42, 0.8, large.a + 0.12 * sin(t * 0.7 + k * 2.0));
    let gray = mix(vec3<f32>(0.025, 0.027, 0.032), vec3<f32>(0.066, 0.070, 0.078), much) + vec3<f32>(0.36, 0.375, 0.40) * catches * much;
    let metal = clamp(steel + steel_large, 0.0, 0.9);
    let hides = clamp(haze * air.look.x, 0.0, 0.8);
    let color = (gray + amber) * hides * (1.0 - metal) + (vec3<f32>(0.05, 0.053, 0.06) + 0.38 * faces * faces + amber * 1.6) * metal
        + vec3<f32>(0.94, 0.97, 1.0) * flash * air.look.x;
    return vec4<f32>(color, hides + metal * (1.0 - hides));
}

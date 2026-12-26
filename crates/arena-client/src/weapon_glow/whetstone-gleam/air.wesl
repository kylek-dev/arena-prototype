// Whetstone Gleam: the air of a grinder's shop (ADR 0200, `air.rs`). Fine metal
// dust hangs round the blade in four rings, one inside the other, and turns
// slowly about it, each at its own pace; a filing flashes when its flat side
// meets the light. Two cards a ring: its far half behind the blade, its near
// half, much thinner, before it. The picture (scripts/vfx/whetstone_gleam_dust.py)
// goes round both ways: R haze, G filings, B when each flashes, A haze from afar.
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
    // Across the ring, -1 to 1; along the blade, 0 the guard, 1 the point.
    @location(0) at: vec2<f32>,
    // Which ring, 1 for its near half, its radius and the blade's length (m).
    @location(1) @interpolate(flat) ring: vec4<f32>,
    // How much of it is there, a number for each weapon.
    @location(2) @interpolate(flat) now: vec2<f32>,
};

// How large the picture is (m).
const TILE: f32 = 0.42;

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let blade = (model * vec4<f32>(v.blade, 0.0)).xyz;
    let long = max(length(blade), 1e-4);
    // The far halves first: what comes later is drawn over it.
    let near = step(v.card.y * 0.5 - 0.5, v.card.x);
    let j = v.card.x - near * v.card.y * 0.5;
    let radius = (0.118 + 0.056 * j) * pow(long / 0.75, -0.05);

    let place = v.corner.y * 0.64 + 0.52;
    let local = v.heel + v.blade * place;
    let root = (model * vec4<f32>(local, 1.0)).xyz;
    let was = (get_previous_world_from_local(v.instance) * vec4<f32>(local, 1.0)).xyz;
    let moved = (root - was) / max(globals.delta_time, 0.004);
    let fast = length(moved);
    let eye = normalize(view.world_position - root);
    let out_way = cross(blade, eye);
    let side = out_way / max(length(out_way), 1e-5);
    // At a run it hangs back, the outer rings most.
    let back = -moved / max(fast, 1e-3) * min(fast * (0.012 + 0.012 * j), 0.16);
    let world = root + side * v.corner.x * radius + back
        + eye * mix(-0.02 - radius * 0.5, 0.012 + radius * 0.35, near);
    var out: VertexOutput;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.at = vec2<f32>(v.corner.x, place);
    out.ring = vec4<f32>(j, near, radius, long);
    out.now = vec2<f32>(mix(1.0, 0.35, smoothstep(3.0, 9.0, fast)), f32(get_tag(v.instance) & 1023u) * 0.731);
    return out;
}

fn dust(at: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    return textureSampleGrad(art, art_sampler, fract(at), dx, dy);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time + in.now.y;
    let j = in.ring.x;
    let near = in.ring.y;
    let radius = in.ring.z;
    // Where on the ring this is.
    let x = clamp(in.at.x, -0.995, 0.995);
    let angle = x * 1.3 * mix(-1.0, 1.0, near) + (1.0 - near) * 3.1416;
    let along = in.at.y * in.ring.w;
    let turned = angle + t * (0.34 - 0.05 * j) + 0.2 * sin(along * 7.0 + j * 2.0 + t * 0.21);
    let p = vec2<f32>(turned * radius + j * 0.137, along + 0.03 * sin(turned * 2.0 + j) - t * 0.008 + j * 0.171) / TILE;
    let dx = dpdx(in.at);
    let dy = dpdy(in.at);
    let gx = vec2<f32>(dx.x * radius * 1.3, dx.y * in.ring.w) / TILE;
    let gy = vec2<f32>(dy.x * radius * 1.3, dy.y * in.ring.w) / TILE;
    let here = dust(p, gx, gy);
    let drift = dust(p * 0.43 + vec2<f32>(0.31, 0.17), gx * 0.43, gy * 0.43).a;
    let texels = max(length(gx), length(gy)) * 1024.0;
    // Further off the specks are larger and fewer, and at last only haze.
    let large = dust(p * 0.37 + 0.5, gx * 0.37, gy * 0.37);
    let mid = smoothstep(0.9, 2.2, texels);
    let afar = smoothstep(3.0, 8.0, texels);

    // Uneven and torn: no ring is ever whole, and it thins out at its ends.
    let torn = (0.52 - drift) * 0.7 + 0.12 * sin(along * 11.0 + j * 2.6 + t * 0.3);
    let ends = smoothstep(-0.12, 0.26, in.at.y + (drift - 0.5) * 0.35) * smoothstep(-0.12, 0.0, in.at.y) * smoothstep(1.14, 0.84, in.at.y)
        * smoothstep(0.0, 0.3, in.at.y + 0.08 - torn) * smoothstep(0.0, 0.3, 1.12 - in.at.y - torn);
    let rim = smoothstep(0.0, 0.5, 1.0 - abs(x)) * smoothstep(0.0, 0.5, 1.0 - abs(x) - torn * 0.6);
    let much = here.a * 0.75 + drift * 0.7 + 0.01;
    let specks = mix(mix(here.r / max(here.a, 0.05), 0.25 + 0.6 * large.r / max(large.a, 0.05), mid), 0.62, afar);
    let haze = smoothstep(0.0, 0.9, much) * clamp(0.24 + specks, 0.0, 1.2) * rim * ends * mix(1.0, 0.07, near) * in.now.x;

    // A filing flashes as it turns. From afar fewer and larger ones do.
    let beat = pow(0.5 + 0.5 * cos(6.2832 * (here.b * 7.0 + t * (0.35 + 0.3 * here.b))), 18.0);
    let slow = pow(0.5 + 0.5 * cos(6.2832 * (large.b * 7.0 + t * 0.4)), 26.0);
    let glint = (here.g * (0.45 + 6.0 * beat) * (1.0 - 0.8 * mid) + large.g * large.g * slow * 5.0)
        * rim * ends * smoothstep(0.02, 0.5, much + 0.25) * mix(1.0, 0.4, near) * in.now.x;

    let light = mix(vec3<f32>(0.10, 0.10, 0.11), vec3<f32>(0.82, 0.81, 0.79), smoothstep(0.05, 1.0, much) * (0.45 + 0.55 * specks))
        // Lit by the sparks where they leave the edge.
        + vec3<f32>(1.0, 0.46, 0.13) * (exp(-pow((in.at.y - 0.6) / 0.12, 2.0)) + exp(-pow((in.at.y - 0.21) / 0.10, 2.0)))
            * exp(-x * x * 3.0) * (0.30 + 0.12 * sin(t * 13.0 + sin(t * 7.1) * 2.0)) * (1.0 - 0.6 * afar);
    let hides = clamp(haze * air.look.x, 0.0, 0.9);
    return vec4<f32>(light * hides + vec3<f32>(1.0, 0.94, 0.82) * glint * air.look.x, clamp(hides + glint * 0.3, 0.0, 1.0));
}

// Geodeheart: raw amethyst growing from one edge of the blade (ADR 0200,
// `fringe.rs`), rendered clusters (scripts/vfx/geodeheart_crystals.py). Upper
// half of the picture: color, and what is there; lower half: which way each
// face looks, by which it is lit anew here. in.uv: along the edge, and 1 on
// the edge to 0 at the top.
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::{globals, lights, view},
    mesh_functions::get_world_from_local,
};

struct Fringe {
    // How bright, how far it reaches.
    look: vec4<f32>,
    // x: which edge, 1 or -1; y: how light the crystal is; z: the
    // coat's `long`.
    extra: vec4<f32>,
};
@group(3) @binding(0) var<uniform> fringe: Fringe;
@group(3) @binding(1) var art: texture_2d<f32>;
@group(3) @binding(2) var art_sampler: sampler;

// What the painting shows: how long, how high.
const LONG: f32 = 5.6;
const TALL: f32 = 0.5;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // Every derivative first: browsers refuse one after a branch.
    let dx = dpdx(in.world_position.xyz);
    let dy = dpdy(in.world_position.xyz);
    let ux = dpdx(in.uv);
    let uy = dpdy(in.uv);
    let high = abs(in.uv_b.y) / (TALL / LONG * fringe.extra.z) * -0.5;
    let gx = vec2<f32>(ux.x, dpdx(high));
    let gy = vec2<f32>(uy.x, dpdy(high));
    let face = normalize(cross(dx, dy));
    let r1 = cross(dy, face);
    let r2 = cross(face, dx);
    let area = dot(dx, r1);
    let across = (ux.x * r1 + uy.x * r2) / select(area, 1e-12, abs(area) < 1e-12);
    let up = (ux.y * r1 + uy.y * r2) / select(area, 1e-12, abs(area) < 1e-12);

    // Only one edge has crystals: the height's sign tells the two apart.
    if in.uv_b.y * fringe.extra.x < 0.0 { discard; }
    let run = across / max(length(across), 1e-4);
    let out_way = cross(face, run) * sign(dot(cross(face, run), -up));

    // By the true height, so that crystals keep their shape on a sheet that is
    // high in some places and low in others.
    // How far along the blade this is, 0 to 1, about: a blade is some seven
    // widths long, and each of the two sheets begins elsewhere on the painting
    // (`fringe.rs`); which one this is, its lean tells.
    let first = dot(cross(run, face) * sign(dot(cross(run, face), -up)), normalize(in.world_normal)) > 0.0;
    let along = (in.uv.x - select(0.5696, 0.0882, first)) * fringe.extra.z / 7.0;
    let row = 1.0 - abs(in.uv_b.y) / (TALL / LONG * fringe.extra.z);
    if row < 0.01 { discard; }
    let at = vec2<f32>(in.uv.x, clamp(row, 0.0, 0.985) * 0.5);
    let color = textureSampleGrad(art, art_sampler, at, gx, gy);
    let way = textureSampleGrad(art, art_sampler, at + vec2<f32>(0.0, 0.5), gx, gy);
    let cover = smoothstep(0.35, 0.65, color.a) * smoothstep(0.12, 0.3, in.uv_b.x) * smoothstep(0.0, 0.1, in.uv.y)
        // None at the point: it is to be sharp.
        * smoothstep(0.90, 0.84, along);
    if cover < 0.01 { discard; }

    let v = normalize(view.world_position - in.world_position.xyz);
    let front = face * sign(dot(face, v));
    let lean = way.rg * 2.0 - 1.0;
    let n = normalize(run * lean.x + out_way * lean.y
        + front * sqrt(max(1.0 - dot(lean, lean), 0.02)));
    let clear = way.b;

    let sun = lights.directional_lights[0];
    let strong = sun.color.rgb * view.exposure * 0.3183;
    let sky = lights.ambient_color.rgb * view.exposure + strong * 0.22;
    let falls = max(dot(n, sun.direction_to_light), 0.0);
    // Light also comes through a crystal from behind.
    let through = clear * 0.35 * max(dot(-n, sun.direction_to_light), 0.0);
    let body = color.rgb * mix(1.5, fringe.extra.y, clear);
    var light = body * (strong * (falls + through) + sky);
    let mirror = reflect(-v, n);
    let caught = pow(max(dot(mirror, sun.direction_to_light), 0.0), 60.0)
        + 0.5 * pow(max(dot(mirror, normalize(vec3<f32>(-0.7, 0.35, 0.5))), 0.0), 40.0)
        + 0.3 * pow(max(dot(mirror, normalize(vec3<f32>(0.75, 0.1, 0.55))), 0.0), 40.0);
    let graze = pow(1.0 - max(dot(n, v), 0.0), 4.0);
    light += (strong * 0.24 + 0.08) * caught * clear * vec3<f32>(0.9, 0.84, 1.0);
    light += sky * graze * clear * 0.6;
    // The light that travels in the blade comes by here too.
    let place = fract(globals.time / 4.0) * 1.75 - 0.25;
    let from_it = (along - place) / 0.11;
    light += vec3<f32>(0.34, 0.09, 0.80) * clear * exp(-from_it * from_it) * smoothstep(0.2, 1.0, row) * (0.25 + 5.0 * color.b);
    return vec4<f32>(light * fringe.look.x, 1.0) * cover;
}

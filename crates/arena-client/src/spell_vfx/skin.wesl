// A skin on a body (ADR 0171, `skin.rs`): hardened blood, or any second
// skin a look's aura lays, drawn over the body's own meshes on the same
// bones, a few millimetres off them.
//
// Its pattern is drawn from numbers on the body's rest pose (where each
// vertex sits before the bones move it, in metres from the soles), so it
// sticks to the skin as the body moves, with no seam where the kit's
// texture has one. It crawls out from one point of the body as it comes
// (a bright wet front running ahead), beats from there while it lasts, and
// crumbles piece by piece as it goes: the mesh tag carries how far along
// each is. Lit by the scene's sun and a sky of its own, glossy where the
// look says. Premultiplied: what it covers it hides, its glow adds.
// Everything is numbers, no texture: WebGPU and WebGL2 show the same.
import bevy_pbr::render::mesh_functions;
import bevy_pbr::render::skinning;
import bevy_pbr::render::mesh_bindings::mesh;
import bevy_pbr::render::morph;
import bevy_pbr::render::forward_io::{Vertex, UncompressedVertex, decompress_vertex};
import bevy_pbr::render::mesh_view_bindings::{view, globals, lights};

struct Skin {
    // Its lit colour (linear); w: how solid it is.
    color: vec4<f32>,
    // Its colour in the dark; w: its gloss.
    deep: vec4<f32>,
    // The wet edge's glow; w: its brightness.
    edge: vec4<f32>,
    // How much it covers, its grain a metre, how far it stands off (m),
    // its pattern.
    shape: vec4<f32>,
    // The heartbeat's depth and beats a second.
    moves: vec4<f32>,
    // Where it crawls out from (rest pose, m); w: the farthest it reaches.
    origin: vec4<f32>,
};

@group(3) @binding(0) var<uniform> skin: Skin;

struct SkinOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) rest: vec3<f32>,
    // How far it has come and how far it has crumbled, 0 to 1, and the
    // bearer's own seed.
    @location(3) @interpolate(flat) state: vec3<f32>,
};

const TAU: f32 = 6.2831853;
const CRUST: f32 = 0.0;
const VEINS: f32 = 1.0;
const PLAIN: f32 = 2.0;

@if(MORPH_TARGETS)
fn morph_vertex(vertex_in: UncompressedVertex, instance_index: u32) -> UncompressedVertex {
    var vertex = vertex_in;
    let first_vertex = mesh[instance_index].first_vertex_index;
    let vertex_index = vertex.index - first_vertex;
    let morph_descriptor_index = mesh[instance_index].morph_descriptor_index;
    let weight_count = morph::layer_count(morph_descriptor_index);
    for (var i: u32 = 0u; i < weight_count; i++) {
        let weight = morph::weight_at(i, morph_descriptor_index);
        if weight == 0.0 {
            continue;
        }
        vertex.position += weight * morph::morph_position(vertex_index, i, morph_descriptor_index);
        @if(VERTEX_NORMALS)
        vertex.normal += weight * morph::morph_normal(vertex_index, i, morph_descriptor_index);
    }
    return vertex;
}

@vertex
fn vertex(vertex_no_morph: Vertex) -> SkinOut {
    let instance = vertex_no_morph.instance_index;
    let unmorphed = decompress_vertex(vertex_no_morph, instance);
@if(MORPH_TARGETS)
    var vertex = morph_vertex(unmorphed, instance);
@else
    var vertex = unmorphed;

@if(SKINNED)
    let world_from_local = skinning::skin_model(vertex.joint_indices, vertex.joint_weights, instance);
@else
    let world_from_local = mesh_functions::get_world_from_local(instance);

@if(SKINNED)
    let normal = skinning::skin_normals(world_from_local, vertex.normal);
@else
    let normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, instance);

    let tag = mesh_functions::get_tag(instance);
    let come = f32(tag & 255u) / 255.0;
    let gone = f32((tag >> 8u) & 255u) / 255.0;
    let seed = f32((tag >> 16u) & 255u);
    // Off the skin, and lifting further as it crumbles away.
    let lift = skin.shape.z + gone * 0.012;
    let world = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0)).xyz
        + normalize(normal) * lift;
    var out: SkinOut;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = normal;
    out.rest = vertex.position;
    out.state = vec3<f32>(come, gone, seed);
    return out;
}

fn hash(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

// Smooth noise, 0 to 1.
fn noise(p: vec3<f32>) -> f32 {
    let cell = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let low = mix(
        mix(hash(cell), hash(cell + vec3(1.0, 0.0, 0.0)), u.x),
        mix(hash(cell + vec3(0.0, 1.0, 0.0)), hash(cell + vec3(1.0, 1.0, 0.0)), u.x),
        u.y,
    );
    let high = mix(
        mix(hash(cell + vec3(0.0, 0.0, 1.0)), hash(cell + vec3(1.0, 0.0, 1.0)), u.x),
        mix(hash(cell + vec3(0.0, 1.0, 1.0)), hash(cell + vec3(1.0, 1.0, 1.0)), u.x),
        u.y,
    );
    return mix(low, high, u.z);
}

fn fbm(p: vec3<f32>) -> f32 {
    return noise(p) * 0.5 + noise(p * 2.03 + vec3(1.7)) * 0.3 + noise(p * 4.01 + vec3(3.1)) * 0.2;
}

// Cells in space: the distance to the nearest cell's point and the next
// nearest, and the nearest cell's own number, 0 to 1.
fn cells(p: vec3<f32>) -> vec3<f32> {
    let cell = floor(p);
    let f = fract(p);
    var first = 8.0;
    var second = 8.0;
    var id = 0.0;
    for (var z = -1; z <= 1; z++) {
        for (var y = -1; y <= 1; y++) {
            for (var x = -1; x <= 1; x++) {
                let o = vec3<f32>(f32(x), f32(y), f32(z));
                let c = cell + o;
                let point = vec3<f32>(hash(c), hash(c + vec3(17.3)), hash(c + vec3(41.9))) * 0.8 + 0.1;
                let d = length(o + point - f);
                if d < first {
                    second = first;
                    first = d;
                    id = hash(c + vec3(7.7, 3.1, 5.3));
                } else if d < second {
                    second = d;
                }
            }
        }
    }
    return vec3<f32>(first, second, id);
}

// A ridge where the noise crosses its middle: 1 on it, falling to 0.
fn ridge(n: f32) -> f32 {
    return 1.0 - abs(n * 2.0 - 1.0);
}

// A heartbeat, 0 to 1: a hard beat and a softer one after it.
fn beat(x: f32) -> f32 {
    let f = fract(x);
    return exp(-pow(f * 9.0, 2.0)) + 0.55 * exp(-pow((f - 0.22) * 11.0, 2.0));
}

@fragment
fn fragment(in: SkinOut) -> @location(0) vec4<f32> {
    let t = globals.time;
    let come = in.state.x;
    let gone = in.state.y;
    let seed = in.state.z;
    let p = in.rest;
    let q = p * skin.shape.y + vec3<f32>(seed * 3.7, seed * 1.3, seed * 2.1);
    let cover = skin.shape.x;
    let pattern = skin.shape.w;

    // How far out from where it began this point is (0 there, about 1 at
    // the far end of the body), a little torn.
    let torn = (fbm(p * 6.0 + vec3<f32>(seed)) - 0.5) * 0.22;
    let out_by = distance(p, skin.origin.xyz) / skin.origin.w + torn;
    let front = come * 1.25;
    let grown = smoothstep(front, front - 0.07, out_by);
    let at_front = smoothstep(0.09, 0.0, abs(out_by - front)) * (1.0 - step(0.999, come));

    // The pattern: how solid (0 to 1), how high it stands (for its bumps),
    // its wet edge, how light the piece is, and which piece it is (pieces
    // go in that order).
    var solid = 0.0;
    var height = 0.0;
    var wet = 0.0;
    var light = 0.5;
    var piece = 0.5;
    if abs(pattern - CRUST) < 0.5 {
        let c = cells(q);
        let seam = c.y - c.x;
        let width = 0.035 + 0.03 * noise(q * 2.3);
        let crack = smoothstep(width, width * 0.2, seam);
        // Wet in places, dry and dark in others, the wet slowly moving.
        let seep = smoothstep(0.3, 0.75, noise(q * 0.9 + vec3<f32>(0.0, t * 0.15, 0.0)));
        // Which plates there are: all at a cover of 1, fewer below.
        let spot = mix(fbm(p * 2.6 + vec3<f32>(seed)), c.z, 0.45);
        let kept = smoothstep(1.0 - cover - 0.04, 1.0 - cover + 0.04, spot);
        solid = kept * (1.0 - crack * 0.35);
        height = kept * (smoothstep(0.0, 0.3, seam) * 0.8 + c.z * 0.2);
        wet = crack * kept * (0.25 + 0.75 * seep);
        light = 0.35 + 0.65 * c.z;
        piece = c.z;
    } else if abs(pattern - VEINS) < 0.5 {
        let big = ridge(noise(q));
        let small = ridge(noise(q * 2.3 + vec3(7.1)));
        let vein = max(smoothstep(0.86, 0.97, big), smoothstep(0.9, 0.98, small) * 0.75);
        let core = smoothstep(0.95, 0.995, big);
        // Where it marks: patches of hardened skin the veins run through.
        let spot = fbm(p * 2.2 + vec3<f32>(seed * 0.7));
        let marked = smoothstep(1.0 - cover - 0.08, 1.0 - cover + 0.08, spot);
        let stain = marked * (0.45 + 0.35 * fbm(q * 0.6));
        let reach = smoothstep(1.0 - cover - 0.25, 1.0 - cover, spot);
        solid = max(vein * reach, stain);
        height = vein * reach + stain * 0.25;
        wet = (core + vein * 0.12) * reach;
        light = 0.4 + 0.6 * noise(q * 0.5);
        piece = noise(q * 0.35 + vec3(3.3));
    } else {
        let grain = noise(q);
        solid = cover * (0.82 + 0.18 * grain);
        height = grain * 0.2;
        light = 0.75 + 0.25 * grain;
        piece = noise(q * 0.5);
    }

    // Bumps from how it stands (up to a centimetre), measured on the
    // screen.
    let normal = normalize(in.normal);
    let dx = dpdx(in.world);
    let dy = dpdy(in.world);
    let hx = dpdx(height);
    let hy = dpdy(height);
    let r1 = cross(dy, normal);
    let r2 = cross(normal, dx);
    let det = dot(dx, r1);
    let bumped = normalize(normal * abs(det) - sign(det) * (hx * r1 + hy * r2) * 0.01);
    let n = select(normal, bumped, abs(det) > 1e-12);

    // The sun, a sky of its own, and the gloss.
    var sun = normalize(vec3<f32>(0.35, 0.85, 0.4));
    if lights.n_directional_lights > 0u {
        sun = normalize(lights.directional_lights[0].direction_to_light);
    }
    let eye = normalize(view.world_position - in.world);
    let gloss = skin.deep.w;
    let lit = max(dot(n, sun), 0.0);
    let half_way = normalize(sun + eye);
    let towards = max(dot(n, half_way), 0.0);
    // A sharp highlight and a broad sheen, as on lacquer or wet metal.
    let shine = (pow(towards, mix(12.0, 110.0, gloss)) * 2.2 + pow(towards, 10.0) * 0.35) * gloss;
    let facing = max(dot(n, eye), 0.0);
    let rim = pow(1.0 - facing, 4.0);
    let up = reflect(-eye, n).y;
    let sky = mix(vec3<f32>(0.03, 0.025, 0.03), vec3<f32>(0.5, 0.55, 0.65), smoothstep(-0.3, 0.7, up));
    let albedo = mix(skin.deep.rgb, skin.color.rgb, light);
    // Metal takes its colour into what it reflects.
    let tint = mix(vec3<f32>(1.0), skin.color.rgb * 2.5 + vec3<f32>(0.15), 0.5 * gloss);
    let surface = albedo * (0.3 + 0.7 * lit) + tint * (shine + sky * rim * gloss * 0.7);

    // Its beat runs out from where it began.
    let beating = beat(t * skin.moves.y - out_by * 1.4 + seed * 0.37);
    let pulse = 1.0 - skin.moves.x + skin.moves.x * beating;

    // It crumbles piece by piece, each breaking with a bright edge.
    let goes_at = piece * 0.85 + 0.05;
    let left = 1.0 - step(goes_at, gone);
    let breaking = smoothstep(0.08, 0.0, abs(goes_at - gone)) * step(0.001, gone);
    let fading = 1.0 - smoothstep(0.85, 1.0, gone);

    let a = clamp(solid * skin.color.w * grown * left * fading, 0.0, 1.0);
    let glow = skin.edge.rgb * skin.edge.w
        * (wet * pulse * grown + at_front * 1.8 * solid + breaking * 1.4 * solid) * left * fading;
    return vec4<f32>(surface * a + glow * max(a, 0.35), a);
}

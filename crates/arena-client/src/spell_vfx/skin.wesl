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
// each is. Premultiplied: what it covers it hides, its glow adds.
//
// Each pattern is a height over the skin (metres) with its exact slope,
// worked out with it (no screen derivatives, so it is as sharp at every
// pixel and the same on WebGPU and WebGL2): the crust's plates stand up
// with rounded, bevelled edges, a forged rim line inset along them and
// growth ripples on their faces, pitted and grained, between cracks of
// many widths with a wet crimson thread deep in them; the veins stand up
// as rounded cords. The slope bends the normal, and the sun and a sky of
// its own light it as lacquer over dark metal: a tight clear-coat glint, a
// broader tinted sheen, a Fresnel rim, crevices darkened by how low they
// lie. Everything is numbers, no texture.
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
    // The heartbeat's depth and beats a second; z: 1 on hair; w: the pale
    // dust in its cracks and on it.
    moves: vec4<f32>,
    // Where it crawls out from (rest pose, m); w: the farthest it reaches.
    origin: vec4<f32>,
    // The heart of what glows, where it is hottest (slag, a burn); w: how
    // much of its heat a burn keeps.
    hot: vec4<f32>,
    // A wound's limb: its middle in the rest pose; w: how thick it is (m).
    limb: vec4<f32>,
    // Its length and width (m), its tilt (radians), how far it runs (m).
    cut: vec4<f32>,
    // How many cuts, how far apart (m), and its turn round the limb; w: how
    // many stitches hold a wound shut, or what a burn was stamped with.
    cuts: vec4<f32>,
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
    // Where the rest pose's axes point in the world here (its bones'
    // turn), to carry the pattern's slope onto the drawn body.
    @location(4) axis_x: vec3<f32>,
    @location(5) axis_y: vec3<f32>,
    @location(6) axis_z: vec3<f32>,
    // Where the bearer was struck last (rest pose, m), and how much of that
    // blow still glows, 0 to 1.
    @location(7) @interpolate(flat) blow: vec4<f32>,
    // Slag's slow, smooth parts, worked out at the vertices: they stand
    // closer together than these change, and a body far off has more pixels
    // shaded than it shows. How its plates bend, and w: the drifting fire.
    @location(8) slow: vec4<f32>,
    // How far out from where it began this is, a little torn.
    @location(9) out_by: f32,
};

const TAU: f32 = 6.2831853;
const CRUST: f32 = 0.0;
const VEINS: f32 = 1.0;
const PLAIN: f32 = 2.0;
const SLAG: f32 = 3.0;
const WOUND: f32 = 4.0;
const BURN: f32 = 5.0;
const SHELL: f32 = 6.0;
const RUNS: f32 = 7.0;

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
    var world = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0)).xyz
        + normalize(normal) * lift;
    // Hair is loose sheets seen from both sides: off it towards the eye.
    if skin.moves.z > 0.5 {
        let bare = world - normalize(normal) * lift;
        world = bare + normalize(view.world_position - bare) * lift;
    }
    var out: SkinOut;
    out.clip = view.clip_from_world * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = normal;
    out.rest = vertex.position;
    out.state = vec3<f32>(come, gone, seed);
    // Four bits of which way the blow came from, four of its glow (`skin.rs`).
    let way = f32((tag >> 24u) & 15u) / 16.0 * TAU;
    out.blow = vec4<f32>(sin(way) * 0.22, 1.2, cos(way) * 0.16, f32(tag >> 28u) / 15.0);
    out.axis_x = world_from_local[0].xyz;
    out.axis_y = world_from_local[1].xyz;
    out.axis_z = world_from_local[2].xyz;
    out.slow = vec4<f32>(0.0);
    out.out_by = 0.0;
    if abs(skin.shape.w - SLAG) < 0.5 {
        let p = vertex.position;
        let q = p * skin.shape.y + vec3<f32>(seed * 3.7, seed * 1.3, seed * 2.1);
        // Hair has no plates to bend.
        var bend = vec3<f32>(0.0);
        if skin.moves.z < 0.5 {
            bend = noised(q * 0.8 + vec3(3.1)).yzw * 0.4;
        }
        let drift = fbm(p * 5.2 + vec3<f32>(seed, -globals.time * 0.55, globals.time * 0.12));
        out.slow = vec4<f32>(bend, drift);
        out.out_by = reach(p, seed);
    }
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

// The same noise with its slope: x the value (0 to 1), yzw its gradient.
fn noised(p: vec3<f32>) -> vec4<f32> {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let du = 6.0 * f * (1.0 - f);
    let a = hash(i);
    let b = hash(i + vec3(1.0, 0.0, 0.0));
    let c = hash(i + vec3(0.0, 1.0, 0.0));
    let d = hash(i + vec3(1.0, 1.0, 0.0));
    let e = hash(i + vec3(0.0, 0.0, 1.0));
    let g = hash(i + vec3(1.0, 0.0, 1.0));
    let h = hash(i + vec3(0.0, 1.0, 1.0));
    let k = hash(i + vec3(1.0, 1.0, 1.0));
    let k1 = b - a;
    let k2 = c - a;
    let k3 = e - a;
    let k4 = a - b - c + d;
    let k5 = a - c - e + h;
    let k6 = a - b - e + g;
    let k7 = -a + b + c - d + e - g - h + k;
    let v = a + k1 * u.x + k2 * u.y + k3 * u.z + k4 * u.x * u.y + k5 * u.y * u.z
        + k6 * u.z * u.x + k7 * u.x * u.y * u.z;
    let slope = du * vec3<f32>(
        k1 + k4 * u.y + k6 * u.z + k7 * u.y * u.z,
        k2 + k5 * u.z + k4 * u.x + k7 * u.z * u.x,
        k3 + k6 * u.x + k5 * u.y + k7 * u.x * u.y,
    );
    return vec4<f32>(v, slope);
}

fn fbm(p: vec3<f32>) -> f32 {
    return noise(p) * 0.5 + noise(p * 2.03 + vec3(1.7)) * 0.3 + noise(p * 4.01 + vec3(3.1)) * 0.2;
}

// A cell's point, inside it.
fn point_of(cell: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(hash(cell), hash(cell + vec3(17.3)), hash(cell + vec3(41.9))) * 0.8 + 0.1;
}

// The plate a point lies on: cells in space, with the true distance to
// the plate's edge.
struct Plate {
    // How far in from its edge (cells).
    inset: f32,
    // Which way is in, away from the nearest edge (the inset's slope).
    inward: vec3<f32>,
    // From here to the plate's own point (cells).
    centre: vec3<f32>,
    // The plate's number and its nearest edge's, 0 to 1.
    id: f32,
    seam: f32,
};

// The least the point of the cell `o` away can lie from `f`, squared: a
// cell's point keeps to the middle of it (`point_of`).
fn least(o: vec3<f32>, f: vec3<f32>) -> f32 {
    let gap = max(max(o + 0.1 - f, f - o - 0.9), vec3<f32>(0.0));
    return dot(gap, gap);
}

// 0, 1, 2 as the cell itself and the ones either side of it: the nearest
// first, so most of the others are passed over.
fn beside(i: i32) -> f32 {
    return select(f32(i), -1.0, i == 2);
}

// A cell whose point cannot matter is passed over without working it out:
// the plate is the same as if every one were.
fn plate(q: vec3<f32>) -> Plate {
    let cell = floor(q);
    let f = fract(q);
    var home = vec3<f32>(0.0);
    var mine = point_of(cell) - f;
    var nearest = dot(mine, mine);
    for (var i = 1; i < 27; i++) {
        let o = vec3<f32>(beside(i % 3), beside((i / 3) % 3), beside(i / 9));
        if least(o, f) >= nearest {
            continue;
        }
        let r = o + point_of(cell + o) - f;
        let d = dot(r, r);
        if d < nearest {
            nearest = d;
            mine = r;
            home = o;
        }
    }
    // The edge: halfway to each neighbour's point, across the line to it.
    // One `r` away lies at least (|r| - |mine|) / 2 off.
    let own = sqrt(nearest);
    var inset = 8.0;
    var inward = vec3<f32>(0.0, 1.0, 0.0);
    var across_to = home;
    for (var i = 1; i < 27; i++) {
        let o = home + vec3<f32>(beside(i % 3), beside((i / 3) % 3), beside(i / 9));
        let far = 2.0 * inset + own;
        if least(o, f) >= far * far {
            continue;
        }
        let r = o + point_of(cell + o) - f;
        let across = r - mine;
        if dot(across, across) > 1e-5 {
            let towards = normalize(across);
            let d = dot(0.5 * (mine + r), towards);
            if d < inset {
                inset = d;
                inward = -towards;
                across_to = o;
            }
        }
    }
    // The same for the plates on both sides of it.
    let seam = hash(cell * 2.0 + home + across_to + vec3(5.3, 1.7, 9.1));
    var out: Plate;
    out.inset = inset;
    out.inward = inward;
    out.centre = mine;
    out.id = hash(cell + home + vec3(7.7, 3.1, 5.3));
    out.seam = seam;
    return out;
}

// A ridge where the noise crosses its middle: 1 on it, falling to 0.
fn ridge(n: f32) -> f32 {
    return 1.0 - abs(n * 2.0 - 1.0);
}

// A smoothstep's slope.
fn smoothstep_slope(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return 6.0 * t * (1.0 - t) / (e1 - e0);
}

// A heartbeat, 0 to 1: a hard beat and a softer one after it.
fn beat(x: f32) -> f32 {
    let f = fract(x);
    let hard = f * 9.0;
    let soft = (f - 0.22) * 11.0;
    return exp(-hard * hard) + 0.55 * exp(-soft * soft);
}

// How much of a detail `per_m` waves a metre still shows when a pixel
// spans `pixel` metres: none once it is finer than a few pixels.
fn shows(per_m: f32, pixel: f32) -> f32 {
    return 1.0 - smoothstep(0.3, 0.75, per_m * pixel);
}

// The GGX highlight of a surface `rough`, for the cosines given.
fn ggx(towards: f32, rough: f32) -> f32 {
    let a2 = rough * rough * rough * rough;
    let d = towards * towards * (a2 - 1.0) + 1.0;
    return a2 / (3.14159265 * d * d);
}

// Slag: the skin burnt to black, matt, broken rock, cracked open over fire.
// Its cracks are of every width; the fire in them drifts upward through the
// body, so each opens, whitens and dulls in its own time, and where it runs
// hot the rock beside it glows through. A burning front climbs from where it
// began (the feet), a white line over flesh turning black. A blow opens the
// cracks round where it fell. It ends cooling from the feet up, and then the
// dead crust breaks off, piece by piece, no longer lit.
fn slag(in: SkinOut, pixel: f32, out_by: f32) -> vec4<f32> {
    let t = globals.time;
    let come = in.state.x;
    let gone = in.state.y;
    let p = in.rest;
    let scale = skin.shape.y;
    let q = p * scale + vec3<f32>(in.state.z * 3.7, in.state.z * 1.3, in.state.z * 2.1);

    // Plates: torn, long ones, their edges bitten by a finer grain.
    let bend = in.slow.xyz;
    // What is finer than a pixel is not worked out: the game's camera is too
    // far off for the bite of the edges, the hairlines and the grain.
    let bite_shows = shows(scale * 3.3, pixel * 1.6);
    var bite = vec4<f32>(0.5, 0.0, 0.0, 0.0);
    if bite_shows > 0.0 {
        bite = mix(bite, noised(q * 3.3 + vec3(1.9)), bite_shows);
    }
    let c = plate(q + bend * 1.5 + (bite.x - 0.5) * 0.22);
    // Hairline cracks across the plates.
    let hair_shows = shows(scale * 5.0, pixel);
    var hair_d = 1.0;
    if hair_shows > 0.0 {
        hair_d = mix(1.0, abs(noise(q * 1.9 + vec3<f32>(c.id * 13.0)) * 2.0 - 1.0), hair_shows);
    }
    let rough_shows = shows(scale * 6.1, pixel);
    var rough = vec4<f32>(0.5, 0.0, 0.0, 0.0);
    if rough_shows > 0.0 {
        rough = mix(rough, noised(q * 6.1 + vec3(2.7)), rough_shows);
    }

    // The fire under it: drifting up, breathing out from where it began,
    // and flaring where a blow fell.
    let drift = in.slow.w;
    let breath = 1.0 - skin.moves.x + skin.moves.x * (0.5 + 0.5 * sin(TAU * (t * skin.moves.y - out_by * 0.9) + c.seam * 4.0));
    let away = distance(p * vec3<f32>(1.0, 0.8, 1.0), in.blow.xyz * vec3<f32>(1.0, 0.8, 1.0));
    let struck = in.blow.w * (0.25 + 1.1 * exp(-away * away / 0.09));
    // `come` counts on for as long again once the front has passed.
    let running = come * 2.5 - out_by;
    let fresh = exp(-max(running, 0.0) / 0.16) * (1.0 - step(0.999, come));
    // It cools from the feet up over the first half of its end.
    let height = clamp(p.y / 1.85, 0.0, 1.0);
    let cold = smoothstep(-0.12, 0.06, gone * 2.3 - height - 0.12 + (drift - 0.5) * 0.3);
    var fire = smoothstep(0.34, 0.7, drift) * breath;
    fire = clamp(fire + fresh * 0.75 + struck, 0.0, 1.35) * (1.0 - cold);

    // How wide each crack stands open: most fine, a few gaping.
    let seam = c.seam * c.seam;
    let width = (0.012 + 0.055 * seam) * (0.55 + 0.75 * min(fire, 1.3)) + pixel * scale * 0.35;
    let core = 1.0 - smoothstep(width * 0.35, width, c.inset);
    let glow_by = c.inset / (0.045 + 0.085 * fire * (0.35 + seam));
    let halo = exp(-glow_by * glow_by) * (0.35 + 0.65 * smoothstep(0.35, 0.6, noise(q * 1.7 + vec3(c.seam * 9.0))));
    let hairs = (1.0 - smoothstep(0.0, 0.05 + pixel * scale * 1.5, hair_d))
        * smoothstep(0.45, 0.8, fire) * smoothstep(0.45, 0.62, c.id);
    // Some thin plates glow through their middles, spotted like a coal.
    let coal = smoothstep(0.72, 0.95, fract(c.id * 5.7)) * smoothstep(0.4, 0.75, rough.x) * smoothstep(0.35, 0.9, fire);

    // The rock: plates stand up out of the cracks, rounded and pitted.
    let rise = clamp((c.inset - width) / 0.13, 0.0, 1.0);
    let into = c.inward * scale;
    var slope = into * 0.009 * 2.0 * (1.0 - rise) / 0.13 * step(width, c.inset);
    slope += (vec3<f32>(hash(vec3(c.id * 91.0)), hash(vec3(c.id * 53.0 + 1.0)), hash(vec3(c.id * 17.0 + 2.0))) - 0.5) * 0.7;
    slope += bite.yzw * scale * 3.3 * 0.0035;
    slope += rough.yzw * scale * 6.1 * 0.0016;
    let normal = normalize(in.normal);
    let stretch = max(dot(in.axis_x, in.axis_x), 1e-6);
    let tilt = (in.axis_x * slope.x + in.axis_y * slope.y + in.axis_z * slope.z) / stretch;
    let n = normalize(normal - (tilt - normal * dot(normal, tilt)));
    var sun = normalize(vec3<f32>(0.35, 0.85, 0.4));
    if lights.n_directional_lights > 0u {
        sun = normalize(lights.directional_lights[0].direction_to_light);
    }
    let eye = normalize(view.world_position - in.world);
    let lit = max(dot(n, sun), 0.0);
    let towards = max(dot(n, normalize(sun + eye)), 0.0);
    let open = mix(0.1, 1.0, rise);
    // Char, ash caught on what faces up, a dull glint where it is glassy.
    let ash = smoothstep(0.35, 0.95, n.y) * smoothstep(0.45, 0.75, bite.x) * 0.5 + cold * 0.35 * smoothstep(0.3, 0.7, rough.x);
    let albedo = mix(mix(skin.deep.rgb, skin.color.rgb, 0.25 + 0.75 * c.id * rough.x), vec3<f32>(0.16, 0.15, 0.15), ash);
    let glint = ggx(towards, 0.42) * 0.045 * skin.deep.w * lit * smoothstep(0.4, 0.8, c.id);
    // Where the eye grazes it the fire behind lights its edge, in places.
    let graze = pow(saturate(1.0 - max(dot(normal, eye), 0.0)), 3.0) * smoothstep(0.4, 0.7, drift);
    let rock = albedo * open * (0.3 + 0.12 * n.y + 0.85 * lit) + vec3<f32>(glint) * open;

    // The front: a torn white line, its red glow ahead of it on the skin.
    let climbing = 1.0 - step(0.999, come);
    let line = exp(-pow(running / 0.022, 2.0)) * climbing;
    let ahead = exp(-pow(min(running, 0.0) / 0.07, 2.0)) * climbing * step(0.001, come) * (1.0 - smoothstep(-0.01, 0.015, running));
    let grown = smoothstep(-0.01, 0.015, running);

    // The dead crust breaks off from the feet up, whole pieces at once.
    let goes_at = 0.42 + 0.3 * height + 0.24 * c.id;
    let left = 1.0 - step(goes_at, gone);
    // The face keeps its own look under soot: only its edges burn.
    let face = 1.0 - smoothstep(0.75, 1.25, length((p - vec3<f32>(0.0, 1.645, 0.13)) / vec3<f32>(0.085, 0.105, 0.12)));
    let hides = mix(1.0, 0.45 + 0.2 * (1.0 - rise), face);

    let e = skin.edge.rgb * skin.edge.w;
    let h = skin.hot.rgb * skin.edge.w;
    let heat = clamp(fire, 0.0, 1.3);
    var glow = e * halo * heat * 0.5 + mix(e * 0.35, h * 1.5, smoothstep(0.35, 1.1, heat)) * core * (0.08 * (1.0 - cold) + heat)
        + e * hairs * 0.6 + e * coal * 0.45 + e * graze * 0.35 * (1.0 - cold);
    glow *= grown * left * mix(1.0, 0.55, face);
    let still = step(0.001, come) * (1.0 - smoothstep(0.0, 0.1, gone));
    glow += (h * 1.8 * line + e * 0.22 * ahead) * still;
    // The skin just ahead of it is singed dark, not lit pale.
    let a = clamp(max(skin.color.w * grown * left * hides, ahead * 0.7 * still), 0.0, 1.0);
    return vec4<f32>(rock * a + glow, a);
}

// Hair under slag: singed to dull black strands that the same front lights
// and the same cooling puts out. A few of them, and the edges of its locks,
// still smoulder; the rest only shows the fire behind it at its rim.
//
// The strands are drawn from numbers too: over the skull they run back from
// the brow, like the meridians of a globe, and below it they hang.
fn singed(in: SkinOut, pixel: f32) -> vec4<f32> {
    let come = in.state.x;
    let gone = in.state.y;
    let p = in.rest;
    let height = clamp(p.y / 1.85, 0.0, 1.0);
    let from_skull = p - vec3<f32>(0.0, 1.7, -0.02);
    let brow = vec3<f32>(0.0, 0.5, 0.866);
    let along = dot(from_skull, brow);
    let off = from_skull - brow * along;
    let over = off / max(length(off), 1e-3) + brow * along * 0.45;
    let down = vec3<f32>(p.x * 9.0, p.y * 0.4, p.z * 9.0);
    let hangs = 1.0 - smoothstep(1.56, 1.66, p.y);
    let seed = vec3<f32>(in.state.z * 1.7);
    let lock = mix(noise(over * 7.0 + seed), noise(down * 7.0 + seed), hangs);
    let fine_shows = shows(260.0, pixel);
    var strand = 0.5;
    if fine_shows > 0.0 {
        strand = mix(0.5, mix(noise(over * 27.0 + seed), noise(down * 27.0 + seed), hangs), fine_shows);
    }

    let running = come * 2.5 - in.out_by;
    let climbing = 1.0 - step(0.999, come);
    let fresh = exp(-max(running, 0.0) / 0.2) * climbing;
    let cold = smoothstep(-0.12, 0.06, gone * 2.3 - height - 0.12 + (in.slow.w - 0.5) * 0.3);
    let fire = clamp(smoothstep(0.3, 0.7, in.slow.w) * 0.8 + 0.2 + fresh * 0.8 + in.blow.w * 0.35, 0.0, 1.35) * (1.0 - cold);

    let eye = normalize(view.world_position - in.world);
    var n = normalize(in.normal);
    n = select(n, -n, dot(n, eye) < 0.0);
    var sun = normalize(vec3<f32>(0.35, 0.85, 0.4));
    if lights.n_directional_lights > 0u {
        sun = normalize(lights.directional_lights[0].direction_to_light);
    }
    let lit = max(dot(n, sun), 0.0);
    // Ash greys the raised strands.
    let ash = smoothstep(0.55, 0.85, strand) * (0.35 + 0.4 * cold) * smoothstep(0.0, 0.8, n.y + 0.3);
    let albedo = mix(mix(skin.deep.rgb, skin.color.rgb, strand), vec3<f32>(0.11, 0.1, 0.1), ash);
    let char_lit = albedo * (0.35 + 0.65 * smoothstep(0.2, 0.6, strand)) * (0.3 + 0.12 * n.y + 0.85 * lit);

    let e = skin.edge.rgb * skin.edge.w;
    let h = skin.hot.rgb * skin.edge.w;
    // The strands that still burn, and where one lock ends on the next.
    let burning = smoothstep(0.6, 0.74, lock * 0.5 + strand * 0.5) * smoothstep(0.3, 0.8, fire);
    let seam = exp(-pow((lock - 0.46) / 0.035, 2.0)) * smoothstep(0.35, 0.65, strand);
    let graze = pow(saturate(1.0 - dot(n, eye)), 3.0) * (0.4 + 0.6 * strand);
    var glow = mix(e * 0.6, h * 0.9, smoothstep(0.5, 1.2, fire)) * burning
        + e * seam * fire * 0.4 + e * graze * fire * 0.45
        + e * fresh * smoothstep(0.4, 0.7, strand) * 0.9;

    let grown = smoothstep(-0.01, 0.015, running);
    let left = 1.0 - step(0.42 + 0.3 * height + 0.24 * lock, gone);
    glow *= grown * left;
    let line = exp(-pow(running / 0.022, 2.0)) * climbing * step(0.001, come);
    glow += h * 1.6 * line * (1.0 - smoothstep(0.0, 0.1, gone));
    let a = clamp(skin.color.w * grown * left, 0.0, 1.0);
    return vec4<f32>(char_lit * a + glow, a);
}

// A wound: cuts in the body itself, on the side it was struck from. The
// limb is taken for a cylinder about its middle and laid flat: `u` metres
// round it (to the right as one faces the wound), `v` metres up. Each cut
// opens from one end to the other, ragged, dark in its depth between wet
// raised lips; blood is smeared and flecked about it and runs down from its
// lower lip. As wide as long, it is a burn: char with a glowing heart.
fn wound(in: SkinOut, pixel: f32) -> vec4<f32> {
    let come = in.state.x;
    let gone = in.state.y;
    let seed = in.state.z;
    let from_axis = in.rest - skin.limb.xyz;
    let thick = skin.limb.w;
    let way = atan2(in.blow.x / 0.22, in.blow.z / 0.16) + skin.cuts.z;
    let round = atan2(from_axis.x, from_axis.z);
    let turned = round - way;
    let u = (turned - TAU * floor(turned / TAU + 0.5)) * thick;
    let v = from_axis.y;
    let long = skin.cut.x;
    let reach = 0.5 * long + skin.cuts.x * skin.cuts.y + 0.12;
    // Not on the next limb, nor far from the cut.
    if length(from_axis.xz) > thick * 2.4 + 0.06 || abs(u) > reach || v > reach || v < -reach - skin.cut.w {
        return vec4<f32>(0.0);
    }
    let ca = cos(skin.cut.z);
    let sa = sin(skin.cut.z);
    let at = vec3<f32>(u, v, seed * 0.37);
    let coarse = noise(at * 26.0) - 0.5;
    let fine = noise(at * 90.0) - 0.5;
    let count = i32(skin.cuts.x + 0.5);
    let flesh = skin.cut.y;
    let soft = pixel * 1.2;
    // It closes from its lips in as it goes.
    let shut = 1.0 - smoothstep(0.0, 1.0, gone);

    var inside = 0.0;
    var lip = 0.0;
    var near = 1.0;
    var deep_in = 0.0;
    var side = 0.0;
    var run = 0.0;
    var bead = 0.0;
    var sewing = 0.0;
    for (var i = 0; i < count; i++) {
        let n = f32(i);
        let off = (n - 0.5 * (skin.cuts.x - 1.0)) * skin.cuts.y;
        // One tooth after another, the first fifth of the way in all.
        let opened = clamp((come * 5.0 - n * 0.3) / max(1.0 - 0.3 * (skin.cuts.x - 1.0) * 0.5, 0.3), 0.0, 1.0);
        let shift = (hash(vec3<f32>(n, seed, 3.0)) - 0.5) * 0.25 * long * step(1.5, skin.cuts.x);
        let along = (u * ca + v * sa - shift) / (0.5 * long);
        let across = -u * sa + v * ca - off + coarse * flesh * 0.5;
        let live = 1.0 - smoothstep(-1.15 + 2.3 * opened, -1.0 + 2.3 * opened, along);
        let swell = 0.65 + 0.7 * noise(vec3<f32>(along * long * 16.0, n * 5.0, seed));
        let taper = pow(max(1.0 - along * along, 0.0), 0.65);
        let half_width = 0.5 * flesh * taper * swell * live * shut * (1.0 + fine * 0.5);
        let past = abs(across) - half_width;
        let there = smoothstep(0.0005, 0.003, half_width);
        let in_it = (1.0 - smoothstep(-soft, soft, past)) * there;
        let by = past / max(0.22 * flesh, 0.005);
        let on_lip = exp(-by * by) * there;
        if on_lip > lip {
            side = sign(across);
        }
        inside = max(inside, in_it);
        deep_in = max(deep_in, -past * there);
        lip = max(lip, on_lip);
        near = min(near, max(past, 0.0) + (1.0 - there) * 0.2);

        // Thread across it, each stitch its own length and lean.
        if skin.cuts.w > 0.5 {
            let place = (along * 0.5 + 0.5) * skin.cuts.w;
            let which = floor(place);
            let own = hash(vec3<f32>(which, n + 5.0, seed));
            let arm = (1.1 + 0.9 * own) * flesh + 0.012;
            let beside = (place - which - 0.5 - (own - 0.5) * 0.3) / skin.cuts.w * long + across * (own - 0.5) * 0.9;
            let sewn = step(abs(along), 0.98) * smoothstep(-0.9, -0.8, 2.0 * opened - 1.0 - along) * shut;
            let thread = (1.0 - smoothstep(0.006 - soft, 0.006 + soft, abs(beside) + 0.002 * abs(across) / arm))
                * (1.0 - smoothstep(arm - 0.004, arm + 0.002, abs(across))) * sewn;
            sewing = max(sewing, thread);
        }

        // Down from it, in threads of their own length and time.
        if skin.cut.w > 0.0 {
            let cell = u * 52.0 + n * 7.0;
            let column = floor(cell);
            let own = hash(vec3<f32>(column, n + 1.0, seed));
            let middle = (column + 0.3 + 0.4 * hash(vec3<f32>(column, seed, 9.0)) - n * 7.0) / 52.0;
            // Where on the cut this thread starts: over it, or at its low end.
            let steep = step(abs(ca), 0.3);
            let start = clamp(mix((middle + off * sa) / select(ca, 0.3, abs(ca) < 0.3), -0.42 * long * sign(sa), steep), -0.45 * long, 0.45 * long);
            let top = start * sa + off * ca;
            let over = abs(start * ca - off * sa - middle);
            let falls = skin.cut.w * (0.25 + 0.75 * own * own) * smoothstep(0.1, 1.0, come);
            let below = top - v;
            let bent = (noise(vec3<f32>(v * 24.0, column, seed)) - 0.5) * 0.007;
            let wide = (0.003 + 0.004 * own) * (1.0 - 0.45 * below / max(falls, 0.01));
            let drop = exp(-pow((below - falls) / 0.008, 2.0)) * 0.002;
            let thread = (1.0 - smoothstep(wide + drop - soft, wide + drop + soft, abs(u - middle + bent)))
                * step(0.0, below) * (1.0 - smoothstep(falls - 0.002, falls + 0.006, below))
                * step(0.35, own) * (1.0 - smoothstep(0.01, 0.03, over)) * step(0.15, come);
            run = max(run, thread);
            bead = max(bead, thread * drop * 400.0);
        }
    }
    // Smeared about it, and flecked farther out.
    let wet_by = near / (0.02 + 0.25 * flesh);
    let smear = exp(-wet_by) * smoothstep(0.25, 0.7, noise(at * 38.0) + 0.45 * exp(-wet_by * 2.0));
    let flecks = smoothstep(0.7, 0.78, noise(at * 74.0 + vec3(4.0))) * exp(-near / 0.05) * step(0.02, come);
    let stain = max(smear * 0.8, flecks * 0.9) * shut;

    // Its relief: the lips stand up, the cut goes down.
    let tangent = vec3<f32>(cos(round), 0.0, -sin(round));
    let over_cut = -sa * tangent + vec3<f32>(0.0, ca, 0.0);
    let slope = over_cut * side * (0.9 * inside - 0.75 * lip * (1.0 - inside))
        + (tangent * coarse + vec3<f32>(0.0, fine, 0.0)) * 0.7;
    let normal = normalize(in.normal);
    let stretch = max(dot(in.axis_x, in.axis_x), 1e-6);
    let tilt = (in.axis_x * slope.x + in.axis_y * slope.y + in.axis_z * slope.z) / stretch;
    let n = normalize(normal - (tilt - normal * dot(normal, tilt)));
    var sun = normalize(vec3<f32>(0.35, 0.85, 0.4));
    if lights.n_directional_lights > 0u {
        sun = normalize(lights.directional_lights[0].direction_to_light);
    }
    let eye = normalize(view.world_position - in.world);
    let lit = max(dot(n, sun), 0.0);
    let gloss = skin.deep.w;
    let glint = ggx(max(dot(n, normalize(sun + eye)), 0.0), max(0.22, clamp(pixel * 14.0, 0.0, 0.4))) * 0.05 * lit * gloss;
    let sky = smoothstep(0.1, 0.8, reflect(-eye, n).y) * pow(saturate(1.0 - max(dot(n, eye), 0.0)), 3.0) * 0.35 * gloss;

    let raw = clamp(inside * (1.0 - 0.6 * lip), 0.0, 1.0);
    let depth = smoothstep(0.004, 0.02 + 0.2 * flesh, deep_in);
    let hue = mix(skin.color.rgb * (0.6 + 0.5 * max(lip, bead)), skin.deep.rgb * (1.0 - 0.75 * depth), raw);
    let shone = hue * (0.42 + 0.1 * n.y + 0.85 * lit) + vec3<f32>(1.0, 0.95, 0.92) * (glint + sky) * (1.0 - raw);
    let a = clamp(max(max(max(inside, lip * 0.95), max(stain, run)), sewing) * skin.color.w, 0.0, 1.0)
        * (1.0 - smoothstep(0.7, 1.0, gone));
    let heat = skin.edge.rgb * skin.edge.w * (raw * (0.35 + 0.9 * smoothstep(0.45, 0.7, noise(at * 60.0))) + 0.5 * lip)
        * exp(-come * 1.5) * shut;
    let sewn = mix(shone, skin.color.rgb * (0.5 + 0.8 * lit) + vec3<f32>(glint + sky), sewing);
    return vec4<f32>(sewn * a + heat * (1.0 - sewing), a);
}

// What burnt it, as in `fx_data.rs`.
const FACE: f32 = 0.0;
const SUN: f32 = 1.0;
const MELT: f32 = 2.0;
const SPATTER: f32 = 3.0;
const SINK: f32 = 4.0;

// How far outside a burn's outline `s` lies (m; below 0 inside), the outline
// as large as `half` either way. `s` is metres right and up as one faces it,
// `p` the same place on the rest pose.
fn outline(s: vec2<f32>, half: vec2<f32>, p: vec3<f32>, seed: f32) -> f32 {
    let kind = skin.cuts.w;
    let least_half = min(half.x, half.y);
    if abs(kind - FACE) < 0.5 {
        // A hammer's face: a square with its corners beaten off.
        let q = abs(s) * least_half / half;
        return max(max(q.x, q.y) - least_half, (q.x + q.y) * 0.7071 - least_half * 1.12);
    }
    if abs(kind - SUN) < 0.5 {
        // A disc, and rays of their own lengths round it.
        let q = s * least_half / half;
        let r = length(q);
        let turned = (atan2(q.y, q.x) / TAU + 0.5) * 10.0;
        let ray = min(floor(turned), 9.0);
        let ends = least_half * (0.74 + 0.26 * hash(vec3<f32>(ray, 4.0, 1.0)));
        let starts = least_half * 0.5;
        let beside_it = abs(turned - ray - 0.5) * TAU / 10.0 * r;
        let wide = least_half * 0.11 * clamp((ends - r) / (ends - starts), -0.3, 1.0);
        return min(r - least_half * 0.36, max(beside_it - wide, starts - r));
    }
    if abs(kind - MELT) < 0.5 {
        // A soft place, sagging in thick runs.
        let blob = (length(s / half) - 1.0) * least_half + (noise(vec3<f32>(s * 11.0, seed)) - 0.5) * least_half * 0.75;
        let cell = s.x * 17.0;
        let column = floor(cell);
        let own = hash(vec3<f32>(column, seed, 2.0));
        let middle = (column + 0.5 + (own - 0.5) * 0.4) / 17.0;
        let creep = 0.86 + 0.14 * sin(globals.time * (0.7 + own) + own * 40.0);
        let falls = half.y * 0.4 + skin.cut.w * (0.4 + 0.6 * own) * creep * smoothstep(0.0, 1.0, 1.2 - abs(middle) / half.x);
        let wide = 0.009 + 0.01 * hash(vec3<f32>(column, seed, 5.0));
        let bend = (noise(vec3<f32>(s.y * 14.0, column, seed)) - 0.5) * 0.014;
        let below = -s.y;
        let bead = 0.006 * exp(-pow((below - falls + 0.012) / 0.016, 2.0));
        let run = max(max(abs(s.x - middle + bend) - wide - bead, below - falls), s.y)
            + step(half.x, abs(middle)) * 0.1;
        return min(blob, run);
    }
    // Slag thrown over it: clots all round the body.
    let clots = noise(p * 8.0 + vec3<f32>(seed)) * 0.65 + noise(p * 19.0 + vec3<f32>(seed * 0.7)) * 0.35;
    return (0.53 - clots) * 0.16 + max(abs(s.y) / half.y - 0.7, 0.0) * 0.16;
}

// What glows at `heat`: 0 black, through dark red and the edge's colour to
// the hot one at 1.
fn glowing(heat: f32) -> vec3<f32> {
    let red = skin.edge.rgb * vec3<f32>(0.5, 0.2, 0.12);
    let dull = mix(vec3<f32>(0.0), red, smoothstep(0.02, 0.3, heat));
    let warm = mix(dull, skin.edge.rgb, smoothstep(0.25, 0.62, heat));
    return mix(warm, skin.hot.rgb, smoothstep(0.6, 1.02, heat)) * (0.15 + 0.95 * heat);
}

// A burn: heat stamped into the body, on the side it was struck from, as if
// laid flat on it. It is white at first and cools from its rim in through
// red to a black, sunken scar in its own soot; one that keeps its heat (an
// aura's) breathes under a drifting dark crust, and cools as it goes.
fn burn(in: SkinOut, pixel: f32) -> vec4<f32> {
    let come = in.state.x;
    let gone = in.state.y;
    let seed = in.state.z;
    let p = in.rest;
    let kind = skin.cuts.w;
    let keeps = skin.hot.w;
    if kind > SINK - 0.5 {
        return sinking(in, pixel);
    }
    let from_axis = p - skin.limb.xyz;
    let thick = skin.limb.w;
    let half = skin.cut.xy * 0.5;
    let way = atan2(in.blow.x / 0.22, in.blow.z / 0.16) + skin.cuts.z;
    let toward = dot(from_axis.xz, vec2<f32>(sin(way), cos(way)));
    let right = vec3<f32>(cos(way), 0.0, -sin(way));
    let all_round = kind > SPATTER - 0.5;
    let level = vec2<f32>(dot(from_axis, right), from_axis.y);
    let ca = cos(skin.cut.z);
    let sa = sin(skin.cut.z);
    let s = vec2<f32>(level.x * ca + level.y * sa, level.y * ca - level.x * sa);
    let soot_wide = 0.36 * min(half.x, half.y);
    let limits = half + vec2<f32>(soot_wide + 0.04);
    // Not on the next limb, nor through to the far side.
    if length(from_axis.xz) > thick * 2.4 + 0.06 || s.y > limits.y || s.y < -limits.y - skin.cut.w
        || abs(from_axis.x) > thick * 2.6 || (!all_round && (abs(s.x) > limits.x || toward < -0.12)) {
        return vec4<f32>(0.0);
    }
    let fine = noise(p * 85.0) - 0.5;
    let coarse = noise(p * 27.0 + vec3<f32>(seed)) - 0.5;
    let ragged = coarse * 0.008 + fine * 0.004;
    // It ends, as torn as its own rim, where the body turns away from the blow
    // and, armor being one region, where a sleeve begins (a bare arm has none
    // of it either).
    let turned = select(0.03 - toward, -1.0, all_round);
    let ends = max(turned, abs(from_axis.x) - thick * 1.5) * 0.7 + coarse * 0.05;
    let shape_by = outline(s, half, p, seed) + ragged;
    let out_by = max(shape_by, ends);
    let soft = max(pixel * 1.1, 0.0015);
    let inside = 1.0 - smoothstep(-soft, soft, out_by);

    // Its heat: whole at the press, then from the rim in, in patches.
    let cooled = pow(1.0 - come, 0.5) * 1.05;
    let breath = 1.0 - skin.moves.x * (0.5 + 0.5 * sin(TAU * globals.time * skin.moves.y + seed + coarse * 5.0));
    // A clot is a hand wide, however far they are thrown.
    let deep_at = select(0.3 * min(half.x, half.y), 0.022, all_round);
    let within = clamp(-out_by / deep_at, 0.0, 1.0);
    let held = breath * (0.72 + 0.4 * within) + coarse * 0.35;
    let press = exp(-come * mix(16.0, 5.0, keeps));
    var heat = mix(cooled * (0.86 + 0.18 * within) + coarse * 0.5 * (1.0 - cooled), held, keeps) + press * 0.6
        + in.blow.w * 0.35;
    heat *= 1.0 - smoothstep(0.0, 0.75, gone + coarse * 0.2);
    // A dark crust drifts down over what stays molten.
    let flow = vec3<f32>(p.x, p.y + globals.time * 0.035 * step(MELT - 0.5, kind), p.z);
    let crusted = smoothstep(0.48, 0.74, noise(flow * 24.0) * 0.65 + noise(flow * 62.0) * 0.35)
        * keeps * (1.0 - press) * (1.0 - 0.8 * in.blow.w);
    heat = clamp(heat * (1.0 - 0.5 * crusted) + fine * 0.12, 0.0, 1.3);

    // Soot about it, its torn edge alight at first.
    let soot_by = max(out_by, 0.0) / soot_wide + coarse * 0.9;
    let soot = (1.0 - smoothstep(0.1, 1.0, soot_by)) * step(0.004, come)
        * (1.0 - 0.6 * smoothstep(0.35, 1.0, come) * (1.0 - keeps));
    let lit_rim = exp(-pow((soot_by - 0.62) / 0.16, 2.0)) * smoothstep(0.45, 0.75, noise(p * 60.0 + vec3(3.0)))
        * max(1.0 - come * 1.6, keeps * 0.35 * breath) * (1.0 - smoothstep(0.0, 0.5, gone));
    let close = exp(-max(out_by, 0.0) / (0.12 * min(half.x, half.y) + 0.004)) * (1.0 - inside);

    // Its relief: sunk in, its rim beaten up, scale on its floor.
    let step_by = 0.004;
    let across = right * ca + vec3<f32>(0.0, sa, 0.0);
    let up = vec3<f32>(0.0, ca, 0.0) - right * sa;
    let slope_s = vec2<f32>(
        outline(s + vec2<f32>(step_by, 0.0), half, p + across * step_by, seed) + ragged - shape_by,
        outline(s + vec2<f32>(0.0, step_by), half, p + up * step_by, seed) + ragged - shape_by,
    ) / step_by;
    let wall = exp(-pow(out_by / 0.009, 2.0));
    let sunk = mix(1.0, -1.0, step(MELT - 0.5, kind));
    let slope = (across * slope_s.x + up * slope_s.y) * wall * 0.9 * sunk + (across * coarse + up * fine) * 0.8;
    let normal = normalize(in.normal);
    let stretch = max(dot(in.axis_x, in.axis_x), 1e-6);
    let tilt = (in.axis_x * slope.x + in.axis_y * slope.y + in.axis_z * slope.z) / stretch;
    let n = normalize(normal - (tilt - normal * dot(normal, tilt)));
    var sun = normalize(vec3<f32>(0.35, 0.85, 0.4));
    if lights.n_directional_lights > 0u {
        sun = normalize(lights.directional_lights[0].direction_to_light);
    }
    let eye = normalize(view.world_position - in.world);
    let lit = max(dot(n, sun), 0.0);
    let glint = ggx(max(dot(n, normalize(sun + eye)), 0.0), 0.4) * 0.05 * lit * skin.deep.w * inside;
    let char_rgb = mix(skin.deep.rgb, skin.color.rgb, inside * (0.4 + fine));
    let shone = char_rgb * (0.3 + 0.1 * n.y + 0.8 * lit) + vec3<f32>(glint);

    let leaves = 1.0 - smoothstep(0.55, 1.0, gone + fine * 0.2);
    let a = clamp(max(inside, soot * 0.9) * skin.color.w * leaves, 0.0, 1.0);
    let glow = (glowing(heat) * inside + glowing(heat * 0.6) * close * 0.5 + skin.edge.rgb * lit_rim * 0.25)
        * skin.edge.w * leaves;
    return vec4<f32>(shone * a + glow, a);
}

// A light sinking through the whole body: a torn band of heat goes down it
// from the head to the soles over the first part of the way, and leaves it
// dark, smouldering, till that clears.
fn sinking(in: SkinOut, pixel: f32) -> vec4<f32> {
    let come = in.state.x;
    let p = in.rest;
    let sun_at = mix(1.75, -0.3, pow(clamp(come / 0.34, 0.0, 1.0), 1.4));
    // Nothing yet, or no more.
    if p.y < sun_at - 0.55 || come > 0.999 {
        return vec4<f32>(0.0);
    }
    let torn = (fbm(p * 7.0 + vec3<f32>(in.state.z)) - 0.5) * 0.3;
    let over = p.y + torn - sun_at;
    let going = 1.0 - smoothstep(0.34, 0.42, come);
    let band = exp(-pow(over / select(0.2, 0.13, over < 0.0), 2.0)) * going;
    // Uneven, but never spotted: long smears down the body.
    let smear = fbm(p * vec3<f32>(16.0, 4.0, 16.0) + vec3<f32>(in.state.z));
    let since = max(come - 0.34 * pow(clamp((1.75 - p.y) / 2.05, 0.0, 1.0), 0.714), 0.0);
    let passed = smoothstep(-0.02, 0.05, over);
    let smoulder = passed * exp(-since * 11.0) * (0.35 + 0.5 * smear);
    let heat = clamp(band * 1.15 + smoulder, 0.0, 1.25);
    let dark = passed * (1.0 - smoothstep(0.35, 0.95, come + torn * 0.5)) * (0.45 + 0.6 * smear);
    let n = normalize(in.normal);
    let a = clamp(max(dark, band * 0.8) * skin.color.w, 0.0, 1.0) * (1.0 - in.state.y);
    let shone = skin.deep.rgb * (0.4 + 0.3 * n.y);
    return vec4<f32>(shone * a + glowing(heat) * skin.edge.w * (1.0 - in.state.y), a);
}

// How far out from where it began a point is (0 there, about 1 at the far
// end of the body), a little torn.
fn reach(p: vec3<f32>, seed: f32) -> f32 {
    let torn = (fbm(p * 6.0 + vec3<f32>(seed)) - 0.5) * 0.22;
    return distance(p, skin.origin.xyz) / skin.origin.w + torn;
}

@fragment
fn fragment(in: SkinOut) -> @location(0) vec4<f32> {
    let t = globals.time;
    let come = in.state.x;
    let gone = in.state.y;
    let seed = in.state.z;
    let p = in.rest;
    let scale = skin.shape.y;
    let q = p * scale + vec3<f32>(seed * 3.7, seed * 1.3, seed * 2.1);
    let cover = skin.shape.x;
    let pattern = skin.shape.w;
    // How much of the rest pose a pixel spans (m): finer detail fades out
    // rather than glitter.
    let pixel = length(fwidth(p)) + 1e-5;

    if abs(pattern - SLAG) < 0.5 {
        if skin.moves.z > 0.5 {
            return singed(in, pixel);
        }
        return slag(in, pixel, in.out_by);
    }
    if abs(pattern - WOUND) < 0.5 {
        return wound(in, pixel);
    }
    if abs(pattern - BURN) < 0.5 {
        return burn(in, pixel);
    }
    let out_by = reach(p, seed);
    let front = come * 1.25;
    let grown = 1.0 - smoothstep(front - 0.07, front, out_by);
    let at_front = (1.0 - smoothstep(0.0, 0.09, abs(out_by - front))) * (1.0 - step(0.999, come));
    // Just behind the front it is still wet, and sets as the front moves on.
    let fresh = (1.0 - smoothstep(0.0, 0.3, front - out_by)) * (1.0 - step(0.999, come));

    // The pattern: how solid (0 to 1), how high it stands (m) and its
    // slope (m a metre, in the rest pose), how open to the sky (0 in a
    // crevice), its wet glow, how light the piece is, which piece it is
    // (pieces go in that order), how thin it is (light through it), its
    // gloss and edge (where a piece breaks first).
    var solid = 0.0;
    var height = 0.0;
    var slope = vec3<f32>(0.0);
    var open = 1.0;
    var wet = 0.0;
    var light = 0.5;
    var piece = 0.5;
    var thin = 0.0;
    var sheen = 1.0;
    var rim_of = 0.0;
    var worn = 0.0;
    var paint = vec3<f32>(0.0);
    var painted = 0.0;
    if abs(pattern - CRUST) < 0.5 {
        // The cells warped, so plates run long and curved, not tiles.
        let warp = vec3<f32>(noise(q * 0.7 + vec3(3.1)), noise(q * 0.7 + vec3(9.4)), noise(q * 0.7 + vec3(5.8))) - 0.5;
        let c = plate(q + warp * 0.9);
        let d = c.inset;
        let into = c.inward * scale;
        // Cracks of every width, hairlines to open seams, some wet.
        let wide = c.seam * c.seam;
        let width = 0.016 + 0.06 * wide + 0.016 * noise(q * 3.1);
        let bevel = 0.09 + 0.09 * fract(c.id * 7.31);
        // The plate stands 8 mm off its crack, its edge rounded over.
        let rise = clamp((d - width) / bevel, 0.0, 1.0);
        let top = 1.0 - (1.0 - rise) * (1.0 - rise);
        let top_slope = select(0.0, 2.0 * (1.0 - rise) / bevel, d > width && d < width + bevel);
        let in_crack = 1.0 - smoothstep(width * 0.6, width, d);
        height = 0.008 * top - 0.002 * in_crack;
        var dh = 0.008 * top_slope;
        // A slight dome over the face.
        let dome = smoothstep(0.0, 0.45, d);
        height += 0.0018 * dome;
        dh += 0.0018 * smoothstep_slope(0.0, 0.45, d);
        // A forged rim line inset along every edge, and a fainter second.
        let line_at = width + bevel + 0.06;
        let off1 = (d - line_at) / 0.028;
        let off2 = (d - line_at - 0.08) / 0.018;
        let ink = exp(-off1 * off1);
        let ink2 = exp(-off2 * off2) * 0.45;
        let lines = shows(scale / 0.07, pixel);
        height += 0.0016 * (ink + ink2) * lines;
        dh += 0.0016 * lines * (ink * -2.0 * off1 / 0.028 + ink2 * -2.0 * off2 / 0.018);
        slope = into * dh;
        // Each plate set at its own slight angle, so each takes the sun
        // its own way.
        let lean = vec3<f32>(hash(vec3(c.id * 91.0)), hash(vec3(c.id * 53.0 + 1.0)), hash(vec3(c.id * 17.0 + 2.0))) - 0.5;
        slope += lean * 0.45 * rise;
        // Growth ripples round each plate's heart, as on knapped glass.
        let from_heart = length(c.centre);
        let wobble = noise(q * 1.7) * 2.2;
        let ripples = shows(scale * 6.0, pixel) * smoothstep(width + bevel, width + bevel + 0.08, d);
        let ripple = sin(from_heart * 38.0 + wobble + c.id * TAU);
        height += 0.0004 * ripple * ripples;
        slope += -c.centre / max(from_heart, 1e-3) * scale * 0.0004 * 38.0
            * cos(from_heart * 38.0 + wobble + c.id * TAU) * ripples;
        // Pitted and grained, finer than the plates.
        let grain = noised(q * 4.3 + vec3(2.1));
        let grain_shows = shows(scale * 4.3, pixel);
        height += 0.001 * (grain.x - 0.5) * grain_shows;
        slope += grain.yzw * scale * 4.3 * 0.001 * grain_shows;
        let pits = noised(q * 9.7 + vec3(8.3));
        let pit = smoothstep(0.68, 0.82, pits.x);
        let pit_shows = shows(scale * 9.7, pixel);
        height -= 0.0007 * pit * pit_shows;
        slope -= pits.yzw * scale * 9.7 * 0.0007 * smoothstep_slope(0.68, 0.82, pits.x) * pit_shows;
        // Crazed across its face: shallow hairline grooves, as set lacquer.
        let craze_n = noised(q * 2.6 + vec3<f32>(c.id * 13.0));
        let craze_r = ridge(craze_n.x);
        let on_face = smoothstep(width + bevel * 0.5, width + bevel + 0.05, d);
        let craze_shows = shows(scale * 2.6 * 5.0, pixel) * on_face;
        let craze = smoothstep(0.93, 0.985, craze_r) * craze_shows;
        height -= 0.0012 * craze;
        slope -= 0.0012 * craze_shows * smoothstep_slope(0.93, 0.985, craze_r)
            * -2.0 * sign(craze_n.x * 2.0 - 1.0) * craze_n.yzw * scale * 2.6;
        // Wet in places, dry and dark in others, the wet slowly moving:
        // a thin thread of it deep in the crack, wider cracks wetter.
        let seep = smoothstep(0.3, 0.75, noise(q * 0.9 + vec3<f32>(0.0, t * 0.15, 0.0)));
        let deep_in = d / max(width * 0.42, 1e-3);
        let thread = exp(-deep_in * deep_in);
        // Which plates there are: all at a cover of 1, fewer below.
        let spot = mix(fbm(p * 2.6 + vec3<f32>(seed)), c.id, 0.45);
        let kept = smoothstep(1.0 - cover - 0.04, 1.0 - cover + 0.04, spot);
        solid = kept;
        open = mix(0.06, 1.0, top) * (1.0 - 0.45 * pit * pit_shows) * mix(1.0, 0.7, ink * lines)
            * (1.0 - 0.6 * craze);
        // Only the open seams are wet, and not all along them.
        let broken = smoothstep(0.45, 0.7, noise(q * 2.2 + vec3(c.seam * 17.0)));
        wet = thread * kept * (0.3 + 0.7 * seep) * smoothstep(0.4, 0.75, c.seam) * broken;
        // Garnet to near black, plate by plate, a few nearly crimson.
        // Its bevelled edges worn lighter, as the crest of forged plate.
        let crest = smoothstep(0.15, 0.55, rise) * (1.0 - smoothstep(0.65, 1.0, rise));
        worn = crest;
        // Deep in the face, set blood clouded darker and lighter.
        let cloud = fbm(q * 1.3 + vec3<f32>(c.id * 7.0));
        light = 0.13 + 0.47 * c.id + 0.3 * (cloud - 0.5);
        piece = c.id;
        thin = 0.5 * smoothstep(0.82, 1.0, c.id) * top * (1.0 - 0.6 * dome);
        sheen = mix(0.35, 1.0, top) * (1.0 - 0.6 * pit * pit_shows) * (1.0 + 0.8 * crest);
        rim_of = 1.0 - smoothstep(width, width + bevel * 1.5, d);
    } else if abs(pattern - SHELL) < 0.5 {
        // Few large plates of shell, domed, with a pale lip and lines of
        // growth, and a dark gap between them that is never finer than a
        // pixel, so they are told apart from afar.
        let c = plate(q + (vec3<f32>(noise(q * 0.9), noise(q * 0.9 + vec3(9.4)), noise(q * 0.9 + vec3(5.8))) - 0.5) * 0.5);
        let d = c.inset;
        let into = c.inward * scale;
        let width = 0.010 + pixel * scale * 0.20;
        let bevel = 0.035;
        let rise = clamp((d - width) / bevel, 0.0, 1.0);
        let dome = smoothstep(width, 0.55, d);
        height = 0.006 * rise + 0.010 * dome;
        slope = into * (0.006 / bevel * step(width, d) * (1.0 - step(width + bevel, d)) * (1.0 - rise)
            + 0.010 * smoothstep_slope(width, 0.55, d));
        let from_heart = length(c.centre);
        let rings = sin(from_heart * 30.0 + noise(q * 1.7) * 1.5);
        let ring_shows = shows(scale * 4.8, pixel) * rise;
        slope += -c.centre / max(from_heart, 1e-3) * scale * 0.0005 * 30.0
            * cos(from_heart * 30.0 + noise(q * 1.7) * 1.5) * ring_shows;
        solid = smoothstep(1.0 - cover - 0.04, 1.0 - cover, c.id);
        open = mix(0.05, 1.0, rise);
        // The gap is `deep`, the plates `color`, no two quite as pale.
        light = rise * (0.80 + 0.16 * c.id + 0.06 * rings * ring_shows);
        worn = rise * (1.0 - smoothstep(0.0, 0.10, d - width - bevel));
        piece = c.id;
        sheen = rise * (1.0 + 0.5 * worn);
        rim_of = 1.0 - smoothstep(width, width + bevel * 1.5, d);
    } else if abs(pattern - RUNS) < 0.5 {
        // Water in thin runs, drawn long up the body and wandering, each
        // swelling and thinning as more of it climbs.
        let wander = 0.5 * noise(vec3<f32>(q.x * 0.6, q.y * 0.9 - t * 0.35, q.z * 0.6));
        let n = noised(vec3<f32>(q.x + wander, q.y * 0.22 - t * 0.12, q.z + wander));
        let along = noise(vec3<f32>(q.x * 0.5, q.y * 0.4 - t * 1.5, q.z * 0.5) + vec3(4.2));
        let line = 1.0 - abs(n.x * 2.0 - 1.0);
        let least = 1.0 - cover * (0.25 + 0.75 * along);
        let blur = 0.03 + pixel * scale * 0.8;
        solid = smoothstep(least - blur, least + blur, line);
        let inner = smoothstep(least, 1.0, line);
        height = 0.006 * inner;
        slope = -sign(n.x - 0.5) * 2.0 * vec3<f32>(n.y, 0.22 * n.z, n.w) * scale
            * 0.006 * smoothstep_slope(least, 1.0, line);
        // Foam in flecks along its middle, more where it swells.
        let foam = smoothstep(0.22, 0.45, noise(vec3<f32>(q.x * 1.5, q.y * 0.8 - t * 2.6, q.z * 1.5)) * (0.6 + 0.6 * along));
        light = 0.25 + 0.75 * inner;
        paint = skin.edge.rgb;
        painted = foam * inner;
        piece = along;
        sheen = 1.0;
    } else if abs(pattern - VEINS) < 0.5 {
        let big = noised(q);
        let small = noised(q * 2.3 + vec3(7.1));
        let big_ridge = ridge(big.x);
        let small_ridge = ridge(small.x);
        let big_slope = -2.0 * sign(big.x * 2.0 - 1.0) * big.yzw * scale;
        let small_slope = -2.0 * sign(small.x * 2.0 - 1.0) * small.yzw * scale * 2.3;
        let vein_big = smoothstep(0.86, 0.97, big_ridge);
        let vein_small = smoothstep(0.9, 0.98, small_ridge) * 0.75;
        let vein = max(vein_big, vein_small);
        let core = smoothstep(0.95, 0.995, big_ridge);
        // Where it marks: patches of hardened skin the veins run through.
        let spot = fbm(p * 2.2 + vec3<f32>(seed * 0.7));
        let marked = smoothstep(1.0 - cover - 0.08, 1.0 - cover + 0.08, spot);
        let stain = marked * (0.45 + 0.35 * fbm(q * 0.6));
        let reach = smoothstep(1.0 - cover - 0.25, 1.0 - cover, spot);
        solid = max(vein * reach, stain);
        // The veins stand up as rounded cords, 3 mm, the small ones less.
        let cord_big = sqrt(vein_big);
        let cord_small = sqrt(vein_small / 0.75) * 0.6;
        height = 0.003 * max(cord_big, cord_small) * reach;
        if cord_big >= cord_small {
            slope = 0.003 * reach * 0.5 / max(cord_big, 0.05)
                * smoothstep_slope(0.86, 0.97, big_ridge) * big_slope;
        } else {
            slope = 0.003 * reach * 0.6 * 0.5 / max(cord_small, 0.05)
                * smoothstep_slope(0.9, 0.98, small_ridge) * small_slope;
        }
        // The hardened skin about them crazed with a fine grain.
        let grain = noised(q * 5.1 + vec3(4.4));
        let grain_shows = shows(scale * 5.1, pixel) * stain;
        height += 0.0004 * (grain.x - 0.5) * grain_shows;
        slope += grain.yzw * scale * 5.1 * 0.0004 * grain_shows;
        // Darker at the foot of each vein, where it meets the skin.
        open = mix(0.55, 1.0, max(smoothstep(0.0, 0.5, vein), 1.0 - smoothstep(0.6, 0.86, big_ridge)));
        wet = (core + vein * 0.12) * reach;
        light = 0.4 + 0.6 * noise(q * 0.5);
        piece = noise(q * 0.35 + vec3(3.3));
        thin = vein * (1.0 - core) * 0.6;
        sheen = mix(0.45, 1.0, vein);
        rim_of = vein;
    } else {
        let grain = noised(q);
        solid = cover * (0.82 + 0.18 * grain.x);
        height = grain.x * 0.0005;
        slope = grain.yzw * scale * 0.0005;
        light = 0.75 + 0.25 * grain.x;
        piece = noise(q * 0.5);
    }

    // The slope onto the drawn body: through its bones' turn (and back out
    // of their scale), then across the surface.
    let normal = normalize(in.normal);
    let stretch = max(dot(in.axis_x, in.axis_x), 1e-6);
    let tilt = (in.axis_x * slope.x + in.axis_y * slope.y + in.axis_z * slope.z) / stretch;
    let n = normalize(normal - (tilt - normal * dot(normal, tilt)));

    // The sun, a sky of its own, and the gloss.
    var sun = normalize(vec3<f32>(0.35, 0.85, 0.4));
    if lights.n_directional_lights > 0u {
        sun = normalize(lights.directional_lights[0].direction_to_light);
    }
    let eye = normalize(view.world_position - in.world);
    let gloss = skin.deep.w;
    let lit = max(dot(n, sun), 0.0);
    let facing = max(dot(n, eye), 1e-3);
    let half_way = normalize(sun + eye);
    let towards = max(dot(n, half_way), 0.0);
    let turn = max(dot(sun, half_way), 0.1);
    // Lacquer over dark metal: a tight clear coat (rougher where a pixel
    // spans much, so it never glitters) and a broader sheen in its colour.
    let coat_rough = max(mix(0.4, 0.09, gloss), clamp(pixel * 14.0, 0.0, 0.35));
    let metal_rough = mix(0.65, 0.3, gloss);
    let schlick = pow(saturate(1.0 - turn), 5.0);
    let coat_f = 0.04 + 0.96 * schlick;
    let coat = ggx(towards, coat_rough) * coat_f * lit / (4.0 * turn * turn) * gloss * sheen;
    let metal = ggx(towards, metal_rough) * lit / (4.0 * turn * turn) * 0.1 * gloss * sheen;
    // What it mirrors: the sky above, the pale floor below, dark between.
    let up = reflect(-eye, n).y;
    let sky = mix(
        mix(vec3<f32>(0.1, 0.1, 0.11), vec3<f32>(0.02, 0.02, 0.025), smoothstep(-0.6, -0.05, up)),
        vec3<f32>(0.68, 0.73, 0.82),
        smoothstep(-0.05, 0.6, up),
    );
    let rim = 0.09 + 0.91 * pow(saturate(1.0 - facing), 4.0);

    let fresh_hue = skin.edge.rgb * 0.45;
    // Worn edges pale toward steel, not toward a brighter red.
    let steel = vec3<f32>(dot(skin.color.rgb, vec3<f32>(0.5))) + vec3<f32>(0.03);
    let bare = mix(
        mix(mix(skin.deep.rgb, skin.color.rgb, clamp(light, 0.0, 1.0)), steel, worn * 0.2),
        fresh_hue,
        fresh * 0.7,
    );
    let albedo = mix(bare, paint, painted);
    // Metal takes its colour into what it reflects; the coat does not.
    let tint = mix(skin.color.rgb * 2.2, vec3<f32>(dot(skin.color.rgb, vec3<f32>(0.6))), 0.35) + vec3<f32>(0.05);
    // Dust fills the cracks, and is lighter than the floor in shade and sun.
    let dust = skin.moves.w;
    open = mix(open, 1.0, 0.8 * dust);
    let ambient = 0.18 + 0.12 * up + 0.4 * dust;
    let surface = albedo * (ambient * open + (0.6 + 0.5 * dust) * lit * mix(0.5, 1.0, open))
        + vec3<f32>(1.0, 0.97, 0.95) * coat * open
        + tint * metal * open
        + sky * rim * gloss * open * sheen * (1.0 + fresh)
        + tint * sky * 0.18 * gloss * open;
    // Light through it where it is thin: a deep crimson, stronger with
    // the sun behind it.
    let through = skin.edge.rgb * thin * (0.04 + 0.14 * max(dot(-sun, eye), 0.0) + 0.04 * lit);

    // Its beat runs out from where it began.
    let beating = beat(t * skin.moves.y - out_by * 1.4 + seed * 0.37);
    let pulse = 1.0 - skin.moves.x + skin.moves.x * beating;

    // It crumbles piece by piece, each breaking first along its edge.
    let goes_at = piece * 0.85 + 0.05;
    let left = 1.0 - step(goes_at, gone);
    let breaking = (1.0 - smoothstep(0.0, 0.1, goes_at - gone)) * step(0.001, gone);
    let fading = 1.0 - smoothstep(0.85, 1.0, gone);

    let a = clamp(solid * skin.color.w * grown * left * fading, 0.0, 1.0);
    let glow = skin.edge.rgb * skin.edge.w
        * (wet * pulse * grown + at_front * 1.8 * solid + fresh * 0.25 * rim_of * solid
            + breaking * (0.4 + 1.6 * rim_of) * solid) * left * fading;
    return vec4<f32>((surface + through) * a + glow * max(a, 0.35), a);
}

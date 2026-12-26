// Adder's Weep: thick slime on the blade (ADR 0200, `slime.rs`): one mass from
// one edge, domes that swell in it and burst, strings that hang from its lip
// in the world, whichever way the blade is held, and let go. Lime where it is
// thin, forest green, near black where it is deep.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions::{get_world_from_local, mesh_normal_local_to_world, get_tag},
    mesh_view_bindings::{view, globals, lights},
    pbr_bindings::material,
    pbr_functions::{calculate_view, main_pass_post_lighting_processing},
    pbr_types::pbr_input_new,
};

struct Flow {
    // How bright the light in it, how clear, how fast it runs, how far it
    // drips.
    look: vec4<f32>,
    extra: vec4<f32>,
};
@group(3) @binding(100) var<uniform> flow: Flow;

struct Vertex {
    @builtin(instance_index) instance: u32,
    @location(0) at: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // How far along the blade (m), and how thick the slime is there (0 to 1);
    // of a dome or a string the radius (m).
    @location(2) place: vec2<f32>,
    // Its own number; and 0 to 1 the mass, foot to top, 10 a dome, 11 a
    // string.
    @location(3) kind: vec2<f32>,
    // Of a dome the way out of the steel; of a string the way round it (xy),
    // how far down it (z), how long it is (w, m).
    @location(4) way: vec4<f32>,
};

const DOWN: vec3<f32> = vec3<f32>(0.0, -1.0, 0.0);
// How much of its time a dome lasts, and a string.
const BURSTS: f32 = 0.80;
const PARTS: f32 = 0.80;

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    let own = f32(get_tag(v.instance) & 1023u) * 0.731;
    let t = globals.time * flow.look.z;
    var world = (model * vec4<f32>(v.at, 1.0)).xyz;
    var n = normalize(mesh_normal_local_to_world(v.normal, v.instance));
    // What the fragment needs: how thick, how high above the steel, and which.
    var thick = v.place.y;
    var foot = v.kind.y;
    var kind = 0.0;
    if (v.kind.y > 10.5) {
        // A string: it gathers, stretches slowly to its length, thins in the
        // middle and parts there; its end falls, the rest draws back.
        kind = 2.0;
        let down = v.way.z;
        let r = v.place.y;
        let rate = 0.27;
        let p = fract(t * rate + v.kind.x + own);
        let grown = min(p / PARTS, 1.0);
        let after = max(p - PARTS, 0.0) / rate;
        let long = v.way.w * flow.look.w * (0.22 + 0.78 * grown * grown * (3.0 - 2.0 * grown));
        let parted = step(PARTS, p);
        let falls = parted * step(0.42, down);
        let back = parted * (1.0 - step(0.42, down));
        // Root, thread, heavy drop.
        let end = (down - 0.90) / 0.10;
        let drop = sqrt(max(1.0 - end * end, 0.0)) * smoothstep(0.70, 0.93, down);
        let root = pow(1.0 - down, 7.0);
        let thread = mix(0.36, 0.20, grown) * (1.0 - 0.45 * sin(3.14159 * clamp(down * 1.1, 0.0, 1.0)));
        var wide = r * (max(thread * smoothstep(1.0, 0.985, down), drop * (0.75 + 0.45 * grown)) + 0.7 * root);
        // Its root is closed and round, inside the lip.
        wide *= sqrt(clamp(down * 14.0, 0.0, 1.0));
        // It parts at its thinnest place.
        wide *= 1.0 - parted * smoothstep(0.13, 0.07, abs(down - 0.42));
        wide *= mix(1.0, 1.0 - smoothstep(0.24, 0.32, after), falls);
        let shrinks = exp(-after * 9.0);
        // However short it is, its drop is round.
        let high = max(long * 0.10, r * 1.25);
        let neck = max(long * 0.90 - high, 0.0);
        let line = select(neck * down / 0.80, neck + high * (1.0 + end), down > 0.80);
        var hangs = line;
        hangs = mix(hangs, line * mix(0.35, 1.0, shrinks), back);
        hangs = mix(hangs, max(line, mix(neck, line, exp(-after * 14.0))) + min(4.9 * after * after, 0.6), falls);
        // It sways, most at its end.
        let sway = vec3<f32>(sin(t * 1.3 + v.kind.x * 40.0 + down * 2.0), 0.0, sin(t * 1.07 + v.kind.x * 70.0 + down * 2.4));
        world += DOWN * hangs + sway * long * 0.03 * down * down;
        let ring = vec3<f32>(v.way.x, 0.0, v.way.y);
        world += ring * wide;
        n = normalize(ring + DOWN * clamp(end * 1.4, -0.8, 2.0) * smoothstep(0.75, 0.9, down));
        // Its thread is thin, its drop bright but deeper.
        thick = mix(0.16, 0.30, drop);
        foot = 1.0;
    } else if (v.kind.y > 9.5) {
        // A dome: swells slowly, bursts, leaves a pit that closes.
        kind = 1.0;
        let up = normalize((model * vec4<f32>(v.way.xyz, 0.0)).xyz);
        let rate = mix(0.20, 0.36, fract(v.kind.x * 9.7));
        let p = fract(t * rate + v.kind.x * 3.9 + own);
        let grown = smoothstep(0.0, BURSTS, p);
        let pit = smoothstep(BURSTS, BURSTS + 0.012, p);
        let closes = smoothstep(BURSTS + 0.05, 1.0, p);
        let r = v.place.y * mix(0.25 + 0.75 * grown, 1.12 * (1.0 - closes), pit);
        let high = dot(n, up);
        let flat_way = n - up * high;
        // The pit is a low torn ring.
        let ring = 0.20 * smoothstep(0.55, 0.85, length(flat_way)) - 0.02;
        world += (flat_way + up * mix(high, ring, pit)) * r;
        // Not a ball: each is pressed out of shape its own way, and wobbles.
        let bent = flat_way + up * high * 0.6;
        world += bent * r * 0.20 * (1.0 - pit)
            * sin(dot(n, vec3<f32>(2.1, 1.3, 2.7)) + v.kind.x * 50.0 + t * 1.6);
        n = normalize(mix(n, up + flat_way * 0.9, pit));
        thick = length(flat_way);
        foot = high;
        kind = 1.0 + 0.5 * pit;
    } else {
        // The mass: slow swells creep down it; its foot stays where it is.
        let q = v.at * 34.0 + vec3<f32>(own);
        let a = q.x + q.z * 1.3 + q.y * 0.9 + t * 0.55;
        let b = q.y * 1.9 - q.z * 0.8 + t * 0.38;
        world += n * (sin(a) + 0.6 * sin(b)) * 0.0013 * foot;
        // Heavy slow waves go down it to the guard.
        let wave = v.place.x * 38.0 + 1.4 * sin(v.place.x * 17.0) + t * 2.6;
        let swell = sin(wave);
        world += n * swell * 0.0030 * foot * smoothstep(0.1, 0.7, thick);
        let along = normalize((model * vec4<f32>(v.way.xyz, 0.0)).xyz);
        n = normalize(n - along * cos(wave) * 0.12 * foot);
    }
    var out: VertexOutput;
    out.world_position = vec4<f32>(world, 1.0);
    out.position = view.clip_from_world * out.world_position;
    out.world_normal = n;
    out.uv = vec2<f32>(v.place.x, thick);
    out.uv_b = vec2<f32>(kind, foot);
    out.world_tangent = vec4<f32>(v.at, own);
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = v.instance;
    return out;
}

// Smooth, uneven, -1 to 1, and its slope.
fn folds(place: vec3<f32>) -> vec4<f32> {
    // Turned out of the blade's own axes: along them it would show squares.
    let p = vec3<f32>(
        dot(place, vec3<f32>(0.36, 0.48, -0.80)),
        dot(place, vec3<f32>(-0.80, 0.60, 0.0)),
        dot(place, vec3<f32>(0.48, 0.64, 0.60)),
    );
    let a = p + 1.3 * sin(p.yzx * 0.71 + vec3<f32>(0.3, 1.9, 4.1));
    let s = sin(a);
    let c = cos(a);
    return vec4<f32>(c.x * s.y, c.y * s.z, c.z * s.x, (s.x * c.y + s.y * c.z + s.z * c.x) * 0.5);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // Not the engine's whole lighting: a wet skin only mirrors the sun, and
    // in WebGL2 that lighting takes seconds more to get ready.
    var pbr = pbr_input_new();
    pbr.material.flags = material.flags;
    pbr.frag_coord = in.position;
    pbr.world_position = in.world_position;
    pbr.V = calculate_view(in.world_position, false);
    let t = globals.time * flow.look.z;
    let own = in.world_tangent.w;
    let mass = step(in.uv_b.x, 0.5);
    let dome = step(0.75, in.uv_b.x) * step(in.uv_b.x, 1.75);
    let pit = dome * clamp(in.uv_b.x * 2.0 - 2.0, 0.0, 1.0);
    let string = step(1.75, in.uv_b.x);
    let foot = clamp(in.uv_b.y, 0.0, 1.0);
    // At its outline a corner of the pixel lies past the triangle, and what
    // is read there past 0 and 1: a power of less than 0 would be black dots.
    let thick = clamp(in.uv.y, 0.0, 1.0);
    let at = in.world_tangent.xyz + in.world_normal * 0.004 * (1.0 - mass);
    // Its skin is lumpy: broad folds, and small clots under it.
    let fine = folds(at * 120.0 + vec3<f32>(own, own + t * 0.35, own));
    let small = folds(at * 330.0 + vec3<f32>(own, own + t * 0.5, 2.0 + own));
    // Lumpy and frothing in one place, smooth in another.
    let vary = folds(at * 46.0 + vec3<f32>(1.0, own - t * 0.12, 4.0)).w;
    let round = normalize(in.world_normal);
    let n = normalize(round + (fine.xyz - round * dot(fine.xyz, round)) * 0.26 * mass
        + (small.xyz - round * dot(small.xyz, round)) * 0.34 * mass * smoothstep(-0.25, 0.5, vary));
    let nv = clamp(dot(n, pbr.V), 0.0, 1.0);
    let clots = folds((at - pbr.V * 0.004) * 150.0 + vec3<f32>(7.0 + own, 3.0 - t * 0.3, own)).w;
    // How deep the eye looks: clear where thin, near black only where deepest.
    // Murk: light finds its way through it in some places, and drifts.
    let murk = folds((at - pbr.V * 0.006) * 62.0 + vec3<f32>(own + t * 0.55, 1.0 - t * 0.35, own)).w;
    // Dirt and flakes of eaten steel in it, in patches, no two alike.
    let grit = folds(at * 1900.0 + 1.6 * small.xyz + 2.0 * fine.zxy + vec3<f32>(own, 5.0, 1.0)).w;
    let grime = grit * smoothstep(-0.35, 0.45, clots + 0.5 * vary);
    let deep = max(1.75 + 0.60 * vary + 1.70 * thick + 1.70 * murk * smoothstep(0.1, 0.6, thick)
        + 0.60 * clots + 0.45 * small.w, 0.70) + 0.17 * grit + 0.7 * smoothstep(0.35, 0.60, grime);
    // A dome is a thin skin over a hollow: dark, and light round its foot.
    // Light that falls in above gathers low in it.
    let low = clamp(0.5 - 0.5 * dot(round, normalize(vec3<f32>(0.0, 0.8, 0.0) + 0.6 * pbr.V)), 0.0, 1.0);
    let shell = max(2.9 - 2.0 * smoothstep(0.70, 0.95, thick) - 1.4 * low, 0.45);
    let hole = mix(4.5, 2.3, smoothstep(0.62, 0.92, thick));
    let depth = mix(mix(deep, thick * (1.2 + 5.5 * nv * nv), string), mix(shell, hole, pit), dome) / max(flow.look.y, 0.05);
    let clear = exp(-depth * vec3<f32>(2.25, 1.12, 5.5));

    let sun = lights.directional_lights[0];
    let daylight = sun.color.rgb * view.exposure;
    let ambient = lights.ambient_color.rgb * view.exposure;
    // Light from behind and above gathers low in what is round.
    let gathered = pow(clamp(dot(-n, sun.direction_to_light) * 0.5 + 0.5, 0.0, 1.0), 3.0);
    let inner = vec3<f32>(0.30 * flow.look.x) + daylight * gathered * 0.10 + ambient * 0.12;
    // Its lower lip lies in its own shadow, and so does its foot.
    let under = smoothstep(0.35, -0.75, n.y);
    let shade = mix(1.0, 0.30, under * mass) * mix(1.0, mix(0.25, 1.0, smoothstep(0.0, 0.45, foot)), mass)
        * mix(1.0, mix(0.22, 1.0, smoothstep(0.02, 0.22, foot)), dome * (1.0 - pit));
    let body = inner * clear * shade + vec3<f32>(0.0014, 0.0100, 0.0022) * (1.0 + 0.4 * clots);

    // Wet: small and sharp, a window high on each round thing, and the sun.
    let mirrored = reflect(-pbr.V, n);
    let day = 0.25 + 1.2 * dot(ambient + daylight * 0.05, vec3<f32>(0.33));
    // Its skin is dirty: what it mirrors is broken by specks and streaks.
    let broken = smoothstep(-0.30, 0.45, small.w + 0.7 * grime - 0.25 * clots);
    let window = pow(smoothstep(0.95, 1.06, mirrored.y + 0.16 * fine.w), 1.6);
    let graze = pow(1.0 - nv, 5.0);
    let glint = pow(clamp(dot(n, normalize(sun.direction_to_light + pbr.V)), 0.0, 1.0), 340.0);
    // A dome mirrors a lamp too, upper left, and faintly opposite.
    let left = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), pbr.V) * -0.45 + vec3<f32>(0.0, 0.55, 0.0) + pbr.V);
    let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), pbr.V) * 0.5 - vec3<f32>(0.0, 0.5, 0.0) + pbr.V * 0.8);
    let lamp = (smoothstep(0.972, 0.990, dot(n, left)) + 0.08 * smoothstep(0.90, 0.99, dot(n, right))) * max(dome * (1.0 - pit), max(string * 0.6, mass * 0.45));
    let wet = vec3<f32>(0.80, 0.95, 0.74) * mix(1.0, broken, 1.0 - 0.5 * string) * (day * ((0.5 - 0.15 * mass) * window + 0.05 * graze) + 0.32 * day * lamp)
        + daylight * glint * 1.1;

    let cover = clamp(mix(1.0, 0.88, clear.g * mass) + 0.3 * graze, 0.0, 1.0);
    var out: FragmentOutput;
    out.color = vec4<f32>(body + wet, cover);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    out.color.a = cover;
    return out;
}

// Wandering Moons set into a weapon's carving (`carved.rs`): old dark silver;
// a slanted band of moonlight wanders over it, and the carving holds a still,
// cold light that is brightest while the band goes by. The moons are cards.
// `extra`: how far the cracks are awake (1 as made), how fast it changes, how
// much of the steel it takes over; the last unused.
import arena_client::weapon_glow::carving::{place, currents, finish, cloud, crack, awake};
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
};

struct Inside {
    look: vec4<f32>,
    extra: vec4<f32>,
};
@group(3) @binding(100) var<uniform> inside: Inside;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let p = place(in);
    let t = p.t * inside.extra.y;
    let live = awake(p, inside.extra.x);
    let tarnish = cloud(p.here * 17.0) * 0.65 + cloud(p.here * 80.0) * 0.35;
    let gray = dot(p.steel, vec3<f32>(0.3, 0.5, 0.2));
    let silver = vec3<f32>(0.105, 0.122, 0.155) * (0.30 + 1.6 * gray) * mix(0.30, 1.0, smoothstep(0.62, 0.36, tarnish));
    pbr.material.base_color = vec4<f32>(mix(p.steel, silver, clamp(inside.extra.z, 0.0, 1.0) * p.hold) * (1.0 - 0.7 * p.full), 1.0);
    // The band: hard on one side, soft on the other.
    // Over a whole weapon torn and soft on both: there a hard one is a line.
    let whole = clamp(-in.color.w, 0.0, 1.0);
    let way = dot(p.here, normalize(vec3<f32>(0.35, 1.0, 0.5))) + whole * (cloud(p.here * vec3<f32>(38.0, 15.0, 38.0)) - 0.5) * 0.22;
    let mid = 0.42 + 0.16 * sin(t * 0.45);
    let band = smoothstep(mid - 0.075 - 0.06 * whole, mid - 0.055 + 0.03 * whole, way) * smoothstep(mid + 0.085, mid + 0.02, way);
    let still = cloud(p.here * 34.0 + vec3<f32>(t * 0.05, t * 0.03, 0.0));
    let cold = vec3<f32>(0.74, 0.86, 1.05);
    let line = crack(p.split, 0.13, p.blur) * live;
    let light = cold * (p.full * (0.60 + 0.65 * still + 0.8 * band) + line * (0.12 + 0.5 * band));
    let face = 0.35 + 0.65 * clamp(dot(pbr.N, pbr.V), 0.0, 1.0);
    let spill = cold * (band * (0.25 + gray) * face * 0.34 * p.hold * (1.0 - p.full) + p.close * 0.075);
    var out: FragmentOutput;
    out.color = finish(pbr, currents(p, light) * inside.look.x + spill * inside.look.y);
    return out;
}

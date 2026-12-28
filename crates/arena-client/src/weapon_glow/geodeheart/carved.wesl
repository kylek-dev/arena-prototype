// Geodeheart set into a weapon's carving (`carved.rs`): gray rock has grown
// over the head, and the carving and the cracks have broken open on raw
// amethyst, each crystal looking its own way, lit from the bottom.
// `extra`: how far the cracks are awake (1 as made), how fast it changes, how
// much of the steel it takes over; the last unused.
import arena_client::weapon_glow::carving::{place, finish, cloud, awake, raised, crystal};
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
    let taken = clamp(inside.extra.z, 0.0, 1.0) * p.hold;
    let rock = cloud(p.here * 48.0) * 0.6 + cloud(p.here * 160.0) * 0.4;
    let open = max(p.full, smoothstep(0.50, 0.32, p.split) * live);
    let gem = crystal(p.here * 150.0);
    pbr.N = normalize(mix(raised(in, pbr.N, rock * 0.0022 * inside.look.z * p.hold), normalize(pbr.N + gem.xyz * 0.75), open));
    let crust = vec3<f32>(0.088, 0.086, 0.092) * (0.25 + 1.3 * rock) * mix(1.0, 0.45, smoothstep(0.75, 0.5, p.split) * live);
    pbr.material.base_color = vec4<f32>(mix(mix(p.steel, crust, taken * 0.9), vec3<f32>(0.045, 0.010, 0.11), open), 1.0);
    pbr.material.metallic *= (1.0 - open) * (1.0 - 0.9 * taken);
    pbr.material.perceptual_roughness = mix(mix(pbr.material.perceptual_roughness, 0.9, p.hold), 0.16, open);
    // Each crystal takes the light by how it looks at the eye.
    let turned = abs(dot(gem.xyz, pbr.V));
    let breath = 0.85 + 0.15 * sin(t * 0.8 + p.here.y * 20.0);
    let facet = 0.07 + 0.62 * pow(turned, 3.0) + 2.4 * pow(turned, 18.0);
    let rim = smoothstep(0.16, 0.0, gem.w);
    let violet = mix(vec3<f32>(0.30, 0.05, 0.85), vec3<f32>(0.85, 0.45, 1.15), clamp(turned * turned * 0.9 + rim * 0.3, 0.0, 1.0));
    let light = (violet * open * (facet * mix(0.6, 1.9, p.full) + 0.12 * rim) + vec3<f32>(0.62, 0.24, 1.15) * p.full * 0.85) * breath;
    let spill = vec3<f32>(0.12, 0.022, 0.26) * (p.close + 0.35 * smoothstep(1.0, 0.5, p.split) * live) * (1.0 - open);
    var out: FragmentOutput;
    out.color = finish(pbr, light * inside.look.x + spill * inside.look.y);
    return out;
}

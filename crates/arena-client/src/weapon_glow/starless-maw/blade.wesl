// Starless Maw: the blade (ADR 0200, `blade.rs`), black steel that light falls
// along, into one small hole in it. The steel is drawn in with it. Painting and
// data (R height, B fine threads) are laid along the way things fall.
// extra.x: where the hole is (0 the guard, 1 the point), extra.y: how large,
// in halves of the blade's width.
import arena_client::weapon_glow::light::lit as lit_by_scene;
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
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
// Half the blade's width, in strips along it (they are drawn out 1.9 times).
const HALVES: f32 = 11.9;
const COLD: vec3<f32> = vec3<f32>(0.80, 0.86, 1.0);

// How things fall toward the hole, as water runs to a drain between two
// walls: `z` from it, x along the blade, y across, the walls at y = -1 and 1.
// x: which stream (-1 to 1, going round); y: how long it still has to fall;
// zw: the way out from the hole there.
fn fall(z: vec2<f32>) -> vec4<f32> {
    let a = clamp(z.x * 1.5708, -20.0, 20.0);
    let b = z.y * 1.5708;
    let sh = sinh(a);
    let ch = cosh(a);
    let which = atan2(ch * sin(b), sh * cos(b));
    let out_way = vec2<f32>(sh * ch, sin(b) * cos(b));
    return vec4<f32>(which / 3.14159265, 0.5 * log(1e-4 + sh * sh + sin(b) * sin(b)), out_way / max(length(out_way), 1e-4));
}

fn wave(angle: f32, t: f32) -> f32 {
    return 0.5 * sin(angle * 3.0 + 1.1 - t) + 0.3 * sin(angle * 7.0 - 0.7 + t * 1.4) + 0.2 * sin(angle * 13.0 + 2.0);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // Every derivative first: browsers refuse one after a branch.
    let dx = dpdx(in.world_position.xyz);
    let dy = dpdy(in.world_position.xyz);
    let ux = dpdx(in.uv);
    let uy = dpdy(in.uv);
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

    // From the hole, in halves of the blade's width: along, across.
    let run = length(vec2<f32>(ux.y, uy.y)) / max(length(vec2<f32>(dpdx(in.uv_b.x), dpdy(in.uv_b.x))), 1e-6);
    let z = vec2<f32>((in.uv_b.x - inside.extra.x) * run * HALVES, in.uv_b.y);
    let pixel = 2.0 * length(vec2<f32>(ux.x, uy.x)) + 1e-5;
    let r = length(z);
    // A little larger on a long slim blade, or it is lost there.
    let hole = inside.extra.y * mix(1.0, 1.18, smoothstep(12.0, 18.0, run * HALVES));
    let t = globals.time;
    // Which way those run on the strip.
    let sa = select(-1.0, 1.0, ux.x * dpdx(in.uv_b.y) + uy.x * dpdy(in.uv_b.y) >= 0.0);
    let sb = select(-1.0, 1.0, ux.y * dpdx(in.uv_b.x) + uy.y * dpdy(in.uv_b.x) >= 0.0);
    let on_a = sa * across / max(length(across), 1e-6);
    let on_b = sb * along / max(length(along), 1e-6);

    // Its reach to either side: a third of the blade in all, and more.
    let reach = clamp(run * HALVES * 0.24, 1.7, 5.0);
    // The streams bend in over all of that, round the hole they turn.
    let slack = mix(1.0, max(reach / 1.1, 1.0), smoothstep(hole * 0.8, reach, abs(z.x)));
    let turn = 1.7 * exp(-1.4 * max(r - hole, 0.0)) * clamp(1.0 - z.y * z.y, 0.0, 1.0);
    let ct = cos(turn);
    let st = sin(turn);
    let q = vec2<f32>(z.x / slack, z.y);
    let zq = vec2<f32>(q.x * ct - q.y * st, q.x * st + q.y * ct);
    let way = fall(zq);
    let end = select(-1.0, 1.0, zq.x > 0.0);
    // The painting is laid along the streams: far off it lies straight, near
    // the hole all of it runs in.
    let lane = select((1.0 - abs(way.x)) * sign(way.x), way.x, zq.x > 0.0) * 2.0;
    let down = end * (way.y + 0.69) * 0.6366 * slack;
    let here = vec2<f32>(0.5 + sa * 0.5 * lane, in.uv.y + sb * (down - z.x) / HALVES);
    let crowd = clamp(1.0 / max(length(zq), 0.12), 1.0, 5.0);
    let gx = vec2<f32>(pixel * 0.5 * crowd, 0.0);
    let gy = vec2<f32>(0.0, pixel * crowd / HALVES);
    let top = textureSampleGrad(emissive_texture, emissive_sampler, here, gx, gy);
    let art = textureSampleGrad(base_color_texture, base_color_sampler, here, gx, gy).rgb;

    // The painting's own relief; from afar it is smooth.
    let texel = max(length(ux * TEXELS), length(uy * TEXELS));
    let near = smoothstep(7.0, 1.5, texel);
    let hop = 1.5 * crowd / TEXELS;
    let h = vec2<f32>(
        textureSampleGrad(emissive_texture, emissive_sampler, here + vec2<f32>(hop.x, 0.0), gx, gy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, here - vec2<f32>(hop.x, 0.0), gx, gy).r,
        textureSampleGrad(emissive_texture, emissive_sampler, here + vec2<f32>(0.0, hop.y), gx, gy).r
            - textureSampleGrad(emissive_texture, emissive_sampler, here - vec2<f32>(0.0, hop.y), gx, gy).r,
    );
    // The way out along a stream and the way over it, on the blade.
    let flow = normalize(vec2<f32>(way.z * ct + way.w * st, -way.z * st + way.w * ct) + vec2<f32>(1e-5, 0.0));
    let on_flow = on_b * flow.x + on_a * flow.y;
    let on_over = on_a * flow.x - on_b * flow.y;
    let near_hole = smoothstep(reach, hole, r);
    // Furrows down the streams, and the steel itself leaning in.
    let furrow = sin(lane * 9.0 + 2.0 * sin(lane * 4.0)) * near_hole * smoothstep(0.5, 1.2, reach * near_hole + 0.4) * near;
    pbr.N = normalize(normal - (on_over * sa * end * h.x + on_flow * sb * end * h.y) * 1.4 * inside.look.z * near
        - on_over * furrow * 0.34 - on_flow * near_hole * near_hole * 0.22);

    // Bright scratches: few, fine, broken; none beyond its reach.
    let du = vec2<f32>(pixel * 0.5 * crowd, 0.0);
    let dv = vec2<f32>(0.0, pixel * 0.25 * crowd);
    let line = textureSampleGrad(emissive_texture, emissive_sampler, vec2<f32>(fract(way.x), way.y * 0.16 + t * 0.09), du, dv).b;
    let fine = textureSampleGrad(emissive_texture, emissive_sampler, vec2<f32>(fract(way.x + 0.37), way.y * 0.22 + t * 0.14 + 0.4), du, dv).b;
    let there = near_hole * smoothstep(reach * 0.95, reach * 0.35, abs(z.x));
    let drawn = (smoothstep(0.10, 0.75, line) * 1.3 + smoothstep(0.15, 0.85, fine) * 0.6) * there * (0.5 + 2.2 * near_hole * near_hole);

    // The hole: flat and black, nothing in it.
    let angle = atan2(z.y, z.x);
    let edge = r - hole * (1.0 + 0.035 * wave(angle, 0.0));
    let soft = max(pixel, 0.012);
    let inside_it = smoothstep(soft, -soft, edge);
    // Close round it a thin ring of light, brighter on one side; outside that
    // a second, faint one, bent off the middle.
    let lit_side = 0.5 + 0.5 * sin(angle + 0.7 + 0.5 * sin(t * 0.8));
    // Light runs round it, a bright head and a long tail, once in 2 seconds.
    let behind = fract((angle + t * 3.0) / 6.2832);
    let runner = exp(-behind * 5.0) * smoothstep(0.0, 0.02, behind) + exp(-(1.0 - behind) * 40.0);
    // Torn open in two places, which creep on; one opens and shuts.
    let gap_a = abs(fract((angle - 2.3 + t * 0.35) / 6.2832) - 0.5) * 2.0;
    let gap_b = abs(fract((angle + 1.5 + t * 0.22) / 6.2832) - 0.5) * 2.0;
    let whole = smoothstep(0.17, 0.30, gap_a + 0.05 * wave(angle * 3.0, t))
        * smoothstep(0.02, 0.12, gap_b - 0.10 * sin(t * 1.1));
    let uneven = clamp(0.66 + 0.75 * wave(angle, t * 0.9), 0.15, 1.3);
    let thin = 0.005 + (0.008 * lit_side + 0.008 * runner) * uneven + pixel * 0.55;
    let off = edge - 0.022;
    let ring = exp(-(off / thin) * (off / thin)) * (0.03 + 1.0 * lit_side * lit_side * lit_side + 0.9 * runner) * uneven * uneven * whole * min(0.045 / thin, 1.0);
    let bent_at = hole * (1.40 - 0.20 * sin(angle + 0.2));
    let thin2 = 0.009 + pixel * 0.55;
    let bent = exp(-((r - bent_at) / thin2) * ((r - bent_at) / thin2)) * smoothstep(0.75, 0.1, lit_side) * smoothstep(0.25, 0.6, gap_b)
        * (0.5 + 0.5 * wave(angle, -t * 0.7)) * min(0.03 / thin2, 1.0);

    // Gray steel that darkens the nearer it comes.
    let side = abs(in.uv_b.y);
    let bevel = smoothstep(0.72, 0.84, side);
    let fall_off = clamp((length(vec2<f32>(z.x, z.y * 0.7)) - hole) / (reach - hole), 0.0, 1.0);
    let drained = mix(0.07, 1.0, fall_off);
    // Drawn out it is all streaks, bright and black.
    let streaks = pow(max(art * 6.5, vec3<f32>(0.02)), vec3<f32>(1.0 + 1.6 * near_hole)) / 6.5 * (1.0 + 0.45 * furrow);
    pbr.material.base_color = vec4<f32>(streaks * vec3<f32>(0.94, 0.98, 1.06) * mix(1.0, 1.35, bevel) * drained, 1.0);
    pbr.material.metallic = 0.85;
    pbr.material.perceptual_roughness = clamp(mix(0.50, 0.38, bevel) - 0.5 * (top.r - 0.5) + 0.2 * near_hole, 0.28, 0.8);
    let lit = lit_by_scene(pbr);
    let shut = 1.0 - inside_it;
    // Its color goes first.
    let steel = mix(vec3<f32>(dot(lit.rgb, vec3<f32>(0.25, 0.65, 0.10))) * vec3<f32>(0.95, 0.99, 1.08), lit.rgb, smoothstep(0.2, 0.9, fall_off));
    let light = COLD * (drawn * shut * smoothstep(hole, hole * 1.15, r) + ring * 5.0 + bent * 0.6);

    var out: FragmentOutput;
    out.color = vec4<f32>(steel * shut * mix(0.45, 1.0, sqrt(fall_off)) + light * inside.look.x, 1.0);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}

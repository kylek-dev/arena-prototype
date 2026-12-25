// The moving parts of the hub's stations (ADR 0193, `stations.rs`): the
// mirror's glass and what is molten in the forge. Numbers and one colour
// map, no storage buffer or copy of the scene, so WebGPU and WebGL2 show
// the same.
import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Glow {
    // w: 0 glass, 1 embers.
    deep: vec4<f32>,
    light: vec4<f32>,
    sky: vec4<f32>,
    // x: how lit it is for a player in reach.
    state: vec4<f32>,
};

@group(3) @binding(0) var<uniform> glow: Glow;
@group(3) @binding(1) var colour_texture: texture_2d<f32>;
@group(3) @binding(2) var colour_sampler: sampler;

// In integers, as water.wesl's: one in floats drifts as the clock runs.
fn cell(x: i32, y: i32) -> f32 {
    var h = (bitcast<u32>(x) * 0x8da6b343u) ^ (bitcast<u32>(y) * 0xd8163841u);
    h = (h ^ (h >> 13u)) * 0x9e3779b1u;
    h = h ^ (h >> 16u);
    return f32(h & 0xffffu) / 65535.0;
}

fn noise(p: vec2<f32>) -> f32 {
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(cell(i.x, i.y), cell(i.x + 1, i.y), u.x),
        mix(cell(i.x, i.y + 1), cell(i.x + 1, i.y + 1), u.x),
        u.y,
    );
}

fn clouds(p: vec2<f32>) -> f32 {
    return noise(p) * 0.55 + noise(p * 2.1 + 7.3) * 0.3 + noise(p * 4.3 + 19.1) * 0.15;
}

// Obsidian: nearly black, a cold sky sliding over it as the camera moves,
// and something slow and violet far behind it. `uv` runs 0 to 1 across the
// glass and from its foot up.
fn glass(uv: vec2<f32>, normal: vec3<f32>, to_eye: vec3<f32>) -> vec3<f32> {
    let t = globals.time;
    let lit = glow.state.x;
    // Seen deeper than the surface: shifted against the eye.
    let side = normalize(cross(vec3(0.0, 1.0, 0.0), normal));
    let shift = vec2(dot(to_eye, side), to_eye.y) / max(dot(to_eye, normal), 0.25);
    let at = vec2(uv.x, uv.y * 2.2);
    let far = at * 2.4 - shift * 0.55;
    let bend = vec2(clouds(far + vec2(0.0, -t * 0.05)), clouds(far + vec2(5.2, t * 0.04)));
    let mist = clouds(far * 0.9 + bend * 1.9 + vec2(t * 0.02, -t * 0.07));
    let veil = smoothstep(0.48, 0.82, mist);
    // Gathered low and along the frame, the middle left dark.
    let frame = smoothstep(0.18, 0.5, abs(uv.x - 0.5)) * 0.5 + 0.22;
    let low = 1.0 - smoothstep(0.0, 0.75, uv.y);
    var colour = glow.deep.rgb;
    colour += glow.light.rgb * veil * (frame + low * 0.35) * (0.55 + 0.9 * lit);
    // The polished face over it.
    let mirrored = reflect(-to_eye, normal);
    let wave = (clouds(at * 1.3 + 3.0) - 0.5) * 0.25;
    let sky = smoothstep(-0.05, 0.75, mirrored.y + wave);
    let facing = max(dot(to_eye, normal), 0.0);
    let fresnel = 0.05 + 0.55 * pow(1.0 - facing, 4.0);
    colour += glow.sky.rgb * sky * fresnel;
    // A long flaw catching light as the view turns.
    let streak = abs(fract(uv.x * 0.8 + uv.y * 0.55 + shift.x * 0.35) - 0.5);
    colour += glow.sky.rgb * smoothstep(0.035, 0.0, streak) * 0.035;
    return colour;
}

// Laid over the model's own faces where its colour map paints them molten:
// deep red in the cracks to yellow where it is palest, breathing slowly.
fn embers(uv: vec2<f32>, at: vec3<f32>) -> vec4<f32> {
    let own = textureSample(colour_texture, colour_sampler, uv).rgb;
    let hot = smoothstep(0.18, 0.5, own.r) * smoothstep(0.12, 0.35, own.r - own.b);
    let t = globals.time;
    let slow = clouds(vec2(at.x + at.z, at.y * 1.6 - t * 0.12) * 3.2 + vec2(t * 0.06, 0.0));
    let breath = 0.5 + 0.9 * smoothstep(0.25, 0.75, slow);
    let pale = smoothstep(0.08, 0.6, own.g);
    let heat = mix(glow.sky.rgb * 0.9, glow.light.rgb * 2.4, pale * pale) * own.r;
    return vec4(heat * breath * (1.25 + 0.5 * glow.state.x), 0.9) * hot;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    var uv = vec2(0.0);
@if(VERTEX_UVS_A)
    uv = in.uv;
    if glow.deep.w > 0.5 {
        return embers(uv, in.world_position.xyz);
    }
    let to_eye = normalize(view.world_position.xyz - in.world_position.xyz);
    var normal = normalize(in.world_normal);
    if dot(normal, to_eye) < 0.0 {
        normal = -normal;
    }
    return vec4(glass(uv, normal, to_eye), 1.0);
}

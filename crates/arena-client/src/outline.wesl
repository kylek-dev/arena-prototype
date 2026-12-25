// The light round a thing that can be used (ADR 0193; `outline.rs`): the
// thing drawn again, a few times, each a little wider on the screen. All of
// a drawing lies at one depth, the middle of the thing, so each pixel takes
// the first ring that reaches it and none twice, and no fold of the thing
// shows: a clean silhouette. The first drawing is the thing itself, with
// depth and no colour, which keeps the rings off it. What stands before
// the thing hides them. No texture, storage or depth read: WebGPU and
// WebGL2 show the same. The result is premultiplied.
import bevy_pbr::render::mesh_functions::{get_world_from_local, get_tag, mesh_normal_local_to_world};
import bevy_pbr::render::mesh_view_bindings::view;

struct Ring {
    // Its colour (linear) and how much it covers.
    light: vec4<f32>,
    // x: how far out it reaches (px on a screen 1080 px high).
    size: vec4<f32>,
};

@group(3) @binding(0) var<uniform> ring: Ring;

struct Vertex {
    @builtin(instance_index) instance: u32,
    // From the thing's middle.
    @location(0) position: vec3<f32>,
    // The mean of the faces that meet here, so no edge opens.
    @location(1) normal: vec3<f32>,
};

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(flat) depth: f32,
    @location(1) @interpolate(flat) level: f32,
};

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let model = get_world_from_local(v.instance);
    var out: VertexOutput;
    out.clip = view.clip_from_world * model * vec4<f32>(v.position, 1.0);
    let normal = mesh_normal_local_to_world(v.normal, v.instance);
    let across = (view.clip_from_world * vec4<f32>(normal, 0.0)).xy * view.viewport.zw;
    let way = across / max(length(across), 1e-5);
    let reach = ring.size.x * max(view.viewport.w / 1080.0, 0.75);
    out.clip = vec4<f32>(
        out.clip.xy + way * reach * 2.0 / view.viewport.zw * out.clip.w,
        out.clip.zw,
    );
    let middle = view.clip_from_world * vec4<f32>(model[3].xyz, 1.0);
    out.depth = clamp(middle.z / middle.w, 0.0, 1.0);
    out.level = f32(get_tag(v.instance)) / 255.0;
    return out;
}

struct FragmentOutput {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    var out: FragmentOutput;
    let cover = ring.light.a * in.level;
    out.colour = vec4<f32>(ring.light.rgb * cover, cover);
    out.depth = in.depth;
    return out;
}

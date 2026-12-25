// Exact shapes on the Proving Ground's floor (ADR 0194, `marks.rs`): each
// quad works out how far a pixel is from its shape's edge. No loop, no
// storage buffer and one small texture (the lettering), so WebGPU and
// WebGL2 show the same. The result is premultiplied.
import bevy_pbr::render::mesh_functions::get_world_from_local;
import bevy_pbr::render::mesh_view_bindings::view;

@group(3) @binding(0) var letters: texture_2d<f32>;
@group(3) @binding(1) var letters_sampler: sampler;
// Where the player stands: x and z in metres.
@group(3) @binding(2) var<uniform> player: vec4<f32>;

struct Vertex {
    @builtin(instance_index) instance: u32,
    @location(0) position: vec3<f32>,
    // Metres in the shape's own frame, or a place in the lettering.
    @location(1) place: vec2<f32>,
    // Its kind, its two numbers (`Form::parts`), the length of its dashes.
    @location(2) form: vec4<f32>,
    // How much of it is filled, and its outline's width in metres; a grid's
    // two strengths.
    @location(3) style: vec2<f32>,
    @location(4) color: vec4<f32>,
    // A place and how near it the player must be; 0 always
    // shows, and below 0 it must be away.
    @location(5) near: vec3<f32>,
};

struct VertexOutput {
    @builtin(position) clip: vec4<f32>,
    @location(0) place: vec2<f32>,
    @location(1) @interpolate(flat) form: vec4<f32>,
    @location(2) @interpolate(flat) style: vec2<f32>,
    @location(3) @interpolate(flat) color: vec4<f32>,
};

@vertex
fn vertex(in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let at = get_world_from_local(in.instance) * vec4(in.position, 1.0);
    out.clip = view.clip_from_world * at;
    out.place = in.place;
    out.form = in.form;
    out.style = in.style;
    var shown = 1.0;
    let reach = abs(in.near.z);
    if reach > 0.0 {
        shown = smoothstep(reach * 0.75, reach, distance(in.near.xy, player.xy));
        shown = select(shown, 1.0 - shown, in.near.z > 0.0);
    }
    out.color = vec4(in.color.rgb, in.color.a * shown);
    if shown <= 0.0 {
        // All its corners in one point: nothing to draw.
        out.clip = vec4(0.0, 0.0, 0.0, 1.0);
    }
    return out;
}

// Lines `width` wide every `gap` metres, as an even tone where they are
// closer together than pixels: no shimmer, no moire.
fn lines(at: vec2<f32>, wide: vec2<f32>, gap: f32, width: f32) -> f32 {
    let deriv = wide / gap;
    let line = width / gap;
    let drawn = clamp(vec2(line), deriv, vec2(0.5));
    let soft = deriv * 1.5;
    let away = 1.0 - abs(fract(at / gap) * 2.0 - 1.0);
    var ink = 1.0 - smoothstep(drawn - soft, drawn + soft, away);
    ink *= clamp(line / drawn, vec2(0.0), vec2(1.0));
    ink = mix(ink, vec2(line), clamp(deriv * 2.0 - 1.0, vec2(0.0), vec2(1.0)));
    return mix(ink.x, 1.0, ink.y);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let at = in.place;
    let wide = fwidth(at);
    let letter = textureSample(letters, letters_sampler, at).r;
    let kind = i32(in.form.x + 0.5);
    let far = length(at);
    // The signed distance to the edge, negative inside (`Form::edge`).
    var edge = far - in.form.y;
    // Along an arc's line, past its ends: outside.
    var cut = -1.0;
    if kind == 2 {
        let turn = abs(atan2(at.x, at.y));
        cut = (turn - in.form.z) * far;
    } else if kind == 3 {
        edge = max(edge, abs(at.x) * cos(in.form.z) - at.y * sin(in.form.z));
    } else if kind == 4 {
        edge = max(max(-at.y, at.y - in.form.y), abs(at.x) - in.form.z * 0.5);
    }
    if in.form.w > 0.0 {
        // Dashes along a line, or both ways round from an arc's middle.
        let run = select(abs(atan2(at.x, at.y)) * in.form.y, at.y, kind == 4);
        let dash = in.form.w;
        cut = max(cut, (abs(fract(run / (2.0 * dash)) - 0.5) - 0.25) * 2.0 * dash);
    }
    let soft = max(fwidth(edge), 0.0001);
    let cut_soft = max(fwidth(cut), 0.0001);
    let letter_soft = max(fwidth(letter), 0.0001);

    if kind == 0 {
        var fine = lines(at, wide, 1.0, 0.018) * in.style.x;
        if in.form.z > 0.0 {
            let away = distance(at, vec2(player.x, -player.y));
            fine *= 1.0 - smoothstep(in.form.z * 0.4, in.form.z, away);
        }
        let ink = max(fine, lines(at, wide, 5.0, 0.07) * in.style.y) * in.color.a;
        return vec4(in.color.rgb * ink, ink);
    }
    if kind == 5 {
        let ink = smoothstep(0.5 - letter_soft, 0.5 + letter_soft, letter) * in.color.a;
        return vec4(in.color.rgb * ink, ink);
    }
    // Never thinner than a pixel, but fainter instead.
    let band = max(in.style.y, soft);
    let inside = 1.0 - smoothstep(-0.5 * soft, 0.5 * soft, edge);
    let line = inside
        * smoothstep(-0.5 * soft, 0.5 * soft, edge + band)
        * clamp(in.style.y / band, 0.35, 1.0);
    let kept = 1.0 - smoothstep(-0.5 * cut_soft, 0.5 * cut_soft, cut);
    let ink = max(line, inside * in.style.x) * kept * in.color.a;
    return vec4(in.color.rgb * ink, ink);
}

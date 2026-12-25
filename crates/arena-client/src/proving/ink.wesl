// Exact shapes on the Proving Ground's floor (ADR 0194, `marks.rs`): each
// quad works out how far a pixel is from its shape's edge. No loop, no
// storage buffer and one small texture (the lettering), so WebGPU and
// WebGL2 show the same. The result is premultiplied.
import bevy_pbr::render::mesh_functions::get_world_from_local;
import bevy_pbr::render::mesh_view_bindings::view;

@group(3) @binding(0) var letters: texture_2d<f32>;
@group(3) @binding(1) var letters_sampler: sampler;

struct Vertex {
    @builtin(instance_index) instance: u32,
    @location(0) position: vec3<f32>,
    // Metres in the shape's own frame, or a place in the lettering.
    @location(1) place: vec2<f32>,
    // Its kind, its two numbers (`Form::parts`), the length of its dashes.
    @location(2) form: vec4<f32>,
    // How much of it is filled, and its outline's width in metres.
    @location(3) style: vec2<f32>,
    @location(4) color: vec4<f32>,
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
    out.color = in.color;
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

fn hash(cell: vec2<i32>) -> f32 {
    var h = (u32(cell.x) * 0x9E3779B1u) ^ (u32(cell.y) * 0x85EBCA77u);
    h = (h ^ (h >> 15u)) * 0x2C1B3C6Du;
    h = (h ^ (h >> 12u)) * 0x297A2D39u;
    return f32((h ^ (h >> 15u)) >> 8u) / 16777215.0;
}

fn noise(at: vec2<f32>) -> f32 {
    let cell = vec2<i32>(floor(at));
    let part = fract(at);
    let ease = part * part * (3.0 - 2.0 * part);
    return mix(
        mix(hash(cell), hash(cell + vec2(1, 0)), ease.x),
        mix(hash(cell + vec2(0, 1)), hash(cell + vec2(1, 1)), ease.x),
        ease.y,
    );
}

// How much the stone is darkened here, 0 to 1: each five-metre square its
// own tone and wide stains, so its texture is never seen to repeat.
fn stain(at: vec2<f32>) -> f32 {
    let square = hash(vec2<i32>(floor(at / 5.0)) + vec2(900, 300));
    return square * 0.2 + noise(at * 0.23 + 40.0) * 0.26;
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
        let fine = lines(at, wide, 1.0, 0.018);
        let strong = lines(at, wide, 5.0, 0.07);
        let ink = max(fine * 0.2, strong * 0.75) * in.color.a;
        let dark = stain(at);
        // The stains darken the floor below; the lines lie over them.
        return vec4(in.color.rgb * ink, 1.0 - (1.0 - dark) * (1.0 - ink));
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

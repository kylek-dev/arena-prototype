// What every `carved.wesl` needs: clouds in the weapon's own space, which know
// no seam, and the cracks of its map.

fn chance(p: vec3<f32>) -> f32 {
    var q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn lump(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let e = vec2<f32>(0.0, 1.0);
    return mix(
        mix(mix(chance(i), chance(i + e.yxx), u.x), mix(chance(i + e.xyx), chance(i + e.yyx), u.x), u.y),
        mix(mix(chance(i + e.xxy), chance(i + e.yxy), u.x), mix(chance(i + e.xyy), chance(i + e.yyy), u.x), u.y),
        u.z,
    );
}

// 0 to 1, mostly about a half.
fn cloud(p: vec3<f32>) -> f32 {
    return (lump(p) * 4.0 + lump(p * 2.03 + 7.1) * 2.0 + lump(p * 4.11 + 3.7)) / 7.0;
}

// 1 in a crack of the map's `far` from one, `wide` of what it knows; never
// thinner than the picture can show (`blur`), only fainter.
fn crack(far: f32, wide: f32, blur: f32) -> f32 {
    let w = max(wide, blur * 1.6);
    return smoothstep(w, 0.0, far) * min(1.0, wide / w + 0.25);
}

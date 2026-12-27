//! Original hand-painted-style sky, rendered offline into a vertically stacked
//! cubemap PNG (+X, −X, +Y, −Y, +Z, −Z faces, top to bottom). Painting at high
//! resolution here keeps startup free of procedural work in the browser.
//!
//! The look follows the art direction: a warm horizon under a saturated blue
//! zenith, a soft sun glow, and large banded clouds with painted light — flat
//! lit bodies, cool undersides and bright sun-side crowns — rather than
//! photographic detail.

use arena_palette::{self as palette, Swatch};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct V3(pub f32, pub f32, pub f32);

impl V3 {
    /// A palette swatch in sRGB; every painted anchor below is one.
    const fn of(swatch: Swatch) -> Self {
        let [r, g, b] = swatch.srgb();
        V3(r, g, b)
    }
    fn dot(self, o: Self) -> f32 {
        self.0 * o.0 + self.1 * o.1 + self.2 * o.2
    }
    fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    pub fn normalize(self) -> Self {
        let l = self.len();
        V3(self.0 / l, self.1 / l, self.2 / l)
    }
    fn lerp(self, o: Self, t: f32) -> Self {
        V3(
            self.0 + (o.0 - self.0) * t,
            self.1 + (o.1 - self.1) * t,
            self.2 + (o.2 - self.2) * t,
        )
    }
    fn scale(self, s: f32) -> Self {
        V3(self.0 * s, self.1 * s, self.2 * s)
    }
}

/// Direction through a texel of cube face `face` (+X, −X, +Y, −Y, +Z, −Z), for
/// `u`, `v` in −1..1 with `v` increasing down the image (wgpu convention).
pub fn direction(face: usize, u: f32, v: f32) -> V3 {
    match face {
        0 => V3(1.0, -v, -u),
        1 => V3(-1.0, -v, u),
        2 => V3(u, 1.0, v),
        3 => V3(u, -1.0, -v),
        4 => V3(u, -v, 1.0),
        _ => V3(-u, -v, -1.0),
    }
    .normalize()
}

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343)
        ^ (y as u32).wrapping_mul(0xD816_3841)
        ^ seed.wrapping_mul(0xCB1A_B31F);
    h ^= h >> 13;
    h = h.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 16;
    (h & 0x00FF_FFFF) as f32 / 0x0100_0000 as f32
}

fn value_noise(x: f32, y: f32, seed: u32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (xi, yi) = (ix as i32, iy as i32);
    let a = hash(xi, yi, seed);
    let b = hash(xi + 1, yi, seed);
    let c = hash(xi, yi + 1, seed);
    let d = hash(xi + 1, yi + 1, seed);
    a + (b - a) * sx + (c - a) * sy + (a - b - c + d) * sx * sy
}

/// Fractal noise in 0..1 with a rotation between octaves to hide the grid.
fn fbm(mut x: f32, mut y: f32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amplitude, mut total) = (0.0, 0.5, 0.0);
    for octave in 0..octaves {
        sum += value_noise(x, y, seed + octave) * amplitude;
        total += amplitude;
        (x, y) = (x * 1.6 - y * 1.2 + 17.0, x * 1.2 + y * 1.6 + 5.0);
        amplitude *= 0.5;
    }
    sum / total
}

pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Direction toward the sun: the default key light (pitch 51.5°, yaw −31.5°)
/// reversed, lowered so the glow sits in the band visible over the venue.
pub fn sun() -> V3 {
    let (pitch, yaw) = (51.5_f32.to_radians(), (-31.5_f32).to_radians());
    // Bevy Quat::from_euler(XYZ, −pitch, yaw, 0) applied to +Z.
    let toward = V3(yaw.sin(), pitch.sin() * yaw.cos(), pitch.cos() * yaw.cos());
    V3(toward.0, toward.1.clamp(0.3, 0.55), toward.2).normalize()
}

/// Cloudless sky: gradient, brushed wash and sun glow.
fn clear(dir: V3, sun: V3) -> V3 {
    let zenith = V3::of(palette::SKY_3);
    let upper = V3::of(palette::SKY_5);
    let horizon = V3::of(palette::SAND_7);
    let below = V3::of(palette::STONE_5);
    let up = dir.1;
    let mut color = if up >= 0.0 {
        horizon
            .lerp(upper, smoothstep(0.0, 0.3, up))
            .lerp(zenith, smoothstep(0.3, 0.98, up))
    } else {
        horizon.lerp(below, smoothstep(0.0, 0.15, -up))
    };
    // Broad, brushy variation in the clear sky so it never reads as a flat
    // digital gradient.
    let wash = fbm(dir.0 * 2.0 + 3.0, dir.2 * 2.0 + dir.1, 3, 91) - 0.5;
    color = color.lerp(V3::of(palette::ARCANE_4), (wash * 0.18).max(0.0));
    color = color.lerp(V3::of(palette::SKY_5), (-wash * 0.15).max(0.0));
    let facing = dir.dot(sun).max(0.0);
    color = color.lerp(
        V3::of(palette::SAND_8),
        facing.powf(48.0) * 0.75 + facing.powf(6.0) * 0.16,
    );
    color
}

/// The painted sky colour (sRGB 0..1) along unit `dir`.
pub fn paint(dir: V3, sun: V3) -> V3 {
    let up = dir.1;
    let facing = dir.dot(sun).max(0.0);
    let mut color = clear(dir, sun);
    if up > 0.0 {
        // A flat cloud deck so clouds shrink and crowd toward the horizon.
        let k = 1.5 / (up + 0.1);
        let (x, y) = (dir.0 * k, dir.2 * k);
        // Domain warp gives the swirling, brushed outlines of painted clouds.
        let wx = fbm(x * 0.5 + 11.0, y * 0.5, 2, 7) - 0.5;
        let wy = fbm(x * 0.5, y * 0.5 + 23.0, 2, 13) - 0.5;
        let (x, y) = (x + wx * 0.55, y + wy * 0.55);
        let shape = fbm(x, y, 6, 1);
        let fade = smoothstep(0.03, 0.25, up);
        let cover = smoothstep(0.50, 0.555, shape) * fade;
        // Light comes from the sun side: compare with the shape displaced away
        // from the sun to find lit and shadowed rims, then band them.
        let (sx, sy) = (sun.0 * 0.22, sun.2 * 0.22);
        let lit = shape - fbm(x - sx, y - sy, 6, 1);
        let shadow_band = smoothstep(-0.005, -0.03, lit);
        let rim_band = smoothstep(0.012, 0.035, lit);
        let body = V3::of(palette::NIGHT_12);
        let shadow = V3::of(palette::ARCANE_6);
        let rim = V3::of(palette::SAND_8);
        let mut cloud = body.lerp(shadow, shadow_band * 0.85);
        cloud = cloud.lerp(rim, rim_band);
        // Interior depth: thicker cores are slightly cooler, like a painter's
        // second value under the lit crown.
        let core = smoothstep(0.6, 0.75, shape);
        cloud = cloud.lerp(V3::of(palette::SKY_7), core * (1.0 - rim_band) * 0.4);
        // Warm the clouds near the sun.
        cloud = cloud.lerp(V3::of(palette::SAND_8), facing.powf(8.0) * 0.4);
        color = color.lerp(cloud, cover * 0.95);
        // A few high, thin brushed streaks above the deck.
        let streak = fbm(x * 0.35 + 40.0, y * 2.2, 4, 31);
        let wisps = smoothstep(0.66, 0.76, streak) * fade * (1.0 - cover) * 0.22;
        color = color.lerp(V3::of(palette::SKY_8), wisps);
    }
    V3(
        color.0.clamp(0.0, 1.0),
        color.1.clamp(0.0, 1.0),
        color.2.clamp(0.0, 1.0),
    )
}

/// The arena's sky: [`paint`] under its own sun.
pub fn paint_day(dir: V3) -> V3 {
    paint(dir, sun())
}

/// Direction toward the hub's low sun, which `assets/hub/look.json`'s key
/// light comes from: in the west-south-west, just over the ridges.
pub fn dusk_sun() -> V3 {
    let (pitch, yaw) = (40.0_f32.to_radians(), (-55.0_f32).to_radians());
    let toward = V3(yaw.sin(), pitch.sin() * yaw.cos(), pitch.cos() * yaw.cos());
    V3(toward.0, 0.1, toward.2).normalize()
}

/// How high the `layer`th ridge stands (the sine of its height over the
/// horizon) in the direction `x`, `z`: broad shoulders with a few broken
/// peaks, never as high as the minster's spires stand from the court.
fn ridge(x: f32, z: f32, layer: u32) -> f32 {
    let l = (x * x + z * z).sqrt().max(1e-4);
    let (x, z) = (x / l, z / l);
    let step = 2.2 + 1.5 * layer as f32;
    let seed = 211 + 17 * layer;
    let broad = fbm(x * step + 9.0, z * step - 4.0, 3, seed);
    // Folded noise: sharp crests, wide valleys.
    let fold = 1.0 - (2.0 * fbm(x * step * 2.7, z * step * 2.7 + 31.0, 5, seed + 7) - 1.0).abs();
    let base = [0.050, 0.022, -0.012][layer as usize];
    let rise = [0.085, 0.062, 0.050][layer as usize];
    base + rise * (0.55 * smoothstep(0.35, 0.7, broad) + 0.45 * (fold - 0.62) * 1.6)
}

/// The hub's dusk (ADR 0195) along unit `dir`, sRGB 0..1: a dark blue sky
/// with an ember band low in the west, long clouds lit from beneath, far
/// ridges sunk in mist and, under the horizon, the mist sea the close's crag
/// stands in.
pub fn paint_dusk(dir: V3) -> V3 {
    let up = dir.1;
    let sun = dusk_sun();
    let flat = {
        let l = (dir.0 * dir.0 + dir.2 * dir.2).sqrt().max(1e-4);
        (dir.0 * sun.0 + dir.2 * sun.2) / l / (sun.0 * sun.0 + sun.2 * sun.2).sqrt()
    };
    // 1 toward the sunset, 0 opposite it.
    let west = smoothstep(-0.9, 1.0, flat);
    let facing = dir.dot(sun).max(0.0);
    // The band over the horizon: ember and gold in the west, dusty violet
    // away from it.
    let low = V3::of(palette::OBSIDIAN_9)
        .lerp(V3::of(palette::SAND_4), smoothstep(0.25, 0.75, west))
        .lerp(V3::of(palette::EMBER_5), smoothstep(0.6, 1.0, west) * 0.55)
        .lerp(V3::of(palette::GOLD_4), facing.powf(20.0) * 0.6);
    let middle = V3::of(palette::NIGHT_7).lerp(V3::of(palette::STONE_2), west * 0.75);
    let high = V3::of(palette::NIGHT_3).lerp(V3::of(palette::SKY_1), 0.45);
    let climb = up.max(0.0);
    let mut color = low
        .lerp(middle, smoothstep(0.02, 0.30, climb))
        .lerp(high, smoothstep(0.18, 0.80, climb));
    let wash = fbm(dir.0 * 2.0 + 3.0, dir.2 * 2.0 + dir.1 * 3.0, 4, 91) - 0.5;
    color = color.lerp(V3::of(palette::NIGHT_2), (wash * 0.7).clamp(0.0, 0.3));
    if up > 0.0 {
        // Long torn banks, drawn out along the horizon and warped.
        let k = 1.2 / (climb + 0.16);
        let (x, y) = (dir.0 * k, dir.2 * k);
        let wx = fbm(x * 0.6 + 11.0, y * 0.6, 3, 57) - 0.5;
        let wy = fbm(x * 0.6, y * 0.6 + 23.0, 3, 63) - 0.5;
        let (x, y) = (x * 0.8 + y * 0.35 + wx * 1.1, y * 1.5 - x * 0.5 + wy * 1.1);
        let shape = fbm(x, y, 6, 51);
        let fade = smoothstep(0.02, 0.16, up);
        let cover = smoothstep(0.47, 0.64, shape) * fade;
        // Lit from below and from the sunset's side.
        let lit = shape - fbm(x - sun.0 * 0.3, y - sun.2 * 0.3, 6, 51);
        let body = V3::of(palette::NIGHT_4).lerp(V3::of(palette::OBSIDIAN_7), 0.5 + 0.3 * west);
        let glow = V3::of(palette::NIGHT_8)
            .lerp(V3::of(palette::EMBER_4), 0.5 * west)
            .lerp(V3::of(palette::GOLD_4), facing.powf(5.0) * 0.6);
        let warm = smoothstep(-0.02, 0.09, lit) * (1.0 - smoothstep(0.25, 0.75, up));
        let cloud = body.lerp(glow, warm * (0.18 + 0.75 * west * west));
        color = color.lerp(cloud, cover * 0.88);
    }
    // A veil of mist over the feet of the sky, brighter toward the sunset.
    let mist = V3::of(palette::OBSIDIAN_8)
        .lerp(V3::of(palette::NIGHT_9), 0.45)
        .lerp(V3::of(palette::WOOD_3), smoothstep(0.55, 1.0, west) * 0.42);
    color = color.lerp(mist, (1.0 - smoothstep(-0.01, 0.10, up)) * 0.55);
    // Ridges, the far ones paler, each fading into the mist at its foot.
    for layer in 0..3 {
        let top = ridge(dir.0, dir.2, layer);
        let foot = top - [0.055, 0.050, 0.060][layer as usize];
        let rock = V3::of(palette::NIGHT_4).lerp(mist, [0.80, 0.62, 0.42][layer as usize]);
        let inside = smoothstep(top + 0.0012, top - 0.0012, up);
        let sunk = smoothstep(foot, top, up);
        color = color.lerp(mist.lerp(rock, sunk), inside);
    }
    if up < 0.0 {
        // The mist sea: long slow billows, deepening to blue-black below.
        let k = 1.0 / (0.09 - up);
        let (x, y) = (dir.0 * k, dir.2 * k);
        let billow = fbm(x * 0.55 + 7.0, y * 0.55, 5, 71);
        let crest = smoothstep(0.42, 0.66, billow);
        let sea = V3::of(palette::NIGHT_5)
            .lerp(mist, 0.35 + 0.55 * crest)
            .lerp(V3::of(palette::NIGHT_2), smoothstep(0.12, 0.85, -up) * 0.75);
        color = color.lerp(sea, smoothstep(0.0, 0.05, -up));
    }
    V3(
        color.0.clamp(0.0, 1.0),
        color.1.clamp(0.0, 1.0),
        color.2.clamp(0.0, 1.0),
    )
}

/// The Drowned Cathedral's sky along unit `dir`, sRGB 0..1: heavy cloud from
/// edge to edge, blue-grey, torn in long banks and paler low in the west,
/// where the light over the map comes from. No sun, no lightning. Under the
/// horizon lies the grey flood, lost in rain.
pub fn paint_storm(dir: V3) -> V3 {
    let up = dir.1;
    let climb = up.max(0.0);
    let across = (dir.0 * dir.0 + dir.2 * dir.2).sqrt().max(1e-4);
    // 1 in the west, 0 in the east; straight up it is neither.
    let west = smoothstep(-0.8, 1.0, -dir.0 / across * across.min(1.0).sqrt());
    let low =
        V3::of(palette::NIGHT_9).lerp(V3::of(palette::STONE_6), smoothstep(0.35, 1.0, west) * 0.75);
    let high = V3::of(palette::NIGHT_7).lerp(V3::of(palette::NIGHT_9), 0.2 + 0.4 * west);
    let mut color = low.lerp(high, smoothstep(0.0, 0.45, climb));
    if up > -0.02 {
        // Two decks: a broad one that never opens, and lower torn rags under
        // it that run with the wind, out of the west.
        let k = 2.0 / (climb + 0.17);
        let (flat_x, flat_y) = (dir.0 * k, dir.2 * k);
        let wx = fbm(flat_x * 0.5 + 3.0, flat_y * 0.5, 3, 131) - 0.5;
        let wy = fbm(flat_x * 0.5, flat_y * 0.5 + 19.0, 3, 137) - 0.5;
        // Bent only a little, the rags less: more folds the noise over
        // itself, which shows as rings one inside the other.
        let (x, y) = (flat_x + wx * 0.6, flat_y + wy * 0.6);
        let fade = smoothstep(0.0, 0.14, up);
        let deck = fbm(x * 0.55, y * 0.75, 6, 141);
        let belly = smoothstep(0.40, 0.68, deck);
        let dark = V3::of(palette::NIGHT_4).lerp(V3::of(palette::NIGHT_6), 0.2 + 0.6 * west);
        color = color.lerp(dark, belly * (0.45 + 0.4 * fade));
        // The edges that face the pale west are a little lighter.
        let edge = deck - fbm(x * 0.55 + 0.16, y * 0.75, 6, 141);
        let pale = V3::of(palette::NIGHT_10).lerp(V3::of(palette::STONE_6), 0.5 * west);
        color = color.lerp(
            pale,
            smoothstep(0.01, 0.09, edge) * (0.12 + 0.38 * west) * fade,
        );
        let (x, y) = (flat_x + wx * 0.3, flat_y + wy * 0.3);
        let rags = fbm(x * 0.9 + 40.0, y * 1.5, 6, 151);
        let torn = smoothstep(0.52, 0.70, rags) * smoothstep(0.03, 0.2, up);
        let rag = V3::of(palette::NIGHT_4).lerp(V3::of(palette::NIGHT_8), 0.2 + 0.5 * west);
        color = color.lerp(rag, torn * 0.6);
    }
    // Rain hangs over the horizon and takes the feet of the clouds.
    let veil =
        V3::of(palette::NIGHT_9).lerp(V3::of(palette::STONE_6), smoothstep(0.4, 1.0, west) * 0.6);
    let curtain = fbm(dir.0 / across * 5.0, dir.2 / across * 5.0 + 7.0, 3, 161);
    let reach = 0.10 + 0.14 * curtain;
    color = color.lerp(veil, (1.0 - smoothstep(-0.01, reach, up)) * 0.85);
    if up < 0.0 {
        let k = 1.0 / (0.06 - up);
        let swell = fbm(dir.0 * k * 0.8 + 5.0, dir.2 * k * 0.8, 5, 171);
        let flood = V3::of(palette::NIGHT_5)
            .lerp(V3::of(palette::NIGHT_8), 0.25 * swell + 0.4 * west)
            .lerp(V3::of(palette::NIGHT_3), smoothstep(0.2, 0.9, -up) * 0.6);
        color = color.lerp(flood, smoothstep(0.0, 0.16, -up));
    }
    V3(
        color.0.clamp(0.0, 1.0),
        color.1.clamp(0.0, 1.0),
        color.2.clamp(0.0, 1.0),
    )
}

/// RGB8 pixels for six `size`² faces stacked vertically, painted by `sky`.
pub fn render(size: u32, sky: fn(V3) -> V3) -> Vec<u8> {
    let mut data = Vec::with_capacity((size * size * 6 * 3) as usize);
    for face in 0..6 {
        for y in 0..size {
            for x in 0..size {
                let u = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
                let v = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
                let c = sky(direction(face, u, v)).scale(255.0);
                data.extend([c.0, c.1, c.2].map(|c| c.round() as u8));
            }
        }
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_point_along_axes_and_upper_rows_look_up() {
        let axes = [
            V3(1.0, 0.0, 0.0),
            V3(-1.0, 0.0, 0.0),
            V3(0.0, 1.0, 0.0),
            V3(0.0, -1.0, 0.0),
            V3(0.0, 0.0, 1.0),
            V3(0.0, 0.0, -1.0),
        ];
        for (face, axis) in axes.into_iter().enumerate() {
            assert!(direction(face, 0.0, 0.0).dot(axis) > 0.9999);
            if face != 2 && face != 3 {
                assert!(direction(face, 0.0, -0.9).1 > 0.0);
            }
        }
    }

    #[test]
    fn sky_is_blue_overhead_warm_at_the_horizon_and_brightest_toward_the_sun() {
        let sun = sun();
        // Average many directions so individual clouds do not decide the test.
        let mean = |up: f32| {
            let mut sum = V3(0.0, 0.0, 0.0);
            for i in 0..64 {
                let a = i as f32 / 64.0 * std::f32::consts::TAU;
                let r = (1.0 - up * up).sqrt();
                let c = paint(V3(a.cos() * r, up, a.sin() * r), sun);
                sum = V3(sum.0 + c.0, sum.1 + c.1, sum.2 + c.2);
            }
            sum.scale(1.0 / 64.0)
        };
        let high = mean(0.95);
        let low = mean(0.02);
        assert!(high.2 > high.0 + 0.2, "{high:?}");
        assert!(low.0 > low.2, "{low:?}");
        let away = clear(V3(-sun.0, sun.1, -sun.2).normalize(), sun);
        let toward = clear(sun, sun);
        assert!(toward.0 + toward.1 > away.0 + away.1);
    }

    #[test]
    fn render_is_deterministic_and_sized() {
        for sky in [paint_day as fn(V3) -> V3, paint_dusk, paint_storm] {
            let a = render(16, sky);
            assert_eq!(a.len(), 16 * 16 * 6 * 3);
            assert_eq!(a, render(16, sky));
        }
    }

    #[test]
    fn the_storm_is_grey_paler_in_the_west_and_has_no_sun() {
        let light = |c: V3| 0.3 * c.0 + 0.6 * c.1 + 0.1 * c.2;
        let mean = |west: f32, up: f32| {
            let r = (1.0 - up * up).sqrt();
            let sum: f32 = (0..64)
                .map(|i| {
                    let a = (i as f32 / 63.0 - 0.5) * 1.2;
                    light(paint_storm(V3(-west * a.cos() * r, up, a.sin() * r)))
                })
                .sum();
            sum / 64.0
        };
        assert!(mean(1.0, 0.15) > mean(-1.0, 0.15) + 0.06);
        for i in 0..4000 {
            let up = i as f32 / 2000.0 - 1.0;
            let (a, r) = (i as f32 * 2.399, (1.0 - up * up).sqrt());
            let c = paint_storm(V3(a.cos() * r, up, a.sin() * r));
            assert!(light(c) < 0.75, "nothing glares: {c:?}");
            assert!(c.2 >= c.0 && c.2 - c.0 < 0.2, "blue-grey: {c:?}");
        }
    }

    #[test]
    fn dusk_is_dark_overhead_warm_in_the_west_and_its_ridges_lie_low() {
        let light = |c: V3| 0.3 * c.0 + 0.6 * c.1 + 0.1 * c.2;
        let round = |up: f32, about: V3| {
            let mut sum = V3(0.0, 0.0, 0.0);
            for i in 0..24 {
                let a = about.2.atan2(about.0) + (i as f32 / 23.0 - 0.5) * 0.6;
                let r = (1.0 - up * up).sqrt();
                let c = paint_dusk(V3(a.cos() * r, up, a.sin() * r));
                sum = V3(sum.0 + c.0, sum.1 + c.1, sum.2 + c.2);
            }
            sum.scale(1.0 / 24.0)
        };
        let sun = dusk_sun();
        let east = V3(-sun.0, 0.0, -sun.2);
        let (west_low, east_low) = (round(0.14, sun), round(0.14, east));
        assert!(west_low.0 > west_low.2 + 0.1, "{west_low:?}");
        assert!(light(west_low) > light(east_low) + 0.05);
        assert!(light(round(0.9, sun)) < 0.3);
        // From the arrivals the spires stand about 25 degrees up: no ridge
        // comes near them.
        for i in 0..720 {
            let a = i as f32 / 720.0 * std::f32::consts::TAU;
            for layer in 0..3 {
                assert!(ridge(a.cos(), a.sin(), layer) < 0.16);
            }
        }
    }
}

//! The Proving Ground's lettering (ADR 0194): plain stroked capitals and
//! figures, made here as a distance field when the zone opens, so labels on
//! the floor stay sharp from any height and no font file is shipped.
//! A capital is 1 high; `y` runs down from its top.
use std::f32::consts::TAU;

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

const LETTERS: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZm.,:°×±+-/%'";
/// Space round a letter in its cell, for the distance to run out in.
pub(crate) const PAD: f32 = 0.14;
/// A cell's size: the widest letter and a capital, with their space.
pub(crate) const CELL: Vec2 = Vec2::new(0.75 + 2.0 * PAD, 1.0 + 2.0 * PAD);
const GAP: f32 = 0.2;
const SPACE: f32 = 0.35;
const STROKE: f32 = 0.055;
const COLUMNS: usize = 8;
/// Pixels to a letter's height.
const PIXELS: f32 = 50.0;
const LEVELS: u32 = 4;

/// How far the pen moves for `letter`.
pub(crate) fn advance(letter: char) -> f32 {
    if letter == ' ' {
        return SPACE;
    }
    GAP + strokes(letter)
        .iter()
        .flatten()
        .map(|point| point.x)
        .fold(0.0, f32::max)
}

pub(crate) fn width(text: &str) -> f32 {
    text.chars().map(advance).sum::<f32>() - GAP
}

/// `letter`'s place in the atlas, 0 to 1; none for a space or a letter the
/// zone never writes.
pub(crate) fn cell(letter: char) -> Option<Rect> {
    let index = LETTERS.chars().position(|known| known == letter)?;
    let count = Vec2::new(COLUMNS as f32, rows() as f32);
    let corner = Vec2::new((index % COLUMNS) as f32, (index / COLUMNS) as f32);
    Some(Rect::from_corners(
        corner / count,
        (corner + Vec2::ONE) / count,
    ))
}

fn rows() -> usize {
    LETTERS.chars().count().div_ceil(COLUMNS)
}

/// The atlas: 0.5 on a stroke's edge, more inside.
pub(crate) fn atlas() -> Image {
    // Whole halvings of every cell, so a smaller level bleeds nowhere.
    let step = 1 << (LEVELS - 1);
    let pixels = |size: f32| ((size * PIXELS / step as f32).round() as usize) * step;
    let (cell_x, cell_y) = (pixels(CELL.x), pixels(CELL.y));
    let (wide, high) = (cell_x * COLUMNS, cell_y * rows());
    let mut level = vec![0u8; wide * high];
    for (index, letter) in LETTERS.chars().enumerate() {
        let lines = strokes(letter);
        let (left, top) = (index % COLUMNS * cell_x, index / COLUMNS * cell_y);
        for y in 0..cell_y {
            for x in 0..cell_x {
                let share = Vec2::new(
                    (x as f32 + 0.5) / cell_x as f32,
                    (y as f32 + 0.5) / cell_y as f32,
                );
                let at = share * CELL - PAD;
                let away = lines
                    .iter()
                    .flat_map(|line| line.windows(2))
                    .map(|pair| to_segment(at, pair[0], pair[1]))
                    .fold(f32::INFINITY, f32::min);
                let value = 0.5 + (STROKE - away) / (2.0 * PAD);
                level[(top + y) * wide + left + x] = (value.clamp(0.0, 1.0) * 255.0) as u8;
            }
        }
    }
    let mut data = level.clone();
    let (mut w, mut h) = (wide, high);
    for _ in 1..LEVELS {
        let half: Vec<u8> = (0..h / 2)
            .flat_map(|y| (0..w / 2).map(move |x| (x, y)))
            .map(|(x, y)| {
                let at = |dx: usize, dy: usize| u32::from(level[(2 * y + dy) * w + 2 * x + dx]);
                ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8
            })
            .collect();
        data.extend_from_slice(&half);
        level = half;
        (w, h) = (w / 2, h / 2);
    }
    let mut image = Image::new_uninit(
        Extent3d {
            width: wide as u32,
            height: high as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = LEVELS;
    image.data = Some(data);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    image
}

fn to_segment(at: Vec2, a: Vec2, b: Vec2) -> f32 {
    let along = b - a;
    let share = ((at - a).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
    at.distance(a + along * share)
}

type Lines = Vec<Vec<Vec2>>;

/// An ellipse's line about `at` from one angle to another, in degrees from
/// the right, turning down.
fn arc(at: (f32, f32), radius: (f32, f32), from: f32, to: f32) -> Vec<Vec2> {
    let steps = ((to - from).abs() / 12.0).ceil().max(1.0) as usize;
    (0..=steps)
        .map(|step| {
            let turn = (from + (to - from) * step as f32 / steps as f32) / 360.0 * TAU;
            Vec2::new(at.0 + radius.0 * turn.cos(), at.1 + radius.1 * turn.sin())
        })
        .collect()
}

/// The pen's strokes for `letter`.
fn strokes(letter: char) -> Lines {
    let line = |points: &[(f32, f32)]| points.iter().map(|&(x, y)| Vec2::new(x, y)).collect();
    let round = |at, radius| arc(at, radius, 0.0, 360.0);
    let stem = || line(&[(0.0, 0.0), (0.0, 1.0)]);
    match letter {
        '0' | 'O' => vec![round((0.3, 0.5), (0.3, 0.5))],
        '1' => vec![line(&[(0.0, 0.22), (0.25, 0.0), (0.25, 1.0)])],
        '2' => {
            let mut top = arc((0.3, 0.28), (0.28, 0.28), 180.0, 400.0);
            top.extend([Vec2::new(0.0, 1.0), Vec2::new(0.6, 1.0)]);
            vec![top]
        }
        '3' => vec![
            arc((0.28, 0.25), (0.26, 0.25), 200.0, 450.0),
            arc((0.28, 0.75), (0.28, 0.25), -90.0, 160.0),
        ],
        '4' => vec![line(&[(0.46, 1.0), (0.46, 0.0), (0.0, 0.7), (0.62, 0.7)])],
        '5' => {
            let mut whole: Vec<Vec2> = line(&[(0.54, 0.0), (0.1, 0.0)]);
            whole.extend(arc((0.28, 0.68), (0.3, 0.32), -130.0, 150.0));
            vec![whole]
        }
        '6' => vec![
            round((0.3, 0.68), (0.3, 0.32)),
            arc((0.6, 0.68), (0.6, 0.68), 180.0, 255.0),
        ],
        '7' => vec![line(&[(0.0, 0.0), (0.58, 0.0), (0.18, 1.0)])],
        '8' => vec![
            round((0.3, 0.24), (0.25, 0.24)),
            round((0.3, 0.74), (0.3, 0.26)),
        ],
        '9' => vec![
            round((0.3, 0.32), (0.3, 0.32)),
            arc((0.0, 0.32), (0.6, 0.68), 0.0, 75.0),
        ],
        'A' => vec![
            line(&[(0.0, 1.0), (0.32, 0.0), (0.64, 1.0)]),
            line(&[(0.11, 0.66), (0.53, 0.66)]),
        ],
        'B' => {
            let mut upper: Vec<Vec2> = line(&[(0.0, 0.0)]);
            upper.extend(arc((0.3, 0.24), (0.24, 0.24), -90.0, 90.0));
            upper.push(Vec2::new(0.0, 0.48));
            let mut lower: Vec<Vec2> = line(&[(0.0, 0.48)]);
            lower.extend(arc((0.32, 0.74), (0.26, 0.26), -90.0, 90.0));
            lower.push(Vec2::new(0.0, 1.0));
            vec![stem(), upper, lower]
        }
        'C' => vec![arc((0.34, 0.5), (0.34, 0.5), -45.0, -315.0)],
        'D' => {
            let mut bow: Vec<Vec2> = line(&[(0.0, 0.0)]);
            bow.extend(arc((0.2, 0.5), (0.4, 0.5), -90.0, 90.0));
            bow.push(Vec2::new(0.0, 1.0));
            vec![stem(), bow]
        }
        'E' => vec![
            line(&[(0.5, 0.0), (0.0, 0.0), (0.0, 1.0), (0.5, 1.0)]),
            line(&[(0.0, 0.48), (0.42, 0.48)]),
        ],
        'F' => vec![
            line(&[(0.5, 0.0), (0.0, 0.0), (0.0, 1.0)]),
            line(&[(0.0, 0.48), (0.42, 0.48)]),
        ],
        'G' => {
            let mut bow = arc((0.34, 0.5), (0.34, 0.5), -45.0, -340.0);
            bow.extend([Vec2::new(0.66, 0.54), Vec2::new(0.38, 0.54)]);
            vec![bow]
        }
        'H' => vec![
            stem(),
            line(&[(0.6, 0.0), (0.6, 1.0)]),
            line(&[(0.0, 0.48), (0.6, 0.48)]),
        ],
        'I' => vec![stem()],
        'J' => {
            let mut hook: Vec<Vec2> = line(&[(0.42, 0.0)]);
            hook.extend(arc((0.21, 0.76), (0.21, 0.24), 0.0, 170.0));
            vec![hook]
        }
        'K' => vec![
            stem(),
            line(&[(0.56, 0.0), (0.0, 0.6)]),
            line(&[(0.2, 0.4), (0.6, 1.0)]),
        ],
        'L' => vec![line(&[(0.0, 0.0), (0.0, 1.0), (0.48, 1.0)])],
        'M' => vec![line(&[
            (0.0, 1.0),
            (0.0, 0.0),
            (0.36, 0.62),
            (0.72, 0.0),
            (0.72, 1.0),
        ])],
        'N' => vec![line(&[(0.0, 1.0), (0.0, 0.0), (0.6, 1.0), (0.6, 0.0)])],
        'P' | 'R' => {
            let mut bow: Vec<Vec2> = line(&[(0.0, 0.0)]);
            bow.extend(arc((0.28, 0.27), (0.28, 0.27), -90.0, 90.0));
            bow.push(Vec2::new(0.0, 0.54));
            let mut whole = vec![stem(), bow];
            if letter == 'R' {
                whole.push(line(&[(0.28, 0.54), (0.58, 1.0)]));
            }
            whole
        }
        'Q' => vec![
            round((0.3, 0.5), (0.3, 0.5)),
            line(&[(0.38, 0.74), (0.62, 1.0)]),
        ],
        'S' => {
            let mut whole = arc((0.3, 0.25), (0.27, 0.25), -25.0, -270.0);
            whole.extend(arc((0.3, 0.75), (0.29, 0.25), -90.0, 155.0));
            vec![whole]
        }
        'T' => vec![
            line(&[(0.0, 0.0), (0.6, 0.0)]),
            line(&[(0.3, 0.0), (0.3, 1.0)]),
        ],
        'U' => {
            let mut whole: Vec<Vec2> = line(&[(0.6, 0.0)]);
            whole.extend(arc((0.3, 0.7), (0.3, 0.3), 0.0, 180.0));
            whole.push(Vec2::new(0.0, 0.0));
            vec![whole]
        }
        'V' => vec![line(&[(0.0, 0.0), (0.32, 1.0), (0.64, 0.0)])],
        'W' => vec![line(&[
            (0.0, 0.0),
            (0.18, 1.0),
            (0.37, 0.3),
            (0.56, 1.0),
            (0.74, 0.0),
        ])],
        'X' => vec![
            line(&[(0.0, 0.0), (0.6, 1.0)]),
            line(&[(0.6, 0.0), (0.0, 1.0)]),
        ],
        'Y' => vec![
            line(&[(0.0, 0.0), (0.3, 0.5), (0.6, 0.0)]),
            line(&[(0.3, 0.5), (0.3, 1.0)]),
        ],
        'Z' => vec![line(&[(0.0, 0.0), (0.58, 0.0), (0.0, 1.0), (0.58, 1.0)])],
        'm' => {
            let mut first: Vec<Vec2> = line(&[(0.0, 1.0), (0.0, 0.4)]);
            first.extend(arc((0.17, 0.58), (0.17, 0.18), 180.0, 360.0));
            first.push(Vec2::new(0.34, 1.0));
            let mut second = arc((0.51, 0.58), (0.17, 0.18), 180.0, 360.0);
            second.push(Vec2::new(0.68, 1.0));
            vec![first, second]
        }
        '.' => vec![line(&[(0.05, 0.97), (0.05, 1.0)])],
        '°' => vec![round((0.13, 0.13), (0.13, 0.13))],
        '×' => vec![
            line(&[(0.0, 0.38), (0.42, 0.82)]),
            line(&[(0.42, 0.38), (0.0, 0.82)]),
        ],
        '-' => vec![line(&[(0.0, 0.55), (0.36, 0.55)])],
        ',' => vec![line(&[(0.14, 0.82), (0.0, 1.0)])],
        ':' => vec![
            line(&[(0.05, 0.4), (0.05, 0.43)]),
            line(&[(0.05, 0.97), (0.05, 1.0)]),
        ],
        '+' => vec![
            line(&[(0.0, 0.58), (0.44, 0.58)]),
            line(&[(0.22, 0.36), (0.22, 0.8)]),
        ],
        '±' => vec![
            line(&[(0.0, 0.5), (0.44, 0.5)]),
            line(&[(0.22, 0.28), (0.22, 0.72)]),
            line(&[(0.0, 0.92), (0.44, 0.92)]),
        ],
        '/' => vec![line(&[(0.36, 0.0), (0.0, 1.0)])],
        '%' => vec![
            round((0.13, 0.17), (0.13, 0.17)),
            round((0.55, 0.83), (0.13, 0.17)),
            line(&[(0.58, 0.0), (0.1, 1.0)]),
        ],
        '\'' => vec![line(&[(0.05, 0.0), (0.05, 0.2)])],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_fits_its_cell() {
        for letter in LETTERS.chars() {
            let lines = strokes(letter);
            assert!(!lines.is_empty(), "{letter}");
            for point in lines.iter().flatten() {
                assert!(
                    (-0.001..=CELL.x - 2.0 * PAD + 0.001).contains(&point.x),
                    "{letter}"
                );
                assert!((-0.001..=1.001).contains(&point.y), "{letter}");
            }
        }
    }

    #[test]
    fn the_atlas_holds_every_level() {
        let image = atlas();
        let size = image.texture_descriptor.size;
        let whole = (size.width * size.height) as usize;
        let expected: usize = (0..LEVELS).map(|level| whole >> (2 * level)).sum();
        assert_eq!(image.data.unwrap().len(), expected);
        assert!(size.width <= 2_048 && size.height <= 2_048);
    }
}

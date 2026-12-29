use super::*;
use crate::loading::LayerQueue;
use crate::spell_vfx::fx::layers::SHEET_LEVELS;
use crate::spell_vfx::fx::layers::{
    MipWork, Source, Stack, Texels, array_of, empty_array, layer_path, level_bytes, padded,
};
use crate::spell_vfx::fx::write::TILED;
use crate::spell_vfx::fx::write::sheet_cells;

/// An emitter of a sheet `grid` cells a side.
fn book(grid: u8, fps: f32) -> Emitter {
    Emitter {
        grid,
        fps,
        frames: 1,
        ..Registry::embedded().emitters()[0]
    }
}

#[test]
fn a_sheet_plays_every_cell_once_or_loops_blending_into_the_next() {
    // Once over its life: the first cell at its start, the last at its
    // end, and halfway between two cells an even mix of them.
    let once = book(4, 0.0);
    assert_eq!(sheet_cells(&once, 0.0, 0.0), [4, 0, 1, 0]);
    assert_eq!(sheet_cells(&once, 9.0, 0.5 / 15.0), [4, 0, 1, 128]);
    assert_eq!(sheet_cells(&once, 9.0, 1.0), [4, 15, 15, 0]);
    // The blend never jumps: cell and mix advance evenly.
    let at = |t: f32| {
        let [_, shown, next, mix] = sheet_cells(&once, 0.0, t);
        assert!(next == shown + 1 || (next == 15 && shown == 15));
        f32::from(shown) + f32::from(mix) / 255.0
    };
    for i in 0..1000 {
        let t = i as f32 / 1000.0;
        assert!((at(t) - t * 15.0).abs() < 0.01, "{t}");
    }
    // At its own rate it loops, the last cell blending into the first.
    let loops = book(8, 10.0);
    assert_eq!(sheet_cells(&loops, 0.25, 0.9), [8, 2, 3, 128]);
    assert_eq!(sheet_cells(&loops, 6.35, 0.9)[1..3], [63, 0]);
    assert_eq!(sheet_cells(&loops, 6.45, 0.9)[1..3], [0, 1]);
    // A painted layer has none, and a strip's cells wrap.
    assert_eq!(sheet_cells(&book(0, 10.0), 0.5, 0.5), [0; 4]);
    assert_eq!(tiled([8, 2, 3, 0]), [0x88, 2, 3, 0]);
    assert_eq!(tiled([0; 4]), [0; 4]);
    // The shader reads the same flag and the same last mip level.
    let shader = include_str!("../fx.wesl");
    assert!(shader.contains(&format!("const TILED: u32 = {TILED}u;")));
    assert!(shader.contains(&format!("const SHEET_TOP: f32 = {}.0;", SHEET_LEVELS - 1)));
}

/// A stack of `layers` squares of `side`, texel (x, y) of layer `l`
/// painted by `paint`.
fn stack(side: u32, layers: u32, paint: impl Fn(u32, u32, u32) -> [u8; 4]) -> Image {
    let mut data = Vec::new();
    for l in 0..layers {
        for y in 0..side {
            for x in 0..side {
                data.extend(paint(x, y, l));
            }
        }
    }
    array_of(side, layers, 1, Some(data))
}

/// The layer `work` makes next, as it is in `image`: nothing past its last.
fn layer_of<'a>(image: &'a Image, work: &MipWork) -> &'a [u8] {
    let bytes = level_bytes(work.side, 0);
    let data = image.data.as_ref().unwrap();
    data.get(work.at.0 * bytes..)
        .map_or(&[], |rest| &rest[..rest.len().min(bytes)])
}

fn mipped(image: &Image, levels: Option<u32>) -> Image {
    let mut work = MipWork::new(image, levels).unwrap();
    let (mut data, mut steps, mut made) = (Vec::new(), 0, 0);
    while !work.done() {
        if let Some((layer, texels)) = work.step(layer_of(image, &work)) {
            assert_eq!(layer, made, "in order, each once");
            made += 1;
            data.extend(texels);
        }
        steps += 1;
        assert!(steps < 10_000);
    }
    assert_eq!(made as usize, work.made);
    work.array(Some(data))
}

#[test]
fn a_sheets_mips_stop_before_its_cells_bleed_into_each_other() {
    // Every other 64 px cell solid: in every level each cell stays all
    // one or all the other.
    let image = stack(512, 2, |x, y, l| {
        [((x / 64 + y / 64 + l) % 2) as u8 * 255; 4]
    });
    let array = mipped(&image, Some(SHEET_LEVELS));
    assert_eq!(array.texture_descriptor.mip_level_count, SHEET_LEVELS);
    let data = array.data.unwrap();
    let mut at = 0;
    for l in 0..2 {
        for level in 0..SHEET_LEVELS {
            let (side, cell) = (512 >> level, 64 >> level);
            for y in 0..side {
                for x in 0..side {
                    let expected = ((x / cell + y / cell + l) % 2) as u8 * 255;
                    assert_eq!(data[at], expected, "{l} {level} {x} {y}");
                    at += 4;
                }
            }
        }
    }
    assert_eq!(at, data.len());
}

#[test]
fn layers_keep_their_whole_chain_at_either_size() {
    for side in [256, 512] {
        let image = stack(side, 3, |x, _, l| [(x * 255 / side) as u8, l as u8, 0, 255]);
        let array = mipped(&image, None);
        assert_eq!(
            array.texture_descriptor.mip_level_count,
            side.ilog2() + 1,
            "down to one texel"
        );
        let data = array.data.unwrap();
        // The last texel of each layer is its average.
        let layer = data.len() / 3;
        for l in 0..3 {
            let [r, g, b, a] = data[(l + 1) * layer - 4..][..4] else {
                unreachable!()
            };
            assert!((125..=131).contains(&r), "{r}");
            assert_eq!((g, b, a), (l as u8, 0, 255));
        }
    }
    // Anything but square power-of-two layers is refused.
    assert!(MipWork::new(&stack(6, 1, |_, _, _| [0; 4]), None).is_none());
}

#[test]
fn webgl2_arrays_are_never_mistaken_for_an_image_or_a_cube_map() {
    for layers in 1..=24 {
        assert_eq!(padded(layers, false), layers);
        let made = padded(layers, true);
        assert!(made == layers || made == layers + 1);
        assert!(made > 1 && !made.is_multiple_of(6), "{layers}");
    }
    let empty = empty_array();
    assert_eq!(empty.texture_descriptor.size.depth_or_array_layers, 2);
}

/// The five sheets' own shape, at their own size: never more than one
/// layer's largest level in a frame, and never drawn half there.
#[test]
fn an_array_is_handed_over_once_every_layer_is_on_the_gpu() {
    let (side, layers) = (2048, 2);
    let mut images = Assets::<Image>::default();
    let mut texels = Assets::<Texels>::default();
    let source = images.add(stack(side, layers, |_, _, l| [l as u8; 4]));
    let mut sheets = Stack {
        source: Source::Image(source.clone()),
        ..default()
    };
    let queue = LayerQueue::default();
    let (mut sent, mut frames) = (0, 0);
    let array = loop {
        let levels = Some(SHEET_LEVELS);
        let made = sheets.advance(
            &[],
            &mut images,
            &mut texels,
            None,
            &queue,
            levels,
            &(|| false),
        );
        if let Some(array) = made {
            break array;
        }
        let frame = queue.send_a_frame();
        assert!((1..=level_bytes(side as usize, 0)).contains(&frame));
        sent += frame;
        frames += 1;
        assert!(frames < 100);
    };
    let layer: usize = (0..SHEET_LEVELS)
        .map(|level| level_bytes(side as usize, level))
        .sum();
    let empty = images.get(&array).unwrap();
    let made = empty.texture_descriptor.size.depth_or_array_layers;
    assert!(empty.data.is_none(), "made empty, then filled");
    assert_eq!(sent, layer * made as usize);
    assert!(frames >= layers);
    // Nothing more until its PNG changes; then a new one, the same way.
    let mut next = |changed: &[AssetId<Image>]| {
        let levels = Some(SHEET_LEVELS);
        sheets.advance(
            changed,
            &mut images,
            &mut texels,
            None,
            &queue,
            levels,
            &|| false,
        )
    };
    assert_eq!(next(&[]), None);
    assert_eq!(next(&[source.id()]), None);
    assert!(queue.full());
}

/// As the browser gets it: the same array as of the whole PNG, a layer that
/// has not come holds up those after it, and nothing of a finished one stays.
#[test]
fn a_stack_cut_into_layers_makes_the_same_array() {
    let whole = stack(8, 3, |x, y, l| [x as u8, y as u8, l as u8, 0]);
    let expected = mipped(&whole, None).data.unwrap();
    let mut images = Assets::<Image>::default();
    let mut texels = Assets::<Texels>::default();
    let cut = whole.data.as_ref().unwrap().as_chunks::<{ 8 * 8 * 4 }>().0;
    let late = texels.reserve_handle();
    let mut coming: Vec<_> = (cut.iter().take(2))
        .map(|layer| texels.add(Texels(layer.to_vec())))
        .collect();
    coming.push(late.clone());
    let mut sheets = Stack {
        source: Source::Cut {
            path: "vfx/sheets.png".into(),
            next: 3,
            coming: coming.into(),
        },
        count: 3,
        side: 8,
        ..default()
    };
    let queue = LayerQueue::default();
    let mut sent = Vec::new();
    let mut frame = |texels: &mut Assets<Texels>| {
        let array = sheets.advance(&[], &mut images, texels, None, &queue, None, &|| false);
        queue.drain_for_tests(&mut sent);
        array
    };
    for _ in 0..3 {
        assert_eq!(frame(&mut texels), None);
    }
    assert!(texels.is_empty(), "the finished ones are gone");
    let last = Texels(cut[2].to_vec());
    texels.insert(late.id(), last).unwrap();
    assert_eq!(frame(&mut texels), None, "not before it is on the GPU");
    assert!(frame(&mut texels).is_some());
    assert_eq!(sent, expected);
    assert_eq!(layer_path("vfx/sheets.png", 3), "vfx/sheets-03.rgba");
}

/// What building one 2048 px sheet costs: `cargo test -p arena-client
/// --lib cost_of_a_sheets_mips -- --ignored --nocapture`.
#[test]
#[ignore = "a timing to read, not a check"]
fn cost_of_a_sheets_mips() {
    let image = stack(2048, 1, |x, y, _| [x as u8, y as u8, 7, 255]);
    let start = std::time::Instant::now();
    let mut work = MipWork::new(&image, Some(SHEET_LEVELS)).unwrap();
    let (mut longest, mut bytes) = (0.0_f64, 0);
    while !work.done() {
        let step = std::time::Instant::now();
        let made = work.step(layer_of(&image, &work));
        longest = longest.max(step.elapsed().as_secs_f64() * 1000.0);
        bytes += made.map_or(0, |(_, texels)| texels.len());
    }
    println!(
        "a 2048 px sheet: {:.1} ms in all, {longest:.2} ms in its longest step, {bytes} bytes",
        start.elapsed().as_secs_f64() * 1000.0
    );
}

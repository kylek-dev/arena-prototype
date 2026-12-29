//! The spell effects' stacked PNGs (ADR 0130, 0132) cut into their layers for
//! the browser (ADR 0221): each a file of plain texels, eight-bit RGBA, that
//! the web server sends packed. The browser unpacks it off the page's thread;
//! a PNG it would have to unpack on it, 200 MB at once.
use std::path::{Path, PathBuf};

/// The stacks: square layers, one under the other.
pub const STACKS: [&str; 2] = ["vfx/effects.png", "vfx/sheets.png"];

/// `vfx/sheets.png` to `vfx/sheets-03.rgba`: as the client's `layer_path`.
pub fn path(stack: &Path, layer: usize) -> PathBuf {
    let stem = stack.file_stem().unwrap_or_default().to_string_lossy();
    stack.with_file_name(format!("{stem}-{layer:02}.rgba"))
}

/// The layers of a stacked PNG.
pub fn cut(png: &[u8]) -> Result<Vec<Vec<u8>>, String> {
    let mut reader =
        image::ImageReader::with_format(std::io::Cursor::new(png), image::ImageFormat::Png);
    // The sheets are 200 MB unpacked; they are our own.
    reader.no_limits();
    let image = reader.decode().map_err(|e| e.to_string())?;
    let image::DynamicImage::ImageRgba8(image) = image else {
        return Err("not eight-bit RGBA".into());
    };
    let (side, height) = image.dimensions();
    if side == 0 || !side.is_power_of_two() || !height.is_multiple_of(side) {
        return Err(format!("{side}x{height} is not a stack of square layers"));
    }
    let layer = side as usize * side as usize * 4;
    Ok(image
        .into_raw()
        .chunks_exact(layer)
        .map(<[u8]>::to_vec)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stack_is_cut_into_its_layers_texel_for_texel() {
        let image = image::RgbaImage::from_fn(4, 12, |x, y| {
            image::Rgba([x as u8, y as u8, (y / 4) as u8, 0])
        });
        let mut png = std::io::Cursor::new(Vec::new());
        image.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let layers = cut(png.get_ref()).unwrap();
        assert_eq!(layers.len(), 3);
        // Clear texels keep their colour: it is data.
        assert_eq!(layers.concat(), image.into_raw());
        assert_eq!(
            path(Path::new("a/vfx/sheets.png"), 3),
            Path::new("a/vfx/sheets-03.rgba")
        );
    }

    #[test]
    fn what_is_no_stack_of_squares_is_refused() {
        let mut png = std::io::Cursor::new(Vec::new());
        let image = image::RgbaImage::new(4, 6);
        image.write_to(&mut png, image::ImageFormat::Png).unwrap();
        assert!(cut(png.get_ref()).is_err());
    }
}

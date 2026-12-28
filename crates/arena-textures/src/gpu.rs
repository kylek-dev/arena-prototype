//! The game's textures as the GPU keeps them (ADR 0176): block compressed,
//! with their mips, in a KTX2 file beside the JPEG or PNG they come from.
//!
//! What a texture holds decides its format: colour is BC7, normal maps BC5
//! (two channels; the shader finds the third) and occlusion, one channel,
//! BC4. glTF materials say what each of their images is; an image no model
//! names is a normal map if its name ends in `-normal`, data if it ends in
//! `-data` and colour otherwise.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ctt::encoders::Encoder;
use ctt::{
    AlphaMode, ColorSpace, Container, ConvertSettings, Format, FormatDesc, ImageRef, Quality,
    SurfaceRef, TargetFormat, TextureKind,
};
use serde_json::Value;

/// Part of a texture's cache key: raise it when the output would change.
pub const VERSION: u32 = 1;

/// What a texture holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    Colour,
    /// Values as they are, in up to four channels (roughness and metal).
    Data,
    Normal,
    Occlusion,
}

impl Role {
    fn srgb(self) -> bool {
        self == Self::Colour
    }

    fn format(self) -> Format {
        match self {
            Self::Colour => Format::BC7_SRGB_BLOCK,
            Self::Data => Format::BC7_UNORM_BLOCK,
            Self::Normal => Format::BC5_UNORM_BLOCK,
            Self::Occlusion => Format::BC4_UNORM_BLOCK,
        }
    }
}

/// Whether the browser may ask for a compressed copy of `path`, which is
/// relative to the assets folder. The client has the same rule
/// (`gpu_textures::has_copy`): the skies are read on the CPU for the sky light
/// and the spell sheets are cut into layers there, so those stay as they are.
pub fn wanted(path: &Path) -> bool {
    let image = path
        .extension()
        .is_some_and(|e| e == "jpg" || e == "jpeg" || e == "png");
    let folder = ["arenas", "characters", "gear", "hub", "props", "textures"]
        .iter()
        .any(|folder| path.starts_with(folder));
    image
        && folder
        && !(path.starts_with("textures")
            && path
                .file_stem()
                .is_some_and(|name| name == "sky" || name.to_string_lossy().starts_with("sky-")))
}

/// The JSON of a `.gltf` or the first chunk of a `.glb`.
fn document(path: &Path) -> Result<Value, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let json = if bytes.starts_with(b"glTF") {
        let size = bytes.get(12..16).ok_or("short GLB")?;
        let size = u32::from_le_bytes(size.try_into().map_err(|_| "short GLB")?) as usize;
        bytes.get(20..20 + size).ok_or("short GLB")?
    } else {
        &bytes
    };
    serde_json::from_slice(json).map_err(|e| format!("{}: {e}", path.display()))
}

/// `a/b/../c` to `a/c`: an arena map's models share the hub's textures, and
/// the files are listed by their plain paths.
fn plain(path: &Path) -> PathBuf {
    let mut plain = PathBuf::new();
    for part in path.components() {
        if part != std::path::Component::ParentDir || !plain.pop() {
            plain.push(part);
        }
    }
    plain
}

/// Every image file the materials of the model at `path` use, and as what.
fn roles_in(path: &Path) -> Result<Vec<(PathBuf, Role)>, String> {
    let document = document(path)?;
    let folder = path.parent().unwrap_or(Path::new(""));
    let mut found = Vec::new();
    for material in document["materials"].as_array().into_iter().flatten() {
        let pbr = &material["pbrMetallicRoughness"];
        for (slot, role) in [
            (&pbr["baseColorTexture"], Role::Colour),
            (&material["emissiveTexture"], Role::Colour),
            (&pbr["metallicRoughnessTexture"], Role::Data),
            (&material["normalTexture"], Role::Normal),
            (&material["occlusionTexture"], Role::Occlusion),
        ] {
            let Some(texture) = slot["index"].as_u64() else {
                continue;
            };
            let source = document["textures"][texture as usize]["source"].as_u64();
            let image = source.map(|source| &document["images"][source as usize]);
            if let Some(uri) = image.and_then(|image| image["uri"].as_str())
                && !uri.starts_with("data:")
            {
                found.push((plain(&folder.join(uri)), role));
            }
        }
    }
    Ok(found)
}

fn files(folder: &Path, into: &mut Vec<PathBuf>) -> Result<(), String> {
    let list = std::fs::read_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    for entry in list {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.is_dir() {
            files(&path, into)?;
        } else {
            into.push(path);
        }
    }
    Ok(())
}

/// Removes copies left by an earlier build whose image is gone.
pub fn sweep(root: &Path) -> Result<(), String> {
    let mut all = Vec::new();
    files(root, &mut all)?;
    for path in all {
        let name = path.to_string_lossy();
        let image = name.strip_suffix(".ktx2.zst");
        let image = image.or_else(|| name.strip_suffix(".ktx2"));
        if image.is_some_and(|image| !Path::new(image).is_file()) {
            std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    Ok(())
}

/// Every texture under `root` that gets a compressed copy, and what it
/// holds. A model that uses one image as two kinds of thing is an error,
/// but for one used as occlusion with roughness and metal: that is data.
pub fn plan(root: &Path) -> Result<BTreeMap<PathBuf, Role>, String> {
    let mut all = Vec::new();
    files(root, &mut all)?;
    let mut roles = BTreeMap::new();
    for model in all
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "glb" || e == "gltf"))
    {
        for (image, role) in roles_in(model)? {
            let old = roles.insert(image.clone(), role).unwrap_or(role);
            if old != role {
                if old.srgb() || role.srgb() || old == Role::Normal || role == Role::Normal {
                    return Err(format!("{}: both {old:?} and {role:?}", image.display()));
                }
                roles.insert(image, Role::Data);
            }
        }
    }
    let mut plan = BTreeMap::new();
    for path in all {
        if !path.strip_prefix(root).is_ok_and(wanted) {
            continue;
        }
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let unnamed = if stem.ends_with("-normal") {
            Role::Normal
        } else if stem.ends_with("-data") {
            Role::Data
        } else {
            Role::Colour
        };
        let role = roles.get(&path).copied().unwrap_or(unnamed);
        plan.insert(path, role);
    }
    Ok(plan)
}

struct Level {
    width: u32,
    height: u32,
    texels: Vec<u8>,
}

/// The image and each half of it down to one texel. Colour is averaged in
/// linear light, alpha and data as stored: what the client does for itself
/// when it has no compressed copy (`textures::mip_chain`).
fn mips(width: u32, height: u32, texels: Vec<u8>, srgb: bool) -> Vec<Level> {
    let decode: Vec<f32> = (0..=255u8)
        .map(|value| {
            let c = f32::from(value) / 255.0;
            match (srgb, c <= 0.04045) {
                (false, _) => c,
                (true, true) => c / 12.92,
                (true, false) => ((c + 0.055) / 1.055).powf(2.4),
            }
        })
        .collect();
    let encode = |c: f32| {
        let c = match (srgb, c <= 0.003_130_8) {
            (false, _) => c,
            (true, true) => c * 12.92,
            (true, false) => 1.055 * c.powf(1.0 / 2.4) - 0.055,
        };
        (c * 255.0).round() as u8
    };
    let mut level: Vec<f32> = texels
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            if i % 4 == 3 {
                f32::from(v) / 255.0
            } else {
                decode[usize::from(v)]
            }
        })
        .collect();
    let (mut w, mut h) = (width, height);
    let mut levels = vec![Level {
        width,
        height,
        texels,
    }];
    while w > 1 || h > 1 {
        let (next_w, next_h) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = Vec::with_capacity((next_w * next_h * 4) as usize);
        for y in 0..next_h {
            for x in 0..next_w {
                for c in 0..4 {
                    let at = |x: u32, y: u32| {
                        level[((y.min(h - 1) * w + x.min(w - 1)) * 4) as usize + c]
                    };
                    let (x, y) = (x * 2, y * 2);
                    next.push((at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1)) / 4.0);
                }
            }
        }
        let texels = next.iter().enumerate();
        let texels = texels.map(|(i, &v)| {
            if i % 4 == 3 {
                (v * 255.0).round() as u8
            } else {
                encode(v)
            }
        });
        levels.push(Level {
            width: next_w,
            height: next_h,
            texels: texels.collect(),
        });
        level = next;
        (w, h) = (next_w, next_h);
    }
    levels
}

/// The KTX2 file of an encoded image (PNG or JPEG) holding `role`.
pub fn compress(bytes: &[u8], role: Role) -> Result<Vec<u8>, String> {
    let image = image::load_from_memory(bytes).map_err(|e| e.to_string())?;
    let image = image.to_rgba8();
    let (width, height) = image.dimensions();
    if width % 4 != 0 || height % 4 != 0 {
        return Err(format!("{width} x {height} is not in whole 4 x 4 blocks"));
    }
    let levels = mips(width, height, image.into_raw(), role.srgb());
    let surfaces = levels
        .iter()
        .map(|level| SurfaceRef {
            data: &level.texels,
            width: level.width,
            height: level.height,
            depth: 1,
            stride: level.width * 4,
            slice_stride: 0,
        })
        .collect();
    let (format, color_space) = if role.srgb() {
        (Format::R8G8B8A8_SRGB, ColorSpace::Srgb)
    } else {
        (Format::R8G8B8A8_UNORM, ColorSpace::Linear)
    };
    let image = ImageRef {
        surfaces: vec![surfaces],
        kind: TextureKind::Texture2D,
        desc: FormatDesc {
            format,
            color_space,
            // It is straight, but the encoder would then clear the colour
            // under clear texels, which filtering blends into the edges of
            // hair and leaves.
            alpha: AlphaMode::Premultiplied,
        },
    };
    let settings = ConvertSettings {
        format: Some(TargetFormat::Compressed {
            format: role.format(),
            encoder: Encoder::Auto,
        }),
        quality: Quality::Slow,
        allow_discarding_alpha: true,
        ..Default::default()
    };
    ctt::convert_and_encode(image, settings, Container::ktx2()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(size: u32, texel: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
        let image = image::RgbaImage::from_fn(size, size, |x, y| image::Rgba(texel(x, y)));
        let mut bytes = std::io::Cursor::new(Vec::new());
        image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        bytes.into_inner()
    }

    /// Vulkan's number for the format, the number of levels, and the bytes
    /// of the largest.
    fn read(ktx2: &[u8]) -> (u32, u32, &[u8]) {
        let word = |at: usize| u32::from_le_bytes(ktx2[at..at + 4].try_into().unwrap());
        let (from, size) = (word(80) as usize, word(88) as usize);
        (word(12), word(40), &ktx2[from..from + size])
    }

    #[test]
    fn each_role_has_its_format_and_every_mip() {
        let image = png(16, |x, y| [(x * 16) as u8, (y * 16) as u8, 200, 255]);
        for (role, format, block) in [
            (Role::Colour, 146, 16),
            (Role::Data, 145, 16),
            (Role::Normal, 141, 16),
            (Role::Occlusion, 139, 8),
        ] {
            let file = compress(&image, role).unwrap();
            let (found, levels, largest) = read(&file);
            assert_eq!((found, levels, largest.len()), (format, 5, 16 * block));
        }
        assert!(compress(&png(6, |_, _| [0; 4]), Role::Colour).is_err());
    }

    /// Filtering blends it into the edge of a leaf or a hair.
    #[test]
    fn the_colour_under_clear_texels_stays() {
        let file = compress(
            &png(8, |x, _| [180, 40, 20, (x / 4 * 255) as u8]),
            Role::Colour,
        );
        let file = file.unwrap();
        let mut texels = [0; 64];
        bcdec_rs::bc7(&read(&file).2[..16], &mut texels, 16);
        for texel in texels.chunks(4) {
            for (found, wanted) in texel.iter().zip([180, 40, 20, 0]) {
                assert!(found.abs_diff(wanted) <= 4, "{texel:?}");
            }
        }
    }

    #[test]
    fn colour_mips_are_averaged_in_linear_light_and_data_as_stored() {
        let texels = [[0, 0, 0, 0], [255; 4], [255; 4], [0, 0, 0, 0]].concat();
        for (srgb, middle) in [(true, 188), (false, 128)] {
            let levels = mips(2, 2, texels.clone(), srgb);
            assert_eq!(levels.len(), 2);
            assert_eq!(levels[1].texels, [middle, middle, middle, 128]);
        }
    }

    #[test]
    fn materials_say_what_an_image_is_and_names_say_the_rest() {
        let root = std::env::temp_dir().join(format!("gpu-textures-{}", std::process::id()));
        let models = root.join("hub");
        std::fs::create_dir_all(models.join("textures")).unwrap();
        std::fs::create_dir_all(root.join("vfx")).unwrap();
        for name in [
            "hub/textures/a.jpg",
            "hub/textures/b.jpg",
            "hub/textures/c.png",
        ] {
            std::fs::write(root.join(name), "").unwrap();
        }
        // A map's model that shares the hub's texture says what it holds.
        std::fs::create_dir_all(root.join("arenas/a/models")).unwrap();
        std::fs::write(
            root.join("arenas/a/models/b.gltf"),
            r#"{"images":[{"uri":"../../../hub/shared.jpg"}],"textures":[{"source":0}],
                "materials":[{"normalTexture":{"index":0}}]}"#,
        )
        .unwrap();
        std::fs::write(root.join("hub/shared.jpg"), "").unwrap();
        for name in ["hub/wall-normal.jpg", "hub/wall.jpg", "vfx/sheets.png"] {
            std::fs::write(root.join(name), "").unwrap();
        }
        std::fs::write(root.join("hub/gone.jpg.ktx2"), "").unwrap();
        let model = |slot: &str| {
            format!(
                r#"{{"images":[{{"uri":"textures/a.jpg"}},{{"uri":"textures/b.jpg"}}],
                "textures":[{{"source":1}},{{"source":0}}],"materials":[{{
                "normalTexture":{{"index":0}},"{slot}":{{"index":1}}}}]}}"#
            )
        };
        std::fs::write(models.join("m.gltf"), model("occlusionTexture")).unwrap();
        sweep(&root).unwrap();
        assert!(!root.join("hub/gone.jpg.ktx2").exists());
        let found = plan(&root).unwrap();
        let of = |name: &str| found.get(&root.join(name)).copied();
        assert_eq!(of("hub/textures/a.jpg"), Some(Role::Occlusion));
        assert_eq!(of("hub/textures/b.jpg"), Some(Role::Normal));
        assert_eq!(of("hub/textures/c.png"), Some(Role::Colour));
        assert_eq!(of("hub/wall-normal.jpg"), Some(Role::Normal));
        assert_eq!(of("hub/shared.jpg"), Some(Role::Normal));
        assert_eq!(of("hub/wall.jpg"), Some(Role::Colour));
        assert_eq!(found.len(), 6);
        // One image cannot be colour here and occlusion there.
        std::fs::write(models.join("n.gltf"), model("emissiveTexture")).unwrap();
        assert!(plan(&root).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_sky_and_the_spell_sheets_are_read_on_the_cpu() {
        for (path, copy) in [
            ("hub/models/textures/a.jpg", true),
            ("arenas/a/models/textures/a.jpg", true),
            ("textures/sky-storm.png", false),
            ("characters/kits/images/b.png", true),
            ("gear/gladiator/textures/chest-orm.jpg", true),
            ("textures/sky.png", false),
            ("textures/sky-dusk.png", false),
            ("vfx/sheets.png", false),
            ("hub/models/a.glb", false),
            ("textures/wood-planks.png.ktx2", false),
        ] {
            assert_eq!(wanted(Path::new(path)), copy, "{path}");
        }
    }
}

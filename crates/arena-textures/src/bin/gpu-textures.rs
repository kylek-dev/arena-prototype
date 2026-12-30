//! `cargo run -p arena-textures --release --bin gpu-textures -- <assets> <cache>`
//!
//! Writes a compressed copy, `<image>.ktx2`, beside every texture under
//! `<assets>` the browser may ask for one of (ADR 0176), and the same file
//! packed for the way, `<image>.ktx2.zst`, which the web server sends as a
//! zstd encoded response. A large one comes in two parts, half its size and
//! what that lacks, `<image>.ktx2.top` (ADR 0223). Copies are kept in `<cache>` by content, so only a
//! texture that changed is compressed again.
//!
//! And the spell effects' stacked PNGs, cut into layers the same two ways:
//! `vfx/sheets-03.rgba` and `.rgba.zst` (ADR 0222).
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use arena_textures::gpu::{Role, VERSION, compress, in_parts, is_cube, plan, split, sweep};
use arena_textures::layers;

const PACKING: i32 = 19;

fn beside(path: &Path, end: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(end);
    name.into()
}

/// Whole or not at all, should the build be stopped half way.
fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let part = beside(path, ".part");
    std::fs::write(&part, bytes)
        .and_then(|()| std::fs::rename(&part, path))
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// Bytes of a texture on the card, to download before the hub shows and
/// after it, and whether all was in the cache.
struct Made {
    raw: u64,
    first: u64,
    later: u64,
    cached: bool,
}

/// Makes the copies of one texture.
fn copy(image: &Path, whole: bool, role: Role, cache: &Path) -> Result<Made, String> {
    let error = |e: std::io::Error| format!("{}: {e}", image.display());
    let bytes = std::fs::read(image).map_err(error)?;
    let mut key = DefaultHasher::new();
    (VERSION, PACKING, role, &bytes).hash(&mut key);
    let cube = is_cube(image);
    if cube {
        cube.hash(&mut key);
    }
    let number = key.finish();
    let kept = cache.join(format!("{number:016x}-{}.ktx2", bytes.len()));
    let mut cached = kept.is_file();
    let file = if cached {
        std::fs::read(&kept).map_err(error)?
    } else {
        let made = compress(&bytes, role, cube).map_err(|e| format!("{}: {e}", image.display()))?;
        write(&kept, &made)?;
        made
    };
    // Each part plain and packed, the packed one from the cache if it was
    // before. Written beside and renamed: a quick build's dist/ is hard
    // links to these files.
    let mut put = |bytes: &[u8], end: &str, name: &str| -> Result<u64, String> {
        let packed = beside(&kept, name);
        let small = match std::fs::read(&packed) {
            Ok(small) => small,
            Err(_) => {
                cached = false;
                let small = zstd::encode_all(bytes, PACKING).map_err(error)?;
                write(&packed, &small)?;
                small
            }
        };
        write(&beside(image, end), bytes)?;
        write(&beside(image, &format!("{end}.zst")), &small)?;
        Ok(small.len() as u64)
    };
    let raw = file.len() as u64;
    let parts = (!whole).then(|| split(&file, number)).flatten();
    let (first, later) = if let Some((half, top)) = parts {
        let first = put(&half, ".ktx2", ".half.zst")?;
        (first, put(&top, ".ktx2.top", ".top.zst")?)
    } else {
        for end in [".ktx2.top", ".ktx2.top.zst"] {
            let old = beside(image, end);
            if old.exists() {
                std::fs::remove_file(&old).map_err(error)?;
            }
        }
        (put(&file, ".ktx2", ".zst")?, 0)
    };
    Ok(Made {
        raw,
        first,
        later,
        cached,
    })
}

/// Cuts one stack into its layers, each plain and packed; the bytes to
/// download.
fn cut(stack: &Path, cache: &Path) -> Result<u64, String> {
    let error = |e: std::io::Error| format!("{}: {e}", stack.display());
    let png = std::fs::read(stack).map_err(error)?;
    let cut = layers::cut(&png).map_err(|e| format!("{}: {e}", stack.display()))?;
    let work = Mutex::new(cut.into_iter().enumerate());
    let one = |layer: usize, texels: &[u8]| -> Result<u64, String> {
        let mut key = DefaultHasher::new();
        (PACKING, texels).hash(&mut key);
        let kept = cache.join(format!("{:016x}-{}.rgba.zst", key.finish(), texels.len()));
        if !kept.is_file() {
            write(&kept, &zstd::encode_all(texels, PACKING).map_err(error)?)?;
        }
        let plain = layers::path(stack, layer);
        write(&plain, texels)?;
        let packed = beside(&plain, ".zst");
        let sent = std::fs::copy(&kept, beside(&packed, ".part")).map_err(error)?;
        std::fs::rename(beside(&packed, ".part"), &packed).map_err(error)?;
        Ok(sent)
    };
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        let worker = || -> Result<u64, String> {
            let mut sent = 0;
            loop {
                let next = work.lock().map_err(|e| e.to_string())?.next();
                let Some((layer, texels)) = next else {
                    return Ok(sent);
                };
                sent += one(layer, &texels)?;
            }
        };
        let workers: Vec<_> = (0..threads).map(|_| scope.spawn(worker)).collect();
        workers.into_iter().try_fold(0, |sent, worker| {
            let done = worker.join();
            Ok(sent + done.unwrap_or_else(|_| Err("a worker panicked".into()))?)
        })
    })
}

fn run(root: &Path, cache: &Path) -> Result<(), String> {
    std::fs::create_dir_all(cache).map_err(|e| format!("{}: {e}", cache.display()))?;
    sweep(root)?;
    let plan = plan(root)?;
    let count = plan.len();
    let work = Mutex::new(plan.into_iter());
    let done = Mutex::new((0, 0, 0, 0));
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        let worker = || -> Result<(), String> {
            loop {
                let next = work.lock().map_err(|e| e.to_string())?.next();
                let Some((image, role)) = next else {
                    return Ok(());
                };
                let whole = !image.strip_prefix(root).is_ok_and(in_parts);
                let made = copy(&image, whole, role, cache)?;
                let mut done = done.lock().map_err(|e| e.to_string())?;
                done.0 += made.raw;
                done.1 += made.first;
                done.2 += made.later;
                done.3 += usize::from(made.cached);
            }
        };
        let workers: Vec<_> = (0..threads).map(|_| scope.spawn(worker)).collect();
        workers.into_iter().try_for_each(|worker| {
            worker
                .join()
                .unwrap_or_else(|_| Err("a worker panicked".into()))
        })
    })?;
    let (raw, first, later, cached) = *done.lock().map_err(|e| e.to_string())?;
    println!(
        "GPU textures: {count} ({cached} from the cache), {} MB on the GPU, {} MB to download, {} MB of them later",
        raw / 1_000_000,
        (first + later) / 1_000_000,
        later / 1_000_000
    );
    for stack in layers::STACKS.map(|stack| root.join(stack)) {
        if stack.is_file() {
            let sent = cut(&stack, cache)?;
            println!(
                "{} in layers: {} MB to download",
                stack.display(),
                sent / 1_000_000
            );
        }
    }
    Ok(())
}

fn main() {
    let arguments: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [root, cache] = &arguments[..] else {
        eprintln!("usage: gpu-textures <assets> <cache>");
        std::process::exit(2);
    };
    if let Err(error) = run(root, cache) {
        eprintln!("gpu-textures: {error}");
        std::process::exit(1);
    }
}

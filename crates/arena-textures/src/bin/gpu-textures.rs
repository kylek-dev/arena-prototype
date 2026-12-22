//! `cargo run -p arena-textures --release --bin gpu-textures -- <assets> <cache>`
//!
//! Writes a compressed copy, `<image>.ktx2`, beside every texture under
//! `<assets>` the browser may ask for one of (ADR 0176), and the same file
//! packed for the way, `<image>.ktx2.zst`, which the web server sends as a
//! zstd encoded response. Copies are kept in `<cache>` by content, so only a
//! texture that changed is compressed again.
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use arena_textures::gpu::{Role, VERSION, compress, plan, sweep};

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

/// Makes the copies of one texture; the bytes of each and whether they were
/// already in the cache.
fn copy(image: &Path, role: Role, cache: &Path) -> Result<(u64, u64, bool), String> {
    let error = |e: std::io::Error| format!("{}: {e}", image.display());
    let bytes = std::fs::read(image).map_err(error)?;
    let mut key = DefaultHasher::new();
    (VERSION, PACKING, role, &bytes).hash(&mut key);
    let kept = cache.join(format!("{:016x}-{}.ktx2", key.finish(), bytes.len()));
    let packed = beside(&kept, ".zst");
    let cached = kept.is_file() && packed.is_file();
    if !cached {
        let made = compress(&bytes, role).map_err(|e| format!("{}: {e}", image.display()))?;
        let small = zstd::encode_all(&made[..], PACKING).map_err(error)?;
        write(&packed, &small)?;
        write(&kept, &made)?;
    }
    let raw = std::fs::copy(&kept, beside(image, ".ktx2")).map_err(error)?;
    let sent = std::fs::copy(&packed, beside(image, ".ktx2.zst")).map_err(error)?;
    Ok((raw, sent, cached))
}

fn run(root: &Path, cache: &Path) -> Result<(), String> {
    std::fs::create_dir_all(cache).map_err(|e| format!("{}: {e}", cache.display()))?;
    sweep(root)?;
    let plan = plan(root)?;
    let count = plan.len();
    let work = Mutex::new(plan.into_iter());
    let done = Mutex::new((0, 0, 0));
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        let worker = || -> Result<(), String> {
            loop {
                let next = work.lock().map_err(|e| e.to_string())?.next();
                let Some((image, role)) = next else {
                    return Ok(());
                };
                let (raw, sent, cached) = copy(&image, role, cache)?;
                let mut done = done.lock().map_err(|e| e.to_string())?;
                *done = (done.0 + raw, done.1 + sent, done.2 + usize::from(cached));
            }
        };
        let workers: Vec<_> = (0..threads).map(|_| scope.spawn(worker)).collect();
        workers.into_iter().try_for_each(|worker| {
            worker
                .join()
                .unwrap_or_else(|_| Err("a worker panicked".into()))
        })
    })?;
    let (raw, sent, cached) = *done.lock().map_err(|e| e.to_string())?;
    println!(
        "GPU textures: {count} ({cached} from the cache), {} MB on the GPU, {} MB to download",
        raw / 1_000_000,
        sent / 1_000_000
    );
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

use std::path::PathBuf;
use std::time::SystemTime;

use bevy::prelude::*;

use crate::spell_vfx::{
    registry::{PATH, Registry},
    visual_files::join::joined,
};

/// The source files the lab watches, and when each last changed.
#[derive(Default)]
pub(super) struct Watched {
    times: Vec<(PathBuf, Option<SystemTime>)>,
    next: f32,
}

/// The looks the lab reads: assets/data/visuals/, or the folder (or the
/// one file with all of them) `ARENA_VISUALS` names, to try looks
/// without editing the shipped ones.
fn visuals() -> PathBuf {
    std::env::var_os("ARENA_VISUALS").map_or_else(
        || {
            PathBuf::from(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../assets/data/visuals"
            ))
        },
        PathBuf::from,
    )
}

/// The text of the looks at `path`.
fn read(path: &std::path::Path) -> std::io::Result<String> {
    if !path.is_dir() {
        return std::fs::read_to_string(path);
    }
    // Errors name the shipped files from the repository's root.
    let own = std::env::var_os("ARENA_VISUALS").map(|_| path.display().to_string());
    joined(path, own.as_deref().unwrap_or(PATH))
}

/// Reads the looks as they are on disk now, over those built in, so a
/// tuning edit needs no rebuild.
pub(super) fn begin() {
    let path = visuals();
    if let Ok(text) = read(&path) {
        replace(&path, &text);
    }
}

/// Makes `text` the registry; an invalid one is reported and ignored.
fn replace(path: &std::path::Path, text: &str) -> bool {
    match Registry::parse(text, arena_sim::data::CombatData::embedded()) {
        Ok(registry) => {
            Registry::replace(registry);
            info!("VFX lab: looks from {}", path.display());
            true
        }
        Err(errors) => {
            error!(
                "VFX lab: {} is invalid:\n{}",
                path.display(),
                errors.join("\n")
            );
            false
        }
    }
}

fn sources() -> [PathBuf; 3] {
    let root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    [
        visuals(),
        root.join("assets/vfx/effects.png"),
        root.join("assets/vfx/sheets.png"),
    ]
}

/// When `path`, or anything in it if it is a folder, last changed.
fn modified(path: &PathBuf) -> Option<SystemTime> {
    let inside = std::fs::read_dir(path).into_iter().flatten().flatten();
    inside
        .filter_map(|entry| modified(&entry.path()))
        .chain(std::fs::metadata(path).and_then(|m| m.modified()))
        .max()
}

/// Twice a second: an edited file of the looks replaces the registry (an
/// invalid one is reported and ignored); an edited effects.png or
/// sheets.png is copied where the client serves it from and reloaded.
/// The files `[fx_assets]` names and their sizes are read once, as the
/// lab starts.
pub(super) fn watch(
    mut watched: Local<Watched>,
    time: Res<Time>,
    server: Res<AssetServer>,
    mut practice: ResMut<crate::Practice>,
) {
    watched.next -= time.delta_secs();
    if watched.next > 0.0 {
        return;
    }
    watched.next = 0.5;
    if watched.times.is_empty() {
        watched.times = sources()
            .into_iter()
            .map(|p| {
                let t = modified(&p);
                (p, t)
            })
            .collect();
        return;
    }
    for i in 0..watched.times.len() {
        let path = watched.times[i].0.clone();
        let now = modified(&path);
        if now == watched.times[i].1 {
            continue;
        }
        watched.times[i].1 = now;
        if i == 0 {
            let Ok(text) = read(&path) else {
                continue;
            };
            if replace(&path, &text) {
                // Effects in flight refer to the old emitters.
                practice.vfx.fx.clear();
            }
        } else {
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            let served = format!(
                "{}/../../web/public/assets/vfx/{name}",
                env!("CARGO_MANIFEST_DIR")
            );
            if std::fs::copy(&path, &served).is_ok() {
                server.reload(format!("vfx/{name}"));
                info!("VFX lab: reloaded {}", path.display());
            }
        }
    }
}

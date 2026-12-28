//! Joins the files of `assets/data/visuals/` into the one text built in
//! (ADR 0213), so that a new file there needs no list.
use std::{env, fs, path::Path};

#[path = "src/spell_vfx/visual_files/join.rs"]
mod join;

fn main() {
    let folder = "../../assets/data/visuals";
    // A folder counts with all in it.
    println!("cargo::rerun-if-changed={folder}");
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=src/spell_vfx/visual_files/join.rs");
    let text = join::joined(Path::new(folder), "assets/data/visuals")
        .unwrap_or_else(|error| panic!("{folder}: {error}"));
    let out = env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR");
    let out = Path::new(&out).join("visuals.toml");
    // Untouched where it says the same, so nothing is compiled for it.
    if fs::read_to_string(&out).ok().as_deref() != Some(text.as_str()) {
        fs::write(&out, text).unwrap_or_else(|error| panic!("{}: {error}", out.display()));
    }
}

//! Puts the files of a folder of visuals together (ADR 0213). The build
//! script has this file too, so it uses nothing but the standard library;
//! `scripts/live-data-server.mjs` and `scripts/visual_files.py` do the same.

/// Before the path of each file, on a line of its own: a comment to TOML.
pub(crate) const MARK: &str = "#@ ";

/// Every `.toml` file under `folder`, in the order of their paths, each
/// named as in the folder `name`.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn joined(folder: &std::path::Path, name: &str) -> std::io::Result<String> {
    fn collect(
        folder: &std::path::Path,
        name: &str,
        files: &mut Vec<(String, String)>,
    ) -> std::io::Result<()> {
        for entry in std::fs::read_dir(folder)? {
            let path = entry?.path();
            let own = path.file_name().unwrap_or_default().to_string_lossy();
            let name = format!("{name}/{own}");
            if own.starts_with('.') {
                // An editor's.
            } else if path.is_dir() {
                collect(&path, &name, files)?;
            } else if own.ends_with(".toml") {
                files.push((name, std::fs::read_to_string(&path)?));
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    collect(folder, name, &mut files)?;
    files.sort();
    let mut text = String::new();
    for (name, own) in &files {
        // An empty line between two, as between two sections of one.
        text += &format!("{MARK}{name}\n{own}\n");
    }
    Ok(text)
}

//! The client's data files, built into the program, and in a development
//! session as they are saved, without a build
//! ([ADR 0210](../../../docs/decisions/0210-saved-data-without-a-build.md)).
//!
//! Every reader takes its file from a [`Data`]. Built plainly, as the game is
//! shipped, that is the text built in and nothing else: what follows the
//! page is compiled only with the feature `live-data`, and even then asks
//! nothing unless Vite's dev server made the page. What the rules read
//! (`CombatData`, the hub's plan, the maps) is never taken this way: the
//! server has its own, and the client must agree with it.
use std::sync::OnceLock;
#[cfg(any(test, feature = "live-data"))]
use std::sync::{PoisonError, RwLock};

/// One data file, read by `parse` when first asked for.
pub(crate) struct Data<T: 'static> {
    /// Where it lives in the repository.
    pub path: &'static str,
    built: &'static str,
    parse: fn(&str) -> Result<T, String>,
    first: OnceLock<T>,
    /// The last good one saved since.
    #[cfg(any(test, feature = "live-data"))]
    saved: RwLock<Option<&'static T>>,
}

impl<T: Send + Sync> Data<T> {
    pub(crate) const fn new(
        path: &'static str,
        built: &'static str,
        parse: fn(&str) -> Result<T, String>,
    ) -> Self {
        Self {
            path,
            built,
            parse,
            first: OnceLock::new(),
            #[cfg(any(test, feature = "live-data"))]
            saved: RwLock::new(None),
        }
    }

    pub(crate) fn get(&'static self) -> &'static T {
        #[cfg(any(test, feature = "live-data"))]
        if let Some(saved) = *self.saved.read().unwrap_or_else(PoisonError::into_inner) {
            return saved;
        }
        self.first
            .get_or_init(|| first(self.path, self.built, self.parse).0)
    }

    /// Whether `text` could take the file's place.
    #[cfg(any(test, feature = "live-data"))]
    pub(crate) fn check(&self, text: &str) -> Result<(), String> {
        (self.parse)(text).map(drop)
    }

    /// Puts `text` in the file's place, or changes nothing and says why. The
    /// one before is leaked, as a reference to it may still be held.
    #[cfg(any(test, feature = "live-data"))]
    fn save(&self, text: &str) -> Result<(), String> {
        let new: &'static T = Box::leak(Box::new((self.parse)(text)?));
        *self.saved.write().unwrap_or_else(PoisonError::into_inner) = Some(new);
        Ok(())
    }
}

/// The file at `path` to start with, and its text where that is not the one
/// built in: in a development session as it is saved now.
pub(crate) fn first<T>(
    path: &str,
    built: &str,
    parse: impl Fn(&str) -> Result<T, String>,
) -> (T, Option<String>) {
    #[cfg(any(test, feature = "live-data"))]
    match start_with(page::file(path), built, &parse) {
        Ok(Some((value, text))) => return (value, Some(text)),
        Ok(None) => {}
        Err(error) => tell(&serde_json::json!({ "source": path, "errors": [error] })),
    }
    let value = parse(built).unwrap_or_else(|error| panic!("{path} is invalid:\n{error}"));
    (value, None)
}

/// `saved` read, unless it is what is built in.
#[cfg(any(test, feature = "live-data"))]
fn start_with<T>(
    saved: Option<String>,
    built: &str,
    parse: impl Fn(&str) -> Result<T, String>,
) -> Result<Option<(T, String)>, String> {
    let Some(text) = saved.filter(|text| text != built) else {
        return Ok(None);
    };
    parse(&text).map(|value| Some((value, text)))
}

/// What a saved file does to a running game.
#[cfg(any(test, feature = "live-data"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Taken {
    /// It shows from the next frame.
    Now,
    /// So does this one, on weapons put in the hands anew.
    Weapons,
    /// It is good, and is read as the page loads.
    OnReload,
}

/// Takes the saved file at `path`, one of those that are neither looks nor a
/// shader (`infusion_lab::reload` has these); `None`: it needs a build.
#[cfg(any(test, feature = "live-data"))]
pub(crate) fn take(path: &str, text: &str) -> Option<Result<Taken, String>> {
    use crate::*;
    fn now<T: Send + Sync>(file: &Data<T>, text: &str) -> Result<Taken, String> {
        file.save(text).map(|()| Taken::Now)
    }
    fn later<T: Send + Sync>(file: &Data<T>, text: &str) -> Result<Taken, String> {
        file.check(text).map(|()| Taken::OnReload)
    }
    macro_rules! files {
        ($($how:ident: $($file:expr),+;)+) => {
            $($(if path == $file.path { return Some($how(&$file, text)); })+)+
        };
    }
    if path == weapon_hold::HOLDS.path {
        let saved = weapon_hold::HOLDS.save(text);
        return Some(saved.map(|()| Taken::Weapons));
    }
    files! {
        // The page sends the preset's numbers each frame, and takes them
        // from the saved file once it is told that this one is good.
        now: lighting::PRESET, hub::LOOK;
        later: animation_lod::ANIMATION, gpu_culling::CULLING,
            hub::BUILDINGS, hub::MANIFEST, loading::LOADING, proving::GROUND,
            shadow_casters::SHADOWS, stations::STATIONS;
    }
    if let Some(checked) = audio::check(path, text) {
        return Some(checked.map(|()| Taken::OnReload));
    }
    let (_, scene) = arena_scene::SCENES
        .iter()
        .find(|(_, scene)| scene.path == path)?;
    Some(later(scene, text))
}

/// Whether the page is a development session's.
#[cfg(feature = "live-data")]
pub(crate) fn asked() -> bool {
    page::open()
}

/// Takes what the page's dev server saw saved since the last frame.
#[cfg(feature = "live-data")]
pub(crate) fn read(mut inbox: bevy::prelude::ResMut<crate::infusion_lab::reload::Inbox>) {
    while let Some(text) = page::take() {
        match crate::infusion_lab::parse(&text) {
            Ok(message) => inbox.0.push(message),
            Err(error) => tell(&serde_json::json!({ "error": error })),
        }
    }
}

#[cfg(any(test, feature = "live-data"))]
pub(crate) fn tell(what: &serde_json::Value) {
    page::tell(&what.to_string());
}

/// The line to the page; its side is `web/dev/live-data.ts`.
#[cfg(all(target_arch = "wasm32", feature = "live-data"))]
mod page {
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen(
        inline_js = "export function live_data_open() { return typeof globalThis.liveData === 'object'; } export function live_data_file(path) { return globalThis.liveData?.file(path); } export function live_data_take() { return globalThis.liveData.take(); } export function live_data_tell(json) { globalThis.liveData?.tell(json); }"
    )]
    extern "C" {
        fn live_data_open() -> bool;
        fn live_data_file(path: &str) -> Option<String>;
        fn live_data_take() -> Option<String>;
        fn live_data_tell(json: &str);
    }
    pub(super) fn open() -> bool {
        live_data_open()
    }
    pub(super) fn file(path: &str) -> Option<String> {
        live_data_file(path)
    }
    pub(super) fn take() -> Option<String> {
        live_data_take()
    }
    pub(super) fn tell(json: &str) {
        live_data_tell(json);
    }
}

/// Natively there is no page.
#[cfg(all(
    not(all(target_arch = "wasm32", feature = "live-data")),
    any(test, feature = "live-data")
))]
mod page {
    #[cfg(feature = "live-data")]
    pub(super) fn open() -> bool {
        false
    }
    pub(super) fn file(_: &str) -> Option<String> {
        None
    }
    #[cfg(feature = "live-data")]
    pub(super) fn take() -> Option<String> {
        None
    }
    pub(super) fn tell(_: &str) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(text: &str) -> Result<u32, String> {
        text.parse().map_err(|_| format!("`{text}` is no number"))
    }

    #[test]
    fn a_saved_file_takes_the_place_of_the_one_built_in() {
        static FILE: Data<u32> = Data::new("a.toml", "1", number);
        assert_eq!(*FILE.get(), 1);
        FILE.save("2").unwrap();
        assert_eq!(*FILE.get(), 2);
    }

    #[test]
    fn a_bad_one_changes_nothing_and_says_why() {
        static FILE: Data<u32> = Data::new("a.toml", "1", number);
        assert_eq!(FILE.save("x").unwrap_err(), "`x` is no number");
        assert_eq!(*FILE.get(), 1);
        FILE.save("2").unwrap();
        assert!(FILE.save("").is_err());
        assert_eq!(*FILE.get(), 2, "the last good one stays");
        assert!(FILE.check("3").is_ok() && FILE.check("x").is_err());
        assert_eq!(*FILE.get(), 2, "looking at one does not take it");
    }

    #[test]
    fn a_page_starts_with_the_saved_file_and_else_the_built_one() {
        let start = |saved: Option<&str>| start_with(saved.map(str::to_owned), "1", number);
        assert_eq!(start(None), Ok(None));
        assert_eq!(start(Some("1")), Ok(None), "read once");
        assert_eq!(start(Some("2")), Ok(Some((2, "2".to_owned()))));
        assert!(start(Some("x")).is_err());
        assert_eq!(first("a.toml", "1", number), (1, None));
    }

    /// Each file as it is, and cut short.
    #[test]
    fn every_file_the_client_reads_is_known_and_a_broken_one_refused() {
        let root = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
        for (path, taken) in [
            ("assets/data/weapon_holds.toml", Taken::Weapons),
            ("assets/lighting.json", Taken::Now),
            ("assets/hub/look.json", Taken::Now),
            ("assets/data/ambience.toml", Taken::OnReload),
            ("assets/data/animation.toml", Taken::OnReload),
            ("assets/data/culling.toml", Taken::OnReload),
            ("assets/data/loading.toml", Taken::OnReload),
            ("assets/data/proving.toml", Taken::OnReload),
            ("assets/data/shadows.toml", Taken::OnReload),
            ("assets/data/sounds.toml", Taken::OnReload),
            ("assets/hub/buildings.json", Taken::OnReload),
            ("assets/hub/models/models.json", Taken::OnReload),
            ("assets/hub/stations.json", Taken::OnReload),
            (
                "assets/arenas/drowned-cathedral/scene.json",
                Taken::OnReload,
            ),
            ("assets/arenas/candle-crypt/scene.json", Taken::OnReload),
        ] {
            let text = std::fs::read_to_string(root.join(path)).unwrap();
            assert_eq!(take(path, &text), Some(Ok(taken)), "{path}");
            for bad in ["not = [data", "{}", "nonsense = 1"] {
                assert!(matches!(take(path, bad), Some(Err(_))), "{path}: {bad}");
            }
        }
    }

    #[test]
    fn what_the_rules_read_is_never_taken() {
        for path in [
            "assets/data/combat.toml",
            "assets/data/classes/gladiator.toml",
            "assets/hub/town.json",
            "assets/maps/colosseum.json",
        ] {
            assert_eq!(take(path, ""), None, "{path}");
        }
    }
}

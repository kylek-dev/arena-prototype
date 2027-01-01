//! The page's stand-in natively: environment variables, and what tests,
//! stills and the labs put in place of the browser (`browser.rs`).
/// The glows to try on natively: `ARENA_GLOW=<id>[,<id>]` (the VFX
/// lab's `--glow` sets them itself).
pub fn glow_request() -> Option<String> {
    std::env::var("ARENA_GLOW")
        .ok()
        .filter(|text| !text.is_empty())
}
/// The armor to wear natively: `ARENA_GEAR=gladiator[,-<slot>][,@<fighter>]`
/// (`worn_gear::Wearing`).
pub fn gear_request() -> Option<String> {
    std::env::var("ARENA_GEAR")
        .ok()
        .filter(|text| !text.is_empty())
}
/// Numbers from an environment variable, as the browser shell's
/// callbacks would supply them: `"4,1,1,0"`, or `"3=80,29=700"` to set
/// single positions. Offscreen stills use these to compare settings.
fn overrides<const N: usize>(variable: &str) -> [Option<f64>; N] {
    let mut values = [None; N];
    let text = std::env::var(variable).unwrap_or_default();
    for (position, entry) in text.split(',').enumerate() {
        let (index, value) = match entry.split_once('=') {
            Some((index, value)) => (index.trim().parse().ok(), value),
            None => (Some(position), entry),
        };
        if let (Some(index), Ok(value)) = (index, value.trim().parse())
            && index < N
        {
            values[index] = Some(value);
        }
    }
    values
}
pub fn read_lighting() -> super::lighting::Settings {
    let mut settings = super::lighting::Settings::from_values(overrides::<
        { super::lighting::VALUE_COUNT },
    >("ARENA_LIGHTING"));
    if let Some(exposure) = *HUB_EXPOSURE.lock().unwrap() {
        settings.hub_exposure = exposure;
    }
    settings
}
/// The hub's exposure a still tries in place of the preset's.
pub static HUB_EXPOSURE: std::sync::Mutex<Option<f32>> = std::sync::Mutex::new(None);
pub fn read_sheathed() -> bool {
    false
}
pub fn read_graphics() -> super::graphics::Settings {
    // With nothing set, the same defaults as an older browser shell with
    // no callback.
    super::graphics::Settings::from_values(overrides::<{ super::graphics::VALUE_COUNT }>(
        "ARENA_GRAPHICS",
    ))
}
/// Full unless `ARENA_GRAPHICS` sets its position (`7=0` for none).
pub fn read_camera_shake() -> f32 {
    const AT: usize = super::graphics::VALUE_COUNT;
    super::camera_shake::strength(overrides::<{ AT + 1 }>("ARENA_GRAPHICS")[AT])
}
/// The default unless `ARENA_GRAPHICS` sets its position (`8=75`).
pub fn read_field_of_view() -> Option<f64> {
    const AT: usize = super::graphics::VALUE_COUNT + 1;
    overrides::<{ AT + 1 }>("ARENA_GRAPHICS")[AT]
}
/// Full unless `ARENA_GRAPHICS` says otherwise (`9=0` for reduced).
pub fn read_weather() -> super::graphics::Weather {
    const AT: usize = super::graphics::Weather::AT;
    super::graphics::Weather::from_value(overrides::<{ AT + 1 }>("ARENA_GRAPHICS")[AT])
}
pub fn read_hover() -> Option<bevy::prelude::Vec2> {
    None
}
pub fn character_model() -> Option<String> {
    // The VFX lab's kits, or a prepared character for an offscreen
    // still (`still::run`).
    if APPEARANCE.lock().unwrap().is_some() {
        return Some(super::appearance::KITS_MODEL.to_owned());
    }
    std::env::var("ARENA_CHARACTER").ok()
}
/// The fighters' looks, set by the native VFX lab: there is no page to
/// resolve them.
pub static APPEARANCE: std::sync::Mutex<Option<(f64, String)>> = std::sync::Mutex::new(None);
pub fn read_appearance() -> Option<(f64, String)> {
    APPEARANCE.lock().unwrap().clone()
}
pub fn read_preview() -> super::appearance::Preview {
    PREVIEW.lock().unwrap().unwrap_or_default()
}
pub static PREVIEW: std::sync::Mutex<Option<super::appearance::Preview>> =
    std::sync::Mutex::new(None);
pub fn read_input() -> crate::controls::Input {
    crate::controls::Input::default()
}
pub fn publish(_: &str) {}
/// A native build takes textures whole and never asks (`sharpen.rs`).
pub fn ask_top(_: &str) -> u32 {
    0
}
pub fn top_size(_: u32) -> Option<Option<usize>> {
    Some(None)
}
pub fn read_top(_: u32, _: usize, _: &mut [u8]) {}
pub fn drop_top(_: u32) {}
/// There is no admin panel natively; `ARENA_PROVING` opens the Proving
/// Ground there, for offscreen stills.
pub fn read_admin() -> Option<String> {
    static ASKED: std::sync::Once = std::sync::Once::new();
    let mut asked = None;
    ASKED.call_once(|| asked = std::env::var("ARENA_PROVING").ok());
    asked
}
pub fn admin_state(_: &str) {}
pub fn interact_unit(_: &str) {}
pub fn interact_station(_: &str) {}
/// The VFX lab is opened natively through `vfx_lab::native::run`,
/// whose picker is the keyboard and the window's title.
pub fn lab_request() -> Option<String> {
    None
}
pub fn lab_picker(_: &str) {}
pub fn lab_pick() -> Option<usize> {
    None
}
pub fn lab_show(_: usize) {}
/// Tests stand in for the browser's socket through these: the feed's
/// frames are consumed when read.
/// Held by each test that feeds the network: they share one feed.
#[cfg(test)]
pub static NETWORK_TESTS: std::sync::Mutex<()> = std::sync::Mutex::new(());
pub static NETWORK: std::sync::Mutex<Option<super::network::Feed>> = std::sync::Mutex::new(None);
pub static SENT: std::sync::Mutex<Vec<Vec<u8>>> = std::sync::Mutex::new(Vec::new());
pub static NETWORK_STATUS: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
pub static NETWORK_APPEARANCES: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
pub static NETWORK_HANDLES: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
pub static NETWORK_TAGS: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
pub static NETWORK_COSMETICS: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
pub fn read_network() -> Option<super::network::Feed> {
    NETWORK
        .lock()
        .unwrap()
        .as_mut()
        .map(|feed| super::network::Feed {
            generation: feed.generation,
            frames: std::mem::take(&mut feed.frames),
        })
}
pub fn send_network(frame: &[u8]) {
    SENT.lock().unwrap().push(frame.to_vec());
}
pub fn network_status(json: &str) {
    *NETWORK_STATUS.lock().unwrap() = Some(json.to_owned());
}
pub fn network_appearances(json: &str) {
    *NETWORK_APPEARANCES.lock().unwrap() = Some(json.to_owned());
}
pub fn network_handles(json: &str) {
    *NETWORK_HANDLES.lock().unwrap() = Some(json.to_owned());
}
pub fn network_cosmetics(json: &str) {
    *NETWORK_COSMETICS.lock().unwrap() = Some(json.to_owned());
}
pub fn network_tags(json: &str) {
    *NETWORK_TAGS.lock().unwrap() = Some(json.to_owned());
}
pub fn read_map() -> Option<(f64, String)> {
    MAP.lock().unwrap().clone()
}
/// Natively there is no launcher: the arena shows from the start.
pub fn wants_arena() -> bool {
    true
}
pub fn map_status(json: &str) {
    *STATUS.lock().unwrap() = Some(json.to_owned());
}
/// Tests stand in for the browser editor through these. Systems run on
/// worker threads, so these are process-wide rather than thread-local.
pub static MAP: std::sync::Mutex<Option<(f64, String)>> = std::sync::Mutex::new(None);
pub static STATUS: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
/// Natively Bevy compiles pipelines on its own threads.
pub fn pipelines_beside_frames(_at_once: u32) -> Option<usize> {
    None
}

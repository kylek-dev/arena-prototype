//! The page behind the engine in the browser: what it asks of the shell
//! (`globalThis.arenaShell`) and tells it. `native.rs` has the same functions
//! for tests, stills and the labs.
use crate::controls::Input;
use bevy::prelude::Vec2;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
#[wasm_bindgen(inline_js = "\
        export function arena_character() { const id = globalThis.arenaShell.characterModel; return typeof id === 'string' ? id : undefined; } \
        export function arena_input() { return globalThis.arenaShell.readInput(); } \
        export function arena_hover() { return globalThis.arenaShell.readHover?.() ?? []; } \
        export function arena_graphics() { return globalThis.arenaShell.readGraphics?.() ?? []; } \
        export function arena_sheathed() { return globalThis.arenaShell.readSheathed?.() === true; } \
        export function arena_lighting() { return globalThis.arenaShell.readLighting?.() ?? []; } \
        export function arena_interact(tag) { globalThis.arenaShell.onInteractUnit?.(tag); } \
        export function arena_interact_station(id) { globalThis.arenaShell.onInteractStation?.(id); } \
        export function arena_state(json) { globalThis.arenaShell.onState(JSON.parse(json)); } \
        export function arena_wants_map() { return globalThis.arenaShell.wantsArena?.() !== false; } \
        export function arena_map() { return globalThis.arenaShell.readMap?.() ?? []; } \
        export function arena_map_status(json) { globalThis.arenaShell.onMapStatus?.(JSON.parse(json)); } \
        export function arena_appearance() { return globalThis.arenaShell.readAppearance?.() ?? []; } \
        export function arena_preview() { return globalThis.arenaShell.readPreview?.() ?? []; } \
        export function arena_network() { return globalThis.arenaShell.readNetwork?.() ?? []; } \
        export function arena_network_send(frame) { globalThis.arenaShell.sendNetwork?.(frame.slice()); } \
        export function arena_network_status(json) { globalThis.arenaShell.onNetwork?.(JSON.parse(json)); } \
        export function arena_network_appearances(json) { globalThis.arenaShell.onAppearances?.(JSON.parse(json)); } \
        export function arena_network_handles(json) { globalThis.arenaShell.onHandles?.(JSON.parse(json)); } \
        export function arena_network_tags(json) { globalThis.arenaShell.onTags?.(JSON.parse(json)); } \
        export function arena_network_cosmetics(json) { globalThis.arenaShell.onCosmetics?.(JSON.parse(json)); } \
        export function arena_vfx_lab() { const what = new URLSearchParams(globalThis.location?.search ?? '').get('vfxlab'); return typeof what === 'string' ? what : undefined; } \
        export function arena_vfx_lab_picker(looks) { const select = document.createElement('select'); select.id = 'vfx-lab-picker'; select.setAttribute('aria-label', 'VFX lab look'); select.style.position = 'fixed'; select.style.top = '8px'; select.style.left = '50%'; select.style.transform = 'translateX(-50%)'; select.style.zIndex = '1000'; looks.split('\\n').forEach((look, index) => { const option = document.createElement('option'); option.value = String(index); option.textContent = look; select.appendChild(option); }); select.addEventListener('change', () => { globalThis.arenaVfxLabPick = Number(select.value); }); document.body.appendChild(select); } \
        export function arena_vfx_lab_pick() { const pick = globalThis.arenaVfxLabPick; globalThis.arenaVfxLabPick = undefined; return typeof pick === 'number' ? pick : undefined; } \
        export function arena_vfx_lab_show(index) { const select = document.getElementById('vfx-lab-picker'); if (select) select.value = String(index); }")]
extern "C" {
    fn arena_character() -> Option<String>;
    fn arena_input() -> js_sys::Array;
    fn arena_hover() -> js_sys::Array;
    fn arena_graphics() -> js_sys::Array;
    fn arena_sheathed() -> bool;
    fn arena_lighting() -> js_sys::Array;
    fn arena_state(json: &str);
    fn arena_interact(tag: &str);
    fn arena_interact_station(id: &str);
    fn arena_map() -> js_sys::Array;
    fn arena_wants_map() -> bool;
    fn arena_map_status(json: &str);
    fn arena_appearance() -> js_sys::Array;
    fn arena_preview() -> js_sys::Array;
    fn arena_network() -> js_sys::Array;
    fn arena_network_send(frame: &[u8]);
    fn arena_network_status(json: &str);
    fn arena_network_appearances(json: &str);
    fn arena_network_handles(json: &str);
    fn arena_network_tags(json: &str);
    fn arena_network_cosmetics(json: &str);
    fn arena_vfx_lab() -> Option<String>;
    fn arena_vfx_lab_picker(looks: &str);
    fn arena_vfx_lab_pick() -> Option<u32>;
    fn arena_vfx_lab_show(index: u32);
}
#[wasm_bindgen(
    inline_js = "export function arena_glow() { const what = new URLSearchParams(globalThis.location?.search ?? '').get('glow'); return typeof what === 'string' ? what : undefined; }"
)]
extern "C" {
    fn arena_glow() -> Option<String>;
}
/// The page's `?glow=<id>[,<id>]`: weapon glows the player tries on
/// (ADR 0150), a development switch.
pub fn glow_request() -> Option<String> {
    arena_glow().filter(|what| !what.is_empty())
}
#[wasm_bindgen(
    inline_js = "export function arena_gear() { const what = new URLSearchParams(globalThis.location?.search ?? '').get('gear'); return typeof what === 'string' ? what : undefined; }"
)]
extern "C" {
    fn arena_gear() -> Option<String>;
}
/// The page's `?gear=gladiator[,-<slot>]`: armor every fighter wears
/// (`worn_gear`), a development switch.
pub fn gear_request() -> Option<String> {
    arena_gear().filter(|what| !what.is_empty())
}
/// The VFX lab's picker on the page: a list of `looks` (one per line).
pub fn lab_picker(looks: &str) {
    arena_vfx_lab_picker(looks);
}
/// The look chosen in the picker since the last call, if any.
pub fn lab_pick() -> Option<usize> {
    arena_vfx_lab_pick().map(|index| index as usize)
}
/// Shows look `index` as the picker's choice.
pub fn lab_show(index: usize) {
    arena_vfx_lab_show(index as u32);
}
/// The VFX lab's `?vfxlab=` parameter, if the page has one (ADR 0130).
pub fn lab_request() -> Option<String> {
    arena_vfx_lab().filter(|what| !what.is_empty())
}
/// The runtime's match feed as `[generation, ...frames]`; `None` when
/// there is no match (older shells send nothing).
pub fn read_network() -> Option<super::network::Feed> {
    let values = arena_network();
    let generation = values
        .get(0)
        .as_f64()
        .filter(|g| g.is_finite() && *g >= 0.0 && *g <= f64::from(u32::MAX))?
        as u32;
    let frames = (1..values.length())
        .filter_map(|i| values.get(i).dyn_into::<js_sys::Uint8Array>().ok())
        .map(|frame| frame.to_vec())
        .collect();
    Some(super::network::Feed { generation, frames })
}
pub fn send_network(frame: &[u8]) {
    arena_network_send(frame);
}
pub fn network_status(json: &str) {
    arena_network_status(json);
}
pub fn network_appearances(json: &str) {
    arena_network_appearances(json);
}
pub fn network_handles(json: &str) {
    arena_network_handles(json);
}
pub fn network_cosmetics(json: &str) {
    arena_network_cosmetics(json);
}
pub fn network_tags(json: &str) {
    arena_network_tags(json);
}
/// The player's appearance spec as `[revision, json]`; older shells send none.
pub fn read_appearance() -> Option<(f64, String)> {
    let values = arena_appearance();
    let revision = values.get(0).as_f64().filter(|r| r.is_finite())?;
    Some((revision, values.get(1).as_string()?))
}
pub fn read_preview() -> super::appearance::Preview {
    let values = arena_preview();
    super::appearance::Preview::from_values(
        values.get(0).as_f64(),
        values.get(1).as_f64(),
        values.get(2).as_f64(),
        values.get(3).as_f64(),
    )
}
/// The editor's current map as `[revision, json]`; older shells send none.
pub fn read_map() -> Option<(f64, String)> {
    let values = arena_map();
    let revision = values.get(0).as_f64().filter(|r| r.is_finite())?;
    Some((revision, values.get(1).as_string()?))
}
/// Whether the page shows an arena without a match: practice, or the
/// character maker over it. Not in the hub or behind the launcher.
pub fn wants_arena() -> bool {
    arena_wants_map()
}
pub fn map_status(json: &str) {
    arena_map_status(json);
}
pub fn character_model() -> Option<String> {
    arena_character()
}
pub fn read_graphics() -> super::graphics::Settings {
    let values = arena_graphics();
    super::graphics::Settings::from_values(std::array::from_fn(|index| {
        values.get(index as u32).as_f64()
    }))
}
/// The "Camera shake" setting, the graphics channel's last value.
pub fn read_camera_shake() -> f32 {
    let at = super::graphics::VALUE_COUNT as u32;
    super::camera_shake::strength(arena_graphics().get(at).as_f64())
}
/// The "Field of view" setting, after the camera shake: degrees across
/// a 16:9 screen, or nothing from an older shell.
pub fn read_field_of_view() -> Option<f64> {
    let at = super::graphics::VALUE_COUNT as u32 + 1;
    arena_graphics().get(at).as_f64()
}
/// The "Weather" setting, after the field of view.
pub fn read_weather() -> super::graphics::Weather {
    let at = super::graphics::Weather::AT as u32;
    super::graphics::Weather::from_value(arena_graphics().get(at).as_f64())
}
/// The local player's sheath keybind state.
pub fn read_sheathed() -> bool {
    arena_sheathed()
}
pub fn read_lighting() -> super::lighting::Settings {
    let values = arena_lighting();
    super::lighting::Settings::from_values::<{ super::lighting::VALUE_COUNT }>(std::array::from_fn(
        |i| values.get(i as u32).as_f64(),
    ))
}
pub fn read_hover() -> Option<Vec2> {
    let a = arena_hover();
    let x = a.get(0).as_f64()? as f32;
    let y = a.get(1).as_f64()? as f32;
    (x.is_finite() && y.is_finite() && x >= 0.0 && y >= 0.0).then_some(Vec2::new(x, y))
}
pub fn read_input() -> Input {
    let a = arena_input();
    let number = |i| a.get(i).as_f64().unwrap_or(0.0) as f32;
    Input {
        team_size: a
            .get(18)
            .as_f64()
            .filter(|n| [1.0, 2.0, 3.0].contains(n))
            .map(|n| n as usize),
        select_actor: a
            .get(17)
            .as_f64()
            .filter(|n| {
                n.is_finite() && *n >= 0.0 && *n < super::MAX_ACTORS as f64 && n.fract() == 0.0
            })
            .map(|n| n as usize),
        x: number(0),
        z: number(1),
        attack: number(2) != 0.0,
        // Cast codes are spell indices from 1 (`CAST_CODES` in
        // web/input.js, from the generated spell table, ADR 0093); 0 is
        // no cast.
        cast: a
            .get(19)
            .as_f64()
            .filter(|n| n.fract() == 0.0 && *n >= 1.0)
            .and_then(|n| arena_sim::spells::SpellId::from_index(n as usize - 1)),
        jump: number(14) == 1.0,
        select: number(3) != 0.0,
        select_player: number(13) == 1.0,
        clear: number(4) != 0.0,
        reset: number(5) != 0.0,
        orbit_x: number(6),
        orbit_y: number(7),
        zoom: number(8),
        // Field 31: the wheel's notches (ADR 0232); missing: none.
        wheel_notches: number(31) as i32,
        steer: number(11) != 0.0,
        click: if number(9) >= 0.0 {
            Some(Vec2::new(number(9), number(10)))
        } else {
            None
        },
        // Older shells have no appended focus-click fields. Missing,
        // negative or nonfinite coordinates mean no click, never (0, 0).
        focus_click: a
            .get(15)
            .as_f64()
            .zip(a.get(16).as_f64())
            .and_then(|(x, y)| crate::controls::fields::focus_cursor(x as f32, y as f32)),
        spectator_cmd: a
            .get(20)
            .as_f64()
            .filter(|n| n.is_finite() && *n >= -1.0 && *n < 6.0 && n.fract() == 0.0)
            .map(|n| n as i8),
        // Older shells have no field 21: never a stop.
        stop_cast: a.get(21).as_f64() == Some(1.0),
        // Field 22: the cast buffer in milliseconds (ADR 0058).
        cast_buffer_ticks: crate::controls::fields::cast_buffer_ticks(a.get(22).as_f64()),
        // Field 23: cast ground spells at the cursor (ADR 0101); older
        // shells send nothing, which aims.
        ground_at_cursor: a.get(23).as_f64() == Some(1.0),
        // Field 24: the chosen class's wire index plus one (0: none).
        practice_class: crate::controls::fields::practice_class_field(a.get(24).as_f64()),
        // Field 25: a buff to cancel (ADR 0146), its cast code (spell
        // index plus one; 0 or missing: none).
        cancel_aura: a
            .get(25)
            .as_f64()
            .filter(|n| n.fract() == 0.0 && *n >= 1.0)
            .and_then(|n| arena_sim::spells::SpellId::from_index(n as usize - 1)),
        // Field 26: the unit a cast goes at (rites); -1 or missing:
        // the selection.
        cast_target: crate::controls::fields::cast_target_field(a.get(26).as_f64()),
        // Fields 27 to 30: the chosen class's stat points (ADR 0168).
        practice_stats: crate::controls::fields::practice_stats_fields(
            [27, 28, 29, 30].map(|field| a.get(field).as_f64()),
        ),
    }
}
/// A right-click on a unit's body (ADR 0146): the page interacts
/// with it by its reaction to the player.
pub fn interact_unit(tag: &str) {
    arena_interact(tag);
}
/// A right click on a station of the hub (ADR 0193).
pub fn interact_station(id: &str) {
    arena_interact_station(id);
}
pub fn publish(json: &str) {
    arena_state(json);
}
#[wasm_bindgen(
    inline_js = "export function arena_admin() { return globalThis.arenaShell.readAdmin?.(); } export function arena_admin_state(json) { globalThis.arenaShell.onAdmin?.(JSON.parse(json)); }"
)]
extern "C" {
    fn arena_admin() -> Option<String>;
    fn arena_admin_state(json: &str);
}
#[wasm_bindgen(
    inline_js = "export function arena_pipelines(at_once) { const pipelines = globalThis.arenaPipelines; if (!pipelines || at_once === 0) { pipelines?.ahead(0); return undefined; } pipelines.ahead(at_once); return pipelines.waiting(); }"
)]
extern "C" {
    fn arena_pipelines(at_once: u32) -> Option<u32>;
}
/// Has the page compile up to `at_once` new render pipelines beside the
/// frames (0: as they come, holding the frames up), and says how many it has
/// not finished (`web/src/bridge/pipelines.ts`). `None` where it does not:
/// then only slow frames tell.
pub fn pipelines_beside_frames(at_once: u32) -> Option<usize> {
    arena_pipelines(at_once).map(|waiting| waiting as usize)
}
/// What the admin panel asked since the last call, as a JSON list of
/// commands (ADR 0194); almost always nothing.
pub fn read_admin() -> Option<String> {
    arena_admin()
}
pub fn admin_state(json: &str) {
    arena_admin_state(json);
}
// A second part stays in the pieces it arrives in: put together, 16 MB held
// a frame up for 30 ms.
#[wasm_bindgen(inline_js = "const tops = new Map(); let last = 0; \
        export function arena_top_ask(url) { \
            const id = ++last, stop = new AbortController(), top = { stop, parts: [], size: 0, state: -1 }; tops.set(id, top); \
            (async () => { \
                const r = await fetch(url, { signal: stop.signal }); if (!r.ok) throw r.status; \
                const body = r.body.getReader(); \
                for (let p; !(p = await body.read()).done; top.size += p.value.length) top.parts.push([top.size, p.value]); \
                top.state = top.size; \
            })().catch(() => { top.parts = []; top.state = -2; }); \
            return id; } \
        export function arena_top_size(id) { return tops.get(id)?.state ?? -1; } \
        export function arena_top_read(id, from, into) { \
            const end = from + into.length; \
            for (const [at, part] of tops.get(id)?.parts ?? []) { \
                if (at >= end) break; if (at + part.length <= from) continue; \
                into.set(part.subarray(Math.max(from - at, 0), end - at), Math.max(at - from, 0)); } } \
        export function arena_top_drop(id) { tops.get(id)?.stop.abort(); tops.delete(id); }")]
extern "C" {
    fn arena_top_ask(url: &str) -> u32;
    fn arena_top_size(id: u32) -> f64;
    fn arena_top_read(id: u32, from: u32, into: &mut [u8]);
    fn arena_top_drop(id: u32);
}
/// Has the browser fetch the second part of a texture (`sharpen.rs`); what
/// the others know it by.
pub fn ask_top(url: &str) -> u32 {
    arena_top_ask(url)
}
/// Its bytes once it is in, `Some(None)` if it failed.
pub fn top_size(id: u32) -> Option<Option<usize>> {
    match arena_top_size(id) {
        -1.0 => None,
        size if size < 0.0 => Some(None),
        size => Some(Some(size as usize)),
    }
}
/// Copies what fits `into`, from byte `from` on.
pub fn read_top(id: u32, from: usize, into: &mut [u8]) {
    arena_top_read(id, from as u32, into);
}
pub fn drop_top(id: u32) {
    arena_top_drop(id);
}

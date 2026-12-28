//! The module the page loads: it starts the client. scripts/build-engine.sh
//! names its files `arena_client*`.

/// Runs as soon as the page has loaded the module.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn run() {
    arena_client::run();
}

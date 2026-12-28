//! The game as a program that takes changed code while it runs (ADR 0216).
//! The page (web/dev/live-code.ts) loads it instead of the module of
//! `arena-web`, hands it each patch and starts it.
#![allow(unsafe_code)]

#[cfg(target_arch = "wasm32")]
mod page {
    use dioxus_devtools::subsecond::{self, HotFn, JumpTable};
    use std::sync::Arc;
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen(
        inline_js = "export function live_code_taken() { globalThis.liveCode?.taken(); }"
    )]
    extern "C" {
        fn live_code_taken();
    }

    /// Before anything else: says when a patch is in place.
    #[wasm_bindgen]
    pub fn live_code_ready() {
        subsecond::register_handler(Arc::new(live_code_taken));
    }

    /// Fetches and links the patch `table` describes; `live_code_taken` ends it.
    #[wasm_bindgen]
    pub fn live_code_patch(table: &str) -> Result<(), JsError> {
        let table: JumpTable = serde_json::from_str(table)?;
        // SAFETY: the table and its module come from the tool that built this
        // program, and the page passes on only what keeps every type's layout
        // or arrives before the game starts.
        unsafe { subsecond::apply_patch(table) }?;
        Ok(())
    }

    /// Starts the game, with the code of the last patch.
    #[wasm_bindgen]
    pub fn live_code_run() {
        HotFn::current(arena_client::run).call(());
    }
}

fn main() {}

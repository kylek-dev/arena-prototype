//! The lab's two-way line to its page: messages as JSON text, one at a time.
//! The page's side is `web/dev/infusion-view.ts`.
use bevy::prelude::*;
use serde::Deserialize;

use super::{Wish, reload};

/// What the page sends.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Message {
    Set(Wish),
    /// A source file's text as it is now, by its path in the repository.
    Source {
        path: String,
        text: String,
    },
    /// A served file that changed.
    Asset(String),
}

pub(crate) fn parse(text: &str) -> Result<Message, String> {
    serde_json::from_str(text).map_err(|error| error.to_string())
}

/// Takes what the page sent since the last frame.
pub(super) fn read(mut wish: ResMut<Wish>, mut sources: ResMut<reload::Inbox>) {
    while let Some(text) = line::take() {
        match parse(&text) {
            Ok(Message::Set(new)) => {
                wish.set_if_neq(new);
            }
            Ok(other) => sources.0.push(other),
            Err(error) => tell(&serde_json::json!({ "error": error })),
        }
    }
}

/// Whether the page is the lab's.
pub(crate) fn asked() -> bool {
    line::open()
}

pub(super) fn tell(what: &serde_json::Value) {
    #[cfg(feature = "live-data")]
    if !line::open() {
        return crate::live::tell(what);
    }
    line::tell(&what.to_string());
}

#[cfg(target_arch = "wasm32")]
mod line {
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen(
        inline_js = "export function infusion_lab_open() { return typeof globalThis.infusionLab === 'object'; } export function infusion_lab_take() { return globalThis.infusionLab.take(); } export function infusion_lab_tell(json) { globalThis.infusionLab.tell(json); }"
    )]
    extern "C" {
        fn infusion_lab_open() -> bool;
        fn infusion_lab_take() -> Option<String>;
        fn infusion_lab_tell(json: &str);
    }
    pub(super) fn open() -> bool {
        infusion_lab_open()
    }
    pub(super) fn take() -> Option<String> {
        infusion_lab_take()
    }
    pub(super) fn tell(json: &str) {
        infusion_lab_tell(json);
    }
}

/// Natively there is no page: tests stand in for it.
#[cfg(not(target_arch = "wasm32"))]
mod line {
    pub(super) fn open() -> bool {
        false
    }
    pub(super) fn take() -> Option<String> {
        None
    }
    pub(super) fn tell(_: &str) {}
}

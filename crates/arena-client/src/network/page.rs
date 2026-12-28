//! What the page is told of a match, as JSON.

use arena_protocol::{Cosmetics, Handle, Tags};

use crate::network::{Phase, Session};

/// Relayed tags for the page: an array of `{"admin": bool}` per local
/// actor, or `null` when no seat has a tag.
pub fn tags_json(tags: &[Tags]) -> String {
    if tags.is_empty() {
        return "null".to_owned();
    }
    let entries: Vec<serde_json::Value> = tags
        .iter()
        .map(|tags| serde_json::json!({ "admin": tags.admin }))
        .collect();
    serde_json::Value::Array(entries).to_string()
}

/// Relayed handles for the page: an array of `"Name#1234"` or `null` per
/// local actor.
pub fn handles_json(handles: &[Option<Handle>]) -> String {
    let entries: Vec<serde_json::Value> = handles
        .iter()
        .map(|handle| handle.map_or(serde_json::Value::Null, |h| h.to_string().into()))
        .collect();
    serde_json::Value::Array(entries).to_string()
}

/// Relayed cosmetics for the page (ADR 0151): an array per local actor of
/// `{"name", "title", "glows"}` (the display name or null, the equipped
/// title's id or null, and the worn glows by `"<class id>.main" | ".off"`,
/// as the door lists a player's own), or `null` for a unit with none; the
/// whole is `null` when no unit has any.
pub fn cosmetics_json(cosmetics: &[Cosmetics]) -> String {
    if cosmetics.iter().all(|c| *c == Cosmetics::default()) {
        return "null".to_owned();
    }
    let entries: Vec<serde_json::Value> = cosmetics
        .iter()
        .map(|c| {
            if *c == Cosmetics::default() {
                return serde_json::Value::Null;
            }
            let glows: serde_json::Map<String, serde_json::Value> = c
                .glows
                .iter()
                .map(|worn| {
                    let hand = if worn.off { "off" } else { "main" };
                    (
                        format!("{}.{hand}", worn.class.0.id()),
                        worn.glow.clone().into(),
                    )
                })
                .collect();
            serde_json::json!({
                "name": c.name.map(|name| name.to_string()),
                "title": c.title,
                "glows": glows,
            })
        })
        .collect();
    serde_json::Value::Array(entries).to_string()
}

impl Session {
    /// JSON representation of the relayed local-order appearances for the browser
    /// kit catalog (`null` until received, otherwise an array of `Appearance | null`).
    pub fn appearances_json(&self) -> String {
        if self.appearances.is_empty() {
            return "null".to_owned();
        }
        let entries: Vec<serde_json::Value> = self
            .appearances
            .iter()
            .map(|look| match look {
                None => serde_json::Value::Null,
                Some(look) => {
                    let groups: serde_json::Map<String, serde_json::Value> = look
                        .groups
                        .iter()
                        .map(|(k, v)| (k.clone(), serde_json::Value::String(v.clone())))
                        .collect();
                    let variants: serde_json::Map<String, serde_json::Value> = look
                        .variants
                        .iter()
                        .map(|(k, v)| (k.clone(), serde_json::Value::String(v.clone())))
                        .collect();
                    serde_json::json!({
                        "version": 1,
                        "ancestry": look.ancestry,
                        "body": look.body,
                        "skinTone": look.skin_tone,
                        "hairColor": look.hair_color,
                        "facialHairColor": look.facial_hair_color,
                        "browColor": look.brow_color,
                        "eyes": look.eyes,
                        "build": f64::from(look.build) / 100.0,
                        "muscle": look.muscle,
                        "groups": groups,
                        "variants": variants,
                    })
                }
            })
            .collect();
        serde_json::to_string(&entries).expect("appearances serialize to json")
    }

    /// The runtime's status line, as JSON for `onNetwork`.
    pub fn status_json(&self) -> String {
        let (phase, error) = match self.phase {
            Phase::Connecting => ("connecting", None),
            Phase::Waiting => ("waiting", None),
            Phase::Playing => ("playing", None),
            Phase::Finished => ("finished", None),
            Phase::Closed(code) => ("closed", Some(code)),
        };
        let number = |value: Option<f64>| value.map_or("null".into(), |v| format!("{v:.1}"));
        format!(
            r#"{{"phase":"{phase}","error":{},"seat":{},"spectator":{},"mapDiffers":{},"rttMs":{},"inputMs":{},"delayMs":{:.1},"snapshots":{},"underruns":{},"hashMismatches":{},"predictedTicks":{},"corrections":{},"lastCorrectionMm":{},"queued":{},"queuedMin":{},"pace":{:.3},"skippedInputs":{},"stepsPerSecond":{},"sentPerSecond":{},"tickRate":{},"countdownMs":{},"loading":{}}}"#,
            error.map_or("null".into(), |code| format!("\"{code:?}\"")),
            self.seat.map_or("null".into(), |seat| seat.to_string()),
            self.spectator,
            self.map_differs().unwrap_or(false),
            number(self.stats.rtt_ms),
            number(self.stats.input_ms),
            self.stats.delay_ms,
            self.stats.snapshots,
            self.stats.underruns,
            self.stats.hash_mismatches,
            self.stats.predicted_ticks,
            self.stats.corrections,
            self.stats
                .last_correction_mm
                .map_or("null".into(), |mm| mm.to_string()),
            number(self.stats.queued),
            self.stats
                .queued_min
                .map_or("null".into(), |min| min.to_string()),
            self.pace(),
            self.stats.skipped_inputs,
            self.stats.steps_per_second,
            self.stats.sent_per_second,
            number(self.tick_rate.measured()),
            // Time left before a counting-down match starts, as of the
            // newest snapshot (ADR 0061).
            self.countdown_ends
                .filter(|_| self.phase == Phase::Waiting)
                .map_or("null".into(), |ends| {
                    (((ends - self.newest_at) * 1000.0).max(0.0) as u64).to_string()
                }),
            // Who has the map, in the page's order of units, and how long
            // the match still waits for the rest (ADR 0201).
            self.loading
                .as_ref()
                .filter(|_| self.phase == Phase::Waiting)
                .map_or("null".into(), |(loaded, ends)| {
                    let loaded: Vec<bool> = self
                        .order
                        .iter()
                        .map(|&seat| loaded.get(seat).copied().unwrap_or(false))
                        .collect();
                    format!(
                        r#"{{"loaded":{loaded:?},"ms":{}}}"#,
                        ((ends - self.newest_at) * 1000.0).max(0.0) as u64
                    )
                }),
        )
    }
}

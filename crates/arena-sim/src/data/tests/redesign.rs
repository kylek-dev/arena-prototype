//! The class redesign's rules (ADR 0231): what the loader takes and what
//! it refuses.

use super::*;

/// An ability cast at an enemy, `more` its further fields.
fn enemy_ability(effects: &str, more: &str) -> String {
    self_ability(effects, more)
        .replace("target_type = \"Self\"", "target_type = \"Enemy\"")
        .replace("range_mm = 0", "range_mm = 30_000")
}

/// Loads `ability` beside the fixtures; it must be refused with `words`.
#[track_caller]
fn refused(ability: &str, words: &str) {
    match with_ability(ability) {
        Ok(_) => panic!("loaded, but should say: {words}"),
        Err(errors) => assert_error(&errors, &[words]),
    }
}

const WOUND: &str = r#"[{ type = "DamageOverTime", amount = 2, duration_ms = 6_000, tick_interval_ms = 1_000, categories = ["Shadow"] }]"#;

#[test]
fn renewals_load_and_bad_ones_are_rejected() {
    let renew = |rule: &str| enemy_ability(WOUND, &format!("renew = {rule}\n"));
    with_ability(&renew(
        r#"{ within_ms = 3_000, effects = [{ type = "GainResource", resource = "Mana", amount = 1 }] }"#,
    ))
    .expect("a renewal loads");
    refused(&renew("{ within_ms = 6_000 }"), "must be below the aura's");
    refused(
        &renew(
            r#"{ within_ms = 3_000, effects = [{ type = "GainResource", resource = "Souls", amount = 1 }] }"#,
        ),
        "is not a resource of the ability's class",
    );
    refused(
        &renew(r#"{ within_ms = 3_000, effects = [{ type = "Heal", amount = 1 }] }"#),
        "a renewal gives",
    );
    refused(
        &renew(
            r#"{ within_ms = 3_000, effects = [{ type = "ApplyAura", ability = "blight", effect = 0 }] }"#,
        ),
        "which harms: it reaches enemies only",
    );
    refused(
        &enemy_ability(
            r#"[{ type = "ApplyCC", category = "Stun", duration_ms = 6_000 }]"#,
            "renew = { within_ms = 3_000 }\n",
        ),
        "can be renewed",
    );
}

//! The page's spell tables, generated from the combat data (ADR 0093).
//!
//! `web/src/generated/spells.js` (the table) and `spells.d.ts` (its types)
//! hold every ability of the embedded data in spell index order. This test
//! fails when they differ from what the data makes, so a data change that
//! is not regenerated never ships. Regenerate with
//!
//! ```text
//! ARENA_WRITE_GENERATED=1 cargo test -p arena-sim --test spell_tables
//! ```

use std::fmt::Write as _;
use std::path::PathBuf;

use arena_sim::data::{self, AbilityData, CombatData, EffectData, Gcd, TargetType};
use arena_sim::spells::{ARENA_CLASS, SpellId};

const BANNER: &str = "Generated from assets/data by crates/arena-sim/tests/spell_tables.rs \
(ARENA_WRITE_GENERATED=1 cargo test -p arena-sim --test spell_tables). Do not edit.";

/// A JSON string literal (also valid JavaScript).
fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if u32::from(c) < 0x20 || c == '\u{2028}' || c == '\u{2029}' => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn categories(list: Vec<arena_sim::spells::DamageCategory>) -> String {
    let names: Vec<_> = list.iter().map(|c| quote(&format!("{c:?}"))).collect();
    format!("[{}]", names.join(", "))
}

/// One effect as the file writes it: its `type` and fields, times in ms.
fn effect(effect: &EffectData) -> String {
    match *effect {
        EffectData::Damage {
            amount,
            categories: c,
        } => format!(
            "{{ type: \"Damage\", amount: {amount}, categories: {} }}",
            categories(c.to_vec())
        ),
        EffectData::Heal { amount } => format!("{{ type: \"Heal\", amount: {amount} }}"),
        EffectData::DamageOverTime {
            amount,
            duration_ms,
            tick_interval_ms,
            categories: c,
        } => format!(
            "{{ type: \"DamageOverTime\", amount: {amount}, durationMs: {duration_ms}, tickIntervalMs: {tick_interval_ms}, categories: {} }}",
            categories(c.to_vec())
        ),
        EffectData::HealOverTime {
            amount,
            duration_ms,
            tick_interval_ms,
        } => format!(
            "{{ type: \"HealOverTime\", amount: {amount}, durationMs: {duration_ms}, tickIntervalMs: {tick_interval_ms} }}"
        ),
        EffectData::ApplyCC {
            category,
            duration_ms,
        } => format!(
            "{{ type: \"ApplyCC\", category: \"{category:?}\", durationMs: {duration_ms} }}"
        ),
        EffectData::MovementSpeed {
            percent,
            duration_ms,
        } => {
            format!("{{ type: \"MovementSpeed\", percent: {percent}, durationMs: {duration_ms} }}")
        }
        EffectData::DamageDone {
            percent,
            duration_ms,
        } => format!("{{ type: \"DamageDone\", percent: {percent}, durationMs: {duration_ms} }}"),
        EffectData::DamageTaken {
            percent,
            duration_ms,
        } => format!("{{ type: \"DamageTaken\", percent: {percent}, durationMs: {duration_ms} }}"),
        EffectData::Interrupt { lockout_ms } => {
            format!("{{ type: \"Interrupt\", lockoutMs: {lockout_ms} }}")
        }
    }
}

fn row(index: usize, class: &str, ability: &AbilityData) -> String {
    let target = match ability.target_type {
        TargetType::Enemy => "Enemy",
        TargetType::Friendly => "Friendly",
        TargetType::SelfTarget => "Self",
    };
    let gcd = match ability.gcd {
        Gcd::Normal => "Normal",
        Gcd::Off => "Off",
        Gcd::Custom => "Custom",
    };
    let gcd_ms = ability
        .gcd_ms
        .map_or_else(|| "null".to_owned(), |ms| ms.to_string());
    let effects: Vec<_> = ability.effects.iter().map(effect).collect();
    format!(
        "  {{\n    id: {},\n    index: {index},\n    name: {},\n    class: {},\n    target: \"{target}\",\n    resource: {},\n    cost: {},\n    castMs: {},\n    cooldownMs: {},\n    gcd: \"{gcd}\",\n    gcdMs: {gcd_ms},\n    rangeMm: {},\n    castWhileMoving: {},\n    effects: [\n{}\n    ],\n  }},\n",
        quote(&ability.id),
        quote(&ability.name),
        quote(class),
        quote(&ability.resource),
        ability.resource_cost,
        ability.cast_time_ms,
        ability.cooldown_ms,
        ability.range_mm,
        ability.cast_while_moving,
        effects
            .iter()
            .map(|e| format!("      {e},"))
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

/// The table: every spell in index order, the arena class with its health
/// pool and resources, and the data version.
fn table(data: &CombatData) -> String {
    let mut out = format!("// {BANNER}\n\n");
    let _ = writeln!(
        out,
        "/** The combat data version these spells come from (`CombatData::version`). */"
    );
    let _ = writeln!(
        out,
        "export const DATA_VERSION = {};\n",
        quote(&data.version_hex())
    );
    let _ = writeln!(
        out,
        "/** The class every fighter plays until per-player kits (slice 0.5). */"
    );
    let _ = writeln!(
        out,
        "export const ARENA_CLASS = {};\n",
        quote(data::class_id(ARENA_CLASS))
    );
    let arena = data
        .class_of(ARENA_CLASS)
        .expect("the data defines the arena class");
    let _ = writeln!(
        out,
        "/** The largest pool or amount the data may hold (`data::MAX_AMOUNT`, ADR 0094). */\nexport const MAX_AMOUNT = {};\n",
        data::MAX_AMOUNT
    );
    let _ = writeln!(
        out,
        "/** The arena class's health pool (ADR 0094). */\nexport const ARENA_HEALTH = {};\n",
        arena.health_pool
    );
    out.push_str(
        "/** The arena class's resources, in a fighter's order (ADR 0094). */\nexport const ARENA_RESOURCES = [\n",
    );
    for resource in &arena.resources {
        let _ = writeln!(
            out,
            "  {{ id: {}, max: {}, start: {} }},",
            quote(&resource.id),
            resource.max,
            resource.start
        );
    }
    out.push_str("];\n\n");
    out.push_str(
        "/** Every ability of the combat data, in spell index order (ADR 0093). */\nexport const SPELLS = [\n",
    );
    for spell in data.spell_ids() {
        let (class, ability) = data.ability(spell);
        out.push_str(&row(spell.index(), &class.id, ability));
    }
    out.push_str("];\n");
    out
}

/// The table's types: the spell ids as a union, and the row shape.
fn types(data: &CombatData) -> String {
    let keys: Vec<_> = data
        .spell_ids()
        .map(|spell| format!("  | {}", quote(&data.ability(spell).1.id)))
        .collect();
    format!(
        "// {BANNER}

/** Every spell's stable id, in spell index order. */
export type SpellKey =
{};

export type DamageCategory = \"Physical\" | \"Shadow\" | \"Poison\" | \"Blood\" | \"Nature\" | \"Pet\";
export type ControlKind = \"Stun\" | \"Incapacitate\" | \"Fear\" | \"Silence\" | \"Root\" | \"Disarm\";

/** One effect as the class file writes it; times in milliseconds. */
export type SpellEffectData =
  | {{ readonly type: \"Damage\"; readonly amount: number; readonly categories: readonly DamageCategory[] }}
  | {{ readonly type: \"Heal\"; readonly amount: number }}
  | {{
      readonly type: \"DamageOverTime\";
      readonly amount: number;
      readonly durationMs: number;
      readonly tickIntervalMs: number;
      readonly categories: readonly DamageCategory[];
    }}
  | {{
      readonly type: \"HealOverTime\";
      readonly amount: number;
      readonly durationMs: number;
      readonly tickIntervalMs: number;
    }}
  | {{ readonly type: \"ApplyCC\"; readonly category: ControlKind; readonly durationMs: number }}
  | {{ readonly type: \"MovementSpeed\"; readonly percent: number; readonly durationMs: number }}
  | {{ readonly type: \"DamageDone\"; readonly percent: number; readonly durationMs: number }}
  | {{ readonly type: \"DamageTaken\"; readonly percent: number; readonly durationMs: number }}
  | {{ readonly type: \"Interrupt\"; readonly lockoutMs: number }};

/** One ability of the combat data (docs/ABILITIES.md); times in ms, ranges in mm. */
export type SpellRow = {{
  readonly id: SpellKey;
  /** Its spell index: the wire's and the engine's number for it. */
  readonly index: number;
  readonly name: string;
  /** The class file that defines it. */
  readonly class: string;
  readonly target: \"Enemy\" | \"Friendly\" | \"Self\";
  /** A resource of the class, or \"None\". */
  readonly resource: string;
  readonly cost: number;
  readonly castMs: number;
  readonly cooldownMs: number;
  readonly gcd: \"Normal\" | \"Off\" | \"Custom\";
  readonly gcdMs: number | null;
  readonly rangeMm: number;
  readonly castWhileMoving: boolean;
  readonly effects: readonly SpellEffectData[];
}};

/** One resource of a class: its id, maximum and starting value. */
export type ResourceRow = {{
  readonly id: string;
  readonly max: number;
  readonly start: number;
}};

export declare const DATA_VERSION: string;
export declare const ARENA_CLASS: string;
export declare const MAX_AMOUNT: number;
export declare const ARENA_HEALTH: number;
export declare const ARENA_RESOURCES: readonly ResourceRow[];
export declare const SPELLS: readonly SpellRow[];
",
        keys.join("\n")
    )
}

fn generated_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web/src/generated")
}

#[test]
fn generated_spell_tables_match_the_data() {
    let data = CombatData::embedded();
    let files = [("spells.js", table(data)), ("spells.d.ts", types(data))];
    let dir = generated_dir();
    // `ARENA_WRITE_GENERATED=1` rewrites the files; CI only ever checks them.
    if std::env::var("ARENA_WRITE_GENERATED").as_deref() == Ok("1") {
        assert!(
            std::env::var_os("CI").is_none(),
            "ARENA_WRITE_GENERATED=1 is refused under CI: regenerate locally and commit the files"
        );
        std::fs::create_dir_all(&dir).unwrap();
        for (name, text) in &files {
            std::fs::write(dir.join(name), text).unwrap();
        }
    }
    for (name, text) in &files {
        let path = dir.join(name);
        let on_disk = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            on_disk == *text,
            "web/src/generated/{name} is stale: regenerate it with \
             `ARENA_WRITE_GENERATED=1 cargo test -p arena-sim --test spell_tables`"
        );
    }
}

/// The table holds every spell once, in index order, as the rules see it.
#[test]
fn the_table_lists_every_spell_in_index_order() {
    let data = CombatData::embedded();
    let table = table(data);
    let mut from = 0;
    for &spell in SpellId::all() {
        let id = format!("id: {},\n    index: {},", quote(spell.key()), spell.index());
        let at = table[from..]
            .find(&id)
            .unwrap_or_else(|| panic!("{id} in order"));
        from += at + id.len();
    }
    assert_eq!(table.matches("    index: ").count(), SpellId::count());
}

#[test]
fn quoting_escapes_what_javascript_needs() {
    assert_eq!(quote("Mark of Ruin"), "\"Mark of Ruin\"");
    assert_eq!(quote("a\"b\\c\nd"), "\"a\\\"b\\\\c\\nd\"");
    assert_eq!(quote("\u{1}"), "\"\\u0001\"");
}

//! The page's spell tables, generated from the combat data (ADR 0093).
//!
//! `web/src/generated/spells.js` (the table) and `spells.d.ts` (its types)
//! hold every ability of the embedded data in spell index order, and
//! `assets/icons/manifest.json` every painted icon the data names (ADR 0120,
//! read by `scripts/prepare_icons.py`). This test fails when they differ
//! from what the data makes, so a data change that
//! is not regenerated never ships. Regenerate with
//!
//! ```text
//! ARENA_WRITE_GENERATED=1 cargo test -p arena-sim --test spell_tables
//! ```

use std::fmt::Write as _;
use std::path::PathBuf;

use arena_sim::classes::Class;
use arena_sim::data::Role;
use arena_sim::data::{
    self, AbilityData, CombatData, ConditionData, EffectData, Gcd, ScaleData, TargetType,
};
use arena_sim::spells::SpellId;

#[path = "spell_tables/effects.rs"]
mod effects;
use effects::*;
#[path = "spell_tables/rows.rs"]
mod rows;
use rows::*;
#[path = "spell_tables/table.rs"]
mod table;
use table::*;
#[path = "spell_tables/types.rs"]
mod types;
use types::*;
#[path = "spell_tables/icons.rs"]
mod icons;
use icons::*;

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

/// A list of ids as a JavaScript array.
fn keys(ids: &[String]) -> String {
    let quoted: Vec<_> = ids.iter().map(|id| quote(id)).collect();
    format!("[{}]", quoted.join(", "))
}

/// The repository root.
fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn generated_spell_tables_match_the_data() {
    let data = CombatData::embedded();
    let files = [
        ("web/src/generated/spells.js", table(data)),
        ("web/src/generated/spells.d.ts", types(data)),
        ("assets/icons/manifest.json", manifest(data)),
    ];
    let root = repo_root();
    // `ARENA_WRITE_GENERATED=1` rewrites the files; CI only ever checks them.
    if std::env::var("ARENA_WRITE_GENERATED").as_deref() == Ok("1") {
        assert!(
            std::env::var_os("CI").is_none(),
            "ARENA_WRITE_GENERATED=1 is refused under CI: regenerate locally and commit the files"
        );
        for (name, text) in &files {
            let path = root.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
    }
    for (name, text) in &files {
        let on_disk = std::fs::read_to_string(root.join(name)).unwrap_or_default();
        assert!(
            on_disk == *text,
            "{name} is stale: regenerate it with \
             `ARENA_WRITE_GENERATED=1 cargo test -p arena-sim --test spell_tables`"
        );
    }
}

/// The manifest names every icon id of the data once (abilities in spell
/// order, then weapon attacks, passives and emblems), and only those.
#[test]
fn the_icon_manifest_lists_every_icon() {
    let data = CombatData::embedded();
    let manifest = manifest(data);
    let mut icons: Vec<String> = data
        .spell_ids()
        .filter_map(|spell| data.ability(spell).icon_id.clone())
        .collect();
    let abilities = icons.len();
    assert!(abilities > 0);
    for class in data.classes() {
        icons.extend(class.attack.iter().filter_map(|a| a.icon_id.clone()));
        icons.extend(class.passives.iter().filter_map(|p| p.icon_id.clone()));
        icons.extend(class.emblem.clone());
    }
    assert_eq!(manifest.matches("\"icon\": ").count(), icons.len());
    let mut from = 0;
    for icon in &icons {
        let entry = format!("\"icon\": {}", quote(icon));
        from += manifest[from..]
            .find(&entry)
            .unwrap_or_else(|| panic!("{entry} in order"));
    }
    let mut unique = icons.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), icons.len(), "every icon once");
    assert!(manifest.contains(&format!(
        "\"class\": {}, \"kind\": \"ability\", \"id\": \"break_free\"",
        quote(data::SHARED_ICON_FOLDER)
    )));
    // The Gladiator's weapon attack, its passives and its emblem are listed
    // in its folder (Phase 3 step d), each passive of a playable roster
    // class with an icon.
    let gladiator = data.class("gladiator").expect("the Gladiator");
    assert!(
        manifest.contains("\"class\": \"gladiator\", \"kind\": \"attack\", \"id\": \"attack\"")
    );
    assert!(
        manifest.contains("\"class\": \"gladiator\", \"kind\": \"emblem\", \"id\": \"gladiator\"")
    );
    assert!(!gladiator.passives.is_empty());
    for passive in &gladiator.passives {
        assert!(manifest.contains(&format!(
            "\"class\": \"gladiator\", \"kind\": \"passive\", \"id\": {}",
            quote(&passive.id)
        )));
    }
}

/// The table holds every spell once, in index order, as the rules see it.
#[test]
fn the_table_lists_every_spell_in_index_order() {
    let data = CombatData::embedded();
    let table = table(data);
    let table = &table[table.find("export const SPELLS").expect("the spell list")..];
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

/// What a passive's row says it does (ADR 0121): its own `text`, else the
/// passive ability of its own name that it bears, whose tooltip says it.
fn passive_text(data: &CombatData, passive: &data::PassiveData) -> String {
    if let Some(text) = &passive.text {
        return format!(", text: {}", quote(text));
    }
    passive
        .effects
        .iter()
        .find_map(|effect| match effect {
            data::PassiveEffectData::Proc { ability }
            | data::PassiveEffectData::Threshold { ability, .. } => {
                let borne = data.ability(data.spell_id(ability)?);
                (borne.name == passive.name && borne.tooltip.is_some())
                    .then(|| format!(", ability: {}", quote(ability)))
            }
            _ => None,
        })
        .unwrap_or_default()
}

/// A passive's beat (ADR 0108: Call and Response), if it keeps one: the
/// resource it grants on the beat, how much and the window, for the
/// resource bar's mark.
fn beat_entry(passive: &data::PassiveData) -> String {
    passive
        .effects
        .iter()
        .find_map(|effect| match effect {
            data::PassiveEffectData::ResourceGain { resource, gain }
                if gain.trigger == data::GainTrigger::OnBeat =>
            {
                Some(format!(
                    ", beat: {{ resource: {}, amount: {}, windowMs: {} }}",
                    quote(resource),
                    gain.amount,
                    gain.window_ms.unwrap_or(0)
                ))
            }
            _ => None,
        })
        .unwrap_or_default()
}

/// A class's passives as the page reads them (ADR 0098): those of the
/// classes it includes first, as the rules apply them, each with its id,
/// name, painted icon (ADR 0120) or null, and its text or the passive
/// ability whose tooltip says it (ADR 0121).
fn passive_rows(data: &CombatData, file: &data::ClassData) -> String {
    let rows: Vec<String> = file
        .includes
        .iter()
        .filter(|_| file.takes_included_passives())
        .filter_map(|id| data.class(id))
        .chain(std::iter::once(file))
        .flat_map(|class| &class.passives)
        .map(|passive| {
            // The threshold holding its ability's auras (ADR 0108): the
            // resource bar's mark and the tooltip's `{threshold}`.
            let threshold = passive
                .effects
                .iter()
                .find_map(|effect| match effect {
                    data::PassiveEffectData::Threshold {
                        resource,
                        at_least,
                        ability,
                        ..
                    } => Some(format!(
                        ", threshold: {{ resource: {}, atLeast: {at_least}, ability: {} }}",
                        quote(resource),
                        quote(ability)
                    )),
                    _ => None,
                })
                .unwrap_or_default();
            let beat = beat_entry(passive);
            let text = passive_text(data, passive);
            format!(
                "{{ id: {}, name: {}, icon: {}{text}{threshold}{beat} }}",
                quote(&passive.id),
                quote(&passive.name),
                passive
                    .icon_id
                    .as_deref()
                    .map_or_else(|| "null".to_owned(), quote),
            )
        })
        .collect();
    rows.join(", ")
}

/// A class's attack input as the page reads it (ADR 0125).
fn attack_row(attack: Option<&arena_sim::data::AttackData>) -> String {
    match attack {
        None => "null".to_owned(),
        Some(attack) => match &attack.spell {
            Some(spell) => format!("{{ spell: {} }}", quote(spell)),
            None => match &attack.icon_id {
                Some(icon) => format!("{{ weapon: true, icon: {} }}", quote(icon)),
                None => "{ weapon: true }".to_owned(),
            },
        },
    }
}

/// The table lists every class in wire order with the kit the rules give it.
#[test]
fn the_table_lists_every_class_and_its_kit() {
    let data = CombatData::embedded();
    let table = table(data);
    let mut from = 0;
    for class in Class::ALL {
        let kit: Vec<_> = arena_sim::spells::class_kit(class)
            .spells
            .iter()
            .map(|spell| spell.index().to_string())
            .collect();
        let id = format!("id: {},\n    index: {},", quote(class.id()), class.index());
        let at = table[from..]
            .find(&id)
            .unwrap_or_else(|| panic!("{id} in order"));
        from += at + id.len();
        let row = &table[from..from + table[from..].find("\n  },").expect("row end")];
        let kit = format!("kit: [{}],", kit.join(", "));
        assert!(row.contains(&kit), "{kit} in {row}");
        // Its attack input (ADR 0125), as the rules resolve it.
        let attack = match arena_sim::spells::class_kit(class).attack {
            None => "attack: null,".to_owned(),
            // A weapon's painted icon, when it names one, follows.
            Some(arena_sim::spells::Attack::Weapon) => "attack: { weapon: true".to_owned(),
            Some(arena_sim::spells::Attack::Spell(spell)) => {
                format!("attack: {{ spell: {} }},", quote(spell.key()))
            }
        };
        assert!(row.contains(&attack), "{attack} in {row}");
        // Its emblem and its passives' icons (ADR 0120), as the data names
        // them.
        let file = data.class_of(class).expect("every class has a file");
        let emblem = match &file.emblem {
            Some(icon) => format!("emblem: {},", quote(icon)),
            None => "emblem: null,".to_owned(),
        };
        assert!(row.contains(&emblem), "{emblem} in {row}");
        for passive in &file.passives {
            let icon = passive
                .icon_id
                .as_deref()
                .map_or_else(|| "null".to_owned(), quote);
            // A threshold passive also names its threshold (ADR 0108).
            let threshold = passive
                .effects
                .iter()
                .find_map(|effect| match effect {
                    data::PassiveEffectData::Threshold {
                        resource,
                        at_least,
                        ability,
                        ..
                    } => Some(format!(
                        ", threshold: {{ resource: {}, atLeast: {at_least}, ability: {} }}",
                        quote(resource),
                        quote(ability)
                    )),
                    _ => None,
                })
                .unwrap_or_default();
            let beat = beat_entry(passive);
            let text = passive_text(data, passive);
            let entry = format!(
                "{{ id: {}, name: {}, icon: {icon}{text}{threshold}{beat} }}",
                quote(&passive.id),
                quote(&passive.name)
            );
            assert!(row.contains(&entry), "{entry} in {row}");
        }
    }
}

/// The anchor kinds (ADR 0117) in wire order with their class, lifetime,
/// cap and what raises it (the tooltips' `{anchor_life}` and
/// `{anchor_cap}`, ADR 0121), and the cast gains of the class resources
/// (`{cast_gain}`).
#[test]
fn the_table_lists_every_anchor_kind_and_the_cast_gains() {
    let data = CombatData::embedded();
    let table = table(data);
    let anchors = &table[table.find("export const ANCHORS = [").expect("ANCHORS")..];
    assert!(!data.anchors().is_empty());
    for (index, anchor) in data.anchors().iter().enumerate() {
        let entry = format!(
            "{{ id: {}, index: {index}, name: {}, class: ",
            quote(&anchor.id),
            quote(&anchor.name)
        );
        assert!(anchors.contains(&entry), "{entry}");
    }
    let tear = data.anchor_index("tear").expect("the Riftcaller's Tear");
    let entry = format!(
        "{{ id: \"tear\", index: {tear}, name: \"Tear\", class: \"riftcaller\", lifetimeMs: 15000, cap: 2, capRaisedBy: [{{ ability: \"seamrend\", add: 1 }}] }}"
    );
    assert!(anchors.contains(&entry), "{entry}");
    // Score the Air's Flux, given as it is cast.
    assert!(table.contains(
        "{ id: \"Flux\", max: 100, start: 0, castGains: [{ ability: \"score_the_air\", amount: 10 }] }"
    ));
    // Seedbloom's Life Essence, given by each pulse that restores health
    // (`{tick_gain}`).
    assert!(table.contains(
        "{ id: \"LifeEssence\", max: 100, start: 60, tickGains: [{ ability: \"seedbloom\", amount: 2 }] }"
    ));
}

/// Every class row carries its guide (ADR 0124), whole and in order.
#[test]
fn the_table_carries_every_class_guide() {
    let data = CombatData::embedded();
    let table = table(data);
    for class in data.classes() {
        let id = format!("id: {},\n", quote(&class.id));
        let from = table.find(&id).expect("the class row");
        let row = &table[from..from + table[from..].find("\n  },").expect("row end")];
        let guide = guide_row(&class.guide);
        assert!(row.contains(guide.trim_end()), "{} guide", class.id);
        for (_, text) in class.guide.texts() {
            assert!(row.contains(&quote(text)));
        }
        for (_, points) in class.guide.lists() {
            for point in points {
                assert!(row.contains(&quote(point)));
            }
        }
    }
}

/// A passive's hidden ability with no icon of its own shows its passive's:
/// a threshold's burn, a counter, a proc and the buff that proc gives (ADR
/// 0231); an ability that names one keeps it.
#[test]
fn hidden_abilities_show_their_passives_icon() {
    let data = CombatData::embedded();
    let icon = |id: &str| {
        let spell = data.spell_id(id).unwrap();
        icon_of(data.owner(spell), data.ability(spell)).map(str::to_owned)
    };
    assert_eq!(icon("overheat").as_deref(), Some("ember-mend"));
    assert_eq!(icon("tempering").as_deref(), Some("tempered-hide"));
    assert_eq!(icon("white_heat_flare").as_deref(), Some("white-heat"));
    assert_eq!(icon("white_heat").as_deref(), Some("white-heat"));
    assert_eq!(icon("sun_tithe").as_deref(), Some("sun-tithe"));
    assert_eq!(icon("searbrand").as_deref(), Some("searbrand"));
    // A counter's, a proc's and the buff that proc gives (ADR 0231).
    assert_eq!(icon("dirge").as_deref(), Some("funeral-march"));
    assert_eq!(icon("restless_souls").as_deref(), Some("the-hollow-host"));
    assert_eq!(icon("restless_soul").as_deref(), Some("the-hollow-host"));
    let js = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/src/generated/spells.js"),
    )
    .unwrap();
    let row = &js[js.find("id: \"white_heat\",\n    index:").unwrap()..];
    assert!(
        row[..200].contains("icon: \"white-heat\""),
        "{}",
        &row[..200]
    );
}

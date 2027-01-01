//! Loader tests. They read a frozen copy of the combat data as of slice 0.2
//! (`tests/fixtures/combat-data-0.2`, plus the test class's `includes` from
//! slice 0.5), never the shipped files' numbers, so retuning `assets/data`
//! never breaks them.

use super::*;
use crate::spells::{ArenaKit, Attack, GcdType, ResourceAmount, Spell, SpellEffect, SpellTarget};

mod areas;
mod bloodbinder;
mod conditions;
mod effects;
mod fixture;
mod gladiator;
mod guides;
mod load;
mod necromancer;
mod nightblade;
mod plaguedoctor;
mod redesign;
mod riftcaller;
mod rules;
mod sunwarden;
mod tidesinger;
mod tooltips;
mod units;
mod wildkeeper;

const PD: usize = 0;
const TEST: usize = 1;
/// Where the fixture's class files would live in `assets/data`.
const FIXTURE_PATHS: [&str; 2] = [
    "assets/data/classes/plaguedoctor.toml",
    "assets/data/classes/test.toml",
];

/// The fixture's text: the rules file, then the class files.
const FIXTURE_COMBAT: &str = include_str!("../../tests/fixtures/combat-data-0.2/combat.toml");
const FIXTURE_CLASSES: [&str; 2] = [
    include_str!("../../tests/fixtures/combat-data-0.2/classes/plaguedoctor.toml"),
    include_str!("../../tests/fixtures/combat-data-0.2/classes/test.toml"),
];

/// The fixture, parsed.
fn fixture() -> CombatData {
    load(FIXTURE_COMBAT, FIXTURE_CLASSES).expect("the fixture is valid")
}

/// The arena kit the fixture makes.
fn fixture_kit() -> ArenaKit {
    ArenaKit::from_data(Box::leak(Box::new(fixture())))
}

fn load(combat: &str, classes: [&str; 2]) -> Result<CombatData, Vec<String>> {
    CombatData::from_sources(
        Source {
            path: COMBAT.path,
            text: combat,
        },
        &[
            Source {
                path: FIXTURE_PATHS[PD],
                text: classes[PD],
            },
            Source {
                path: FIXTURE_PATHS[TEST],
                text: classes[TEST],
            },
        ],
    )
}

/// `text` with its one `from` replaced by `to`.
fn edit(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from:?} must occur once");
    text.replacen(from, to, 1)
}

/// The fixture with one edit to the rules file.
fn with_rules(from: &str, to: &str) -> Vec<String> {
    load(&edit(FIXTURE_COMBAT, from, to), FIXTURE_CLASSES).expect_err("the edit must be rejected")
}

/// The fixture with one edit to class file `class`.
fn with_class(class: usize, from: &str, to: &str) -> Vec<String> {
    let mut texts = FIXTURE_CLASSES.map(str::to_owned);
    texts[class] = edit(&texts[class], from, to);
    load(FIXTURE_COMBAT, [&texts[PD], &texts[TEST]]).expect_err("the edit must be rejected")
}

/// Asserts that one error mentions every one of `parts`.
#[track_caller]
fn assert_error(errors: &[String], parts: &[&str]) {
    assert!(
        errors
            .iter()
            .any(|error| parts.iter().all(|part| error.contains(part))),
        "no error mentions all of {parts:?}: {errors:#?}"
    );
}

/// A synthetic third class file with `count` abilities `extra_0`, ...
fn class_with_abilities(count: usize) -> String {
    let mut text = String::from(
        "id = \"riftcaller\"\nname = \"Riftcaller\"\nrole = \"caster\"\nplayable = false\ncolour = \"sky-5\"\n\
         health_pool = 100\nsummary = \"synthetic\"\n\n[guide]\nrole = \"synthetic\"\n\n[[resources]]\nid = \"Mana\"\nmax = 100\n\
         start = 100\ngains = []\n\n[auto_attack]\nweapon = \"none\"\n",
    );
    for n in 0..count {
        text.push_str(&format!(
            "\n[[abilities]]\nid = \"extra_{n}\"\nname = \"Extra {n}\"\ntarget_type = \"Enemy\"\n\
             resource = \"None\"\nresource_cost = 0\ncast_time_ms = 0\ncooldown_ms = 1_000\n\
             gcd = \"Normal\"\nrange_mm = 6_000\ncast_while_moving = true\nschool = \"Alchemy\"\n\
             effects = [{{ type = \"Damage\", amount = {}, categories = [\"Shadow\"] }}]\n",
            n + 1
        ));
    }
    text
}

/// The fixture plus a third class file of `extra` abilities.
fn load_with_extra(extra: &str) -> Result<CombatData, Vec<String>> {
    CombatData::from_sources(
        Source {
            path: COMBAT.path,
            text: FIXTURE_COMBAT,
        },
        &[
            Source {
                path: FIXTURE_PATHS[PD],
                text: FIXTURE_CLASSES[PD],
            },
            Source {
                path: FIXTURE_PATHS[TEST],
                text: FIXTURE_CLASSES[TEST],
            },
            Source {
                path: "assets/data/classes/riftcaller.toml",
                text: extra,
            },
        ],
    )
}

/// The fixture with one edit to each of its class files (`None` keeps it).
fn load_edited(
    pd: Option<(&str, &str)>,
    test: Option<(&str, &str)>,
) -> Result<CombatData, Vec<String>> {
    let pd = pd.map_or_else(
        || FIXTURE_CLASSES[PD].to_owned(),
        |(from, to)| edit(FIXTURE_CLASSES[PD], from, to),
    );
    let test = test.map_or_else(
        || FIXTURE_CLASSES[TEST].to_owned(),
        |(from, to)| edit(FIXTURE_CLASSES[TEST], from, to),
    );
    load(FIXTURE_COMBAT, [&pd, &test])
}

/// Slice 1.1 (ADR 0098): a gated two-branch ability, a count-scaled one, a
/// conditional heal and passives, appended to the fixture's test class.
const MECHANICS: &str = r#"
[[abilities]]
id = "verdict"
name = "Verdict"
target_type = "Enemy"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 12_000
cast_while_moving = true
school = "Alchemy"
dispel = "Magic"
conditions = [{ type = "Any", conditions = [{ type = "TargetHealthAbove", percent = 80 }, { type = "TargetHealthBelow", percent = 20 }] }]

[[abilities.effects]]
type = "Conditional"
condition = { type = "TargetHealthAbove", percent = 80 }
then = [{ type = "Damage", amount = 16, categories = ["Shadow"] }]
else = [{ type = "Damage", amount = 22, categories = ["Shadow"] }, { type = "ApplyCC", category = "Root", duration_ms = 1_000 }]

[[abilities]]
id = "mercy"
name = "Mercy"
target_type = "Enemy"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 12_000
cast_while_moving = true
school = "Alchemy"
effects = [{ type = "Damage", amount = 14, categories = ["Poison"], scale = { per_aura = 3, auras = ["blight", "hobble"], max = 19 } }]

[[abilities]]
id = "tend"
name = "Tend"
target_type = "Friendly"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 12_000
cast_while_moving = true
school = "Alchemy"

[[abilities.effects]]
type = "Conditional"
condition = { type = "TargetHasAura", ability = "wellspring", own = true }
then = [{ type = "Heal", amount = 8, scale = { per_aura = 2, auras = ["wellspring"], max = 10 } }]

[[passives]]
id = "keen"
name = "Keen"
effects = [
  { type = "SpellDamage", ability = "verdict", percent = 10 },
  { type = "CategoryDamage", category = "Poison", percent = 5 },
  { type = "CastWhileMoving", ability = "slumber" },
  { type = "GlobalCooldown", percent = 50 },
]
"#;

/// An ability for the fixture's test class (`target_type`, `cooldown_ms`,
/// `effects` and `area` as TOML values; `area` may be empty), ADR 0100.
fn area_ability(target: &str, cooldown_ms: u32, effects: &str, area: &str) -> String {
    let range = if target == "Self" { 0 } else { 20_000 };
    // An interrupt is always off the global cooldown.
    let gcd = if effects.contains("Interrupt") {
        "Off"
    } else {
        "Normal"
    };
    // Off the global cooldown an instant needs a cooldown of its own.
    let cooldown_ms = if gcd == "Off" && cooldown_ms == 0 {
        6_000
    } else {
        cooldown_ms
    };
    let area = if area.is_empty() {
        String::new()
    } else {
        format!("area = {area}\n")
    };
    format!(
        "\n[[abilities]]\nid = \"area_probe\"\nname = \"Area Probe\"\ntarget_type = \"{target}\"\nresource = \"None\"\nresource_cost = 0\ncast_time_ms = 0\ncooldown_ms = {cooldown_ms}\ngcd = \"{gcd}\"\nrange_mm = {range}\ncast_while_moving = true\nschool = \"Alchemy\"\ndispel = \"Magic\"\neffects = {effects}\n{area}"
    )
}

/// The fixture with `ability` added to the end of its test class.
fn with_ability(ability: &str) -> Result<CombatData, Vec<String>> {
    let test = format!("{}{ability}", FIXTURE_CLASSES[TEST]);
    load(FIXTURE_COMBAT, [FIXTURE_CLASSES[PD], &test])
}

const AREA_DAMAGE: &str = r#"[{ type = "Damage", amount = 10, categories = ["Shadow"] }]"#;
const AREA_STUN: &str = r#"[{ type = "ApplyCC", category = "Stun", duration_ms = 2_000 }]"#;
const AREA_HEAL: &str = r#"[{ type = "Heal", amount = 10 }]"#;

/// Shield and modifier abilities (ADR 0103) added to the fixture's test
/// class: a shield with both triggers, a scaled shield, a strip, healing
/// modifiers, filtered damage modifiers, a refresh and a passive.
const SHIELDS: &str = r#"
[[abilities]]
id = "ward"
name = "Ward"
target_type = "Friendly"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 12_000
cast_while_moving = true
school = "Alchemy"
dispel = "Magic"

[[abilities.effects]]
type = "Shield"
amount = 20
duration_ms = 8_000
stack = "Add"
max_percent = 20
on_depleted = { to = "Caster", effects = [{ type = "GainResource", resource = "Mana", amount = 5 }] }
on_removed = { to = "Bearer", effects = [{ type = "MovementSpeed", percent = 30, duration_ms = 3_000 }, { type = "Heal", amount = 4 }] }

[[abilities]]
id = "hide"
name = "Hide"
target_type = "Self"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 0
cast_while_moving = true
school = "Alchemy"
dispel = "Magic"
effects = [
  { type = "HealingTaken", percent = -25, duration_ms = 6_000, spread_max_ms = 3_000, dispel = "None" },
  { type = "Shield", amount = 0, duration_ms = 8_000, scale = { type = "CasterMaxHealth", percent = 15 } },
  { type = "HealingDone", duration_ms = 6_000, missing_health = { every_percent = 4, percent = 1, max_percent = 20 } },
]

[[abilities]]
id = "breaker"
name = "Breaker"
target_type = "Enemy"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 12_000
cast_while_moving = true
school = "Alchemy"
dispel = "Curse"
effects = [
  { type = "Purge", types = ["Magic"], priority = ["Shields"], max = 1 },
  { type = "RefreshAura", ability = "blight" },
  { type = "DamageDone", percent = -30, duration_ms = 6_000, except_caster = true },
  { type = "DamageTaken", percent = 15, duration_ms = 6_000, category = "Pet" },
]

[[abilities]]
id = "mantle"
name = "Mantle"
target_type = "Self"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 0
cast_while_moving = true
school = "Alchemy"
dispel = "Magic"
effects = [{ type = "Shield", amount = 3, duration_ms = 12_000, max_percent = 34, scale = { type = "PerSummon", percent_per = 8, max_percent = 24 } }]

[[passives]]
id = "thin"
name = "Thin"
effects = [{ type = "HealingDone", percent = 5, missing_health = { every_percent = 4, percent = 1, max_percent = 20 } }]
"#;

/// A self ability with `effects` (and the extra lines `more`), for the
/// immunity rules (ADR 0104).
fn self_ability(effects: &str, more: &str) -> String {
    format!(
        "\n[[abilities]]\nid = \"immunity_probe\"\nname = \"Immunity Probe\"\ntarget_type = \"Self\"\nresource = \"None\"\nresource_cost = 0\ncast_time_ms = 0\ncooldown_ms = 0\ngcd = \"Normal\"\nrange_mm = 0\ncast_while_moving = true\nschool = \"Alchemy\"\ndispel = \"Magic\"\n{more}effects = {effects}\n"
    )
}

/// A unit and the abilities that raise, order and consume it (ADR 0110),
/// added to the fixture's test class.
const SUMMONS: &str = r#"
[[units]]
id = "thrall"
name = "Thrall"
health_percent = 20
damage_taken_percent = -10
speed_percent = 100
lifetime_ms = 20_000
cap = 3
cap_raised_by = [{ ability = "bulwark", add = 2 }]
leash_mm = 30_000
follow_mm = 3_000
model = "ghoul"
school = "Nature"
attack = { reach_mm = 2_000, swing_ms = 1_500, damage = 600, categories = ["Pet"] }

[[abilities]]
id = "raise"
name = "Raise"
target_type = "Self"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 0
cast_while_moving = true
school = "Nature"
dispel = "None"
effects = [{ type = "Summon", unit = "thrall", count = 2, cost = { resource = "Mana", amount = 5 } }]

[[abilities]]
id = "unleash"
name = "Unleash"
target_type = "Enemy"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 40_000
cast_while_moving = true
school = "Nature"
dispel = "None"
summons = { unit = "thrall", at_least = 1 }
effects = [
  { type = "CommandSummons", unit = "thrall", order = "Attack", duration_ms = 6_000, swing_percent = 50 },
  { type = "Conditional", condition = { type = "All", conditions = [{ type = "SummonWithin", unit = "thrall", within_mm = 3_000 }, { type = "CasterSummons", unit = "thrall", at_least = 2 }] }, then = [{ type = "Damage", amount = 100, categories = ["Physical"] }] },
]

[[abilities]]
id = "ossuary"
name = "Ossuary"
target_type = "Self"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 0
cast_while_moving = true
school = "Nature"
dispel = "Magic"
summons = { unit = "thrall", at_least = 1, consume_all = true }
effects = [{ type = "Shield", amount = 3, duration_ms = 12_000, scale = { type = "PerSummon", percent_per = 8, max_percent = 24 } }]
"#;

fn summons_texts() -> [String; 2] {
    [
        FIXTURE_CLASSES[PD].to_owned(),
        format!("{}{SUMMONS}", FIXTURE_CLASSES[TEST]),
    ]
}

/// The summons fixture with one edit to its test class.
fn with_summons(from: &str, to: &str) -> Vec<String> {
    let [pd, test] = summons_texts();
    load(FIXTURE_COMBAT, [&pd, &edit(&test, from, to)]).expect_err("the edit must be rejected")
}

/// A companion, a shade and the abilities that relay through, move with,
/// and centre areas on units (ADR 0111), added to the summons fixture.
const COMPANIONS: &str = r#"
[[units]]
id = "hound"
name = "Hound"
health_percent = 100
damage_taken_percent = -30
speed_percent = 100
lifetime_ms = 0
cap = 1
leash_mm = 40_000
follow_mm = 3_000
model = "hound"
school = "Nature"
attack = { reach_mm = 2_000, swing_ms = 2_000, damage = 600, categories = ["Pet"] }
companion = { regrow_ms = 25_000, area_taken_percent = -50 }

[[units]]
id = "shade"
name = "Shade"
health_percent = 10
speed_percent = 100
lifetime_ms = 8_000
cap = 1
leash_mm = 25_000
follow_mm = 0
model = "shade"
school = "Nature"
untargetable = true
attack = { reach_mm = 2_000, swing_ms = 1_000, damage = 1, categories = ["Shadow"] }
mirror = { percent = 40, abilities = ["haft_strike"], categories = ["Shadow"] }

[[abilities]]
id = "bowl"
name = "Bowl"
target_type = "Enemy"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 30_000
cast_while_moving = true
school = "Nature"
dispel = "None"
relay = { unit = "hound" }
effects = [{ type = "Leap", to = "Target", stop_mm = 1_000, speed_mm_per_s = 60_000, blocked_by_root = false, by = "Companion" }]

[[abilities]]
id = "mend_through"
name = "Mend Through"
target_type = "Friendly"
resource = "Mana"
resource_cost = 10
cast_time_ms = 1_000
cooldown_ms = 0
gcd = "Normal"
range_mm = 30_000
cast_while_moving = false
school = "Nature"
dispel = "None"
relay = { unit = "hound", mode = "Fallback", range_mm = 15_000 }
effects = [{ type = "Heal", amount = 100 }]

[[abilities]]
id = "send"
name = "Send"
target_type = "EnemyOrFriendly"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 40_000
cast_while_moving = true
school = "Nature"
dispel = "None"
effects = [{ type = "CommandSummons", unit = "hound", order = "ByTarget" }]

[[abilities]]
id = "trade"
name = "Trade"
target_type = "Self"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 40_000
cast_while_moving = true
school = "Nature"
dispel = "None"
relay = { unit = "hound" }
effects = [{ type = "Swap", with = "Companion" }]

[[abilities]]
id = "bloom"
name = "Bloom"
target_type = "Enemy"
resource = "Mana"
resource_cost = 10
cast_time_ms = 0
cooldown_ms = 15_000
gcd = "Normal"
range_mm = 40_000
cast_while_moving = true
school = "Nature"
dispel = "None"
effects = [{ type = "Damage", amount = 100, categories = ["Shadow"] }]

[abilities.area]
shape = { type = "AroundSummon", unit = "thrall", radius_mm = 5_000, consume = true }
affects = "Enemies"
max_targets = 3

[[passives]]
id = "rootbound"
name = "Rootbound"
effects = [{ type = "Companion", unit = "hound" }]
"#;

/// An anchor kind and the abilities that open, use and collapse it (ADR
/// 0117), added to the fixture's test class.
const ANCHORS: &str = r#"
[[anchors]]
id = "rift"
name = "Rift"
lifetime_ms = 15_000
cap = 2
cap_raised_by = [{ ability = "bulwark", add = 1 }]
model = "tear"

[[abilities]]
id = "score"
name = "Score"
target_type = "Ground"
resource = "None"
resource_cost = 0
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 30_000
cast_while_moving = true
school = "Nature"
effects = [{ type = "OpenAnchor", anchor = "rift" }]

[abilities.area]
shape = { type = "AtPoint", radius_mm = 1_000 }
affects = "Allies"
max_targets = 1

[[abilities]]
id = "mark_rift"
name = "Mark Rift"
target_type = "Enemy"
resource = "None"
resource_cost = 0
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 30_000
cast_while_moving = true
school = "Nature"
effects = [{ type = "OpenAnchor", anchor = "rift", at = "Target" }]

[[abilities]]
id = "stepthrough"
name = "Stepthrough"
target_type = "Self"
resource = "None"
resource_cost = 0
cast_time_ms = 0
cooldown_ms = 20_000
gcd = "Off"
range_mm = 0
cast_while_moving = true
school = "Nature"
anchor = { kind = "rift", within_mm = 30_000, consume = true, required = false }
effects = [{ type = "Teleport", to = "Anchor", distance_mm = 10_000 }]

[[abilities]]
id = "misplace"
name = "Misplace"
target_type = "Enemy"
resource = "None"
resource_cost = 0
cast_time_ms = 0
cooldown_ms = 0
gcd = "Normal"
range_mm = 30_000
cast_while_moving = true
school = "Nature"
anchor = { kind = "rift", within_mm = 20_000, from = "Target", consume = true }
effects = [{ type = "TeleportTarget", to = "Anchor" }]

[[abilities]]
id = "collapse"
name = "Collapse"
target_type = "Self"
resource = "None"
resource_cost = 0
cast_time_ms = 0
cooldown_ms = 15_000
gcd = "Normal"
range_mm = 0
cast_while_moving = true
school = "Nature"
anchor = { kind = "rift", pick = "All", consume = true }
effects = [{ type = "Damage", amount = 100, categories = ["Physical"] }]

[abilities.area]
shape = { type = "AroundAnchors", radius_mm = 5_000 }
affects = "Enemies"
max_targets = 3
delay_ms = 400
"#;

/// The names of a kit file's abilities (`## Abilities`) and passives
/// (`## Passives`), in order.
fn kit_file_names(kit: &str) -> (Vec<&str>, Vec<&str>) {
    let (mut abilities, mut passives) = (Vec::new(), Vec::new());
    let mut section = "";
    let lines: Vec<&str> = kit.lines().collect();
    for (at, line) in lines.iter().enumerate() {
        // The next written line (kit files may leave a blank line after a
        // heading) says whether the heading is an ability's.
        let next = lines[at + 1..].iter().find(|next| !next.trim().is_empty());
        if let Some(title) = line.strip_prefix("## ") {
            section = title.trim();
        } else if let Some(name) = line.strip_prefix("### ")
            && next.is_some_and(|next| next.starts_with("- **Category:**"))
        {
            match section {
                "Abilities" => abilities.push(name.trim()),
                "Passives" => passives.push(name.trim()),
                _ => {}
            }
        }
    }
    (abilities, passives)
}

/// The shipped rules with the Wildkeeper's file alone, with one edit.
fn wildkeeper_with(from: &str, to: &str) -> Result<CombatData, Vec<String>> {
    let path = "assets/data/classes/wildkeeper.toml";
    let edited = edit(
        include_str!("../../../../assets/data/classes/wildkeeper.toml"),
        from,
        to,
    );
    let classes: Vec<Source<'_>> = CLASSES
        .iter()
        .map(|source| Source {
            path: source.path,
            text: if source.path == path {
                &edited
            } else {
                source.text
            },
        })
        .collect();
    CombatData::from_sources(COMBAT, &classes)
}

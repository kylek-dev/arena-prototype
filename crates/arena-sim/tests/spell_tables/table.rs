//! The table itself, `web/src/generated/spells.js`.

use super::*;

/// The table: the data version, the default class with its health pool and
/// resources, every class with its kit, and every spell in index order.
pub(super) fn table(data: &CombatData) -> String {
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
        "/** The class the rules seat when a setup names none (`Class::DEFAULT`, ADR 0095): the test class; players start as `PLAYER_DEFAULT_CLASS`. */"
    );
    let _ = writeln!(
        out,
        "export const DEFAULT_CLASS = {};\n",
        quote(Class::DEFAULT.id())
    );
    let _ = writeln!(
        out,
        "/** The class a player plays until they choose one (`Class::PLAYER_DEFAULT`, slice 4.1; proposed). */"
    );
    let _ = writeln!(
        out,
        "export const PLAYER_DEFAULT_CLASS = {};\n",
        quote(Class::PLAYER_DEFAULT.id())
    );
    let default = data
        .class_of(Class::DEFAULT)
        .expect("the data defines the default class");
    let _ = writeln!(
        out,
        "/** The largest pool or amount the data may hold (`data::MAX_AMOUNT`, ADR 0094). */\nexport const MAX_AMOUNT = {};\n",
        data::MAX_AMOUNT
    );
    let _ = writeln!(
        out,
        "/** The default class's health pool (ADR 0094). */\nexport const DEFAULT_HEALTH = {};\n",
        default.health_pool
    );
    out.push_str(
        "/** The default class's resources, in a fighter's order (ADR 0094). */\nexport const DEFAULT_RESOURCES = [\n",
    );
    for resource in &default.resources {
        out.push_str(&resource_row("  ", resource));
    }
    out.push_str("];\n\n");
    let rules = data.rules();
    let stats = &rules.stats;
    let _ = writeln!(
        out,
        "/** Stat points (ADR 0168): the budget every player spreads, what a point of each gives in permille, and the build of a player who chose none. */\nexport const STAT_RULES = {{\n  points: {},\n  castSpeedPermille: {},\n  critPermille: {},\n  defensePermille: {},\n  ruinPermille: {},\n  critDamagePercent: {},\n  defaultBuild: {{ castSpeed: {}, crit: {}, defense: {}, ruin: {} }},\n}};\n",
        stats.points,
        stats.cast_speed_permille,
        stats.crit_permille,
        stats.defense_permille,
        stats.ruin_permille,
        rules.crit.damage_percent,
        stats.default_build.cast_speed,
        stats.default_build.crit,
        stats.default_build.defense,
        stats.default_build.ruin,
    );
    out.push_str(
        "/** Every class, in wire order (`Class::ALL`): its numbers and its kit, the spell indices a fighter of the class may cast (ADR 0095). */\nexport const CLASSES = [\n",
    );
    // The hands a class holds a weapon in come from the client's visuals
    // (ADR 0127): the page offers a glow for each (ADR 0150).
    let visuals: toml::Table =
        toml::from_str(include_str!("../../../../assets/data/visuals/weapons.toml")).unwrap();
    let held = |id: &str| -> Vec<String> {
        let class = visuals.get("classes").and_then(|classes| classes.get(id));
        [("weapon", "main"), ("weapon_left", "off")]
            .into_iter()
            .filter(|(key, _)| class.and_then(|class| class.get(*key)).is_some())
            .map(|(_, hand)| quote(hand))
            .collect()
    };
    for class in Class::ALL {
        let file = data.class_of(class).expect("the data defines every class");
        let hands = held(&file.id);
        let includes: Vec<_> = file.includes.iter().map(|id| quote(id)).collect();
        let include_tags: Vec<_> = file.include_tags.iter().map(|tag| quote(tag)).collect();
        let kit: Vec<_> = data
            .kit_of(class)
            .iter()
            .map(|spell| spell.index().to_string())
            .collect();
        let role = match file.role {
            Role::Melee => "melee",
            Role::Caster => "caster",
            Role::Healer => "healer",
        };
        let _ = writeln!(
            out,
            "  {{\n    id: {},\n    index: {},\n    name: {},\n    role: \"{role}\",\n    colour: {},\n    emblem: {},\n    summary: {},\n    playable: {},\n    fixture: {},\n    customOnly: {},\n    healthPool: {},\n    resources: [",
            quote(&file.id),
            class.index(),
            quote(&file.name),
            quote(&file.colour),
            file.emblem
                .as_deref()
                .map_or_else(|| "null".to_owned(), quote),
            quote(&file.summary),
            file.playable,
            file.fixture,
            file.custom_only,
            file.health_pool,
        );
        for resource in &file.resources {
            out.push_str(&resource_row("      ", resource));
        }
        let _ = writeln!(
            out,
            "    ],\n    includes: [{}],\n    includeTags: [{}],\n    kit: [{}],\n    attack: {},\n    hands: [{}],\n    passives: [{}],",
            includes.join(", "),
            include_tags.join(", "),
            kit.join(", "),
            attack_row(file.attack.as_ref()),
            hands.join(", "),
            passive_rows(data, file),
        );
        out.push_str(&guide_row(&file.guide));
        out.push_str("  },\n");
    }
    out.push_str("];\n\n");
    out.push_str(
        "/** The spell schools (ADR 0107), in wire order: an interrupt locks the school of the cast it stops; a physical school's effects are never dispellable. */\nexport const SCHOOLS = [\n",
    );
    for school in &data.rules().schools {
        let _ = writeln!(
            out,
            "  {{ id: {}, physical: {} }},",
            quote(&school.id),
            school.physical
        );
    }
    out.push_str("];\n\n");
    out.push_str(
        "/** Every ability of the combat data, in spell index order (ADR 0093). */\nexport const SPELLS = [\n",
    );
    for spell in data.spell_ids() {
        // A shared ability (ADR 0104) has no class of its own: `null`.
        let owner = data.owner(spell);
        let class = owner.map(|class| class.id.as_str());
        let ability = data.ability(spell);
        out.push_str(&row(spell.index(), class, ability, icon_of(owner, ability)));
    }
    out.push_str("];\n\n");
    out.push_str(
        "/** The unit registry (ADR 0110), in wire order: what abilities summon. */\nexport const UNITS = [\n",
    );
    let reference = u64::from(data.rules().summons.reference_health);
    let mut index = 0;
    for class in data.classes() {
        for unit in &class.units {
            let _ = writeln!(
                out,
                "  {{ id: {}, index: {index}, name: {}, class: {}, maxHealth: {}, lifetimeMs: {}, cap: {}, leashMm: {}, model: {}{}{}{}{}{} }},",
                quote(&unit.id),
                quote(&unit.name),
                quote(&class.id),
                reference * u64::from(unit.health_percent) / 100,
                unit.lifetime_ms,
                unit.cap,
                unit.leash_mm,
                quote(&unit.model),
                // ADR 0111: a persistent companion and its regrowth, an
                // untargetable shade.
                unit.companion
                    .as_ref()
                    .map_or_else(String::new, |companion| {
                        format!(", regrowMs: {}", companion.regrow_ms)
                    }),
                if unit.untargetable {
                    ", untargetable: true"
                } else {
                    ""
                },
                // ADR 0113: its share of the blows on an ally it guards.
                unit.guard.map_or_else(String::new, |guard| format!(
                    ", guard: {{ percent: {}, stage: {}, rangeMm: {} }}",
                    guard.percent,
                    quote(&format!("{:?}", guard.stage)),
                    guard.range_mm
                )),
                // ADR 0111: a mirror's share of its owner's damage (the
                // tooltip's `{mirror}`, ADR 0121).
                unit.mirror
                    .as_ref()
                    .map_or_else(String::new, |mirror| format!(
                        ", mirrorPercent: {}",
                        mirror.percent
                    )),
                // ADR 0110: abilities raising its cap while their aura is
                // on its owner (the tooltip's `{cap_raise}`, ADR 0121).
                if unit.cap_raised_by.is_empty() {
                    String::new()
                } else {
                    format!(
                        ", capRaisedBy: [{}]",
                        unit.cap_raised_by
                            .iter()
                            .map(|raise| format!(
                                "{{ ability: {}, add: {} }}",
                                quote(&raise.ability),
                                raise.add
                            ))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }
            );
            index += 1;
        }
    }
    out.push_str("];\n\n");
    out.push_str(
        "/** The ground anchor kinds (ADR 0117), in wire order: what abilities open and use. */\nexport const ANCHORS = [\n",
    );
    for (index, anchor) in data.anchors().iter().enumerate() {
        let class = data
            .classes()
            .iter()
            .find(|class| class.anchors.iter().any(|a| a.id == anchor.id))
            .expect("every anchor is a class file's");
        let raised: Vec<String> = anchor
            .cap_raised_by
            .iter()
            .map(|raise| {
                format!(
                    "{{ ability: {}, add: {} }}",
                    quote(&raise.ability),
                    raise.add
                )
            })
            .collect();
        let _ = writeln!(
            out,
            "  {{ id: {}, index: {index}, name: {}, class: {}, lifetimeMs: {}, cap: {}, capRaisedBy: [{}] }},",
            quote(&anchor.id),
            quote(&anchor.name),
            quote(&class.id),
            anchor.lifetime_ms,
            anchor.cap,
            raised.join(", "),
        );
    }
    out.push_str("];\n");
    out
}

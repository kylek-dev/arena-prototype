# ADR 0091: Class kits and tunable combat data

Date: 2026-12-12. **Status: proposed (design documents only; nothing is implemented).** The decisions listed as the user's below were made by the user on 2026-12-12; the kits themselves are proposals for review. Builds on [ADR 0048](0048-server-authoritative-casting-and-resources.md) (casting and resources) and [ADR 0064](0064-effects-buffs-and-debuffs.md) (effects, buffs and debuffs), and on the data contract in [ABILITIES.md](../ABILITIES.md).

## Context

The game has six classes in code (`crates/arena-sim/src/classes.rs`), some with healer specialisations, and a shared test kit, but no class kits. The user wants classes to decide which spells a player can use, designed against one template so kits are comparable, with spell icons generated later.

Combat numbers are constants in code today: every unit has 100 health (`MAX_HEALTH`), resources go to 100, and spell values live in `spells.rs`. The user wants to tune health, resources and damage freely, and finds a 100-point health bar odd.

## Decision

### Classes and kits

- **Nine classes, one role each** (the user's decision): three melee (Gladiator, Nightblade, Sunwarden), three casters (Necromancer, PlagueDoctor, Riftcaller) and three healers (Wildkeeper, Bloodbinder, Tidesinger). Existing class names are reused; Sunwarden, Riftcaller and Tidesinger are working names. One role per class replaces the healer specialisations once accepted.
- **A class colour per class** (the user's decision), a palette swatch: Gladiator `ember-5`, Nightblade `arcane-5`, Sunwarden `gold-4`, Necromancer `arcane-6`, PlagueDoctor `ochre-1`, Riftcaller `sky-5`, Wildkeeper `leaf-5`, Bloodbinder `ember-3`, Tidesinger `teal-4`. It colours the class's name, picker entry, guide and docs.
- **Dispels** (the user's decision, 2026-12-12): every harmful effect has a dispel type (Magic, Poison, Curse, Bleed, None). Physical and martial effects are never dispellable, except bleeds, which only abilities naming Bleed remove. Magic crowd control can be dispelled (casters' and healers' crowd control is usually Magic; melee crowd control only when magical). Healing reduction is never dispellable. Details in the template's "Dispels" section.
- **One template** ([docs/classes/TEMPLATE.md](../classes/TEMPLATE.md)) sets the ability categories and counts (the user's template), a healer variant, the class file outline, and the shared CC break, **Break Free**.
- **Area effects are limited** (the user's decision): melee 1–2 situational area damage and 0–1 area crowd control; casters 1–2 area damage and 0–3 area control; healers 1–2 area heals instead of area damage and 0–3 area control. No spammable area damage (15 s minimum cooldown, no passive cleave). Caps: 3 enemies for area damage and area control, 3 allies for area heals. Knockbacks and pulls have diminishing returns (a shared Displacement kind).
- **Only melee classes auto attack** (the user's decision). Two-handed weapons swing slower and harder, one-handed faster and lighter, at the same damage per second. Disarm stops swings.
- **Original names.** Example spells named like another game's spells were renamed: Soul Rot → Soulwither, Grim Harvest → Reaper's Crescent, Renewal → Heartwood Mend.

### Tunable combat data

- **Every gameplay number is data** (the user's decision): class health pools and resources, auto attacks, every ability value, the global combat rules (GCD, melee reach, diminishing returns, area caps, crit, resilience, cast buffer), and broad per-class multipliers. Server and client load the same versioned files; the server is authoritative and a match records the data version. Data is validated before a match and reloadable in development.
- **Health in the tens of thousands** (the user's decision). Each class sets its own pool; the reference pool is 30,000. Health becomes a 32-bit value.
- Kits state damage, healing and shields as a percentage of the reference pool; when an ability is built, its data holds the absolute amount, and tuning happens there.
- Behaviour tests use fixture data or read values from data, so retuning does not break them.

## Consequences

- Building the kits needs shared mechanics first. Nearly every kit uses area resolution, absorb shields, immunity, knockback and pull, cleanse and purge, healing reduction, root and slow immunity and Break Free; each class file lists its own under "New mechanics".
- Moving constants to data touches `spells.rs`, `arena.rs` (`MAX_HEALTH`, `MAX_RESOURCE`), `formulas.rs`, `auto_attacks.rs`, the protocol (health and resources become 32-bit) and the client HUD.
- Icons are generated in the implementation phase with `scripts/gen-image.sh` (Gemini through Antigravity CLI); their provenance is recorded like other AI assets.

## Open

- The kits' numbers, and each class's health pool and resource values.
- How data versions reach clients (bundled with the build or sent by the server).
- The diminishing-returns reset window and how many classes ship first.

# Ability Data Contract (Draft v0.2)

**Owner:** Skide (Gameplay)  
**Status:** Proposal — requires team review. The loader and the fields marked *implemented* below exist since slice 0.2 ([ADR 0092](decisions/0092-combat-data-files.md)), and the spell list comes from the data since slice 0.3 ([ADR 0093](decisions/0093-one-spell-list.md)); the rest of this draft is still a proposal.  
**Format:** TOML: `assets/data/combat.toml` for the global rules, one file per class in `assets/data/classes/` with one `[[abilities]]` entry per ability  
**Scope:** Static ability definitions, not runtime combat state

This page is an index: a rule is described in its section's file ([ADR 0212](decisions/0212-documents-by-topic.md)). The section numbers are the ones other files refer to.

| Sections | About | File |
| --- | --- | --- |
| 1, 2, 2.1 | Goals, file layout, `combat.toml` | [abilities/files.md](abilities/files.md) |
| 2.2 | Class files | [abilities/class-files.md](abilities/class-files.md) |
| 3, 3.1 | Ability fields, target types | [abilities/fields.md](abilities/fields.md) |
| 3.2 | Areas, telegraphs, zones | [abilities/areas.md](abilities/areas.md) |
| 3.3 | Tooltip templates | [abilities/tooltips.md](abilities/tooltips.md) |
| 4–4.3 | Effect types, damage over time, resource generation | [abilities/effects.md](abilities/effects.md) |
| 4.4, 4.14 | Summoning, ground anchors | [abilities/effects-summons-and-anchors.md](abilities/effects-summons-and-anchors.md) |
| 4.5–4.7 | Shields, modifiers, immunity, parry, dispels | [abilities/effects-shields-immunity-dispels.md](abilities/effects-shields-immunity-dispels.md) |
| 4.8, 4.9 | Movement, stealth | [abilities/effects-movement-and-stealth.md](abilities/effects-movement-and-stealth.md) |
| 4.10–4.13 | Links, procs, channels, spreading damage over time | [abilities/effects-links-procs-channels.md](abilities/effects-links-procs-channels.md) |
| 4.15 | Renewal, choices, counters and other class redesign rules | [abilities/effects-renewal-choices-and-counters.md](abilities/effects-renewal-choices-and-counters.md) |
| 5–8 | Conditions, resources, casting, crowd control | [abilities/casting-and-control.md](abilities/casting-and-control.md) |
| 9 | Validation, data version | [abilities/validation.md](abilities/validation.md) |
| 10–13 | Examples, ownership, future, what is implemented | [abilities/status.md](abilities/status.md) |

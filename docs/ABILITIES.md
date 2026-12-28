# Ability Data Contract (Draft v0.2)

**Owner:** Skide (Gameplay)  
**Status:** Proposal — requires team review. The loader and the fields marked *implemented* below exist since slice 0.2 ([ADR 0092](decisions/0092-combat-data-files.md)), and the spell list comes from the data since slice 0.3 ([ADR 0093](decisions/0093-one-spell-list.md)); the rest of this draft is still a proposal.  
**Format:** TOML: `assets/data/combat.toml` for the global rules, one file per class in `assets/data/classes/` with one `[[abilities]]` entry per ability  
**Scope:** Static ability definitions, not runtime combat state

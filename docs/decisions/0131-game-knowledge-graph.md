# ADR 0131: Game knowledge graph for agents

Date: 2026-12-17. **Status: proposed (implemented on `feat/game-graph`; the design was approved by the user on 2026-12-17, the choices marked "chosen here" are for the user's review).** Builds on [ADR 0091](0091-class-kits-and-tunable-combat-data.md) and [ADR 0092](0092-combat-data-files.md) (kits as data files), [ADR 0120](0120-icon-ids-and-the-icon-pipeline.md) (icon ids), [ADR 0122](0122-spell-visuals-registry.md) (the visuals registry), [ADR 0053](0053-finished-character-kits.md) (character kits) and [ADR 0126](0126-data-driven-bot-priorities.md) (bot files).

## Context

Questions agents keep asking about the game cross many files: which abilities have no look yet, which Meshy tasks made an icon and what they cost, which decisions govern `assets/data/visuals.toml`, what a character kit offers, what a class is still missing. Each answer means reading several TOML and JSON files, the 2,900-line provenance file and the decision records, and the answers drift as the files change. The user wanted one queryable graph, generated from the repository so it never drifts, with no paid services and no language-model extraction.

## Decision

- **Store: LadybugDB** (the embedded graph database continuing Kùzu): Cypher queries, one file, no server. The Python package is `ladybug` (0.23.1, MIT, from the LadybugDB project, the name its installation guide gives; the Rust crate is `lbug`). The graph is a build product in the checkout's gitignored `target/game-graph/` (`graph.lbug` and `meta.json`).
- **Generated, never edited.** `scripts/game_graph/` parses the structured sources with the Python standard library:
  - **class files** (`assets/data/classes/*.toml`, the shared abilities in `combat.toml`): classes, abilities with their key numbers (cost, cast time, cooldown, range, school, summed direct damage and healing, effect types), passives, resources, units and anchors, and the references between them;
  - **bot files**: which abilities each bot casts or watches for;
  - **the icon manifest and `assets/icons/spells/`**: icons, painted when both sizes exist;
  - **`assets/data/visuals.toml`**: looks of both generations (`[vfx.*]` and ADR 0130's `[fx.*]`), their emitters and palette tints, school fallbacks, class swing looks and held weapons, unit looks;
  - **`docs/palette.json`**: swatches;
  - **character kits** (`assets/characters/kits/*/kit.json`): ancestry, body, options by group, regions, sockets, slots, model and licence;
  - **hub models** (`assets/hub/models/models.json`);
  - **decision records**: number, title, date, normalised status, the typed links in the header (supersedes, amends, extends, builds on, follows) and other references, and what each names: repository paths that exist (`GOVERNS`, with the section it is named in), crates, classes and kits;
  - **`assets/README.md` sections**: date, Meshy task ids (named by the icon or model beside them), credits, tools, licences and the assets and kit options each covers;
  - **checkbox items** in `planning/*.md` and `docs/*.md`, with the decisions, classes, kits and files they name;
  - **which code loads each data file**: string literals and `include_str!` paths in `crates/`, `scripts/` and `web/src/`.
- Every node keeps its source file and, where practical, its line; every node read from a file also has a `DEFINED_IN` edge to it. A reference to something no file defines stays visible as a node with `placeholder = true` (an icon id with no manifest entry or file, a `vfx_id` naming no look).
- **Only patterns, no reading of prose (chosen here):** a tool counts for a provenance section when the section names it outside a negation; credits are the stated totals ("100 credits for the 25"), else a per-item price times the task ids in the same bullet, marked `estimate` in `credits_basis`; `GOVERNS` means "the ADR names this path", not a judgement of ownership.
- **Freshness.** `meta.json` records every source's time, size and SHA-256 and a hash of the generator. Every entry point stats the sources first (about 10 ms) and rebuilds the whole graph if one changed (about 1.6 s on `main`), into a new file swapped in under a file lock.
- **Access.**
  - `scripts/kg` (a uv script that brings `ladybug` itself): `find`, `links`, `path`, `query`, `stats`, `rebuild`, `export`, `mcp`; `--root` reads another checkout and `--db` puts the graph elsewhere.
  - A stdio MCP server (`scripts/kg mcp`, standard library JSON-RPC, no MCP SDK) with `kg_find`, `kg_links`, `kg_path`, `kg_query` and `kg_stats`, registered in `.mcp.json` as `game-graph`.
  - **Read-only twice over:** the database is opened in LadybugDB's read-only mode, and `kg_query` refuses before running any query with a writing, schema, file or extension clause, or a `CALL` other than the catalogue calls.
- **When to use it** is in AGENTS.md ("Game graph"): what exists, how things connect, provenance and impact; the facts stay in the source files, which are what an agent edits and cites.

## Consequences

- Answers cite a file and line, so an agent can check them, and they follow every edit without anyone maintaining them.
- The parsers follow today's file formats: a new data format, a new `assets/README.md` convention or a new kind of source needs a parser change (`tests/unit/test_game_graph.py` pins the current ones). Credits written in a new phrasing are missed rather than guessed.
- Paths named in prose count only if they exist, and adding a file an ADR already names does not by itself trigger a rebuild (only the listed sources and folders do); the next change to any source picks it up.
- The first `scripts/kg` run downloads `ladybug` (about 10 MB) into uv's cache.

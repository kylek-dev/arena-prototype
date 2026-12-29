# Working on Arena Prototype

## Product intent

Build an original browser-first arena combat game. Arena Prototype is a placeholder name. Read README.md, docs/GAME.md, docs/ARCHITECTURE.md, and the applicable decision records before changing architecture.

## Working agreement

- Develop and verify locally; ordinary edits, intermediate milestones and local commits do not require pushing or opening a pull request. Keep ordinary work local until it is complete and the user requests publication. Exception: completed, verified tasks run through the autonomous iteration workflow (`.agents/skills/iterate-game/SKILL.md` on `auto/*` branches) are authorized to push their `auto/*` branch and open a pull request targeting `main` (or a parent `auto/*` branch for stacked PRs).
- Clean up after yourself. Once a branch you worked in a separate git worktree is merged, or the user drops or supersedes it, remove that worktree in the same session (`git worktree remove`, which keeps anything uncommitted by refusing; never `--force` without the user's word) so its build output (`target/`, often 20–90 GB) goes with it, then `git worktree prune`. An agent that started a worktree owns its removal. After `docker compose up --build`, `docker image prune -f` drops the image it replaced. Orphaned worktrees once filled the disk (about 550 GB, 2026-12-21).
- When pushing completed work, never push directly to `main`. Push to a new working branch and open a pull request targeting `main` (or a stacked parent branch when building a PR stack), including for documentation and configuration changes. Treat a request to push completed work (or completion of an autonomous `auto/*` iteration) as authorization for this branch-and-PR workflow, not a direct push to `main`. Never bypass required reviews, status checks or branch protections, even if credentials allow it.
- Carry authorized tasks through implementation and relevant verification. Do not introduce repeated confirmation steps for ordinary reversible work.
- Shared documents are split by topic, and the old page is an index ([ADR 0212](docs/decisions/0212-documents-by-topic.md)). Add a review scenario to `docs/scenarios/<topic>.md`, what waits for the user's look to `docs/ui-review/<topic>.md`, an asset's origin to `assets/provenance/<topic>.md`, notes and log entries as new files in `planning/backlog/` and `planning/iteration-log/`, rules and messages in `docs/abilities/` and `docs/protocol/`.
- Do what was asked. List other work worth doing at the end and leave it alone.
- Think independently: check other agents' conclusions against the code or the evidence before acting on them.
- Every text a player reads follows the voice guide and glossary of [ADR 0198](docs/decisions/0198-interface-text.md): short, plain, American spelling, one word per thing. `tests/unit/player-text.test.mjs` checks the part a script can.
- Keep code, game rules, docs, and operational instructions readable as text. Prefer focused patches and ordinary open source tools over editor-only workflows.
- Use pinned dependencies and their version-specific documentation. Do not guess APIs from a different Bevy release.
- Keep the simulation independent of graphics, OS clocks, network I/O, and model APIs. Pass commands and ticks explicitly. Specify command ordering.
- Server authority is the intended design: clients submit intent; the server validates results. Never trust client health, damage, cooldown, or position claims.
- Record significant choices as numbered decision records, marking proposals and accepted decisions honestly.
- Use original IP. Do not import Blizzard data, UI, names, art, audio, maps, protocols, or proprietary source. Record third-party and AI asset provenance.
- Keep secrets, credentials, personal data, build outputs, and large raw captures out of Git. Use synthetic fixtures.
- Do not claim a browser, network, CI, publishing, or performance check passed unless actually observed. Distinguish completed work from plans.
- Do not add runtime LLM dependencies to combat. AI development assistance, bots, and offline authoring are separate concerns.

## Verification

While working, run only the tests for what you changed, once: `./scripts/check-changed.sh` picks them and says what it skips. Run the full checks that apply once, after the last edit and after any review fixes. Don't re-run passing tests or benchmark unless asked; an edit after the full run needs only the checks it can affect. For hard-to-reproduce bugs and risky changes (protocol, account migrations), check as much as needed.

The full check for Rust changes is `./scripts/check.sh`; `--wasm` adds both WASM Clippy checks for client changes. Its steps run side by side, logs in `target/check/`. Account tests need PostgreSQL: the script uses `ARENA_TEST_DATABASE_URL` or starts a throwaway `postgres:19.0-alpine` container (Docker required); without either it stops with an error. Run directly with `cargo test`, they skip when the variable is unset, which is not a pass. Add behavioral tests for game rules, exploit boundaries, replay order, and regressions. Use `npm test` (or `npm run test:watch`) for fast, deterministic JavaScript input unit tests. For client changes, also run the WASM Clippy check and build documented in docs/BROWSER.md. E2E and rendered browser validation are performed manually by the user; do not automatically run Playwright as a development or CI gate. Rendering changes require human browser review before merge/release; record its actual status without claiming an unobserved pass. Use `cargo run -p arena-headless` for the scripted scenario.

## Fast builds

- `./scripts/build-quick.sh` (`--both`, `--ui`) builds the page to try a change; never ship it. With `npm run dev`, saved combat and visuals data show without a build (ADR 0210). `./scripts/live-code.sh` also takes saved Rust into the running game in about 5 s (ADR 0216).
- `./scripts/new-worktree.sh NAME` makes a worktree that starts with compiled dependencies. Prefer it to `git worktree add`.
- `./scripts/farm.sh check|clippy|test|build WORKTREE` sends heavy CPU work to a helper computer, if any are set up; otherwise run it here through `./scripts/with-lock.sh`.

## Code graph

The `codebase-memory-mcp` server in `.mcp.json` holds a graph of the code's functions, types, files, calls and imports (binary on `PATH`; index in `~/.cache/codebase-memory-mcp`, outside Git). Use it for structure questions: who calls a function (`trace_path`, inbound), what a diff affects (`detect_changes`), where a symbol is defined (`search_graph`, `get_code_snippet`), a file's declarations (`get_file_outline`) or a folder overview (`get_architecture`). Read files directly when you already know where to look, need exact text to edit, or are working on data, docs or assets. Calls are matched by name, not by the compiler, so read the code before relying on a caller list or an impact estimate. Each checkout or worktree is its own project (`list_projects`); if results look stale or the project is missing, run `index_repository` with the checkout's absolute path.

## Repository map

- crates/arena-sim: pure fixed-tick rules and tests
- crates/arena-protocol: versioned match wire messages (no I/O)
- crates/arena-world: authoritative world server (Axum/Tokio WebSockets) and the `arena-door` front door
- deploy: container image, Caddy and Compose files for playtest hosting (docs/DEPLOYMENT.md)
- crates/arena-bot: bot players and load tester for the world server
- crates/arena-headless: executable scenario runner
- crates/arena-client: Bevy rendering and narrow browser bridge, a library
- crates/arena-web: the browser's engine module, only the entry point over arena-client
- crates/arena-live-code: the same for `scripts/live-code.sh`, outside the workspace and never shipped (ADR 0216)
- crates/arena-proclab: look-development lab, not shipped: a test town built with the client's scenery generators, and offscreen stills of the client itself (ADRs 0065 and 0066)
- web: HTML/CSS HUD and browser input
- tests/unit: deterministic JavaScript input unit tests
- tests/browser: optional, manually invoked Playwright diagnostics
- docs/research: dated findings with source links
- docs/decisions: proposals, evidence, and accepted decisions
- docs/wiki: versioned wiki pages
- planning: roadmap and source issue definitions

Never silently change license terms or erase someone else's work. Keep GitHub issue and project state exportable; see docs/GITHUB.md.

## Game graph

The `game-graph` MCP server in `.mcp.json` (also `scripts/kg`; [ADR 0131](docs/decisions/0131-game-knowledge-graph.md)) is a LadybugDB graph generated from the repository's own files: classes, abilities and their numbers, passives, bots, icons, looks and emitters (`assets/data/visuals/`), palette swatches, character kits and their options, sockets and slots, hub models, ADRs and what they name, `assets/provenance/` origins (Meshy task ids, credits, tools, licences) and planning checkboxes. Use it to find what exists, how things connect, where an asset came from and what a change would touch: `kg_find`, then `kg_links`, `kg_path` or read-only Cypher in `kg_query` (`scripts/kg query "MATCH ..."` from a shell). Every node names its source file and line: read that before relying on a detail, and edit the source files, never the graph. It rebuilds itself when a source changes; parsed patterns, not prose, so credits marked `estimate` and `GOVERNS` (an ADR names the path) are leads to check.

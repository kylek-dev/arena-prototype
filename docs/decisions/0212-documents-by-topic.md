# ADR 0212: Shared documents by topic

Date: 2026-12-28. **Status: proposed.** Changes where [ADR 0131](0131-game-knowledge-graph.md)'s graph reads provenance and checkboxes.

## Why

Seven documents grew to 119–447 KB. No agent could read one whole, and every agent wrote in the same places: in 262 merges replayed over 30 days, `docs/BROWSER.md` conflicted 25 times, `docs/UI-REVIEW.md` 17, `planning/ITERATION-LOG.md` 9 and `planning/BACKLOG.md` 7. The changes cluster: since 2026-12-10 about half of those to `BROWSER.md` fell in its last section, and most of those to `PROTOCOL.md` in two message tables and in one 28 KB paragraph listing every version.

## Decision

The old path stays, as an index that changes only when a file is added. The text is in folders, a file for each topic a task would name:

| Old page | Text now | Something new goes |
| --- | --- | --- |
| `docs/BROWSER.md` | `docs/browser/`, `docs/scenarios/` | a scenario at the end of its topic's file, named, without a number |
| `docs/UI-REVIEW.md` | `docs/ui-review/` | at the end of its topic's file |
| `planning/ITERATION-LOG.md` | `planning/iteration-log/` | a file for each entry; the codebase patterns stay on the old page |
| `planning/BACKLOG.md` | `planning/backlog/` | a file for each batch of notes |
| `assets/README.md` | `assets/provenance/` | a `## ` section in its topic's file |
| `docs/ABILITIES.md` | `docs/abilities/` | in its section's file; section numbers stay |
| `docs/PROTOCOL.md` | `docs/protocol/` | in its topic's file; a version is one line in `versions.md` |

- **Scenarios keep their old numbers**, now also as headings. New ones have none: 144 was given twice on parallel branches.
- **`docs/ui-review/2026-11.md` keeps November in its old order**, because its approvals close "every entry above".
- **Old log entries stay together** in three archive files rather than about 250 small ones.
- No text was changed. Added are titles, scenario headings and the index pages; relative links were adjusted, and the version paragraph has a line break before each number.

## Consequences

- Two agents on different topics write different files. Two on the same topic still meet at the end of one file, and two protocol changes still meet in `versions.md`, where they must: they want the same number.
- A branch that changed an old page before this conflicts there once. Its text belongs in the topic's file; the index stays as it is here.
- In the game graph, a checkbox's id and a node's source name the new file and line. The graph reads the folders listed in `TASK_DIRS` (`scripts/game_graph/parse.py`) and `assets/provenance/`.

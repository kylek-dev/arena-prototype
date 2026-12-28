# ADR 0213: A file for each subject of the looks

Status: proposed (2026-12-28). It changes no look: the value read is the same as before. Builds on [ADR 0122](0122-spell-visuals-registry.md) and [ADR 0210](0210-saved-data-without-a-build.md).

## Why

`assets/data/visuals.toml` had 27,900 lines and changed 185 times in 30 days, by everyone who touched any effect. In 262 merges replayed it conflicted 11 times, and an agent had to search it all for one spell.

## Decision

`assets/data/visuals/` is a folder, and its files are read as one:

| File | Holds |
|---|---|
| `shared.toml` | what each key of a look and an emitter means; caps, painted layers, body points, schools, the default looks, `[procs]`, `[costs]`, `[tempo]` |
| `weapons.toml` | the weapon models' numbers, each class's weapon, and the plain swings |
| `infusions/<id>.toml` | one infusion: its `[glows.*]` and what it sheds; `infusions/about.toml` says what each key means |
| `<class>.toml` | a class still in the first form |
| `riftcaller/`, `nightblade/`, `bloodbinder/` | a class in the second form: a few spells a file, each look with its emitters; `about.toml` has its colors and shapes |

- **No list of files.** The client's build script joins every `.toml` in the folder, in the order of their paths, each under a line `#@ <path>`. A new file is picked up by the next build, and at once in a development session.
- **A table or key stands in one file.** In two it is refused, naming both. A table's own tables (`[body.heights]` of `[body]`) may stand elsewhere. Order never matters. A file starts with a `[table]`.
- **Errors name the file and line**, those of the checks too.
- **Saved without a build, as before.** The dev server sends all the looks when one of their files is saved, new or gone. So while one file is broken, none of the looks change; the last good ones stay.
- **`scripts/vfx/write_looks.py`** writes a group into one file: the one it is in, or `--part`. A group spread over several files keeps its `# >>>` marks in each.

## Costs

- Some files are a little over 1,500 lines (Bloodbinder and Nightblade): whole spells, not cut apart.
- `ARENA_VISUALS` names a folder now; one file with all the looks still works.
- Three programs join the files: `visual_files/join.rs`, `live-data-server.mjs` and `visual_files.py`.

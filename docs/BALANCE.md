# Balance batch

The start of slice 4.2 of [the class kits plan](../planning/CLASS-KITS-PLAN.md):
a headless batch that plays class pairs bot vs bot and reports what decides
their matches, per class. It is information for the user, never a gate:
nothing in it passes or fails, and `cargo run -p arena-headless` with no
arguments (the headless scenarios and the bot proof) does not run it.

```sh
cargo run --release -p arena-headless --locked -- balance             # every pair of playable classes
cargo run --release -p arena-headless --locked -- balance --seeds 1-8 --brief \
  --out docs/balance/2026-12-15-all-classes.md --csv /tmp/balance.csv  # a report to keep
cargo run -p arena-headless --locked -- balance --classes nightblade,gladiator,test
cargo run -p arena-headless --locked -- balance --pair nightblade,gladiator --brief
```

| Flag | Default | Meaning |
| --- | --- | --- |
| `--classes A,B,...` | every playable class | Every pair of these classes from both sides, mirrors once (`A vs A`, `A vs B`, `B vs A`, `B vs B`). |
| `--one-side` | | Each cross pair from one side only: the earlier class as side 0 (the batch before 2026-12-15). |
| `--pair A,B` (repeatable) | | One pair: `A` is team 0 (side 0), `B` team 1. Added to `--classes`' pairs. |
| `--sizes 1,2` | `1,2` | Team sizes (1v1, 2v2, 3v3). |
| `--seeds 1-4` | `1-4` | Seeds: a range, a list or both (`1-3,9`). |
| `--matches N` | 4 | Matches per seed. |
| `--stats C/K/D[,C/K/D]` | none | Stat points of both sides, or of side 0 and side 1 ([below](#stat-points)). |
| `--jobs N` | one per core | Threads, each playing whole matchups. Never changes the numbers: each matchup plays alone and they print in pair order. |
| `--brief` | | The tables only, no per-side detail. |
| `--out FILE` | | Also writes the tables as Markdown (with the detail unless `--brief`): the data version, the command, the settings, the per-class tables, the win matrices and every matchup. The same batch writes the same bytes. |
| `--csv FILE` | | Also writes one CSV row per matchup with the raw numbers (wins, draws, length, time to kill, DPS, HPS, damage, healing, control taken), for a spreadsheet. |

Each pair and team size plays the bot proof's matches
([BOTS.md](BOTS.md), `arena_headless::bot_proof`): `N` matches per seed on
the Colosseum with a 180 s round limit, each match seeded from the seed as
`--simulate` seeds it, so the defaults reproduce the proof's wins and
match lengths. Every run is deterministic: the same data, bot lists and
flags print the same numbers. The run prints the combat data version
first; the default sweep takes every class offered to players (playable, not a test fixture and, since slice 4.1, not the test class, kept for custom matches), each pair in 1v1 and 2v2. The time it took goes to stderr, so the output stays the same.

Each cross pair plays from both sides, each class once as side 0 and once
as side 1, so a side bias cancels out of a class's numbers. Mirrors play
once. `--one-side` keeps the earlier class as side 0 only, and `--pair A,B`
plays exactly that order. The per-class tables and matrices add up
whatever sides were played, and the sides table shows side 0 against
side 1.

Run it in release. Measured 2026-12-15 on the 16-thread dev machine (WSL),
all nine classes (81 ordered pairs, 162 matchups): seeds 1 to 8 (5,184
matches) took 29 s with a thread a core. The default seeds 1 to 4 take
about 14 s. One side only (90 matchups, seeds 1 to 8) took 18 s with a
thread a core and 142 s with `--jobs 1`. Matches that run to the 180 s limit (the
healers' mirrors and pairings) cost the most.

## What it prints

A summary table, one row per pair and format:

| Column | Meaning |
| --- | --- |
| `A-B`, `draws` | Wins of side 0 and side 1, and draws (mutual or at the time limit). |
| `len s` | Mean match length, seconds. |
| `A kill s`, `B kill s` | Mean time of the side's first kill of an enemy player, over the matches where it got one (`-` if never): the time to kill. |
| `A DPS`, `B DPS` | The side's damage to enemies per player per second, over whole matches. |
| `A heal/m`, `B heal/m` | Healing done per match. |

Then a sides table and, per format, a table per class and a win matrix
(also Markdown tables, padded to read as text). The sides table gives
side 0's W-L-D against side 1 per format, cross-class and in mirrors, and
side 0's share of the decided matches (side 0's wins / side 0's and
side 1's wins, draws left out). About 50% means no side bias.

| Column | Meaning |
| --- | --- |
| `games`, `W-L-D`, `win`, `draw` | The class's matches against other classes (mirrors apart): wins, losses, draws (mutual or at the time limit), and the win and draw rates over every match, draws included (wins / W+L+D). |
| `len s` | Mean length of those matches. |
| `DPS`, `HPS` | Its damage to enemies and its healing, per player per second over whole matches (summons count for their owner). |
| `hard cc dealt s`, `hard cc taken s` | Seconds an enemy player spent under its stuns, incapacitates and fears a match, and its own player under the enemy's. A tick under several of them at once counts once. |
| `other cc dealt s`, `other cc taken s` | The same for silences, roots and disarms, overlaps counted once. |
| `mirror W-L-D` | The mirror: side 0's wins, side 1's, draws. |

The win matrix gives each row class's `W-L-D (win %)` against each column
class from both sides, with the win % counted over every match, draws
included. The diagonal is the mirror, marked `(mirror)`, from side 0's
view.

The report holds only what the batch prints, so re-running its command
rewrites it. Keep hand-written analysis in a separate notes file next to
it.

Then, unless `--brief`, each side of each matchup, per match:

- **wins**, mean time of its first damage and first kill;
- **damage** and **DPS** (whole match, and from its first damage on), and
  **healing**;
- **damage by source**: each ability (`key (dot)` for its damage over
  time, `swing` for weapon swings) with hits and share; healing by source;
- **uses** of each ability the rules accepted, and the five **most
  refused** (`ability:Reason`);
- **mitigation taken**: damage it took less through damage-taken auras
  (an estimate: each hit scaled back by its target's damage-taken percent
  as the tick began, so a reduction that applies to some blows only is
  over-counted) and damage shields absorbed on it;
- its blows **parried** and **into immunity**, by source;
- **control**: seconds a player spent under each control;
- **the Veil**: seconds a player spent in stealth, how often it was drawn,
  and ambushes (an accepted hostile ability that broke the caster's
  stealth) with the damage they dealt that tick;
- **in combat** seconds a player; **starved**: the share of those spent
  with less of the class's first resource (Energy, Momentum, Mana) than
  the cost of the ability that side used most among those that cost it;
  and the share spent within 2.5 m of an enemy player (in melee).

Summons and companions count for their owner's side; only players count
for control, the Veil, combat time and kills.

## Stat points

Fighters in a batch have no stat points
([ADR 0168](decisions/0168-stat-points.md)) unless `--stats` gives them, so
the numbers stay comparable with earlier reports. A build is points in cast
speed, critical strikes, defense and Ruin, within the budget in `combat.toml`:
`--stats 10/10/10` for both sides, `--stats 30/0/0,0/0/30` for side 0 and
side 1. To weigh two builds, play a mirror with one on each side and again
with them swapped. With builds each match also rolls from its own seed.
Bots do not play differently for their build. What a point is worth, the
budget and the default build are proposed, for the user to tune.

## Code

`arena_headless::balance` watches the runner's matches through
`runner::MatchObserver` (`run_matches_observed`); it never steers them. Its
tests check that a small batch is deterministic, matches the bot proof's
wins and uses, that its sums add up, that threads play the same batch
in the same order, that every pair plays from both sides unless
`--one-side`, and that overlapping controls count once. `arena_headless::balance_report` builds the per-class
tables, the win matrices, the Markdown report and the CSV from the
matchups alone; its tests use hand-made matchups (each class's record and
rates from both sides, the matrix adding both orders of a pair, side 0
against side 1 with mirrors apart, the expected rows of a known batch,
stable report bytes).

## Reports

- [2026-12-15, all nine classes](balance/2026-12-15-all-classes.md): seeds
  1 to 8, 1v1 and 2v2, both sides, data `b8ef9ad461fa0be1`.
  [Its notes](balance/2026-12-15-notes.md) list the clearest outliers and
  look at side bias: no bias shows between the sides cross-class, and
  mirrors lean both ways.

## Measurements

The balance slice after the Nightblade measurement (2026-12-13, the user's
decision): Pulse 7,500 → 1,500, Nightblade Energy regeneration 10 → 14 a
second, its bot spending Dread from 50 and not holding its burst for
Hiltfall's stun, Nightblade health 27,000 → 30,000, Decapitate's execute
6,600 → 5,000; and, so the Gladiator's proof still sees every ability, its
bot's Vaulting Strike also closes a 6–8 m gap Headlong cannot (proposed).
Seeds 1 to 4, 4 matches a seed (16 a row), before → after:

| Matchup | Format | Wins A-B | Length s | First kill A / B s | DPS A / B |
| --- | --- | --- | --- | --- | --- |
| Nightblade vs Gladiator | 1v1 | 0-16 → 5-11 | 24.9 → 27.2 | - / 24.9 → 28.7 / 26.6 | 801 / 1151 → 1183 / 1111 |
| Nightblade vs Gladiator | 2v2 | 0-16 → 5-11 | 30.0 → 31.9 | - / 27.2 → 31.4 / 28.2 | 566 / 952 → 944 / 946 |
| Nightblade vs test | 1v1 | 0-16 → 16-0 | 11.7 → 17.3 | - / 11.7 → 17.3 / - | 497 / 2496 → 1735 / 761 |
| Nightblade vs test | 2v2 | 0-16 → 16-0 | 16.4 → 20.6 | - / 13.6 → 16.1 / - | 386 / 1753 → 1477 / 611 |
| Gladiator vs test | 1v1 | 0-16 → 16-0 | 13.4 → 23.2 | - / 13.4 → 23.2 / - | 869 / 2764 → 1296 / 884 |
| Gladiator vs test | 2v2 | 0-16 → 16-0 | 14.8 → 25.2 | - / 12.2 → 21.2 / - | 782 / 2459 → 1193 / 800 |
| Nightblade mirror | 1v1 | 0-0 (16 draws) → 0-1 (15 draws) | 39.2 → 28.0 | 39.2 / 39.2 → 28.0 / 28.0 | 747 / 747 → 1142 / 1145 |
| Nightblade mirror | 2v2 | 9-6 (1 draw) → 5-11 | 42.3 → 33.7 | 36.4 / 33.0 → 30.9 / 30.8 | 635 / 619 → 853 / 902 |
| Gladiator mirror | 1v1 | 0-0 (16 draws) → 0-0 (16 draws) | 29.8 → 30.4 | 29.8 / 29.8 → 30.4 / 30.4 | 1245 / 1245 → 1219 / 1219 |
| Gladiator mirror | 2v2 | 8-6 (2 draws) → 8-6 (2 draws) | 34.3 → 34.8 | 30.8 / 30.8 → 31.1 / 31.0 | 1016 / 1008 → 1028 / 990 |

The Nightblade's bots were short of Twinfang Cut's 30 Energy in 69% of
their combat time in 1v1 against the Gladiator before (76% in 2v2), 15%
after (33%). 1v1 mirrors mostly end in mutual draws: both bots play the same list from
mirrored spawns, so they trade the same blows and fall on the same tick.

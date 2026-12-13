# Bot priority lists

How bots play a class's kit ([ADR 0126](decisions/0126-data-driven-bot-priorities.md)).
Each class's bots follow an ordered list of rules in
`assets/data/bots/<class>.toml`, read by `arena_headless::bots` and walked
by `arena_headless::policy::decide`, which both the headless runner and the
networked bots (`arena-bot`) use. Bot data is not combat data: it never
changes the rules or the combat data version, and the server never reads
it.

## How a bot decides

Every tick a standing bot outside the preparation phase:

1. If it has lost control, tries its list first (Break Free) before it
   moves; otherwise it goes on below.
2. Picks the enemy it chases: the nearest enemy player it may target (not
   untargetable, not hidden from it in stealth), else the nearest enemy
   summon. It walks toward it (a class with a weapon closes to melee reach,
   others keep to most of their attack's range) and faces it.
3. While casting it stands still, unless the cast may be walked (a channel
   such as Millwheel), when it keeps after its target.
4. Walks its class's list from the top and uses the **first rule that
   fires**. A timed cast that cannot be cast moving is cast standing.
5. With no rule firing, presses the attack input
   ([ADR 0125](decisions/0125-attack-input-per-class.md)): a weapon engages
   the target once, a caster casts its basic spell.

During the preparation phase ([ADR 0119](decisions/0119-preparation-phase.md))
it only buffs itself, as before. The rules still judge every action; bots do
not check line of sight.

## A rule fires when

- its ability is **usable** by the bot's own state: in the kit, off
  cooldown (a charge left), affordable, off the global cooldown unless it
  ignores it, not stopped by a control (`usable_while` counts), a school
  lockout or the bot's own timed move, and for a timed cast that must stand
  still, on the ground;
- a **target** from `on` is in the ability's range (its minimum included);
  for a ground ability the point is that enemy's feet; a self ability needs
  no range;
- the ability's **own cast conditions** in its class data hold (Decapitate's
  health window, for example);
- every condition in `when` holds; and
- its `chance_percent` roll succeeds (drawn only once all else holds; a
  failed roll passes to the next rule).

## File format

```toml
class = "gladiator"          # a class id; one file per class

[[rules]]
ability = "pommel_crack"     # an ability of the class's kit
on = "AnyEnemy"              # optional, see below
when = [{ type = "TargetCasting", at_least_ms = 467 }]
chance_percent = 100         # optional, 1 to 100
```

A class with no file plays the list of the first class it `includes` (the
`test` and `test_melee` fixtures play the PlagueDoctor's). Every class a seat
may play must have a list, its own or an included one; a class with
`playable = false` may not have one yet.

### `on`: whom it is used on

| Value | Candidates, in the order tried |
|---|---|
| `Target` | The enemy the bot chases. Default for abilities aimed at enemies and ground abilities. |
| `Self` | The bot. Default for self and friendly abilities. |
| `AnyEnemy` | Every enemy it may target, players and summons, in roster order (interrupts). |
| `OtherEnemy` | Enemy players other than its target, nearest first (peels, the healer). |
| `EnemyUnit` | Enemy summons and companions, nearest first. |

### Conditions

"Target" conditions read the rule's target: the candidate enemy, or for a
`Self` rule the enemy the bot chases (they fail without one).

| `type` | Fields | Holds when |
|---|---|---|
| `ResourceAtLeast` | `resource`, `amount` | The bot holds at least `amount` (1 to the resource's maximum; the class must have it). |
| `ResourceBelow` | `resource`, `amount` | It holds less. |
| `HealthBelow` | `percent` (1–100) | The bot's health is below `percent` of its pool. |
| `HealthAbove` | `percent` (0–99) | Above. |
| `TargetHealthBelow` | `percent` (1–100) | The target's health is below. |
| `TargetHealthAbove` | `percent` (0–99) | Above. |
| `TargetCasting` | `at_least_ms` (0–60000, default 0) | The target's cast or channel has run that long (a reaction time). |
| `TargetWithin` | `mm` or `range_of` | The target is within `mm`, or within the range of the ability `range_of` (exactly one). |
| `TargetBeyond` | `mm` or `range_of` | Farther. |
| `HasAura` / `LacksAura` | `ability` | The bot bears (no) aura of that ability, from anyone. |
| `TargetHasAura` / `TargetLacksAura` | `ability`, `own` (default `true`) | The target bears (no) aura of it; with `own`, only the bot's. |
| `TargetControlled` | `control` | The target is under `Stun`, `Incapacitate`, `Fear`, `Silence`, `Root` or `Disarm`. |
| `TargetLostControl` | | The target is stunned, incapacitated or feared. |
| `TargetFree` | | It is none of those. |
| `TargetShielded` | | The target bears an absorb shield. |
| `Snared` | | The bot is rooted or slowed. |
| `LostControlFor` | `at_least_ms` (1–60000) | The bot has been stunned, incapacitated or feared that long since it first saw it (diminishing returns do not shorten the wait). Break Free's rule. |
| `ChargesAtLeast` | `count` | The rule's ability holds at least `count` charges (1 to its charges). |
| `Ready` / `Cooling` | `ability` | That ability of the bot's kit is off / on cooldown. |
| `EnemiesWithin` | `within_mm`, `at_least` (1–3), `marked_with` (optional) | That many enemies stand within `within_mm` of the bot; with `marked_with`, only the rule's target and enemies bearing the bot's aura of one of those abilities count. |
| `EnemyUnitWithin` | `within_mm` | An enemy summon or companion stands within. |

Reaction times are milliseconds rounded to the nearest tick (667 ms is 20
ticks at 30 Hz, 467 ms is 14).

## Validation

At load (and in `cargo test`): unknown fields, condition types or `on`
values; an ability that does not exist or is outside the class's kit
(`ability`, `Ready`, `Cooling`); an unknown ability in an aura condition,
`range_of` or `marked_with`; an `on` that does not fit the ability's target
(an enemy for a self ability, or the reverse); percentages, chances,
amounts, distances, waits, enemy counts and charge counts out of bounds; a
resource the class lacks; both or neither of `mm` and `range_of`; more than
64 rules or 8 conditions a rule; an empty list; a second file for one class;
a list for a class nobody may play; and a playable class with no list.

## The proof

Phase 3 step c requires that a class's bots use its whole kit:
`arena_headless::bot_proof` plays the class (team 0) bot vs bot against
itself and the default class (2v2, 4 matches per opponent and seed, seeds 1
to 4), counting team 0's uses only. It fails if a match does not finish, or
naming any ability of its kit no run used, and reports the least used
ability. `cargo run -p arena-headless` runs it after the scripted scenarios
and prints the uses per run and in total; `cargo test` runs it too and
replays each seed to check it is deterministic. `--simulate` reports each
team's uses per ability (`ability_uses` in the JSON).

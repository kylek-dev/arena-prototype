# Bot priority lists

How bots play a class's kit ([ADR 0126](decisions/0126-data-driven-bot-priorities.md)).
Each class's bots follow an ordered list of rules in
`assets/data/bots/<class>.toml`, read by `arena_headless::bots` and walked
by `arena_headless::policy::decide`, which both the headless runner and the
networked bots (`arena-bot`) use. Bot data is not combat data: it never
changes the rules or the combat data version, and the server never reads
it.

## Which class a bot plays

A networked bot (`arena-bot`, queue bots and `/dev/match` bots) plays the
class `arena_bot::pick_class` picks from its seed among the classes the
data offers outside custom matches (`CombatData::is_offered`: playable, not
a test fixture and not `custom_only`), so it never plays the test kit,
which is kept for custom matches since slice 4.1 of the class kits plan
([ADR 0095](decisions/0095-classes-and-per-player-kits.md) amendment); the
door checks it as a queued player's (`ticket::offered_class`). Bots name no
build: from the queue they play the default one, and in `/dev/match` matches
they have no stat points ([ADR 0168](decisions/0168-stat-points.md)). The headless
runner (`arena-headless`) is a test harness, not a match players form: its
scenarios and batches still seat the rules' default class (`test`) unless
`--classes` names others, and its proofs name their opponents (the test
class among them where a proof needs it, below).

## How a bot decides

Every tick a standing bot outside the preparation phase:

1. If it has lost control, tries its list first (Break Free) before it
   moves; otherwise it goes on below.
2. Picks the enemy it chases: the nearest enemy player it may target (not
   untargetable, not hidden from it in stealth), else the nearest enemy
   summon. It walks toward it (a class with a weapon closes to melee reach,
   others keep to 80% of their own class's basic spell's range, from the
   data: Bile Needle's 30 m, Pulse's 6 m; before 2026-12-14 every caster
   used Pulse's) and faces it. With nobody
   in sight it walks to the middle of the map's floor (`Layout::centre`,
   which whoever drives the bot passes in its `Memory`), stopping within
   its list's `search_arrive_mm`, so enemies hidden in stealth are met;
   meanwhile it tries only its list.
3. While casting it stands still, unless the cast may be walked (a channel
   such as Millwheel), when it keeps after its target.
4. Walks its class's list from the top and uses the **first rule that
   fires**. A timed cast that cannot be cast moving is cast standing; a
   **hold** that fires stops the list and the bot presses nothing this
   tick, not even its attack input (it keeps moving).
5. With no rule firing, presses the attack input
   ([ADR 0125](decisions/0125-attack-input-per-class.md)): a weapon engages
   the target once, a caster casts its basic spell, standing still for it
   when the spell is timed and cannot be cast moving (Bile Needle, Pallid
   Bolt; before 2026-12-14 the bot kept orbiting and the cast was refused
   as moving). It never presses its basic spell at a target a pillar hides
   (`Memory::sight`, the map, set by whoever drives the bot): it walks
   toward the target turned 60° to one side (the side changing every 3 s)
   until it sees it again (a fighter with a weapon keeps closing in at full
   speed instead); before 2026-12-14 two casters behind a pillar
   stood and were refused every tick. It presses nothing while it has
   lost control (stunned, incapacitated or feared), nor a basic spell it
   could not use now (silenced, locked out, or for a timed one airborne or
   thrown); before 2026-12-14 a stunned PlagueDoctor was refused 47 Bile
   Needles a match against the Gladiator.

Which way it first strafes, turns past an obstacle or goes round a pillar is
its own toss at its first decision (`Memory::first_side`); then the clock
changes it. Before 2026-12-25 it followed the actor number, whose parity is
the team ([ADR 0203](decisions/0203-drowned-cathedral-layout.md)).

During the preparation phase ([ADR 0119](decisions/0119-preparation-phase.md))
it only buffs itself, as before. The rules still judge every action.

## A rule fires when

- its ability is **usable** by the bot's own state: in the kit, off
  cooldown (a charge left), affordable (a health cost only while the bot
  keeps some health after paying it), off the global cooldown unless it
  ignores it, not stopped by a control (`usable_while` counts), a school
  lockout or the bot's own timed move, and for a timed cast that must stand
  still, on the ground and not thrown (a knockback or pull counts as
  moving);
- a **target** from `on` is in the ability's range (its minimum included),
  measured as the server does (ADR 0111): an `Always` relay's from the
  companion, which must stand in control (a relayed self ability such as
  Bristling Howl or Trade Ground too, with the companion in its range), a
  `Fallback` one's from the bot or else the companion within the relay's
  range; and in sight: with the map in its memory (`Memory::sight`) a rule passes
  by a unit a pillar hides from the spell (an ability aimed at the bond
  partner, Threadwalk, has the partner alone as its target, `on = "Ally"`), as the server decides it
  (`arena_sim::arena::sees_for`: a relayed spell sees from the companion
  it goes through, an area around one of the bot's summons such as
  Carrion Bloom is the summon's to reach), since the server would refuse it (before
  2026-12-14 a PlagueDoctor stood for a Caustic Rupture behind a pillar,
  refused up to 14 times a match, and Slumber Phial 5.5); for a ground
  ability the point is that enemy's feet; a self ability needs no range;
- the ability's **own cast conditions** in its class data hold (Decapitate's
  health window, for example);
- every condition in `when` holds; and
- its `chance_percent` roll succeeds (drawn only once all else holds; a
  failed roll passes to the next rule).

A spender's least spend (`spend_all`'s `min`, Hiltfall's 40 Dread) counts
as part of being affordable. A **hold** (`hold = true`, no `ability`)
fires when every condition in `when` holds; its "target" conditions read
the enemy the bot chases. It is for an immunity a hostile action ends
(Become the Dark) or a stealth kept for an ambush.

## File format

```toml
class = "gladiator"          # a class id; one file per class
search_arrive_mm = 500       # with nobody in sight, stop this near the centre

[[rules]]
ability = "pommel_crack"     # an ability of the class's kit
on = "AnyEnemy"              # optional, see below
when = [{ type = "TargetCasting", at_least_ms = 467 }]
chance_percent = 100         # optional, 1 to 100
close_in = false             # optional: close in for this rule (below)

[[rules]]
hold = true                  # instead of `ability`; takes no `on` or chance
when = [{ type = "HasAura", ability = "become_the_dark" }]
```

**`close_in = true`** (opt-in, a rule aimed at its `Target` only): while
the rule's ability is usable and its own cast conditions and `when` hold,
and only the target being beyond the ability's range keeps it from firing,
the bot closes to 80% of that range instead of its usual distance, and a
basic spell it must cast standing waits meanwhile (so it walks). The first
such rule in the list sets the distance; the check draws nothing. For the
Bloodbinder's Heartseize (20 m) against a caster it keeps 24 m from; the
Riftcaller's shorter spells (Pocket Fold) could use it later.

A class with no file plays the list of the first class it `includes` (the
`test_melee` fixture plays the `test` class's, `assets/data/bots/test.toml`,
which holds the shared arena kit's list the PlagueDoctor played until it got
its own kit). Every class a seat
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
| `Ally` | Allied players other than the bot, the most hurt (lowest share of its pool) first, then the nearest. For abilities aimed at friends (Shade Pact) or the ground (at the ally's feet). |

`Self` also fits a ground ability: it lands at the bot's feet.

### Conditions

"Target" conditions read the rule's target: the candidate enemy (or ally,
for `Ally`), or for a `Self` rule or a hold the enemy the bot chases (they
fail without one).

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
| `TargetSnared` | | The target is rooted or slowed (Chainsweep's larger Zeal). |
| `Afflicted` | | The bot bears an effect the rule's own cleanse takes, by that ability's types and categories (Burn Clean's damage over time) or, for a cleanse of several parts, by any of them (Purging Salts' Poison and Nature damage over time or its one root or slow); the rule's ability must cleanse. |
| `TargetAfflicted` | | The target (an ally, for an `Ally` rule) bears such an effect. |
| `Snared` | | The bot is rooted or slowed. |
| `LostControlFor` | `at_least_ms` (1–60000) | The bot has been stunned, incapacitated or feared that long since it first saw it (diminishing returns do not shorten the wait). Break Free's rule. |
| `ChargesAtLeast` | `count` | The rule's ability holds at least `count` charges (1 to its charges). |
| `Ready` / `Cooling` | `ability` | That ability of the bot's kit is off / on cooldown. |
| `EnemiesWithin` | `within_mm` or `range_of`, `at_least` (1–3), `marked_with` (optional) | That many enemies stand within `within_mm` of the bot, or within the reach of the ability `range_of` (its range, or for a `Self` area its radius or length: Broadside's cone, Millwheel's circle; a `Self` area an `Always` relay's companion carries, Bristling Howl's, counts around the companion within its radius); with `marked_with`, only the rule's target and enemies bearing the bot's aura of one of those abilities count. |
| `EnemyUnitWithin` | `within_mm` | An enemy summon or companion stands within. |
| `SummonsAtLeast` | `unit`, `count` (1 to the unit's cap with every raise) | The bot has at least that many living summons of `unit`, a unit of its own class's `[[units]]` ("at least two Ghouls"). |
| `TargetPurgeable` | | The target bears a buff the rule's own purge takes, by that ability's types and tiers (Rend the Ward's shield or Magic buff); the rule's ability must purge. |
| `TargetRenewable` | | The target bears the bot's own aura of the rule's ability, in the last moments in which casting it again renews it (the ability's `renew`: Soulwither's last 3 seconds); the rule's ability must have a `renew`. |
| `TargetNotImmune` | | None of what the rule's ability does to its target is refused by the target's immunities, read from that ability's data: its damage (all damage, or one of its categories), the debuffs it leaves (crowd control, roots and slows, every harmful effect) and its knockbacks, pulls and teleports. Keeps a slow-keeping rule (`TargetLacksAura` of its own slow) from firing into an immunity to slows every global cooldown. The rule's ability must deal damage, leave a debuff or move its target. |
| `SummonNearTarget` | `unit`, `within_mm` | One of the bot's living `unit`s stands within that distance of the rule's target, centre to centre (a Ghoul beside the target). |
| `AnchorsAtLeast` / `AnchorsBelow` | `anchor`, `count` (1 to the anchor's cap with every raise) | The bot holds at least / fewer than that many idle anchors of `anchor`, a kind of its own class's `[[anchors]]` (the Riftcaller's Tears); a flaring one (Seam Collapse's) is spent and does not count. |
| `EnemyNearAnchor` | `anchor`, `within_mm`, `at_least` (1–3, default 1) | That many enemies stand within that distance of one of the bot's idle anchors, any of them (Seam Collapse's pull). |
| `AnchorNearTarget` | `anchor`, `within_mm` | One of the bot's idle anchors stands within that distance of the rule's target (Misplace's Tear within 20 m of it). |
| `HasBond` / `LacksBond` | | A living ally does (not) bear the bot's own bond (its `one_per_caster` link: the Bloodbinder's Kinbond). Threadwalk's and Kinbond's rules. |
| `PartnerBeyond` | `mm` | The bot's bond partner stands farther than `mm` (fails without one). |
| `CompanionOrder` / `CompanionOrderNot` | `order` (`Heel`, `Guard` or `Harry`) | The bot's companion stands under (not under) that order (ADR 0111): `Heel` none, `Guard` of the rule's target, `Harry` (attack) of the rule's target. With no companion standing neither holds. Only for a class with a companion. |
| `NoFreeEnemyWithin` | `within_mm` | No enemy player free to act (not stunned, incapacitated or feared) stands within that distance of the bot: a timed cast there is not cut short by a melee's interrupt. |
| `InCombat` / `OutOfCombat` | | The bot is (not) in combat (ADR 0112, ADR 0191): Draw the Veil costs no cooldown out of combat. |
| `OnBeat` | | The rule's ability, used now, would complete on the bot's beat (ADR 0108): it is on the global cooldown with a school, and a beat of another school runs with more left than its cast takes (the Tidesinger's Call and Response: Saltlash after Lilting Rill, Lilting Rill after a Tide spell). The rule's ability must keep the beat, in a class with one. |
| `TargetDrAllows` | `at_least_percent` (1–100) | Each crowd control the rule's ability leaves would land on the target at that share of its full duration or more under the target's diminishing returns (ADR 0098): not into an immunity, nor (at 100) a shortened one. The rule's ability must leave a control. |

Reaction times are milliseconds rounded to the nearest tick (667 ms is 20
ticks at 30 Hz, 467 ms is 14).

## Validation

At load (and in `cargo test`): unknown fields, condition types or `on`
values; a rule with both or neither of `ability` and `hold = true`, or a
hold with `on` or `chance_percent`; an ability that does not exist or is outside the class's kit
(`ability`, `Ready`, `Cooling`); an unknown ability in an aura condition,
`range_of` or `marked_with`; an `on` that does not fit the ability's target
(an enemy for a self ability, or the reverse); percentages, chances,
amounts, distances, waits, enemy counts, charge counts, summon counts and
anchor counts out of bounds; a companion order for a class without a
companion; `TargetNotImmune` on an ability that neither damages, leaves
a debuff nor moves its target; a resource the class lacks; a unit or anchor unknown or not of the
class; both or neither of `mm` and `range_of`; a
missing `search_arrive_mm` or one outside 1 to 65,535; more than
64 rules or 8 conditions a rule; an empty list; a second file for one class;
a list for a class nobody may play; and a playable class with no list.

## The proof

Phase 3 step c requires that a class's bots use its whole kit:
`arena_headless::bot_proof` plays the class (team 0) bot vs bot against
its opponents (`PROOFS`): for the Gladiator and the Nightblade itself, the
classes proved before it and the default class; from the Sunwarden on one
fixed opponent (the user's decision 2026-12-13: no sweep against every
class, balance across classes is Phase 4.2's; the Riftcaller adds the
default class, below), 1v1
and 2v2, 4 matches per opponent, team size and seed, seeds 1 to 4 and 50,
counting team 0's uses only. Each format counts on its own: its runs must
use every ability of the kit that can apply there (an ability only for a
teammate, aimed at `FriendlyNotSelf` such as Shade Pact, or paid in health
with an area that reaches allies alone, such as Crimson Font and Communion
of Blood, which Lifeprice keeps from helping a lone caster, in 2v2 alone; a
passive's hidden ability, never cast, in neither). It
fails if a match does not finish, or naming any ability and format no run
used, and reports the least used ability per format. `cargo run -p
arena-headless` runs it after the scripted scenarios and prints the uses,
wins and mean match length per run (wins for balance, never judged) and
the uses per format; `cargo test` runs it too and replays
each seed to check it is deterministic. `--simulate` reports each team's
uses per ability (`ability_uses` in the JSON).

The balance batch (`cargo run -p arena-headless -- balance`,
[BALANCE.md](BALANCE.md)) plays the same matches for any class pairs and
reports, per side, wins, time to kill, damage, healing, mitigation, control,
the Veil and starvation: what to read before retuning a class or its list.

## The Nightblade

`assets/data/bots/nightblade.toml`, from its gameplay loop and guide:
Break Free; Severed Word on any cast past 467 ms (from the Veil too);
Become the Dark below 30% in combat, Feast of Fear below 50%, a reset
below 40% (Shroud the Eyes on a free target with the Veil ready, outside
Become the Dark, then the Veil below 60% while it holds), Draw the Veil
inside Become the Dark (no damage breaks it there), Crossed Blades below
70% with an enemy within 5 m, Moonrun out of snares; Shade Pact on an ally
below 50% while the Nightblade is above 50%, Pall of Night at an ally below
40% within 5 m, or at its own feet below 40%; then a hold while Become the
Dark lasts (every rule above it still fires, Severed Word included). Out
of combat it draws the Veil; from the Veil, Shroud the
Eyes on the other enemy in reach, Shadeslip behind a target out of the blades' reach,
then the ambush (Dusk Verdict in its window, else Twinfang Cut), holding
the Veil otherwise. Moonless Hour and Umbral Double as soon as the target
is in Twinfang Cut's reach, never held for a stun the enemy will break;
Dusk Verdict in its window, holding to pool 40 Energy for it while it is
ready; Dread spent from 50 (the user's balance decision, 2026-12-13; was
70, and 90 into a control): Hiltfall on a free target; Hollow Rend while
Hiltfall cools and the target lacks its wound and is above 30%; Quiet
Severance while Hiltfall cools, or into a control. Nightburst below 50% with an enemy
within 5 m, or with two enemies near and under 70 Dread; Shroud the Eyes
and Pinned Shadows on a second enemy closing in below 60%; Pinned Shadows on a target
out of the blades' reach; Shadeslip onto a target beyond 8 m, Moonrun beyond 10 m with
Shadeslip spent; Gloomscar with 50 Energy on a target without it; Twilight
Reel under 70 Dread; Crescent Toss out of reach; Twinfang Cut as the
builder, and on an enemy summon in reach.

## The Sunwarden

`assets/data/bots/sunwarden.toml`, from its gameplay loop and guide; its
proof opponent is the Nightblade (a melee diver with casts to stop and a
cleansable wound). Break Free; Chainbite on any cast past 467 ms. Slagskin
below 60% in combat, or below 85% while the target bears its burst
(Moonless Hour, Roar of the Stands or Molten Vigil) within 8 m; Tempered
Hide below 85% in combat with an enemy within 8 m and no Slagskin; Kiln
Flash with two enemies within 6 m, or one below 70%, or one below 85% with
Slagskin spent; Ember Mend below 50%, below 85% behind its own Kiln Flash,
or on an ally below 50%. Rescue Chain on an ally below 60% beyond 5 m, or a
controlled one below 80% beyond 4 m; Hearthring at an ally below 60%, or at
its own feet below 80% in combat; Burn Clean on itself or an ally bearing
what Burn Clean takes; Chainvault to an ally below 50% beyond 8 m;
Shackle Wrap on a target in hammer reach while below 80% in combat; Kindled
Stride when snared with the target out of hammer reach; Chain Haul a
target out of hammer reach while Chainvault cools; then a hold while its Kiln Flash
holds the target (any damage breaks it). Chainvault onto a
target out of hammer reach; Chain Haul one beyond hammer reach once
the vault cools, or one just out of reach while Chainsweep is ready (the
root sets up its larger Zeal); Hobbling Chain on an unslowed target while Chainsweep is ready, or out of reach; Scour
from range with 20 Zeal. Sundown in its window; Molten Vigil once the target
is below 70% within reach, Anvilfall inside it on a free target, on a cast
while Chainbite cools, or with 35 Zeal while the Vigil cools; Crucible Blow
into a control, in the Vigil, or below 40 Zeal; Scour on any shielded enemy;
Slagburn on a target without it; Searbrand in the Vigil or from 95 Zeal
(White Heat holds after the spend); Scour from 55; Chainsweep on a snared
target, then whenever ready; Hobbling Chain out of reach; Anvil Blow as the
builder. Melee reach became 5 m (the user's decision 2026-12-14): the rules that
meant "in melee" with a fixed 3 or 4 m now read the hammer's reach.

## The Necromancer

`assets/data/bots/necromancer.toml`, from its gameplay loop and guide; its
proof opponent is the Sunwarden (melee to peel, slow and fear, Ember Mend
to interrupt, Hobbling Chain's slow to march out of, and Magic shields and
buffs for Rend the Ward; the Gladiator has nothing it may purge).
Sealed Phylactery below 25% in combat (usable while stunned, so before
Break Free), then a hold while sealed; Break Free; Hush of the Grave on any
cast past 467 ms. The army first: Gravetide once Soulwither is on the
target in combat; Unleash the Starved with two Ghouls or more; Clutching
Dead on a free target with a Ghoul within 5 m of it (the longer stun);
Reaper's Crescent with an enemy in its cone and two Souls; Requiem Spike
into a control; Carrion Bloom with a Ghoul within 4 m of the target and
another left. Defence: Ossuary Mantle below 60% in combat with two Ghouls
to eat, or below 40% with none; Grave Wardens on an ally below 50%; Choir
of the Unburied below 70% with an enemy in its wail on a free target, or
with two enemies in it; Ashen Flight below 60% with an enemy within 5 m
and the wail spent; Stitch the Vessel below 55% on a free target or below
35%; Funeral March when snared. Rend the Ward on a target bearing a buff
it takes;
Requiem Spike on its own Soulwither once the Crescent cools; Dread
Visitation on the other enemy while it is free without Soulwither (from 30
Suffering), or on a melee target within 5 m below 65% with the wail
spent; Gravemire on a free target within 12 m; Rend the Ward on any
other enemy bearing one; Soulwither on the target, then the other enemy; Hollow
Brand on a target without it; Weight of Years on a free target within 15 m
without it; Requiem Spike from 70 Suffering; Pallid Bolt as the builder.

## The PlagueDoctor

`assets/data/bots/plaguedoctor.toml`, from its gameplay loop and guide; its
proof opponent is the Necromancer (a caster with casts to needle, Ghouls
that close to melee for Resin Bloom, Choke Spores and Censer Vault, curses
and roots for Purging Salts and Quicksilver Tonic, Magic buffs and shields
for Lye Wash, and summons that carry strains). Mithridate below 35% in
combat; Break Free; Throat Needle on any cast past 467 ms, Choke Spores on
one while the needle cools, or with two enemies in its cone. Defence: Waxed
Coat below 70% in combat; Purging Salts on itself, then an ally, when
afflicted; Quicksilver Tonic when snared with an enemy within 8 m, or with
the salts spent or under 25 Mana; Resin Bloom
with an enemy in its ring; Censer Vault with an enemy within 5 m once the
bloom cools; Quarantine Shroud on an ally below 75% in combat; Slumber
Phial on a free target not immune to it below 60% with Theriac ready, then Theriac below 55%
or below 60% behind its own sleeping target, and a hold while its own
Slumber Phial holds the target. Burst: Mercy Dose
(its own gate: below 30%); Plague Bell with both strains on the target and
40 Toxicity; Slumber Phial on the other enemy in the bell (not immune); Rigor Dart on a
free target with Caustic Rupture ready and its Toxicity, or in the bell;
Caustic Rupture into a control, in the bell or on both its strains (its
own 40 Toxicity, before 2026-12-14 60 on Sallow Fever: it fired 0.7 times
a match), each above 30% (Mercy Dose's), or from 85; Fume Flask on a
rooted target, or from 65 Toxicity while the bell cools; Lye Wash on any
enemy bearing a buff it takes; Toxic Dart and Wasting Ague on the target,
then the other enemy, only where the strain is missing (a recast restarts
it) and not refused by an immunity, with Mana kept for the rest; Numbroot Dart on a summon
or the target within 10 m with Mana to spare, never into an immunity to
slows (`TargetNotImmune`: before 2026-12-14 4.6 of its 5.1 darts a match
went into the Gladiator's, taking the global cooldowns Bile Needle
needed); Bile Needle as the builder.

## The Riftcaller

`assets/data/bots/riftcaller.toml`, from its gameplay loop and guide; its
proof opponents are the Sunwarden (a melee that closes in, to throw back
onto a Tear, peel and slow; stuns to break, Ember Mend to interrupt and
Magic shields for Pare Away) and the default class. The default class is
there for Fold Shut, an execute below 30% health: no Riftcaller bot run
against the Sunwarden alone brings one that low, before or after the
caster policy above (tried again 2026-12-14), so the execute never fires
against it.
Interstice below 25% in combat, then a hold while inside it; Break Free;
Unthread on any cast past 467 ms, Soundless Rift on one while Unthread
cools. Defence: Warp Mantle below 60% in combat; Misplace a target within
6 m onto a Tear within 20 m of it; Repulse Seam with an enemy within 5 m;
Pocket Fold a free target within 6 m once Repulse Seam cools, then
Soundless Rift it (its spells) once the fold cools; Stepthrough below 70%
with an enemy within 5 m and Repulse Seam spent; Frictionless when
snared (not by its own Interstice); Reknit below 55%; Crossing Seam on an
ally below 50%; Bent Haven at a hurt ally's feet or its own; Elsewhere
the target below 40% with Reknit, Pocket Fold and Stepthrough spent, then
a hold while it is gone. Burst and spenders: Seamrend in combat with a
Tear out and 40 Flux on a controlled target, or one 12 m off or more;
Sundering Lance inside it into a control or beyond 8 m, with 40 Flux;
Fold Shut below its threshold; Seam Collapse once an enemy stands within
4.5 m of a Tear; Elsewhere the other enemy inside Seamrend while it is
free and beyond 8 m; Pare Away a free target bearing a buff it takes,
from 55 Flux; Ashfall Breach on a snared or controlled target; Sundering
Lance into a control with 40 Flux, else Rift Bolt into it. Then Score the
Air at the target's feet 12 to 28 m off with fewer than two Tears out;
Stretched Mile a free target within 15 m without it; Sundering Lance
from 60 Flux beyond 8 m; Score the Air with no Tear out; and Rift Bolt,
the attack input, as the filler. Its 2 s and 1.5 s casts wait out a free
melee's interrupt reach (Chainbite's 8 m): measured 2026-12-14, Lances
started on a free melee completed 4 times in 21 (Chainbite, Severed Word
and stuns took the rest), and Rift Bolt rules beyond 20 m and 12 m above
every burst rule had cast nothing else at the policy's 24 m.

## The Wildkeeper

`assets/data/bots/wildkeeper.toml`, from its gameplay loop and guide; its
proof opponent is the Necromancer alone (decided 2026-12-14, proposed): a
caster with casts to bark at, Ghouls that close in to throw back and howl
at, Magic shields and buffs for Gnaw Away, roots and slows to draw out,
and stuns and fears to break. Every ability fires against it in 1v1 and
2v2 (Stand Over on the keeper itself in 1v1). A hold while sunk in the
roots comes first (a per-ability breakdown found Stand Over pressed into
the sink's refusal 119 times in 32 1v1 matches); Stand Over itself below
its own 30% in combat; Sink to the Roots below 25%;
Mossguard below 50% (usable while stunned); Break Free; Sharp Bark on any
enemy cast past 467 ms within 20 m of the hound, Bowl Over one while the
bark cools. Saves and orders: Stand Over an ally below 30%; Send the
Hound to Heel when pressed (below 50% with an enemy within 8 m), to Guard
an ally below 70% while the keeper is above 50%, else to Harry the target
from heel above 70% in combat. Defence: Pack Oath below 55%; Lichen
Mantle on an ally, then itself, below 70%; Draw Out the Venom on itself,
then an ally, bearing what it takes; Heaving Roots with an enemy within
5 m; Bristling Howl with two enemies by the hound, or one below 60%; Trade
Ground below 60% with an enemy within 5 m and the roots spent; Loping
Stride when snared; Sap Draught below 70%; Sheltering Canopy over an ally
below 50%, or itself, with no free enemy within 8 m. Heals: Heartwood
Mend on an ally, then itself, below 60%, with no free enemy within 10 m
(after a control or from distance); Seedbloom on whoever is below 90%
without it. Pressure: Gnaw Away on any enemy bearing a buff it takes;
Bowl Over a free target below 50%; Drowsing Pollen the other enemy while
it is free with no free enemy within 10 m and 40 essence, or the target
below 65%, then a hold while its own pollen holds the target; Gnawing
Brambles on the target without it from 40 essence, and one time in four
on an enemy summon or companion (a Ghoul, an enemy hound); Briarcut, the
attack input, as the filler.

## The Bloodbinder

`assets/data/bots/bloodbinder.toml`, from its gameplay loop and guide; its
proof opponent is the Necromancer (Ghouls to peel, casts to Curdle, a slow
to clear and pressure on the partner for the saves). Every health-cost rule
is gated on its own health (`HealthAbove`), so it never pays itself into
kill range, and none spends health with nobody to heal: Communion of Blood
wants a bond, Crimson Font a hurt ally (in 1v1 neither fires; the proof
asks for them in 2v2 only). Blood Tithe (`ichor_carapace`) below 35% in combat; Break
Free; Curdle any cast past 467 ms while above 20%, Heartseize one Curdle
missed; Heartseize a Ghoul within 6 m below 75%. The saves on their shared
cooldown: Exchanged Hearts on an ally below 30% from 65% of its own, or
for itself below 25% beside an ally above 70%; else Opened Artery on an
ally below 30% from 40%. Coagulant Skin below 65%, Reclaim the Spilled
below 70%; Vertigo Bloom with an enemy in reach below 80%, or two;
Quickened Pulse when snared, or with an enemy within 5 m below 70%;
Threadwalk to a partner beyond 10 m away from melee while hurt, or beyond
28 m. Healing: Kinbond the partner while it has no bond; Communion of
Blood below 70% in combat; Clotting Ward, Red Wellspring (on an ally below
55% or itself), Shoulder the Wound on an afflicted ally, Crimson Font and
Vital Offering on a hurt ally. Pressure: Heartseize a free target below
50%, closing in for it (`close_in`); Bloodless Swoon the other enemy (2v2)
or, below 65% with 55 Blood, the target, then a hold while it swoons, it
has the 40 Blood for Red Wellspring and is below 65% (the swoon buys that
heal; after it Vein Hook resumes); Congealing Pool and Leaden Veins on a
target or Ghoul closing in; Bursting Vessels from 60 Blood while healthy
or on a target below 50%; Thinned Blood kept on the target while above
65% (hurt, it lets the bleeds fall off so the Swoon can buy a self-heal);
and Vein Hook, the attack input, as the filler. An incapacitate never goes
on a target carrying its own bleeds (Bursting Vessels, Thinned Blood),
which would break it: the Swoon and Vertigo Bloom rules check both, and
the bleeds wait while its Swoon holds. The proof uses every ability that
applies in 1v1 and 2v2 with no scripted exemption.

## The Tidesinger

`assets/data/bots/tidesinger.toml`, from its gameplay loop and guide; its
proof opponent is the Necromancer (casts to drown, Ghouls to push off,
curses, slows and damage over time to rinse, and pressure on the partner
for the heals and Drawn Ashore). Sink Beneath below 30% in combat, then a
hold while beneath (it cannot cast); Break Free; Drowned Note any cast past
467 ms, Saltmouth one while it cools. Its own defence: Nacre Mantle below
60% in combat, Freshet below 50%, Flowing Stride when snared, Spindrift
Ring with an enemy within its 8 m, Sunken Bell a free melee while the ring
cools (and its stun would last half its time), Wavecrest Glide away below 65% with a melee on it, Hollow of the
Wave below 45% with an enemy within 10 m, Clearwater Rinse when afflicted.
An ally: Drawn Ashore (its own gate, below 30%), Hollow of the Wave below
45%, Breakwater Veil below 80% in combat, Clearwater Rinse and then
Clearing Refrain when afflicted. The timed casts go only into a control or
from distance, where a melee cannot interrupt them: Shoalsleep Air the
other enemy (2v2) from 8 m off while it would land whole
(`TargetDrAllows` 100), or the target from 8 m off below 70%, or after
Sunken Bell, while it would last half its time (50); Floodtide Canticle below 65% with the target held or 12
m off; Brimwater, then Mounting Swell, on itself below 70–75% the same
way, or on an ally below 65–70% while itself above 40%; Lilting Rill on a
hurt ally without it. Its own sleep is never woken: while the target
sleeps in its Shoalsleep Air it sings Lilting Rill on itself and then
holds (the heals above still fire). Its control includes its own
sleep, the safest moment for Brimwater and Mounting Swell. Pressure:
Rolling Breaker into a control or from 10 m off; Dragging Eddy under a
free target within 15 m. Saltmouth only on a cast (a melee has none to
silence). The beat:
Saltlash `OnBeat` (after a Song spell), Lilting Rill on itself `OnBeat`
(after a Tide spell) or without its own, and Saltlash, the attack input,
as the filler. Breakwater Veil and Drawn Ashore (`FriendlyNotSelf`) are
proved in 2v2 alone; the proof uses every other ability in 1v1 and 2v2
with no scripted exemption.

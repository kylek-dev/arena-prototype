# ADR 0126: Data-driven bot priorities

Date: 2026-12-13. **Status: proposed (implemented on `auto/gladiator-bots`, Phase 3 step c of [the class kits plan](../../planning/CLASS-KITS-PLAN.md) for the Gladiator); every threshold in the bot files is proposed, for the user to tune.** Builds on [ADR 0091](0091-class-kits-and-tunable-combat-data.md) (tunable data), [ADR 0095](0095-classes-and-per-player-kits.md) (per-player kits), [ADR 0104](0104-immunity-break-free-and-parry.md) (Break Free), [ADR 0110](0110-summons-and-pet-ai.md) and [ADR 0111](0111-companion-relays-and-mirror.md) (summons and companions), [ADR 0119](0119-preparation-phase.md) (preparation) and [ADR 0125](0125-attack-input-per-class.md) (the attack input).

## Context

Bots played the shared four-spell kit from code (`arena_headless::policy`): Break Free after `BREAK_FREE_REACTION_TICKS`, Quell after `QUELL_REACTION_TICKS`, a random Rift Bolt, then the attack input. Phase 3 step c asks for a priority list per class, in data, so bots use each kit sensibly (builders, spenders, interrupts, defensives at low health, Break Free on long control, enemy summons and companions when sensible), and a bot-vs-bot run per class that uses every active ability. A class then turns playable. Nine kits of about twenty abilities each cannot each get a hand-written policy, and every number belongs in data.

## Decision

### Data

- One file per class, `assets/data/bots/<class>.toml` (`class` and an ordered `[[rules]]` list), embedded in `arena-headless` and validated on first use against the embedded combat data. A rule names an `ability` of the class's kit, `on` (whom: `Target`, `Self`, `AnyEnemy`, `OtherEnemy`, `EnemyUnit`), `when` (conditions, all must hold) and an optional `chance_percent`. The vocabulary of conditions is engine-neutral and shared by every class: resources, own and target health, the target's cast time (interrupts), distance in millimetres or an ability's range, auras on the bot or the target, controls on the target, shields, being snared, time under lost control (Break Free), charges, other abilities ready or cooling, enemies within a radius (optionally marked by the bot's auras) and enemy summons near. Full reference: [BOTS.md](../BOTS.md).
- A rule fires only when its ability is usable by the bot's own state (kit, cooldown and charges, cost, GCD, controls with `usable_while`, lockouts, its own timed move, standing for a timed cast), a target is in the ability's range, and the ability's own cast conditions in the class data hold (Decapitate's window needs no repetition in bot data). The first rule that fires wins; with none the bot presses the attack input.
- A class without a file plays the first included class's list (`test` and `test_melee` play the PlagueDoctor's). Every playable class must have a list; a class with `playable = false` may not.
- Reaction times are milliseconds rounded to the nearest tick (bots, unlike rules, need no whole ticks). The constants `BREAK_FREE_REACTION_TICKS` (20) and `QUELL_REACTION_TICKS` (14) are gone: 667 ms and 467 ms in the PlagueDoctor and Gladiator lists.
- Bot data is not combat data: it does not enter the combat data version, the wire or the server.

### Behaviour kept

- The PlagueDoctor list is the old policy: Break Free after 667 ms of lost control, Quell any enemy whose cast has run 467 ms, Rift Bolt at 6% a tick beyond Pulse's range and 4% within (the same draws from the bot's generator), then the attack input. Movement, targeting, preparation buffs and standing still while casting are unchanged; a bot that has lost control tries its list before it computes any movement, so Break Free draws nothing, as before. New: a rule's ability is skipped when a control or a timed move would refuse it, instead of being sent and refused; a cast the caster may walk (a channel such as Millwheel) keeps after its target.
- Networked bots (`arena-bot`) now pass every fighter of the snapshot to the policy, summons included, so `EnemyUnit` rules work online; targeting still prefers players.

### Gladiator

`assets/data/bots/gladiator.toml`, from its gameplay loop and guide: Break Free; Pommel Crack on any cast past 467 ms, Fistful of Sand when it is cooling; Champion's Guard, Victor's Draught, Grit, Broadside and a defensive blind at health thresholds; Unchained out of snares, Headlong and Vaulting Strike when the target is out of Sweeping Cut's reach, Unchained as a sprint when both are spent; Decapitate whenever its window is open; Crowd-Pleaser into a stun; Champion's Challenge on another enemy (peel); Roar of the Stands with Skull Ringer ready and 60 Momentum banked; Skull Ringer at 60; Millwheel with a second marked enemy in reach; Guardbreaker on a shield; Serrated Draw and Heel Cutter kept up at 30 Momentum; Crowd-Pleaser as the core spender; Millwheel and Guardbreaker with 70 to spare; Champion's Challenge on the target below 40 for the Momentum it gives; Sweeping Cut as the builder, and on an enemy summon in reach when the target is not.

### Proof and playability

- `arena_headless::bot_proof` plays a class bot vs bot (2v2, 4 matches per opponent and seed, seeds 1 to 4) against itself and against the default class, counting team 0's uses only, and fails if a match does not finish or naming any ability of its kit that no run used; it reports the least used ability. Each seed is deterministic (the test replays it). It runs in `cargo test` and at the end of `cargo run -p arena-headless`, which prints the uses per run and in total. `--simulate` reports `ability_uses` (per team, ability, accepted casts; telemetry schema 2).
- The Gladiator passes and is **playable** (`playable` no longer false): the shared Break Free closes its kit, the class picker offers it, the door seats it and bots pick it from their seed. Its guide stays unchecked until step f.

## Consequences

- Each later class needs only a bot file and passes the same proof before it turns playable; new conditions join the shared vocabulary in `arena_headless::bots`, never a class's code.
- Bots and the proof share one engine, so tuning a list can break the proof, which says which ability went unused.
- Retuning a bot changes no rules and no data version; replays and the server are untouched.
- Found on the way: online bot matches with Gladiators exposed an underflow in the snapshot delta's expectation of a timed move ending between two snapshots (`arena-protocol` `expected_motion` and `expected_anchors` computed the shortened move before testing it); fixed by computing it only when it survives.

## Amendment: the Nightblade (2026-12-13, proposed)

Phase 3 step c for the Nightblade (`auto/nightblade-bots`), every threshold proposed for the user to tune:

- **Holds.** A rule may be `hold = true` instead of an `ability`: when its conditions hold, no later rule fires and the bot presses nothing that tick, not even its attack input (it keeps moving). Become the Dark ends on a hostile ability and the Veil on a hostile one that breaks it, so without a hold the next builder in the list would throw both away.
- **`on = "Ally"`** tries allied players other than the bot, the most hurt first (Shade Pact, Pall of Night at the ally's feet); **`on = "Self"`** now fits a ground ability, at the bot's feet.
- **`InCombat` / `OutOfCombat`** read the bot's own combat timer (`Tempo`, on the wire already): Draw the Veil has no cooldown out of combat and 120 s in it.
- **A spender's least spend** (`spend_all`'s `min`) counts in "usable", as a cost does.
- **Nobody in sight:** a bot that sees no enemy (all hidden in stealth or untargetable) walks to the middle of the map's floor (`Layout::centre`, passed in the bot's `Memory` by the headless runner and `arena-bot`; without one it stands as before) and stops within its list's `search_arrive_mm` (a required top-level field of every bot file, 1 to 65,535; 500 in each, inside the Veil's 2.5 m detection radius), so two veiled teams meet instead of waiting out the round apart (the Nightblade mirror drew every match on time before).
- **The proof** plays 1v1 and 2v2 (`PROOF_TEAM_SIZES`), each class against itself, the classes proved before it and the default class (`PROOFS`). Each format counts on its own: every ability that can apply there must be used (an ability aimed only at a teammate other than the caster, `FriendlyNotSelf`, in 2v2 alone). It prints wins and mean match length per run, for balance, never judged.
- The Nightblade's list (`assets/data/bots/nightblade.toml`, summarized in [BOTS.md](../BOTS.md)) passes the proof and the Nightblade is **playable**.

## Amendment: the Sunwarden (2026-12-13, proposed)

Phase 3 step c for the Sunwarden (`auto/sunwarden-core`), every threshold proposed for the user to tune:

- **Three new conditions** join the shared vocabulary: `TargetSnared` (the target is rooted or slowed: Chainsweep's larger Zeal), `Afflicted` and `TargetAfflicted` (the bot, or its rule's target, bears an effect the rule's own cleanse takes, read from that ability's types and categories; a rule whose ability does not cleanse is refused; Burn Clean).
- **Passive abilities are never cast**: a passive's hidden ability (`passive = true`, the Sunwarden's Sun Tithe procs and White Heat aura) is in the class kit but the proof counts only the abilities a player presses.
- **One fixed opponent from the Sunwarden on** (the user's decision 2026-12-13: no sweep against every class; balance across classes is Phase 4.2's): `PROOFS` gives the Sunwarden only the Nightblade, a melee diver with casts to stop and a cleansable wound, so every answer in its kit has something to answer. The Gladiator and the Nightblade keep their sweeps.
- The Sunwarden's list (`assets/data/bots/sunwarden.toml`, summarized in [BOTS.md](../BOTS.md)) passes the proof in 1v1 and 2v2 and the Sunwarden is **playable**.

## Amendment: the Necromancer (2026-12-14, proposed)

Phase 3 step c for the Necromancer (`auto/necromancer-core`), every threshold proposed for the user to tune:

- **`TargetPurgeable`**: the target bears a buff the rule's own purge takes (its types and tiers; a rule whose ability does not purge is refused): Rend the Ward only when it would take something.
- **Two new conditions** read the bot's own summons: `SummonsAtLeast` (`unit`, `count`: at least that many of its living units of a kind of its own class, "at least two Ghouls") and `SummonNearTarget` (`unit`, `within_mm`: one of them within that distance of the rule's target, "a Ghoul beside the target"). The unit must be one of the class's `[[units]]`, and `count` at most its cap with every raise (Gravetide's). Bot data only: no rules change.
- **Its fixed opponent is the Sunwarden**: melee to peel, slow and fear, Ember Mend to interrupt, Hobbling Chain's slow to march out of, and Magic shields and buffs for Rend the Ward to take (the Gladiator, first chosen, has nothing a purge may take, so Rend the Ward could never be proved against it).
- The Necromancer's list (`assets/data/bots/necromancer.toml`, summarized in [BOTS.md](../BOTS.md)) passes the proof in 1v1 and 2v2 and the Necromancer is **playable**.

## Amendment: the PlagueDoctor (2026-12-14, proposed)

Phase 3 step c for the PlagueDoctor (`auto/plaguedoctor-core`), every threshold proposed for the user to tune:

- **Its fixed opponent is the Necromancer**: casts to needle, Ghouls that close to melee for Resin Bloom, Choke Spores and Censer Vault, curses and roots for Purging Salts and Quicksilver Tonic, Magic buffs and shields for Lye Wash, and summons that carry the strains.
- **The attack input stands for a timed basic spell.** With no rule firing, a bot whose attack is a timed spell that cannot be cast moving (Bile Needle, Pallid Bolt) now stands still for it; before, it kept orbiting and the server refused the cast as moving, so the builder almost never landed. The Necromancer's proof still passes.
- **Casters keep to their own range and walk round pillars.** A bot without a weapon closes to 80% of its own class's basic spell's range (from the data; every caster used the default class's 6 m Pulse range before, so 30 m casters stood about 5 m from melee), and never presses its basic spell at a target a pillar hides: with the map in its memory (`Memory::sight`) it walks toward the target turned 60° to one side until it sees it (two casters behind a pillar used to stand and be refused every tick).
- **`Afflicted` reads every part of a cleanse**: a cleanse of several parts (Purging Salts: Poison and Nature damage over time, then one root or slow) counts an effect any part takes.
- **The attack input waits out a lost control.** It presses nothing while the bot is stunned, incapacitated or feared, nor a basic spell the bot could not use now (silenced, locked out, or for a timed one airborne or thrown, which counts as moving); a stunned PlagueDoctor had been refused 47 Bile Needles a match against the Gladiator.
- **Rules pass by a unit out of sight.** With the map in its memory, a rule aimed at another unit passes by one a pillar hides, as one out of range: a PlagueDoctor had stood for a Caustic Rupture at a hidden target, refused up to 14 times a match, and Slumber Phial 5.5 times. Sight is read as the server reads it (`arena_sim::arena::sees_for`): a relayed spell from the companion it goes through, an area around one of the bot's summons (Carrion Bloom) by the summon's reach. A general rule of the policy rather than a condition, so no list can forget it. A fighter with a weapon does not take the walk round a pillar; it keeps closing in.
- **A new condition, `TargetNotImmune`**: nothing the rule's ability does to its target (its damage, debuffs or moves, as its data says) is refused by the target's immunities; a rule whose ability does none of these is refused. Numbroot Dart had fired into the Gladiator's immunity to slows 4.6 times a match, taking the global cooldowns Bile Needle and its Toxicity needed; the Gladiator's Heel Cutter and the Necromancer's Weight of Years rules take it too. The Sunwarden's Hobbling Chain (2.2 to 2.9 a match into immunity) would gain most, but with it the Sunwarden never cast Scour in its 1v1 proof, so its list is left for its own round.
- **The shared arena kit's list moved** to `assets/data/bots/test.toml`, the test class's; the melee fixture plays it through `includes`.
- The PlagueDoctor's list (`assets/data/bots/plaguedoctor.toml`, summarized in [BOTS.md](../BOTS.md)) passes the proof in 1v1 and 2v2 and the PlagueDoctor is **playable**. Bile Needle costs no Mana (proposed, to confirm). In 1v1 against the Necromancer, keeping to 24 m, Purging Salts and Quicksilver Tonic are the least used (it is seldom snared or poisoned there).

## Amendment: the Bloodbinder (2026-12-14, proposed)

Phase 3 step c for the Bloodbinder (`auto/bloodbinder-core`), every threshold proposed for the user to tune:

- **Three new conditions** read the bot's own bond (the unit bearing its `one_per_caster` link, Kinbond): `HasBond`, `LacksBond` and `PartnerBeyond` (`mm`: the partner stands farther), for Threadwalk and keeping Kinbond up. A rule of an ability aimed at the bond partner (Threadwalk, `BondPartner`) aims at that ally alone; `on` defaults to `Ally` and the loader refuses any other.
- **A health cost the bot would die paying** makes its ability unusable to the bot (the sim refuses it anyway); the list also gates each health-cost rule on `HealthAbove` so the bot never pays itself into kill range.
- **Never incapacitate its own bleed:** the Bloodless Swoon and Vertigo Bloom rules want the target free of its own Bursting Vessels and Thinned Blood (either breaks the incapacitate), and those two wait while the target swoons. The hold after a Swoon lasts only while the self-heal it bought is still to cast (40 Blood, below 65%), so Vein Hook's Blood resumes.
- **`close_in = true`** (opt-in, per rule, bot data only): while a rule aimed at the target is usable and its conditions hold but the target is beyond the ability's range, the bot closes to 80% of that range rather than its basic spell's, its standing basic spell waiting meanwhile. Heartseize (20 m) uses it; the Riftcaller's list could later.
- **No health spent for nobody:** Communion of Blood wants a bond and Crimson Font a hurt ally. The proof counts an ability paid in health whose area reaches allies alone (Lifeprice keeps it from helping a lone caster) as a teammate's, asked for in 2v2 only, as `FriendlyNotSelf` ones are.
- **Its proof opponent is the Necromancer** (the orchestrated choice): Ghouls to peel (Vertigo Bloom, Congealing Pool, Leaden Veins), casts to Curdle, a slow to clear (Quickened Pulse) and pressure on the partner for the saves. Opened Artery, Exchanged Hearts, Kinbond, Crimson Font, Communion of Blood and the other ally-only abilities are proved in 2v2 (no scripted exemption was needed).
- The Bloodbinder's list (`assets/data/bots/bloodbinder.toml`, summarized in [BOTS.md](../BOTS.md)) passes the proof in 1v1 and 2v2 and the Bloodbinder is **playable**.

## Alternatives considered

- **A `[bot]` table in each class file:** keeps one file per class, but would put bot tuning inside the combat data version and the server's data. Separate files keep bots out of the rules.
- **A hand-written policy per class:** nine policies in code, numbers in code; refused by ADR 0091.
- **A utility score per ability:** more expressive, harder to read and tune than an ordered list; an ordered list matches how the class guides describe play.

## Amendment: the Riftcaller (2026-12-14, proposed)

Phase 3 step c for the Riftcaller (`auto/riftcaller-core`), every threshold proposed for the user to tune:

- **Four new conditions** read the bot's own ground anchors (its class's `[[anchors]]`, the Tears): `AnchorsAtLeast` and `AnchorsBelow` (`anchor`, `count`: at least / fewer than that many idle ones, `count` from 1 to the kind's cap with every raise, Seamrend's), `EnemyNearAnchor` (`anchor`, `within_mm`, `at_least` 1 to 3, default 1: that many enemies within that distance of one of them, for Seam Collapse) and `AnchorNearTarget` (`anchor`, `within_mm`: one of them within that distance of the rule's target, for Misplace). A flaring anchor (Seam Collapse's, about to close) does not count. Bot data only: no rules change.
- **Its proof opponents are the Sunwarden and the default class.** The Sunwarden, the orchestrated choice: a melee that closes in (to throw back onto a Tear, peel and slow), stuns to break, Ember Mend to interrupt and Magic shields for Pare Away. The default class is added for Fold Shut, an execute below 30% health: no Riftcaller bot run against the Sunwarden alone brought one below a third of its health (34% at the lowest in 2v2, 60% in 1v1), so the execute could never be proved against it. Tried again after the caster policy (PlagueDoctor slice 1: casters keep 80% of their basic spell's range and stand for timed casts): still none below 30%, so the default class stays. A deviation from one fixed opponent, for the user to confirm or replace.
- Spenders and control come before Rift Bolt, which is the attack input (the filler, cast standing under the caster policy); a first list ranked Rift Bolt beyond 20 m and 12 m above every burst rule, which at the policy's 24 m would have cast nothing else. Its timed spenders wait out a free melee's interrupt reach: Seamrend on a controlled target or one 12 m off, Sundering Lance into a control or beyond 8 m (measured: 4 of 21 Lances started on a free melee completed), Tears placed 12 m off or more.
- The Riftcaller's list (`assets/data/bots/riftcaller.toml`, summarized in [BOTS.md](../BOTS.md)) passes the proof in 1v1 and 2v2 and the Riftcaller is **playable**.

## Amendment: the Tidesinger (2026-12-14, proposed)

Phase 3 step c for the Tidesinger (`auto/tidesinger-core`), every threshold proposed for the user to tune:

- **A new condition, `OnBeat`:** the rule's ability, used now, would complete on the bot's beat (ADR 0108): it is on the global cooldown with a school, and a beat of another school runs with more ticks left than its cast takes. The loader refuses it on an ability that cannot keep the beat (off the global cooldown, no school, or a class with no beat window). Bot data only: no rules change. The list alternates Lilting Rill (Song) and Saltlash (Tide) with it for Call and Response's Cadence.
- **One more, `TargetDrAllows` (`at_least_percent`, 1–100):** each crowd control the rule's ability leaves would land on the target at that share of its full duration or more under the target's diminishing returns (ADR 0098, `Diminishing::outcome`); the loader refuses it on an ability that leaves no control. Shoalsleep Air (no cooldown) wants 100 on the other enemy in 2v2 and 50 on its duel target; Sunken Bell 50. Measured: Shoalsleep starts per match fell from 45 to 15 in 2v2 and 5.8 to 4.2 in 1v1.
- **Never wake its own sleep:** while the target sleeps in its own Shoalsleep Air the bot sings Lilting Rill on itself and then holds; its heals and defences come before the hold. Rolling Breaker, its one timed damage, waits for a control (not the sleep) or 10 m of distance.
- **Its proof opponent is the Necromancer** (the orchestrated choice): casts for Drowned Note and Saltmouth, Ghouls that close to melee for Spindrift Ring, Sunken Bell and Wavecrest Glide, harmful effects for the cleanses and pressure on the partner for Drawn Ashore. Breakwater Veil and Drawn Ashore (`FriendlyNotSelf`) are proved in 2v2; no scripted exemption was needed.
- The Tidesinger's list (`assets/data/bots/tidesinger.toml`, summarized in [BOTS.md](../BOTS.md)) passes the proof in 1v1 and 2v2 and the Tidesinger is **playable**.

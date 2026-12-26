# ADR 0123: Combat log and death recap

Date: 2026-12-13. **Status: proposed (implemented on `auto/combat-log`, slice 2.4 of [the class kits plan](../../planning/CLASS-KITS-PLAN.md)); the look is pending the user's review ([UI-REVIEW.md](../UI-REVIEW.md)).** Builds on [ADR 0096](0096-spell-aware-combat-events.md) (spell-aware events, and the user's decision of 2026-12-12 that a death lists the auras it cleared), [ADR 0109](0109-owner-only-kit-state.md) and [ADR 0112](0112-stealth.md) (what a viewer may see), [ADR 0113](0113-links-and-bonds.md) (links), [ADR 0120](0120-icon-ids-and-the-icon-pipeline.md) (icons) and [ADR 0121](0121-tooltips-from-data.md) (names and amounts from the data). Answers part of [GAME.md](../GAME.md) question 5: what players learn after a loss.

## Context

Phase 1 gave every hit, heal, shield, aura, control, interrupt, dispel, move, link, spread and death its own event naming its spell, but the page drew only floating numbers, cast bars and aura icons from them. Nine kits of about twenty abilities each are hard to learn from numbers alone: a player who dies needs to see what happened in the seconds before, in words, with the spells named. A death cleared every aura of the fallen with no event at all (ADR 0096), so nobody could see the debuffs that were ticking or the defensive buff that was still up.

## Decision

### Death auras on the wire

- **`ArenaEvent::AuraCleared { actor (the caster), target (the fallen), spell, effect, remaining_ticks }`**, one right after the fallen's `Died` for each aura the death clears, in the order they landed, with the time each had left as it fell (the aura as it stood after the tick's combat; auras count down at the tick's end, which the fallen does not reach with them). The state is unchanged, so the **rules version stays**; the event stream only grows.
- **Wire (protocol 41):** `WireEvent::AuraCleared`, variant 28 after `Anchor`: caster, fallen, spell index, effect, ticks left as a varint, about 7 bytes an aura, at most 16 a death. Decoding refuses an effect its spell does not leave as an aura. `fit_events` treats it as one of "the rest" (never dropped before aura bookkeeping or periodic blows), since the state no longer holds those auras.
- **Hiding.** A recipient never learns of an aura it could not see:
  - a link cast by a unit hidden from the recipient is withheld (`WireEvent::reveals`, the same rule as its `AuraApplied` and `AuraRemoved`; the tether to a hidden unit says where it is), as is an aura an area landed on a unit hidden from it;
  - a fallen that was **stealthed** is not listed to the enemies it was hidden from (beyond its detection radius) as the tick began or as it fell: they were sent it in hidden form, without auras. The rules mark each `AuraCleared` with those enemies (`concealed_from`, a bitset, not on the wire, since after its death the fallen is no longer stealthed and the post-tick view cannot tell who saw it); `WireEvent::for_recipient` withholds it from them, and a tick holding such a mark is encoded per seat (`differs_by_recipient`, as a rejection's) rather than shared. Teammates, the fallen, a near enemy and spectators get the list; a local round withholds it from the player in the same way.
  - Auras are not owner-only state (ADR 0109): everyone who saw the fallen saw its auras, so the rest of the list reveals nothing new.

### The client's feed

- The Bevy client keeps a **combat log feed** (`arena-client` `combat_log.rs`): the events a reader learns from (hits, heals, absorbs, immunities, parries, aura applied, refreshed, removed and cleared, crowd control applied, broken and resisted, interrupts with an interrupter, dispels, displacements and their resists, summons, link transfers, spreads, deaths), in local actor order, each with an id and its tick. A death carries the fallen's health as its tick began (the client's last state of the tick before; null when it has none), so the page credits the killing blow as the rules do. Casts, jumps, anchors, despawns and refusals are not lines. A crowd control carries the step of its diminishing returns it landed at (read from the target's state after that tick) and how many steps land before immunity (the data's steps above 0).
- **Only what the server sent this player:** a network session builds the feed from the snapshot's events after the server's per-viewer filtering, the same events the HUD sees, released as the view passes their tick; a local round from its own events. The page never receives the server's raw events.
- Each entry is published in the engine snapshot (`combatLog`, JSON) for 1.2 s, at most 128, as cast endings are; the page records each id once.

### The page's log (Lane A: `web/src/domain/combat-log.ts`, pure, tested)

- **Checked at the bridge:** every field (kinds, actors below 64, spell keys in the generated tables, a source and its spell agreeing, a death's killer and source both or neither); a corrupt feed is refused like any corrupt snapshot.
- **Lines** name units by their roster names (the reader is "you"; a spectator is nobody), spells by their data names, the blow's school (or `Weapon` for an auto attack) and "over time" for a pulse, amounts with thousands separators as tooltips write them, durations in seconds from the tick rate. Examples: "Thornbind (Riven) roots you for 3 s — Root DR 1/3", "Your Haft Strike hits Riven for 2,400 (Martial) — 600 absorbed", "Your Kinbond moved 300 damage to Tamsin", "Test Fever spread from Alder to Brin", "You die — killing blow: Rift Bolt (Riven); cleared Blight". A blow's `Absorbed` folds into its hit's line (an absorb that took the blow whole keeps its own line); a death's `AuraCleared` events fold into its line; a control's own aura events and an aura's `Dispelled` removal are left out (their control, break or dispel line says it). Each line leads with its spell's icon (ADR 0120) or symbol.
- **Order is deterministic:** a batch is ordered by tick, then id (the rules' order within a tick), and the same events always give the same lines.
- **Units** are named by the roster; a summon with its owner ("Wolf (Riven)"); without a roster, only the player and the unit it has selected.
- **Filters:** categories Damage, Healing, Control, Auras (deaths always show), and the units All, Me (lines involving the reader) or Target (lines involving the reader's current target).
- **The ring** keeps the newest 1,000 events and their lines; ids it holds are skipped. A tick going back (a new round or match), a new session (practice, a match, a hub world, spectating), a practice restart or joining from the queue clears it. The panel draws only the newest 200 lines that pass the filter (filtered once per change, each line drawn once).

### The death recap

- Opens only by hand (amended 2026-12-21: opening by itself on the reader's death popped it up at the end of every lost match in a 2v2 playtest); Dismiss closes it, the `deathRecap` key (K) toggles it and reopens the reader's latest death, and after the match the scoreboard lists every death the log holds (timed from the gates opening, ADR 0119), each opening its recap above the scoreboard. Like the rest of the combat HUD, the log panel hides while the layout editor, quick binding, a key capture, the menu or settings take the screen, and neither shows over the character close-up or the launcher page.
- Covers the **10 s** before the death (`RECAP_WINDOW_SECONDS`, less when the log starts later; a display constant beside the log's other presentation settings in `web/src/domain/combat-log.ts`, not combat data, since it balances nothing) from the log alone, worked out once as it opens: the killing blow (its spell and dealer, and the amount of the hit the rules credit: the death tick's hits on the fallen walked from its health as the tick began, the first to reach 0; without that health, the dealer's last such hit that tick), damage taken, absorbed and healing taken, the three heaviest damage sources by dealer and spell with hits and share of the damage, the crowd control and interrupts on the fallen, the auras the death cleared (spell, caster, buff or debuff, time left) and a timeline of every line about the fallen with its seconds before the death.

### Look (Lane B, pending review)

Since 2026-12-25 both stand on the stone kit's plates ([ADR 0185](0185-a-stone-kit-for-the-interface.md)), no longer see-through; as first built: a panel at the right above the action bars and a centred recap, both in a black stone border (an obsidian edge with a worn grey bevel, as the pet frames') over a light night tint so the arena shows through, palette colours only, sans-serif, square icons in a thin stone edge, no circles, avatars, stripes or brown. Lines are coloured by the reader's side (taken ember, healing green, control violet, deaths gold). The panel has three heights (Short, Medium, Tall) and the `combatLog` key (L) toggles it; both keys are bindable and never take a chord an existing profile uses.

## Consequences

- `PROTOCOL_VERSION` 41; `RULES_VERSION` unchanged; no data change.
- A death in a 3v3 with full aura bars adds at most 16 small events; the busiest tick stays well under `MAX_EVENTS`.
- The log shows only what the reader was sent, so a combat log can never be a ghosting channel; equally, a spectator sees everything a spectator is sent.
- Not done here (deferred): publishing only each frame's new entries (the client republishes its up to 128 live entries every frame and the page skips the ids it has); saving the panel's height, filters and open state in the profile; moving the panel with the layout editor; a recap of the window's own outgoing damage; replays (GAME.md question 5's "eventually").

## Alternatives considered

- **Deriving cleared auras on the client** from the last snapshot before the death: no wire change and hiding for free, but it depends on which snapshot the client last kept and on a spectator's delay, and the user's decision asked that the death itself list them. Rejected.
- **A list inside `Died`:** `WireEvent` is a fixed-size `Copy` type, and a list would make every death large; one small event per aura keeps the wire small and reuses the aura events' checks and hiding rule.
- **Listing nothing for a stealthed fallen** (the first cut): simpler, but it kept the list from teammates, the fallen and spectators who saw every aura, narrowing the user's decision.
- **Formatting lines in Rust:** the page already has the names, icons and number formats (ADR 0121); the client sends facts, the page words them.

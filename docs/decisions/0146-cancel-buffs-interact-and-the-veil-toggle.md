# ADR 0146: Cancelling your own buffs, right-click as interact, and the Veil as a toggle

Date: 2026-12-21. **Status: accepted (the user's requests of 2026-12-21); implemented on `fix/veil-smooth-and-pace`. The browser behaviour and the Veil slot's look are pending human review.** Amends [ADR 0023](0023-world-model-focus.md) (right-click on a world model), [ADR 0112](0112-stealth.md) (stealth) and the nameplate right-click of [ADR 0022](0022-world-health-nameplates.md) and BROWSER.md item 32. Builds on [ADR 0064](0064-effects-buffs-and-debuffs.md) (auras), [ADR 0099](0099-melee-auto-attacks.md) and [ADR 0125](0125-attack-input-per-class.md) (the attack input).

## Context

The user asked for three things on 2026-12-21:

1. "Right click should remove buffs from myself (not debuffs and not off anyone else)."
2. "Right click on enemy should start auto attack not focus, right click should be an 'interact' action, so NPCs will use that in the future to interact with them to buy from the vendor, talk, attack, etc depending on their reaction type to you." They then narrowed it: the interact is for a unit's body in the world and its nameplate only. **The unit frames keep their right-click as it was** (an arena frame focuses, the others open the unit menu).
3. Draw the Veil becomes a toggle: pressed again after at least 1 second in stealth, it leaves the Veil, and then waits 2 seconds before it can be drawn again.

## Decision

### Cancelling a buff (rules)

- A new input, `ActorInput::cancel_aura: Option<SpellId>` (`ArenaCommand::CancelAura { actor, spell }`): the actor ends its own auras of `spell` that it may cancel. It sits beside the tick's action, so a cast on the same tick still goes. Two cancels from one actor in one tick are a `Duplicate`.
- **What may be cancelled** (`auras::cancellable(spell, effect)`): an aura of `Buff` polarity on the unit itself, **whoever cast it**, as in WoW, where you can right-click off a buff a friend gave you. Never:
  - a debuff;
  - a link (`Link`): its two ends hold each other, and cancelling one end would break the other unit's aura too;
  - a guard order's mark (`Guarded`): it is the caster's order, not the bearer's buff;
  - an aura of a **passive** ability (`passive = true`, a threshold passive's aura): the passive would put it straight back;
  - an aura of an ability whose data says **`no_cancel = true`** (new `AbilityData` field, default false). No shipped class uses it yet; the melee fixture's Test Hide does, for the tests.
- **Stealth counts as a buff.** Cancelling it leaves stealth; the hidden state goes with the aura (ADR 0112), so enemies see the unit from that tick on. Nothing else of stealth changes: entering it still drops enemy aims; leaving it this way sets no cooldown.
- **When:** a new phase 3b, after jumps and before combat (phase 4), so this tick's casts already see the cancel (a stealth cancelled now no longer hides from them). Each cancelled aura sends `AuraRemoved` with reason `Cancelled`. A fallen actor's cancel is refused `InvalidActor`; a match that is over refuses it `MatchOver`, as every command. Anything not cancellable (a debuff, a link, a `no_cancel` buff, or nothing of the spell) is **left as it is, without a refusal**: a right-click that does nothing needs no error text.
- `RULES_VERSION` 59.

### Cancelling a buff (wire, client and page)

- `InputFrame.cancel_aura: Option<WireSpell>`, last field: **`PROTOCOL_VERSION` 50**. `merge_into` keeps the latest cancel and a frame without one keeps an earlier frame's, so a click is never lost between ticks. Decoding now accepts `AuraRemoved` with reason `Cancelled` for any aura its bearer may cancel, and for a toggle's stealth.
- The page sends it as ABI field 25 (`InputState.requestCancelAura(spell)`): the spell's cast code (index plus one, 0 none), drained once. The engine reads field 25 into `Practice::cancel_aura`; practice applies it to its local arena, a network match hands it to `Session::cancel_aura`, which sends it with the next input. The client predicts nothing: the server's snapshot drops the buff.
- Only the player's own buff display takes the click: the "Your buffs" section (`PlayerAuras`). Its icons cancel on right-click (and say "Right-click to cancel" in their tooltip); the debuff section, every unit frame's aura rows and the layout editor's samples do nothing on right-click. A buff whose data says `noCancel` (in the spell table) takes no right-click either.

### Right-click is interact (world bodies and nameplates)

- A right-click on a unit's body in the world, and a plain right-click on its nameplate, is the **interact** action (`interactUnit(tag, "interact")` → `interact(id, reaction)` in `web/src/runtime/commands.ts`). What it does depends on the unit's reaction to the player (`Reaction` and `reactionTo` in `web/src/domain/units/reaction.ts`):
  - **`hostile`** (an enemy player, an enemy summon, a hub training enemy): it is targeted, and the attack input is sent, exactly as the attack slot sends it (ADR 0125): a class with a weapon engages it (its auto attack starts), and a caster casts its basic spell at it. The engine selects first and judges the attack at the new target from the same input sample.
  - **`friendly`** (a teammate, a friendly summon or companion, another player in a hub world) and **`self`**: it is targeted.
  - Non-player characters will add their own reactions to `Reaction` (a vendor to buy from, someone to talk to), each with its own case in `interact`. None is built now.
- **Focus stays reachable:** the unit menu's **Focus** item, the focus keybindings (`setFocus`, `clearFocus`, `targetFocus`), and the arena frames' plain right-click, which is unchanged. The nameplate's unit menu (Focus, an enemy's class guide, a friend's Whisper, Invite, Challenge) now opens with **Shift**+right-click on any plate; before, a friendly plate opened it on a plain right-click.
- The engine's bridge callback is renamed: `onFocusUnit` → `onInteractUnit` (Rust `platform::interact_unit`, inline JS `arena_interact`). The page and the WASM must be rebuilt together, as for any bridge change.
- The unit frames are untouched (the user's narrowing): an arena frame's plain right-click still focuses, Shift opens its menu; every other frame opens the menu.

### Draw the Veil as a toggle

- A new ability field, `toggle = { after_ms, cooldown_ms, icon_id? }` (`ToggleData`; the loader accepts it only on an instant `Self` ability with a `Stealth` effect, without charges or a channel, and not on a passive). Draw the Veil has `toggle = { after_ms = 1_000, cooldown_ms = 2_000 }`. Both numbers are data.
- **Rules (phase 4b):** a press of a toggle while its caster bears **its own** stealth of that ability (`aura.caster == actor`) does not cast. If the stealth has lasted less than `after_ms` (its age is the stealth aura's `amount - remaining_ticks`, ADR 0112), it is refused **`Cooldown`**, which the action bar and the cast feedback show as not ready ("Recharging"). Otherwise it ends that stealth through the same cancel path as a right-click (`AuraRemoved`, `Cancelled`) and sets the ability's cooldown to `cooldown_ms`, **in place of** `cooldown_ms` and `combat_cooldown_ms` (in combat the 120 s cooldown the Veil started with is replaced by 2 s). No GCD, no cost, and nothing that stops casting stops it (as the recast that ends an immunity, ADR 0104).
- `Arena::can_cast` says the same for the action bar, and the engine publishes the slot's cooldown as 0 while the toggle would leave (only the 1 s wait shows, as "Recharging"). `Combatant::toggles_off(actor, spell)` tells whether a press would leave.
- ~~Stealth that ends any other way (…) keeps the old rules: the cooldown the Veil started with runs on, and no toggle cooldown is set.~~ Superseded by the amendment below.
- **The slot's look:** while the player bears its own Veil (read from the snapshot's auras on the page: an aura of the spell, kind `stealth`, cast by `Player`), the Veil's slot is marked active: an arcane edge all round, the icon lit, a "leave" arrow (⇥) in its bottom-left corner, and the label "(active: press to leave)". `toggle.icon_id` may name a different icon for that state, but only one **another ability already paints** (the loader refuses any other, so no new art enters the icon pipeline through it). No "leave the Veil" icon is painted, so the Veil names none and shows its own icon with the active mark. A painted one can be added later through the icon pipeline as its own ability icon, then named here.
- **Bots** (`arena-headless`, `bots::pick`): a rule never presses a toggle in its own stealth, so a rule such as "in combat, inside Become the Dark, draw the Veil" never takes a bot out of its Veil. The preparation buffs already skipped a buff the bot bears.

## Consequences

- `PROTOCOL_VERSION` 50 and `RULES_VERSION` 59: the world server must be rebuilt and redeployed with the client; an older server refuses the new client's `Hello` (and the reverse).
- The spell table carries `noCancel` and `toggle` (regenerated; the data version changes).
- Right-click focus on world models (ADR 0023) and on enemy nameplates is replaced by interact; focus is in the unit menu, the keybindings and the arena frames.
- A caster's right-click on an enemy casts its basic spell (ADR 0125's attack input), as its attack slot does. If that turns out unwelcome in play, `interact` is the one place to change it.

## Verification

Sim tests (`arena_cancel_tests.rs`): a friend's buff on the unit cancels with `Cancelled` naming its caster, the same buff on the friend and an enemy's debuff stay; links, passive auras, `no_cancel` buffs and debuffs are not cancellable; cancelling a stealth leaves it; a cancel goes beside a cast, a second one is a duplicate, the fallen are refused. Nightblade tests: a press at half the toggle's wait is refused `Cooldown` and keeps the Veil; at the wait it leaves the Veil with `Cancelled` and a 2 s cooldown in place of the combat cooldown; after that the Veil draws again; ~~a Veil broken by a blow keeps its combat cooldown~~ (see the amendment). Protocol tests: the pinned layout (version 50, the `None` byte, a cancel's bytes), a round trip, the merge, an unknown spell refused, and the `Cancelled` removal accepted for a buff and refused for a debuff. A world server test: an input's cancel ends the sender's buff and every seat hears it. A bot test: a Veil rule never fires in the bot's own Veil. Web tests: field 25 drains once; right-clicking a buff in "Your buffs" sends the cancel, a debuff, a `no_cancel` buff and the target frame's buff do not; the Veil slot's active look follows the snapshot's auras; a world body's or nameplate's right-click targets and attacks an enemy and targets a friend or the player, without focus; `reactionTo` reads the roster.

Human review is pending for: right-clicking buffs off in practice and online, right-click interact on bodies and nameplates (with a weapon class and a caster), Shift+right-click for a plate's menu, and the Veil's slot while veiled.

## Amendment, 2026-12-21: every way out waits the toggle cooldown

The user, after playing it: "veil should do the cooldown even with clicking it off or getting hit out". So **however a toggle's own stealth ends** (pressed again, cancelled with a right-click, broken by a blow, a hostile ability or damage dealt, or run out in combat), the ability then waits its `toggle.cooldown_ms` (the Veil: 2 s) in place of any other cooldown. `Arena::advance` notes who bears a toggle's own stealth as the tick starts and, as the tick ends, gives each one whose stealth is gone the toggle cooldown; the press path no longer sets it itself. The Veil's 120 s `combat_cooldown_ms` therefore never outlasts its Veil; it stays in the data while the 2 s is a trial value ("temporarily").

The same report said the countdown "glitches": the action bar drew the 2 s against the Veil's own cooldown (0 out of combat), so the sweep stayed dark and restarted every snapshot. A toggle's slot now draws a cooldown no longer than its toggle cooldown against the toggle cooldown. "Spam resets while it counts down" was measured in the rules (a press every tick, the cast buffer on): the cooldown never went back up while it ran; a press in its last 0.4 s is held (ADR 0058) and draws the Veil as it ends, and the next press after 1 s leaves it again, so mashing cycles in and out, as a toggle does.

Checked by `a_veil_ended_any_other_way_waits_its_toggle_cooldown` (a blow, a right-click cancel and running out in combat, and a cancel out of combat, each leave the 2 s cooldown), which fails on the old rule (a blow left the combat cooldown).

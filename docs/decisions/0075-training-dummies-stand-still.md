# ADR 0075: Training dummies, wooden and immovable

Date: 2026-12-07. **Status: accepted (the user checked it in the browser on 2026-12-07)**. Amends [ADR 0064](0064-effects-buffs-and-debuffs.md) (a fear made the hub's training enemies run) and builds on [ADR 0057](0057-hub-on-the-world-server.md) (the hub world's training enemies).

## Context

A hub world keeps four training enemies on `arena_sim::hub::TRAINING_POSTS`, in the training yard north of the fountain. The client drew them as ordinary humanoid fighters. Since ADR 0064 a fear also made them run from their fearer, and they stayed wherever it left them until they fell and stood up again at home.

The user made a Wooden Training Dummy in the Meshy app and asked for it as the training dummies. They also asked that the dummies never move, whatever is put on them: a fear, a knockback, and so on. The rules have no knockback, pull or charge yet, so fear is the only thing that moves them today.

## Decision

**The rules pin them.**

- **Fear.** A fear still lands on a training enemy, and its icon and timer show as on anyone, but the enemy does not run or turn.
- **Pinned every tick.** At the end of every hub tick, after vertical motion, each training enemy is put back on its post: standing, on the ground, with no momentum, facing as placed (`pin_training_enemies`). Any effect added later that pushes, pulls or carries bodies therefore cannot move a dummy either. It needs no exception of its own.
- **Inputs.** Their inputs stay refused, as before.
- **Roster check.** `valid_hub_roster` now refuses a training enemy that is off its post, moving or turned. It used to allow the inert ground momentum a fear left. The client checks world snapshots against the same rules.

**The client draws them as the dummy.**

- **The model.** The user's model (24.5k triangles) is built as `training-dummy`: 2 m tall, reduced by edge collapse to 12k triangles, 1K colour, 512 px normal and occlusion maps, a 2.1 MB GLB.
- **The swap.** In a hub world, `hub::dress_training_dummies` hides each training enemy's humanoid body (and any character kit under it) and puts the dummy in its place. The dummy is a child of the actor's fighter visual, so it stands where the rules put it and turns to its facing.
- **Elsewhere.** Players keep their bodies. Outside a hub world, no dummy is left behind.
- **Overlays.** Health bars, the target marker and combat text follow the fighter visual as before.

## Consequences

- **Behaviour change.** Feared dummies no longer run, so a fear on a dummy shows only on its frame. Practising fear's movement needs another player.
- **Protocol.** A world server and client must run the same rules. A dummy a fear has moved fails the new roster check, so an older server's snapshots are refused by a newer client.
- **Look.** The dummy is a torso on a post, with no animation, so it does not flinch, cast or fall over. A fallen dummy disappears until it stands up again, as a fallen fighter's body did.
- **Download.** One 2.1 MB GLB, drawn four times.

## Changed by the user, 2026-12-15: training enemies never fall

The user: "can you make the training dummies still heal to full but never go below 1 hp so it doesn't interrupt rotation spamming a single dummy forever". A training enemy's health stops at 1 where blows land (the damage step), so within the tick it is never taken for fallen: auras landing with a blow, consumes and procs all still work on it. Each blow's number is its whole amount, not capped by the health it had left, so the combat text keeps reading true at 1 health. A late guard (`spare_training_enemies`, before anyone is counted dead) keeps 1 against any other loss. So it never falls, gives no kill (no `Died`, no kill refund, no killing blow) and stays a target. Out of combat (ADR 0112: no blow given or taken for `resources.out_of_combat_ms`, 6 s), it heals to full at the end of the tick its combat timer runs out (`heal_resting_training_enemies`), as it did before by falling and standing up 5 s later. Its auras stay on it, so a damage over time keeps it in combat. Players still fall and stand up as before. Rules version 49.

## Changed by the user, 2026-12-15: healing dummies

The user: "I need healing dummies, that are friendly and health acts opposite of the enemy training dummies, starts 1 and when it reaches 100 will reset back to 1 after a second. make them have a green shade on the training dummy model and add 4 of them to Hub." **Status: proposed** (built on `auto/hub-summons`, for the user's browser check, BROWSER.md scenario 61).

- **Occupant.** `Occupant::HealingDummy`, team 0 (friendly to every player and pet), of the default class, so its pool is the default class's. It never acts. With the training enemies it is a practice post (`Occupant::is_post`): pinned to its post every tick and spared from falling (`pin_posts`, `spare_posts`), so harmful spells are refused at it as at any friend and nothing moves it.
- **Posts.** Four, `arena_sim::hub::HEALING_POSTS`, a second row in the sand yard behind the training enemies and between them (x −12, −6, 6, 12 m at z −29 m), on open floor clear of the arrival places, facing south. A world's roster is 20 players, 4 training enemies, 4 healing dummies and 36 pet places ([ADR 0110](0110-summons-and-pet-ai.md) amended the same day).
- **Health.** It starts at 1 and has no natural regeneration or out-of-combat heal to full. When it is full, it stays full for `hub.healing_dummy_reset_ms` (1,000 ms, data, proposed) and then drops back to 1. The timer is the slot's `respawn_at` (no new wire field), set as the tick it becomes full ends and kept only while full: anything that takes health from it within the wait (a friend's health swap, the Bloodbinder's Exchanged Hearts, a share of a link's damage) stops the wait, which starts over the next time it is full (fixed after the fresh-eyes review of 2026-12-16; before, such a dummy failed the roster check and clients refused the world's snapshots). The timer is set as the tick's last step, after everything else that changes health. The drop happens at the start of the tick it names, so it is full for exactly a second of snapshots.
- **Reset clears it (proposed).** The drop stands it up anew as a fresh fighter of its class, so its heals over time, shields and any other auras go with it.
- **Look.** The same wooden dummy, its materials shaded toward the palette's `leaf-4` swatch (the palette family for friendly health and healing). The HUD shows it friendly, named Healing Dummy 1–4.
- **Roster check.** `valid_hub_roster` refuses a healing dummy with a cast or held spell, off its post, at 0 health, or with `respawn_at` while not full.
- **Wire.** `WireOccupant::HealingDummy` (4). Rules version 51, protocol 45.

## Changed by the user, 2026-12-16: the rows face each other, unnumbered

The user: "place the enemy dummies in opposite positions to the healing dummies so they are lined up and clean, also don't number them, they all can have the same names", then "also make the enemy dummies face the healing dummies". **Status: proposed** (built on `auto/hub-fixes`, for the user's browser check, BROWSER.md scenario 61).

- **Posts.** `TRAINING_POSTS` move to the south edge of the sand yard, each under its healing dummy: x −12, −6, 6, 12 m at z −20 m (west to east), 2 m inside the yard's south edge as the healing dummies stand 2 m inside its north edge (the client draws the yard from z −31 to −18 m, x ±14 m). They stood in a row north of the fountain at x −9, −3, 3, 9 m, z −24 m before.
- **Facing.** The training enemies face north (facing 0, toward −z), at the healing row; the healing dummies keep facing south, so the two rows face each other. The client turns the dummy model with its fighter, so it needs no change.
- **Names.** Every training enemy is "Training Dummy" and every healing post "Healing Dummy", no numbers; ids stay apart, and nothing on the page finds a unit by its name.
- **Never disconnected.** A post (or a pet) has no socket, and the server marks every slot no player holds unattached. The client now counts only a player as disconnected (`Session::receive_world`), and the page never marks a healing dummy so: it showed "Disconnected" on its plate and frame and in the system lines (the user's report of 2026-12-16).
- Rules version 52 (where units stand); no wire change.

## Amended 2026-12-18: spells that move a dummy still show and sound

The user, testing the Riftcaller on the dummies, found Misplace and Crossing Seam silent and unseen on them. A dummy still never moves (above), and the rules still send no `Displaced` for one, so nothing is paid for moving it (Restless Space's Flux). The client draws what such a spell would have done instead: when a cast completes on a post (`Occupant::is_post`), its teleport's cuts open where the dummy stands and at the caster's Tear it would have come out of, and a swap's between the two, with their sounds (`spell_vfx::through_post`). Real fighters are drawn from `Displaced` as before.

## Changed by the user, 2026-12-21: a tank dummy

The user: "add a tank damage dummy as well to do damage to you when youre near it". **Status: proposed** (built on `feat/tank-dummy`, for the user's check in the browser).

- **Occupant.** `Occupant::TankDummy`, team 1, of the default class. It is a practice post like the others (`Occupant::is_post`): pinned to its post, spared from falling, never casting. Like a training enemy, players may attack it, and it heals to full out of combat.
- **It hits back.** In the auto-attack phase, on every tick that is a multiple of `hub.tank_dummy_swing_ms` (2,000 ms) on the world's clock, it strikes the nearest enemy within `hub.tank_dummy_reach_mm` (5,000 mm, the melee reach), ties to the lowest actor. The blow is Physical, `hub.tank_dummy_damage` (1,200) before modifiers, with source `AutoAttack`, so shields, damage-taken modifiers, immunities and a frontal parry all apply. A pet is an enemy of it too. Stuns, disarms and other controls on the dummy stop its swings, as they stop any weapon. It keeps no swing timer and is never engaged with anyone. The beat follows the world's clock, so it needs no new state, and the roster check is unchanged. All three numbers are data in `[hub]` of `combat.toml` and are proposed, for the user to tune.
- **Post.** One, `arena_sim::hub::TANK_POSTS`: the middle of the sand yard (x 0, z −24.5 m), between the two rows and facing south toward the avenue. It stands 7.5 m from the nearest other post, so someone practising at another post is out of its reach (tested).
- **Roster.** The posts are now 4 training enemies, 4 healing dummies and the tank dummy, last. A world holds 20 players and 35 places for pets (was 36).
- **Look.** The same wooden dummy, shaded toward the palette's `ember-3` red as the healing dummy's is toward green. The HUD names it "Tank Dummy".
- **Wire.** `WireOccupant::TankDummy` (5), protocol 52. Rules version 60. The snapshot check accepts its swings without a weapon (fixed 2026-12-21: each blow had the client refuse the whole update, and a hub world stood still until the next full one).

## Changed by the user, 2026-12-21: a healing dummy keeps its bonds

The user: "For some reason, the kin bond randomly goes away when you're healing the target that has the kin bond on them." Healing never ends Kinbond in the rules (each Bloodbinder heal was tested on a bonded ally). On a healing dummy, though, the heals fill it, and a second later its reset stood it up as a fresh fighter, which took every aura off, Kinbond included. The reset now keeps the link auras on the dummy (`links::is_link_aura`: Kinbond and Communion of Blood) and still clears the rest. Tested by `a_healing_dummy_keeps_its_kinbond_through_its_reset`. Rules version 61.

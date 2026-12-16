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

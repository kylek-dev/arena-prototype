# ADR 0167: Melee blows need the enemy in front

Date: 2026-12-21. **Status: requested by the user** ("melee attacks all should require you to be facing the enemy, and should show an error when facing the wrong way"). Rules marked *proposed* are the agent's.

## Decision

- **A melee blow needs its enemy in the fighter's front half** (*proposed*: 180°, the side line included; `melee_arc_degrees` in `combat.toml`). The server judges it with the facing the player's input carries, so turning and striking in the same tick works.
- **What counts:** weapon swings, every enemy ability with `range_mm = "melee"`, and Chainsweep, whose 5 m lash is a melee blow (*proposed*; `must_face = true` in its data). Thrown and ranged abilities, areas round the fighter (Millwheel) and Broadside's own cone are unchanged, and so is Fistful of Sand (*proposed*).
- **An ability** is refused `NotFacing` before it costs anything. A timed one (Shroud the Eyes) is judged again as it ends.
- **A swing waits**, still engaged, and lands as soon as the fighter turns, as it does for reach.
- **The error:** "You are facing the wrong way", in the red combat error line: when a pressed ability is refused, and when a ready weapon has its enemy in reach but behind the player, at once and every 2.5 seconds while that lasts. The ability's slot is tinted as it is out of range.
- **Lag:** the server's bounded look back for range and sight covers facing too, so an enemy the player saw in front is not refused for running past.
- **Summons** turn to what they attack by themselves. The hub's **tank dummy**, which never turns, strikes all round. **Bots** turn to the enemy they strike.
- Protocol 57 (the rejection and the interrupt reason `NotFacing`), rules 68.

## Left open

- Whether 180° is too forgiving, once the user has played it.

# ADR 0192: One home for each thing in the interface

Date: 2026-12-24. Status: accepted in principle at the user's request 2026-12-24; result pending the user's review. Items marked *chosen here* are the agent's.

## Context

The same thing could be found in several windows: the class picker in Play and in the custom lobby, the class guide in a window of its own, ranked standings in Character and again in Play's ranked queue, owned items in the Collection tab and in the tab of their kind. Settings had a Weapons section for two test weapons that no longer showed in the game. The user asked for each to have one place.

## Decision

- **Class and class guide: the Character window (U) only.** Its class is a dropdown over two tabs, Stats and Class guide. *Chosen here:* a dropdown, not a grid. It names the class in one row, so the guide or the stats of the chosen class stay in view under it, and the browser gives it its keys, its Escape and its screen reader support. Open, it lists every class by role with emblem, colour and resources.
- **Everywhere else shows the class with a Change button,** which opens the Character window with the list open: Play's Queue and Host tabs, the custom lobby, a challenge. The rules on when a class may change and which classes a custom lobby offers are unchanged ([ADR 0097](0097-class-choice.md), [ADR 0128](0128-class-choice-applies-at-once.md)).
- **Another class's guide** (the spellbook, a unit's menu, the death recap) opens in the same tab under that class's name, with a button back to one's own. Reading never changes the class. *Chosen here:* the guide's Previous, Next and list are gone, so any other class is read by choosing it.
- **Ranked standings: Play, in the ranked queue.** Each bracket's row has its tier and points, or its placement matches, and the matches won and lost. A party member who does not lead sees the rows too.
- **The Collection tab is gone.** Bags, Infusions and Titles list what a player owns. The published drop rates ([ADR 0090](0090-rewards-and-loot.md)) are behind **Drop rates** at the top of the bags.
- **The Forge tab is gone** from the Inventory. Its component stays for the forge in the hub.
- **Bags have 120 slots** (8 by 15), up from 32, in a panel that scrolls, also while an item is dragged to its edge; a search scrolls to its first match. *The number is chosen here.* Saved arrangements keep every place.
- **Titles** no longer say "before the name" or "after the name"; the row shows it.
- **The game menu has no Character entry.** U, the launcher and `/character` open it.
- **Settings has no Weapons section,** and the two test weapons on the back (Verdant Eclipse, Aetherthorn) are removed with their models, their code and the page's message to the engine. This replaces [ADR 0017](0017-imported-glaives.md) and [ADR 0018](0018-weapon-appearance-selector.md). A choice saved under `arena.weapons.v1` is never read again.

## Consequences

- Owned **spell looks** were listed only in the Collection tab, and are shown nowhere until they can be worn.
- Until the hub's forge opens, there is no way to forge.
- `/api/inventory` still sends `catalogue_size`; the page ignores it.

# Browser: infusions, armor on trial, Inventory and Character window

## Weapon glows

Enchant-style light on a held weapon, a cosmetic item players know as an **Infusion** ([ADR 0150](../decisions/0150-weapon-glows.md); "glow" in code and data). Logged in, open the Inventory window (**I**):
- The **Infusions** tab picks an owned infusion, or None, from one list. Above it, always in sight while the list scrolls, **Both hands**, **Right hand** and **Left hand** choose which weapons of the class you play get it; it opens on both. Each row says which hand wears it. Your fighter wears it at once, in practice, the hub and matches. Other players do not see it yet.
- Forging happens at the **forge** in the hub ([ADR 0193](../decisions/0193-hub-stations.md)): walk up to it and press **E**. Choose an infusion, whose price in Materials stands beside it, and press **Forge**. Below the list is what it made, or how many Materials are missing.

Without an account or Materials, to try one on your own fighter in practice, add `?glow=<id>` for both hands, or `?glow=<right>,<left>`, from the seventeen infusions: `glow-whetstone-gleam`, `glow-ember-temper`, `glow-adders-weep`, `glow-ashen-shroud`, `glow-rime-whisper`, `glow-scrivened-steel`, `glow-hoarfrost-creep`, `glow-cinder-fissure`, `glow-crimson-oath`, `glow-thunder-vein`, `glow-levin-edge`, `glow-geodeheart`, `glow-wandering-moons`, `glow-pale-procession`, `glow-hollow-star`, `glow-starless-maw`, `glow-vigil-dawn`. For example, `http://127.0.0.1:8000/?glow=glow-crimson-oath,glow-rime-whisper` as a Nightblade. The VFX lab also works: add `&glow=...` to `?vfxlab=...`. Natively, set `ARENA_GLOW` to the same value. What to look for on each, in both builds, is scenario 144.

## Armor on trial

No armor is in the game yet. To see the Gladiator's starting set on every human fighter and hub character, add `?gear=gladiator`; the Nightblade's, Hushed Hide, is `?gear=nightblade` and fits only the human female so far ([ADR 0208](../decisions/0208-shoulder-guards-follow-the-arm.md)); the Sunwarden's, Ashen Penitent, is `?gear=sunwarden` and fits both human bodies ([ADR 0218](../decisions/0218-mail-a-brow-band-and-the-hammer.md)); the Tidesinger's, Tidewarden, is `?gear=tidesinger` and fits both human bodies ([ADR 0227](../decisions/0227-plates-that-turn-about-their-own-place.md)); natively set `ARENA_GEAR` to the same. Words after a comma change it: `gladiator-chest` alone puts on one piece, `-head` hides a slot, `@1` dresses only that fighter. For example, `?gear=gladiator,-head`. A player hides slots at the mirror (Appearance, tab Outfit); `/dev/mirror.html?gear=gladiator&hide=head` in `npm run dev` shows that window alone. The slots are `head`, `shoulders`, `chest`, `shirt`, `wrists`, `hands`, `waist`, `legs` and `feet`. Hushed Hide's lowered hood belongs to `chest`: with it, long hair is tucked into the hood and sheathed daggers lie over it; with `-chest` the hair is whole and the daggers lie on the back as before.

## Inventory, bags and the Character window

The Inventory window (**I**, [ADR 0153](../decisions/0153-inventory-tabs-bags-and-character-window.md), [ADR 0192](../decisions/0192-one-home-for-each-thing.md)) has three tabs, with your Marks, Glory and Materials under every one:
- **Bags:** your dyes and banners in a scrolling grid of 120 square slots. Drag an item to another slot to move it, or onto another item to swap them; held at the top or bottom edge, it scrolls the bags. From the keyboard, Enter picks an item up, the arrow keys choose a slot, Enter puts it there and Escape puts it back. The arrangement is kept per account in this browser; a new item takes the first empty slot. **Drop rates** opens the published chances.
- **Infusions:** above.
- **Titles:** each row shows your name with that title; choose one, or None. Titles show above your head, never on unit frames.

The **Character** window (**U**, the launcher's **U** or `/character`) shows your name with its title, your class in a dropdown, its **Stats** and **Class guide** in tabs, and your level. It is the only place a class is chosen; **Change** in Play, the custom lobby and a challenge opens it with the list open. Your ranked standing in each bracket is in the Play window, under **Queue → Ranked**.

Without a door, `npm run dev` and http://127.0.0.1:8000/dev/inventory.html show both windows over a fixture door (`?tab=bags|infusions|titles`, `?character`, `?character=guide`, `?guide=<class id>`, `?empty`).

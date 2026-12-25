# ADR 0194: The Proving Ground, a testing zone in the browser, and the admin panel

Date: 2026-12-24. Status: accepted in principle at the user's request 2026-12-24; result pending the user's review.

## Context

The user: "I want a debug/admin panel more advanced with more features to help me test. Map editor should move here. Create a testing zone with training dummies with exact dimensions on the floor as any ranges - grids, etc, shapes spells can take to assist with positional debugging."

Testing needs what a match must never allow: no cooldowns, set health, teleports, time that stops. The practice arena already runs the real rules in the browser with no server.

## Decision

- **The zone is a local world.** `Arena::testing_zone` runs the hub's rules (units come and go, no rounds) with a private `sandbox` field. Every switch checks that field, and only this constructor sets it. The world server never calls it. No message, server command, protocol version or rules version is added, and a server's arena refuses every switch.
- **It opens in place of the practice round** and closes in the frame a match or hub world stands, when practice is reset to a team size, or when the map editor opens. A hub world is left on the way in; a match is not. The practice arena is never drawn between the two (the user, 2026-12-25: "you see the practice arena before you enter the test zone"): the engine keeps the request and opens the zone in the frame the hub's connection ends. It drops the request when the panel closes, another world or match comes first, or five seconds pass. Leave goes back to the hub when the zone was entered from there, and the zone stands until the hub does; should the hub not answer, the zone stays and a second Leave ends in the arena.
- **Places are data, sizes are not.** `assets/data/proving.toml` holds the floor, the units, the obstacles and the spots. Range rings, the dummies on them, circles, cones and lanes come from the offered classes' own ability data, so a retuned ability moves its mark.
- **The floor is a technical drawing**, at the user's wish ("literal mathematical drawing on the ground, grids, etc everything in the plan literally on the ground"): coordinates, a protractor, dimension lines, every station's rule and the abilities behind each range and shape, all worked out from the data. Tests keep its words legible and clear of each other and of every line. The dummies on the rings are named on the floor, so their plates show only when targeted or pointed at.
- **Calm by default.** The user, 2026-12-25, of the first version with everything drawn at once on dark stone: "can we remove the textures, I was fine without that. and find other ways to make it less busy?" The ground, pillar, wall and ledge are now plain matte colours at every setting. Basic, the default, shows quiet 5 m lines, numbers on the axes, each range with its distance once, every shape's outline and one name for each station, in one neutral colour and one accent. The 1 m lines follow the player; a station's measures, rule and ability names appear as the player comes near. Full shows every mark at once, and Off none. Unit backs are off until asked for. The choice lasts until the page is reloaded.
- **No word touches a line**, in Basic and Full (the user, 2026-12-25: "I don't like the numbers overlapping with a line"). Each label takes the nearest clear floor about its place (`proving/arrange.rs`); a ring's distance stays within 1.9 m of its dummy and out from behind it as seen on arrival. Where no floor is clear the line is broken under the word, and whole again while that word is hidden. A shape's outline is never broken. Dummies and measures do not move.
- **Marks are worked out per pixel.** One mesh of flat quads and one shader (`proving/ink.wesl`) draw the grid, outlines and lettering from distances in metres. Lines fade out as they get thinner than a pixel, so there is no moiré. The lettering is made in code; there is no font or texture asset. An outline lies inside its shape: its outer side is the edge.
- **Overlays ask the rules.** `Arena::preview` runs the cast's own placement and area code without casting. The melee arc, sight lines and collision edges come from the same functions the rules use. Tests cast real spells at units 20 mm inside and outside the drawn edge.
- **Overlays and unit readouts are off in every live match**, for admins too: exact ranges, hit bodies and sight lines are an unfair advantage. Custom lobbies would be fair, but the game server does not tell the client whether a match was queued or custom, so they are off there as well. They work in the Proving Ground, practice and the hub. The engine decides this, not the page.
- **A unit's back** is drawn as wide as the rule for abilities used from behind says (`area::behind`), and the panel can turn a unit to or from the player.
- **A unit is measured at its middle**, as the rules do. The Hit bodies overlay marks that point.
- **Time** is Bevy's virtual clock: paused, slowed, or advanced by one tick. It is put back when the zone closes.
- **One panel** (`features/admin`) holds the zone, the player's and units' switches, overlays, readouts, the map editor and diagnostics. It has the map editor's gate: admins, and anyone on the local authoring server. It opens from the Escape menu and a key (`\` by default). The menu loses Map editor and Toggle diagnostics.
- **Nothing runs when it is closed.** The engine reports only while the panel is open, ten times a second, and draws nothing until an overlay is on.

## Consequences

- The gate is for tidiness, not security: someone who edits the page can open the zone, and reaches only their own browser.
- In the hub overlays draw what the client was already sent and nothing hidden from it, at its predicted places.
- An engine built by someone else can draw what it likes. What a client may know is the server's to limit, as before.
- The zone tests rules, looks and feel. It does not test the network: latency, prediction and the server's checks need a match.

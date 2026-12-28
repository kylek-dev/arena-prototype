# UI review: match history, ranked, rewards and stat points

2026-12-11: **pending human review.** Rewards, rank changes and party drops in game (scenario 75, [ADR 0090](../decisions/0090-rewards-and-loot.md) as amended): notices under the queue bar as rewards and rating changes arrive, chat lines for each, a party member's drop told to the party, the in-game Inventory window (I) with ranked standings, a new-item marker on the I button, and the admin `/preview` command. Also, at the user's request the same day: the Play window's Queue tab restyled (square bracket rows with the size, who may queue and the standing, placement squares), the match-ready window in the stone frame with a textured countdown bar, square accept markers and flat buttons, and no one-edge coloured stripes anywhere (Play window, match history, spectator team heads, inventory, settings tabs). The agent ran the unit and UI tests; no browser was launched and no rendered pass is claimed.

2026-12-10: **pending human review.** Rewards and loot (scenario 74, [ADR 0090](../decisions/0090-rewards-and-loot.md)). The scoreboard's Rewards panel (experience bar, currencies, bonuses, the drop in its rarity's colour, a bigger moment for epic and legendary) and the account menu's Inventory dialog with the published drop rates.

2026-12-10: **pending human review.** Ranked (scenario 73, [ADR 0089](../decisions/0089-ranked-ratings-tiers-and-queues.md)). An Unranked/Ranked switch in the Play window's Queue tab with each bracket's tier, division and points; the scoreboard's rating change line; ranked matches in the match history; guests see ranked closed.

2026-12-10: **pending human review.** Match history (scenario 72, [ADR 0088](../decisions/0088-match-results-and-history.md)). **Match history…** in the launcher page's account menu lists the account's last 50 matches: result, mode, opponents, length and when, each opening into both teams' scoreboards.

2026-12-21: **built, pending the user's look.** Stat points in the Character window ([ADR 0168](../decisions/0168-stat-points.md)). To look at:
- the Stats section (**U**), between the level and the ranked rows: four sliders (the user's request, 2026-12-21, in place of buttons), each a slim (6 px, the user's request) textured bar in the stat's colour (blue for cast speed, red for critical strikes, violet for Ruin, grey for defense) with a square handle, its points and one line on what they do;
- the points left and **Reset to default** under them; with no points left, raising one slider lowers the others, the largest first, and dragging back returns their points;
- critical strikes in the combat text: the number of a critical strike or heal of yours is larger (36 px against 24), bold, outlined and popping in, red-orange for damage and green for healing;
- the section as a guest, under the log-in line; the note during a match;
- whether the window still fits at your interface scale.
Automated tests only: no browser was run, so nothing here has been seen rendered. The checks are BROWSER.md item 102.

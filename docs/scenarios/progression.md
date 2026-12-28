# Scenarios: match history, ranked, rewards and stat points

### Scenario 72

72. **Match history (pending human review, [ADR 0088](../decisions/0088-match-results-and-history.md)):** with the local Compose stack rebuilt (world and door, with `matches-db` running) and two accounts logged in, in two browsers. Check:
    - **Empty.** On the launcher page, the account menu has **Match history…** above **Change name…**. Before any match it says "No matches yet".
    - **A result.** Queue both into a 1v1 and play it to the end. Reopen **Match history…** in each browser: one row each, **Victory** with a green-tinted border for the winner and **Defeat** with a red-tinted border for the loser. Each row shows "1v1 · Queue", "vs" the other's handle, the match's length (`m:ss`) and "Just now".
    - **The scoreboard.** Opening a row shows **Your team** and **Opponents** with damage, healing, damage taken and kills. Your own line is gold, and the numbers match the end-of-match scoreboard.
    - **Closed tabs.** Close both tabs during a second match, let it run out (or a teammate finish it), then log in again: it is in the history.
    - **Guests.** A match played as a guest is not in anyone's history. A logged-in player's match against a guest shows the guest's `Guest#NNNN`.
    - **A custom match and a challenge** show "Custom" and "Challenge".
    - **Deleting.** Delete the second account: the first account's row for their match still shows, with "Unknown player" in place of the deleted one.
    - **Layout.** Check 800×600, 1280×720 and phone width: the rows fit, and on a narrow window the opponents and time are hidden.

### Scenario 73

73. **Ranked (pending human review, [ADR 0089](../decisions/0089-ranked-ratings-tiers-and-queues.md)):** with the local Compose stack rebuilt (world and door) and two accounts logged in, in two browsers. Check:
    - **The switch.** The Play window's Queue tab has **Unranked** and **Ranked**. Ranked says "Preseason", and each bracket's row has "Unrated" with five empty placement squares, later its tier and points and the matches won and lost.
    - **Guests.** As a guest, the ranked buttons are disabled and say "Log in from the launcher to play ranked."; Unranked works as before. A party with a guest in it is refused ranked with "Everyone in the party must be logged in to play ranked."
    - **A ranked match.** Queue both for Ranked 1v1: they meet, and the queue bar says "In queue · Ranked 1v1". Play to the end. Within about 10 s the scoreboard shows "Ranked 1v1: Placement match 1 of 5 played." and **Queue again** queues ranked again.
    - **Placements.** After the fifth ranked 1v1, the scoreboard says "Placed in … with … points." and the Ranked button shows the tier, division and points. After a sixth, it shows the change ("+20 points · …"). With only these two accounts, each requeue after a lopsided result waits a little longer (about 7 s after the first match) but never more than 45 s.
    - **Match history** marks ranked matches "Ranked" with "Placement 2 of 5", "Placed: …" or "+18".
    - **Leaving.** Leave a ranked match before it ends (close the tab, or Leave). The leaver's history shows a loss. Ranked is then refused for 5 minutes ("You left a ranked match…"), while unranked queues work.
    - **2v2 and 3v3.** Each bracket's standing is separate. With four or more accounts, a premade pair meets another pair if one queues within 90 s.
    - **`/queue ranked 2v2`** in chat queues ranked.
    - **Layout.** Check the Play window at 800×600 and 1280×720: the switch and the standings fit under the buttons.

### Scenario 74

74. **Rewards and loot (pending human review, [ADR 0090](../decisions/0090-rewards-and-loot.md)):** with the local Compose stack rebuilt (world and door, and the new `economy-db`) and two accounts logged in, in two browsers. Check:
    - **The rewards panel.** Play a queue 1v1 (ranked or not) for at least 15 seconds to the end. Within about 10 s the scoreboard shows a **Rewards** panel under the table: the experience bar with "Level 1 · 350 / 1,000" for the day's first win, "+350 experience", "+140 Marks", "First win of the day", and in ranked "+30 Glory". The loser sees "+100 experience" and "+20 Marks".
    - **Drops.** Within six matches each player gets a drop, framed in its rarity's colour ("Common title: …"). An epic or legendary one says "Epic drop" or "Legendary drop", with a larger name and a burst of light; with reduced motion on, no movement. A duplicate says "Duplicate: +… Materials". Only titles and infusions drop (scenario 143)
    - **No pay.** A match shorter than 15 seconds, a challenge, a custom match, a guest and a leaver get no Rewards panel.
    - **Inventory.** The in-game **Inventory** window (scenario 75) shows the level, Marks, Glory (with "… / 1,000 this week"), Materials, the items in the tab of their kind, and **Drop rates** in the bags with the player's own epic chance.
    - **Paid once.** A door restart after a match does not pay it again (the history and the inventory agree).
    - **Layout.** Check the scoreboard at 800×600, 1280×720 and phone width: the rewards panel fits (one column on a narrow window) and the buttons stay visible.

### Scenario 75

75. **Rewards, rank changes and party drops in game (pending human review, [ADR 0090](../decisions/0090-rewards-and-loot.md) as amended 2026-12-11):** with the local Compose stack rebuilt (world and door) and two accounts logged in, in two browsers. Check:
    - **Preview first (admin account).** Type `/preview all`: three notices stack under the queue bar ("Match rewards · Preview" with a legendary drop's burst, "Ranked 1v1 · Preview" with "+22 points · Up to Vanguard II (1412).", "Party · Preview"), and the chat shows the same lines ending "(preview)". Try `/preview loot common`, `/preview loot rare dup`, `/preview loot none`, `/preview rank placement`, `/preview rank down` and `/preview party epic`. Each notice goes by itself after a few seconds, or with its ×. On the other (non-admin) account, `/preview` is an unknown command.
    - **A real match.** Queue both into a 1v1 that lasts at least 15 seconds and leave the scoreboard at once. Within about 10 seconds the winner sees a "Match rewards" notice and, in ranked, a "Ranked 1v1" notice; the chat says "Rewards: …" and "Ranked 1v1: …". Staying on the scoreboard instead shows its Rewards panel and no notice, but the chat lines still come.
    - **A drop.** When a player gets a drop, the **I** button gets a small square at its corner; opening the window (the **I** button, the **I** key or `/inventory`) clears it and lists the item.
    - **A party member's drop** needs a party in the same match, so a 2v2 or 3v3 with four or more players: the other members see "… received … (… …)." in chat and a short "Party" notice; players outside the party, and anyone who blocked the dropper, see nothing. Until then, `/preview party` shows how it looks.
    - **The Inventory window** opens in the window dock beside the others, in tabs (Bags, Infusions, Titles) over the level and currencies; the bags have the drop rates. Each bracket's tier and points, or placements, with wins and losses, are in the **Play** window's ranked queue (ADR 0192). A guest is asked to log in. The launcher page's account menu no longer has **Inventory…**.
    - **Keys.** Settings → Keybindings → Interface lists **Inventory** on **I** and **Character** on **U**; Escape closes the windows.
    - **Layout.** At 800×600 and 1280×720 the notices fit under the queue bar and do not cover the action bars.

### Scenario 106

106. **Stat points (pending human review, [ADR 0168](../decisions/0168-stat-points.md), docs/UI-REVIEW.md, the user's request of 2026-12-21):** rebuild the client (`./scripts/build-web.sh`), the front door and the world server together (protocol 57). Open the Character window (**U**), as a guest and logged in: the Stats section names your class and has 10 points in each of Cast speed, Critical strike and Defense, none in Damage, 0 of 30 left. Drag each slider, and move it with Tab and the arrow keys: raising one with no points left takes from the others, the largest first, dragging back in the same drag returns them, lowering one leaves points to spend, and each row says what its points do. In a fight, a critical strike or heal shows its number large and bold in the combat text, and "critically hits" or "critically heals" in the combat log. With 30 points in Damage, hits and pulses read 15% higher and heals the same. In practice, put 30 points in Cast speed with a caster: the round goes on, the spell's tooltip shows a shorter cast time, its cast bar runs as long as the tooltip says, and the global cooldown sweep is a little shorter; the spell's sound, glow and character animation still end with the cast. Choose another class: it has its own build. Reload: both are kept. In the hub, a change applies within about half a second, also after a class change. In a match, the section says that changes apply from the next match, and nothing changes in this one.

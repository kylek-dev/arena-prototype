# Human UI review

This page is an index: write nothing here but a line for a new file ([ADR 0212](decisions/0212-documents-by-topic.md)).

**A new entry goes at the end of its topic's file**, starting with its date and state (`2027-01-04: **pending human review.** …`). A verdict changes the entry it is about. The user's approval of many entries at once goes into `ui-review/approvals.md`, naming the entries or the date it covers.

What waits for the user: `grep -rn "pending" docs/ui-review --include=*.md`, except in [ui-review/2026-11.md](ui-review/2026-11.md). That file is all of November 2026 in its old order, because its approvals close "every entry above".

| Topic | File |
| --- | --- |
| Combat and rules on screen | [ui-review/combat.md](ui-review/combat.md) |
| HUD, frames, bars, tooltips | [ui-review/hud.md](ui-review/hud.md) |
| Windows, menus, settings | [ui-review/windows.md](ui-review/windows.md) |
| Match history, ranked, rewards, stat points | [ui-review/progression.md](ui-review/progression.md) |
| Bodies, skins | [ui-review/characters.md](ui-review/characters.md) |
| Infusions | [ui-review/infusions.md](ui-review/infusions.md) |
| The hub | [ui-review/hub.md](ui-review/hub.md) |
| Sound | [ui-review/sound.md](ui-review/sound.md) |
| Icons of several classes | [ui-review/icons.md](ui-review/icons.md) |
| A class: icons, looks, moves, tooltips | [Bloodbinder](ui-review/class-bloodbinder.md), [Gladiator](ui-review/class-gladiator.md), [Necromancer](ui-review/class-necromancer.md), [Nightblade](ui-review/class-nightblade.md), [PlagueDoctor](ui-review/class-plaguedoctor.md), [Riftcaller](ui-review/class-riftcaller.md), [Sunwarden](ui-review/class-sunwarden.md), [Tidesinger](ui-review/class-tidesinger.md), [Wildkeeper](ui-review/class-wildkeeper.md) |

# Improvement Backlog

Low-friction inbox for the self-improving iteration loop (`.agents/skills/iterate-game/SKILL.md`).
Drop one-line notes here while playtesting instead of nitpicking in chat; the loop triages
and works through items onto isolated branches (`auto/<slug>`) and opens PRs targeting
`main` (or stacked parent `auto/*` branches).

Source roadmap and full issue definitions remain in [ROADMAP.md](ROADMAP.md) and `planning/issues/`.

## Playtest Inbox (User Notes — Highest Priority)

<!-- Add raw one-line observations below while playing, each as an unchecked
checkbox item with its lane, for example "(Lane B) Camera feels too close
after jumping near pillars." or "(Lane A) Reconnecting twice within 5s leaves
opponent nameplate stuck greyed out." (illustrations only, not reported bugs).
-->

## Where notes are

This page is an index ([ADR 0212](../docs/decisions/0212-documents-by-topic.md)). **New notes go into a file of their own**, `planning/backlog/YYYY-MM-DD-topic.md`, a file for each batch of notes: `# Backlog: …`, then a checkbox a note with its lane, `- [ ] (Lane B) …`. Tick a note in the file it is in.

Open notes: `grep -rn -- "- \[ \]" planning/backlog`.

| Notes | File |
| --- | --- |
| Playtest of 2026-12-18: hub, teleports, Nightblade, weapon sounds | [backlog/2026-12-18-playtest.md](backlog/2026-12-18-playtest.md) |
| Class kits and the user's decisions on them, 2026-12-12 on | [backlog/2026-12-12-class-kits.md](backlog/2026-12-12-class-kits.md) |
| Effects, buffs and debuffs, 2026-11-30 | [backlog/2026-11-30-effects.md](backlog/2026-11-30-effects.md) |
| Interface, 2026-11-29 | [backlog/2026-11-29-interface.md](backlog/2026-11-29-interface.md) |
| Playtest of 2026-11-28 | [backlog/2026-11-28-playtest.md](backlog/2026-11-28-playtest.md) |
| Launcher page and hub, 2026-11-26 | [backlog/2026-11-26-launcher-and-hub.md](backlog/2026-11-26-launcher-and-hub.md) |
| Chat, friends and menus, 2026-11-25 | [backlog/2026-11-25-chat-and-menus.md](backlog/2026-11-25-chat-and-menus.md) |
| Lane A and Lane B queues | [backlog/queues.md](backlog/queues.md) |
| Completed by the loop in November 2026 | [backlog/completed-2026-11.md](backlog/completed-2026-11.md) |

# Browser development

**Human UI review: verified and approved by the user on 2026-11-21 for all implemented UI changes through ADR 0048 (superseding the 2026-11-08 approval and all subsequent pending UI reviews).** See [review record](UI-REVIEW.md). Earlier pending-review statements below are historical and superseded by that confirmation; the manual scenarios remain a regression checklist. Browser/device details, individual console results and performance measurements were not supplied.

This is a local solo practice scene. Start the original Rust headless example with `cargo run -p arena-headless`, or build the browser client below. The player defaults to the animated Quaternius female human when its curated sources are installed; otherwise it uses a procedural fallback without credentials. See [character setup](browser/character.md#quaternius-default-female-2026-11-14) and [asset provenance](../assets/README.md) before redistributing binary art. Rebuild the complete client after changing character sources.

This page is an index: write nothing here but a line for a new file ([ADR 0212](decisions/0212-documents-by-topic.md)).

| To read about | File |
| --- | --- |
| Build, the quick build, live data, controls, how the page behaves | [browser/play.md](browser/play.md) |
| Graphics quality, lighting, surface textures | [browser/graphics.md](browser/graphics.md) |
| Sound | [browser/sound.md](browser/sound.md) |
| Infusions, armor on trial, Inventory and Character window | [browser/gear.md](browser/gear.md) |
| Admin panel, Proving Ground, map editor | [browser/tools.md](browser/tools.md) |
| Automated checks, manual review, Playwright, measuring | [browser/checks.md](browser/checks.md) |
| Character models and their builds | [browser/character.md](browser/character.md) |

## Review scenarios

What a person tries in the browser, by topic. **A new one goes at the end of its topic's file** under a heading with its name and date (`### Fog in the crypt (2027-01-04)`), without a number: numbers given on parallel branches collided. Topics without a file yet, such as another class, get one (`class-sunwarden.md`). The old numbers stay; find one with `grep -rn "Scenario 85$" docs/scenarios`.

| Topic | File | Numbers |
| --- | --- | --- |
| The basics every release needs | [scenarios/core.md](scenarios/core.md) | 1–8, 11 |
| Combat and rules | [scenarios/combat.md](scenarios/combat.md) | 12, 37–38, 47, 78, 80, 83, 93–96, 99, 104, 126, 133 |
| HUD, frames, bars, tooltips | [scenarios/hud.md](scenarios/hud.md) | 9–10, 13, 34, 39, 41–46, 48–50, 77, 79, 81–82, 85, 105, 144–146, 150 |
| Windows, menus, settings | [scenarios/windows.md](scenarios/windows.md) | 20–22, 24, 32–33, 40, 76, 119, 122–125, 128–129, 134, 143 |
| Accounts, friends, chat, parties, launcher | [scenarios/online.md](scenarios/online.md) | 14–16, 18–19, 23, 25, 27–28, 31, 36, 151 |
| Match history, ranked, rewards, stat points | [scenarios/progression.md](scenarios/progression.md) | 72–75, 106 |
| Bodies, hair, skins, movement | [scenarios/characters.md](scenarios/characters.md) | 87–88, 97–98, 100, 109–112, 114–118, 121, 130–132, 149, 156, 166–167 |
| Infusions | [scenarios/infusions.md](scenarios/infusions.md) | 120, 127, 138, 144, 152 |
| The hub | [scenarios/hub.md](scenarios/hub.md) | 29–30, 35, 51–71, 84, 101–102, 107–108, 113, 135, 137, 163 |
| Arena maps, map editor, Proving Ground | [scenarios/maps.md](scenarios/maps.md) | 17, 26, 136, 147, 153 |
| Sound | [scenarios/sound.md](scenarios/sound.md) | 89, 139–140 |
| Riftcaller | [scenarios/class-riftcaller.md](scenarios/class-riftcaller.md) | 86, 90–92 |
| Bloodbinder | [scenarios/class-bloodbinder.md](scenarios/class-bloodbinder.md) | 103, 141–142 |
| Nightblade | [scenarios/class-nightblade.md](scenarios/class-nightblade.md) | 148 |
| Gladiator | [scenarios/class-gladiator.md](scenarios/class-gladiator.md) | 154 |
| Sunwarden | [scenarios/class-sunwarden.md](scenarios/class-sunwarden.md) | 155 |
| Necromancer | [scenarios/class-necromancer.md](scenarios/class-necromancer.md) | 164–165 |
| Tidesinger | [scenarios/class-tidesinger.md](scenarios/class-tidesinger.md) | |

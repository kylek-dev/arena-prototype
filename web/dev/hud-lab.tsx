/**
 * Dev-only lab for the whole HUD (ADR 0202): `npm run dev`, then open
 * http://127.0.0.1:8000/dev/hud.html. The real page over a made-up 3v3 at
 * its busiest (every cast bar, both aura rows, diminishing returns, a pet,
 * a lockout, one enemy unseen), without the engine. `?class=` picks the
 * player's class, `?edit` opens the layout editor (`&frame=opponents`
 * and `&part=dr` select in it), `?scale=0.6` to 1.6 is the interface scale,
 * `?held` stuns the player, `?calm` a match with nobody fighting, and `?config=` a saved configuration, as
 * JSON or the path of a file with it. `?bg=` is a picture behind it, and
 * `?show=` adds rarer parts, comma separated (hud-scenes.ts): slots, clock
 * (warning), prep, countdown, result, reconnect, queue, ready, invite,
 * notices, error, log, recap, board, spectate, loading, debug, perf, chat,
 * unitmenu, plates (own effects on nameplates), marks, quick, lobby, menu, launcher (account), creator, save.
 * Not part of the production build (vite.config.ts lists its pages).
 */
import "../src/app/fonts";
import "@radix-ui/themes/styles.css";
import "../src/styles/global.css";
import { createRoot } from "react-dom/client";
import { App } from "../src/app/App";
import { adaptSnapshot } from "../src/bridge/snapshot";
import { defaultConfig, switchClassBars, validateConfig } from "../src/domain/preferences/schema";
import { CLASSES, SPELLS, UNITS } from "../src/generated/spells.js";
import { config, updateConfig } from "../src/state/config";
import { selectedPart } from "../src/state/frame-parts";
import { matchQueue } from "../src/state/network";
import { fakeQueue } from "../../tests/ui/fake-queue";
import { prematch } from "../src/state/session";
import { scene, stage } from "./hud-scenes";
import { engine, focus, nameplateScene, selectedLayout, setMode } from "../src/state/session";

const query = new URLSearchParams(location.search);
const show = new Set((query.get("show") ?? "").split(","));
const calm = query.has("calm");
const playing = CLASSES.find((row) => row.id === (query.get("class") ?? "nightblade"))!;
const kit = (id: string) => CLASSES.find((row) => row.id === id)!;
const seats = [playing, kit("riftcaller"), kit("tidesinger"), kit("necromancer"), kit("sunwarden"), kit("nightblade")];

/** The first spells of the data with an effect like this. */
const having = (type: string) => SPELLS.filter((s) => s.effects.some((e) => e.type === type));
const stun = SPELLS.find((s) => s.effects.some((e) => e.type === "ApplyCC" && e.category === "Stun"))!;
const aura = (spell: string, kind: string, debuff: boolean, left: number, control: string | null = null) => ({
  spell,
  kind,
  control,
  debuff,
  remainingTicks: left * 30,
  durationTicks: Math.max(left, 18) * 30,
  amount: 0,
  caster: "Player",
  dispel: null,
});
const dots = having("DamageOverTime").slice(0, 4);
const hots = having("HealOverTime").slice(0, 4);
const debuffs = (n: number) => dots.slice(0, n).map((s, i) => aura(s.id, "damageOverTime", true, 6 + i * 3));
const buffs = (n: number) => hots.slice(0, n).map((s, i) => aura(s.id, "healOverTime", false, 5 + i * 4));
const held = aura(stun.id, "control", true, 4, "stun");
const cast = (left: number) => ({ spell: "rift_bolt", remainingTicks: left, totalTicks: 45 });
const health = [0.72, 0.41, 0.93, 0.66, 0.18, 0.8];

const fighters = seats.map((row, actor) => ({
  actor,
  tag: actor === 0 ? "Player" : actor % 2 === 0 ? `Team${actor / 2}` : `Opponent${(actor + 1) / 2}`,
  class: row.index,
  x: actor * 900,
  z: actor * 700,
  health: Math.round(row.healthPool * (calm ? 1 : health[actor])),
  resource: Math.round(row.resources[0].max * 0.6),
  resources: row.resources.map((r, i) => Math.round(r.max * (i ? 0.4 : 0.6))),
  gcdRemaining: 0,
  lockoutRemaining: 0,
  lockoutSchool: null,
  cast: calm || actor === 5 ? null : cast(28 - actor * 4),
  auras: calm
    ? []
    : actor === 0
      ? [...(query.has("held") ? [held] : []), ...debuffs(3), ...buffs(4)]
      : actor === 5
        ? []
        : [...(actor === 3 ? [held] : []), ...debuffs(3), ...buffs(actor === 1 ? 4 : 2)],
  dr:
    calm || actor % 2 === 0
      ? []
      : [
          { category: "stun", next: 50, ms: 14_000 },
          { category: "fear", next: 25, ms: 6_000 },
          { category: "root", next: 0, ms: 17_000 },
        ].slice(0, actor === 5 ? 1 : 3),
  castTarget: 0,
  connected: true,
  inCombat: actor === 5 ? null : !calm && actor !== 2,
  ...(actor === 5 ? { hidden: true } : {}),
}));
if (!calm && fighters[1].cast) fighters[1].castTarget = 0;

const summon = UNITS.find((row) => row.regrowMs === undefined && !row.untargetable)!;
const plates = [
  ["Opponent1", 0.52, 0.4],
  ["Opponent2", 0.55, 0.415],
  ["Team1", 0.44, 0.52],
  ["Team2", 0.4, 0.44],
].map(([tag, x, y]) => ({ tag, x, y, metre: 0.06 }));

const { actor: _actor, tag: _tag, dr: _dr, castTarget: _aimed, connected: _on, ...player } = fighters[0];
const { actor: _a, tag: _t, dr: _d, castTarget: _c, connected: _o, ...target } = fighters[1];
const raw = {
  startup: { phase: "ready", ready: true, pending: 0, timedOut: false },
  spectating: false,
  hub: false,
  spectatorFollow: null,
  teamSize: 3,
  selectedActor: 1,
  selected: true,
  selectedPlayer: false,
  aiming: null,
  hoveredUnit: calm ? null : "Opponent2",
  roster: fighters,
  tick: 5400,
  frames: 500,
  player: { ...player, yaw: 0, buffered: null, inCombat: !calm },
  target,
  distance: 5,
  range: 6,
  cooldown: 0,
  attackStatus: "Ready",
  feedback: "",
  won: false,
  roundResult: null,
  scoreboard: null,
  maxRoundTicks: 36_000,
  preparationTicks: 0,
  tickRate: 30,
  camera: { yaw: 0, pitch: 0.6, distance: 9 },
  character: { status: "ready" },
  maxHealth: playing.healthPool,
  maxResource: playing.resources[0].max,
  resourceKinds: playing.resources.map(({ id, max }) => ({ id, max })),
  pulse: { damage: 900, range: 6, cooldown: 1 },
  nameplates: plates,
  summons: calm
    ? []
    : [6, 8].map((actor) => ({
        actor,
        owner: 0,
        tag: `Summon${actor}`,
        kind: summon.id,
        companion: false,
        order: "Attack",
        health: Math.round(summon.maxHealth * 0.7),
        maxHealth: summon.maxHealth,
        regrowMs: 0,
        untargetable: false,
        x: 0,
        z: 0,
      })),
  ownPlate: { x: 0.5, y: 0.55, metre: 0.06 },
  combatText: [],
  castEnds: [],
  combatLog: [],
};

const picture = query.get("bg");
document.getElementById("arena")!.remove();
document.body.style.background = picture
  ? `center / cover url("${picture}")`
  : "linear-gradient(180deg, #3b4657, #59606a 45%, #6d675c 60%, #4b463f)";

const named = query.get("config");
const saved = named?.startsWith("/") ? await (await fetch(named)).text() : named;
prematch.set(false);
updateConfig(() => {
  const base = saved ? validateConfig(JSON.parse(saved)) : defaultConfig();
  return { ...switchClassBars(base, playing.id), uiScale: Number(query.get("scale") ?? base.uiScale) };
});
if (show.has("perf"))
  updateConfig((c) => ({
    ...c,
    frames: { ...c.frames, performance: { ...c.frames.performance, visible: true } },
  }));
const shown = adaptSnapshot(scene(show, raw, config(), playing.id));
engine.set(shown);
nameplateScene.set(shown);
focus.set(shown.roster![3].id);
// The chat box, over a door that answers from the test suite's fixture.
const door = fakeQueue();
matchQueue.set(door.queue);
door.queue.connect();
door.open();
for (const [from, text] of [
  ["Rook#0042", "pillar, then swap"],
  ["Ash#1200", "no trinket on the healer"],
])
  door.say({ type: "chat", from, admin: false, text, channel: "public" });
stage(show, shown, door, config());
createRoot(document.getElementById("overlay")!).render(<App />);
if (query.has("edit")) {
  setMode("layout");
  selectedLayout.set(query.get("frame"));
  if (query.has("part"))
    selectedPart.set({ frame: query.get("frame"), part: query.get("part") } as never);
}

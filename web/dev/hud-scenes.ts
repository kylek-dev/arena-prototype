/**
 * The HUD lab's rarer parts (web/dev/hud-lab.tsx, `?show=`): each scene
 * changes the made-up match or sets a store, so that every part of the HUD
 * can be looked at without the engine. Not part of the production build.
 */
import type { Snapshot } from "../src/bridge/snapshot";
import type { Config } from "../src/domain/preferences/schema";
import type { LinkState } from "../src/domain/network";
import { iconImage, SPELLS as LOOKS } from "../src/domain/abilities/catalog";
import { SPELLS, UNITS } from "../src/generated/spells.js";
import { browserAccount } from "../src/runtime/account";
import { accountService } from "../src/state/account";
import { characterKits, customizerVisible } from "../src/state/appearance";
import { requestChat } from "../src/state/chat";
import { castError } from "../src/runtime/cast-feedback";
import { combatLogPanel, observeCombatLog, openRecap } from "../src/runtime/combat-log";
import { diagnosticsVisible } from "../src/runtime/diagnostics";
import { nameplateNotice } from "../src/runtime/nameplate-feedback";
import { saveMessage } from "../src/state/config";
import { networkLink } from "../src/state/network";
import { addNotice, inventoryUnseen } from "../src/state/progress";
import {
  customLobbyVisible,
  engine,
  heldSlots,
  interaction,
  prematch,
  setPanel,
} from "../src/state/session";
import { createStore } from "../src/state/store";
import { openUnitMenu } from "../src/state/unit-menu";
import { captureMessage } from "../src/state/binding-capture";
import { playWindowVisible } from "../src/state/windows";
import { humanKit } from "../../tests/domain/kit-fixture";
import type { fakeQueue } from "../../tests/ui/fake-queue";

type Door = ReturnType<typeof fakeQueue>;
type Raw = Record<string, unknown> & { roster: { actor: number; tag: string }[] };

/** The spells of `config`'s bars, in slot order, that `classId` has. */
function placed(config: Config, classId: string) {
  const kit = new Set(
    SPELLS.filter((s) => s.class === classId || s.class === null || s.class === undefined).map(
      (s) => s.id as string,
    ),
  );
  return config.bars
    .flatMap((bar) => bar.slots)
    .map((slot) => slot.ability as string | null)
    .filter((id): id is string => id !== null && kit.has(id));
}

/** Every state an action slot has, one a slot from the first on. */
const SLOTS: Record<string, unknown>[] = [
  {},
  { cooldown: 7.4, maxCooldown: 12 },
  { cooldown: 68, maxCooldown: 90 },
  { charges: 1, maxCharges: 2, recharge: 6, maxRecharge: 15 },
  { charges: 2, maxCharges: 2 },
  { status: "Out of range" },
  { status: "Not enough resource" },
  { lockout: 2.6 },
  { proc: true },
  { modified: true },
  { cooldown: 0.6, maxCooldown: 1.5 },
];

/** The player's own effects at every point of their time, a spell with
 * stages among them, and another player's that no nameplate shows. */
const own = (spell: string, kind: string, left: number, lasts: number, more: object = {}) => ({
  spell,
  kind,
  control: null,
  debuff: kind !== "healOverTime" && kind !== "shield",
  remainingTicks: Math.round(left * 30) - 1,
  durationTicks: lasts * 30,
  caster: "Player",
  dispel: null,
  ...more,
});
const OWN_EFFECTS: Record<string, object[]> = {
  Opponent1: [
    own("hobble", "movement", 7, 8),
    own("slagburn", "damageOverTime", 9, 12),
    own("slagburn", "modifier", 9, 12),
    own("hollow_rend", "damageOverTime", 2.4, 12),
    own("clout", "control", 2.1, 4, { control: "stun" }),
    own("blight", "damageOverTime", 5, 18, { caster: "Team1" }),
  ],
  Opponent2: [
    own("soulwither", "damageOverTime", 2.8, 12),
    own("wasting_ague", "damageOverTime", 11, 12, { level: 2, count: 4 }),
  ],
  Team1: [
    own("vital_offering", "healOverTime", 1.6, 10),
    own("breakwater_veil", "shield", 6, 10, { amount: 2400 }),
  ],
  Team2: [own("vital_offering", "healOverTime", 8, 10)],
};

const companion = UNITS.find((row) => row.regrowMs !== undefined);

/** The match with what `show` asks of the snapshot. */
export function scene(show: ReadonlySet<string>, raw: object, config: Config, classId: string) {
  const next = { ...raw } as Raw;
  if (show.has("slots")) {
    const ids = placed(config, classId);
    next.spells = Object.fromEntries(
      SPELLS.filter((s) => s.class === classId || !s.class).map((s) => {
        const at = ids.indexOf(s.id);
        return [
          s.id,
          {
            cooldown: 0,
            maxCooldown: 0,
            lockout: 0,
            status: "Ready",
            cost: 0,
            range: 30,
            castTime: 0,
            power: 0,
            ...(at < 0 ? {} : SLOTS[at % (SLOTS.length + 3)]),
          },
        ];
      }),
    );
  }
  if (show.has("plates")) {
    next.roster = next.roster.map((unit) => ({
      ...unit,
      ...(OWN_EFFECTS[unit.tag] ? { auras: OWN_EFFECTS[unit.tag] } : {}),
    }));
    next.target = { ...(next.target as object), auras: OWN_EFFECTS.Opponent1 };
    // No spell has stages yet: one borrows three pictures.
    LOOKS.wasting_ague.levelIcons = ["wasting-ague", "plague-bell", "carrion-bloom"].map((name) =>
      iconImage(name),
    );
  }
  if (show.has("warning")) next.tick = 36_000 - 40 * 30;
  if (show.has("prep")) Object.assign(next, { preparationTicks: 900, tick: 520 });
  if (show.has("result")) Object.assign(next, { won: true, roundResult: "won" });
  // The end of a match: the page builds its scoreboard from the totals.
  if (show.has("board"))
    Object.assign(next, {
      won: true,
      roundResult: show.has("lost") ? "lost" : "won",
      scoreboard: next.roster.map(({ actor, tag }) => ({
        actor,
        tag,
        damageDone: 141_200 - actor * 21_300,
        damageTaken: 90_100 + actor * 7_700,
        healingDone: actor === 2 ? 188_400 : 9_400 * actor,
        healingReceived: 42_000 + actor * 5_100,
        killingBlows: actor === 0 ? 2 : actor % 2,
      })),
    });
  if (show.has("pet") && Array.isArray(next.summons))
    next.summons = next.summons.map((unit, i) =>
      i && companion
        ? {
            ...unit,
            kind: companion.id,
            order: "Heel",
            maxHealth: companion.maxHealth,
            regrowMs: 12_000,
            health: 0,
            companion: true,
          }
        : unit,
    );
  if (show.has("spectate")) 
    Object.assign(next, {
      spectating: true,
      spectatorFollow: 2,
      selected: false,
      selectedActor: null,
      selectedPlayer: false,
      summons: [],
      ownPlate: null,
    });
  if (show.has("loading"))
    next.startup = { phase: "assets", ready: false, pending: 4, timedOut: false, loaded: 30, total: 48 };
  return next;
}

const level = (into: number) => ({ level: 12, into, needed: 1300 });
const reward = (rarity: "rare" | "legendary") => ({
  type: "rewarded" as const,
  matchId: "00000000000000ab",
  experience: 450,
  before: level(400),
  after: level(850),
  marks: 45,
  glory: 20,
  materials: 0,
  firstWin: true,
  streak: 2,
  gloryCapped: false,
  wallet: { marks: 900, glory: 0, materials: 0, gloryThisWeek: 0, gloryCap: 1000 },
  drop: {
    id: "dye-moss",
    name: rarity === "rare" ? "Moss Dye" : "Thunder Vein",
    kind: "dye" as const,
    rarity,
    spell: null,
    duplicate: false,
  },
});

/** What `show` asks of the page's stores. */
export function stage(show: ReadonlySet<string>, shown: Snapshot, door: Door, config: Config) {
  const link = (state: Partial<LinkState>, status: object | null = null) =>
    networkLink.set({
      state: createStore({
        phase: "open",
        attempt: 0,
        ended: null,
        status: status && {
          phase: "playing",
          error: null,
          seat: 0,
          mapDiffers: false,
          rttMs: 42,
          inputMs: 60,
          delayMs: 80,
          snapshots: 100,
          underruns: 0,
          hashMismatches: 0,
          predictedTicks: 1,
          corrections: 0,
          lastCorrectionMm: null,
          queued: 1,
          queuedMin: 1,
          pace: 1,
          skippedInputs: 0,
          stepsPerSecond: 30,
          sentPerSecond: 30,
          tickRate: 30,
          ...status,
        },
        ...state,
      }),
      leave: () => {},
      join: () => {},
      remembered: () => null,
    } as unknown as ReturnType<typeof networkLink.get>);
  if (show.has("prep") || show.has("spectate") || show.has("match")) link({}, {});
  if (show.has("countdown")) link({}, { phase: "waiting", countdownMs: 4000 });
  if (show.has("reconnect")) link({ phase: "reconnecting", attempt: 2 });
  if (show.has("queue"))
    door.say({ type: "queued", mode: "2v2", waiting: 3, waited_ms: 65_000, expected_ms: 90_000 });
  if (show.has("ready"))
    door.say({ type: "ready_check", mode: "2v2", accepted: 2, total: 4, you: false, remaining_ms: 11_000 });
  if (show.has("invite")) door.say({ type: "invite", from: "Ash#1000", kind: "party", code: "K7P2QX" });
  if (show.has("notices")) {
    addNotice({ kind: "reward", reward: reward("legendary"), preview: false } as never);
    addNotice({
      kind: "rating",
      queue: "ranked_2v2",
      standing: "won",
      before: { mode: "2v2", points: 1450, tier: "vanguard", division: 2, played: 14, placementsLeft: 0 },
      after: { mode: "2v2", points: 1472, tier: "vanguard", division: 2, played: 15, placementsLeft: 0 },
      preview: false,
    } as never);
  }
  if (show.has("error")) {
    const say = () => {
      castError.set({ message: "Cooldown 2.4 s" });
      nameplateNotice.set({ message: "Enemy nameplates hidden" });
    };
    say();
    setInterval(say, 1000);
  }
  if (show.has("held")) heldSlots.set(new Set([config.bars[0].slots[0].id]));
  if (show.has("log") || show.has("recap") || show.has("board")) {
    const event = (id: number, tick: number, more: object) => ({ id, tick, ...more });
    const events = [
      event(1, 5200, { kind: "hit", actor: 0, target: 1, amount: 3100, source: "spell", spell: "rift_bolt" }),
      event(2, 5220, { kind: "hit", actor: 1, target: 0, amount: 2400, source: "spell", spell: "rift_bolt" }),
      event(3, 5250, { kind: "heal", actor: 2, target: 0, amount: 1900, source: "spell", spell: "mend" }),
      event(4, 5290, { kind: "hit", actor: 3, target: 0, amount: 5200, source: "spell", spell: "blight" }),
      event(5, 5330, { kind: "hit", actor: 1, target: 0, amount: 7400, source: "spell", spell: "rift_bolt" }),
      event(6, 5360, { kind: "died", actor: 0, killer: 1, source: "spell", spell: "rift_bolt", health: 7400 }),
    ];
    observeCombatLog({ ...shown, combatLog: events } as never);
    if (show.has("log")) combatLogPanel.set({ ...combatLogPanel.get(), open: true });
    if (show.has("recap")) openRecap(6);
  }
  if (show.has("board")) {
    link({}, { phase: "finished" });
    door.queue.state.set({ ...door.queue.state.get(), rewarded: reward("rare") } as never);
  }
  if (show.has("debug")) diagnosticsVisible.set(true);
  if (show.has("save")) saveMessage.set("Your settings could not be saved.");
  if (show.has("unitmenu"))
    openUnitMenu({
      kind: "unit",
      tag: "Team1",
      unitId: shown.roster![2].id,
      x: innerWidth * 0.3,
      y: innerHeight * 0.35,
    } as never);
  if (show.has("marks")) {
    inventoryUnseen.set(true);
    playWindowVisible.set(false);
  }
  if (show.has("chat")) {
    for (const [channel, from, text] of [
      ["team", "Quill#5150", "stun on the healer in 3"],
      ["match", "Hollowmere#7731", "good luck"],
    ])
      door.say({ type: "chat", from, admin: false, text, channel });
    door.say({ type: "whisper", from: "Ash#1200", to: null, text: "one more after this?" });
    setTimeout(() => requestChat("/w Ash#1200 "), 300);
  }
  if (show.has("quick")) {
    interaction.set({ ...interaction.get(), quick: true });
    captureMessage.set("");
  }
  if (show.has("lobby")) {
    door.say({
      type: "lobby",
      code: "K7P2QX",
      mode: "2v2",
      settings: { version: 1, map: "colosseum", round_seconds: 1200 },
      spectator_slots: 4,
      you: 1,
      host: true,
      can_start: false,
      members: [
        { id: 1, slot: "team_a", host: true, you: true, handle: "Rook#0042" },
        { id: 2, slot: "team_b", host: false, you: false, handle: "Ash#1000" },
      ],
    });
    customLobbyVisible.set(!show.has("minimized"));
  }
  if (show.has("menu")) setPanel("menu");
  // Signed in or not is the page's own reading of /api (a shot answers it).
  if (show.has("launcher")) {
    prematch.set(true);
    if (show.has("account") && !accountService.get()) {
      const { account } = browserAccount();
      accountService.set(account);
      void account.refresh();
    }
  }
  if (show.has("loading")) engine.set(shown);
  if (show.has("creator")) {
    characterKits.set([humanKit(), humanKit("male")]);
    customizerVisible.set(true);
  }
}

import { expect, it } from "vitest";
import { defaultAudio, parseAudio, wantsSound, wantsUiSound } from "../../web/src/domain/audio";
import { IDLE_QUEUE, type QueueState } from "../../web/src/domain/matchmaking";
import type { Rarity, Reward } from "../../web/src/domain/rewards";
import {
  createUiSoundGate,
  UI_SOUNDS,
  UI_VOICES,
  uiSoundFiles,
  uiSoundRows,
} from "../../web/src/domain/ui-sounds";
import { inviteKeys, queueSound, rewardSound } from "../../web/src/runtime/ui-sound-events";

it("gives every event a row, a file and a level under the spells' ceiling, and has no other", () => {
  expect(Object.keys(uiSoundRows).sort()).toEqual([...UI_SOUNDS].sort());
  const used = new Set(UI_SOUNDS.map((event) => uiSoundRows[event].sound));
  expect([...used].sort()).toEqual(Object.keys(uiSoundFiles).sort());
  for (const event of UI_SOUNDS) {
    const row = uiSoundRows[event];
    expect(uiSoundFiles[row.sound].gain * row.level, event).toBeLessThan(0.132);
    expect(row.every_ms, event).toBeGreaterThan(0);
    expect(row.pitch, event).toBeLessThanOrEqual(0.05);
  }
});

it("plays only the most important of what one action asks for", () => {
  const gate = createUiSoundGate();
  expect(gate(["press", "window_close", "window_open"], 0)).toBe("window_open");
  expect(gate(["press"], 1000)).toBe("press");
  expect(gate([], 2000)).toBeNull();
});

it("limits how often one sounds and how many at once, but lets an alert through", () => {
  const gate = createUiSoundGate();
  const heard = Array.from({ length: 100 }, (_, i) => gate(["slider"], i * 10)).filter(Boolean);
  expect(heard.length).toBeLessThanOrEqual(1000 / uiSoundRows.slider.every_ms + 1);
  const full = createUiSoundGate();
  const long = ["window_open", "equip", "page", "queue_joined"] as const;
  expect(long).toHaveLength(UI_VOICES);
  for (const event of long) expect(full([event], 0)).toBe(event);
  expect(full(["press"], 1)).toBeNull();
  expect(full(["match_found"], 2)).toBe("match_found");
  expect(full(["press"], 5000)).toBe("press");
});

it("reads the interface's settings, on in a save from before them, apart from the spells'", () => {
  const old = { version: 1, master: 40, effects: 0, muted: false, muteInBackground: true };
  const read = parseAudio(old)!;
  expect(read).toEqual({ ...old, ambience: 100, interface: 100, interfaceSounds: true });
  expect([wantsSound(read), wantsUiSound(read)]).toEqual([false, true]);
  for (const off of [{ muted: true }, { master: 0 }, { interface: 0 }, { interfaceSounds: false }])
    expect(wantsUiSound({ ...defaultAudio, ...off })).toBe(false);
  expect(wantsSound({ ...defaultAudio, interface: 0, interfaceSounds: false })).toBe(true);
});

it("tells the queue's news, not what a new connection finds", () => {
  const state = (patch: Partial<QueueState>): QueueState => ({
    ...IDLE_QUEUE,
    connection: "online",
    ...patch,
  });
  const idle = state({});
  const queued = state({ phase: "queued" });
  const ready = state({ phase: "ready" });
  expect(queueSound(idle, queued)).toBe("queue_joined");
  expect(queueSound(state({ connection: "connecting" }), queued)).toBeNull();
  expect(queueSound(queued, ready)).toBe("match_found");
  expect(queueSound(ready, state({ phase: "queued", notice: "requeued" }))).toBeNull();
  expect(queueSound(idle, state({ notice: "not_leader" }))).toBe("denied");
  expect(queueSound(queued, state({ notice: "cancelled" }))).toBeNull();
  const failed = state({ inviteError: { from: "Ash#0001", code: "expired" } });
  expect(queueSound(idle, failed)).toBe("denied");
  expect(queueSound(failed, idle)).toBeNull();
  const invited = state({
    invites: [{ from: "Ash#0001", code: "ABCDEF", kind: "party" }] as QueueState["invites"],
  });
  expect(inviteKeys(invited)).toEqual(["invite Ash#0001 ABCDEF"]);
});

it("sounds a match's pay by the best thing in it", () => {
  const paid = (rarity: Rarity | null, levels = 0) =>
    rewardSound({
      before: { level: 3 },
      after: { level: 3 + levels },
      drop: rarity && { rarity },
    } as unknown as Reward);
  expect(paid(null)).toBe("reward");
  expect([paid("common"), paid("uncommon")]).toEqual(["reward", "reward"]);
  expect([paid("rare"), paid("epic"), paid("legendary")]).toEqual([
    "item_rare",
    "item_epic",
    "item_legendary",
  ]);
  expect([paid(null, 1), paid("rare", 1), paid("legendary", 1)]).toEqual([
    "level_up",
    "level_up",
    "item_legendary",
  ]);
});

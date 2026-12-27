import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { AMBIENCE, AMBIENCE_SIZE, parseAmbienceSetup } from "../../web/src/domain/ambience";
import { defaultAudio } from "../../web/src/domain/audio";
import { installAmbience } from "../../web/src/runtime/ambience";
import { audio } from "../../web/src/state/audio";
import { engine, prematch } from "../../web/src/state/session";
import { snapshot } from "./fixtures";

const param = () => ({
  value: 0,
  setTargetAtTime: vi.fn(),
  cancelScheduledValues: vi.fn(),
});
const node = () => {
  const made = {
    gain: param(),
    pan: param(),
    playbackRate: param(),
    loop: false,
    loopStart: 0,
    loopEnd: 0,
    connect: vi.fn((to: unknown) => to),
    disconnect: vi.fn(),
    start: vi.fn(),
    stop: vi.fn(),
  };
  return made;
};
function fake() {
  const sources: ReturnType<typeof node>[] = [];
  const gains: ReturnType<typeof node>[] = [];
  const decoded: number[] = [];
  const keep = (list: ReturnType<typeof node>[]) => () => {
    const made = Object.assign(node(), { context });
    list.push(made);
    return made;
  };
  const context: Record<string, unknown> = {
    state: "running",
    currentTime: 5,
    destination: node(),
    createGain: keep(gains),
    createStereoPanner: keep([]),
    createBufferSource: keep(sources),
    decodeAudioData: (bytes: ArrayBuffer) => {
      decoded.push(bytes.byteLength);
      return Promise.resolve({ duration: 10.1 });
    },
  };
  return { context: context as unknown as AudioContext, sources, gains, decoded };
}

const SETUP = {
  sounds: ["ambience/step", "ambience/wind", "ambience/fire", "ambience/rain", "ambience/toll"],
  places: [
    [0, 1, 2],
    [3, 4],
  ],
  loopPadMs: 50,
  loading: { settleMs: 1000, pauseMs: 100 },
};
const INDEX = {
  version: 1,
  bundle: "sounds-ab.bin",
  bytes: 30,
  sounds: {
    "ambience/step": [0, 10],
    "ambience/wind": [10, 20],
    "ambience/rain": [0, 5],
    "ambience/toll": [0, 6],
  },
};
const command = (...n: number[]) =>
  new Float32Array([...n, ...Array(AMBIENCE_SIZE - n.length).fill(0)]);
const WIND = command(AMBIENCE.loop, 1, 1, 0.05, 0, 0.5, 2.4);
const STEP = command(AMBIENCE.step, 0, 0, 0.1, 0.2, 1.03);

let ambience: ReturnType<typeof installAmbience>;
let made: ReturnType<typeof fake>;
let fetched: string[];
let index: unknown;
const hub = (ready: boolean) =>
  engine.set(
    snapshot({
      startup: { ready: true, hub: { ready } } as ReturnType<typeof snapshot>["startup"],
    }),
  );
const pass = (ms: number) => vi.advanceTimersByTimeAsync(ms);
/** Whether the hub is heard at all: the second of the bus's two gains. */
const heard = () => made.gains[1].gain.setTargetAtTime.mock.lastCall![0];

beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal("navigator", { userActivation: { hasBeenActive: true } });
  vi.spyOn(console, "info").mockImplementation(() => {});
  fetched = [];
  index = INDEX;
  vi.stubGlobal("fetch", (url: URL) => {
    fetched.push(url.pathname);
    return Promise.resolve({
      ok: true,
      status: 200,
      json: () => Promise.resolve(index),
      arrayBuffer: () => Promise.resolve(new ArrayBuffer(30)),
    });
  });
  audio.set({ ...defaultAudio });
  prematch.set(false);
  hub(true);
  made = fake();
  ambience = installAmbience(() => made.context);
  ambience.onSetup(SETUP);
});
afterEach(() => {
  ambience.dispose();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

it("fetches nothing until the hub asks for a loop, then that loop first", async () => {
  await pass(20_000);
  expect(fetched).toEqual([]);
  ambience.onCommands(WIND);
  ambience.onCommands(STEP);
  await pass(1150);
  expect(fetched.every((path) => path.includes("/assets/audio/ambience/"))).toBe(true);
  expect(made.decoded).toEqual([20]);
  // It starts once it can, inside the pads that hide its seam; the step
  // that came too early is gone.
  expect(made.sources).toHaveLength(1);
  const [wind] = made.sources;
  expect([wind.loop, wind.loopStart]).toEqual([true, 0.05]);
  expect(wind.loopEnd).toBeCloseTo(10.05);
  expect(wind.start.mock.lastCall![1]).toBeCloseTo(5.05);
  await pass(1000);
  ambience.onCommands(STEP);
  expect(made.sources).toHaveLength(2);
  expect(made.sources[1].playbackRate.value).toBeCloseTo(1.03);
});

it("stops with the hub and starts again without another download", async () => {
  ambience.onCommands(WIND);
  await pass(3000);
  ambience.onCommands(command(AMBIENCE.silence, 0, 0, 0, 0, 0, 0.6));
  expect(made.sources[0].stop.mock.lastCall![0]).toBeCloseTo(5.9);
  ambience.onCommands(WIND);
  expect(made.sources).toHaveLength(2);
  expect(fetched).toHaveLength(2);
});

it("readies an arena's sounds only there, and a toll ends with the map", async () => {
  ambience.onCommands(WIND);
  await pass(3000);
  expect(made.decoded).toEqual([20, 10]);
  ambience.onCommands(command(AMBIENCE.silence, 0, 0, 0, 0, 0, 0.6));
  ambience.onCommands(command(AMBIENCE.loop, 2, 3, 0.05, 0, 0.5, 2.4));
  await pass(3000);
  expect(made.decoded).toEqual([20, 10, 5, 6]);
  expect(fetched).toHaveLength(2);
  ambience.onCommands(command(AMBIENCE.step, 0, 4, 0.1, 0, 1));
  const toll = made.sources[2];
  expect(toll.start).toHaveBeenCalled();
  expect(toll.stop).not.toHaveBeenCalled();
  ambience.onCommands(command(AMBIENCE.silence, 0, 0, 0, 0, 0, 0.6));
  expect(toll.stop.mock.lastCall![0]).toBeCloseTo(5.9);
});

it("is not heard under a loading screen, before a match or in a hidden tab", async () => {
  ambience.onCommands(WIND);
  await pass(3000);
  expect(heard()).toBe(1);
  hub(false);
  expect(heard()).toBe(0);
  hub(true);
  expect(heard()).toBe(1);
  prematch.set(true);
  expect(heard()).toBe(0);
  prematch.set(false);
  const hidden = vi.spyOn(document, "hidden", "get").mockReturnValue(true);
  document.dispatchEvent(new Event("visibilitychange"));
  expect(heard()).toBe(0);
  audio.set({ ...defaultAudio, muteInBackground: false });
  expect(heard()).toBe(1);
  hidden.mockRestore();
});

it("has a volume of its own, and at zero is not even fetched", async () => {
  audio.set({ ...defaultAudio, ambience: 0 });
  ambience.onCommands(WIND);
  await pass(3000);
  expect(fetched).toEqual([]);
  audio.set({ ...defaultAudio, master: 100, ambience: 50, effects: 0 });
  await pass(3000);
  expect(made.gains[0].gain.setTargetAtTime.mock.lastCall![0]).toBeCloseTo(0.25);
  expect(made.sources).toHaveLength(1);
});

it("is silent without the files", async () => {
  index = { version: 1, bundle: null, bytes: 0, sounds: {} };
  ambience.onCommands(WIND);
  await pass(3000);
  ambience.onCommands(STEP);
  expect(made.sources).toHaveLength(0);
  expect(fetched).toHaveLength(1);
});

it("refuses a setup of another shape", () => {
  expect(parseAmbienceSetup(SETUP)).toEqual(SETUP);
  // An engine from before arenas had sounds.
  const old = parseAmbienceSetup({ ...SETUP, places: undefined });
  expect(old?.places).toEqual([[0, 1, 2, 3, 4]]);
  for (const bad of [
    null,
    {},
    { ...SETUP, sounds: [1] },
    { ...SETUP, loopPadMs: "x" },
    { ...SETUP, places: [[9]] },
  ])
    expect(parseAmbienceSetup(bad)).toBeNull();
});

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { COMMAND, COMMAND_SIZE, defaultAudio } from "../../web/src/domain/audio";
import { bind, chord } from "../../web/src/domain/bindings/model";
import { initial } from "../../web/src/domain/preferences/schema";
import { CombatErrors } from "../../web/src/features/combat-errors/CombatErrors";
import { Settings } from "../../web/src/features/settings/Settings";
import { installAudio } from "../../web/src/runtime/audio";
import { installInput } from "../../web/src/runtime/input-router";
import { nameplateNotice } from "../../web/src/runtime/nameplate-feedback";
import {
  AUDIO_KEY,
  audio,
  audioSaveError,
  loadAudio,
  soundStatus,
  updateAudio,
} from "../../web/src/state/audio";
import { persistence, preferences, updateConfig } from "../../web/src/state/config";
import { engine, error, interaction, prematch } from "../../web/src/state/session";
import { snapshot } from "./fixtures";

beforeEach(() => {
  localStorage.removeItem(AUDIO_KEY);
  audio.set({ ...defaultAudio });
  audioSaveError.set("");
  soundStatus.set("waiting");
  preferences.set(initial());
  engine.set(null);
  error.set("");
  prematch.set(false);
  nameplateNotice.set(null);
  interaction.set({ panel: null, quick: false, layout: false, hovered: null, capture: null });
});
afterEach(() => {
  cleanup();
  clearTimeout(persistence.timer);
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("the Sound section", () => {
  it("sets, remembers and resets the volumes and both mutes", () => {
    render(<Settings />);
    fireEvent.click(screen.getByRole("button", { name: "Sound" }));
    fireEvent.change(screen.getByLabelText("Master volume"), { target: { value: "40" } });
    fireEvent.change(screen.getByLabelText("Effects volume"), { target: { value: "65" } });
    fireEvent.change(screen.getByLabelText("Ambience volume"), { target: { value: "25" } });
    fireEvent.change(screen.getByLabelText("Interface volume"), { target: { value: "30" } });
    fireEvent.click(screen.getByRole("checkbox", { name: "Interface sounds" }));
    fireEvent.click(screen.getByRole("checkbox", { name: "Mute" }));
    fireEvent.click(
      screen.getByRole("checkbox", { name: "Mute while the tab is in the background" }),
    );
    expect(loadAudio(localStorage)).toEqual({
      version: 1,
      master: 40,
      effects: 65,
      ambience: 25,
      interface: 30,
      interfaceSounds: false,
      muted: true,
      muteInBackground: false,
    });
    fireEvent.click(screen.getByRole("button", { name: "Reset sound" }));
    expect(audio.get()).toEqual(defaultAudio);
    expect(loadAudio(localStorage)).toEqual(defaultAudio);
  });

  it("applies without storage, starts from defaults on broken storage, and says when a build has no sounds", () => {
    expect(loadAudio({ getItem: () => "{" })).toEqual(defaultAudio);
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("full");
    });
    render(<Settings />);
    fireEvent.click(screen.getByRole("button", { name: "Sound" }));
    expect(screen.queryByText(/has no sounds in it/)).toBeNull();
    act(() => {
      updateAudio({ master: 10 });
      soundStatus.set("missing");
    });
    expect(audio.get().master).toBe(10);
    expect(screen.getByText(/could not be saved on this device/)).toBeTruthy();
    expect(screen.getByText(/has no sounds in it/)).toBeTruthy();
  });
});

describe("the mute key", () => {
  let router: ReturnType<typeof installInput>;
  let canvas: HTMLCanvasElement;
  const press = (code: string, init: KeyboardEventInit = {}) =>
    act(() => {
      window.dispatchEvent(new KeyboardEvent("keydown", { code, cancelable: true, ...init }));
      window.dispatchEvent(new KeyboardEvent("keyup", { code }));
    });
  beforeEach(() => {
    document.body.innerHTML = '<canvas tabindex="0"></canvas><input id="chat" />';
    canvas = document.querySelector("canvas")!;
    engine.set(snapshot());
    router = installInput(canvas, () => {});
    canvas.focus();
  });
  afterEach(() => router.dispose());

  it("flips the Sound section's own setting, remembers it and says so on screen", () => {
    render(
      <>
        <CombatErrors />
        <Settings />
      </>,
    );
    fireEvent.click(screen.getByRole("button", { name: "Sound" }));
    const box = () => screen.getByRole("checkbox", { name: "Mute" }) as HTMLInputElement;
    canvas.focus();
    press("KeyM");
    expect(box().checked).toBe(true);
    expect(loadAudio(localStorage).muted).toBe(true);
    expect(screen.getByRole("status", { name: "Combat errors" }).textContent).toBe("Sound muted");
    fireEvent.click(box());
    expect(audio.get().muted).toBe(false);
    canvas.focus();
    press("KeyM");
    press("KeyM");
    expect(box().checked).toBe(false);
    expect(screen.getByRole("status", { name: "Combat errors" }).textContent).toBe("Sound on");
    expect(screen.getByText("Toggle in game with M.")).toBeTruthy();
  });

  it("works in the hub and while spectating, keeps the player walking, and can be rebound", () => {
    // The hub is the same engine with a hub snapshot; watching is its own path.
    for (const state of [{ hub: true }, { spectating: true }]) {
      engine.set(snapshot(state as Partial<ReturnType<typeof snapshot>>));
      const before = audio.get().muted;
      press("KeyM");
      expect(audio.get().muted).toBe(!before);
    }
    engine.set(snapshot());
    window.dispatchEvent(new KeyboardEvent("keydown", { code: "KeyW" }));
    press("KeyM");
    expect(router.sample()[1]).toBe(-1);
    const muted = audio.get().muted;
    act(() =>
      updateConfig((c) => ({
        ...c,
        bindings: bind(c.bindings, "toggleMute", 0, chord({ code: "KeyN" })),
      })),
    );
    press("KeyM");
    expect(audio.get().muted).toBe(muted);
    press("KeyN");
    expect(audio.get().muted).toBe(!muted);
  });

  it("does nothing while typing or held down, and works with a menu open", () => {
    document.querySelector<HTMLInputElement>("#chat")!.focus();
    press("KeyM");
    expect(audio.get().muted).toBe(false);
    canvas.focus();
    act(() => interaction.set({ ...interaction.get(), panel: "menu" }));
    press("KeyM");
    expect(audio.get().muted).toBe(true);
    press("KeyM");
    expect(audio.get().muted).toBe(false);
    act(() => interaction.set({ ...interaction.get(), panel: null }));
    canvas.focus();
    press("KeyM", { repeat: true });
    expect(audio.get().muted).toBe(false);
  });
});

/** An AudioParam's history: where it was set or sent. */
class Param {
  value = 1;
  targets: [value: number, at: number, glide: number][] = [];
  setTargetAtTime(value: number, at: number, glide: number) {
    this.targets.push([value, at, glide]);
  }
}
class Node {
  gain = new Param();
  pan = new Param();
  playbackRate = new Param();
  threshold = new Param();
  knee = new Param();
  ratio = new Param();
  attack = new Param();
  release = new Param();
  curve: Float32Array | null = null;
  buffer: unknown = null;
  onended: (() => void) | null = null;
  starts: [at: number, offset: number][] = [];
  stops: (number | undefined)[] = [];
  connected = true;
  connect(next: Node) {
    return next;
  }
  disconnect() {
    this.connected = false;
  }
  start(at: number, offset: number) {
    this.starts.push([at, offset]);
  }
  stop(at?: number) {
    this.stops.push(at);
  }
}
class FakeContext {
  static made: FakeContext[] = [];
  static allowed = true;
  state = "suspended";
  currentTime = 10;
  destination = new Node();
  gains: Node[] = [];
  sources: Node[] = [];
  panners: Node[] = [];
  shapers: Node[] = [];
  decoded: number[] = [];
  constructor() {
    FakeContext.made.push(this);
  }
  resume() {
    if (FakeContext.allowed) this.state = "running";
    return FakeContext.allowed ? Promise.resolve() : Promise.reject(new Error("no gesture"));
  }
  close() {
    this.state = "closed";
    return Promise.resolve();
  }
  #add(list: Node[]) {
    const node = new Node();
    list.push(node);
    return node;
  }
  createGain = () => this.#add(this.gains);
  createBufferSource = () => this.#add(this.sources);
  createStereoPanner = () => this.#add(this.panners);
  createWaveShaper = () => this.#add(this.shapers);
  createDynamicsCompressor = () => new Node();
  decodeAudioData(bytes: ArrayBuffer) {
    this.decoded.push(bytes.byteLength);
    return Promise.resolve({ bytes: bytes.byteLength });
  }
}

const SETUP = {
  sounds: ["a/one", "a/two", "a/three"],
  master: {
    drive: 1.1,
    ceiling: 0.9,
    limitFrom: 1.4,
    limitRatio: 8,
    limitAttackMs: 3,
    limitReleaseMs: 200,
  },
  loading: { settleMs: 1500, pauseMs: 100 },
};
const INDEX = {
  version: 1,
  bundle: "sounds-ab.bin",
  bytes: 30,
  sounds: { "a/one": [0, 10], "a/three": [10, 20] },
};
const command = (...numbers: number[]) =>
  new Float32Array([...numbers, ...Array(COMMAND_SIZE - numbers.length).fill(0)]);
const START = command(COMMAND.start, 7, 0, 0, 0.5, 0.4, -0.2, 1.02, 0.02);

describe("the player of sounds", () => {
  let sound: ReturnType<typeof installAudio>;
  let fetched: string[];
  let index: unknown;

  const playing = (ready = true, hub = true) =>
    snapshot({
      startup: { ready, hub: { ready: hub } } as ReturnType<typeof snapshot>["startup"],
    });
  const touch = () => window.dispatchEvent(new Event("pointerdown"));
  const pass = (ms: number) => vi.advanceTimersByTimeAsync(ms);
  const context = () => FakeContext.made[0];
  /** The master and effects volumes last set. */
  const volumes = () => {
    const [effects, master] = context().gains;
    return { effects: effects.gain.targets.at(-1)![0], master: master.gain.targets.at(-1)![0] };
  };
  async function started() {
    engine.set(playing());
    sound.onAudioSetup(SETUP);
    touch();
    await pass(3000);
    expect(soundStatus.get()).toBe("ready");
  }

  beforeEach(() => {
    vi.useFakeTimers();
    vi.spyOn(console, "info").mockImplementation(() => {});
    FakeContext.made = [];
    FakeContext.allowed = true;
    fetched = [];
    index = INDEX;
    vi.stubGlobal("AudioContext", FakeContext);
    vi.stubGlobal("fetch", async (url: URL) => {
      fetched.push(url.pathname.split("/").pop()!);
      return url.pathname.endsWith(".json")
        ? { ok: index !== undefined, status: 404, json: async () => index }
        : { ok: true, status: 200, arrayBuffer: async () => new ArrayBuffer(30) };
    });
    sound = installAudio();
  });
  afterEach(() => sound.dispose());

  it("opens and loads nothing until in the game, touched and settled, then one sound at a time", async () => {
    sound.onAudioSetup(SETUP);
    touch();
    for (const busy of [null, playing(false), playing(true, false)]) {
      engine.set(busy);
      await pass(5000);
    }
    prematch.set(true);
    engine.set(playing());
    await pass(5000);
    expect([fetched, FakeContext.made]).toEqual([[], []]);
    prematch.set(false);
    await pass(1400);
    expect(fetched).toEqual([]);
    await pass(150);
    expect(fetched).toEqual(["index.json", "sounds-ab.bin"]);
    expect(context().decoded).toEqual([]);
    await pass(100);
    expect(context().decoded).toEqual([10]);
    // A loading screen comes first; the sound the bundle lacks is skipped.
    engine.set(playing(true, false));
    await pass(5000);
    expect(context().decoded).toEqual([10]);
    engine.set(playing());
    await pass(500);
    expect(context().decoded).toEqual([10, 20]);
    expect(soundStatus.get()).toBe("ready");
  });

  it("tries again after a failed download, and then plays", async () => {
    const works = fetch;
    let failure: "offline" | "server" | null = "offline";
    vi.stubGlobal("fetch", async (url: URL) => {
      if (failure === "offline") throw new TypeError("Failed to fetch");
      if (failure === "server" && url.pathname.endsWith(".bin")) return { ok: false, status: 503 };
      return works(url);
    });
    engine.set(playing());
    sound.onAudioSetup(SETUP);
    touch();
    await pass(5000);
    expect([soundStatus.get(), FakeContext.made]).toEqual(["waiting", []]);
    failure = "server";
    await pass(17_000);
    expect([soundStatus.get(), fetched]).toEqual(["waiting", ["index.json"]]);
    failure = null;
    await pass(20_000);
    expect(soundStatus.get()).toBe("ready");
    expect(FakeContext.made).toHaveLength(1);
  });

  it("waits for the first click or key, and for unmuting, without an error", async () => {
    engine.set(playing());
    audio.set({ ...defaultAudio, muted: true });
    sound.onAudioSetup(SETUP);
    await pass(5000);
    touch();
    await pass(5000);
    expect(FakeContext.made).toEqual([]);
    updateAudio({ muted: false });
    // The browser still holds it back: nothing queues up to burst later.
    FakeContext.allowed = false;
    await pass(5000);
    expect(soundStatus.get()).toBe("ready");
    sound.onAudio(START);
    expect(context().sources).toEqual([]);
    FakeContext.allowed = true;
    window.dispatchEvent(new KeyboardEvent("keydown", { code: "KeyW" }));
    sound.onAudio(START);
    expect(context().sources).toHaveLength(1);
  });

  it("carries out the engine's commands", async () => {
    await started();
    const two = new Float32Array([...START, ...command(COMMAND.place, 7, 0.3, 0.5)]);
    sound.onAudio(two);
    const [source] = context().sources;
    const [pan] = context().panners;
    const [fade, level] = context().gains.slice(-2);
    expect(source.buffer).toEqual({ bytes: 10 });
    expect(source.starts).toEqual([[10, 0.5]]);
    expect(source.playbackRate.value).toBeCloseTo(1.02);
    expect(level.gain.value).toBeCloseTo(0.4);
    expect(level.gain.targets[0][0]).toBeCloseTo(0.3);
    expect(pan.pan.value).toBeCloseTo(-0.2);
    expect(pan.pan.targets[0][0]).toBeCloseTo(0.5);
    expect(fade.gain.value).toBe(0);
    // It fades out before it stops, and its nodes go once it has.
    sound.onAudio(command(COMMAND.stop, 7, 0.1));
    expect(fade.gain.targets.at(-1)![0]).toBe(0);
    expect(source.stops[0]).toBeCloseTo(10.15);
    source.onended?.();
    expect(source.connected).toBe(false);
    // Stopped twice, or never started (no such sound): nothing.
    sound.onAudio(command(COMMAND.stop, 7, 0.1));
    sound.onAudio(command(COMMAND.start, 8, 1, 0, 0, 1, 0, 1, 0));
    expect(source.stops).toHaveLength(1);
    expect(context().sources).toHaveLength(1);
    // One still to come never starts; silence stops the rest.
    sound.onAudio(command(COMMAND.start, 9, 2, 0.62, 0, 1, 0, 1, 0));
    sound.onAudio(command(COMMAND.start, 10, 2, 0, 0, 1, 0, 1, 0));
    sound.onAudio(command(COMMAND.silence, 0, 0.2));
    expect(context().sources[1].stops).toEqual([undefined]);
    expect(context().sources[2].stops[0]).toBeCloseTo(10.3);
  });

  it("ends in the approved mixes' soft curve", async () => {
    await started();
    const curve = context().shapers[0].curve!;
    const middle = (curve.length - 1) / 2;
    expect(curve[middle]).toBe(0);
    // Full scale in the curve's own range of 4.
    expect(curve[middle + middle / 4]).toBeCloseTo(Math.tanh(1.1) * 0.9, 5);
    expect(Math.max(...curve)).toBeLessThanOrEqual(0.9);
  });

  it("follows the volumes, mute, the hidden tab and the launcher page", async () => {
    await started();
    expect(volumes()).toEqual({ effects: 1, master: 0.8 ** 2 });
    updateAudio({ master: 50, effects: 50 });
    expect(volumes()).toEqual({ effects: 0.25, master: 0.25 });
    updateAudio({ muted: true });
    expect(volumes().master).toBe(0);
    updateAudio({ muted: false });
    const hidden = vi.spyOn(document, "hidden", "get").mockReturnValue(true);
    document.dispatchEvent(new Event("visibilitychange"));
    expect(volumes().master).toBe(0);
    updateAudio({ muteInBackground: false });
    expect(volumes().master).toBe(0.25);
    hidden.mockReturnValue(false);
    prematch.set(true);
    expect(volumes().master).toBe(0);
    prematch.set(false);
    expect(volumes().master).toBe(0.25);
  });

  it("stays silent without a bundle, an index, or the browser's audio", async () => {
    for (const none of [
      { version: 1, bundle: null, bytes: 0, sounds: {} },
      undefined,
      "<!doctype html>",
    ]) {
      sound.dispose();
      sound = installAudio();
      index = none;
      engine.set(playing());
      sound.onAudioSetup(SETUP);
      touch();
      await pass(5000);
      expect(soundStatus.get()).toBe("missing");
      sound.onAudio(START);
    }
    expect(FakeContext.made).toEqual([]);
    expect(fetched).toEqual(["index.json", "index.json", "index.json"]);
    sound.dispose();
    vi.stubGlobal("AudioContext", undefined);
    index = INDEX;
    sound = installAudio();
    sound.onAudioSetup(SETUP);
    touch();
    await pass(5000);
    expect(soundStatus.get()).toBe("missing");
  });
});

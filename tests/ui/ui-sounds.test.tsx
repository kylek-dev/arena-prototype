import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { defaultAudio } from "../../web/src/domain/audio";
import { type UiSound, uiSoundFiles, uiSoundRows } from "../../web/src/domain/ui-sounds";
import { initial } from "../../web/src/domain/preferences/schema";
import { useCountdownSound } from "../../web/src/features/round-clock/useCountdownSound";
import { SoundSettings } from "../../web/src/features/settings/SoundSettings";
import { installUiSoundControls } from "../../web/src/runtime/ui-sound-controls";
import { installUiSoundEvents } from "../../web/src/runtime/ui-sound-events";
import { installUiSounds, playUi } from "../../web/src/runtime/ui-sounds";
import { audio, updateAudio } from "../../web/src/state/audio";
import { preferences, updateConfig } from "../../web/src/state/config";
import { forgeState } from "../../web/src/state/inventory";
import { progressNotices } from "../../web/src/state/progress";
import { draggingSpell, engine, scoreboardVisible } from "../../web/src/state/session";
import { Button } from "../../web/src/ui/Button";
import { DockWindow } from "../../web/src/ui/DockWindow";
import { fakeQueue } from "./fake-queue";
import { snapshot } from "./fixtures";

const FILES = Object.keys(uiSoundFiles);
/** Each file's length in the bundle names it. */
const INDEX = {
  version: 1,
  bundle: "sounds-ab.bin",
  bytes: 999,
  sounds: Object.fromEntries(FILES.map((name, i) => [`ui/${name}`, [0, i + 1]])),
};
const node = () => ({
  gain: { value: 1, setTargetAtTime: vi.fn() },
  connect: (next: unknown) => next,
  disconnect: vi.fn(),
});
let bus: ReturnType<typeof node> | null;
let heard: string[];
let context: AudioContext;
let opened: number;
let index: unknown;
let stops: (() => void)[];

const playing = (ready = true) =>
  snapshot({
    startup: { ready, hub: { ready: true } } as ReturnType<typeof snapshot>["startup"],
  });
const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));
const file = (event: UiSound) => uiSoundRows[event].sound;
/** What was heard since the last look. */
async function sounds() {
  await pass(1);
  const list = heard;
  heard = [];
  await pass(5000);
  return list;
}

beforeEach(async () => {
  vi.useFakeTimers();
  vi.spyOn(console, "info").mockImplementation(() => {});
  audio.set({ ...defaultAudio });
  preferences.set(initial());
  engine.set(playing());
  heard = [];
  opened = 0;
  bus = null;
  index = INDEX;
  context = {
    state: "running",
    currentTime: 0,
    destination: {},
    createGain() {
      const made = { ...node(), context };
      bus ??= made;
      return made;
    },
    createBufferSource: () => ({
      ...node(),
      playbackRate: { value: 1 },
      buffer: null as string | null,
      start() {
        heard.push(this.buffer!);
      },
    }),
    decodeAudioData: async (bytes: ArrayBuffer) => FILES[bytes.byteLength - 1],
  } as unknown as AudioContext;
  vi.stubGlobal("fetch", async (url: URL) =>
    url.pathname.endsWith(".json")
      ? { ok: index !== undefined, status: 404, json: async () => index }
      : { ok: true, status: 200, arrayBuffer: async () => new ArrayBuffer(999) },
  );
  const player = installUiSounds(() => {
    opened += 1;
    return context;
  });
  stops = [player.dispose, installUiSoundControls()];
});
afterEach(() => {
  cleanup();
  for (const stop of stops) stop();
  draggingSpell.set(false);
  scoreboardVisible.set(false);
  progressNotices.set([]);
  forgeState.set({ busy: null, made: null, error: null });
  engine.set(null);
  vi.useRealTimers();
  vi.unstubAllGlobals();
});
async function touched() {
  window.dispatchEvent(new Event("pointerdown"));
  await pass(100);
}

it("loads once touched, wanted and past the loading screen, and is silent under one", async () => {
  engine.set(playing(false));
  await touched();
  playUi("press");
  expect([opened, await sounds()]).toEqual([0, []]);
  updateAudio({ interfaceSounds: false });
  engine.set(playing());
  await pass(1000);
  expect(opened).toBe(0);
  updateAudio({ interfaceSounds: true });
  await pass(100);
  playUi("forge");
  expect([opened, await sounds()]).toEqual([1, [file("forge")]]);
  engine.set(playing(false));
  playUi("forge");
  expect(await sounds()).toEqual([]);
});

it("is silent, not broken, without the bundle, one file, or the browser's leave", async () => {
  index = { version: 1, bundle: null, bytes: 0, sounds: {} };
  await touched();
  playUi("press");
  expect([opened, await sounds()]).toEqual([0, []]);
  stops[0]();
  const { "ui/press": _, ...rest } = INDEX.sounds;
  index = { ...INDEX, sounds: rest };
  stops[0] = installUiSounds(() => context).dispose;
  await touched();
  playUi("press");
  expect(await sounds()).toEqual([]);
  playUi("tab");
  expect(await sounds()).toEqual([file("tab")]);
  Object.assign(context, { state: "suspended" });
  playUi("tab");
  expect(await sounds()).toEqual([]);
});

it("hears buttons, choices, dropdowns and tabs, but no disabled, repeated or unchanged one", async () => {
  await touched();
  render(
    <>
      <button type="button">Plain</button>
      <Button>Main</Button>
      <button type="button" disabled>
        Off
      </button>
      <button type="button" aria-disabled="true">
        Barred
      </button>
      <button type="button" data-ui-sound="none">
        Quiet
      </button>
      <button type="button" role="radio" aria-checked="true">
        Chosen
      </button>
      <button type="button" role="radio" aria-checked="false">
        Other
      </button>
      <input type="checkbox" aria-label="Box" />
      <select aria-label="List">
        <option>a</option>
        <option>b</option>
      </select>
      <div role="tablist">
        <button
          type="button"
          role="tab"
          aria-selected="false"
          onClick={(e) => e.currentTarget.setAttribute("aria-selected", "true")}
        >
          Tab
        </button>
      </div>
    </>,
  );
  const click = async (name: string, role = "button") => {
    fireEvent.click(screen.getByRole(role, { name }), { detail: 1 });
    return sounds();
  };
  expect(await click("Plain")).toEqual([file("press")]);
  expect(await click("Main")).toEqual([file("confirm")]);
  for (const name of ["Off", "Barred", "Quiet"]) expect(await click(name)).toEqual([]);
  expect(await click("Chosen", "radio")).toEqual([]);
  expect(await click("Other", "radio")).toEqual([file("toggle")]);
  expect(await click("Box", "checkbox")).toEqual([file("toggle")]);
  fireEvent.change(screen.getByLabelText("List"), { target: { value: "b" } });
  expect(await sounds()).toEqual([file("toggle")]);
  expect(await click("Tab", "tab")).toEqual([file("tab")]);
  expect(await click("Tab", "tab")).toEqual([]);
  // Enter held on a button clicks it again and again.
  const plain = screen.getByRole("button", { name: "Plain" });
  fireEvent.keyDown(plain, { key: "Enter", repeat: true });
  fireEvent.click(plain, { detail: 0 });
  expect(await sounds()).toEqual([]);
});

it("sounds one window for another once, and a closed one", async () => {
  await touched();
  const shown = (title: string) => (
    <DockWindow key={title} title={title} close={() => {}}>
      text
    </DockWindow>
  );
  const view = render(shown("One"));
  expect(await sounds()).toEqual([file("window_open")]);
  view.rerender(shown("Two"));
  expect(await sounds()).toEqual([file("window_open")]);
  fireEvent.click(screen.getByRole("button", { name: "Close Two" }), { detail: 1 });
  view.rerender(<></>);
  expect(await sounds()).toEqual([file("window_close")]);
});

it("previews the interface's volume at the level just set, and goes quiet at once", async () => {
  await touched();
  render(<SoundSettings />);
  fireEvent.input(screen.getByLabelText("Interface volume"), { target: { value: "50" } });
  expect(audio.get().interface).toBe(50);
  expect(bus!.gain.setTargetAtTime.mock.calls.at(-1)![0]).toBeCloseTo(0.64 * 0.25);
  expect(await sounds()).toEqual([file("press")]);
  updateAudio({ master: 50 });
  expect(bus!.gain.setTargetAtTime.mock.calls.at(-1)![0]).toBeCloseTo(0.25 * 0.25);
  const box = screen.getByRole("checkbox", { name: "Interface sounds" });
  fireEvent.click(box);
  expect(await sounds()).toEqual([]);
  expect(bus!.gain.setTargetAtTime.mock.calls.at(-1)![0]).toBe(0);
  fireEvent.click(box);
  expect(await sounds()).toEqual([file("toggle")]);
});

it("hears the forge, what is worn, refusals and a dragged spell", async () => {
  await touched();
  const { queue } = fakeQueue();
  stops.push(installUiSoundEvents(queue));
  const idle = { busy: null, made: null, error: null };
  forgeState.set({ ...idle, busy: "title" });
  expect(await sounds()).toEqual([]);
  forgeState.set(idle);
  expect(await sounds()).toEqual([file("equip")]);
  forgeState.set({ ...idle, busy: "ember" });
  forgeState.set({ ...idle, made: { id: "ember" } as never });
  expect(await sounds()).toEqual([file("forge")]);
  forgeState.set({ ...idle, error: "Not enough Materials." });
  expect(await sounds()).toEqual([file("denied")]);
  draggingSpell.set(true);
  expect(await sounds()).toEqual([file("pick_up")]);
  draggingSpell.set(false);
  expect(await sounds()).toEqual([]);
  draggingSpell.set(true);
  await sounds();
  updateConfig((c) => ({ ...c, bars: [...c.bars] }));
  draggingSpell.set(false);
  expect(await sounds()).toEqual([file("put_down")]);
  scoreboardVisible.set(true);
  expect(await sounds()).toEqual([file("window_open")]);
});

it("beats for the last five seconds shown, not for the first number seen", async () => {
  await touched();
  const Countdown = ({ left }: { left: number | null }) => {
    useCountdownSound(left);
    return null;
  };
  const view = render(<Countdown left={7} />);
  const beats: number[] = [];
  for (const left of [6, 5, 4, null, 3, 2, 1, 0]) {
    view.rerender(<Countdown left={left} />);
    if ((await sounds()).length) beats.push(left!);
  }
  expect(beats).toEqual([5, 4, 2, 1]);
});

it("sounds a match found in a background tab, and nothing else there", async () => {
  await touched();
  const hidden = vi.spyOn(document, "hidden", "get").mockReturnValue(true);
  playUi("invite");
  expect(await sounds()).toEqual([]);
  playUi("window_close");
  playUi("match_found");
  expect(await sounds()).toEqual([file("match_found")]);
  updateAudio({ muted: true });
  playUi("match_found");
  expect(await sounds()).toEqual([]);
  updateAudio({ muted: false, muteInBackground: false });
  playUi("invite");
  expect(await sounds()).toEqual([file("invite")]);
  hidden.mockRestore();
});

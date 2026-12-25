// Plays the interface's sounds (ADR 0197): `playUi("forge")`, from anywhere.
//
// They have their own small bundle, loaded once the player has touched the
// page, wants them and no loading screen is up, so the pages before the game
// have them too. They bypass the spells' limiter: a fight never ducks them.
// Without the files, or before they are there, nothing is heard.
import { parseSoundIndex, volumeGain, wantsUiSound } from "../domain/audio";
import {
  createUiSoundGate,
  type UiSound,
  uiSoundFiles,
  uiSoundRows,
  UI_VOLUME_DB,
} from "../domain/ui-sounds";
import { audio } from "../state/audio";
import { engine } from "../state/session";
import { reach, Unreachable } from "./audio";

/** How long after a failed download the next try may start (ms). */
const RETRY_MS = 15_000;
/** How often a paused load looks whether it may go on (ms). */
const RECHECK_MS = 250;
/** Time constant (s) for volume changes. */
const VOLUME_GLIDE = 0.005;

let ask: ((event: UiSound) => void) | null = null;

/** Plays the interface's sound for `event`. Of those asked for in one go,
 * only the most important is heard. */
export function playUi(event: UiSound) {
  ask?.(event);
}

/** Whether the engine is loaded and no loading screen is up. */
function settled() {
  const startup = engine.get()?.startup;
  return !!startup?.ready && startup.hub?.ready !== false;
}

/** `open` gives the page's one AudioContext. */
export function installUiSounds(open: () => AudioContext | null) {
  let bus: GainNode | null = null;
  let touched = false;
  let begun = false;
  let disposed = false;
  let retry: ReturnType<typeof setTimeout> | undefined;
  let flush: ReturnType<typeof setTimeout> | undefined;
  let asked: UiSound[] = [];
  const gate = createUiSoundGate();
  const buffers = new Map<string, AudioBuffer>();

  const heard = () => {
    const p = audio.get();
    return wantsUiSound(p) && !(document.hidden && p.muteInBackground);
  };

  function applyVolume() {
    if (!bus) return;
    const p = audio.get();
    const level = heard() ? volumeGain(p.master) * volumeGain(p.interface) : 0;
    bus.gain.setTargetAtTime(level, bus.context.currentTime, VOLUME_GLIDE);
  }

  function check() {
    if (begun || disposed || !wantsUiSound(audio.get()) || !settled()) return;
    if (!touched && !navigator.userActivation?.hasBeenActive) return;
    begun = true;
    load().catch((error) => {
      console.info("Pitborn interface sounds are off:", error);
      if (disposed || !(error instanceof Unreachable)) return;
      retry = setTimeout(() => {
        begun = false;
        check();
      }, RETRY_MS);
    });
  }

  async function load() {
    const base = new URL("assets/audio/ui/", document.baseURI);
    const answer = await reach(new URL("index.json", base), { cache: "no-cache" });
    // A build without the index may be answered with the page itself.
    const index = answer.ok ? parseSoundIndex(await answer.json().catch(() => null)) : null;
    if (!index?.bundle) return;
    const bundle = await reach(new URL(index.bundle, base));
    if (!bundle.ok) return;
    const bytes = await bundle.arrayBuffer().catch((error) => {
      throw new Unreachable(String(error));
    });
    const context = open();
    if (!context) return;
    bus = context.createGain();
    bus.gain.value = 0;
    bus.connect(context.destination);
    applyVolume();
    for (const name of Object.keys(uiSoundFiles)) {
      const place = index.sounds.get(`ui/${name}`);
      if (!place) continue;
      // A loading screen came up: it goes first.
      while (!disposed && !settled()) await new Promise((done) => setTimeout(done, RECHECK_MS));
      if (disposed) return;
      try {
        const [offset, length] = place;
        buffers.set(name, await context.decodeAudioData(bytes.slice(offset, offset + length)));
      } catch {
        console.info(`Pitborn interface sounds: ${name} could not be decoded.`);
      }
    }
  }

  function play() {
    flush = undefined;
    const events = asked;
    asked = [];
    // Not under a loading screen, nor saved up while the browser holds
    // sound back.
    if (!bus || bus.context.state !== "running" || !heard() || !settled()) return;
    const event = gate(events, performance.now());
    if (!event) return;
    const row = uiSoundRows[event];
    const buffer = buffers.get(row.sound);
    if (!buffer) return;
    const stray = () => Math.random() * 2 - 1;
    const source = bus.context.createBufferSource();
    const level = bus.context.createGain();
    source.buffer = buffer;
    source.playbackRate.value = row.speed * (1 + stray() * row.pitch);
    level.gain.value =
      uiSoundFiles[row.sound].gain * row.level * 10 ** ((stray() * UI_VOLUME_DB) / 20);
    source.connect(level).connect(bus);
    source.onended = () => {
      source.disconnect();
      level.disconnect();
    };
    source.start();
  }

  ask = (event) => {
    if (!bus) return;
    asked.push(event);
    // After everything this click or key did.
    flush ??= setTimeout(play, 0);
  };

  const events = new AbortController();
  const passive = { capture: true, passive: true, signal: events.signal } as const;
  for (const type of ["pointerdown", "pointerup", "keydown", "touchend"] as const)
    window.addEventListener(
      type,
      () => {
        touched = true;
        check();
      },
      passive,
    );
  document.addEventListener("visibilitychange", applyVolume, { signal: events.signal });
  const stops = [
    engine.subscribe(check),
    audio.subscribe(() => {
      applyVolume();
      check();
    }),
  ];

  return {
    dispose() {
      disposed = true;
      ask = null;
      clearTimeout(retry);
      clearTimeout(flush);
      events.abort();
      for (const stop of stops) stop();
      bus?.disconnect();
      bus = null;
    },
  };
}

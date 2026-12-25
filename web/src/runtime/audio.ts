// Plays what the engine decides to (ADR 0135) with the browser's Web Audio,
// which mixes on its own thread: a slow frame never makes it crackle.
//
// Nothing is opened or loaded until the player is in the game, has touched
// the page (browsers allow no sound before) and wants sound. Then the
// bundle comes in one request and is decoded a sound at a time. Anything
// missing on the way leaves the game silent, never broken.
import {
  type AudioSetup,
  COMMAND,
  COMMAND_SIZE,
  parseAudioSetup,
  parseSoundIndex,
  volumeGain,
  wantsSound,
} from "../domain/audio";
import { settled } from "../domain/loading";
import { audio, soundStatus } from "../state/audio";
import { engine, prematch } from "../state/session";

interface Voice {
  source: AudioBufferSourceNode;
  fade: GainNode;
  level: GainNode;
  pan: StereoPannerNode;
  /** When it starts, by the context's clock. */
  at: number;
}

interface Output {
  context: AudioContext;
  effects: GainNode;
  master: GainNode;
}

/** Time constants (s) for volume changes and for a voice moving. */
const VOLUME_GLIDE = 0.02;
const PLACE_GLIDE = 0.03;
/** The soft curve covers levels up to this; past it the sound is flat. */
const CURVE_RANGE = 4;
/** How often a paused load looks whether it may go on (ms). */
const RECHECK_MS = 250;
/** How long after a failed download the next try may start (ms). */
const RETRY_MS = 15_000;

/** A download that failed but may work later. */
export class Unreachable extends Error {}
/** Fetches `url`; throws [`Unreachable`] when the server or the way to it
 * failed, unlike a file that is not there. */
export async function reach(url: URL, init?: RequestInit) {
  const response = await fetch(url, init).catch((error) => {
    throw new Unreachable(String(error));
  });
  if (response.status >= 500) throw new Unreachable(`answer ${response.status}`);
  return response;
}

/** Whether the player is in the game, with no loading screen up. */
export function inPlay() {
  const startup = engine.get()?.startup;
  return !prematch.get() && settled(startup);
}

/** The end of the chain: a limiter that acts only above `limitFrom`, then
 * the soft curve the approved mixes were made with. */
function buildOutput(context: AudioContext, master: AudioSetup["master"]): Output {
  const gain = (value: number) => {
    const node = context.createGain();
    node.gain.value = value;
    return node;
  };
  const effects = gain(0);
  const volume = gain(0);
  // A compressor's threshold stops at full scale, so the sound is scaled
  // around it; at 0 dB with no knee it adds no make-up gain.
  const limiter = context.createDynamicsCompressor();
  limiter.threshold.value = 0;
  limiter.knee.value = 0;
  limiter.ratio.value = master.limitRatio;
  limiter.attack.value = master.limitAttackMs / 1000;
  limiter.release.value = master.limitReleaseMs / 1000;
  const curve = new Float32Array(4097);
  for (let i = 0; i < curve.length; i++) {
    const level = ((i / (curve.length - 1)) * 2 - 1) * CURVE_RANGE;
    curve[i] = Math.tanh(level * master.drive) * master.ceiling;
  }
  const shaper = context.createWaveShaper();
  shaper.curve = curve;
  effects
    .connect(gain(1 / master.limitFrom))
    .connect(limiter)
    .connect(gain(master.limitFrom / CURVE_RANGE))
    .connect(shaper)
    .connect(volume)
    .connect(context.destination);
  return { context, effects, master: volume };
}

export function installAudio() {
  let setup: AudioSetup | null = null;
  /** One for the page: the interface's sounds (ADR 0197) use it too. */
  let context: AudioContext | null = null;
  let output: Output | null = null;
  let touched = false;
  let begun = false;
  let disposed = false;
  let settling: ReturnType<typeof setTimeout> | undefined;
  /** By the engine's numbering; a missing one is silent. */
  const buffers: (AudioBuffer | undefined)[] = [];
  const voices = new Map<number, Voice>();

  function applyVolume() {
    if (!output) return;
    const p = audio.get();
    const heard = !p.muted && !prematch.get() && !(document.hidden && p.muteInBackground);
    const now = output.context.currentTime;
    output.master.gain.setTargetAtTime(heard ? volumeGain(p.master) : 0, now, VOLUME_GLIDE);
    output.effects.gain.setTargetAtTime(volumeGain(p.effects), now, VOLUME_GLIDE);
  }

  /** Opens the browser's audio and starts loading, once all that must be
   * true is: called whenever any of it may have changed. */
  function check() {
    if (begun || disposed) return;
    const mayStart =
      !!setup &&
      wantsSound(audio.get()) &&
      (touched || !!navigator.userActivation?.hasBeenActive) &&
      inPlay();
    if (!mayStart) {
      clearTimeout(settling);
      settling = undefined;
      return;
    }
    settling ??= setTimeout(() => {
      settling = undefined;
      if (disposed || !setup) return;
      begun = true;
      load(setup).catch((error) => {
        // Sound is never worth stopping the game for.
        console.info("Pitborn sounds are off:", error);
        if (disposed) return;
        if (!(error instanceof Unreachable)) return soundStatus.set("missing");
        soundStatus.set("waiting");
        settling = setTimeout(() => {
          settling = undefined;
          begun = false;
          check();
        }, RETRY_MS);
      });
    }, setup?.loading.settleMs);
  }

  async function load(setup: AudioSetup) {
    const base = new URL("assets/audio/", document.baseURI);
    const missing = (why: string) => {
      console.info(`Pitborn sounds: ${why}; the game is silent.`);
      soundStatus.set("missing");
    };
    const response = await reach(new URL("index.json", base), { cache: "no-cache" });
    // A build without the index may be answered with the page itself.
    const index = response.ok ? parseSoundIndex(await response.json().catch(() => null)) : null;
    if (!index?.bundle) return missing("none in this build");
    if (typeof AudioContext === "undefined") return missing("this browser cannot play them");
    soundStatus.set("loading");
    const bundle = await reach(new URL(index.bundle, base));
    if (!bundle.ok) return missing(`the bundle could not be loaded (${bundle.status})`);
    const bytes = await bundle.arrayBuffer().catch((error) => {
      throw new Unreachable(String(error));
    });
    if (disposed) return;
    const context = open();
    if (!context) return;
    output = buildOutput(context, setup.master);
    applyVolume();
    let ready = 0;
    for (const [number, name] of setup.sounds.entries()) {
      const place = index.sounds.get(name);
      if (!place) continue;
      await pause(setup.loading.pauseMs);
      // A loading screen came up (the hub, a match): it goes first.
      while (!disposed && !inPlay()) await pause(RECHECK_MS);
      if (disposed) return;
      try {
        const [offset, length] = place;
        buffers[number] = await context.decodeAudioData(bytes.slice(offset, offset + length));
        ready += 1;
      } catch {
        console.info(`Pitborn sounds: ${name} could not be decoded.`);
      }
    }
    if (!ready) return missing("none could be decoded");
    console.info(`Pitborn sounds: ${ready} ready.`);
    soundStatus.set("ready");
  }

  /** The browser's audio, opened on first use; null where there is none. */
  function open() {
    if (disposed || typeof AudioContext === "undefined") return null;
    // "balanced" keeps a larger buffer than "interactive": a few more
    // milliseconds late, and far harder to starve.
    context ??= new AudioContext({ latencyHint: "balanced" });
    resume();
    return context;
  }

  function resume() {
    // "interrupted" is Safari's, after a call or another app.
    if (context && context.state !== "running" && context.state !== "closed") {
      context.resume().catch(() => {});
    }
  }

  function gesture() {
    touched = true;
    resume();
    check();
  }

  function start(c: Float32Array, i: number) {
    if (!output) return;
    const { context, effects } = output;
    const buffer = buffers[c[i + 2]];
    // Not while the browser holds sound back: it would all come at once.
    if (!buffer || context.state !== "running") return;
    const [delay, offset, gain, pan, speed, fadeIn] = c.subarray(i + 3, i + COMMAND_SIZE);
    const at = context.currentTime + delay;
    const voice: Voice = {
      source: context.createBufferSource(),
      fade: context.createGain(),
      level: context.createGain(),
      pan: context.createStereoPanner(),
      at,
    };
    voice.source.buffer = buffer;
    voice.source.playbackRate.value = speed;
    voice.level.gain.value = gain;
    voice.pan.pan.value = pan;
    if (fadeIn > 0) {
      voice.fade.gain.value = 0;
      voice.fade.gain.setTargetAtTime(1, at, fadeIn / 3);
    }
    voice.source.connect(voice.fade).connect(voice.level).connect(voice.pan).connect(effects);
    const id = c[i + 1];
    voice.source.onended = () => {
      release(voice);
      if (voices.get(id) === voice) voices.delete(id);
    };
    voice.source.start(at, offset);
    voices.set(id, voice);
  }

  function release(voice: Voice) {
    voice.source.onended = null;
    voice.source.disconnect();
    voice.pan.disconnect();
  }

  function stop(id: number, fade: number) {
    const voice = voices.get(id);
    if (!voice || !output) return;
    voices.delete(id);
    const now = output.context.currentTime;
    if (now < voice.at) {
      // Still to come: it never starts.
      voice.source.stop();
      release(voice);
      return;
    }
    voice.fade.gain.setTargetAtTime(0, now, fade / 4);
    voice.source.stop(now + fade * 1.5);
  }

  function place(c: Float32Array, i: number) {
    const voice = voices.get(c[i + 1]);
    if (!voice || !output) return;
    const now = output.context.currentTime;
    voice.level.gain.setTargetAtTime(c[i + 2], now, PLACE_GLIDE);
    voice.pan.pan.setTargetAtTime(c[i + 3], now, PLACE_GLIDE);
  }

  const events = new AbortController();
  const passive = { capture: true, passive: true, signal: events.signal } as const;
  for (const type of ["pointerdown", "pointerup", "keydown", "touchend"] as const)
    window.addEventListener(type, gesture, passive);
  document.addEventListener("visibilitychange", applyVolume, { signal: events.signal });
  const stops = [
    engine.subscribe(check),
    prematch.subscribe(() => {
      applyVolume();
      check();
    }),
    audio.subscribe(() => {
      applyVolume();
      check();
    }),
  ];

  return {
    open,
    onAudioSetup(raw: unknown) {
      setup = parseAudioSetup(raw);
      check();
    },
    /** The engine's commands for this frame: its own memory, read now. */
    onAudio(commands: Float32Array) {
      if (!output) return;
      for (let i = 0; i + COMMAND_SIZE <= commands.length; i += COMMAND_SIZE) {
        switch (commands[i]) {
          case COMMAND.start:
            start(commands, i);
            break;
          case COMMAND.place:
            place(commands, i);
            break;
          case COMMAND.stop:
            stop(commands[i + 1], commands[i + 2]);
            break;
          case COMMAND.silence:
            for (const id of [...voices.keys()]) stop(id, commands[i + 2]);
            break;
        }
      }
    },
    dispose() {
      disposed = true;
      clearTimeout(settling);
      events.abort();
      for (const unsubscribe of stops) unsubscribe();
      voices.clear();
      context?.close().catch(() => {});
      context = null;
      output = null;
      soundStatus.set("waiting");
    },
  };
}

const pause = (ms: number) => new Promise<void>((done) => setTimeout(done, ms));

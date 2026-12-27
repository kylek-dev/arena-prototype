// Plays the ambience of the hub and of arenas as the engine decides it (ADR
// 0199): loops that fade in and out, and steps and other sounds heard once, on
// a bus of their own beside the spells'.
//
// Nothing is fetched before the first loop is asked for, and a place's sounds
// are decoded only once the player is there. The engine need
// not know what is loaded: a loop it has asked for starts when its sound is
// there, and a step before that is not heard. Without the files, silence.
import {
  AMBIENCE,
  AMBIENCE_SIZE,
  type AmbienceSetup,
  parseAmbienceSetup,
} from "../domain/ambience";
import { parseSoundIndex, volumeGain, wantsAmbience } from "../domain/audio";
import { audio } from "../state/audio";
import { engine, prematch } from "../state/session";
import { inPlay, reach, Unreachable } from "./audio";

/** How long after a failed download the next try may start (ms). */
const RETRY_MS = 15_000;
/** How often a paused load looks whether it may go on (ms). */
const RECHECK_MS = 250;
/** Time constants (s): the slider, the hub going out of and into hearing (a
 * loading screen, a match, a hidden tab), and a loop moving. */
const VOLUME_GLIDE = 0.02;
const HEARD_GLIDE = 0.2;
const PLACE_GLIDE = 0.12;

interface Loop {
  sound: number;
  gain: number;
  side: number;
  /** Where in the loop it starts, 0 to 1. */
  into: number;
  fadeIn: number;
  playing?: {
    source: AudioBufferSourceNode;
    fade: GainNode;
    level: GainNode;
    pan: StereoPannerNode;
  };
}

/** `open` gives the page's one AudioContext. */
export function installAmbience(open: () => AudioContext | null) {
  let setup: AmbienceSetup | null = null;
  let bus: GainNode | null = null;
  let heard: GainNode | null = null;
  let begun = false;
  let disposed = false;
  let waiting: ReturnType<typeof setTimeout> | undefined;
  /** By the engine's numbering. */
  const buffers: (AudioBuffer | undefined)[] = [];
  /** What the engine has going, whether or not it can be played yet. */
  const loops = new Map<number, Loop>();
  /** Steps, thunder and tolls that sound now. */
  const once = new Set<{ source: AudioBufferSourceNode; level: GainNode }>();
  /** The bundle, cut up as sounds are wanted, and what it still has. */
  let bundled: { bytes: ArrayBuffer; sounds: Map<number, readonly [number, number]> } | null = null;
  let decoding = false;

  function applyVolume() {
    if (!bus || !heard) return;
    const p = audio.get();
    const now = bus.context.currentTime;
    const level = wantsAmbience(p) ? volumeGain(p.master) * volumeGain(p.ambience) : 0;
    bus.gain.setTargetAtTime(level, now, VOLUME_GLIDE);
    const there = inPlay() && !(document.hidden && p.muteInBackground);
    heard.gain.setTargetAtTime(there ? 1 : 0, now, HEARD_GLIDE);
  }

  function check() {
    const mayStart =
      !!setup &&
      loops.size > 0 &&
      wantsAmbience(audio.get()) &&
      !!navigator.userActivation?.hasBeenActive &&
      inPlay();
    if (begun || disposed) return;
    if (!mayStart) {
      clearTimeout(waiting);
      waiting = undefined;
      return;
    }
    waiting ??= setTimeout(() => {
      waiting = undefined;
      if (disposed || !setup) return;
      begun = true;
      load(setup).catch((error) => {
        console.info("Pitborn ambience is off:", error);
        if (disposed || !(error instanceof Unreachable)) return;
        waiting = setTimeout(() => {
          waiting = undefined;
          begun = false;
          check();
        }, RETRY_MS);
      });
    }, setup?.loading.settleMs);
  }

  async function load(setup: AmbienceSetup) {
    const base = new URL("assets/audio/ambience/", document.baseURI);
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
    heard = context.createGain();
    bus.gain.value = 0;
    heard.gain.value = 0;
    bus.connect(heard).connect(context.destination);
    applyVolume();
    const sounds = new Map<number, readonly [number, number]>();
    for (const [number, name] of setup.sounds.entries()) {
      const place = index.sounds.get(name);
      if (place) sounds.set(number, place);
    }
    bundled = { bytes, sounds };
    await decode();
  }

  /** The next sound to make ready: what should be heard now, then the rest of
   * its place. */
  function next() {
    const left = bundled?.sounds;
    if (!left?.size || !setup) return undefined;
    const asked = [...loops.values()].map((loop) => loop.sound);
    const here = setup.places.filter((place) => asked.some((sound) => place.includes(sound)));
    return [...asked, ...here.flat()].find((sound) => left.has(sound));
  }

  async function decode() {
    if (decoding) return;
    decoding = true;
    try {
      while (bundled && setup && next() !== undefined) {
        await pause(setup.loading.pauseMs);
        while (!disposed && !inPlay()) await pause(RECHECK_MS);
        const number = next();
        const place = number !== undefined && bundled.sounds.get(number);
        if (disposed || !bus || !place) return;
        bundled.sounds.delete(number);
        const [offset, length] = place;
        try {
          const cut = bundled.bytes.slice(offset, offset + length);
          buffers[number] = await bus.context.decodeAudioData(cut);
        } catch {
          console.info(`Pitborn ambience: ${setup.sounds[number]} could not be decoded.`);
          continue;
        }
        if (disposed) return;
        for (const loop of loops.values()) if (loop.sound === number) begin(loop);
      }
    } finally {
      decoding = false;
    }
  }

  function begin(loop: Loop) {
    const buffer = buffers[loop.sound];
    if (!buffer || !bus || !setup || loop.playing) return;
    const { context } = bus;
    const source = context.createBufferSource();
    const fade = context.createGain();
    const level = context.createGain();
    const pan = context.createStereoPanner();
    const pad = setup.loopPadMs / 1000;
    source.buffer = buffer;
    source.loop = true;
    source.loopStart = pad;
    source.loopEnd = buffer.duration - pad;
    fade.gain.value = 0;
    fade.gain.setTargetAtTime(1, context.currentTime, loop.fadeIn / 3);
    level.gain.value = loop.gain;
    pan.pan.value = loop.side;
    source.connect(fade).connect(level).connect(pan).connect(bus);
    source.start(0, pad + loop.into * (source.loopEnd - pad));
    loop.playing = { source, fade, level, pan };
  }

  function stop(id: number, seconds: number) {
    const playing = loops.get(id)?.playing;
    loops.delete(id);
    if (!playing || !bus) return;
    const now = bus.context.currentTime;
    playing.source.onended = () => {
      playing.source.disconnect();
      playing.pan.disconnect();
    };
    playing.fade.gain.cancelScheduledValues(now);
    playing.fade.gain.setTargetAtTime(0, now, seconds / 4);
    playing.source.stop(now + seconds * 1.5);
  }

  function step(sound: number, gain: number, side: number, speed: number) {
    const buffer = buffers[sound];
    // Not while the browser holds sound back: they would all come at once.
    if (!buffer || !bus || bus.context.state !== "running") return;
    const { context } = bus;
    const source = context.createBufferSource();
    const level = context.createGain();
    const pan = context.createStereoPanner();
    source.buffer = buffer;
    source.playbackRate.value = speed;
    level.gain.value = gain;
    pan.pan.value = side;
    source.connect(level).connect(pan).connect(bus);
    const playing = { source, level };
    once.add(playing);
    source.onended = () => {
      once.delete(playing);
      source.disconnect();
      pan.disconnect();
    };
    source.start();
  }

  /** Ends it all, what is heard once too: a toll outlasts the map. */
  function silence(seconds: number) {
    for (const each of [...loops.keys()]) stop(each, seconds);
    if (!bus) return;
    const now = bus.context.currentTime;
    for (const { source, level } of once) {
      level.gain.setTargetAtTime(0, now, seconds / 4);
      source.stop(now + seconds * 1.5);
    }
  }

  function place(loop: Loop | undefined, gain: number, side: number) {
    if (!loop) return;
    Object.assign(loop, { gain, side });
    if (!loop.playing || !bus) return;
    const now = bus.context.currentTime;
    loop.playing.level.gain.setTargetAtTime(gain, now, PLACE_GLIDE);
    loop.playing.pan.pan.setTargetAtTime(side, now, PLACE_GLIDE);
  }

  const events = new AbortController();
  document.addEventListener("visibilitychange", applyVolume, { signal: events.signal });
  let shown = inPlay();
  const changed = () => {
    if (shown !== inPlay()) {
      shown = !shown;
      applyVolume();
    }
    check();
  };
  const stops = [
    engine.subscribe(changed),
    prematch.subscribe(changed),
    audio.subscribe(() => {
      applyVolume();
      check();
    }),
  ];

  return {
    onSetup(raw: unknown) {
      setup = parseAmbienceSetup(raw);
    },
    /** The engine's commands for this frame: its own memory, read now. */
    onCommands(c: Float32Array) {
      for (let i = 0; i + AMBIENCE_SIZE <= c.length; i += AMBIENCE_SIZE) {
        const [which, id, sound, gain, side, by, fade] = c.subarray(i, i + AMBIENCE_SIZE);
        switch (which) {
          case AMBIENCE.loop: {
            const loop: Loop = { sound, gain, side, into: by, fadeIn: fade };
            loops.set(id, loop);
            begin(loop);
            check();
            void decode();
            break;
          }
          case AMBIENCE.place:
            place(loops.get(id), gain, side);
            break;
          case AMBIENCE.stop:
            stop(id, fade);
            break;
          case AMBIENCE.step:
            step(sound, gain, side, by);
            break;
          case AMBIENCE.silence:
            silence(fade);
            break;
        }
      }
    },
    dispose() {
      disposed = true;
      clearTimeout(waiting);
      events.abort();
      for (const unsubscribe of stops) unsubscribe();
      loops.clear();
      bundled = null;
      bus?.disconnect();
      heard?.disconnect();
      bus = null;
      heard = null;
    },
  };
}

const pause = (ms: number) => new Promise<void>((done) => setTimeout(done, ms));

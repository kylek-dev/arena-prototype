import { expect, it } from "vitest";
import {
  defaultAudio,
  parseAudio,
  parseAudioSetup,
  parseSoundIndex,
  volumeGain,
  wantsSound,
} from "../../web/src/domain/audio";
import { bind, chord, conflicts, defaults } from "../../web/src/domain/bindings/model";
import { defaultConfig, validateConfig } from "../../web/src/domain/preferences/schema";

it("keeps saved sound settings, clamps bad volumes and refuses other shapes", () => {
  const saved = {
    version: 1,
    master: 35,
    effects: 0,
    ambience: 45,
    interface: 20,
    muted: true,
    muteInBackground: false,
  };
  expect(parseAudio(saved)).toEqual(saved);
  // The "Interface sounds" checkbox became volume 0 (ADR 0198): whoever had
  // it off hears nothing new, whoever had it on keeps their volume.
  expect(parseAudio({ ...saved, interfaceSounds: false })).toEqual({ ...saved, interface: 0 });
  expect(parseAudio({ ...saved, interfaceSounds: true })).toEqual(saved);
  expect(parseAudio({ version: 1, master: 900, effects: -3 })).toEqual({
    ...defaultAudio,
    master: 100,
    effects: 0,
  });
  expect(parseAudio({ version: 1, master: "loud", muted: "yes" })).toEqual(defaultAudio);
  for (const bad of [null, [], "x", {}, { version: 2 }]) expect(parseAudio(bad)).toBeNull();
});

it("squares the volume and wants no sound when muted or at zero", () => {
  expect([0, 50, 100].map(volumeGain)).toEqual([0, 0.25, 1]);
  expect(wantsSound(defaultAudio)).toBe(true);
  for (const off of [{ muted: true }, { master: 0 }, { effects: 0 }])
    expect(wantsSound({ ...defaultAudio, ...off })).toBe(false);
});

it("checks the sound index and the engine's setup", () => {
  const index = { version: 1, bundle: "sounds-0a1b.bin", bytes: 9, sounds: { "a/b-1": [0, 9] } };
  expect(parseSoundIndex(index)?.sounds.get("a/b-1")).toEqual([0, 9]);
  expect(parseSoundIndex({ version: 1, bundle: null, bytes: 0, sounds: {} })?.bundle).toBeNull();
  for (const bad of [
    null,
    "<!doctype html>",
    { ...index, version: 2 },
    { ...index, bundle: "../x.bin" },
    { ...index, sounds: { a: [0, 0] } },
    { ...index, sounds: { a: [-1, 4] } },
    { ...index, sounds: { a: [0] } },
  ])
    expect(parseSoundIndex(bad)).toBeNull();
  const master = {
    drive: 1,
    ceiling: 1,
    limitFrom: 1,
    limitRatio: 4,
    limitAttackMs: 3,
    limitReleaseMs: 9,
  };
  const setup = { sounds: ["a"], master, loading: { settleMs: 0, pauseMs: 0 } };
  expect(parseAudioSetup(setup)).toEqual(setup);
  expect(parseAudioSetup({ ...setup, master: { ...master, drive: undefined } })).toBeNull();
  expect(parseAudioSetup({ ...setup, sounds: [1] })).toBeNull();
  expect(parseAudioSetup(undefined)).toBeNull();
});

it("gives M to mute, which nothing else uses, and never takes a key from a saved profile", () => {
  const fresh = defaultConfig();
  const key = chord({ code: "KeyM" });
  expect(fresh.bindings.toggleMute).toEqual([key, null]);
  expect(conflicts(defaults(fresh.bars), key, "toggleMute", 0)).toEqual([]);

  const old = defaultConfig();
  delete old.bindings.toggleMute;
  expect(validateConfig(old).bindings.toggleMute).toEqual([key, null]);
  old.bindings["slot:bar-1-s1"] = [key, null];
  const custom = validateConfig(old);
  expect(custom.bindings.toggleMute).toEqual([null, null]);
  expect(custom.bindings["slot:bar-1-s1"]).toEqual([key, null]);
  const rebound = bind(fresh.bindings, "toggleMute", 0, chord({ code: "KeyM", shiftKey: true }));
  expect(validateConfig({ ...fresh, bindings: rebound }).bindings.toggleMute[0]?.shift).toBe(true);
});

import { expect, it } from "vitest";
import { frameLadder, pickFrameArt } from "../../web/src/domain/units/frame-art";

// Unit frames draw pre-shrunk art about their drawn size (2026-11-28).

const FILES = {
  "/a/unit-frame-840.webp": "u840",
  "/a/unit-frame-272.webp": "u272",
  "/a/unit-frame-544.webp": "u544",
  "/a/unit-frame-bare-272.webp": "b272",
  "/a/unit-frame-bare-840.webp": "b840",
  "/a/unit-frame-two-272.webp": "t272",
  "/a/unit-frame-two-840.webp": "t840",
  "/a/unit-frame-bare-two-544.webp": "bt544",
  "/a/unrelated.webp": "x",
};

it("reads each frame kind's sizes, narrowest first", () => {
  expect(frameLadder(FILES, false)).toEqual([
    { width: 272, url: "u272" },
    { width: 544, url: "u544" },
    { width: 840, url: "u840" },
  ]);
  // Bare files are named by the portrait width; they are `share` as wide.
  expect(frameLadder(FILES, true, 0.8)).toEqual([
    { width: 217.60000000000002, url: "b272" },
    { width: 672, url: "b840" },
  ]);
  // A second resource's trough: its own files, never the one-resource art.
  expect(frameLadder(FILES, false, 1, true)).toEqual([
    { width: 272, url: "t272" },
    { width: 840, url: "t840" },
  ]);
  expect(frameLadder(FILES, true, 0.5, true)).toEqual([{ width: 272, url: "bt544" }]);
});

it("picks the narrowest size at least as wide as the frame is drawn", () => {
  const ladder = frameLadder(FILES, false);
  expect(pickFrameArt(ladder, 200)).toBe("u272");
  expect(pickFrameArt(ladder, 272)).toBe("u272");
  expect(pickFrameArt(ladder, 273)).toBe("u544");
  // Wider than any: the widest.
  expect(pickFrameArt(ladder, 2000)).toBe("u840");
  // Unmeasured, or no art: the stylesheet's default.
  expect(pickFrameArt(ladder, 0)).toBeNull();
  expect(pickFrameArt([], 300)).toBeNull();
});

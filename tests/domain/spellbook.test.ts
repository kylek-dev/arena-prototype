import { describe, expect, it } from "vitest";
import { CLASSES } from "../../web/src/generated/spells.js";
import { initial } from "../../web/src/domain/preferences/schema";
import { shortLabel } from "../../web/src/domain/bindings/model";
import { bookLayout, bookPage, spellKeys, turnPage } from "../../web/src/domain/spellbook";

const spells = (count: number) => Array.from({ length: count }, (_, i) => i);
/** Every page of `count` spells, turned through one by one. */
function readThrough(count: number, perPage: number) {
  const read: number[][] = [];
  let at = 0;
  for (;;) {
    const { page, pages, entries } = bookPage(spells(count), at, perPage);
    expect(page).toBe(read.length);
    read.push([...entries]);
    if (page === pages - 1) return read;
    at = turnPage(count, at, perPage, 1);
  }
}

describe("the open book's layout", () => {
  // The space the spread has in a window at each interface scale.
  const spaces = { small: [204, 280], normal: [352, 553], large: [592, 951] } as const;

  it("fits whole rows with room for three lines of text at every scale", () => {
    for (const [width, height] of Object.values(spaces)) {
      const { rows, perPage, icon, text } = bookLayout(width, height);
      expect(perPage).toBe(rows * 2);
      expect(rows).toBeGreaterThanOrEqual(5);
      expect(height / rows).toBeGreaterThanOrEqual(icon + 2);
      expect(height / rows).toBeGreaterThanOrEqual(text * 1.2 * 3);
    }
  });

  it("grows its icons and text with the window, within limits", () => {
    const [small, normal, large] = Object.values(spaces).map(([w, h]) => bookLayout(w, h));
    expect(normal).toMatchObject({ icon: 46, text: 13 });
    expect(small.icon).toBeLessThan(normal.icon);
    expect(large.icon).toBeGreaterThan(normal.icon);
    expect(bookLayout(10, 500)).toMatchObject({ icon: 24, text: 10 });
    expect(bookLayout(5000, 500)).toMatchObject({ icon: 64, text: 19 });
  });

  it("has a row in a window too low for one, and a page before it is measured", () => {
    expect(bookLayout(352, 10).perPage).toBe(2);
    expect(bookLayout(0, 0).perPage).toBeGreaterThan(2);
  });

  it("shows every spell of every class once, at every scale", () => {
    for (const [width, height] of Object.values(spaces))
      for (const { kit } of CLASSES) {
        const { perPage } = bookLayout(width, height);
        expect(readThrough(kit.length, perPage).flat()).toEqual(spells(kit.length));
      }
  });
});

describe("the pages", () => {
  it("are full but for the last", () => {
    expect(readThrough(20, 8).map((page) => page.length)).toEqual([8, 8, 4]);
    expect(readThrough(16, 8).map((page) => page.length)).toEqual([8, 8]);
    expect(readThrough(3, 8)).toEqual([[0, 1, 2]]);
  });

  it("are one, and empty, without spells", () => {
    expect(bookPage([], 0, 8)).toEqual({ page: 0, pages: 1, entries: [] });
    expect(turnPage(0, 0, 8, 1)).toBe(0);
  });

  it("stop at the first and the last", () => {
    expect(turnPage(20, 0, 8, -1)).toBe(0);
    expect(turnPage(20, 0, 8, 1)).toBe(8);
    expect(turnPage(20, 16, 8, 1)).toBe(16);
    expect(turnPage(20, 16, 8, -1)).toBe(8);
  });

  it("keep the place when a page holds more or fewer", () => {
    // Spell 16 opened page 3 of 8 to a page; it is on page 2 of 12.
    expect(bookPage(spells(20), 16, 8).page).toBe(2);
    expect(bookPage(spells(20), 16, 12)).toMatchObject({ page: 1, pages: 2 });
    // Fewer spells than the place: the last page.
    expect(bookPage(spells(5), 16, 4).page).toBe(1);
  });
});

it("a spell's key is that of the first slot that holds it and has one", () => {
  const { bars, bindings } = initial().profiles[0].config;
  const [first, second, third] = bars[0].slots.map((slot) => slot.id);
  const slots = [
    { id: first, ability: "pulse" as const },
    { id: second, ability: "pulse" as const },
    { id: third, ability: "mend" as const },
  ];
  const chord = (code: string, shift = false) => ({
    code,
    shift,
    ctrl: false,
    alt: false,
    meta: false,
  });
  const keys = spellKeys([{ ...bars[0], slots }], {
    ...bindings,
    [`slot:${first}`]: [null, null],
    [`slot:${second}`]: [null, chord("Digit2", true)],
    [`slot:${third}`]: [null, null],
  });
  expect([...keys]).toEqual([
    ["pulse", { full: "Shift+2", short: shortLabel(chord("Digit2", true)) }],
  ]);
});

import { describe, expect, it } from "vitest";
import {
  FARTHEST,
  NEAREST,
  fit,
  isLocal,
  lines,
  numbers,
  range,
  turned,
  withNumber,
} from "../../web/dev/infusion-looks";
import shipped from "../../assets/data/visuals.toml?raw";

const text = `# One
[glows.glow-one]
tint = { core = "gold-5", glow = "ember-4" }
lean = { toward = "gold-3", by = 0.3 }
pattern = "forge"
body = 1.7 # bright
pulse = [0.45, 1.6]
trail = { emit = ["gw-rag"], speed = 7.5 }
drift = -0.5
shed = [
  { emit = ["gw-2"], from = 0.2 },
]

# Two (rare): body = 9.
[glows.glow-two]
body = 2.0
`;

describe("an infusion's numbers", () => {
  it("are found in their own section, tables and lists too", () => {
    expect(numbers(text, "glow-one").map(({ key, value }) => [key, value])).toEqual([
      ["lean.by", 0.3],
      ["body", 1.7],
      ["pulse.0", 0.45],
      ["pulse.1", 1.6],
      ["trail.speed", 7.5],
      ["drift", -0.5],
    ]);
    expect(numbers(text, "glow-two")).toHaveLength(1);
    expect(numbers(text, "glow-on")).toEqual([]);
  });

  it("change alone, the rest of the file as it was", () => {
    const edited = withNumber(text, "glow-one", "pulse.1", 2);
    expect(edited).toBe(text.replace("[0.45, 1.6]", "[0.45, 2.0]"));
    expect(withNumber(text, "glow-two", "body", 1.23456)).toBe(
      text.replace("body = 2.0", "body = 1.2346"),
    );
    expect(withNumber(text, "glow-one", "nothing", 1)).toBe(text);
  });

  it("are copied without the next one's comment", () => {
    expect(lines(text, "glow-one")).toBe(
      text.slice(text.indexOf("[glows.glow-one]"), text.indexOf("\n# Two")),
    );
    expect(lines(text, "glow-two")).toBe("[glows.glow-two]\nbody = 2.0\n");
  });

  it("are all in reach of their sliders in the shipped file", () => {
    const ids = [...shipped.matchAll(/^\[glows\.([a-z-]+)\]$/gm)].map((match) => match[1]);
    expect(ids).toHaveLength(16);
    for (const id of ids) {
      const found = numbers(shipped, id);
      expect(found.length).toBeGreaterThan(5);
      for (const { key, value } of found) {
        const [min, max] = range(key, value);
        expect(value, `${id} ${key}`).toBeGreaterThanOrEqual(min);
        expect(value, `${id} ${key}`).toBeLessThanOrEqual(max);
      }
    }
  });
});

describe("the lab's camera", () => {
  it("turns with a drag and keeps its reach", () => {
    expect(turned([0, 0, 1], -10, 0)[0]).toBeCloseTo(0.08);
    expect(turned([0, 0, 1], 0, 9999)[1]).toBeLessThan(Math.PI / 2);
    expect(turned([0, 0, 1], 0, 0, -99999)[2]).toBe(NEAREST);
    expect(turned([0, 0, 1], 0, 0, 99999)[2]).toBe(FARTHEST);
  });
  it("fits what is wide into a narrow view from farther off", () => {
    expect(fit(0.4, 1.35, 2)).toBeCloseTo((1.35 / 1.125) * 1.3);
    expect(fit(3, 1.35, 0.6)).toBeGreaterThan(fit(3, 1.35, 2));
  });
});

it("listens to this computer alone", () => {
  expect(isLocal("http://127.0.0.1:8021")).toBe(true);
  for (const origin of ["https://example.com", "http://127.0.0.1.example.com:80", "null"])
    expect(isLocal(origin)).toBe(false);
});

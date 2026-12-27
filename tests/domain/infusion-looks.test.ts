import { describe, expect, it } from "vitest";
import {
  FARTHEST,
  NEAREST,
  copied,
  colors,
  fit,
  isLocal,
  layerRange,
  layers,
  lines,
  numbers,
  range,
  shows,
  turned,
  withSmoke,
  withValue,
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

const nested = `[glows.glow-three]
coat = { light = 1.0, cards = 144, extra = [0.1, -2.0], plasma = {
    mid_color = [0.2, 1.0, 0.4], # green
    arcs = 6,
} }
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

  it("are found in tables within tables, over more than one line", () => {
    expect(numbers(nested, "glow-three").map(({ key, value }) => [key, value])).toEqual([
      ["coat.light", 1],
      ["coat.cards", 144],
      ["coat.extra.0", 0.1],
      ["coat.extra.1", -2],
      ["coat.plasma.mid_color.0", 0.2],
      ["coat.plasma.mid_color.1", 1],
      ["coat.plasma.mid_color.2", 0.4],
      ["coat.plasma.arcs", 6],
    ]);
  });

  it("stay whole where something is counted: the engine takes no part of a card", () => {
    expect(withValue(nested, "glow-three", "coat.plasma.arcs", 11.7)).toContain("arcs = 12,");
    expect(withValue(nested, "glow-three", "coat.cards", 168)).toContain("cards = 168,");
    expect(range("glow-thunder-vein", "coat.cards", 144)).toEqual([0, 240, 24]);
  });

  it("change alone, the rest of the file as it was", () => {
    const edited = withValue(text, "glow-one", "pulse.1", 2);
    expect(edited).toBe(text.replace("[0.45, 1.6]", "[0.45, 2.0]"));
    expect(withValue(text, "glow-two", "body", 1.23456)).toBe(
      text.replace("body = 2.0", "body = 1.23456"),
    );
    expect(withValue(text, "glow-one", "nothing", 1)).toBe(text);
  });

  it("are copied without the next one's comment", () => {
    expect(lines(text, "glow-one")).toBe(
      text.slice(text.indexOf("[glows.glow-one]"), text.indexOf("\n# Two")),
    );
    expect(lines(text, "glow-two")).toBe("[glows.glow-two]\nbody = 2.0\n");
  });

  it("are all in reach of their sliders in the shipped file", () => {
    const ids = [...shipped.matchAll(/^\[glows\.([a-z-]+)\]$/gm)].map((match) => match[1]);
    expect(ids).toHaveLength(17);
    for (const id of ids) {
      const found = numbers(shipped, id);
      expect(found.length).toBeGreaterThan(5);
      for (const { key, value } of found) {
        const [min, max] = range(id, key, value);
        expect(value, `${id} ${key}`).toBeGreaterThanOrEqual(min);
        expect(value, `${id} ${key}`).toBeLessThanOrEqual(max);
      }
    }
  });
});

const smoky = `${text}
[glows.glow-smoky]
tint = { core = "gold-5", glow = "ember-4" }
coat = { light = 1.0, fringe = 0.0, reach = 1.0 }
body = 2.0
trail = { emit = ["gw-rag"], speed = 7.5 }
shed = [{ emit = ["gw-curl"], fog = true }, { emit = ["gw-bits"], from = 0.5 }]

[emitters.gw-rag]
sprite = "ribbon-ink"

[emitters.gw-curl]
sprite = "fog-curl"
rate = 8
size = [0.2, 0.3]
color = ["stone-7", "glow"] # pale
hot = "sky-8"
alpha = [0.0, 0.8, 0.0]

[emitters.gw-bits]
sprite = "spark-streak"
rate = 12
`;

describe("what an infusion sheds", () => {
  it("is found with its kind", () => {
    expect(layers(smoky, "glow-smoky").map(({ id, what }) => [id, what])).toEqual([
      ["gw-rag", "Trail"],
      ["gw-curl", "Smoke"],
      ["gw-bits", "Sparks"],
    ]);
  });

  it("takes another color", () => {
    const found = colors(smoky, "gw-curl", "emitters").map(({ key, value }) => [key, value]);
    expect(found).toEqual([
      ["color.0", "stone-7"],
      ["color.1", "glow"],
      ["hot", "sky-8"],
    ]);
    expect(withValue(smoky, "gw-curl", "color.1", "leaf-4", "emitters")).toBe(
      smoky.replace('"stone-7", "glow"]', '"stone-7", "leaf-4"]'),
    );
  });

  it("is changed all at once, within what the engine takes; sparks are not smoke", () => {
    const thick = withSmoke(smoky, "glow-smoky", { amount: 2, thickness: 3 }, []);
    expect(thick).toBe(
      smoky.replace("rate = 8", "rate = 16").replace("0.0, 0.8, 0.0", "0.0, 1.0, 0.0"),
    );
    expect(withSmoke(smoky, "glow-smoky", {}, ["gw-bits"])).toContain("rate = 0.001");
    expect(withSmoke(smoky, "glow-smoky", {}, [])).toBe(smoky);
  });

  it("is copied where it was changed", () => {
    const edited = withValue(smoky, "gw-curl", "rate", 9.5, "emitters");
    expect(copied(smoky, smoky, "glow-smoky")).not.toContain("[emitters");
    expect(copied(smoky, edited, "glow-smoky")).toContain("[emitters.gw-curl]");
    expect(copied(smoky, edited, "glow-smoky")).not.toContain("[emitters.gw-bits]");
  });

  it("leaves out the numbers that draw nothing on a painted blade", () => {
    const shown = (key: string) => shows(smoky, "glow-smoky", key);
    expect(["body", "coat.light", "coat.reach", "trail.speed"].map(shown)).toEqual([
      false,
      true,
      false,
      true,
    ]);
    expect(shows(text, "glow-one", "body")).toBe(true);
  });

  it("is all in reach of its sliders in the shipped file", () => {
    for (const [, id] of shipped.matchAll(/^\[glows\.(glow-[a-z-]+)\]$/gm))
      for (const layer of layers(shipped, id))
        for (const { key, value } of numbers(shipped, layer.id, "emitters")) {
          const [min, max] = layerRange(key, value);
          expect(value, `${layer.id} ${key}`).toBeGreaterThanOrEqual(min);
          expect(value, `${layer.id} ${key}`).toBeLessThanOrEqual(max);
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

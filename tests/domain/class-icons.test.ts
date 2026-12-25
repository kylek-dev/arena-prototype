import { describe, expect, it } from "vitest";
import { iconImage, SPELLS } from "../../web/src/domain/abilities/catalog";
import { classEmblem, PASSIVE_SYMBOL, passivesOf } from "../../web/src/domain/class-icons";
import { CLASSES } from "../../web/src/generated/spells.js";

// A class's passive icons and emblem (ADR 0120, amended in Phase 3 step d):
// found by the ids the class table carries, with a fallback while the
// files are not prepared.

const FILES = {
  "../assets/icons/spells/spectacle-128.webp": "s1.webp",
  "../assets/icons/spells/spectacle-256.webp": "s2.webp",
  "../assets/icons/spells/gladiator-emblem-128.webp": "e1.webp",
  "../assets/icons/spells/gladiator-emblem-256.webp": "e2.webp",
  // Only one size: not prepared.
  "../assets/icons/spells/half-128.webp": "h1.webp",
};

describe("passive icons", () => {
  it("shows a passive's prepared icon, else its symbol", () => {
    const passives = passivesOf(
      {
        passives: [
          { id: "spectacle", name: "Spectacle", icon: "spectacle" },
          { id: "half", name: "Half", icon: "half" },
          { id: "keen", name: "Keen", icon: null },
          { id: "lost", name: "Lost", icon: "lost" },
        ],
      },
      FILES,
    );
    expect(passives.map((passive) => passive.name)).toEqual(["Spectacle", "Half", "Keen", "Lost"]);
    expect(passives[0].icon).toEqual({ x1: "s1.webp", x2: "s2.webp" });
    for (const passive of passives.slice(1)) {
      expect(passive.icon, passive.id).toBeUndefined();
      expect(passive.symbol).toBe(PASSIVE_SYMBOL);
    }
    // Text presentation, never a colour emoji.
    expect(PASSIVE_SYMBOL.endsWith("︎")).toBe(true);
  });

  it("picks up every prepared passive icon the table names", () => {
    const named = CLASSES.flatMap((row) => row.passives).filter((passive) => passive.icon);
    expect(named.length).toBeGreaterThan(0);
    for (const row of CLASSES) {
      for (const passive of passivesOf(row)) {
        const icon = row.passives.find((entry) => entry.id === passive.id)?.icon ?? null;
        expect(passive.icon, passive.id).toEqual(iconImage(icon));
      }
    }
  });
});

describe("passive texts", () => {
  it("say what a passive does: its own text, else the tooltip of the ability of its name", () => {
    const [own, borne, none] = passivesOf({
      passives: [
        { id: "own", name: "Own", icon: null, text: "Builds 1.", ability: "brimming" },
        { id: "borne", name: "Brimming", icon: null, ability: "brimming" },
        { id: "none", name: "None", icon: null },
      ],
    });
    expect(own.text).toBe("Builds 1.");
    expect(borne.text).toBe(SPELLS.brimming.description);
    expect(borne.text).not.toMatch(/[{}]/);
    expect(none.text).toBeUndefined();
  });

  it("leave no passive of a playable class without one", () => {
    const passives = CLASSES.filter((row) => row.playable && !row.id.startsWith("test")).flatMap(
      (row) => passivesOf(row),
    );
    expect(passives.length).toBeGreaterThan(0);
    for (const passive of passives) expect(passive.text, passive.id).toBeTruthy();
  });
});

describe("class emblems", () => {
  it("shows the emblem once both sizes are prepared, else nothing", () => {
    expect(classEmblem({ emblem: "gladiator-emblem" }, FILES)).toEqual({
      x1: "e1.webp",
      x2: "e2.webp",
    });
    expect(classEmblem({ emblem: "half" }, FILES)).toBeUndefined();
    expect(classEmblem({ emblem: "missing" }, FILES)).toBeUndefined();
    expect(classEmblem({ emblem: null }, FILES)).toBeUndefined();
  });

  it("names emblems only on classes, each its own", () => {
    const emblems = CLASSES.flatMap((row) => (row.emblem ? [row.emblem] : []));
    expect(emblems.length).toBeGreaterThan(0);
    expect(new Set(emblems).size).toBe(emblems.length);
  });
});

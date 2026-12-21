import { describe, expect, it } from "vitest";
import catalogueText from "../../crates/arena-world/src/economy/catalogue.json?raw";
import { infusionIcon } from "../../web/src/domain/infusion-icons";

// Infusions (weapon glows, ADR 0150): each catalogue glow's icon, both sizes.
describe("infusion icons", () => {
  it("finds both sizes of every catalogue glow's icon", () => {
    const catalogue = JSON.parse(catalogueText) as {
      items: { id: string; kind: string; icon?: string }[];
    };
    const glows = catalogue.items.filter((item) => item.kind === "weapon_glow");
    expect(glows.length).toBeGreaterThanOrEqual(16);
    for (const glow of glows) {
      expect(glow.icon).toBe(`infusions/${glow.id}`);
      const icon = infusionIcon(glow.id);
      expect(icon, glow.id).toBeDefined();
      expect(icon?.x1).toContain(`${glow.id}-128`);
      expect(icon?.x2).toContain(`${glow.id}-256`);
    }
  });

  it("has none for an unknown id, one size alone or a path", () => {
    const files = { "../x/glow-half-128.webp": "h1.webp" };
    expect(infusionIcon("glow-half", files)).toBeUndefined();
    expect(infusionIcon("glow-nothing")).toBeUndefined();
    expect(infusionIcon("../spells/clout")).toBeUndefined();
  });
});

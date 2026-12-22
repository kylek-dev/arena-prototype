import { describe, expect, it } from "vitest";
import { barText } from "../../web/src/domain/units/bar-text";
import { defaultConfig, validateConfig } from "../../web/src/domain/preferences/schema";

describe("bar text", () => {
  it("writes the actual value", () => {
    expect(barText(3232, 3232, "actual")).toBe("3,232/3,232");
    expect(barText(0, 100, "actual")).toBe("0/100");
    // Health at scale (ADR 0094).
    expect(barText(22_500, 30_000, "actual")).toBe("22,500/30,000");
    expect(barText(1, 30_000, "percent")).toBe("1%");
    expect(barText(29_999, 30_000, "percent")).toBe("99%");
  });

  it("writes a percentage that never hides a sliver or a scratch", () => {
    expect(barText(3232, 3232, "percent")).toBe("100%");
    expect(barText(1616, 3232, "percent")).toBe("50%");
    expect(barText(0, 3232, "percent")).toBe("0%");
    expect(barText(1, 3232, "percent")).toBe("1%");
    expect(barText(3231, 3232, "percent")).toBe("99%");
    expect(barText(5, 0, "percent")).toBe("0%");
  });

  it("defaults to the actual value, always shown, and cleans saved values", () => {
    expect(defaultConfig().barText).toEqual({ style: "actual", show: "always" });
    const { barText: _, ...old } = defaultConfig();
    expect(validateConfig(old).barText).toEqual({ style: "actual", show: "always" });
    expect(
      validateConfig({ ...old, barText: { style: "percent", show: "hover" } }).barText,
    ).toEqual({ style: "percent", show: "hover" });
    expect(validateConfig({ ...old, barText: { style: "fraction", show: 1 } }).barText).toEqual({
      style: "actual",
      show: "always",
    });
  });
});

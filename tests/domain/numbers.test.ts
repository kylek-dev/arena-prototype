import { describe, expect, it } from "vitest";
import { formatAmount, formatShort } from "../../web/src/domain/numbers";

describe("amounts as text (ADR 0094)", () => {
  it("writes exact amounts with a comma between groups of three digits", () => {
    expect(formatAmount(0)).toBe("0");
    expect(formatAmount(7)).toBe("7");
    expect(formatAmount(999)).toBe("999");
    expect(formatAmount(1_000)).toBe("1,000");
    expect(formatAmount(7_500)).toBe("7,500");
    expect(formatAmount(30_000)).toBe("30,000");
    expect(formatAmount(1_234_567)).toBe("1,234,567");
    // The largest 32-bit amount the wire may carry.
    expect(formatAmount(4_294_967_295)).toBe("4,294,967,295");
    expect(formatAmount(-1_234)).toBe("-1,234");
    expect(formatAmount(12_345.9)).toBe("12,345");
    expect(formatAmount(Number.NaN)).toBe("—");
  });

  it("shortens large amounts for tight spaces, never rounding up", () => {
    expect(formatShort(0)).toBe("0");
    expect(formatShort(9_000)).toBe("9,000");
    expect(formatShort(9_999)).toBe("9,999");
    expect(formatShort(10_000)).toBe("10k");
    expect(formatShort(12_500)).toBe("12.5k");
    expect(formatShort(12_549)).toBe("12.5k");
    expect(formatShort(29_999)).toBe("29.9k");
    expect(formatShort(30_000)).toBe("30k");
    expect(formatShort(999_999)).toBe("999.9k");
    expect(formatShort(1_000_000)).toBe("1M");
    expect(formatShort(1_250_000)).toBe("1.2M");
    expect(formatShort(999_999_999)).toBe("999.9M");
    expect(formatShort(4_294_967_295)).toBe("4.2B");
    expect(formatShort(-12_500)).toBe("-12.5k");
    expect(formatShort(-0.5)).toBe("0");
    expect(formatShort(Number.POSITIVE_INFINITY)).toBe("—");
  });
});

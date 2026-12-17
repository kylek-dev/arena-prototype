import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { type Aura, isStealthed, validateAuras } from "../../web/src/domain/units/auras";
import { auraEffectLabel } from "../../web/src/features/auras/AuraIcons";
import { StealthTint } from "../../web/src/features/stealth/StealthTint";
import { engine } from "../../web/src/state/session";
import { snapshot } from "./fixtures";

// Stealth on the HUD (ADR 0112): its aura, and the tint over the screen of
// a stealthed player.

const veil: Aura = {
  spell: "test_veil",
  kind: "stealth",
  control: null,
  debuff: false,
  remainingTicks: 150,
  durationTicks: 180,
  amount: 0,
  caster: "Player",
};

function hold(auras: Aura[], spectating = false) {
  const base = snapshot();
  act(() => engine.set({ ...base, spectating, player: { ...base.player, auras } }));
}

describe("stealth (ADR 0112)", () => {
  beforeEach(() => {
    engine.set(snapshot());
    render(<StealthTint />);
  });
  afterEach(cleanup);

  it("validates and names a stealth aura", () => {
    expect(validateAuras([veil])).toEqual([veil]);
    expect(isStealthed([veil])).toBe(true);
    expect(isStealthed([])).toBe(false);
    expect(isStealthed(undefined)).toBe(false);
    expect(auraEffectLabel(veil)).toBe("Stealthed");
  });

  it("tints the screen only while the player is stealthed", () => {
    expect(screen.queryByTestId("stealth-tint")).toBeNull();
    hold([veil]);
    expect(screen.getByTestId("stealth-tint").getAttribute("aria-hidden")).toBe("true");
    hold([]);
    expect(screen.queryByTestId("stealth-tint")).toBeNull();
    // A spectator has no self to tint.
    hold([veil], true);
    expect(screen.queryByTestId("stealth-tint")).toBeNull();
  });
});

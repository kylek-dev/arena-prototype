import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import { initial } from "../../web/src/domain/preferences/schema";
import { InterfaceSettings } from "../../web/src/features/settings/InterfaceSettings";
import { UnitFrame } from "../../web/src/features/unit-frames/UnitFrame";
import { config, persistence, preferences } from "../../web/src/state/config";

beforeEach(() => preferences.set(initial()));
afterEach(() => {
  cleanup();
  clearTimeout(persistence.timer);
});

it("the alert settings turn the frames' pulses on and off and move their thresholds", () => {
  const unit = { id: "u", name: "U", health: 30, maxHealth: 100, resource: 15, maxResource: 100 };
  render(
    <>
      <InterfaceSettings />
      <UnitFrame role="player" unit={unit} />
    </>,
  );
  const frame = document.querySelector(".unit-frame")!;
  // 30% health is above the default 25%; 15% resource is below 20%.
  expect(frame.classList.contains("low-health")).toBe(false);
  expect(frame.classList.contains("low-resource")).toBe(true);
  fireEvent.change(screen.getByLabelText("Low health below"), { target: { value: "30" } });
  expect(config().alerts.lowHealth.threshold).toBe(30);
  expect(frame.classList.contains("low-health")).toBe(true);
  fireEvent.click(screen.getByRole("checkbox", { name: "Low health alert" }));
  expect(frame.classList.contains("low-health")).toBe(false);
  expect((screen.getByLabelText("Low health below") as HTMLInputElement).disabled).toBe(true);
  fireEvent.click(screen.getByRole("checkbox", { name: "Low resource alert" }));
  expect(config().alerts.lowResource.enabled).toBe(false);
  expect(frame.classList.contains("low-resource")).toBe(false);
});

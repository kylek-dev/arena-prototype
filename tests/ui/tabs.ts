import { fireEvent, screen } from "@testing-library/react";

/** Opens the tab called `name`. Radix opens one on the press, not the click,
 * and holds its name twice (one copy is hidden by CSS). */
export function openTab(name: string) {
  fireEvent.mouseDown(screen.getByRole("tab", { name: new RegExp(`^${name}`) }), { button: 0 });
}

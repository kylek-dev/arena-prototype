import { fireEvent, screen, within } from "@testing-library/react";

const spells = () => within(screen.getByRole("group", { name: "Known spells" }));

/** Turns the open Spellbook to its first page. */
function toFirstPage() {
  const previous = screen.getByRole<HTMLButtonElement>("button", { name: "Previous page" });
  while (!previous.disabled) fireEvent.click(previous);
}

/** The labels of every spell in the open Spellbook, page after page; it is
 * left open at the first. */
export function everySpell(): (string | null)[] {
  toFirstPage();
  const next = screen.getByRole<HTMLButtonElement>("button", { name: "Next page" });
  const labels: (string | null)[] = [];
  for (;;) {
    labels.push(
      ...spells()
        .getAllByRole("button")
        .map((spell) => spell.getAttribute("aria-label")),
    );
    if (next.disabled) break;
    fireEvent.click(next);
  }
  toFirstPage();
  return labels;
}

/** The spell called `name`, on whichever page it is: the book is left there. */
export function findSpell(name: string): HTMLElement {
  toFirstPage();
  const next = screen.getByRole<HTMLButtonElement>("button", { name: "Next page" });
  for (;;) {
    const spell = spells().queryByRole("button", { name: `${name} spell` });
    if (spell) return spell;
    if (next.disabled) throw new Error(`${name} is on no page`);
    fireEvent.click(next);
  }
}

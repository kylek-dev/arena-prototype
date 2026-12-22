import { afterEach, beforeEach, expect, it } from "vitest";
import { installFocusPolicy } from "../../web/src/runtime/focus";

// A browser blurs the canvas, runs that blur's microtasks, and only then
// focuses what was clicked. jsdom moves focus in one step, so the blur is
// sent by hand here, as the browser orders it.
let controller: AbortController;
let canvas: HTMLCanvasElement;
let field: HTMLTextAreaElement;
let button: HTMLButtonElement;
beforeEach(() => {
  document.body.innerHTML =
    '<canvas id="arena" tabindex="0"></canvas><section role="dialog"><textarea></textarea><button>Go</button></section>';
  canvas = document.querySelector("canvas")!;
  field = document.querySelector("textarea")!;
  button = document.querySelector("button")!;
  controller = new AbortController();
  installFocusPolicy(canvas, controller.signal, () => {});
  canvas.focus();
});
afterEach(() => controller.abort());

/** The canvas loses focus to `next`, as a browser does it: blur first,
 * then the page holds focus while the blur's microtasks run, then `next`
 * takes it, unless the game took focus back in between (a browser then
 * drops the click's focus). */
async function clickAway(next: HTMLElement) {
  let stolen = false;
  const focus = canvas.focus.bind(canvas);
  canvas.focus = (options?: FocusOptions) => {
    stolen = true;
    focus(options);
  };
  const active = Object.getOwnPropertyDescriptor(Document.prototype, "activeElement")!;
  Object.defineProperty(document, "activeElement", {
    configurable: true,
    get: () => document.body,
  });
  canvas.dispatchEvent(new FocusEvent("blur", { relatedTarget: next }));
  document.dispatchEvent(new FocusEvent("focusout", { relatedTarget: next }));
  await Promise.resolve();
  Object.defineProperty(document, "activeElement", active);
  canvas.focus = focus;
  if (!stolen) next.focus();
  await Promise.resolve();
}

it("lets a click into a text field in a window keep focus (the Rites window)", async () => {
  await clickAway(field);
  expect(document.activeElement).toBe(field);
});

it("still returns focus to the game from a button", async () => {
  await clickAway(button);
  button.click();
  await Promise.resolve();
  expect(document.activeElement).toBe(canvas);
});

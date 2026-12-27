// What the infusion tools share inside the hidden browser (lab.sh).
import { readFileSync } from "node:fs";
import { chromium } from "playwright-core";

export const job = JSON.parse(readFileSync("job.json", "utf8"));
export const WEAPONS = { D: "weapons/moonlit-voidblade.glb", G: "weapons/gladiator-greatsword.glb" };

export const browser = (...more) =>
  chromium.launch({
    executablePath: process.env.CHROME ?? "C:/Program Files/Google/Chrome/Application/chrome.exe",
    headless: false,
    args: ["--headless=new", "--mute-audio", ...more],
  });

/** The lab open on one look, its engine started. `page.bad` holds the errors. */
export async function lab(b, { width, height, ...look }) {
  const page = await b.newPage({ viewport: { width, height } });
  // Else a hidden page takes the user's real mouse.
  await page.addInitScript(() => {
    Element.prototype.requestPointerLock = async () => {};
  });
  page.bad = [];
  page.on("console", (m) => /ERROR|panicked|\.wesl/.test(m.text()) && page.bad.push(m.text().slice(0, 400)));
  page.on("pageerror", (e) => page.bad.push(String(e).slice(0, 300)));
  const q = new URLSearchParams({
    bare: "1",
    glow: look.glow ?? job.glow,
    versions: job.version,
    renderer: look.renderer ?? job.renderer,
    weapon: WEAPONS[look.weapon] ?? look.weapon,
    background: look.background || "stone",
    motion: look.motion || "still",
  });
  // In the address, never by its button: the lab moves close once the engine has
  // measured the weapon, which undid the button in the slower renderer.
  const view = look.far ? job.gameView : look.view;
  if (view) q.set("view", view);
  await page.goto(`http://127.0.0.1:${job.port}/dev/infusions.html?${q}`);
  await page
    .waitForFunction(
      () => {
        const s = [...document.querySelectorAll(".state")];
        return s.length && s.every((e) => !e.textContent.includes("Loading"));
      },
      null,
      { timeout: 40000 },
    )
    .catch(() => page.bad.push("the engine never started"));
  return page;
}

/** What went wrong on it, as a word: engine errors, and files the lab refused
 * (it then goes on showing the last good ones). */
export async function faults(page) {
  const said = await page.locator("body").innerText();
  const refused = said.split("\n").filter((line, k, all) =>
    /last good one is still shown/.test(line) || /last good one is still shown/.test(all[k - 1] ?? ""));
  const all = [...new Set([...page.bad, ...refused])];
  return all.length ? `ERRORS, do not judge this picture: ${all.join(" | ")}` : "no errors";
}

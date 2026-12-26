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
  page.on("console", (m) => /ERROR|panicked/.test(m.text()) && page.bad.push(m.text().slice(0, 400)));
  page.on("pageerror", (e) => page.bad.push(String(e).slice(0, 300)));
  const q = new URLSearchParams({
    glow: look.glow ?? job.glow,
    versions: job.version,
    renderer: look.renderer ?? job.renderer,
    weapon: WEAPONS[look.weapon] ?? look.weapon,
    background: look.background || "stone",
    motion: look.motion || "still",
  });
  if (look.view) q.set("view", look.view);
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
  if (look.far) await page.getByText("Game distance").click();
  return page;
}

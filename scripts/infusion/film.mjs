import { mkdirSync } from "node:fs";
import { browser, job, lab } from "./lab.mjs";

// A browser for each: pages of one browser wait for each other.
const film = async ({ label, ...look }, n) => {
  mkdirSync(`s${n}`);
  const b = await browser();
  const page = await lab(b, { width: 1100, height: 1000, ...look });
  await page.waitForTimeout(12000);
  await page.getByText("Pause", { exact: true }).click();
  const next = page.getByText("Next frame", { exact: true });
  for (let i = 0; i < job.frames; i++) {
    await next.click();
    await next.click();
    await page.waitForTimeout(60);
    await page.screenshot({
      path: `s${n}/f${String(i).padStart(4, "0")}.jpg`,
      type: "jpeg",
      quality: 92,
      clip: { x: 300, y: 30, width: 800, height: 970 },
    });
  }
  console.log(label, page.bad.length ? page.bad : "no errors");
  await b.close();
};
await Promise.all(job.scenes.map(film));

import { browser, faults, job, lab } from "./lab.mjs";

const b = await browser();
const shot = async ({ name, ...look }) => {
  const page = await lab(b, { width: 1700, height: 2200, ...look });
  await page.waitForTimeout(job.wait);
  await page.screenshot({ path: `${name}.png`, clip: { x: 260, y: 0, width: 1440, height: 2200 } });
  console.log(name, (await page.locator(".state").allTextContents()).join(" "), await faults(page));
  await page.close();
};
const at = job.atOnce ?? 2;
for (let i = 0; i < job.shots.length; i += at) await Promise.all(job.shots.slice(i, i + at).map(shot));
await b.close();

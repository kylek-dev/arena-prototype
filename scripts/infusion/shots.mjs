import { browser, job, lab } from "./lab.mjs";

const b = await browser();
const shot = async ({ name, ...look }) => {
  const page = await lab(b, { width: 1700, height: 2200, ...look });
  await page.waitForTimeout(job.wait);
  await page.screenshot({ path: `${name}.png`, clip: { x: 260, y: 0, width: 1440, height: 2200 } });
  console.log(name, (await page.locator(".state").allTextContents()).join(" "), page.bad.length ? page.bad : "no errors");
  await page.close();
};
for (let i = 0; i < job.shots.length; i += 2) await Promise.all(job.shots.slice(i, i + 2).map(shot));
await b.close();

import { mkdirSync, writeFileSync } from "node:fs";
import { browser, faults, job, lab } from "./lab.mjs";
// Live, not stepped: a held clock has no speed for the shaders to read.
const film = async ({ label, ...look }, n) => {
  mkdirSync(`s${n}`);
  const b = await browser();
  const page = await lab(b, { width: 1100, height: 1000, ...look });
  await page.waitForTimeout(12000);
  const cdp = await page.context().newCDPSession(page);
  const got = [];
  cdp.on("Page.screencastFrame", (e) => {
    got.push([e.metadata.timestamp, e.data]);
    cdp.send("Page.screencastFrameAck", { sessionId: e.sessionId }).catch(() => {});
  });
  await cdp.send("Page.startScreencast", { format: "jpeg", quality: 92, everyNthFrame: 1 });
  await page.waitForTimeout((job.frames / 30) * 1000 + 600);
  await cdp.send("Page.stopScreencast");
  for (let i = 0; i < job.frames; i++) {
    const at = got[0][0] + 0.2 + i / 30;
    const best = got.reduce((a, c) => (Math.abs(c[0] - at) < Math.abs(a[0] - at) ? c : a));
    writeFileSync(`s${n}/f${String(i).padStart(4, "0")}.jpg`, Buffer.from(best[1], "base64"));
  }
  console.log(label, got.length, "frames", await faults(page));
  await b.close();
};
for (const [n, s] of job.scenes.entries()) await film(s, n);

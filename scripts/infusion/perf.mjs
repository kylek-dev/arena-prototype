import { browser, faults, job, lab } from "./lab.mjs";

const b = await browser("--disable-gpu-vsync", "--disable-frame-rate-limit");
const take = (frame) =>
  frame.evaluate(
    () =>
      new Promise((done) => {
        const t = [];
        const first = performance.now();
        let last = first;
        const go = (now) => {
          t.push(now - last);
          last = now;
          now - first < 1300 ? requestAnimationFrame(go) : done(t.slice(2));
        };
        requestAnimationFrame(go);
      }),
  );
for (const renderer of ["webgpu", "webgl2"])
  for (const { name, ...look } of job.cases)
    for (const [kind, glow] of [["plain", ""], ["with", job.glow]]) {
      const page = await lab(b, { width: 1920, height: 1080, renderer, glow, ...look });
      await page.waitForTimeout(12000);
      const frame = page.frames().find((f) => f.url().includes("infusion-view")) ?? page.mainFrame();
      const said = [];
      for (let k = 0; k < 5; k++) {
        const t = (await take(frame)).sort((x, y) => x - y);
        const mean = t.reduce((x, y) => x + y, 0) / t.length;
        said.push(`${mean.toFixed(2)}/${t[Math.floor(t.length * 0.95)].toFixed(1)}`);
        await page.waitForTimeout(200);
      }
      // Held still for the proof: two swings are never in the same place.
      await page.getByText("Still", { exact: true }).dispatchEvent("click");
      await page.waitForTimeout(1500);
      await page.screenshot({ path: `p-${renderer}-${name}-${kind}.png` });
      console.log(renderer, name, kind, "mean/95% ms:", said.join("  "), await faults(page));
      await page.close();
    }
await b.close();

import { readFileSync } from "node:fs";

/** Vite plugin: every bundled font's licence (OFL-1.1 asks for it beside the
 * font), in `assets/licenses` of the site.
 * @returns {import("vite").Plugin} */
export function fontLicences() {
  return {
    name: "font-licences",
    apply: "build",
    generateBundle() {
      const { dependencies } = JSON.parse(readFileSync("package.json", "utf8"));
      for (const font of Object.keys(dependencies).filter((name) => name.startsWith("@fontsource")))
        this.emitFile({
          type: "asset",
          fileName: `assets/licenses/font-${font.split("/")[1]}-OFL.txt`,
          source: readFileSync(`node_modules/${font}/LICENSE`),
        });
    },
  };
}

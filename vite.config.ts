import { defineConfig } from "vite";
import { fontLicences } from "./scripts/font-licences.mjs";
import { infusionLabServer } from "./scripts/infusion-lab-server.mjs";
import { liveCodeServer } from "./scripts/live-code-server.mjs";
import { liveDataServer } from "./scripts/live-data-server.mjs";
import { mapEditorServer } from "./scripts/map-editor-server.mjs";

export default defineConfig(({ mode }) => ({
  root: "web",
  // Local-only map loading and saving for the in-game editor (dev/preview),
  // the infusion lab when its script starts it, data files as they are saved
  // and Rust code while the game runs (dev).
  plugins: [
    mapEditorServer(),
    infusionLabServer(),
    liveDataServer(),
    liveCodeServer(),
    fontLicences(),
  ],
  base: "./",
  publicDir: "public",
  build: {
    outDir: "../dist",
    emptyOutDir: true,
    // Hundreds of megabytes of art: a quick build links them in instead
    // (scripts/build-quick.sh).
    copyPublicDir: mode !== "quick",
    rollupOptions: {
      // The game, and the privacy notice that Play online links to.
      // Relative to the package root, where npm runs every script.
      input: { main: "web/index.html", privacy: "web/privacy.html" },
      onwarn(warning, warn) {
        // This application is intentionally client-only. Radix publishes the
        // same entry points for RSC consumers; their directives are irrelevant
        // here. Keep every other build warning visible.
        if (
          warning.code === "MODULE_LEVEL_DIRECTIVE" &&
          warning.message.includes('"use client"') &&
          warning.id?.includes("/node_modules/")
        )
          return;
        warn(warning);
      },
    },
  },
  server: {
    host: "127.0.0.1",
    port: 8000,
    // The front door (`scripts/dev-door.sh`) on the page's own origin, as a
    // deployment's reverse proxy does: match links, the lobby and the queue.
    // Preview uses the same proxy.
    proxy: { "/api": { target: "http://127.0.0.1:8090", ws: true } },
  },
}));

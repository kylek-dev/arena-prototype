import { defineConfig } from "vitest/config";
export default defineConfig({
  test: {
    include: ["tests/domain/**/*.test.ts", "tests/ui/**/*.test.tsx"],
    environment: "jsdom",
    // Every file in a context of its own, as with the default pool, but jsdom
    // is loaded once for each worker and not 160 times: less than half the time.
    pool: "vmThreads",
    setupFiles: ["tests/ui/setup.ts"],
    restoreMocks: true,
    // Only against a test that hangs: other checks share the processor.
    testTimeout: 120_000,
  },
});

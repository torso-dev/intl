import { defineConfig } from "vitest/config";
import type { TestProjectInlineConfiguration } from "vitest/config";

/**
 * The same suites run on both engines Node can use. The tests import the web entry
 * (`src/index.web.ts`, `src/intl.web.ts`); the `node` project points those imports at the native
 * Node entry instead (`src/index.node.ts`, `src/intl.node.ts`). `--project wasm` or
 * `--project node` runs one. TORSO_FORMAT_NATIVE=0 leaves the node project out
 * (scripts/ensure-wasm.ts sets it on platforms with no native package).
 */
const wasm: TestProjectInlineConfiguration = {
  test: {
    name: "wasm",
    environment: "node",
    include: ["test/**/*.test.ts"],
    setupFiles: ["test/setup.ts"],
  },
};

const native: TestProjectInlineConfiguration = {
  resolve: {
    // Exactly as the tests write them. Vite can also look up full paths here, and matching those
    // would make the native entry's own import of the web one import itself.
    alias: [
      { find: /^\.\.\/src\/index\.web\.ts$/, replacement: "../src/index.node.ts" },
      { find: /^\.\.\/src\/intl\.web\.ts$/, replacement: "../src/intl.node.ts" },
    ],
  },
  test: {
    name: "node",
    environment: "node",
    include: ["test/**/*.test.ts"],
    setupFiles: ["test/setup.node.ts"],
  },
};

export default defineConfig({
  test: {
    projects: process.env["TORSO_FORMAT_NATIVE"] === "0" ? [wasm] : [wasm, native],
  },
});

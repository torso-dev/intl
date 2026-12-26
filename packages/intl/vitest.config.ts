import { fileURLToPath } from "node:url";

import { defineConfig } from "vitest/config";
import type { TestProjectInlineConfiguration } from "vitest/config";

/**
 * The same suites on both engines Node can use: Format's wasm build (what browsers run) and its
 * native N-API build (what Node and, through JSI, React Native run). Intl is compiled into both.
 * The native engine also has the build-time half the CLI needs.
 */
const format = (path: string) => fileURLToPath(new URL(`../format/src/${path}`, import.meta.url));

const project = (name: "wasm" | "node"): TestProjectInlineConfiguration => ({
  resolve: {
    alias: [
      { find: /^@torso\/format\/engine$/, replacement: format("engine.ts") },
      {
        find: /^@torso\/format$/,
        replacement: format(name === "wasm" ? "index.web.ts" : "index.node.ts"),
      },
      ...(name === "node"
        ? [{ find: /^(.*\/format\/src\/)index\.web\.ts$/, replacement: "$1index.node.ts" }]
        : []),
    ],
  },
  test: {
    name,
    environment: "node",
    include:
      name === "wasm"
        ? ["test/**/*.test.{ts,tsx}"]
        : ["test/**/*.test.{ts,tsx}", "test/cli/**/*.test.ts"],
    exclude: name === "wasm" ? ["test/cli/**"] : [],
    setupFiles: [name === "wasm" ? "test/setup.ts" : "test/setup.node.ts"],
    fileParallelism: false,
  },
});

export default defineConfig({
  test: {
    projects:
      process.env["TORSO_FORMAT_NATIVE"] === "0"
        ? [project("wasm")]
        : [project("wasm"), project("node")],
  },
});

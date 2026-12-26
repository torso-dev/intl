import { defineConfig } from "tsdown";

export default defineConfig({
  // Web and Node entries: React Native consumes `src/*.native.ts` directly (Metro compiles it, and
  // Codegen reads the Turbo Module spec from `src`). The Node entries also pull in the web build,
  // their fallback when the native library can't load.
  entry: [
    "src/index.web.ts",
    "src/intl.web.ts",
    "src/index.node.ts",
    "src/intl.node.ts",
    "src/engine.ts",
  ],
  format: "esm",
  platform: "neutral",
  external: [/^@ubjs\//, /^@torso\//, "react-native"],
  // One file per source module; keeps `new URL("./generated-web/….wasm", import.meta.url)` valid,
  // and the `import.meta.url` the Node bindings resolve their platform package from.
  unbundle: true,
  dts: true,
  sourcemap: true,
});

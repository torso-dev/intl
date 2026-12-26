import { defineConfig } from "tsdown";

export default defineConfig([
  {
    // The library. React Native reads `src` (Metro resolves `./platform` to `platform.native.tsx`).
    entry: ["src/index.ts", "src/react.tsx"],
    format: "esm",
    platform: "neutral",
    target: "es2022",
    external: [/^@torso\//, "react", "react/jsx-runtime", "react-native"],
    unbundle: true,
    dts: true,
    sourcemap: true,
  },
  {
    // The `torso-intl` CLI: Node only, no types to publish.
    entry: ["src/cli/main.ts"],
    outDir: "dist/cli",
    format: "esm",
    platform: "node",
    target: "node22",
    tsconfig: "tsconfig.cli.json",
    external: [/^@torso\//, /^node:/, "oxc-parser"],
    unbundle: true,
    dts: false,
    clean: false,
    fixedExtension: false,
    sourcemap: true,
  },
]);

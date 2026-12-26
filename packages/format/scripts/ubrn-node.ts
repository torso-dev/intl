// Generates the N-API bindings in src/generated-node from the host cdylib's uniffi metadata. At
// runtime they find the library in the `@torso/format-<triple>` platform package for the machine.
//
// One edit is made to ubrn's output: the generated FFI module imports `@ubjs/node`, whose
// prebuilt addon throws on import where it has no binary (or optional dependencies were left
// out). It imports `../node-runtime` instead, which defers that error to the first call, so
// index.node.ts can catch it and fall back to the wasm engine.
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

import { cargoBuild, hostLibrary, root, workspace } from "./native-target.ts";

execFileSync("cargo", cargoBuild, { cwd: workspace, stdio: "inherit" });
const out = join(root, "src/generated-node");
execFileSync(
  join(root, "node_modules/.bin/ubrn"),
  [
    "generate",
    "napi",
    "bindings",
    "--library",
    hostLibrary,
    "--ts-dir",
    out,
    "--lib-package-base",
    "@torso/format",
    "--lib-node-triple",
    "--no-format",
  ],
  // ubrn reads the crate graph with `cargo metadata`, from the workspace root.
  { cwd: workspace, stdio: "inherit" },
);

const ffi = join(out, "torso_format-ffi.ts");
const source = readFileSync(ffi, "utf8");
const from = 'import lib from "@ubjs/node";';
if (!source.includes(from)) {
  throw new Error(`ubrn-node: expected \`${from}\` in ${ffi}`);
}
writeFileSync(
  ffi,
  source.replace(from, 'import lib from "../node-runtime"; // patched by scripts/ubrn-node.ts'),
);

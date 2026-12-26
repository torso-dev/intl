// Builds the native Node engine for this machine: the FFI crate as a cdylib with the data pack
// compiled in (the `embedded-data` feature, which `cargoBuild` turns on), copied into its platform package,
// packages/format-native/<triple>, which @torso/format lists as an optional dependency.
//
//   node scripts/build-node.ts               build and copy
//   node scripts/build-node.ts --if-missing  only if the platform package has no library yet
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync } from "node:fs";
import { join } from "node:path";

import {
  TRIPLES,
  cargoBuild,
  hostLibrary,
  libraryFile,
  nodeTriple,
  platformPackage,
  root,
  workspace,
} from "./native-target.ts";

const triple = nodeTriple();
if (!(TRIPLES as readonly string[]).includes(triple)) {
  process.stderr.write(
    `No @torso/format-${triple} package; native builds exist for ${TRIPLES.join(", ")}. ` +
      "Node uses the wasm engine on this platform.\n",
  );
  process.exit(1);
}
const target = join(platformPackage(triple), libraryFile());
if (process.argv.includes("--if-missing") && existsSync(target)) {
  process.exit(0);
}

execFileSync("cargo", cargoBuild, { cwd: workspace, stdio: "inherit" });
copyFileSync(hostLibrary, target);
// The library has the same third-party code and data in it as the main package.
for (const file of ["LICENSE", "THIRD_PARTY_NOTICES.txt"]) {
  copyFileSync(join(root, file), join(platformPackage(triple), file));
}
process.stdout.write(`Copied ${libraryFile()} into @torso/format-${triple}\n`);

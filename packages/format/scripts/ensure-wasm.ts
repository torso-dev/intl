// The wasm engine and the native Node engine are built from Rust, so neither is committed. Build
// whichever is missing when cargo is available, then run the command given as arguments
// (`node ensure-wasm.ts vitest run`). Without cargo, skip the command with a notice, unless CI
// asked for it (TORSO_FORMAT_REQUIRE_WASM=1). On a platform with no native package, the command
// runs with TORSO_FORMAT_NATIVE=0, which leaves the native test project out; set it yourself to
// skip building and testing the native engine.
import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import { join } from "node:path";

import { TRIPLES, libraryFile, nodeTriple, platformPackage, root } from "./native-target.ts";

const wasm = join(root, "src/generated-web/torso_format_ffi.wasm");
const triple = nodeTriple();
const wantNative = process.env["TORSO_FORMAT_NATIVE"] !== "0";
const hasNativePackage = (TRIPLES as readonly string[]).includes(triple);
const nativeLib = join(platformPackage(triple), libraryFile());
const env = { ...process.env };

if (!existsSync(wasm) || (wantNative && hasNativePackage && !existsSync(nativeLib))) {
  try {
    execFileSync("cargo", ["--version"], { stdio: "ignore" });
  } catch {
    if (process.env["TORSO_FORMAT_REQUIRE_WASM"] === "1") {
      process.stderr.write("cargo is required to build the Torso Format engines\n");
      process.exit(1);
    }
    process.stdout.write("No cargo: skipping @torso/format tests (they need the engines)\n");
    process.exit(0);
  }
}
if (!existsSync(wasm)) {
  execFileSync("pnpm", ["run", "ubrn:web"], {
    cwd: root,
    stdio: "inherit",
    shell: process.platform === "win32",
  });
}
if (wantNative && !hasNativePackage) {
  process.stdout.write(`No native Node package for ${triple}: testing the wasm engine only\n`);
  env["TORSO_FORMAT_NATIVE"] = "0";
} else if (wantNative && !existsSync(nativeLib)) {
  execFileSync(process.execPath, [join(root, "scripts/build-node.ts")], {
    stdio: "inherit",
  });
}

const [command, ...args] = process.argv.slice(2);
if (command) {
  try {
    execFileSync(command, args, { stdio: "inherit", env, shell: process.platform === "win32" });
  } catch (e) {
    process.exit((e as { status?: number }).status ?? 1);
  }
}

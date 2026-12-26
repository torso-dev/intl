// Regenerates every binding from the FFI crate in one go: jsi2 (React Native, with the TurboModule
// spec's codegen), wasm2 (web) and N-API (Node), then formats the web and Node ones with prettier
// so regenerating gives small, reviewable diffs.
// Run after changing crates/torso-format-ffi: `pnpm --filter @torso/format ubrn:all`.
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const run = (cmd: string, args: string[]) =>
  execFileSync(cmd, args, { cwd: root, stdio: "inherit" });

run("pnpm", ["run", "bindings"]);
run("pnpm", ["run", "ubrn:web"]);
run("pnpm", ["run", "ubrn:node"]);
run(join(root, "node_modules/.bin/prettier"), [
  "--print-width",
  "100",
  "--log-level",
  "warn",
  "--write",
  "src/generated-web/*.ts",
  "src/generated-node",
]);

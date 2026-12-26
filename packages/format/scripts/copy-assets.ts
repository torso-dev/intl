// Puts the wasm engine beside the built web entry, where `init()` looks for it by default
// (`new URL(…, import.meta.url)`, which bundlers follow and fingerprint). The data pack is
// @torso/intl-data's.
import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const copies: [string, string][] = [
  ["src/generated-web/torso_format_ffi.wasm", "dist/generated-web/torso_format_ffi.wasm"],
];
for (const [from, to] of copies) {
  mkdirSync(dirname(join(root, to)), { recursive: true });
  copyFileSync(join(root, from), join(root, to));
}

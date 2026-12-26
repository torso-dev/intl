// Loads the wasm engine and the full data pack once, before any test file imports the API.
import { readFile } from "node:fs/promises";

import { init } from "../src/index.web.ts";

await init({
  wasm: new URL("../src/generated-web/torso_format_ffi.wasm", import.meta.url),
  pack: await readFile(
    new URL("../../../crates/torso-format/data/torso-format.postcard", import.meta.url),
  ),
  // Tests pin their own defaults; don't depend on the CI machine's.
  hostDefaults: false,
});

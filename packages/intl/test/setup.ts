// The wasm engine and the full data pack, once, before any test imports the API.
import { readFile } from "node:fs/promises";

import { init } from "../../format/src/index.web.ts";

await init({
  wasm: new URL("../../format/src/generated-web/torso_format_ffi.wasm", import.meta.url),
  pack: await readFile(
    new URL("../../../crates/torso-format/data/torso-format.postcard", import.meta.url),
  ),
  hostDefaults: false,
});

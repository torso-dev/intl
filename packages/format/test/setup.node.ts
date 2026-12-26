// The native Node engine is ready on import, and adopts the machine's locale, zone and hour cycle.
// Fail rather than quietly test the wasm fallback, and reset the defaults the tests pin.
import {
  backend,
  setDefaultLocale,
  setDefaultTimeZone,
  setDevicePreferences,
} from "../src/index.node.ts";

if (backend() !== "native") {
  throw new Error(
    "The native Node engine didn't load: run `pnpm --filter @torso/format build:node` first",
  );
}
setDefaultLocale("en-US");
setDefaultTimeZone("UTC");
setDevicePreferences({});

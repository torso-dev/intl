// The native Node engine, which is ready on import.
import { backend, setDefaultTimeZone } from "../../format/src/index.node.ts";

if (backend() !== "native") {
  throw new Error(
    "The native Node engine didn't load: run `pnpm --filter @torso/format build:node`",
  );
}
setDefaultTimeZone("UTC");

/** `polyfill()` / `install()` for the web. `await init()` from `@torso/format` first. */
import { isReady } from "./index.web";
import { createIntlPatch } from "./intl-core";

export type { InstallOptions } from "./intl-core";
export const { polyfill, install, uninstall, isInstalled } = createIntlPatch(isReady);

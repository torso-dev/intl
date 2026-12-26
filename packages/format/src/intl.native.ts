/** `polyfill()` / `install()` for React Native. Ready immediately: call `install()` first thing in index.js. */
import { isReady } from "./index.native";
import { createIntlPatch } from "./intl-core";

export type { InstallOptions } from "./intl-core";
export const { polyfill, install, uninstall, isInstalled } = createIntlPatch(isReady);

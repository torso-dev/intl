/**
 * `polyfill()` / `install()` for Node. Ready immediately with the native engine; with the wasm
 * fallback, `await init()` from `@torso/format` first.
 */
import { isReady } from "./index.node";
import { createIntlPatch } from "./intl-core";

export type { InstallOptions } from "./intl-core";
export const { polyfill, install, uninstall, isInstalled } = createIntlPatch(isReady);

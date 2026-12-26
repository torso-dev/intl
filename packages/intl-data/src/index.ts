/**
 * The locale data `@torso/format` and `@torso/intl` read (`torso-format.postcard`): CLDR and ICU4X
 * data, under the Unicode licence.
 *
 * Web and Node: {@link packUrl} is the file beside this module. Bundlers follow the
 * `new URL(…, import.meta.url)` and emit the file once; in Node it's a `file:` URL. React Native
 * uses `packFile()` instead (its entry).
 */
import type { PackFile } from "./pack-file.ts";

export type { PackFile } from "./pack-file.ts";

/** The data pack's URL. */
export const packUrl = (): URL =>
  new URL("../assets/torso-intl-data/torso-format.postcard", import.meta.url);

/** Where the pack is in a React Native app: nothing on the web and Node, which use {@link packUrl}. */
export const packFile = (): PackFile | undefined => undefined;

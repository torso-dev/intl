/**
 * React Native: the pack is a file in the app (an iOS bundle resource, an Android asset) that
 * the engine maps in place, so the OS reads only the pages in use.
 *
 * @example
 * ```ts
 * import { packFile } from "@torso/intl-data";
 * const { path, offset, length } = packFile();
 * ```
 */
import { getNativeTorsoIntlData } from "./NativeTorsoIntlData.ts";
import { createPackFile } from "./pack-file.ts";

export type { PackFile } from "./pack-file.ts";

/** Where the data pack is in the app. Asks the native module once. */
export const packFile = createPackFile(getNativeTorsoIntlData);

/** The web's URL for the pack: none on React Native, which uses {@link packFile}. */
export const packUrl = (): URL | undefined => undefined;

/**
 * Where the data pack is on a device: `length` bytes of the file at `path`, from byte `offset`.
 * On iOS it's a whole bundle resource (`offset` 0); on Android, a range of the installed APK, or
 * a copy in the app's files if the app compressed the asset. The engine maps
 * that range in place on first use.
 */
export interface PackFile {
  /** An absolute path, readable by the app. */
  readonly path: string;
  /** Where the pack starts in the file, in bytes; needn't be page-aligned. */
  readonly offset: number;
  /** The pack's size in bytes. */
  readonly length: number;
}

const isCount = (n: unknown): n is number =>
  typeof n === "number" && Number.isSafeInteger(n) && n >= 0;

/** Checks what a native module returned, so a broken one fails here and not in Rust. */
export function toPackFile(value: unknown): PackFile {
  const v = (value ?? {}) as Partial<Record<keyof PackFile, unknown>>;
  if (typeof v.path !== "string" || !v.path.startsWith("/") || !isCount(v.offset)) {
    throw new Error(`Torso Intl Data: the native module returned no usable pack location`);
  }
  if (!isCount(v.length) || v.length === 0) {
    throw new Error(`Torso Intl Data: the native module returned an empty pack at ${v.path}`);
  }
  return Object.freeze({ path: v.path, offset: v.offset, length: v.length });
}

/** `packFile()` over a native module, asked once; `index.native.ts` passes the real one. */
export function createPackFile(module: () => { getPackFile(): unknown }): () => PackFile {
  let cached: PackFile | undefined;
  return () => (cached ??= toPackFile(module().getPackFile()));
}

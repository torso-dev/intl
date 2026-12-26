import { packFile } from "@torso/intl-data";

import { adoptHostDefaults, useBinding, useFastPath } from "./core";
/**
 * React Native: the Rust engine runs in-process through a JSI Turbo Module. Its data pack is
 * `@torso/intl-data`'s file: the engine maps it in place on first use. Ready as soon as this module loads.
 */
import * as binding from "./native-entry";

export type * from "./core";

useBinding(binding);
installFastPath();
registerPackFile();
adoptHostDefaults(globalThis.Intl);

export * from "./public";

/**
 * The JSI fast path for `format`, which the native module defines as `__torsoFormatFast` when it
 * installs (cpp/torso-format-fast.cpp). It takes a formatter's uniffi handle, which the generated
 * binding keeps on the object under `Symbol.for("pointer")` (`pointerLiteralSymbol` in @ubjs/core).
 */
function installFastPath(): void {
  type H = bigint;
  type Fast = {
    numberFormat(h: H, v: number): string | undefined;
    numberFormatDecimal(h: H, v: string): string | undefined;
    dateTimeFormat(h: H, ms: number): string | undefined;
    pluralRulesSelect(h: H, v: number): string | undefined;
    relativeTimeFormat(h: H, v: number, unit: string): string | undefined;
    displayNamesOf(h: H, code: string): string | null | undefined;
    listFormat(h: H, items: string[]): string | undefined;
    collatorCompare(h: H, x: string, y: string): number | undefined;
  };
  // oxlint-disable-next-line no-underscore-dangle -- the global the native module defines
  const g = (globalThis as { __torsoFormatFast?: Fast }).__torsoFormatFast;
  if (!g) {
    return;
  }
  const pointer = Symbol.for("pointer");
  const handle = (native: object) => (native as Record<symbol, bigint>)[pointer]!;
  useFastPath({
    number: (n, v) => g.numberFormat(handle(n), v),
    date: (n, ms) => g.dateTimeFormat(handle(n), ms),
    decimal: (n, v) => g.numberFormatDecimal(handle(n), v),
    pluralSelect: (n, v) => g.pluralRulesSelect(handle(n), v),
    relativeTime: (n, v, unit) => g.relativeTimeFormat(handle(n), v, unit),
    displayName: (n, code) => g.displayNamesOf(handle(n), code),
    list: (n, items) => g.listFormat(handle(n), items),
    compare: (n, x, y) => g.collatorCompare(handle(n), x, y),
  });
}

/** Tells the engine where `@torso/intl-data`'s pack is; nothing is read until a formatter needs it. */
function registerPackFile(): void {
  let pack: ReturnType<typeof packFile>;
  try {
    // The React Native entry always returns one (or throws); the web entry's type allows none.
    pack = packFile();
    if (!pack) {
      throw new Error("@torso/intl-data resolved to its web entry");
    }
  } catch (e) {
    throw new Error(
      "Torso Format: the data pack isn't in the app. Add @torso/intl-data to the app's " +
        `dependencies, then reinstall pods and rebuild (${e instanceof Error ? e.message : String(e)})`,
      { cause: e },
    );
  }
  binding.setPackFile(pack.path, BigInt(pack.offset), BigInt(pack.length));
}

/** Resolves at once: the native build has its engine and data from the start. */
export function init(_options?: InitOptions): Promise<void> {
  return Promise.resolve();
}

/** Always true on React Native. */
export function isReady(): boolean {
  return true;
}

/** Which engine this build formats with: always the native one on React Native. */
export function backend(): "native" | "wasm" {
  return "native";
}

export interface InitOptions {
  /** Web only. */
  wasm?: unknown;
  /** Web only. */
  pack?: unknown;
}

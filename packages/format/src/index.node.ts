/**
 * Node: the Rust engine runs in-process as a native library (N-API, through `@ubjs/node`), with the
 * data pack compiled in, so it's ready as soon as this module loads, as on React Native. The
 * library comes from the `@torso/format-<platform>` optional dependency for this machine.
 *
 * Where that can't load (no prebuilt binary for the platform, optional dependencies left out),
 * this falls back to the wasm engine with a warning, and `init()` loads it as on the web. Set
 * `TORSO_FORMAT_WASM=1`, or import `@torso/format/wasm-api`, to use the wasm engine on purpose.
 */
import { adoptHostDefaults, useBinding } from "./core";
import * as native from "./generated-node/torso_format";
import { init as initWasm, isReady as wasmReady } from "./index.web";
import type { InitOptions } from "./index.web";

export type * from "./core";
export type { InitOptions } from "./index.web";

export * from "./public";

type NodeProcess = {
  env: Record<string, string | undefined>;
  emitWarning(message: string, options: { code: string; detail?: string }): void;
};
const { process } = globalThis as unknown as { process: NodeProcess };

/** Opens the native library; on failure, says why and leaves the wasm binding (index.web) bound. */
function openNative(): boolean {
  if (process.env["TORSO_FORMAT_WASM"] === "1") {
    return false;
  }
  try {
    // Checks the bindings against the library's uniffi checksums, opening it first.
    native.default.initialize();
  } catch (e) {
    process.emitWarning(
      "Torso Format: the native engine couldn't be loaded, so the wasm engine is used. " +
        "Call `await init()` before formatting.",
      {
        code: "TORSO_FORMAT_WASM_FALLBACK",
        detail:
          `${e instanceof Error ? e.message : String(e)}\n` +
          "Install with optional dependencies to get the native engine, or set " +
          "TORSO_FORMAT_WASM=1 to choose the wasm engine and silence this warning.",
      },
    );
    return false;
  }
  useBinding(native);
  adoptHostDefaults(globalThis.Intl);
  return true;
}

const isNative = openNative();

/**
 * With the native engine, resolves at once: it has its engine and data from the start, and
 * `options` are ignored. With the wasm fallback, loads the engine and data pack as on the web.
 */
export function init(options?: InitOptions): Promise<void> {
  return isNative ? Promise.resolve() : initWasm(options);
}

/** Whether formatting is ready: always with the native engine, after `init()` with wasm. */
export function isReady(): boolean {
  return isNative || wasmReady();
}

/**
 * Which engine formats: `"native"`, unless it couldn't load, `TORSO_FORMAT_WASM=1` is set, or the
 * wasm engine was loaded on purpose with `init()` from `@torso/format/wasm-api`.
 */
export function backend(): "native" | "wasm" {
  return isNative && !wasmReady() ? "native" : "wasm";
}

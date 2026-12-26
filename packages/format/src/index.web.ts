import { packUrl } from "@torso/intl-data";

import { adoptHostDefaults, useBinding } from "./core";
import { uniffiInitAsync } from "./generated-web/index";
/**
 * Browsers and Node: the same Rust engine compiled to wasm. Call `init()` once before formatting;
 * it fetches the engine and the data pack (both cacheable, versioned files).
 */
import * as binding from "./generated-web/torso_format";

export type * from "./core";

useBinding(binding);

export * from "./public";

type Bytes = ArrayBuffer | Uint8Array;
type Source<T> = T | URL | string | Response | PromiseLike<T | URL | string | Response>;

export interface InitOptions {
  /**
   * The engine: a URL, a `Response`, bytes or a compiled `WebAssembly.Module`. Defaults to the
   * `.wasm` shipped beside this module, which bundlers that understand `new URL(…, import.meta.url)`
   * (Vite, webpack 5, Rollup, esbuild) copy and fingerprint.
   */
  wasm?: Source<Bytes | WebAssembly.Module>;
  /**
   * The data pack: a URL, a `Response` or bytes. Defaults to `@torso/intl-data`'s full pack. Serve a
   * trimmed one (see `torso-format-datagen --locales`) to send less.
   */
  pack?: Source<Bytes>;
  /** Adopt the browser's locale, zone and hour cycle as defaults (default `true`). */
  hostDefaults?: boolean;
}

let ready = false;
let opening: Promise<void> | undefined;

/** Reads a `file:` URL in Node. The specifier is built at runtime so browser bundlers skip it. */
async function readFile(url: URL): Promise<Uint8Array> {
  const specifier = ["node", "fs/promises"].join(":");
  const fs = (await import(/* @vite-ignore */ /* webpackIgnore: true */ specifier)) as {
    readFile(path: URL): Promise<Uint8Array>;
  };
  return new Uint8Array(await fs.readFile(url));
}

async function bytesOf(source: Source<Bytes>): Promise<Uint8Array> {
  const s = await source;
  if (s instanceof Uint8Array) {
    return s;
  }
  if (s instanceof ArrayBuffer) {
    return new Uint8Array(s);
  }
  if (!(s instanceof Response)) {
    const url = new URL(String(s), globalThis.location?.href);
    // Node's fetch can't read files; the default URLs point at files beside this module there.
    if (url.protocol === "file:") {
      return readFile(url);
    }
  }
  const response = s instanceof Response ? s : await fetch(s);
  if (!response.ok) {
    throw new Error(
      `Torso Format: couldn't load the data pack (${response.status} ${response.url})`,
    );
  }
  return new Uint8Array(await response.arrayBuffer());
}

/**
 * Loads the engine and data pack. Idempotent: every call returns the same promise. Formatting
 * before it resolves throws.
 */
export function init(options: InitOptions = {}): Promise<void> {
  opening ??= (async () => {
    const wasm = await (options.wasm ??
      new URL("./generated-web/torso_format_ffi.wasm", import.meta.url));
    const [, pack] = await Promise.all([
      uniffiInitAsync(wasm as Parameters<typeof uniffiInitAsync>[0]),
      bytesOf(options.pack ?? packUrl()),
    ]);
    const view =
      pack.byteOffset === 0 && pack.byteLength === pack.buffer.byteLength
        ? pack.buffer
        : pack.slice().buffer;
    binding.loadPack(view as ArrayBuffer);
    // Rebind: in Node, `@torso/format` may have bound the native engine since this module loaded,
    // and calling this init (`@torso/format/wasm-api`) asks for wasm.
    useBinding(binding);
    if (options.hostDefaults !== false) {
      adoptHostDefaults(globalThis.Intl);
    }
    ready = true;
  })();
  opening.catch(() => {
    // Let a failed load be retried.
    opening = undefined;
  });
  return opening;
}

/** Whether `init()` has finished, so formatting won't throw. */
export function isReady(): boolean {
  return ready;
}

/** Which engine this build formats with: always the wasm one here. */
export function backend(): "native" | "wasm" {
  return "wasm";
}

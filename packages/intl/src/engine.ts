/**
 * The engine: Torso Intl is compiled into Torso Format's binary (wasm on the web, N-API on Node,
 * JSI on React Native), so it shares Format's ICU4X build and data pack.
 */
// oxlint-disable-next-line import/no-unassigned-import -- binds Format's engine for this platform
import "@torso/format";
import {
  callEngine,
  engineArguments,
  intlEngine,
  setIntlErrorFactory,
  type IntlEngine,
} from "@torso/format/engine";

import { IntlError, type IntlErrorCode } from "./errors";

const CODES = new Set<string>([
  "syntax-error",
  "variant-key-mismatch",
  "missing-fallback-variant",
  "missing-selector-annotation",
  "duplicate-declaration",
  "duplicate-option-name",
  "duplicate-variant",
  "too-complex",
  "catalogue",
  "locale",
  "data",
]);

setIntlErrorFactory(
  (code, message, cause) =>
    new IntlError(CODES.has(code) ? (code as IntlErrorCode) : "catalogue", message, { cause }),
);

/** The bound engine's Intl half. */
export function engine(): IntlEngine {
  return intlEngine();
}

/** Calls the engine, rethrowing its errors as `IntlError` or `RangeError`. */
export const call: <T>(fn: () => T) => T = callEngine;

/** Argument values as the engine takes them. */
export const toArguments = engineArguments;

/** A build-time function, which only native engines (Node, React Native) have. */
export function tooling<
  K extends "intlCompileCatalogue" | "intlConvertMf1" | "intlPseudoCatalogue",
>(name: K): NonNullable<IntlEngine[K]> {
  const fn = engine()[name];
  if (typeof fn !== "function") {
    throw new IntlError(
      "not-supported",
      "Torso Intl: compiling, converting and pseudo-localising need the native engine (Node or " +
        "React Native). The web engine reads compiled catalogues only; run `torso-intl compile`.",
    );
  }
  return fn as NonNullable<IntlEngine[K]>;
}

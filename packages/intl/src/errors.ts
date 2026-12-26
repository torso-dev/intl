/**
 * Errors Torso Intl throws. Formatting itself never throws (outside `strict` mode): problems come
 * back as {@link MessageError}s beside output that uses the spec's fallbacks (`{$count}`).
 */

/**
 * Why Torso Intl stopped:
 *
 * - `syntax-error`: a message isn't MessageFormat 2 (or MF1, where MF1 was asked for).
 * - `variant-key-mismatch`, `missing-fallback-variant`, `missing-selector-annotation`,
 *   `duplicate-declaration`, `duplicate-option-name`, `duplicate-variant`, `too-complex`: a
 *   message parses but breaks a data model rule.
 * - `catalogue`: a catalogue is malformed, too large, or from a newer format version.
 * - `locale`: a locale tag isn't valid BCP 47, or no catalogue matches.
 * - `data`: Format's data pack isn't loaded (on the web, `init()` hasn't finished).
 * - `not-supported`: this engine lacks a build-time function (the web engine can't compile).
 * - `strict`: a message had formatting errors and `strict` mode is on.
 */
export type IntlErrorCode =
  | "syntax-error"
  | "variant-key-mismatch"
  | "missing-fallback-variant"
  | "missing-selector-annotation"
  | "duplicate-declaration"
  | "duplicate-option-name"
  | "duplicate-variant"
  | "too-complex"
  | "catalogue"
  | "locale"
  | "data"
  | "not-supported"
  | "strict";

/** An error from Torso Intl, with a stable {@link IntlErrorCode}. */
export class IntlError extends Error {
  /** Why: see {@link IntlErrorCode}. */
  readonly code: IntlErrorCode;

  /** An error with a code; `cause` is the engine's error, when there is one. */
  constructor(code: IntlErrorCode, message: string, options?: { cause?: unknown }) {
    super(message, options);
    this.name = "IntlError";
    this.code = code;
  }
}

/**
 * A problem met while formatting one message. The output was still produced, with fallbacks.
 *
 * `code` is one of the spec's (`unresolved-variable`, `unknown-function`, `bad-operand`,
 * `bad-option`, `bad-selector`, `bad-variant-key`, `message-function-error`) or Torso Intl's:
 * `missing-message` (no locale has the ID) and `bad-message` (a locale's translation doesn't parse,
 * so the next locale's was used).
 */
export interface MessageError {
  /** The error code. */
  code: string;
  /** What went wrong, in English, for logs. */
  message: string;
  /** The message ID, when formatting from a catalogue. */
  id?: string;
  /** The locale the message came from, when it was found. */
  locale?: string;
}

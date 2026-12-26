/** Shared types: argument values, formatted parts and compiled catalogues. */
import type { MessageError } from "./errors";

/**
 * A message argument: numbers (and bigints and decimal strings, which format exactly), dates,
 * and strings. `null` and `undefined` format as an empty string.
 */
export type MessageValue = number | bigint | string | Date | null | undefined;

/** A message's arguments by name. */
export type MessageValues = Readonly<Record<string, MessageValue>>;

/**
 * The message IDs and argument types an app's catalogues define. `torso-intl compile` writes a
 * `keys.d.ts` that adds to this interface, which makes `t("cart.items", { count })` type-checked;
 * without it, any string is an ID.
 */
export interface Messages {}

/** A message ID: those in {@link Messages} once `keys.d.ts` is included, else any string. */
export type MessageId = [keyof Messages] extends [never] ? string : keyof Messages & string;

/** The arguments for message `K`. */
export type ValuesOf<K extends string> = K extends keyof Messages
  ? Messages[K] extends Record<string, never>
    ? MessageValues | undefined
    : Messages[K]
  : MessageValues | undefined;

/**
 * One piece of a formatted message.
 *
 * - `text`: the message's own text.
 * - `string`, `number`, `datetime`: a formatted value; `name` is its variable.
 * - `fallback`: a value that couldn't be formatted, shown as `{$name}`.
 * - `markup`: a tag (`{#link}`, `{/link}`, `{#br/}`); `name` is the tag, `kind` says which.
 */
export interface MessagePart {
  /** What the part is. */
  type: "text" | "string" | "number" | "datetime" | "fallback" | "markup";
  /** The text (`""` for markup; the source, without braces, for a fallback). */
  value: string;
  /** The variable a value came from, or the markup tag. */
  name?: string;
  /** For markup: `open`, `close` or `standalone`. */
  kind?: "open" | "close" | "standalone";
  /** For markup: its options, as strings. */
  options?: Readonly<Record<string, string>>;
  /** For values: their direction, so a UI can isolate them (`<bdi dir>`). */
  dir?: "ltr" | "rtl" | "auto";
  /** For values: `u:dir` asked for isolation even where the direction matches the message's. */
  isolate?: boolean;
  /** For values: `u:id`, when set. */
  id?: string;
}

/** A formatted message from a catalogue. */
export interface FormattedMessage {
  /** The message as a string, with Unicode bidi isolates unless `bidi: false`. */
  text: string;
  /** The message as parts, for rendering markup and isolation yourself. */
  parts: readonly MessagePart[];
  /** The message's own direction (that of the locale it's written in). */
  dir: "ltr" | "rtl";
  /** The locale whose catalogue had the message; `undefined` when none did. */
  locale?: string;
  /** What went wrong, if anything. */
  errors: readonly MessageError[];
}

/**
 * A compiled catalogue: one locale's (and usually one namespace's) messages as MF2 source. This
 * is the JSON `torso-intl compile` writes, and what `Intl.add` takes.
 */
export interface CatalogueData {
  /** The format version: 1. */
  v: 1;
  /** The locale, BCP 47. */
  locale: string;
  /** The namespace, when catalogues are split by feature. */
  ns?: string;
  /** Message ID to MF2 source, or `{ message, description }`. */
  messages: Readonly<Record<string, string | { message: string; description?: string }>>;
}

/** What `torso-intl compile` writes in `manifest.js`: every locale and how to load it. */
export interface Manifest {
  /** The format version: 1. */
  v: 1;
  /** The locale the app is written in; the last fallback. */
  source: string;
  /** Each locale's direction and its namespaces' loaders. */
  locales: Readonly<
    Record<
      string,
      {
        dir: "ltr" | "rtl";
        namespaces: Readonly<
          Record<string, () => Promise<{ default: CatalogueData } | CatalogueData>>
        >;
      }
    >
  >;
}

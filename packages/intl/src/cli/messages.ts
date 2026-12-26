/**
 * The engine calls the commands share: what a message uses, plural categories, and errors as text.
 */

import { call, engine } from "../engine.ts";
import { messageOf, syntaxOf, type Entry } from "./project.ts";

/** What a message uses: its canonical MF2 source, arguments and selectors. */
export type MessageInfo = ReturnType<ReturnType<typeof engine>["intlMessageInfo"]>;

/** A message's info, or the engine's error. */
export function messageInfo(source: string, syntax: "mf1" | "mf2" = "mf2"): MessageInfo | Error {
  try {
    return call(() => engine().intlMessageInfo(source, syntax));
  } catch (e) {
    return e instanceof Error ? e : new Error(String(e));
  }
}

/** An entry's info, or the engine's error. */
export function entryInfo(entry: Entry): MessageInfo | Error {
  return messageInfo(messageOf(entry), syntaxOf(entry));
}

/** An error's code (`syntax-error`, …), for reports. */
export function errorCode(e: Error): string {
  const code = (e as { code?: unknown }).code;
  return typeof code === "string" && code !== "" ? code : "error";
}

/** Functions whose selection is by plural category (unless `select=exact`). */
const NUMERIC = new Set(["number", "integer", "percent", "offset"]);

/** The plural category names CLDR uses. */
export const PLURAL_CATEGORIES = new Set(["zero", "one", "two", "few", "many", "other"]);

const categoryCache = new Map<string, readonly string[]>();

/** A locale's plural categories, cardinal or ordinal. */
export function pluralCategories(locale: string, type: "cardinal" | "ordinal"): readonly string[] {
  const key = `${locale}/${type}`;
  let c = categoryCache.get(key);
  if (c === undefined) {
    c = call(() => engine().intlPluralCategories(locale, type === "ordinal"));
    categoryCache.set(key, c);
  }
  return c;
}

/** A plural-selector problem in one message. */
export interface PluralProblem {
  /** `invalid-plural-category` or `missing-plural-category`. */
  code: "invalid-plural-category" | "missing-plural-category";
  /** In English. */
  message: string;
}

/**
 * Checks a message's numeric selectors against a locale's plural categories: keys the locale
 * doesn't have (`few` in `en`), and categories it has that no variant covers (`few` and `many`
 * in `pl`).
 */
export function pluralProblems(info: MessageInfo, locale: string): PluralProblem[] {
  const out: PluralProblem[] = [];
  for (const s of info.selectors) {
    if (s.function === undefined || !NUMERIC.has(s.function) || s.select === "exact") {
      continue;
    }
    const type = s.select === "ordinal" ? "ordinal" : "cardinal";
    const categories = pluralCategories(locale, type);
    const bad = s.keys.filter((k) => PLURAL_CATEGORIES.has(k) && !categories.includes(k));
    if (bad.length > 0) {
      out.push({
        code: "invalid-plural-category",
        message: `$${s.name} has ${bad.map((k) => `\`${k}\``).join(", ")}, which ${locale} doesn't use (${type}: ${categories.join(", ")})`,
      });
    }
    if (s.keys.length === 0) {
      continue;
    }
    const missing = categories.filter((c) => c !== "other" && !s.keys.includes(c));
    if (missing.length > 0) {
      out.push({
        code: "missing-plural-category",
        message: `$${s.name} has no ${missing.map((k) => `\`${k}\``).join(", ")} variant, which ${locale} needs (${type}: ${categories.join(", ")})`,
      });
    }
  }
  return out;
}

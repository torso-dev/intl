/**
 * The Intl-shaped API, written once over the generated bindings. React Native (JSI) and the web
 * (wasm) generate the same TypeScript surface from the same Rust crate, so `createFormat` takes
 * either and the classes behave identically on both.
 */
import type * as Generated from "./generated/torso_format";

export type Binding = Pick<
  typeof Generated,
  | "NumberFormat"
  | "DateTimeFormat"
  | "PluralRules"
  | "ListFormat"
  | "RelativeTimeFormat"
  | "DurationFormat"
  | "MessageFormat"
  | "DisplayNames"
  | "Collator"
  | "Segmenter"
  | "FormatError"
  | "canonicalLocales"
  | "supportedLocalesOf"
  | "supportedUnits"
  | "supportedValuesOf"
  | "dataVersion"
  | "setDefaultLocale"
  | "defaultLocale"
  | "setDefaultTimeZone"
  | "defaultTimeZone"
  | "clearCache"
  | "isLoaded"
>;

export type Locales = string | readonly string[] | undefined;
/** A number, a bigint, or a decimal string formatted exactly (never through a float). */
export type Numeric = number | bigint | string;

export interface FormatPart {
  type: string;
  value: string;
}

export interface RelativeTimeFormatPart extends FormatPart {
  unit?: string;
}

/** A part of `DateTimeFormat.formatRangeToParts`: which date it comes from, or both. */
export interface DateTimeRangeFormatPart extends FormatPart {
  source: "startRange" | "endRange" | "shared";
}

/** A part of `NumberFormat.formatRangeToParts`: which end of the range it belongs to. */
export interface NumberRangeFormatPart extends FormatPart {
  source: "startRange" | "endRange" | "shared";
}

export interface DataVersion {
  /** CLDR release of the data pack, e.g. `"49.0.0"`. */
  cldr: string;
  /** IANA tz release used for both zone offsets and zone names, e.g. `"2026f"`. */
  tzdb: string;
  icu4x: string;
  /** Torso Format engine version. */
  engine: string;
  /** Size of the loaded data pack, in bytes. */
  packBytes: number;
}

export interface NumberFormatOptions {
  localeMatcher?: "lookup" | "best fit";
  numberingSystem?: string;
  style?: "decimal" | "percent" | "currency" | "unit";
  currency?: string;
  currencyDisplay?: "code" | "symbol" | "narrowSymbol" | "name";
  currencySign?: "standard" | "accounting";
  unit?: string;
  unitDisplay?: "short" | "narrow" | "long";
  notation?: "standard" | "scientific" | "engineering" | "compact";
  compactDisplay?: "short" | "long";
  useGrouping?: boolean | "always" | "auto" | "min2" | "true" | "false";
  signDisplay?: "auto" | "never" | "always" | "exceptZero" | "negative";
  minimumIntegerDigits?: number;
  minimumFractionDigits?: number;
  maximumFractionDigits?: number;
  minimumSignificantDigits?: number;
  maximumSignificantDigits?: number;
  roundingMode?:
    | "ceil"
    | "floor"
    | "expand"
    | "trunc"
    | "halfCeil"
    | "halfFloor"
    | "halfExpand"
    | "halfTrunc"
    | "halfEven";
  roundingPriority?: "auto" | "morePrecision" | "lessPrecision";
  roundingIncrement?: number;
  trailingZeroDisplay?: "auto" | "stripIfInteger";
}

export interface ResolvedNumberFormatOptions {
  locale: string;
  numberingSystem: string;
  style: string;
  currency?: string;
  currencyDisplay?: string;
  currencySign?: string;
  unit?: string;
  unitDisplay?: string;
  notation: string;
  compactDisplay?: string;
  useGrouping: "always" | "auto" | "min2" | false;
  signDisplay: string;
  minimumIntegerDigits: number;
  minimumFractionDigits?: number;
  maximumFractionDigits?: number;
  minimumSignificantDigits?: number;
  maximumSignificantDigits?: number;
  roundingMode: string;
  roundingPriority: string;
  roundingIncrement: number;
  trailingZeroDisplay: string;
}

export interface DateTimeFormatOptions {
  localeMatcher?: "lookup" | "best fit";
  formatMatcher?: "basic" | "best fit";
  calendar?: string;
  numberingSystem?: string;
  timeZone?: string;
  hour12?: boolean;
  hourCycle?: "h11" | "h12" | "h23" | "h24";
  dateStyle?: "full" | "long" | "medium" | "short";
  timeStyle?: "full" | "long" | "medium" | "short";
  weekday?: "narrow" | "short" | "long";
  era?: "narrow" | "short" | "long";
  year?: "numeric" | "2-digit";
  month?: "numeric" | "2-digit" | "narrow" | "short" | "long";
  day?: "numeric" | "2-digit";
  dayPeriod?: "narrow" | "short" | "long";
  hour?: "numeric" | "2-digit";
  minute?: "numeric" | "2-digit";
  second?: "numeric" | "2-digit";
  fractionalSecondDigits?: 1 | 2 | 3;
  timeZoneName?: "short" | "long" | "shortOffset" | "longOffset" | "shortGeneric" | "longGeneric";
  /**
   * Torso Format only. `true` follows the device's 12/24-hour setting (see
   * `setDevicePreferences`) unless `hour12` or `hourCycle` is given. Leave it off for output that
   * must match everywhere, such as invoices; turn it on for app UI.
   */
  devicePreferences?: boolean;
}

export interface ResolvedDateTimeFormatOptions {
  locale: string;
  calendar: string;
  numberingSystem: string;
  timeZone: string;
  hourCycle?: string;
  hour12?: boolean;
  dateStyle?: string;
  timeStyle?: string;
  weekday?: string;
  era?: string;
  year?: string;
  month?: string;
  day?: string;
  dayPeriod?: string;
  hour?: string;
  minute?: string;
  second?: string;
  fractionalSecondDigits?: number;
  timeZoneName?: string;
}

export interface PluralRulesOptions {
  localeMatcher?: "lookup" | "best fit";
  type?: "cardinal" | "ordinal";
  /**
   * ES2025: pick the category of the number as this notation displays it, so French
   * `select(1_200_000)` is `"many"` in compact notation ("1,2 M") and `"other"` in standard.
   */
  notation?: NumberFormatOptions["notation"];
  /** For `notation: "compact"`: `"short"` (default) or `"long"`. */
  compactDisplay?: NumberFormatOptions["compactDisplay"];
  roundingIncrement?: number;
  minimumIntegerDigits?: number;
  minimumFractionDigits?: number;
  maximumFractionDigits?: number;
  minimumSignificantDigits?: number;
  maximumSignificantDigits?: number;
  roundingMode?: NumberFormatOptions["roundingMode"];
  roundingPriority?: NumberFormatOptions["roundingPriority"];
  trailingZeroDisplay?: NumberFormatOptions["trailingZeroDisplay"];
}

export interface ResolvedPluralRulesOptions {
  locale: string;
  type: string;
  notation: string;
  /** Only for `notation: "compact"`. */
  compactDisplay?: string;
  minimumIntegerDigits: number;
  minimumFractionDigits?: number;
  maximumFractionDigits?: number;
  minimumSignificantDigits?: number;
  maximumSignificantDigits?: number;
  pluralCategories: string[];
  roundingIncrement: number;
  roundingMode: string;
  roundingPriority: string;
  trailingZeroDisplay: string;
}

export interface ListFormatOptions {
  localeMatcher?: "lookup" | "best fit";
  type?: "conjunction" | "disjunction" | "unit";
  style?: "long" | "short" | "narrow";
}

export interface ResolvedListFormatOptions {
  locale: string;
  type: string;
  style: string;
}

export type RelativeTimeUnit =
  | "year"
  | "years"
  | "quarter"
  | "quarters"
  | "month"
  | "months"
  | "week"
  | "weeks"
  | "day"
  | "days"
  | "hour"
  | "hours"
  | "minute"
  | "minutes"
  | "second"
  | "seconds";

export interface RelativeTimeFormatOptions {
  localeMatcher?: "lookup" | "best fit";
  numberingSystem?: string;
  style?: "long" | "short" | "narrow";
  numeric?: "always" | "auto";
}

export interface ResolvedRelativeTimeFormatOptions {
  locale: string;
  style: string;
  numeric: string;
  numberingSystem: string;
}

/** What the device says about the user's formatting choices. Only used where a formatter opts in. */
export interface DevicePreferences {
  hourCycle?: "h11" | "h12" | "h23" | "h24";
}

function toList(locales: Locales): string[] {
  if (locales === undefined) {
    return [];
  }
  if (typeof locales === "string") {
    return [locales];
  }
  return Array.from(locales, (l) => {
    if (typeof l !== "string") {
      throw new TypeError("Locale list entries must be strings");
    }
    return l;
  });
}

function str(name: string, v: unknown): string | undefined {
  if (v === undefined) {
    return undefined;
  }
  if (typeof v === "symbol") {
    throw new TypeError(`Option ${name} can't be a symbol`);
  }
  return String(v);
}

function int(name: string, v: unknown): number | undefined {
  if (v === undefined) {
    return undefined;
  }
  const n = Number(v);
  if (!Number.isFinite(n) || n < 0) {
    throw new RangeError(`${name} value is out of range.`);
  }
  return Math.floor(n);
}

function bool(v: unknown): boolean | undefined {
  return v === undefined ? undefined : Boolean(v);
}

/** Drops `undefined` fields, as `resolvedOptions()` omits options that don't apply. */
function defined<T extends object>(o: T): T {
  const out: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(o)) {
    if (v !== undefined) {
      out[k] = v;
    }
  }
  return out as T;
}

function toParts(parts: readonly { kind: string; value: string }[]): FormatPart[] {
  return parts.map((p) => ({ type: p.kind, value: p.value }));
}

let bound: Binding | undefined;

/** @internal Called once by each platform entry with its generated bindings. */
export function useBinding(generated: Binding): void {
  bound = generated;
}

/**
 * A faster way to make the hot calls' strings than the generated binding: React Native's JSI fast
 * path (cpp/torso-format-fast.cpp), one JSI call instead of four. Each returns `undefined` for
 * anything it doesn't handle, and the formatter then calls the binding, which throws the error.
 */
export interface FastPath {
  number(native: object, value: number): string | undefined;
  date(native: object, epochMs: number): string | undefined;
  /** A decimal string, formatted exactly (a BigInt's digits, `"1234.50"`). */
  decimal?(native: object, value: string): string | undefined;
  pluralSelect?(native: object, value: number): string | undefined;
  relativeTime?(native: object, value: number, unit: string): string | undefined;
  /** `null` when there's no name. */
  displayName?(native: object, code: string): string | null | undefined;
  list?(native: object, items: string[]): string | undefined;
  compare?(native: object, x: string, y: string): number | undefined;
}

let fast: FastPath | undefined;

/** Sets (or, with `undefined`, clears) the fast path; the React Native entry sets it. */
export function useFastPath(path: FastPath | undefined): void {
  fast = path;
}

/** How many of its recent strings a formatter keeps: charts and tables repeat their values. */
const RECENT = 256;

/**
 * Keeps `text` as what `value` formats to. A formatter's output for a value never changes (it
 * resolves its locale, time zone and options when made), so the only limit is size: past
 * {@link RECENT} the map starts again, which costs less than tracking which entry is oldest.
 */
function remember<K>(recent: Map<K, string>, value: K, text: string): string {
  if (recent.size >= RECENT) {
    recent.clear();
  }
  recent.set(value, text);
  return text;
}

function b(): Binding {
  if (!bound) {
    throw new Error("Torso Format: no engine bound");
  }
  return bound;
}

/**
 * The engine returns a `formatMany` as one string, the results separated by U+001F (a control
 * character no formatted text holds): one string across the bridge instead of one per value, which
 * on Hermes is a JSI call each. Never called with an empty batch, whose one string is "".
 */
const splitMany = (joined: string): string[] => joined.split("\u001f");

/** Rethrows the binding's errors as the `RangeError`/`TypeError` Intl would throw. */
function call<T>(fn: () => T): T {
  try {
    return fn();
  } catch (e) {
    if (b().FormatError.instanceOf(e)) {
      const message = (e as { inner: { message: string } }).inner.message;
      if (b().FormatError.Range.instanceOf(e)) {
        throw new RangeError(message, { cause: e });
      }
      if (b().FormatError.Type.instanceOf(e)) {
        throw new TypeError(message, { cause: e });
      }
      if (b().FormatError.Syntax.instanceOf(e)) {
        throw new SyntaxError(message, { cause: e });
      }
      if (b().FormatError.Intl.instanceOf(e)) {
        const code = (e as { inner: { code: string } }).inner.code;
        throw intlErrorFactory(code, message, e);
      }
      throw new Error(message, { cause: e });
    }
    throw e;
  }
}

/** How a Torso Intl error from the engine is rethrown; `@torso/intl` installs its own. */
let intlErrorFactory = (code: string, message: string, cause: unknown): Error =>
  Object.assign(
    code === "syntax-error" ? new SyntaxError(message, { cause }) : new Error(message, { cause }),
    { code },
  );

/**
 * The parts of the engine Torso Intl drives. The build-time functions (compile, convert,
 * pseudo-localise) are only in native engines (Node, React Native), not the web's.
 *
 * @internal For `@torso/intl`.
 */
export type IntlEngine = Pick<
  typeof Generated,
  | "IntlMessage"
  | "IntlBundle"
  | "intlNegotiate"
  | "intlFallbackChain"
  | "intlDirection"
  | "intlMessageInfo"
  | "intlCheckCatalogue"
  | "intlPluralCategories"
> &
  Partial<
    Pick<typeof Generated, "intlCompileCatalogue" | "intlConvertMf1" | "intlPseudoCatalogue">
  >;

/**
 * The bound engine, for Torso Intl, which is compiled into it.
 *
 * @internal For `@torso/intl`.
 */
export function intlEngine(): IntlEngine {
  return b() as unknown as IntlEngine;
}

/**
 * Calls the engine with Format's error mapping (range and type errors), and Intl's
 * errors built by `factory`.
 *
 * @internal For `@torso/intl`.
 */
export function callEngine<T>(fn: () => T): T {
  return call(fn);
}

/**
 * Sets how Torso Intl errors from the engine are rethrown.
 *
 * @internal For `@torso/intl`.
 */
export function setIntlErrorFactory(
  factory: (code: string, message: string, cause: unknown) => Error,
): void {
  intlErrorFactory = factory;
}

/**
 * Message argument values as the engine takes them, read as `MessageFormat` reads them.
 *
 * @internal For `@torso/intl`.
 */
export function engineArguments(values: MessageValues | undefined): Generated.MessageArgument[] {
  return messageArguments(values);
}

let device: DevicePreferences = {};

/**
 * A `NumberFormat` options bag as the engine takes it, read as `Intl.NumberFormat` reads it.
 * `MessageFormat`'s custom `number` styles go through here too.
 */
function numberFormatRecord(o: NumberFormatOptions): Generated.NumberFormatOptions {
  return {
    numberingSystem: str("numberingSystem", o.numberingSystem),
    style: str("style", o.style),
    currency: str("currency", o.currency),
    currencyDisplay: str("currencyDisplay", o.currencyDisplay),
    currencySign: str("currencySign", o.currencySign),
    unit: str("unit", o.unit),
    unitDisplay: str("unitDisplay", o.unitDisplay),
    notation: str("notation", o.notation),
    compactDisplay: str("compactDisplay", o.compactDisplay),
    useGrouping: groupingOption(o.useGrouping),
    signDisplay: str("signDisplay", o.signDisplay),
    minimumIntegerDigits: int("minimumIntegerDigits", o.minimumIntegerDigits),
    minimumFractionDigits: int("minimumFractionDigits", o.minimumFractionDigits),
    maximumFractionDigits: int("maximumFractionDigits", o.maximumFractionDigits),
    minimumSignificantDigits: int("minimumSignificantDigits", o.minimumSignificantDigits),
    maximumSignificantDigits: int("maximumSignificantDigits", o.maximumSignificantDigits),
    roundingMode: str("roundingMode", o.roundingMode),
    roundingPriority: str("roundingPriority", o.roundingPriority),
    roundingIncrement: int("roundingIncrement", o.roundingIncrement),
    trailingZeroDisplay: str("trailingZeroDisplay", o.trailingZeroDisplay),
  };
}

export class NumberFormat {
  readonly #native: Generated.NumberFormatLike;
  /** Recent numbers and their strings; see {@link remember}. */
  readonly #recent = new Map<number | string, string>();

  constructor(locales?: Locales, options: NumberFormatOptions = {}) {
    const list = toList(locales);
    const record = numberFormatRecord(options);
    this.#native = call(() => new (b().NumberFormat)(list, record));
  }

  static supportedLocalesOf(locales: Locales): string[] {
    return supportedLocalesOf(locales);
  }

  /** Bound, like `Intl.NumberFormat.prototype.format`, so `values.map(nf.format)` works. */
  readonly format = (value: Numeric): string => {
    const n = this.#native;
    const v = mathematicalValue(value);
    if (typeof v !== "number") {
      const hit = this.#recent.get(v);
      if (hit !== undefined) {
        return hit;
      }
      return remember(this.#recent, v, fast?.decimal?.(n, v) ?? call(() => n.formatDecimal(v)));
    }
    // -0 formats as "-0", but a Map keys it with 0.
    if (Object.is(v, -0)) {
      return call(() => n.format(v));
    }
    const hit = this.#recent.get(v);
    if (hit !== undefined) {
      return hit;
    }
    return remember(this.#recent, v, fast?.number(n, v) ?? call(() => n.format(v)));
  };

  formatToParts(value: Numeric): FormatPart[] {
    const n = this.#native;
    const v = mathematicalValue(value);
    return toParts(
      call(() => (typeof v === "number" ? n.formatToParts(v) : n.formatDecimalToParts(v))),
    );
  }

  /** `formatRange(start, end)`: `"3–5 km"`, `"~$3.00"` when both ends format the same. */
  formatRange(start: Numeric, end: Numeric): string {
    const n = this.#native;
    const [x, y] = rangeValues(start, end);
    return call(() =>
      typeof x === "number" ? n.formatRange(x, y as number) : n.formatRangeDecimal(x, y as string),
    );
  }

  /** `formatRangeToParts(start, end)`: each part says whether it's the start, the end or shared. */
  formatRangeToParts(start: Numeric, end: Numeric): NumberRangeFormatPart[] {
    const n = this.#native;
    const [x, y] = rangeValues(start, end);
    const parts = call(() =>
      typeof x === "number"
        ? n.formatRangeToParts(x, y as number)
        : n.formatRangeDecimalToParts(x, y as string),
    );
    return parts.map((p) => ({
      type: p.kind,
      value: p.value,
      source: (p.source ?? "shared") as NumberRangeFormatPart["source"],
    }));
  }

  /** Formats a whole column in one call across the bridge. */
  formatMany(values: readonly Numeric[]): string[] {
    const n = this.#native;
    const vs = values.map(mathematicalValue);
    if (vs.length === 0) {
      return [];
    }
    if (vs.every((v) => typeof v === "number")) {
      return splitMany(call(() => n.formatMany(vs as number[])));
    }
    // The exact path takes decimal literals only: a batch holding NaN or ±Infinity goes one by one.
    if (vs.every((v) => typeof v === "string" || Number.isFinite(v))) {
      return splitMany(
        call(() => n.formatManyDecimal(vs.map((v) => (Object.is(v, -0) ? "-0" : String(v))))),
      );
    }
    return vs.map((v) => call(() => (typeof v === "number" ? n.format(v) : n.formatDecimal(v))));
  }

  resolvedOptions(): ResolvedNumberFormatOptions {
    const r = this.#native.resolvedOptions();
    return defined({
      ...r,
      useGrouping:
        r.useGrouping === "false"
          ? false
          : (r.useGrouping as ResolvedNumberFormatOptions["useGrouping"]),
    });
  }

  get [Symbol.toStringTag]() {
    return "Intl.NumberFormat";
  }
}

/**
 * `useGrouping` as ECMA-402's GetBooleanOrStringNumberFormatOption reads it: `true` is "always",
 * any falsy value is `false`, and the strings "true" and "false" fall back to the default.
 */
function groupingOption(v: unknown): string | undefined {
  if (v === undefined) {
    return undefined;
  }
  if (v === true) {
    return "always";
  }
  if (!v) {
    return "false";
  }
  const s = str("useGrouping", v)!;
  return s === "true" || s === "false" ? undefined : s;
}

/** A decimal literal the engine can format exactly. */
const DECIMAL_LITERAL = /^[+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?$/;

/**
 * ECMA-402's ToIntlMathematicalValue: bigints and decimal strings stay exact (as strings); any
 * other string goes through `Number` ("Infinity", "0x10", "" → 0, "abc" → NaN), as does every
 * other value (`undefined` → NaN, `null` → 0, `true` → 1).
 */
function mathematicalValue(value: unknown): number | string {
  const v: unknown = typeof value === "object" && value !== null ? value.valueOf() : value;
  if (typeof v === "number") {
    return v;
  }
  if (typeof v === "bigint") {
    return v.toString();
  }
  if (typeof v === "string") {
    const s = v.trim();
    return DECIMAL_LITERAL.test(s) ? s : Number(s);
  }
  return Number(v);
}

/** `formatRange`'s ToNumber and TimeClip: both dates are required (ECMA-402 FormatDateTimeRange). */
function toRangeEpochMs(start: unknown, end: unknown): [number, number] {
  if (start === undefined || end === undefined) {
    throw new TypeError("startDate and endDate are required");
  }
  // Both are converted before either is checked, as in the spec.
  const x = toNumber(start);
  const y = toNumber(end);
  return [timeClip(x), timeClip(y)];
}

function toNumber(date: unknown): number {
  if (typeof date === "bigint") {
    throw new TypeError("Cannot convert a BigInt value to a number");
  }
  return Number(date);
}

function timeClip(ms: number): number {
  if (!Number.isFinite(ms) || Math.abs(ms) > 8.64e15) {
    throw new RangeError("Invalid time value");
  }
  return Math.trunc(ms) + 0;
}

/**
 * The two ends of a range, as ECMA-402's formatRange and selectRange read them: `undefined` is a
 * TypeError, NaN a RangeError. Both go to the engine as numbers, or both as exact decimal strings
 * when either is a bigint or decimal string (an infinite end then makes both numbers).
 */
function rangeValues(start: unknown, end: unknown): [number, number] | [string, string] {
  if (start === undefined || end === undefined) {
    throw new TypeError(`Invalid ${start === undefined ? "start" : "end"} : undefined`);
  }
  const x = mathematicalValue(start);
  const y = mathematicalValue(end);
  if (typeof x === "number" && Number.isNaN(x)) {
    throw new RangeError("Invalid start : NaN");
  }
  if (typeof y === "number" && Number.isNaN(y)) {
    throw new RangeError("Invalid end : NaN");
  }
  if (typeof x === "number" && typeof y === "number") {
    return [x, y];
  }
  if ([x, y].every((v) => typeof v === "string" || Number.isFinite(v))) {
    return [exactDecimal(x), exactDecimal(y)];
  }
  return [Number(x), Number(y)];
}

/** A finite number's decimal literal, or a decimal string as is. */
function exactDecimal(v: number | string): string {
  if (typeof v === "string") {
    return v;
  }
  return Object.is(v, -0) ? "-0" : String(v);
}

/** ECMA-402's ToNumber and TimeClip on a `format(date)` argument. */
function toEpochMs(date: unknown): number {
  if (date === undefined) {
    return Date.now();
  }
  if (typeof date === "bigint") {
    throw new TypeError("Cannot convert a BigInt value to a number");
  }
  const ms = Number(date);
  if (!Number.isFinite(ms) || Math.abs(ms) > 8.64e15) {
    throw new RangeError("Invalid time value");
  }
  return Math.trunc(ms) + 0;
}

/**
 * A `DateTimeFormat` options bag as the engine takes it; `devicePreferences: true` brings in the
 * device's hour cycle. `MessageFormat`'s custom `date` and `time` styles go through here too.
 */
function dateTimeFormatRecord(o: DateTimeFormatOptions): Generated.DateTimeFormatOptions {
  const followDevice =
    o.devicePreferences === true && o.hour12 === undefined && o.hourCycle === undefined;
  return {
    calendar: str("calendar", o.calendar),
    numberingSystem: str("numberingSystem", o.numberingSystem),
    timeZone: str("timeZone", o.timeZone),
    hour12: bool(o.hour12),
    hourCycle: followDevice ? device.hourCycle : str("hourCycle", o.hourCycle),
    dateStyle: str("dateStyle", o.dateStyle),
    timeStyle: str("timeStyle", o.timeStyle),
    weekday: str("weekday", o.weekday),
    era: str("era", o.era),
    year: str("year", o.year),
    month: str("month", o.month),
    day: str("day", o.day),
    dayPeriod: str("dayPeriod", o.dayPeriod),
    hour: str("hour", o.hour),
    minute: str("minute", o.minute),
    second: str("second", o.second),
    fractionalSecondDigits: int("fractionalSecondDigits", o.fractionalSecondDigits),
    timeZoneName: str("timeZoneName", o.timeZoneName),
  };
}

export class DateTimeFormat {
  readonly #native: Generated.DateTimeFormatLike;
  /** Recent instants and their strings; see {@link remember}. */
  readonly #recent = new Map<number, string>();

  constructor(locales?: Locales, options: DateTimeFormatOptions = {}) {
    const list = toList(locales);
    const record = dateTimeFormatRecord(options);
    this.#native = call(() => new (b().DateTimeFormat)(list, record));
  }

  static supportedLocalesOf(locales: Locales): string[] {
    return supportedLocalesOf(locales);
  }

  readonly format = (date?: Date | number): string => {
    const n = this.#native;
    const ms = toEpochMs(date);
    const hit = this.#recent.get(ms);
    if (hit !== undefined) {
      return hit;
    }
    return remember(this.#recent, ms, fast?.date(n, ms) ?? call(() => n.format(ms)));
  };

  formatToParts(date?: Date | number): FormatPart[] {
    const n = this.#native;
    return toParts(call(() => n.formatToParts(toEpochMs(date))));
  }

  formatMany(dates: readonly (Date | number)[]): string[] {
    if (dates.length === 0) {
      return [];
    }
    const n = this.#native;
    return splitMany(call(() => n.formatMany(dates.map((d) => toEpochMs(d)))));
  }

  /** `"Jan 10 – 20, 2026"`: the fields both dates share are written once. */
  formatRange(startDate: Date | number, endDate: Date | number): string {
    const n = this.#native;
    const [x, y] = toRangeEpochMs(startDate, endDate);
    return call(() => n.formatRange(x, y));
  }

  formatRangeToParts(startDate: Date | number, endDate: Date | number): DateTimeRangeFormatPart[] {
    const n = this.#native;
    const [x, y] = toRangeEpochMs(startDate, endDate);
    return call(() => n.formatRangeToParts(x, y)).map((p) => ({
      type: p.kind,
      value: p.value,
      source: (p.source ?? "shared") as DateTimeRangeFormatPart["source"],
    }));
  }

  resolvedOptions(): ResolvedDateTimeFormatOptions {
    return defined({ ...this.#native.resolvedOptions() });
  }

  get [Symbol.toStringTag]() {
    return "Intl.DateTimeFormat";
  }
}

export class PluralRules {
  readonly #native: Generated.PluralRulesLike;

  constructor(locales?: Locales, options: PluralRulesOptions = {}) {
    const o = options;
    this.#native = call(
      () =>
        new (b().PluralRules)(toList(locales), {
          kind: str("type", o.type),
          notation: str("notation", o.notation),
          compactDisplay: str("compactDisplay", o.compactDisplay),
          minimumIntegerDigits: int("minimumIntegerDigits", o.minimumIntegerDigits),
          minimumFractionDigits: int("minimumFractionDigits", o.minimumFractionDigits),
          maximumFractionDigits: int("maximumFractionDigits", o.maximumFractionDigits),
          minimumSignificantDigits: int("minimumSignificantDigits", o.minimumSignificantDigits),
          maximumSignificantDigits: int("maximumSignificantDigits", o.maximumSignificantDigits),
          roundingMode: str("roundingMode", o.roundingMode),
          roundingPriority: str("roundingPriority", o.roundingPriority),
          trailingZeroDisplay: str("trailingZeroDisplay", o.trailingZeroDisplay),
          roundingIncrement: int("roundingIncrement", o.roundingIncrement),
        }),
    );
  }

  static supportedLocalesOf(locales: Locales): string[] {
    return supportedLocalesOf(locales);
  }

  select(value: Numeric): string {
    const n = this.#native;
    const v = mathematicalValue(value);
    if (typeof v !== "number") {
      return call(() => n.selectDecimal(v));
    }
    return fast?.pluralSelect?.(n, v) ?? call(() => n.select(v));
  }

  /** `selectRange(start, end)`: the plural category of a range, from CLDR's plural ranges. */
  selectRange(start: Numeric, end: Numeric): string {
    const n = this.#native;
    const [x, y] = rangeValues(start, end);
    return call(() =>
      typeof x === "number" ? n.selectRange(x, y as number) : n.selectRangeDecimal(x, y as string),
    );
  }

  selectMany(values: readonly number[]): string[] {
    const n = this.#native;
    return call(() => n.selectMany([...values]));
  }

  resolvedOptions(): ResolvedPluralRulesOptions {
    const r = this.#native.resolvedOptions();
    // In the order of ECMA-402's table.
    return defined({
      locale: r.locale,
      type: r.kind,
      notation: r.notation,
      compactDisplay: r.compactDisplay,
      minimumIntegerDigits: r.minimumIntegerDigits,
      minimumFractionDigits: r.minimumFractionDigits,
      maximumFractionDigits: r.maximumFractionDigits,
      minimumSignificantDigits: r.minimumSignificantDigits,
      maximumSignificantDigits: r.maximumSignificantDigits,
      pluralCategories: r.pluralCategories,
      roundingIncrement: r.roundingIncrement,
      roundingMode: r.roundingMode,
      roundingPriority: r.roundingPriority,
      trailingZeroDisplay: r.trailingZeroDisplay,
    });
  }

  get [Symbol.toStringTag]() {
    return "Intl.PluralRules";
  }
}

export class ListFormat {
  readonly #native: Generated.ListFormatLike;

  constructor(locales?: Locales, options: ListFormatOptions = {}) {
    this.#native = call(
      () =>
        new (b().ListFormat)(toList(locales), {
          kind: str("type", options.type),
          style: str("style", options.style),
        }),
    );
  }

  static supportedLocalesOf(locales: Locales): string[] {
    return supportedLocalesOf(locales);
  }

  format(list: Iterable<string>): string {
    const items = listItems(list);
    return fast?.list?.(this.#native, items) ?? call(() => this.#native.format(items));
  }

  formatToParts(list: Iterable<string>): FormatPart[] {
    const items = listItems(list);
    return toParts(call(() => this.#native.formatToParts(items)));
  }

  resolvedOptions(): ResolvedListFormatOptions {
    const { kind, ...rest } = this.#native.resolvedOptions();
    return { ...rest, type: kind };
  }

  get [Symbol.toStringTag]() {
    return "Intl.ListFormat";
  }
}

function listItems(list: Iterable<string>): string[] {
  const items = Array.from(list);
  for (const item of items) {
    if (typeof item !== "string") {
      throw new TypeError("Iterable yielded a value that isn't a string");
    }
  }
  return items;
}

export class RelativeTimeFormat {
  readonly #native: Generated.RelativeTimeFormatLike;

  constructor(locales?: Locales, options: RelativeTimeFormatOptions = {}) {
    this.#native = call(
      () =>
        new (b().RelativeTimeFormat)(toList(locales), {
          numberingSystem: str("numberingSystem", options.numberingSystem),
          style: str("style", options.style),
          numeric: str("numeric", options.numeric),
        }),
    );
  }

  static supportedLocalesOf(locales: Locales): string[] {
    return supportedLocalesOf(locales);
  }

  format(value: number, unit: RelativeTimeUnit): string {
    const n = this.#native;
    const v = Number(value);
    const u = String(unit);
    return fast?.relativeTime?.(n, v, u) ?? call(() => n.format(v, u));
  }

  formatToParts(value: number, unit: RelativeTimeUnit): RelativeTimeFormatPart[] {
    return call(() => this.#native.formatToParts(Number(value), String(unit))).map((p) =>
      defined({ type: p.kind, value: p.value, unit: p.unit }),
    );
  }

  resolvedOptions(): ResolvedRelativeTimeFormatOptions {
    return { ...this.#native.resolvedOptions() };
  }

  get [Symbol.toStringTag]() {
    return "Intl.RelativeTimeFormat";
  }
}

export type DurationUnitStyle = "long" | "short" | "narrow";
export type DurationClockStyle = DurationUnitStyle | "numeric" | "2-digit";
export type DurationDisplay = "auto" | "always";

export interface DurationFormatOptions {
  localeMatcher?: "lookup" | "best fit";
  numberingSystem?: string;
  style?: "long" | "short" | "narrow" | "digital";
  years?: DurationUnitStyle;
  yearsDisplay?: DurationDisplay;
  months?: DurationUnitStyle;
  monthsDisplay?: DurationDisplay;
  weeks?: DurationUnitStyle;
  weeksDisplay?: DurationDisplay;
  days?: DurationUnitStyle;
  daysDisplay?: DurationDisplay;
  hours?: DurationClockStyle;
  hoursDisplay?: DurationDisplay;
  minutes?: DurationClockStyle;
  minutesDisplay?: DurationDisplay;
  seconds?: DurationClockStyle;
  secondsDisplay?: DurationDisplay;
  milliseconds?: DurationUnitStyle | "numeric";
  millisecondsDisplay?: DurationDisplay;
  microseconds?: DurationUnitStyle | "numeric";
  microsecondsDisplay?: DurationDisplay;
  nanoseconds?: DurationUnitStyle | "numeric";
  nanosecondsDisplay?: DurationDisplay;
  /** 0–9 digits after the decimal separator of the smallest non-numeric unit (usually seconds). */
  fractionalDigits?: number;
}

export interface ResolvedDurationFormatOptions {
  locale: string;
  numberingSystem: string;
  style: string;
  years: string;
  yearsDisplay: string;
  months: string;
  monthsDisplay: string;
  weeks: string;
  weeksDisplay: string;
  days: string;
  daysDisplay: string;
  hours: string;
  hoursDisplay: string;
  minutes: string;
  minutesDisplay: string;
  seconds: string;
  secondsDisplay: string;
  milliseconds: string;
  millisecondsDisplay: string;
  microseconds: string;
  microsecondsDisplay: string;
  nanoseconds: string;
  nanosecondsDisplay: string;
  fractionalDigits?: number;
}

/** A duration: any object with some of these integer fields (`Temporal.Duration` works too). */
export interface DurationInput {
  years?: number;
  months?: number;
  weeks?: number;
  days?: number;
  hours?: number;
  minutes?: number;
  seconds?: number;
  milliseconds?: number;
  microseconds?: number;
  nanoseconds?: number;
}

export interface DurationFormatPart extends FormatPart {
  /** The singular unit a number part belongs to (`"hour"`); absent on separators. */
  unit?: string;
}

/** ECMA-402's GetOptionsObject. */
function optionsObject<T extends object>(options: T | undefined): Partial<T> {
  if (options === undefined) {
    return {};
  }
  if (options === null || typeof options !== "object") {
    throw new TypeError("Options must be an object");
  }
  return options;
}

/** The Duration Record fields, in the (alphabetical) order ToDurationRecord reads them. */
const DURATION_FIELDS = [
  "days",
  "hours",
  "microseconds",
  "milliseconds",
  "minutes",
  "months",
  "nanoseconds",
  "seconds",
  "weeks",
  "years",
] as const;

/** ECMA-402's ToDurationRecord. Signs and ranges are checked by the engine. */
function toDurationRecord(input: unknown): Generated.DurationRecord {
  if (input === null || (typeof input !== "object" && typeof input !== "function")) {
    if (typeof input === "string") {
      throw new RangeError("Duration strings aren't supported; pass an object");
    }
    throw new TypeError("A duration must be an object");
  }
  const source = input as Record<string, unknown>;
  const out: Generated.DurationRecord = {
    years: 0,
    months: 0,
    weeks: 0,
    days: 0,
    hours: 0,
    minutes: 0,
    seconds: 0,
    milliseconds: 0,
    microseconds: 0,
    nanoseconds: 0,
  };
  let any = false;
  for (const field of DURATION_FIELDS) {
    const v = source[field];
    if (v === undefined) {
      continue;
    }
    any = true;
    if (typeof v === "bigint") {
      throw new TypeError("Cannot convert a BigInt value to a number");
    }
    if (typeof v === "symbol") {
      throw new TypeError("Cannot convert a Symbol value to a number");
    }
    const n = Number(v);
    if (!Number.isInteger(n)) {
      throw new RangeError(`Invalid duration value ${field}: ${String(v)}`);
    }
    out[field] = n + 0;
  }
  if (!any) {
    throw new TypeError("A duration needs at least one of years … nanoseconds");
  }
  return out;
}

/** GetNumberOption(options, "fractionalDigits", 0, 9, undefined). */
function fractionalDigits(v: unknown): number | undefined {
  if (v === undefined) {
    return undefined;
  }
  const n = Number(v);
  if (Number.isNaN(n) || n < 0 || n > 9) {
    throw new RangeError("fractionalDigits value is out of range.");
  }
  return Math.floor(n);
}

/** `Intl.DurationFormat` (ES2025): `"1 hr, 2 min"`, `"1:02:03"`. */
export class DurationFormat {
  readonly #native: Generated.DurationFormatLike;

  constructor(locales?: Locales, options?: DurationFormatOptions) {
    const o = optionsObject(options);
    this.#native = call(
      () =>
        new (b().DurationFormat)(toList(locales), {
          numberingSystem: str("numberingSystem", o.numberingSystem),
          style: str("style", o.style),
          years: str("years", o.years),
          yearsDisplay: str("yearsDisplay", o.yearsDisplay),
          months: str("months", o.months),
          monthsDisplay: str("monthsDisplay", o.monthsDisplay),
          weeks: str("weeks", o.weeks),
          weeksDisplay: str("weeksDisplay", o.weeksDisplay),
          days: str("days", o.days),
          daysDisplay: str("daysDisplay", o.daysDisplay),
          hours: str("hours", o.hours),
          hoursDisplay: str("hoursDisplay", o.hoursDisplay),
          minutes: str("minutes", o.minutes),
          minutesDisplay: str("minutesDisplay", o.minutesDisplay),
          seconds: str("seconds", o.seconds),
          secondsDisplay: str("secondsDisplay", o.secondsDisplay),
          milliseconds: str("milliseconds", o.milliseconds),
          millisecondsDisplay: str("millisecondsDisplay", o.millisecondsDisplay),
          microseconds: str("microseconds", o.microseconds),
          microsecondsDisplay: str("microsecondsDisplay", o.microsecondsDisplay),
          nanoseconds: str("nanoseconds", o.nanoseconds),
          nanosecondsDisplay: str("nanosecondsDisplay", o.nanosecondsDisplay),
          fractionalDigits: fractionalDigits(o.fractionalDigits),
        }),
    );
  }

  static supportedLocalesOf(locales: Locales): string[] {
    return supportedLocalesOf(locales);
  }

  format(duration: DurationInput): string {
    const record = toDurationRecord(duration);
    return call(() => this.#native.format(record));
  }

  formatToParts(duration: DurationInput): DurationFormatPart[] {
    const record = toDurationRecord(duration);
    return call(() => this.#native.formatToParts(record)).map((p) =>
      defined({ type: p.kind, value: p.value, unit: p.unit }),
    );
  }

  resolvedOptions(): ResolvedDurationFormatOptions {
    return defined({ ...this.#native.resolvedOptions() });
  }

  get [Symbol.toStringTag]() {
    return "Intl.DurationFormat";
  }
}

/**
 * A message argument. Numbers, bigints and decimal strings format as numbers in `number` and
 * `plural` arguments (bigints and decimal strings exactly); `Date`s format as dates.
 */
export type MessageValue = number | bigint | string | boolean | Date | null | undefined;
/** Renders a rich-text tag (`<b>…</b>`) from its formatted children. */
export type MessageTagFunction = (chunks: string[]) => string;
export type MessageValues = Readonly<Record<string, MessageValue | MessageTagFunction>>;

/**
 * Named styles for `{n, number, name}`, `{d, date, name}` and `{d, time, name}`, as
 * `intl-messageformat`'s `formats`. A style named like a built-in one (`integer`, `percent`,
 * `currency`; `short`, `medium`, `long`, `full`) is merged over it, option by option.
 */
export interface MessageFormats {
  number?: Readonly<Record<string, NumberFormatOptions | undefined>>;
  date?: Readonly<Record<string, DateTimeFormatOptions | undefined>>;
  time?: Readonly<Record<string, DateTimeFormatOptions | undefined>>;
}

export interface MessageFormatOptions {
  /** Treat `<b>…</b>` as plain text instead of tags. */
  ignoreTag?: boolean;
  /** Custom named styles: `{ number: { money: { style: "currency", currency: "EUR" } } }`. */
  formats?: MessageFormats;
}

export interface ResolvedMessageFormatOptions {
  locale: string;
}

export interface MessageFormatPart {
  /** `literal` text, a formatted `argument`, or a rich-text tag boundary. */
  type: "literal" | "argument" | "openTag" | "closeTag";
  /** The text; for tag boundaries, the tag as written (`<b>`, `</b>`). */
  value: string;
  /** The argument or tag name. */
  name?: string;
}

function messageArguments(values: MessageValues | undefined): Generated.MessageArgument[] {
  const out: Generated.MessageArgument[] = [];
  if (values === undefined || values === null) {
    return out;
  }
  for (const name of Object.keys(values)) {
    const v = values[name];
    if (typeof v === "function") {
      continue;
    }
    if (typeof v === "number") {
      out.push({ name, kind: "number", value: Object.is(v, -0) ? "-0" : String(v) });
    } else if (typeof v === "bigint") {
      out.push({ name, kind: "decimal", value: v.toString() });
    } else if (v instanceof Date) {
      out.push({ name, kind: "date", value: String(v.getTime()) });
    } else if (v === undefined || v === null) {
      out.push({ name, kind: "string", value: "" });
    } else {
      out.push({ name, kind: "string", value: String(v) });
    }
  }
  return out;
}

/** The named styles of each `formats` bag, later bags winning, as the engine takes them. */
function messageStyles<O, R>(
  kind: keyof MessageFormats,
  bags: readonly (MessageFormats | undefined)[],
  convert: (o: O) => R,
): { name: string; options: R }[] {
  const merged = new Map<string, O>();
  for (const bag of bags) {
    const styles = bag?.[kind] as Readonly<Record<string, O | undefined>> | undefined;
    if (styles === undefined || styles === null) {
      continue;
    }
    if (typeof styles !== "object") {
      throw new TypeError(`formats.${kind} must be an object`);
    }
    for (const name of Object.keys(styles)) {
      const style = styles[name];
      if (style === undefined || style === null) {
        continue;
      }
      if (typeof style !== "object") {
        throw new TypeError(`formats.${kind}.${name} must be an options object`);
      }
      merged.set(name, style);
    }
  }
  return Array.from(merged, ([name, o]) => ({ name, options: convert(o) }));
}

function hasTagFunction(values: MessageValues | undefined): boolean {
  if (!values) {
    return false;
  }
  for (const name of Object.keys(values)) {
    if (typeof values[name] === "function") {
      return true;
    }
  }
  return false;
}

/**
 * An ICU MessageFormat message (`"{count, plural, one {# item} other {# items}}"`), with the
 * syntax and meaning `intl-messageformat` (react-intl) gives it. Parsed once, on construction;
 * a malformed message throws a `SyntaxError` naming the line and column.
 */
export class MessageFormat {
  readonly #native: Generated.MessageFormatLike;

  /**
   * `new MessageFormat(message, locales, { formats, ignoreTag })`. `intl-messageformat`'s own
   * argument order works too: `new MessageFormat(message, locales, formats, { ignoreTag })`, and
   * a third argument holding `number`, `date` or `time` styles is read as `formats`.
   */
  constructor(
    message: string,
    locales?: Locales,
    options?: MessageFormatOptions | MessageFormats,
    opts?: MessageFormatOptions,
  ) {
    if (typeof message !== "string") {
      throw new TypeError("A message must be a string");
    }
    const list = toList(locales);
    const third = optionsObject(options as MessageFormatOptions & MessageFormats);
    const fourth = opts === undefined ? undefined : optionsObject(opts);
    const ignoreTag = fourth ? fourth.ignoreTag : third.ignoreTag;
    // The styles a bag holds directly (intl-messageformat's `formats` argument), then its
    // `formats` option.
    const bags: (MessageFormats | undefined)[] = [third, third.formats];
    if (fourth) {
      bags.push(fourth.formats);
    }
    const record: Generated.MessageFormatOptions = {
      ignoreTag: bool(ignoreTag),
      numberFormats: messageStyles("number", bags, numberFormatRecord),
      dateFormats: messageStyles("date", bags, dateTimeFormatRecord),
      timeFormats: messageStyles("time", bags, dateTimeFormatRecord),
    };
    this.#native = call(() => new (b().MessageFormat)(message, list, record));
  }

  /**
   * Formats the message. A tag whose name is a function in `values` is rendered by it, from its
   * formatted children; other tags are kept as written.
   */
  format(values?: MessageValues): string {
    if (!hasTagFunction(values)) {
      const args = messageArguments(values);
      return call(() => this.#native.format(args));
    }
    const stack: string[][] = [[]];
    for (const part of this.formatToParts(values)) {
      if (part.type === "openTag") {
        stack.push([]);
        continue;
      }
      const top = stack[stack.length - 1]!;
      if (part.type !== "closeTag" || stack.length === 1) {
        top.push(part.value);
        continue;
      }
      stack.pop();
      const render = values![part.name!];
      stack[stack.length - 1]!.push(
        typeof render === "function"
          ? String(render(top))
          : `<${part.name}>${top.join("")}${part.value}`,
      );
    }
    return stack[0]!.join("");
  }

  formatToParts(values?: MessageValues): MessageFormatPart[] {
    const args = messageArguments(values);
    return call(() => this.#native.formatToParts(args)).map((p) =>
      defined({ type: p.kind as MessageFormatPart["type"], value: p.value, name: p.name }),
    );
  }

  resolvedOptions(): ResolvedMessageFormatOptions {
    return { ...this.#native.resolvedOptions() };
  }

  get [Symbol.toStringTag]() {
    return "MessageFormat";
  }
}

export type DisplayNamesType =
  | "language"
  | "region"
  | "script"
  | "currency"
  | "calendar"
  | "dateTimeField";

export interface DisplayNamesOptions {
  localeMatcher?: "lookup" | "best fit";
  style?: "long" | "short" | "narrow";
  type: DisplayNamesType;
  fallback?: "code" | "none";
  languageDisplay?: "dialect" | "standard";
}

export interface ResolvedDisplayNamesOptions {
  locale: string;
  style: string;
  type: string;
  fallback: string;
  /** Only for `type: "language"`. */
  languageDisplay?: string;
}

/** ECMA-402 GetOptionsObject: an object, or `{}` for `undefined` where that's allowed. */
function getOptionsObject(options: unknown, required: boolean): Record<string, unknown> {
  if (options === undefined && !required) {
    return {};
  }
  if ((typeof options !== "object" && typeof options !== "function") || options === null) {
    throw new TypeError("Options must be an object");
  }
  return options as Record<string, unknown>;
}

function localeMatcher(o: Record<string, unknown>): void {
  const m = str("localeMatcher", o["localeMatcher"]);
  if (m !== undefined && m !== "lookup" && m !== "best fit") {
    throw new RangeError(`Value ${m} out of range for options property localeMatcher`);
  }
}

/** `Intl.DisplayNames`: localized names of languages, regions, scripts, currencies, calendars and date fields. */
export class DisplayNames {
  readonly #native: Generated.DisplayNamesLike;

  constructor(locales: Locales, options: DisplayNamesOptions) {
    const list = toList(locales);
    const o = getOptionsObject(options, true);
    // Read in the spec's order: a getter's side effects and the first error match Intl's.
    localeMatcher(o);
    const style = str("style", o["style"]);
    const kind = str("type", o["type"]);
    const fallback = str("fallback", o["fallback"]);
    const languageDisplay = str("languageDisplay", o["languageDisplay"]);
    this.#native = call(
      () => new (b().DisplayNames)(list, { kind, style, fallback, languageDisplay }),
    );
  }

  static supportedLocalesOf(locales: Locales): string[] {
    return supportedLocalesOf(locales);
  }

  /** The name of `code`, or the canonical code (or `undefined` with `fallback: "none"`). */
  of(code: string): string | undefined {
    if (typeof code === "symbol") {
      throw new TypeError("Cannot convert a Symbol value to a string");
    }
    const c = String(code);
    const name = fast?.displayName?.(this.#native, c);
    if (name !== undefined) {
      return name ?? undefined;
    }
    return call(() => this.#native.of(c));
  }

  resolvedOptions(): ResolvedDisplayNamesOptions {
    const r = this.#native.resolvedOptions();
    return defined({
      locale: r.locale,
      style: r.style,
      type: r.kind,
      fallback: r.fallback,
      languageDisplay: r.languageDisplay,
    });
  }

  get [Symbol.toStringTag]() {
    return "Intl.DisplayNames";
  }
}

export interface CollatorOptions {
  usage?: "sort" | "search";
  localeMatcher?: "lookup" | "best fit";
  collation?: string;
  numeric?: boolean;
  caseFirst?: "upper" | "lower" | "false";
  sensitivity?: "base" | "accent" | "case" | "variant";
  ignorePunctuation?: boolean;
}

export interface ResolvedCollatorOptions {
  locale: string;
  usage: string;
  sensitivity: string;
  ignorePunctuation: boolean;
  collation: string;
  numeric: boolean;
  caseFirst: string;
}

/** `Intl.Collator`: locale-aware string comparison, for sorting and searching. */
export class Collator {
  readonly #native: Generated.CollatorLike;
  #bound: ((x: string, y: string) => number) | undefined;

  constructor(locales?: Locales, options?: CollatorOptions) {
    const list = toList(locales);
    // CoerceOptionsToObject: `undefined` is `{}`, `null` throws.
    if (options === null) {
      throw new TypeError("Cannot convert null to an object");
    }
    const o = (options === undefined ? {} : Object(options)) as Record<string, unknown>;
    const usage = str("usage", o["usage"]);
    localeMatcher(o);
    const collation = str("collation", o["collation"]);
    const numeric = bool(o["numeric"]);
    const caseFirst = str("caseFirst", o["caseFirst"]);
    const sensitivity = str("sensitivity", o["sensitivity"]);
    const ignorePunctuation = bool(o["ignorePunctuation"]);
    this.#native = call(
      () =>
        new (b().Collator)(list, {
          usage,
          sensitivity,
          ignorePunctuation,
          collation,
          numeric,
          caseFirst,
        }),
    );
  }

  static supportedLocalesOf(locales: Locales): string[] {
    return supportedLocalesOf(locales);
  }

  /** A bound comparison function, as `Intl.Collator.prototype.compare`: pass it to `sort`. */
  get compare(): (x: string, y: string) => number {
    if (!this.#bound) {
      const native = this.#native;
      const compare = (x: unknown, y: unknown): number => {
        const a = String(x);
        const c = String(y);
        if (a === c) {
          return 0;
        }
        return fast?.compare?.(native, a, c) ?? native.compare(a, c);
      };
      Object.defineProperty(compare, "name", { value: "" });
      this.#bound = compare;
    }
    return this.#bound;
  }

  resolvedOptions(): ResolvedCollatorOptions {
    const r = this.#native.resolvedOptions();
    return {
      locale: r.locale,
      usage: r.usage,
      sensitivity: r.sensitivity,
      ignorePunctuation: r.ignorePunctuation,
      collation: r.collation,
      numeric: r.numeric,
      caseFirst: r.caseFirst,
    };
  }

  get [Symbol.toStringTag]() {
    return "Intl.Collator";
  }
}

export interface SegmenterOptions {
  localeMatcher?: "lookup" | "best fit";
  granularity?: "grapheme" | "word" | "sentence";
}

export interface ResolvedSegmenterOptions {
  locale: string;
  granularity: string;
}

export interface SegmentData {
  segment: string;
  /** UTF-16 offset of the segment in `input`. */
  index: number;
  input: string;
  /** Word granularity only: whether the segment is a word rather than spaces or punctuation. */
  isWordLike?: boolean;
}

interface Boundaries {
  readonly boundaries: readonly number[];
  readonly wordLike: readonly boolean[];
}

/** What `Intl.Segmenter.prototype.segment` returns: iterable, and searchable with `containing`. */
export interface Segments extends Iterable<SegmentData> {
  containing(index?: number): SegmentData | undefined;
  [Symbol.iterator](): IterableIterator<SegmentData>;
}

/** `Intl.Segmenter`: grapheme, word and sentence boundaries. */
export class Segmenter {
  readonly #native: Generated.SegmenterLike;
  readonly #word: boolean;

  constructor(locales?: Locales, options?: SegmenterOptions) {
    const list = toList(locales);
    const o = getOptionsObject(options, false);
    localeMatcher(o);
    const granularity = str("granularity", o["granularity"]);
    this.#native = call(() => new (b().Segmenter)(list, { granularity }));
    this.#word = this.#native.resolvedOptions().granularity === "word";
  }

  static supportedLocalesOf(locales: Locales): string[] {
    return supportedLocalesOf(locales);
  }

  /** Segments `input`. Boundaries are found on first use, in one native call. */
  segment(input: string): Segments {
    if (typeof input === "symbol") {
      throw new TypeError("Cannot convert a Symbol value to a string");
    }
    const native = this.#native;
    return new SegmentsImpl(String(input), this.#word, (s) => native.segment(s));
  }

  resolvedOptions(): ResolvedSegmenterOptions {
    return { ...this.#native.resolvedOptions() };
  }

  get [Symbol.toStringTag]() {
    return "Intl.Segmenter";
  }
}

class SegmentsImpl implements Segments {
  readonly #input: string;
  readonly #word: boolean;
  readonly #find: (input: string) => Boundaries;
  #found: Boundaries | undefined;

  constructor(input: string, word: boolean, find: (input: string) => Boundaries) {
    this.#input = input;
    this.#word = word;
    this.#find = find;
  }

  /** @internal */
  boundaries(): Boundaries {
    this.#found ??= this.#find(this.#input);
    return this.#found;
  }

  /** @internal The data for segment `i` (0 ≤ i < count). */
  at(i: number): SegmentData {
    const { boundaries, wordLike } = this.boundaries();
    const start = boundaries[i] ?? 0;
    const end = boundaries[i + 1] ?? this.#input.length;
    const data: SegmentData = {
      segment: this.#input.slice(start, end),
      index: start,
      input: this.#input,
    };
    if (this.#word) {
      data.isWordLike = wordLike[i] ?? false;
    }
    return data;
  }

  containing(index?: number): SegmentData | undefined {
    const n = Number(index);
    // ToIntegerOrInfinity: NaN (and `undefined`) is 0.
    const i = Number.isNaN(n) ? 0 : Math.trunc(n);
    if (i < 0 || i >= this.#input.length) {
      return undefined;
    }
    const { boundaries } = this.boundaries();
    // The last boundary at or before i.
    let lo = 0;
    let hi = boundaries.length - 1;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if ((boundaries[mid] ?? 0) <= i) {
        lo = mid;
      } else {
        hi = mid - 1;
      }
    }
    return this.at(lo);
  }

  [Symbol.iterator](): IterableIterator<SegmentData> {
    return new SegmentIterator(this) as unknown as IterableIterator<SegmentData>;
  }

  get [Symbol.toStringTag]() {
    return "Segments";
  }
}

class SegmentIterator {
  readonly #segments: SegmentsImpl;
  #next = 0;

  constructor(segments: SegmentsImpl) {
    this.#segments = segments;
  }

  next(): IteratorResult<SegmentData, undefined> {
    const count = this.#segments.boundaries().boundaries.length - 1;
    if (this.#next >= count) {
      return { value: undefined, done: true };
    }
    return { value: this.#segments.at(this.#next++), done: false };
  }

  get [Symbol.toStringTag]() {
    return "Segmenter String Iterator";
  }
}

// %SegmentIteratorPrototype% inherits from %IteratorPrototype%, so the iterator is itself
// iterable (and gets the iterator helpers where the runtime has them).
Object.setPrototypeOf(
  SegmentIterator.prototype,
  Object.getPrototypeOf(Object.getPrototypeOf([][Symbol.iterator]())) as object,
);

export function supportedLocalesOf(locales: Locales): string[] {
  return call(() => b().supportedLocalesOf(toList(locales)));
}

/** `Intl.getCanonicalLocales`. */
export function getCanonicalLocales(locales: Locales): string[] {
  return call(() => b().canonicalLocales(toList(locales)));
}

/**
 * The simple units `style: "unit"` accepts (`Intl.supportedValuesOf("unit")`); any `X-per-Y` pair
 * of them works too.
 */
export function supportedUnits(): string[] {
  return b().supportedUnits();
}

export type SupportedValuesKey =
  | "calendar"
  | "collation"
  | "currency"
  | "numberingSystem"
  | "timeZone"
  | "unit";

/**
 * `Intl.supportedValuesOf(key)`: the calendars, collations, currencies, numbering systems, time
 * zones (primary IANA names, from the bundled tzdb) or units this engine and its data pack
 * support, sorted. Any other key is a `RangeError`.
 */
export function supportedValuesOf(key: SupportedValuesKey): string[] {
  if (typeof key === "symbol") {
    throw new TypeError("Cannot convert a Symbol value to a string");
  }
  const k = String(key);
  return call(() => b().supportedValuesOf(k));
}

/** Formats many values with one formatter in one native call (`formatter.formatMany`). */
export function formatMany<V>(
  formatter: { formatMany(values: readonly V[]): string[] },
  values: readonly V[],
): string[] {
  return formatter.formatMany(values);
}

/** The CLDR, tz, ICU4X and engine versions in use, for logs and snapshot headers. */
export function dataVersion(): DataVersion {
  const v = b().dataVersion();
  return {
    cldr: v.cldr,
    tzdb: v.tzdb,
    icu4x: v.icu4x,
    engine: v.engine,
    packBytes: Number(v.packBytes),
  };
}

/** The locale used when a formatter is given none. Returns it canonicalized. */
export function setDefaultLocale(locale: string): string {
  sharedCollators.clear();
  return call(() => b().setDefaultLocale(locale));
}

const sharedCollators = new Map<string, Collator>();

/**
 * @internal The collator `String.prototype.localeCompare` uses: shared per locale when no
 * options are given, since that's how sorting code calls it, once per comparison.
 */
export function sharedCollator(locales: Locales, options: CollatorOptions | undefined): Collator {
  if (options !== undefined || (locales !== undefined && typeof locales !== "string")) {
    return new Collator(locales, options);
  }
  const key = locales ?? "";
  let collator = sharedCollators.get(key);
  if (!collator) {
    collator = new Collator(locales);
    if (sharedCollators.size >= 32) {
      sharedCollators.clear();
    }
    sharedCollators.set(key, collator);
  }
  return collator;
}

export function defaultLocale(): string {
  return b().defaultLocale();
}

/**
 * The zone used when a formatter is given none. Only the ID is taken; its rules always come
 * from the bundled tz database.
 */
export function setDefaultTimeZone(timeZone: string): string {
  return call(() => b().setDefaultTimeZone(timeZone));
}

export function defaultTimeZone(): string {
  return b().defaultTimeZone();
}

/** Device settings that formatters with `devicePreferences: true` follow. */
export function setDevicePreferences(preferences: DevicePreferences): void {
  device = { ...preferences };
}

export function devicePreferences(): DevicePreferences {
  return { ...device };
}

/** Drops cached native formatters; instances already made keep working. */
export function clearCache(): void {
  sharedCollators.clear();
  b().clearCache();
}

/**
 * Reads the host's locale, zone and hour cycle, where the host has an `Intl` to ask. Only IDs and
 * the 12/24-hour choice are taken from the device; every rule comes from the data pack.
 */
export function adoptHostDefaults(host: typeof Intl | undefined): void {
  if (!host?.DateTimeFormat) {
    return;
  }
  try {
    const resolved = new host.DateTimeFormat().resolvedOptions();
    if (resolved.locale) {
      setDefaultLocale(resolved.locale);
    }
    if (resolved.timeZone) {
      setDefaultTimeZone(resolved.timeZone);
    }
    const cycle = new host.DateTimeFormat(undefined, { hour: "numeric" }).resolvedOptions()
      .hourCycle;
    if (cycle) {
      setDevicePreferences({ hourCycle: cycle });
    }
  } catch {
    // A host Intl that can't answer leaves the defaults (en-US, UTC) in place.
  }
}

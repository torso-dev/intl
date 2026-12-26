/**
 * Puts Torso Format behind the global `Intl`, so code and libraries that already call `Intl`,
 * `toLocaleString` and friends (react-intl, date-fns, …) get pinned output untouched.
 */
import * as api from "./core";
import type { CollatorOptions, DateTimeFormatOptions, Locales, NumberFormatOptions } from "./core";

const NAMES = [
  "NumberFormat",
  "DateTimeFormat",
  "PluralRules",
  "ListFormat",
  "RelativeTimeFormat",
  "DurationFormat",
  "DisplayNames",
  "Collator",
  "Segmenter",
] as const;
type Name = (typeof NAMES)[number];

/** The `Intl` functions (not constructors) Torso Format provides. */
const FUNCTIONS = {
  getCanonicalLocales: api.getCanonicalLocales,
  supportedValuesOf: api.supportedValuesOf,
} as const;
type FunctionName = keyof typeof FUNCTIONS;
const FUNCTION_NAMES = Object.keys(FUNCTIONS) as FunctionName[];

export interface InstallOptions {
  /** Accepted for clarity; every locale in the data pack is always available. */
  locales?: "all";
}

type Ctor = new (...args: never[]) => object;

/** `Intl.NumberFormat`, `Intl.DateTimeFormat` and `Intl.Collator` may be called without `new`. */
function callable<C extends Ctor>(ctor: C): C {
  return new Proxy(ctor, {
    apply(target, _this, args) {
      return Reflect.construct(target, args);
    },
  });
}

/**
 * The constructors whose ECMA-402 steps handle an undefined NewTarget. Every other one throws a
 * `TypeError` when called without `new`, as a class does.
 */
const CALLABLE: ReadonlySet<Name> = new Set<Name>(["NumberFormat", "DateTimeFormat", "Collator"]);

function exposed(name: Name): Ctor {
  return CALLABLE.has(name) ? callable(CONSTRUCTORS[name]) : CONSTRUCTORS[name];
}

function define(target: object, key: PropertyKey, value: unknown) {
  Object.defineProperty(target, key, {
    value,
    writable: true,
    configurable: true,
    enumerable: false,
  });
}

type DateDefaults = "date" | "time" | "all";

/** ECMA-402 ToDateTimeOptions for the `toLocale*String` methods. */
function dateOptions(
  options: DateTimeFormatOptions | undefined,
  required: "date" | "time" | "any",
  defaults: DateDefaults,
) {
  const o: DateTimeFormatOptions = { ...options };
  const dateFields = [o.weekday, o.year, o.month, o.day];
  const timeFields = [o.dayPeriod, o.hour, o.minute, o.second, o.fractionalSecondDigits];
  let needDefaults = true;
  if ((required === "date" || required === "any") && dateFields.some((f) => f !== undefined)) {
    needDefaults = false;
  }
  if ((required === "time" || required === "any") && timeFields.some((f) => f !== undefined)) {
    needDefaults = false;
  }
  if (o.dateStyle !== undefined || o.timeStyle !== undefined) {
    needDefaults = false;
  }
  if (required === "date" && o.timeStyle !== undefined) {
    throw new TypeError("Invalid option : timeStyle");
  }
  if (required === "time" && o.dateStyle !== undefined) {
    throw new TypeError("Invalid option : dateStyle");
  }
  if (needDefaults && (defaults === "date" || defaults === "all")) {
    o.year = o.month = o.day = "numeric";
  }
  if (needDefaults && (defaults === "time" || defaults === "all")) {
    o.hour = o.minute = o.second = "numeric";
  }
  return o;
}

function intlObject(): Record<string, unknown> {
  if (!globalThis.Intl) {
    define(globalThis, "Intl", {});
  }
  return globalThis.Intl as unknown as Record<string, unknown>;
}

const CONSTRUCTORS: Record<Name, Ctor> = {
  NumberFormat: api.NumberFormat,
  DateTimeFormat: api.DateTimeFormat,
  PluralRules: api.PluralRules,
  ListFormat: api.ListFormat,
  RelativeTimeFormat: api.RelativeTimeFormat,
  DurationFormat: api.DurationFormat,
  DisplayNames: api.DisplayNames,
  Collator: api.Collator,
  Segmenter: api.Segmenter,
};

function dateMethod(required: "date" | "time" | "any", defaults: DateDefaults) {
  return function toLocale(this: Date, locales?: Locales, options?: DateTimeFormatOptions) {
    const t = this.getTime();
    if (Number.isNaN(t)) {
      return "Invalid Date";
    }
    return new api.DateTimeFormat(locales, dateOptions(options, required, defaults)).format(t);
  };
}

/** `String.prototype.localeCompare`, ECMA-402 §19.1.1: compares through `Intl.Collator`. */
function localeCompare(
  this: string,
  that: string,
  locales?: Locales,
  options?: CollatorOptions,
): number {
  if (this === null || this === undefined) {
    throw new TypeError("String.prototype.localeCompare called on null or undefined");
  }
  return api.sharedCollator(locales, options).compare(String(this), String(that));
}

export function createIntlPatch(isReady: () => boolean) {
  const host = globalThis.Intl as (typeof Intl & Record<string, unknown>) | undefined;
  const originals = {
    intl: host ? Object.fromEntries(NAMES.map((n) => [n, host[n]])) : undefined,
    functions: Object.fromEntries(FUNCTION_NAMES.map((n) => [n, host?.[n]])) as Record<
      FunctionName,
      unknown
    >,
    number: Number.prototype.toLocaleString,
    bigint: typeof BigInt === "function" ? BigInt.prototype.toLocaleString : undefined,
    date: Date.prototype.toLocaleString,
    dateDate: Date.prototype.toLocaleDateString,
    dateTime: Date.prototype.toLocaleTimeString,
    localeCompare: String.prototype.localeCompare,
  };
  let installed = false;

  function assertReady() {
    if (!isReady()) {
      throw new Error(
        "Torso Format isn't loaded yet: await init() from @torso/format before install()/polyfill().",
      );
    }
  }

  /**
   * Adds Torso Format only where the runtime has no implementation. Safe, but output still varies
   * wherever the device has its own.
   */
  function polyfill(): void {
    assertReady();
    const intl = intlObject();
    for (const name of NAMES) {
      if (typeof intl[name] !== "function") {
        define(intl, name, exposed(name));
      }
    }
    for (const name of FUNCTION_NAMES) {
      if (typeof intl[name] !== "function") {
        define(intl, name, FUNCTIONS[name]);
      }
    }
  }

  /**
   * Replaces the `Intl` constructors and the `toLocale*String` methods outright, so every caller
   * gets identical output. Run it first, before anything caches a formatter.
   */
  function install(_options: InstallOptions = {}): void {
    assertReady();
    const intl = intlObject();
    for (const name of NAMES) {
      define(intl, name, exposed(name));
    }
    for (const name of FUNCTION_NAMES) {
      define(intl, name, FUNCTIONS[name]);
    }

    define(
      Number.prototype,
      "toLocaleString",
      function toLocaleString(this: number, locales?: Locales, options?: NumberFormatOptions) {
        return new api.NumberFormat(locales, options).format(Number(this.valueOf()));
      },
    );
    if (typeof BigInt === "function") {
      define(
        BigInt.prototype,
        "toLocaleString",
        function toLocaleString(this: bigint, locales?: Locales, options?: NumberFormatOptions) {
          return new api.NumberFormat(locales, options).format(this.valueOf());
        },
      );
    }
    define(Date.prototype, "toLocaleString", dateMethod("any", "all"));
    define(Date.prototype, "toLocaleDateString", dateMethod("date", "date"));
    define(Date.prototype, "toLocaleTimeString", dateMethod("time", "time"));
    define(String.prototype, "localeCompare", localeCompare);
    installed = true;
  }

  /** Puts back what `install()` replaced. */
  function uninstall(): void {
    if (!installed) {
      return;
    }
    const intl = intlObject();
    for (const name of NAMES) {
      const original = originals.intl?.[name];
      if (original === undefined) {
        delete intl[name];
      } else {
        define(intl, name, original);
      }
    }
    for (const name of FUNCTION_NAMES) {
      const original = originals.functions[name];
      if (original === undefined) {
        delete intl[name];
      } else {
        define(intl, name, original);
      }
    }
    define(Number.prototype, "toLocaleString", originals.number);
    if (originals.bigint) {
      define(BigInt.prototype, "toLocaleString", originals.bigint);
    }
    define(Date.prototype, "toLocaleString", originals.date);
    define(Date.prototype, "toLocaleDateString", originals.dateDate);
    define(Date.prototype, "toLocaleTimeString", originals.dateTime);
    define(String.prototype, "localeCompare", originals.localeCompare);
    installed = false;
  }

  return { polyfill, install, uninstall, isInstalled: () => installed };
}

export type { Name as IntlName };

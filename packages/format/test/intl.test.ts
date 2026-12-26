import { afterEach, describe, expect, it } from "vitest";

import {
  Collator,
  DateTimeFormat,
  DisplayNames,
  DurationFormat,
  ListFormat,
  NumberFormat,
  PluralRules,
  RelativeTimeFormat,
  Segmenter,
  supportedValuesOf,
} from "../src/index.web.ts";
import { install, isInstalled, polyfill, uninstall } from "../src/intl.web.ts";

const T = Date.UTC(2025, 11, 10, 15, 45);
const intl = Intl as unknown as Record<string, unknown>;

/** Everything `install()` replaces, as the host has it. */
const HOST = {
  intl: Object.fromEntries(
    [
      "NumberFormat",
      "DateTimeFormat",
      "PluralRules",
      "ListFormat",
      "RelativeTimeFormat",
      "DurationFormat",
      "DisplayNames",
      "Collator",
      "Segmenter",
      "getCanonicalLocales",
      "supportedValuesOf",
    ].map((n) => [n, intl[n]]),
  ),
  number: Number.prototype.toLocaleString,
  bigint: BigInt.prototype.toLocaleString,
  date: Date.prototype.toLocaleString,
  dateDate: Date.prototype.toLocaleDateString,
  dateTime: Date.prototype.toLocaleTimeString,
  localeCompare: String.prototype.localeCompare,
};

type AnyCtor = (new (...args: unknown[]) => object) & {
  supportedLocalesOf(locales: string[]): string[];
};
const ctor = (name: string) => intl[name] as AnyCtor;

/**
 * Each constructor `install()` puts on `Intl`: its class, a use and its result, and whether
 * ECMA-402 lets it be called without `new`.
 */
const CONSTRUCTORS: [string, unknown, (c: AnyCtor) => unknown, unknown, boolean][] = [
  [
    "NumberFormat",
    NumberFormat,
    (c) => (new c("fr-FR") as NumberFormat).format(1234.5),
    "1 234,5",
    true,
  ],
  [
    "DateTimeFormat",
    DateTimeFormat,
    (c) => (new c("en-GB", { timeZone: "UTC", dateStyle: "medium" }) as DateTimeFormat).format(T),
    "10 Dec 2025",
    true,
  ],
  [
    "PluralRules",
    PluralRules,
    (c) => (new c("fr", { notation: "compact" }) as PluralRules).select(1_200_000),
    "many",
    false,
  ],
  [
    "ListFormat",
    ListFormat,
    (c) => (new c("en-GB") as ListFormat).format(["A", "B", "C"]),
    "A, B and C",
    false,
  ],
  [
    "RelativeTimeFormat",
    RelativeTimeFormat,
    (c) => (new c("en", { numeric: "auto" }) as RelativeTimeFormat).format(-1, "day"),
    "yesterday",
    false,
  ],
  [
    "DurationFormat",
    DurationFormat,
    (c) => (new c("en", { style: "digital" }) as DurationFormat).format({ minutes: 5 }),
    "0:05:00",
    false,
  ],
  [
    "DisplayNames",
    DisplayNames,
    (c) => (new c("en", { type: "region" }) as DisplayNames).of("DE"),
    "Germany",
    false,
  ],
  ["Collator", Collator, (c) => (new c("sv") as Collator).compare("ä", "z"), 1, true],
  [
    "Segmenter",
    Segmenter,
    (c) => [...(new c("en", { granularity: "word" }) as Segmenter).segment("Hi there")].length,
    3,
    false,
  ],
];

describe("install()", () => {
  afterEach(() => uninstall());

  it.each(CONSTRUCTORS)("replaces Intl.%s", (name, cls, use, expected, callable) => {
    install({ locales: "all" });
    expect(isInstalled()).toBe(true);
    const C = ctor(name);
    expect(C).not.toBe(HOST.intl[name]);
    const options = name === "DisplayNames" ? { type: "region" } : undefined;
    const instance = new C("en", options);
    expect(instance).toBeInstanceOf(cls as AnyCtor);
    expect(Object.prototype.toString.call(instance)).toBe(`[object Intl.${name}]`);
    expect(use(C)).toEqual(expected);
    expect(C.supportedLocalesOf(["fr-CA", "xx"])).toEqual(["fr-CA"]);
    // NumberFormat, DateTimeFormat and Collator may be called as functions; the rest need `new`.
    const called = (() => {
      try {
        const made = (C as unknown as (l: string, o: unknown) => object)("en", options);
        return made instanceof (cls as AnyCtor) ? "instance" : "something else";
      } catch (e) {
        return e instanceof TypeError ? "TypeError" : "another error";
      }
    })();
    expect(called).toBe(callable ? "instance" : "TypeError");
    // Not enumerable, as built-ins aren't.
    expect(Object.keys(Intl)).not.toContain(name);
    uninstall();
    expect(intl[name]).toBe(HOST.intl[name]);
  });

  it("replaces Intl.getCanonicalLocales and Intl.supportedValuesOf", () => {
    install();
    expect(Intl.getCanonicalLocales(["EN-us", "iw"])).toEqual(["en-US", "he"]);
    const zones = Intl.supportedValuesOf("timeZone");
    expect(zones).toEqual(supportedValuesOf("timeZone"));
    // Primary IANA names and "UTC", from the bundled tzdb (Node 22 lists "Asia/Calcutta").
    expect(zones).toContain("UTC");
    expect(zones).toContain("Asia/Kolkata");
    expect(zones).not.toContain("Asia/Calcutta");
    expect(Intl.supportedValuesOf("currency")).toContain("EUR");
    expect(() => Intl.supportedValuesOf("bogus" as never)).toThrow(RangeError);
    uninstall();
    expect(intl["getCanonicalLocales"]).toBe(HOST.intl["getCanonicalLocales"]);
    expect(intl["supportedValuesOf"]).toBe(HOST.intl["supportedValuesOf"]);
  });

  it("replaces toLocaleString, toLocaleDateString, toLocaleTimeString and localeCompare", () => {
    install();
    expect((1234.5).toLocaleString("fr-FR")).toBe("1 234,5");
    expect((0.5).toLocaleString("en", { style: "percent" })).toBe("50%");
    expect(12345n.toLocaleString("de-DE")).toBe("12.345");
    expect(12345678901234567890n.toLocaleString("en")).toBe("12,345,678,901,234,567,890");
    const d = new Date(T);
    expect(d.toLocaleDateString("en-US", { timeZone: "UTC" })).toBe("12/10/2025");
    expect(d.toLocaleTimeString("en-US", { timeZone: "UTC" })).toBe("3:45:00 PM");
    expect(d.toLocaleString("en-US", { timeZone: "UTC" })).toBe("12/10/2025, 3:45:00 PM");
    expect(d.toLocaleDateString("en-US", { timeZone: "UTC", month: "long" })).toBe("December");
    expect(new Date(Number.NaN).toLocaleString()).toBe("Invalid Date");
    expect(() => d.toLocaleDateString("en", { timeStyle: "short" })).toThrow(TypeError);
    expect(() => d.toLocaleTimeString("en", { dateStyle: "short" })).toThrow(TypeError);
    expect("ä".localeCompare("z", "sv")).toBe(1);
    expect("ä".localeCompare("z", "de")).toBe(-1);
    // Array.prototype.toLocaleString goes through the replaced methods.
    expect([1234.5, 5n].toLocaleString("de-DE")).toBe("1.234,5,5");
    uninstall();
    expect(Number.prototype.toLocaleString).toBe(HOST.number);
    expect(BigInt.prototype.toLocaleString).toBe(HOST.bigint);
    expect(Date.prototype.toLocaleString).toBe(HOST.date);
    expect(Date.prototype.toLocaleDateString).toBe(HOST.dateDate);
    expect(Date.prototype.toLocaleTimeString).toBe(HOST.dateTime);
    expect(String.prototype.localeCompare).toBe(HOST.localeCompare);
    expect(isInstalled()).toBe(false);
  });

  it("is undone by one uninstall() after installing twice", () => {
    install();
    install();
    uninstall();
    for (const [name, original] of Object.entries(HOST.intl)) {
      expect(intl[name]).toBe(original);
    }
    expect(Number.prototype.toLocaleString).toBe(HOST.number);
  });
});

describe("polyfill()", () => {
  it("leaves an existing implementation alone", () => {
    polyfill();
    const present = Object.entries(HOST.intl).filter(([, original]) => original !== undefined);
    for (const [name, original] of present) {
      expect(intl[name]).toBe(original);
    }
    expect(Number.prototype.toLocaleString).toBe(HOST.number);
  });

  it("adds what the runtime is missing", () => {
    const missing = ["Segmenter", "supportedValuesOf", "getCanonicalLocales"];
    for (const name of missing) {
      delete intl[name];
    }
    try {
      polyfill();
      expect(new (ctor("Segmenter"))("en")).toBeInstanceOf(Segmenter);
      expect((intl["supportedValuesOf"] as typeof supportedValuesOf)("currency")).toContain("EUR");
      expect((intl["getCanonicalLocales"] as (l: string) => string[])("EN-us")).toEqual(["en-US"]);
    } finally {
      for (const name of missing) {
        Object.defineProperty(Intl, name, {
          value: HOST.intl[name],
          writable: true,
          configurable: true,
          enumerable: false,
        });
      }
      // Node 22 has no Intl.DurationFormat, so polyfill() added one.
      if (HOST.intl["DurationFormat"] === undefined) {
        delete intl["DurationFormat"];
      }
    }
  });
});

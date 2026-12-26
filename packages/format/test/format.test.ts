import { describe, expect, it } from "vitest";

import {
  DateTimeFormat,
  ListFormat,
  NumberFormat,
  PluralRules,
  RelativeTimeFormat,
  dataVersion,
  formatMany,
  getCanonicalLocales,
  setDefaultLocale,
  setDefaultTimeZone,
  setDevicePreferences,
  supportedLocalesOf,
  supportedUnits,
  supportedValuesOf,
} from "../src/index.web.ts";

const T = Date.UTC(2025, 11, 10, 15, 45, 0, 123);

describe("NumberFormat", () => {
  it("formats like the site promises", () => {
    expect(new NumberFormat("fr-FR", { style: "currency", currency: "EUR" }).format(1234.5)).toBe(
      "1 234,50 €",
    );
    expect(new NumberFormat("fr-FR").format(1234.5)).toBe("1 234,5");
    expect(new NumberFormat("en-IN").format(1234567.891)).toBe("12,34,567.891");
  });

  it("formats bigints and decimal strings exactly", () => {
    const nf = new NumberFormat("en-US");
    expect(nf.format(12345678901234567890n)).toBe("12,345,678,901,234,567,890");
    expect(nf.format("0.1")).toBe("0.1");
    expect(new NumberFormat("en-US", { style: "currency", currency: "USD" }).format("19.995")).toBe(
      "$20.00",
    );
  });

  it("is bound, batches and splits into parts", () => {
    const nf = new NumberFormat("de-DE");
    expect([1, 2.5].map(nf.format)).toEqual(["1", "2,5"]);
    expect(nf.formatMany([1000, 2000.5])).toEqual(["1.000", "2.000,5"]);
    expect(formatMany(nf, ["1", 2n])).toEqual(["1", "2"]);
    expect(nf.formatToParts(-1234.5)).toEqual([
      { type: "minusSign", value: "-" },
      { type: "integer", value: "1" },
      { type: "group", value: "." },
      { type: "integer", value: "234" },
      { type: "decimal", value: "," },
      { type: "fraction", value: "5" },
    ]);
  });

  it("resolves options like Intl", () => {
    const r = new NumberFormat("en-US", { style: "currency", currency: "jpy" }).resolvedOptions();
    expect(r).toMatchObject({
      locale: "en-US",
      currency: "JPY",
      minimumFractionDigits: 0,
      maximumFractionDigits: 0,
      useGrouping: "auto",
    });
    expect(new NumberFormat("en", { useGrouping: false }).resolvedOptions().useGrouping).toBe(
      false,
    );
    expect("unit" in new NumberFormat("en").resolvedOptions()).toBe(false);
  });

  it("throws Intl's error types", () => {
    expect(() => new NumberFormat("en", { style: "currency" })).toThrow(TypeError);
    expect(() => new NumberFormat("en", { maximumFractionDigits: 101 })).toThrow(RangeError);
    expect(() => new NumberFormat("not a locale")).toThrow(RangeError);
  });
});

describe("DateTimeFormat", () => {
  it("pins zones to the bundled tz data", () => {
    const o = { dateStyle: "full", timeStyle: "full", timeZone: "America/New_York" } as const;
    expect(new DateTimeFormat("en-US", o).format(T)).toBe(
      "Wednesday, December 10, 2025 at 10:45:00 AM Eastern Standard Time",
    );
    expect(
      new DateTimeFormat("en-GB", { dateStyle: "long", timeZone: "UTC" }).format(
        new Date("2026-12-10"),
      ),
    ).toBe("10 December 2026");
  });

  it("uses the default zone and follows device preferences only when asked", () => {
    setDefaultTimeZone("Asia/Tokyo");
    expect(new DateTimeFormat("ja-JP", { dateStyle: "long" }).format(T)).toBe("2025年12月11日");
    setDefaultTimeZone("UTC");
    setDevicePreferences({ hourCycle: "h23" });
    const opts = { hour: "numeric", minute: "2-digit" } as const;
    expect(new DateTimeFormat("en-US", opts).format(T)).toBe("3:45 PM");
    expect(new DateTimeFormat("en-US", { ...opts, devicePreferences: true }).format(T)).toBe(
      "15:45",
    );
    setDevicePreferences({});
  });

  it("splits into parts and resolves options", () => {
    const f = new DateTimeFormat("en-US", { year: "numeric", month: "short", timeZone: "UTC" });
    expect(f.formatToParts(T)).toEqual([
      { type: "month", value: "Dec" },
      { type: "literal", value: " " },
      { type: "year", value: "2025" },
    ]);
    expect(f.resolvedOptions()).toMatchObject({
      calendar: "gregory",
      timeZone: "UTC",
      month: "short",
    });
    expect(() => f.format(Number.NaN)).toThrow(RangeError);
  });
});

describe("DateTimeFormat ranges, hour cycles and day periods", () => {
  const R = Date.UTC(2026, 0, 10, 10, 0);
  const H = 3_600_000;
  const utc = { timeZone: "UTC" } as const;

  it("formats ranges with shared fields once", () => {
    const f = new DateTimeFormat("en-US", {
      ...utc,
      month: "short",
      day: "numeric",
      year: "numeric",
    });
    expect(f.formatRange(new Date(R), R + 10 * 24 * H)).toBe("Jan 10\u2009–\u200920, 2026");
    expect(f.formatRangeToParts(R, R + 10 * 24 * H)).toEqual([
      { type: "month", value: "Jan", source: "shared" },
      { type: "literal", value: " ", source: "shared" },
      { type: "day", value: "10", source: "startRange" },
      { type: "literal", value: "\u2009–\u2009", source: "shared" },
      { type: "day", value: "20", source: "endRange" },
      { type: "literal", value: ", ", source: "shared" },
      { type: "year", value: "2026", source: "shared" },
    ]);
    const t = new DateTimeFormat("en-US", { ...utc, hour: "numeric", minute: "numeric" });
    expect(t.formatRange(R, R + 1.5 * H)).toBe("10:00\u2009–\u200911:30\u202fAM");
    // Equal in every shown field: one date, all shared.
    expect(f.formatRangeToParts(R, R + H).every((p) => p.source === "shared")).toBe(true);
  });

  it("checks formatRange arguments like Intl", () => {
    const f = new DateTimeFormat("en-US", utc);
    expect(() => (f.formatRange as (a?: number, b?: number) => string)(R)).toThrow(TypeError);
    expect(() => f.formatRange(R, Number.NaN)).toThrow(RangeError);
    expect(() => f.formatRange(R, 8.64e15 + 1)).toThrow(RangeError);
    expect(() => f.formatRange(BigInt(1) as unknown as number, R)).toThrow(TypeError);
  });

  it("honours h24, h11 and flexible day periods", () => {
    const h24 = new DateTimeFormat("en-US", { ...utc, hour: "numeric", hourCycle: "h24" });
    expect(h24.format(0)).toBe("24");
    expect(h24.resolvedOptions()).toMatchObject({
      hourCycle: "h24",
      hour12: false,
      hour: "2-digit",
    });
    expect(
      new DateTimeFormat("en-US", { ...utc, hour: "numeric", hourCycle: "h11" }).format(0),
    ).toBe("0\u202fAM");
    const dp = new DateTimeFormat("en-US", { ...utc, hour: "numeric", dayPeriod: "short" });
    expect(dp.format(15 * H)).toBe("3 in the afternoon");
    expect(dp.formatToParts(12 * H)).toEqual([
      { type: "hour", value: "12" },
      { type: "literal", value: " " },
      { type: "dayPeriod", value: "noon" },
    ]);
  });

  it("formats the whole ECMAScript time range", () => {
    expect(new DateTimeFormat("en", utc).format(8.64e15)).toBe("9/13/275760");
    expect(new DateTimeFormat("th-TH", { ...utc, dateStyle: "full" }).format(R)).toBe(
      "วันเสาร์ที่ 10 มกราคม พ.ศ. 2569",
    );
  });

  it("orders resolvedOptions like Intl", () => {
    const keys = Object.keys(
      new DateTimeFormat("en", {
        ...utc,
        dateStyle: "short",
        timeStyle: "short",
      }).resolvedOptions(),
    );
    expect(keys).toEqual([
      "locale",
      "calendar",
      "numberingSystem",
      "timeZone",
      "hourCycle",
      "hour12",
      "dateStyle",
      "timeStyle",
    ]);
  });
});

describe("PluralRules, ListFormat, RelativeTimeFormat", () => {
  it("selects plural categories", () => {
    expect(new PluralRules("en", { type: "ordinal" }).select(22)).toBe("two");
    expect(new PluralRules("ar").resolvedOptions().pluralCategories).toEqual([
      "zero",
      "one",
      "two",
      "few",
      "many",
      "other",
    ]);
  });

  it("selects by notation (ES2025)", () => {
    const fr = new PluralRules("fr", { notation: "compact" });
    expect(new PluralRules("fr").select(1_200_000)).toBe("other");
    expect(fr.select(1_200_000)).toBe("many"); // "1,2 M"
    expect(fr.select("1200000")).toBe("many");
    expect(fr.select(1200)).toBe("other"); // "1,2 k"
    expect(new PluralRules("en", { notation: "compact" }).select(1.04)).toBe("one"); // "1"
    expect(new PluralRules("en", { notation: "scientific" }).select(1000)).toBe("other"); // 1E3
    expect(new PluralRules("en", { notation: "compact" }).selectRange(1000, 1040)).toBe("other");
    // resolvedOptions in ECMA-402's order, compactDisplay only for compact notation.
    expect(Object.keys(fr.resolvedOptions())).toEqual([
      "locale",
      "type",
      "notation",
      "compactDisplay",
      "minimumIntegerDigits",
      "minimumFractionDigits",
      "maximumFractionDigits",
      "minimumSignificantDigits",
      "maximumSignificantDigits",
      "pluralCategories",
      "roundingIncrement",
      "roundingMode",
      "roundingPriority",
      "trailingZeroDisplay",
    ]);
    expect(fr.resolvedOptions()).toMatchObject({
      notation: "compact",
      compactDisplay: "short",
      maximumSignificantDigits: 2,
      roundingPriority: "morePrecision",
    });
    const plain = new PluralRules("en", { compactDisplay: "long" }).resolvedOptions();
    expect(plain.notation).toBe("standard");
    expect("compactDisplay" in plain).toBe(false);
    expect(
      new PluralRules("fr", { notation: "compact", compactDisplay: "long" }).resolvedOptions()
        .compactDisplay,
    ).toBe("long");
    expect(() => new PluralRules("en", { notation: "bogus" as "compact" })).toThrow(RangeError);
    expect(() => new PluralRules("en", { compactDisplay: "x" as "long" })).toThrow(RangeError);
  });

  it("formats lists", () => {
    expect(new ListFormat("en-GB").format(["A", "B", "C"])).toBe("A, B and C");
    expect(
      new ListFormat("en", { type: "disjunction" }).formatToParts(["A", "B"]).map((p) => p.type),
    ).toEqual(["element", "literal", "element"]);
  });

  it("formats relative times", () => {
    const rtf = new RelativeTimeFormat("en", { numeric: "auto" });
    expect(rtf.format(-1, "day")).toBe("yesterday");
    expect(new RelativeTimeFormat("en").format(3, "days")).toBe("in 3 days");
    expect(new RelativeTimeFormat("en").formatToParts(2, "hours")[1]).toEqual({
      type: "integer",
      value: "2",
      unit: "hour",
    });
  });
});

describe("locales and versions", () => {
  it("canonicalizes and negotiates", () => {
    expect(getCanonicalLocales(["EN-us", "iw"])).toEqual(["en-US", "he"]);
    expect(supportedLocalesOf(["fr-CA", "xx"])).toEqual(["fr-CA"]);
    setDefaultLocale("de-DE");
    expect(new NumberFormat().format(1.5)).toBe("1,5");
    setDefaultLocale("en-US");
  });

  it("reports the pinned data", () => {
    expect(dataVersion()).toMatchObject({ cldr: "49.0.0", tzdb: "2026f" });
    expect(dataVersion().packBytes).toBeGreaterThan(1_000_000);
  });

  it("lists supported values (Intl.supportedValuesOf)", () => {
    const keys = ["calendar", "collation", "currency", "numberingSystem", "timeZone", "unit"];
    for (const key of keys) {
      const list = supportedValuesOf(key as "unit");
      expect(list.length).toBeGreaterThan(0);
      // Sorted in code unit order, without duplicates.
      expect(list.every((v, i) => i === 0 || list[i - 1]! < v)).toBe(true);
    }
    expect(supportedValuesOf("calendar")).toContain("japanese");
    expect(supportedValuesOf("collation")).toContain("phonebk");
    expect(supportedValuesOf("currency")).toContain("JPY");
    expect(supportedValuesOf("numberingSystem")).toContain("arab");
    expect(supportedValuesOf("unit")).toEqual(supportedUnits());
    const zones = supportedValuesOf("timeZone");
    expect(zones).toContain("Europe/Kyiv");
    expect(zones).not.toContain("Europe/Kiev");
    // ToString on the key, then a RangeError for anything else.
    expect(supportedValuesOf({ toString: () => "unit" } as never)).toEqual(supportedUnits());
    expect(() => supportedValuesOf("units" as never)).toThrow(RangeError);
    expect(() => supportedValuesOf(Symbol() as never)).toThrow(TypeError);
  });
});

const primaryZone = (timeZone: string) =>
  new DateTimeFormat("en", { timeZone }).resolvedOptions().timeZone;
const utcFormat = (locale: string, o: Intl.DateTimeFormatOptions) =>
  new DateTimeFormat(locale, { timeZone: "UTC", ...o });

describe("calendars, numbering systems and zones (ECMA-402)", () => {
  const R = Date.UTC(2026, 0, 10, 10);

  it("formats the iso8601 calendar with CLDR root's patterns", () => {
    const f = new DateTimeFormat("en-u-ca-iso8601", { dateStyle: "short", timeZone: "UTC" });
    expect(f.format(R)).toBe("2026-01-10");
    expect(f.resolvedOptions().calendar).toBe("iso8601");
    expect(f.resolvedOptions().locale).toBe("en-u-ca-iso8601");
    expect(
      new DateTimeFormat("en", { calendar: "iso8601", dateStyle: "full", timeZone: "UTC" }).format(
        R,
      ),
    ).toBe("2026 January 10, Saturday");
    expect(supportedValuesOf("calendar")).toEqual([
      "buddhist",
      "chinese",
      "coptic",
      "dangi",
      "ethioaa",
      "ethiopic",
      "gregory",
      "hebrew",
      "indian",
      "islamic-civil",
      "islamic-tbla",
      "islamic-umalqura",
      "iso8601",
      "japanese",
      "persian",
      "roc",
    ]);
  });

  it("resolves islamic to islamic-tbla and ignores islamic-rgsa", () => {
    expect(new DateTimeFormat("en-u-ca-islamic").resolvedOptions().calendar).toBe("islamic-tbla");
    const rgsa = new DateTimeFormat("en-u-ca-islamic-rgsa").resolvedOptions();
    expect([rgsa.calendar, rgsa.locale]).toEqual(["gregory", "en"]);
  });

  it("has every simple-digit numbering system", () => {
    const systems = supportedValuesOf("numberingSystem");
    expect(systems).toHaveLength(78);
    expect(systems).toContain("mathbold");
    expect(new NumberFormat("en-u-nu-mathbold").format(123)).toBe("𝟏𝟐𝟑");
    expect(new NumberFormat("en", { numberingSystem: "fullwide" }).format(1234.5)).toBe(
      "１,２３４.５",
    );
    expect(new NumberFormat("ar-u-nu-bali").format(1234.5)).toBe("᭑,᭒᭓᭔.᭕");
    expect(new DateTimeFormat("en-u-nu-mathbold", { timeZone: "UTC" }).format(0)).toBe("𝟏/𝟏/𝟏𝟗𝟕𝟎");
    expect(new RelativeTimeFormat("en-u-nu-mathbold").format(-12, "day")).toBe("𝟏𝟐 days ago");
  });

  it("reports primary time zone identifiers", () => {
    expect(primaryZone("Asia/Calcutta")).toBe("Asia/Kolkata");
    expect(primaryZone("US/Eastern")).toBe("America/New_York");
    expect(primaryZone("EST")).toBe("America/Panama");
    expect(primaryZone("Etc/UTC")).toBe("UTC");
    expect(primaryZone("EST5EDT")).toBe("EST5EDT");
    expect(supportedValuesOf("timeZone")).not.toContain("CET");
  });

  it("joins a date bag and a time as ICU does", () => {
    const de = utcFormat("de", { weekday: "long", hour: "numeric" });
    expect(de.format(R)).toBe("Samstag, 10 Uhr");
    expect(de.resolvedOptions().hourCycle).toBe("h23");
    expect(utcFormat("de", { year: "numeric", hour: "numeric" }).format(R)).toBe("2026, 10 Uhr");
    expect(
      utcFormat("en", {
        year: "numeric",
        timeZoneName: "long",
        timeZone: "America/New_York",
      }).format(R),
    ).toBe("2026, Eastern Standard Time");
    expect(
      utcFormat("en-GB", { weekday: "long", hour: "numeric" }).formatRange(R, R + 3_600_000),
    ).toBe("Saturday, 10–11");
  });
});
